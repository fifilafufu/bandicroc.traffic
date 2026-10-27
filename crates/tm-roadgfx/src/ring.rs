//! Roundabouts: each ring of `junction=roundabout` edges is replaced by the smooth shape that fits
//! it best, a true circle if it is round and a true ellipse if it is oval (never forced into a
//! circle). Rings that fit neither stay as they are (smoothed like other roads).
//!
//! The circle is fitted by algebraic least squares (Kåsa); the ellipse by least squares in the
//! frame of its axes, whose direction is searched around the points' principal axis. The fit is
//! accepted only if every point of the OSM ring lies close to it.

use crate::geom::{Projection, V2};
use std::collections::{HashMap, HashSet};
use tm_network::Network;

/// A ring is drawn as a circle if its best ellipse is less elongated than this.
pub(crate) const CIRCLE_MAX_AXIS_RATIO: f64 = 1.08;
/// Every OSM point must be within this of the fitted shape (at least; larger rings allow
/// `FIT_TOLERANCE_SHARE` of the radius, up to `FIT_TOLERANCE_MAX_M`).
pub(crate) const FIT_TOLERANCE_MIN_M: f64 = 1.5;
pub(crate) const FIT_TOLERANCE_SHARE: f64 = 0.12;
pub(crate) const FIT_TOLERANCE_MAX_M: f64 = 3.0;
/// Rings smaller or larger than this (mean radius) are not roundabouts worth fitting.
const MIN_RADIUS_M: f64 = 4.0;
const MAX_RADIUS_M: f64 = 200.0;
/// Roundabouts are never more elongated than this (a longer "ellipse" is some other shape).
pub(crate) const MAX_AXIS_RATIO: f64 = 2.5;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum RingShape {
    Circle,
    Ellipse,
}

/// A fitted ring: centre, semi-axes (a ≥ b; equal for a circle) and the direction of the a-axis.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ring {
    pub centre: V2,
    pub a: f64,
    pub b: f64,
    pub angle: f64,
    pub shape: RingShape,
}

impl Ring {
    fn axes(&self) -> (V2, V2) {
        let u = V2::new(self.angle.cos(), self.angle.sin());
        (u, u.left())
    }

    /// The point at parameter `phi` (0 at the end of the a-axis, counter-clockwise).
    pub fn point(&self, phi: f64) -> V2 {
        let (u, v) = self.axes();
        self.centre + u * (self.a * phi.cos()) + v * (self.b * phi.sin())
    }

    /// The parameter of the ring point in the direction of `p` (seen from the centre, scaled to
    /// the axes).
    pub fn param(&self, p: V2) -> f64 {
        let (u, v) = self.axes();
        let d = p - self.centre;
        (d.dot(v) / self.b).atan2(d.dot(u) / self.a)
    }

    /// Distance from `p` to the ring (exact for a circle, a close estimate for an ellipse).
    pub fn distance(&self, p: V2) -> f64 {
        let (u, v) = self.axes();
        let d = p - self.centre;
        let k = ((d.dot(u) / self.a).powi(2) + (d.dot(v) / self.b).powi(2)).sqrt();
        if k < 1e-12 { self.b } else { d.len() * (1.0 - 1.0 / k).abs() }
    }

    /// Points along the ring from parameter `from` to `to` going `ccw` (counter-clockwise) or
    /// clockwise, both ends included, at most `max_gap_m` from the true curve between points.
    pub fn arc(&self, from: f64, to: f64, ccw: bool) -> Vec<V2> {
        let tau = std::f64::consts::TAU;
        let mut sweep = if ccw { to - from } else { from - to };
        sweep = sweep.rem_euclid(tau);
        if sweep < 1e-9 {
            sweep = tau; // a whole ring from one node back to itself
        }
        let step = 2.0 * (1.0 - 0.03 / self.a.max(0.1)).clamp(-1.0, 1.0).acos();
        let n = ((sweep / step.max(1e-3)).ceil() as usize).clamp(2, 720);
        (0..=n)
            .map(|k| {
                let f = k as f64 / n as f64;
                self.point(if ccw { from + sweep * f } else { from - sweep * f })
            })
            .collect()
    }
}

/// The fitted rings of a network and which edges belong to them.
#[derive(Debug, Default)]
pub(crate) struct Rings {
    pub rings: Vec<Ring>,
    pub edge_ring: HashMap<u32, usize>,
    /// Ring nodes moved onto their fitted ring.
    pub node_pos: HashMap<u32, V2>,
    /// Roundabouts whose OSM ring could not be closed or fitted (drawn as they are).
    pub unfitted: usize,
}

pub(crate) fn fit_rings(network: &Network, usable: &[bool], projection: &Projection) -> Rings {
    // Ring components: roundabout edges connected through their nodes.
    let ring_edges: Vec<u32> = (0..network.edges.len() as u32)
        .filter(|&e| usable[e as usize] && network.edges[e as usize].roundabout)
        .collect();
    let mut by_node: HashMap<u32, Vec<u32>> = HashMap::new();
    for &e in &ring_edges {
        let edge = &network.edges[e as usize];
        by_node.entry(edge.from).or_default().push(e);
        by_node.entry(edge.to).or_default().push(e);
    }
    let mut seen: HashSet<u32> = HashSet::new();
    let mut out = Rings::default();
    for &start in &ring_edges {
        if !seen.insert(start) {
            continue;
        }
        let mut component = vec![start];
        let mut k = 0;
        while k < component.len() {
            let edge = &network.edges[component[k] as usize];
            for node in [edge.from, edge.to] {
                for &e in &by_node[&node] {
                    if seen.insert(e) {
                        component.push(e);
                    }
                }
            }
            k += 1;
        }
        // A closed ring: every node joins exactly two of its edges.
        let closed = component.iter().all(|&e| {
            let edge = &network.edges[e as usize];
            [edge.from, edge.to].iter().all(|n| by_node[n].len() == 2)
        });
        let pts: Vec<V2> = component
            .iter()
            .flat_map(|&e| network.edge_points(&network.edges[e as usize]).iter().map(|p| projection.to_local(*p)))
            .collect();
        let Some(ring) = closed.then(|| fit(&pts)).flatten() else {
            out.unfitted += 1;
            continue;
        };
        let index = out.rings.len();
        out.rings.push(ring);
        for &e in &component {
            out.edge_ring.insert(e, index);
            let edge = &network.edges[e as usize];
            for node in [edge.from, edge.to] {
                let n = &network.nodes[node as usize];
                let p = projection.to_local([n.lon, n.lat]);
                out.node_pos.insert(node, ring.point(ring.param(p)));
            }
        }
    }
    out
}

/// The best circle or ellipse through these points, if one fits closely enough.
pub(crate) fn fit(pts: &[V2]) -> Option<Ring> {
    if pts.len() < 5 {
        return None;
    }
    let circle = fit_circle(pts)?;
    if !(MIN_RADIUS_M..=MAX_RADIUS_M).contains(&circle.a) {
        return None;
    }
    let tolerance = (FIT_TOLERANCE_SHARE * circle.a).clamp(FIT_TOLERANCE_MIN_M, FIT_TOLERANCE_MAX_M);
    let worst = |r: &Ring| pts.iter().map(|&p| r.distance(p)).fold(0.0, f64::max);
    let ellipse = fit_ellipse(pts);
    let round = ellipse.is_none_or(|e| e.a / e.b <= CIRCLE_MAX_AXIS_RATIO);
    if round && worst(&circle) <= tolerance {
        return Some(circle);
    }
    ellipse.filter(|e| worst(e) <= tolerance && e.b >= MIN_RADIUS_M / 2.0 && e.a / e.b <= MAX_AXIS_RATIO)
}

/// Kåsa fit: x² + y² + D·x + E·y + F = 0 by linear least squares (around the mean, for accuracy).
fn fit_circle(pts: &[V2]) -> Option<Ring> {
    let mean = pts.iter().fold(V2::default(), |a, &p| a + p) * (1.0 / pts.len() as f64);
    let mut m = [[0.0; 3]; 3];
    let mut r = [0.0; 3];
    for &p in pts {
        let d = p - mean;
        let row = [d.x, d.y, 1.0];
        let rhs = -(d.x * d.x + d.y * d.y);
        for i in 0..3 {
            for j in 0..3 {
                m[i][j] += row[i] * row[j];
            }
            r[i] += row[i] * rhs;
        }
    }
    let [dd, ee, ff] = solve3(m, r)?;
    let c = V2::new(-dd / 2.0, -ee / 2.0);
    let r2 = c.dot(c) - ff;
    (r2 > 0.0).then(|| Ring { centre: mean + c, a: r2.sqrt(), b: r2.sqrt(), angle: 0.0, shape: RingShape::Circle })
}

/// Ellipse fit: for a set of axis directions, A·x² + B·y² + C·x + D·y = 1 in the rotated frame by
/// linear least squares; the direction with the smallest worst distance wins.
fn fit_ellipse(pts: &[V2]) -> Option<Ring> {
    let mean = pts.iter().fold(V2::default(), |a, &p| a + p) * (1.0 / pts.len() as f64);
    let (mut sxx, mut syy, mut sxy) = (0.0, 0.0, 0.0);
    for &p in pts {
        let d = p - mean;
        sxx += d.x * d.x;
        syy += d.y * d.y;
        sxy += d.x * d.y;
    }
    let principal = 0.5 * (2.0 * sxy).atan2(sxx - syy);
    let at = |angle: f64| fit_ellipse_at(pts, mean, angle);
    let score = |r: &Option<Ring>| r.map_or(f64::INFINITY, |r| pts.iter().map(|&p| r.distance(p)).fold(0.0, f64::max));
    let mut best = (f64::INFINITY, None);
    for k in -10..=10 {
        let r = at(principal + f64::from(k) * 3f64.to_radians());
        let s = score(&r);
        if s < best.0 {
            best = (s, r);
        }
    }
    let base = best.1?.angle;
    for k in -6..=6 {
        let r = at(base + f64::from(k) * 0.5f64.to_radians());
        let s = score(&r);
        if s < best.0 {
            best = (s, r);
        }
    }
    best.1
}

fn fit_ellipse_at(pts: &[V2], mean: V2, angle: f64) -> Option<Ring> {
    let (u, v) = (V2::new(angle.cos(), angle.sin()), V2::new(-angle.sin(), angle.cos()));
    let mut m = [[0.0; 4]; 4];
    let mut r = [0.0; 4];
    for &p in pts {
        let d = p - mean;
        let (x, y) = (d.dot(u), d.dot(v));
        let row = [x * x, y * y, x, y];
        for i in 0..4 {
            for j in 0..4 {
                m[i][j] += row[i] * row[j];
            }
            r[i] += row[i];
        }
    }
    let [a, b, c, d] = solve4(m, r)?;
    if a <= 0.0 || b <= 0.0 {
        return None;
    }
    let (cx, cy) = (-c / (2.0 * a), -d / (2.0 * b));
    let g = 1.0 + c * c / (4.0 * a) + d * d / (4.0 * b);
    if g <= 0.0 {
        return None;
    }
    let (ra, rb) = ((g / a).sqrt(), (g / b).sqrt());
    let centre = mean + u * cx + v * cy;
    // The a-axis is the longer one.
    let (ra, rb, angle) = if ra >= rb { (ra, rb, angle) } else { (rb, ra, angle + std::f64::consts::FRAC_PI_2) };
    Some(Ring { centre, a: ra, b: rb, angle, shape: RingShape::Ellipse })
}

fn solve3(m: [[f64; 3]; 3], r: [f64; 3]) -> Option<[f64; 3]> {
    let mut a = [[0.0; 4]; 3];
    for i in 0..3 {
        a[i][..3].copy_from_slice(&m[i]);
        a[i][3] = r[i];
    }
    gauss(&mut a).map(|x| [x[0], x[1], x[2]])
}

fn solve4(m: [[f64; 4]; 4], r: [f64; 4]) -> Option<[f64; 4]> {
    let mut a = [[0.0; 5]; 4];
    for i in 0..4 {
        a[i][..4].copy_from_slice(&m[i]);
        a[i][4] = r[i];
    }
    gauss(&mut a).map(|x| [x[0], x[1], x[2], x[3]])
}

/// Gaussian elimination with partial pivoting on an augmented matrix (n rows, n + 1 columns).
fn gauss<const N: usize, const M: usize>(a: &mut [[f64; M]; N]) -> Option<Vec<f64>> {
    for col in 0..N {
        let pivot = (col..N).max_by(|&i, &j| a[i][col].abs().total_cmp(&a[j][col].abs()))?;
        if a[pivot][col].abs() < 1e-12 {
            return None;
        }
        a.swap(col, pivot);
        for row in 0..N {
            if row != col {
                let f = a[row][col] / a[col][col];
                let pivot_row = a[col];
                for (v, p) in a[row].iter_mut().zip(pivot_row).skip(col) {
                    *v -= f * p;
                }
            }
        }
    }
    Some((0..N).map(|i| a[i][M - 1] / a[i][i]).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ring_points(centre: V2, a: f64, b: f64, angle: f64, n: usize, noise: f64) -> Vec<V2> {
        let r = Ring { centre, a, b, angle, shape: RingShape::Ellipse };
        (0..n)
            .map(|k| {
                let phi = std::f64::consts::TAU * k as f64 / n as f64 + 0.1 * (k % 3) as f64;
                let p = r.point(phi);
                let wobble = if k % 2 == 0 { noise } else { -noise };
                p + (p - centre).norm() * wobble
            })
            .collect()
    }

    #[test]
    fn a_round_roundabout_becomes_a_true_circle() {
        let pts = ring_points(V2::new(50.0, -20.0), 18.0, 18.0, 0.0, 14, 0.4);
        let r = fit(&pts).expect("fits");
        assert_eq!(r.shape, RingShape::Circle);
        assert_eq!(r.a, r.b);
        assert!((r.a - 18.0).abs() < 0.3 && (r.centre - V2::new(50.0, -20.0)).len() < 0.3, "{r:?}");
    }

    #[test]
    fn an_oval_roundabout_becomes_an_ellipse_not_a_circle() {
        let angle = 30f64.to_radians();
        let pts = ring_points(V2::new(0.0, 0.0), 40.0, 22.0, angle, 24, 0.3);
        let r = fit(&pts).expect("fits");
        assert_eq!(r.shape, RingShape::Ellipse);
        assert!((r.a - 40.0).abs() < 0.8 && (r.b - 22.0).abs() < 0.8, "{r:?}");
        let d = (r.angle - angle).rem_euclid(std::f64::consts::PI);
        assert!(d.min(std::f64::consts::PI - d) < 3f64.to_radians(), "axis direction {r:?}");
        assert!(pts.iter().all(|&p| r.distance(p) < 1.0));
    }

    #[test]
    fn a_shape_that_is_no_ring_is_left_alone() {
        // A 60 × 20 m rectangle: neither a circle nor an ellipse within the tolerance.
        let mut pts = Vec::new();
        for i in 0..=12 {
            let x = f64::from(i) * 5.0;
            pts.push(V2::new(x, 0.0));
            pts.push(V2::new(x, 20.0));
        }
        assert_eq!(fit(&pts), None);
    }

    #[test]
    fn arcs_follow_the_ring_in_the_travel_direction() {
        let r = Ring { centre: V2::default(), a: 20.0, b: 20.0, angle: 0.0, shape: RingShape::Circle };
        let ccw = r.arc(0.0, std::f64::consts::FRAC_PI_2, true);
        let cw = r.arc(0.0, std::f64::consts::FRAC_PI_2, false);
        assert!((ccw[0] - V2::new(20.0, 0.0)).len() < 1e-9 && (*ccw.last().unwrap() - V2::new(0.0, 20.0)).len() < 1e-9);
        assert!(ccw.iter().all(|p| p.x >= -1e-9 && p.y >= -1e-9), "a quarter ring");
        assert!(cw.iter().any(|p| p.x < -10.0), "three quarters the other way");
        assert!(ccw.iter().all(|&p| (p.len() - 20.0).abs() < 1e-9));
    }
}
