//! Plane geometry in local metres: vectors, the projection from lon/lat, line simplification and
//! corner rounding.

use std::ops::{Add, Mul, Neg, Sub};

#[derive(Debug, Clone, Copy, PartialEq, Default)]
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

/// Where the lines `a + t·da` and `b + s·db` meet, as `(t, s)`; `None` when they are parallel.
pub fn intersect(a: V2, da: V2, b: V2, db: V2) -> Option<(f64, f64)> {
    let denom = da.cross(db);
    if denom.abs() < 1e-9 {
        return None;
    }
    let d = b - a;
    Some((d.cross(db) / denom, d.cross(da) / denom))
}

/// Equirectangular projection around an origin, in metres. Accurate to a fraction of a percent
/// across a city, which is far below what is visible in road shapes; the inverse is exact, so
/// the map shows the points exactly where they were computed.
#[derive(Debug, Clone, Copy)]
pub struct Projection {
    pub origin: [f64; 2],
    kx: f64,
    ky: f64,
}

impl Projection {
    pub fn new(origin: [f64; 2]) -> Self {
        // Same Earth radius as `tm_network::distance_m`, so lengths agree.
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

    /// Offset from the origin in degrees, for the map's "lon/lat offsets" coordinates (f32 keeps
    /// millimetre precision for offsets, unlike absolute coordinates).
    pub fn offset_deg(&self, v: V2) -> [f32; 2] {
        [(v.x / self.kx) as f32, (v.y / self.ky) as f32]
    }
}

fn distance_to_segment(p: V2, a: V2, b: V2) -> f64 {
    let ab = b - a;
    let l2 = ab.dot(ab);
    if l2 < 1e-12 {
        return (p - a).len();
    }
    let f = ((p - a).dot(ab) / l2).clamp(0.0, 1.0);
    (p - (a + ab * f)).len()
}

/// Douglas–Peucker: indices of the points to keep so that no dropped point is farther than
/// `tolerance_m` from the simplified line. The first and last points are always kept.
pub fn simplify(points: &[V2], tolerance_m: f64) -> Vec<usize> {
    let n = points.len();
    if n <= 2 {
        return (0..n).collect();
    }
    let mut keep = vec![false; n];
    keep[0] = true;
    keep[n - 1] = true;
    let mut stack = vec![(0, n - 1)];
    while let Some((a, b)) = stack.pop() {
        let mut best = (0.0, 0);
        for i in a + 1..b {
            let d = distance_to_segment(points[i], points[a], points[b]);
            if d > best.0 {
                best = (d, i);
            }
        }
        if best.0 > tolerance_m {
            keep[best.1] = true;
            stack.push((a, best.1));
            stack.push((best.1, b));
        }
    }
    (0..n).filter(|&i| keep[i]).collect()
}

/// Largest gap between a curve and its straight pieces; tight curves get fewer points than wide
/// ones for the same look.
const CURVE_TOLERANCE_M: f64 = 0.03;

/// How finely curves are drawn.
#[derive(Debug, Clone, Copy)]
pub struct CurveDetail {
    /// Largest gap between the curve and its straight pieces.
    pub tolerance_m: f64,
    /// Largest turn per piece.
    pub max_step: f64,
    /// Bends turning less than this are left as they are.
    pub min_turn: f64,
    /// Fewest pieces per rounded bend.
    pub min_steps: usize,
}

/// Roads: fine curves (they are the main thing on the map).
pub const ROAD_CURVES: CurveDetail = CurveDetail {
    tolerance_m: CURVE_TOLERANCE_M,
    max_step: 12.0 * std::f64::consts::PI / 180.0,
    min_turn: 0.5 * std::f64::consts::PI / 180.0,
    min_steps: 2,
};

/// Number of straight pieces for a bend turning by `turn` over arms of length `arm`, so that the
/// pieces stay within the tolerance of the curve.
fn curve_steps(turn: f64, arm: f64, detail: CurveDetail) -> usize {
    let radius = arm / (turn / 2.0).tan().max(1e-6);
    let step = (2.0 * (1.0 - detail.tolerance_m / radius).max(-1.0).acos()).clamp(2f64.to_radians(), detail.max_step);
    ((turn / step).ceil() as usize).clamp(1, 32)
}

/// Rounds every interior corner with a quadratic curve, like a road bend. The curve starts and
/// ends `radius · tan(turn / 2)` before and after the corner, but never takes more than half of
/// either neighbouring segment, so bends never overlap and the end points stay where they are.
/// `tags` (e.g. the position along the original line) are carried along by linear interpolation;
/// `radius` gives the bend radius for a corner from its tag.
pub fn round_corners(points: &[V2], tags: &[f64], radius: impl Fn(f64) -> f64) -> (Vec<V2>, Vec<f64>) {
    round_corners_within(points, tags, radius, ROAD_CURVES)
}

/// `round_corners` with a chosen curve detail.
fn round_corners_within(
    points: &[V2],
    tags: &[f64],
    radius: impl Fn(f64) -> f64,
    detail: CurveDetail,
) -> (Vec<V2>, Vec<f64>) {
    let n = points.len();
    let mut out = (Vec::with_capacity(n * 2), Vec::with_capacity(n * 2));
    let mut push = |p: V2, t: f64| {
        if out.0.last().is_none_or(|&q: &V2| (q - p).len() > 1e-3) {
            out.0.push(p);
            out.1.push(t);
        }
    };
    if n == 0 {
        return out;
    }
    push(points[0], tags[0]);
    for i in 1..n.saturating_sub(1) {
        let (a, b, c) = (points[i - 1], points[i], points[i + 1]);
        let (len_in, len_out) = ((b - a).len(), (c - b).len());
        let (u_in, u_out) = ((b - a).norm(), (c - b).norm());
        let turn = u_in.dot(u_out).clamp(-1.0, 1.0).acos();
        if len_in < 1e-6 || len_out < 1e-6 || turn < detail.min_turn {
            push(b, tags[i]);
            continue;
        }
        let cut = (radius(tags[i]) * (turn / 2.0).tan()).min(0.5 * len_in).min(0.5 * len_out);
        let (p0, p2) = (b - u_in * cut, b + u_out * cut);
        let t0 = tags[i] - (tags[i] - tags[i - 1]) * cut / len_in;
        let t2 = tags[i] + (tags[i + 1] - tags[i]) * cut / len_out;
        let steps = curve_steps(turn, cut, detail).max(detail.min_steps);
        for k in 0..=steps {
            let u = k as f64 / steps as f64;
            let q = p0 * ((1.0 - u) * (1.0 - u)) + b * (2.0 * u * (1.0 - u)) + p2 * (u * u);
            push(q, t0 + (t2 - t0) * u);
        }
    }
    if n > 1 {
        push(points[n - 1], tags[n - 1]);
    }
    out
}

/// The original line a drawn line was made from: its points and their position along it (the
/// same "tags" that `round_corners` carries), for measuring how far the drawn line strays.
pub struct Original<'a> {
    pub pts: &'a [V2],
    pub t: &'a [f64],
}

impl Original<'_> {
    /// Distance from `p` to the original line between positions `t0` and `t1` (plus one segment
    /// on each side).
    pub fn distance(&self, p: V2, t0: f64, t1: f64) -> f64 {
        let n = self.pts.len();
        if n == 0 {
            return f64::INFINITY;
        }
        if n == 1 {
            return (p - self.pts[0]).len();
        }
        let first = self.t.partition_point(|&x| x < t0).saturating_sub(1).min(n - 2);
        let last = (self.t.partition_point(|&x| x <= t1) + 1).clamp(first + 2, n);
        (first..last - 1).map(|k| distance_to_segment(p, self.pts[k], self.pts[k + 1])).fold(f64::INFINITY, f64::min)
    }
}

/// Like `round_corners`, but every bend is made smaller (down to a sharp corner) until the drawn
/// curve stays within `max_offset_m` of the original line, so roads are cleaned up but never
/// reshaped. Returns the largest distance measured on the curves.
pub fn round_corners_bounded(
    points: &[V2],
    tags: &[f64],
    radius: impl Fn(f64) -> f64,
    original: &Original,
    max_offset_m: f64,
) -> (Vec<V2>, Vec<f64>, f64) {
    let n = points.len();
    let mut out: (Vec<V2>, Vec<f64>) = (Vec::with_capacity(n * 2), Vec::with_capacity(n * 2));
    let mut worst = 0.0f64;
    let push = |out: &mut (Vec<V2>, Vec<f64>), p: V2, t: f64| {
        if out.0.last().is_none_or(|&q: &V2| (q - p).len() > 1e-3) {
            out.0.push(p);
            out.1.push(t);
        }
    };
    if n == 0 {
        return (out.0, out.1, 0.0);
    }
    push(&mut out, points[0], tags[0]);
    for i in 1..n.saturating_sub(1) {
        let (a, b, c) = (points[i - 1], points[i], points[i + 1]);
        let (len_in, len_out) = ((b - a).len(), (c - b).len());
        let (u_in, u_out) = ((b - a).norm(), (c - b).norm());
        let turn = u_in.dot(u_out).clamp(-1.0, 1.0).acos();
        if len_in < 1e-6 || len_out < 1e-6 || turn < ROAD_CURVES.min_turn {
            push(&mut out, b, tags[i]);
            continue;
        }
        let mut cut = (radius(tags[i]) * (turn / 2.0).tan()).min(0.5 * len_in).min(0.5 * len_out);
        // The apex of the curve is 0.5 · cut · sin(turn / 2) from the corner, which is an original
        // point: start from the largest cut that keeps the apex within the bound.
        cut = cut.min(2.0 * max_offset_m / (turn / 2.0).sin().max(1e-9));
        // Keep the corner if no curve fits (nothing smaller is worth drawing).
        let mut curve: Vec<(V2, f64)> = vec![(b, tags[i])];
        for _ in 0..12 {
            let (p0, p2) = (b - u_in * cut, b + u_out * cut);
            let t0 = tags[i] - (tags[i] - tags[i - 1]) * cut / len_in;
            let t2 = tags[i] + (tags[i + 1] - tags[i]) * cut / len_out;
            // A quadratic curve turns fastest in its middle: 30 % more pieces keep every piece
            // within the largest turn.
            let steps = ((curve_steps(turn, cut, ROAD_CURVES) as f64 * 1.3).ceil() as usize).max(ROAD_CURVES.min_steps);
            let candidate: Vec<(V2, f64)> = (0..=steps)
                .map(|k| {
                    let u = k as f64 / steps as f64;
                    (p0 * ((1.0 - u) * (1.0 - u)) + b * (2.0 * u * (1.0 - u)) + p2 * (u * u), t0 + (t2 - t0) * u)
                })
                .collect();
            let off = candidate.iter().map(|&(q, _)| original.distance(q, t0, t2)).fold(0.0, f64::max);
            if off <= max_offset_m {
                worst = worst.max(off);
                curve = candidate;
                break;
            }
            cut *= 0.7;
            if cut < 0.05 {
                break;
            }
        }
        for (q, t) in curve {
            push(&mut out, q, t);
        }
    }
    if n > 1 {
        push(&mut out, points[n - 1], tags[n - 1]);
    }
    (out.0, out.1, worst)
}

/// Simplifies a line (or a closed ring, first point = last point) by `simplify_m`, then rounds its
/// corners with `radius_m` (never more than half a segment, so it stays in place), drawing the
/// curves with `detail`. A ring is restarted in the middle of its longest side, so no corner is
/// left sharp where it closes.
pub fn smooth(points: &[V2], simplify_m: f64, radius_m: f64, detail: CurveDetail) -> Vec<V2> {
    let n = points.len();
    let closed = n >= 4 && (points[0] - points[n - 1]).len() < 1e-6;
    let mut line: Vec<V2> = points.to_vec();
    if closed {
        let longest =
            (0..n - 1).max_by(|&a, &b| (points[a + 1] - points[a]).len().total_cmp(&(points[b + 1] - points[b]).len()));
        let k = longest.unwrap_or(0);
        let mid = points[k].lerp(points[k + 1], 0.5);
        line = std::iter::once(mid)
            .chain(points[k + 1..n - 1].iter().copied())
            .chain(points[..=k].iter().copied())
            .collect();
        line.push(mid);
    }
    let kept: Vec<V2> = simplify(&line, simplify_m).into_iter().map(|i| line[i]).collect();
    let tags = vec![0.0; kept.len()];
    round_corners_within(&kept, &tags, |_| radius_m, detail).0
}

/// Points of a quadratic Bézier curve from `a` to `b` with control point `c`, both ends included.
pub fn bezier(a: V2, c: V2, b: V2) -> Vec<V2> {
    let turn = (c - a).norm().dot((b - c).norm()).clamp(-1.0, 1.0).acos();
    let steps = curve_steps(turn, (c - a).len().min((b - c).len()), ROAD_CURVES).max(2);
    (0..=steps)
        .map(|k| {
            let u = k as f64 / steps as f64;
            a * ((1.0 - u) * (1.0 - u)) + c * (2.0 * u * (1.0 - u)) + b * (u * u)
        })
        .collect()
}

/// Triangles of a simple counter-clockwise polygon (ear clipping). Small polygons only (the
/// cost grows with the square of the point count); if no ear is found (a self-touching outline),
/// the rest is closed with a fan.
pub fn triangulate(ring: &[V2]) -> Vec<[u32; 3]> {
    let mut idx: Vec<usize> = (0..ring.len()).collect();
    let mut out = Vec::with_capacity(ring.len().saturating_sub(2));
    let inside = |p: V2, a: V2, b: V2, c: V2| {
        (b - a).cross(p - a) >= 0.0 && (c - b).cross(p - b) >= 0.0 && (a - c).cross(p - c) >= 0.0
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
        let Some(k) = ear else { break };
        out.push([idx[(k + n - 1) % n] as u32, idx[k] as u32, idx[(k + 1) % n] as u32]);
        idx.remove(k);
    }
    for k in 1..idx.len().saturating_sub(1) {
        out.push([idx[0] as u32, idx[k] as u32, idx[k + 1] as u32]);
    }
    out
}

/// Smooth 0 → 1 step (zero slope at both ends), used for lane tapers.
pub fn smoothstep(x: f64) -> f64 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn projection_round_trip_and_scale() {
        let p = Projection::new([16.9, 52.4]);
        let v = p.to_local([16.9 + 0.01, 52.4 + 0.01]);
        // 0.01° of latitude ≈ 1112 m; of longitude at 52.4° ≈ 1112 m × cos 52.4° ≈ 678 m.
        assert!((v.y - 1111.95).abs() < 0.5, "{}", v.y);
        assert!((v.x - 678.45).abs() < 0.5, "{}", v.x);
        let o = p.offset_deg(v);
        let back = p.to_lonlat(v);
        assert!((back[0] - 16.91).abs() < 1e-12 && (back[1] - 52.41).abs() < 1e-12);
        assert!((f64::from(o[0]) - 0.01).abs() < 1e-8 && (f64::from(o[1]) - 0.01).abs() < 1e-8);
    }

    #[test]
    fn simplify_drops_small_wiggles_and_keeps_real_corners() {
        let pts: Vec<V2> = (0..=20).map(|i| V2::new(i as f64 * 5.0, if i % 2 == 0 { 0.3 } else { -0.3 })).collect();
        assert_eq!(simplify(&pts, 1.0), vec![0, 20]);
        let corner = [V2::new(0.0, 0.0), V2::new(50.0, 0.2), V2::new(100.0, 0.0), V2::new(100.0, 50.0)];
        assert_eq!(simplify(&corner, 1.0), vec![0, 2, 3]);
    }

    #[test]
    fn rounded_corner_turns_gradually_and_keeps_the_ends() {
        let pts = [V2::new(0.0, 0.0), V2::new(100.0, 0.0), V2::new(100.0, 100.0)];
        let (out, tags) = round_corners(&pts, &[0.0, 100.0, 200.0], |_| 30.0);
        assert_eq!(out[0], pts[0]);
        assert_eq!(*out.last().unwrap(), pts[2]);
        for w in out.windows(3) {
            let turn = (w[1] - w[0]).norm().dot((w[2] - w[1]).norm()).clamp(-1.0, 1.0).acos();
            assert!(turn <= 12f64.to_radians(), "turn {}°", turn.to_degrees());
        }
        // Tags grow along the line.
        assert!(tags.windows(2).all(|w| w[1] > w[0]));
        // The bend starts 30 m before the corner (radius 30, 90° turn).
        assert!(out.iter().any(|p| (p.x - 70.0).abs() < 1e-9 && p.y.abs() < 1e-9));
    }

    #[test]
    fn rounding_never_takes_more_than_half_a_segment() {
        let pts = [V2::new(0.0, 0.0), V2::new(10.0, 0.0), V2::new(10.0, 10.0), V2::new(20.0, 10.0)];
        let (out, _) = round_corners(&pts, &[0.0, 1.0, 2.0, 3.0], |_| 1000.0);
        // The middle segment is shared by two bends that meet at its midpoint.
        assert!(out.iter().any(|p| (p.x - 10.0).abs() < 1e-9 && (p.y - 5.0).abs() < 1e-9));
        assert!(out.iter().all(|p| p.x >= -1e-9 && p.x <= 20.0 + 1e-9));
    }

    #[test]
    fn smoothing_rounds_rings_everywhere_and_keeps_them_in_place() {
        // A 100 m square with 0.5 m noise on its sides.
        let mut ring = Vec::new();
        for side in 0..4 {
            for i in 0..10 {
                let t = f64::from(i) * 10.0;
                let noise = if i % 2 == 0 { 0.5 } else { -0.5 };
                ring.push(match side {
                    0 => V2::new(t, noise),
                    1 => V2::new(100.0 + noise, t),
                    2 => V2::new(100.0 - t, 100.0 + noise),
                    _ => V2::new(noise, 100.0 - t),
                });
            }
        }
        ring.push(ring[0]);
        let out = smooth(&ring, 2.0, 20.0, ROAD_CURVES);
        assert!((out[0] - out[out.len() - 1]).len() < 1e-9, "still closed");
        // Smooth everywhere, including where the ring closes.
        let n = out.len() - 1;
        for k in 0..n {
            let (a, b, c) = (out[(k + n - 1) % n], out[k], out[(k + 1) % n]);
            let turn = (b - a).norm().dot((c - b).norm()).clamp(-1.0, 1.0).acos();
            assert!(turn < 16f64.to_radians(), "sharp corner {}° at {b:?}", turn.to_degrees());
        }
        // In place: close to the square's sides, corners cut by at most the rounding.
        for p in &out {
            let side = p.x.abs().min((p.x - 100.0).abs()).min(p.y.abs()).min((p.y - 100.0).abs());
            assert!(side < 7.0, "{p:?}");
        }
    }

    #[test]
    fn angles_and_intersections() {
        let east = V2::new(1.0, 0.0);
        assert!((east.angle_to(V2::new(0.0, 1.0)) - std::f64::consts::FRAC_PI_2).abs() < 1e-12);
        assert!((east.angle_to(V2::new(0.0, -1.0)) - 1.5 * std::f64::consts::PI).abs() < 1e-12);
        let (t, s) = intersect(V2::new(0.0, 1.0), east, V2::new(5.0, -3.0), V2::new(0.0, 1.0)).unwrap();
        assert!((t - 5.0).abs() < 1e-12 && (s - 4.0).abs() < 1e-12);
        assert!(intersect(V2::default(), east, V2::new(0.0, 1.0), east).is_none());
    }
}
