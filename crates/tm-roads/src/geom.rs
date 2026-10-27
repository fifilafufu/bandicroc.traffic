//! Plane geometry in local metres: vectors, the map projection, polylines and triangulation.

use serde::{Deserialize, Serialize};
use std::ops::{Add, Mul, Neg, Sub};

#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct V2 {
    pub x: f64,
    pub y: f64,
}

impl V2 {
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }

    pub fn dot(self, o: V2) -> f64 {
        self.x * o.x + self.y * o.y
    }

    pub fn cross(self, o: V2) -> f64 {
        self.x * o.y - self.y * o.x
    }

    pub fn len(self) -> f64 {
        self.dot(self).sqrt()
    }

    /// Unit vector in the same direction (zero stays zero).
    pub fn norm(self) -> V2 {
        let l = self.len();
        if l > 1e-12 { self * (1.0 / l) } else { V2::default() }
    }

    /// Rotated 90° counter-clockwise: the left-hand normal of a direction.
    pub fn left(self) -> V2 {
        V2::new(-self.y, self.x)
    }

    pub fn lerp(self, o: V2, f: f64) -> V2 {
        self + (o - self) * f
    }

    /// Counter-clockwise angle from `self` to `o`, in [0, 2π).
    pub fn angle_to(self, o: V2) -> f64 {
        let a = self.cross(o).atan2(self.dot(o));
        if a < 0.0 { a + std::f64::consts::TAU } else { a }
    }

    pub fn is_finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite()
    }
}

impl Add for V2 {
    type Output = V2;
    fn add(self, o: V2) -> V2 {
        V2::new(self.x + o.x, self.y + o.y)
    }
}

impl Sub for V2 {
    type Output = V2;
    fn sub(self, o: V2) -> V2 {
        V2::new(self.x - o.x, self.y - o.y)
    }
}

impl Mul<f64> for V2 {
    type Output = V2;
    fn mul(self, f: f64) -> V2 {
        V2::new(self.x * f, self.y * f)
    }
}

impl Neg for V2 {
    type Output = V2;
    fn neg(self) -> V2 {
        V2::new(-self.x, -self.y)
    }
}

/// Where the segments `a0–a1` and `b0–b1` cross, as fractions `(t, u)` along each (both in 0…1);
/// `None` when they do not cross or are parallel.
pub fn segment_cross(a0: V2, a1: V2, b0: V2, b1: V2) -> Option<(f64, f64)> {
    let (da, db) = (a1 - a0, b1 - b0);
    let denom = da.cross(db);
    if denom.abs() < 1e-12 {
        return None;
    }
    let d = b0 - a0;
    let (t, u) = (d.cross(db) / denom, d.cross(da) / denom);
    let eps = 1e-9;
    ((-eps..=1.0 + eps).contains(&t) && (-eps..=1.0 + eps).contains(&u))
        .then_some((t.clamp(0.0, 1.0), u.clamp(0.0, 1.0)))
}

/// Closest point to `p` on the segment `a–b`, as the fraction along it.
pub fn closest_on_segment(p: V2, a: V2, b: V2) -> f64 {
    let ab = b - a;
    let l2 = ab.dot(ab);
    if l2 < 1e-18 { 0.0 } else { ((p - a).dot(ab) / l2).clamp(0.0, 1.0) }
}

/// Equirectangular projection around an origin, in metres (the same as the OSM import uses):
/// accurate to a fraction of a percent across a city, and the inverse is exact.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Projection {
    pub origin: [f64; 2],
    kx: f64,
    ky: f64,
}

impl Projection {
    pub fn new(origin: [f64; 2]) -> Self {
        const EARTH_RADIUS_M: f64 = 6_371_008.8;
        let ky = EARTH_RADIUS_M * std::f64::consts::PI / 180.0;
        Self { origin, kx: ky * origin[1].to_radians().cos(), ky }
    }

    pub fn to_local(&self, p: [f64; 2]) -> V2 {
        V2::new((p[0] - self.origin[0]) * self.kx, (p[1] - self.origin[1]) * self.ky)
    }

    pub fn to_lonlat(&self, v: V2) -> [f64; 2] {
        [self.origin[0] + v.x / self.kx, self.origin[1] + v.y / self.ky]
    }

    /// Offset from the origin in degrees (the map's "lon/lat offsets" coordinates).
    pub fn offset_deg(&self, v: V2) -> [f32; 2] {
        [(v.x / self.kx) as f32, (v.y / self.ky) as f32]
    }
}

/// Cumulative length along a polyline.
pub fn cumulative(pts: &[V2]) -> Vec<f64> {
    let mut s = Vec::with_capacity(pts.len());
    let mut acc = 0.0;
    for (k, &p) in pts.iter().enumerate() {
        if k > 0 {
            acc += (p - pts[k - 1]).len();
        }
        s.push(acc);
    }
    s
}

/// Signed area (positive = counter-clockwise).
pub fn signed_area(ring: &[V2]) -> f64 {
    let n = ring.len();
    (0..n).map(|k| ring[k].cross(ring[(k + 1) % n])).sum::<f64>() / 2.0
}

/// Is `p` inside the polygon (even–odd rule)?
pub fn point_in_polygon(p: V2, ring: &[V2]) -> bool {
    let n = ring.len();
    let mut inside = false;
    for k in 0..n {
        let (a, b) = (ring[k], ring[(k + 1) % n]);
        if (a.y > p.y) != (b.y > p.y) {
            let x = a.x + (p.y - a.y) / (b.y - a.y) * (b.x - a.x);
            if p.x < x {
                inside = !inside;
            }
        }
    }
    inside
}

/// Do two edges of the polygon that are not neighbours cross? (A simple outline has none.)
pub fn self_crossing(ring: &[V2]) -> Option<V2> {
    let n = ring.len();
    for i in 0..n {
        let (a0, a1) = (ring[i], ring[(i + 1) % n]);
        if (a1 - a0).len() < 1e-9 {
            continue;
        }
        for j in i + 2..n {
            if (j + 1) % n == i {
                continue;
            }
            let (b0, b1) = (ring[j], ring[(j + 1) % n]);
            if (b1 - b0).len() < 1e-9 {
                continue;
            }
            if let Some((t, u)) = segment_cross(a0, a1, b0, b1) {
                // Touching at a shared end point is not a crossing.
                let touching =
                    [(t, u)].iter().any(|&(t, u)| (t < 1e-6 || t > 1.0 - 1e-6) && (u < 1e-6 || u > 1.0 - 1e-6));
                if !touching {
                    return Some(a0.lerp(a1, t));
                }
            }
        }
    }
    None
}

/// Triangles of a simple counter-clockwise polygon (ear clipping). If no ear is found (a
/// self-touching outline), the rest is closed with a fan, which the geometry checks report.
pub fn triangulate(ring: &[V2]) -> Vec<[u32; 3]> {
    let mut idx: Vec<usize> = (0..ring.len()).collect();
    let mut out = Vec::with_capacity(ring.len().saturating_sub(2));
    let inside = |p: V2, a: V2, b: V2, c: V2| {
        (b - a).cross(p - a) >= -1e-12 && (c - b).cross(p - b) >= -1e-12 && (a - c).cross(p - c) >= -1e-12
    };
    while idx.len() > 3 {
        let n = idx.len();
        let ear = (0..n).find(|&k| {
            let (a, b, c) = (ring[idx[(k + n - 1) % n]], ring[idx[k]], ring[idx[(k + 1) % n]]);
            if (b - a).cross(c - b) <= 1e-12 {
                return false; // reflex or flat corner
            }
            idx.iter().all(|&j| {
                let p = ring[j];
                p == a || p == b || p == c || !inside(p, a, b, c)
            })
        });
        let Some(k) = ear.or_else(|| {
            // Only flat corners left somewhere: drop a flat vertex (it adds no area).
            (0..n).find(|&k| {
                let (a, b, c) = (ring[idx[(k + n - 1) % n]], ring[idx[k]], ring[idx[(k + 1) % n]]);
                (b - a).cross(c - b).abs() <= 1e-12 && (b - a).dot(c - b) >= 0.0
            })
        }) else {
            break;
        };
        let (a, b, c) = (idx[(k + n - 1) % n], idx[k], idx[(k + 1) % n]);
        if (ring[b] - ring[a]).cross(ring[c] - ring[b]) > 1e-12 {
            out.push([a as u32, b as u32, c as u32]);
        }
        idx.remove(k);
    }
    if idx.len() == 3 {
        out.push([idx[0] as u32, idx[1] as u32, idx[2] as u32]);
    } else {
        for k in 1..idx.len().saturating_sub(1) {
            out.push([idx[0] as u32, idx[k] as u32, idx[k + 1] as u32]);
        }
    }
    out
}

/// Smooth 0 → 1 step (zero slope at both ends), used for lane tapers and bridge lift.
pub fn smoothstep(x: f64) -> f64 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crossing_segments() {
        let c = segment_cross(V2::new(0.0, 0.0), V2::new(2.0, 0.0), V2::new(1.0, -1.0), V2::new(1.0, 1.0));
        assert_eq!(c, Some((0.5, 0.5)));
        assert_eq!(segment_cross(V2::new(0.0, 0.0), V2::new(1.0, 0.0), V2::new(0.0, 1.0), V2::new(1.0, 1.0)), None);
    }

    #[test]
    fn square_is_two_triangles_and_simple() {
        let sq = [V2::new(0.0, 0.0), V2::new(1.0, 0.0), V2::new(1.0, 1.0), V2::new(0.0, 1.0)];
        assert_eq!(triangulate(&sq).len(), 2);
        assert!(self_crossing(&sq).is_none());
        assert!(point_in_polygon(V2::new(0.5, 0.5), &sq));
        assert!((signed_area(&sq) - 1.0).abs() < 1e-12);
        let bow = [V2::new(0.0, 0.0), V2::new(1.0, 1.0), V2::new(1.0, 0.0), V2::new(0.0, 1.0)];
        assert!(self_crossing(&bow).is_some());
    }
}
