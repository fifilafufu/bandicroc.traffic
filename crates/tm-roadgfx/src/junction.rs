//! Junction shapes: one polygon per junction, built only from the legs (the roads meeting
//! there), with rounded kerb corners between neighbouring legs, and an independent check that
//! the result never sticks out beyond the roads.
//!
//! Each leg is used only along the stretch where its road is really straight (OSM roads often
//! bend right after a junction), so the leg's corners always sit on its kerb. A rounded corner is
//! drawn only when its control point (where the two kerb lines meet) lies between the two roads;
//! otherwise the corner is a straight kerb. If a shape still fails the check, it is replaced by
//! the minimal shape around the node (no cut-back, straight kerbs), and only if that also fails is
//! the junction reported as an issue.

use crate::geom::{V2, bezier, intersect};
use crate::{Fill, FillKind, MAX_OUTWARD, Shaped, limit};

/// Legs meeting at less than this angle with overlapping surfaces are merging lanes.
const PARALLEL_RAD: f64 = 5.0 * std::f64::consts::PI / 180.0;
/// Legs closer to a straight line than this need no rounded corner between them.
const STRAIGHT_RAD: f64 = 175.0 * std::f64::consts::PI / 180.0;
/// A leg corner may be this far from its road's drawn kerb.
const CORNER_TOLERANCE_M: f64 = 0.35;

/// A road leaving a junction: a stroke seen from the junction node at distance `at` along it,
/// going towards larger distances (`sign` = 1) or smaller ones (−1). A road passing through the
/// junction gives two legs, a road ending there one.
pub(crate) struct Leg {
    pub stroke: usize,
    pub at: f64,
    pub sign: f64,
    /// Its end point (the junction node) and direction away from the junction.
    pub origin: V2,
    pub dir: V2,
    pub hw: f64,
    pub class: u8,
    pub layer: i8,
    pub edge: u32,
    pub kerb_m: f64,
    /// Never cut back further than this: the road keeps a stretch of its own kerb, and it is
    /// still straight up to here.
    pub max_setback: f64,
}

impl Leg {
    /// A leg of a stroke from distance `at` in direction `sign`. `limit_m` is the most the leg
    /// may be cut back.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        sh: &Shaped,
        stroke: usize,
        at: f64,
        sign: f64,
        class: u8,
        layer: i8,
        edge: u32,
        kerb_m: f64,
        limit_m: f64,
    ) -> Self {
        let room = if sign > 0.0 { sh.length() - at } else { at };
        let (origin, _, hw) = sh.section_at(at);
        // Direction over a few road widths, which ignores small kinks at the node.
        let reach = (4.0 * hw).max(6.0).min(0.45 * room);
        let dir = (sh.section_at(at + sign * reach).0 - origin).norm();
        let dir = if dir.len() > 0.5 { dir } else { sh.section_at(at).1 * sign };
        // How far the road stays on that straight line: the points after `at` in its direction.
        let tolerance = (0.1 * hw).clamp(0.1, 0.3);
        let ahead: Box<dyn Iterator<Item = usize>> = if sign > 0.0 {
            Box::new(sh.s.partition_point(|&x| x <= at + 1e-6)..sh.pts.len())
        } else {
            Box::new((0..sh.s.partition_point(|&x| x < at - 1e-6)).rev())
        };
        let mut straight = 0.0f64;
        for idx in ahead {
            let v = sh.pts[idx] - origin;
            let along = v.dot(dir);
            if v.cross(dir).abs() > tolerance || along < straight - 1e-6 {
                break;
            }
            straight = along;
            if straight >= limit_m {
                break;
            }
        }
        Leg {
            stroke,
            at,
            sign,
            origin,
            dir,
            hw,
            class,
            layer,
            edge,
            kerb_m,
            max_setback: straight.min(limit_m).max(0.0),
        }
    }
}

/// What is wrong with a junction shape.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum JunctionProblem {
    /// A leg corner is not on its road's kerb (by this many metres).
    CornerOffRoad(f64),
    /// A corner curve reaches this far beyond what its two roads allow (a spike).
    Spike(f64),
    /// Part of the shape folds over outside the roads (this many square metres).
    Folded(f64),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct JunctionIssue {
    /// Junction centre in local metres (see `RoadMesh::projection`).
    pub centre: V2,
    pub edge: Option<u32>,
    pub problem: JunctionProblem,
    /// The shape that fails is the minimal fallback shape (the rounded one failed first).
    pub after_fallback: bool,
}

pub(crate) struct JunctionResult {
    pub fill: Fill,
    pub fallback: bool,
    pub issue: Option<JunctionIssue>,
    /// Per leg: stroke, `at`, `sign` and how far the junction reaches along it (at least across
    /// the widest other road); markings stop there.
    pub reach: Vec<(usize, f64, f64, f64)>,
}

#[derive(Clone)]
/// A candidate outline: points counter-clockwise, which of them are leg corners, and the corner
/// curves between legs as (first, last) ring positions.
struct Outline {
    ring: Vec<V2>,
    /// Ring positions of each leg's right and left corner (in leg order).
    corners: Vec<(usize, usize)>,
    curves: Vec<(usize, usize)>,
    corner_dirs: Vec<V2>,
}

/// The junction shape for these legs (at least two).
pub(crate) fn junction_shape(shaped: &[Shaped], mut legs: Vec<Leg>, centre: V2) -> JunctionResult {
    let radius = legs.iter().map(|l| (l.origin - centre).len()).fold(0.0, f64::max);
    let angle = |l: &Leg| {
        let p = l.origin + l.dir * (radius + 10.0) - centre;
        p.y.atan2(p.x)
    };
    legs.sort_by(|a, b| angle(a).total_cmp(&angle(b)));
    let setbacks = setbacks(&legs, radius);

    let main = legs.iter().min_by_key(|l| l.class).map_or(0, |l| l.stroke);
    let edge = legs.iter().find(|l| l.stroke == main).map(|l| l.edge);
    let mut outline = build_outline(shaped, &legs, &setbacks, true);
    let mut fallback = false;
    let mut problem = check(shaped, &legs, centre, &outline);
    if problem.is_some() {
        fallback = true;
        outline = build_outline(shaped, &legs, &vec![0.0; legs.len()], false);
        problem = check(shaped, &legs, centre, &outline);
    }
    let reach = legs
        .iter()
        .zip(&setbacks)
        .map(|(l, &cut)| {
            let other = |o: &&Leg| o.stroke != l.stroke || o.sign != l.sign || (o.at - l.at).abs() > 1e-6;
            let widest_other = legs.iter().filter(other).map(|o| o.hw).fold(0.0, f64::max);
            (l.stroke, l.at, l.sign, if fallback { widest_other } else { cut.max(widest_other) })
        })
        .collect();
    let issue = problem.map(|problem| JunctionIssue { centre, edge, problem, after_fallback: fallback });

    let outward = ring_outward(&outline);
    let mut vertices = vec![centre];
    vertices.extend(outline.ring);
    let mut all_outward = vec![V2::default()];
    all_outward.extend(outward);
    let count = vertices.len() as u32;
    // The junction is on the level closest to the ground among its roads: where a bridge lands it
    // is on the road below (the deck is drawn over it, so it never gets a bridge outline or casts a
    // shadow), and where a tunnel comes up it is on the street (never faded like the tunnel).
    let (low, high) = legs.iter().fold((i8::MAX, i8::MIN), |(lo, hi), l| (lo.min(l.layer), hi.max(l.layer)));
    let level = if low > 0 {
        low
    } else if high < 0 {
        high
    } else {
        0
    };
    let fill = Fill {
        level,
        class: legs.iter().map(|l| l.class).min().unwrap_or(0),
        kind: FillKind::Junction,
        edge,
        line_outward: vec![V2::default(); vertices.len()],
        // A junction above ground has all its roads on the bridge.
        lift: vec![if level > 0 { 1.0 } else { 0.0 }; vertices.len()],
        vertices,
        outward: all_outward,
        triangles: (1..count).map(|k| [0, k, if k + 1 < count { k + 1 } else { 1 }]).collect(),
    };
    JunctionResult { fill, fallback, issue, reach }
}

/// How far each leg must be cut back for a rounded corner to each neighbour, within its limits.
fn setbacks(legs: &[Leg], radius: f64) -> Vec<f64> {
    let n = legs.len();
    let widest = legs.iter().map(|l| l.hw).fold(0.0, f64::max);
    let largest_kerb = legs.iter().map(|l| l.kerb_m).fold(0.0, f64::max);
    let cap = 3.0 * widest + largest_kerb + radius;
    let mut setback = vec![0.0f64; n];
    for i in 0..n {
        let j = (i + 1) % n;
        let (a, b) = (&legs[i], &legs[j]);
        let theta = a.dir.angle_to(b.dir);
        if theta >= STRAIGHT_RAD || n < 2 || i == j {
            continue;
        }
        // Left kerb of a and right kerb of b.
        let (pa, pb) = (a.origin + a.dir.left() * a.hw, b.origin - b.dir.left() * b.hw);
        if theta < PARALLEL_RAD {
            // Side by side: either separate roads (no corner) or merging lanes (cut back fully).
            if (pb - pa).dot(a.dir.left()) <= 0.0 {
                setback[i] = f64::INFINITY;
                setback[j] = f64::INFINITY;
            }
            continue;
        }
        let Some((t, s)) = intersect(pa, a.dir, pb, b.dir) else { continue };
        if t < 0.0 && s < 0.0 {
            continue; // the kerbs meet only behind the junction
        }
        let tangent = a.kerb_m.min(b.kerb_m) / (theta / 2.0).tan();
        setback[i] = setback[i].max(t + tangent);
        setback[j] = setback[j].max(s + tangent);
    }
    legs.iter().zip(setback).map(|(leg, s)| s.clamp(0.0, cap.min(leg.max_setback))).collect()
}

/// Builds the outline: each leg's corners on its straight stretch, then the kerb to the next
/// leg (rounded if `rounded` and the corner is a real corner between the two roads).
fn build_outline(shaped: &[Shaped], legs: &[Leg], setbacks: &[f64], rounded: bool) -> Outline {
    let n = legs.len();
    // Right and left corner of each leg where it is cut back, taken from the drawn road surface
    // there (so they are exactly on its kerbs), with the road's local direction.
    let points: Vec<(V2, V2, V2)> = legs
        .iter()
        .zip(setbacks)
        .map(|(leg, &cut)| {
            let sh = &shaped[leg.stroke];
            let (c, d, hw) = sh.section_at(leg.at + leg.sign * cut);
            let dir = d * leg.sign;
            (c - dir.left() * hw, c + dir.left() * hw, dir)
        })
        .collect();
    let mut out = Outline { ring: Vec::new(), corners: Vec::new(), curves: Vec::new(), corner_dirs: Vec::new() };
    for i in 0..n {
        let j = (i + 1) % n;
        let (right, left, dir_i) = points[i];
        let (right_j, _, dir_j) = points[j];
        out.corners.push((out.ring.len(), out.ring.len() + 1));
        out.corner_dirs.push(dir_i);
        out.ring.push(right);
        out.ring.push(left);
        out.curves.push((out.ring.len() - 1, 0));
        if rounded && let Some(curve) = kerb_curve(left, dir_i, right_j, dir_j) {
            out.ring.extend_from_slice(&curve[1..curve.len() - 1]);
        }
    }
    // Each kerb ends at the next leg's right corner.
    for (k, curve) in out.curves.iter_mut().enumerate() {
        curve.1 = out.corners[(k + 1) % n].0;
    }
    out
}

/// The rounded kerb from one leg's left corner to the next leg's right corner: a quadratic curve
/// whose control point is where the two kerb lines meet, but only if that point lies between
/// the two roads (in front of both corners, and not farther from them than they are apart).
fn kerb_curve(left: V2, dir_i: V2, right_j: V2, dir_j: V2) -> Option<Vec<V2>> {
    let (p, q) = intersect(left, -dir_i, right_j, -dir_j)?;
    let chord = (right_j - left).len();
    let control = left - dir_i * p;
    let ok = p > 0.01 && q > 0.01 && p <= 2.0 * chord + 0.5 && q <= 2.0 * chord + 0.5;
    ok.then(|| bezier(left, control, right_j))
}

/// Independent check of an outline against the roads it was built from: corners on their kerbs,
/// curves no farther from their chord's midpoint than 1.5 × the chord (a real kerb curve between
/// two roads never is), and no fold-over outside the roads.
fn check(shaped: &[Shaped], legs: &[Leg], centre: V2, o: &Outline) -> Option<JunctionProblem> {
    for (leg, &(r, l)) in legs.iter().zip(&o.corners) {
        for k in [r, l] {
            let off = (kerb_distance(&shaped[leg.stroke], leg, o.ring[k], leg.max_setback + 20.0)).abs();
            if off > CORNER_TOLERANCE_M {
                return Some(JunctionProblem::CornerOffRoad(off));
            }
        }
    }
    let n = o.ring.len();
    for &(from, to) in &o.curves {
        let (a, b) = (o.ring[from], o.ring[to]);
        let (mid, chord) = (a.lerp(b, 0.5), (b - a).len());
        let mut k = (from + 1) % n;
        while k != to {
            let reach = (o.ring[k] - mid).len() - (1.5 * chord + 0.5);
            if reach > 0.0 {
                return Some(JunctionProblem::Spike(reach));
            }
            k = (k + 1) % n;
        }
    }
    // Fan triangles that fold over (clockwise) must stay inside the roads.
    let mut folded = 0.0;
    for k in 0..n {
        let (a, b) = (o.ring[k], o.ring[(k + 1) % n]);
        let area = 0.5 * (a - centre).cross(b - centre);
        if area < -1.0 {
            let probes = [(centre + a + b) * (1.0 / 3.0), a.lerp(b, 0.5), centre.lerp(a, 0.5), centre.lerp(b, 0.5)];
            let inside = |p: V2| {
                legs.iter().any(|leg| kerb_distance(&shaped[leg.stroke], leg, p, leg.max_setback + 40.0) <= 0.3)
            };
            if !probes.iter().all(|&p| inside(p)) {
                folded += -area;
            }
        }
    }
    (folded > 2.0).then_some(JunctionProblem::Folded(folded))
}

/// Signed distance from a point to a road's kerb along one leg: negative inside the road
/// surface, positive outside. Only the first `within` metres of the leg are considered.
fn kerb_distance(sh: &Shaped, leg: &Leg, p: V2, within: f64) -> f64 {
    let n = sh.pts.len();
    let (lo, hi) = if leg.sign > 0.0 { (leg.at, leg.at + within) } else { (leg.at - within, leg.at) };
    let mut best = f64::INFINITY;
    for k in 0..n - 1 {
        let (s0, s1) = (sh.s[k], sh.s[k + 1]);
        if s1 < lo - 1e-6 || s0 > hi + 1e-6 {
            continue;
        }
        let (a, b) = (sh.pts[k], sh.pts[k + 1]);
        let ab = b - a;
        let l2 = ab.dot(ab);
        let f = if l2 > 1e-12 { ((p - a).dot(ab) / l2).clamp(0.0, 1.0) } else { 0.0 };
        let hw = sh.hw[k] + (sh.hw[k + 1] - sh.hw[k]) * f;
        best = best.min((p - a.lerp(b, f)).len() - hw);
    }
    best
}

/// Outward vectors of the outline. At a leg's corners the outline turns onto the leg, whose own
/// surface continues it, so only the kerb side counts there.
fn ring_outward(o: &Outline) -> Vec<V2> {
    let ring = &o.ring;
    let n = ring.len();
    let edge_normal = |a: V2, b: V2| -(b - a).norm().left();
    let mut out: Vec<V2> = (0..n)
        .map(|k| {
            let (prev, next) = (ring[(k + n - 1) % n], ring[(k + 1) % n]);
            let (a, b) = (edge_normal(prev, ring[k]), edge_normal(ring[k], next));
            let m = (a + b).norm();
            if m.len() < 0.5 {
                return a;
            }
            limit(m * (1.0 / m.dot(a).max(0.35)))
        })
        .collect();
    for (&(r, l), &dir) in o.corners.iter().zip(&o.corner_dirs) {
        out[r] = -dir.left();
        out[l] = dir.left();
    }
    debug_assert!(out.iter().all(|v| v.len() <= MAX_OUTWARD + 1e-9));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ring::Rings;
    use crate::stroke::{build_strokes, node_ends, through_pairs};
    use crate::tests::{G, L, network, styles, way};
    use crate::{Projection, shape};

    /// A T-junction at the origin: main road east–west, side road south. Returns the shaped
    /// strokes and the junction's legs.
    fn t_junction() -> (Vec<Shaped>, Vec<Leg>) {
        let nodes = [(0.0, 0.0), (100.0, 0.0), (-100.0, 0.0), (0.0, -100.0)];
        let net = network(&nodes, vec![way(0, 1, G), way(2, 0, G), way(0, 3, L)]);
        let projection = Projection::new([16.9, 52.4]);
        let style = styles();
        let usable = vec![true; net.edges.len()];
        let ends = node_ends(&net, &usable);
        let pairs = through_pairs(&net, &usable, &ends, &projection, &|_| false);
        let rings = Rings::default();
        let shaped: Vec<Shaped> = build_strokes(&net, &usable, &ends, &pairs)
            .iter()
            .filter_map(|s| shape(s, &net, &projection, &style, &rings, &rings.node_pos, &|_| false))
            .collect();
        let mut legs = Vec::new();
        for (i, sh) in shaped.iter().enumerate() {
            // Every point of the stroke at the junction node: an end (one leg) or a pass (two).
            let n = sh.pts.len();
            let at_node = (0..n).filter(|&k| sh.pts[k].len() < 1e-6);
            for (k, sign) in at_node.flat_map(|k| [(k, 1.0), (k, -1.0)]) {
                if (k == 0 && sign < 0.0) || (k == n - 1 && sign > 0.0) {
                    continue;
                }
                let at = sh.s[k];
                {
                    let run = sh.runs[0];
                    legs.push(Leg::new(
                        sh,
                        i,
                        at,
                        sign,
                        run.class,
                        run.layer,
                        run.edge,
                        style.class(run.class).kerb_radius_m,
                        45.0,
                    ));
                }
            }
        }
        let angle = |l: &Leg| l.dir.y.atan2(l.dir.x);
        legs.sort_by(|a, b| angle(a).total_cmp(&angle(b)));
        (shaped, legs)
    }

    #[test]
    fn a_good_shape_passes_the_check() {
        let (shaped, legs) = t_junction();
        let setbacks = setbacks(&legs, 0.0);
        let o = build_outline(&shaped, &legs, &setbacks, true);
        assert_eq!(check(&shaped, &legs, V2::default(), &o), None);
        assert!(o.ring.len() > 2 * legs.len(), "has rounded corners");
    }

    #[test]
    fn the_check_catches_spikes_corners_off_the_road_and_fold_overs() {
        let (shaped, legs) = t_junction();
        let setbacks = setbacks(&legs, 0.0);
        let good = build_outline(&shaped, &legs, &setbacks, true);

        // A curve point pulled far out: a spike.
        let mut spike = good.clone();
        let (from, _) = *spike.curves.iter().find(|c| (c.0 + 1) % spike.ring.len() != c.1).expect("a rounded corner");
        spike.ring[from + 1] = spike.ring[from + 1] + V2::new(30.0, -30.0);
        assert!(matches!(check(&shaped, &legs, V2::default(), &spike), Some(JunctionProblem::Spike(_))));

        // A leg corner moved off its kerb.
        let mut off = good.clone();
        let k = off.corners[0].0;
        off.ring[k] = off.ring[k] - good.corner_dirs[0].left() * 2.0;
        assert!(matches!(check(&shaped, &legs, V2::default(), &off), Some(JunctionProblem::CornerOffRoad(_))));

        // The outline reversed (corners in the wrong order): the fan folds over outside the roads.
        let mut folded = Outline {
            ring: good.ring.clone(),
            corners: good.corners.clone(),
            curves: vec![],
            corner_dirs: good.corner_dirs.clone(),
        };
        folded.ring.reverse();
        let n = folded.ring.len();
        folded.corners = good.corners.iter().map(|&(r, l)| (n - 1 - r, n - 1 - l)).collect();
        assert!(matches!(check(&shaped, &legs, V2::default(), &folded), Some(JunctionProblem::Folded(_))));
    }
}
