//! Junction shapes, generated wherever three or more road ends meet.
//!
//! Each road end is a *leg*. Going counter-clockwise around the node, every two neighbouring legs
//! are joined by a kerb corner between the left edge of one and the right edge of the next:
//!
//! - a rounded corner (the class's kerb radius) where the legs meet at less than a straight
//!   angle: the circle that touches both edges, found by intersecting the edges moved outward by
//!   the radius (this also works on curved roads, e.g. a roundabout ring);
//! - the edges themselves where they already meet at the node (a straight road through a
//!   T-junction, the inside of a roundabout ring);
//! - a curve around the node on a side wider than a straight angle.
//!
//! Each leg is cut back to where its kerb corners begin; the road surface starts exactly at that
//! cut (the same two edge points), so the junction and the roads join without gaps or overlaps.
//!
//! Whatever is drawn, the shape is checked (simple, counter-clockwise, containing its node, no
//! spikes); if the rounded shape fails, straight corners are tried, then longer cuts, then a
//! convex outline, so a junction is never jagged or folded over itself.
//!
//! Before the shapes are built, road ends that meet at a shallow angle are bent apart
//! ([`spread_legs`]), so every leg enters its junction at least `MIN_ENTRY_DEG` from its
//! neighbours.

use crate::chain::{Chain, End};
use crate::geom::{V2, point_in_polygon, segment_cross, self_crossing, signed_area};

/// A leg's cut is at least this far from the node.
const MIN_CUT_M: f64 = 0.5;
/// Kerb corners are drawn in steps of at most this angle.
const CORNER_STEP_RAD: f64 = 5.0 * std::f64::consts::PI / 180.0;
/// Legs this close to a straight line (in degrees either side of 180°) are joined straight.
const STRAIGHT_DEG: f64 = 5.0;
/// A road whose far end is a dead end keeps at least this much of its surface.
const DEAD_END_KEEP_M: f64 = 1.0;
/// Neighbouring legs enter a junction at least this many degrees apart (shallower road ends are
/// bent apart): side roads come in close to a right angle (design practice: junction angles of
/// about 60–120°) instead of meeting the main road in a long wedge.
pub const MIN_ENTRY_DEG: f64 = 60.0;
/// A bent road end is reshaped over this many times its half width (at least BEND_MIN_M).
const BEND_HALF_WIDTHS: f64 = 4.0;
const BEND_MIN_M: f64 = 15.0;
/// A road end turned to a new angle first runs straight for this many times the distance at which
/// it clears its neighbour (both half widths / sin(angle)), so the curve lies outside the junction.
const BEND_LEAD_FACTOR: f64 = 1.5;
/// …and turns with a radius of this many half widths (at least BEND_MIN_M).
const BEND_RADIUS_HALF_WIDTHS: f64 = 6.0;
/// No corner of a junction outline (other than at a road mouth) may be sharper than this.
pub const MIN_CORNER_DEG: f64 = 15.0;
/// See `junction_shape`: how far a junction may reach along a road, in half widths of the widest
/// road (plus the largest kerb radius).
const REACH_HALF_WIDTHS: f64 = 2.0;
/// Two legs count as one road passing straight through when they are within this many degrees of
/// a straight line.
const THROUGH_DEG: f64 = 35.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Leg {
    pub chain: usize,
    pub at_start: bool,
    /// How far from the node the junction may reach along this leg.
    pub u_max: f64,
}

impl Leg {
    pub fn s(&self, c: &Chain, u: f64) -> f64 {
        if self.at_start { u } else { c.length() - u }
    }

    /// The road piece at the node end.
    pub fn piece<'a>(&self, c: &'a Chain) -> &'a crate::chain::Piece {
        c.piece_at(if self.at_start { 0.0 } else { (c.length() - 1e-9).max(0.0) })
    }

    pub fn class(&self, c: &Chain) -> u8 {
        self.piece(c).class
    }

    /// The edge on the left when looking away from the node.
    pub fn left(&self, c: &Chain, u: f64) -> V2 {
        let s = self.s(c, u);
        if self.at_start { c.left_at(s) } else { c.right_at(s) }
    }

    pub fn right(&self, c: &Chain, u: f64) -> V2 {
        let s = self.s(c, u);
        if self.at_start { c.right_at(s) } else { c.left_at(s) }
    }

    /// The side offset direction pointing to the left when looking away from the node.
    pub fn out_left(&self, c: &Chain, u: f64) -> V2 {
        let m = c.miter_at(self.s(c, u));
        if self.at_start { m } else { -m }
    }

    pub fn centre(&self, c: &Chain, u: f64) -> V2 {
        c.centre_at(self.s(c, u))
    }

    /// Direction away from the node at distance `u`.
    pub fn out_dir(&self, c: &Chain, u: f64) -> V2 {
        let d = c.dir_at(self.s(c, u).min(c.length() - 1e-6).max(1e-6));
        if self.at_start { d } else { -d }
    }

    /// Distances from the node of the chain's points within reach (from 0 to `u_max`).
    fn params(&self, c: &Chain) -> Vec<f64> {
        let len = c.length();
        let mut us: Vec<f64> =
            c.s.iter()
                .map(|&s| if self.at_start { s } else { len - s })
                .filter(|&u| u > 1e-9 && u < self.u_max - 1e-9)
                .collect();
        us.push(0.0);
        us.push(self.u_max);
        us.sort_by(f64::total_cmp);
        us
    }

    /// The left or right edge moved outward by `extra`, as (distance from the node, point).
    fn offset_edge(&self, c: &Chain, left: bool, extra: f64) -> Vec<(f64, V2)> {
        self.params(c)
            .into_iter()
            .map(|u| {
                let hw = c.half_width_at(self.s(c, u));
                let m = self.out_left(c, u);
                let p = self.centre(c, u) + m * if left { hw + extra } else { -(hw + extra) };
                (u, p)
            })
            .collect()
    }

    fn edge(&self, c: &Chain, left: bool) -> Vec<(f64, V2)> {
        self.params(c).into_iter().map(|u| (u, if left { self.left(c, u) } else { self.right(c, u) })).collect()
    }

    pub fn direction(&self, c: &Chain, node: V2) -> V2 {
        let u = 2.0f64.min(self.u_max);
        let d = self.centre(c, u) - node;
        if d.len() > 1e-9 { d.norm() } else { (self.centre(c, self.u_max) - node).norm() }
    }
}

/// The kerb line between two neighbouring legs: from leg `a`'s left edge at `ua` to leg `b`'s
/// right edge at `ub`, through `points`.
#[derive(Debug, Clone)]
struct Corner {
    ua: f64,
    ub: f64,
    points: Vec<V2>,
}

#[derive(Debug, Clone)]
pub struct JunctionShape {
    pub node: u32,
    pub centre: V2,
    pub level: i8,
    /// The outline, counter-clockwise.
    pub ring: Vec<V2>,
    /// Per outline point: the outward direction where it is a road mouth (shared with the road
    /// surface), else `None`.
    pub mouth: Vec<Option<V2>>,
    /// The legs counter-clockwise, with where each road surface starts.
    pub cuts: Vec<(Leg, f64)>,
    /// Class index of the most important road (for the city-scale colour).
    pub class: u8,
    /// 0 = rounded shape, 1 = sharp or straight corners, 2 = longer cuts, 3 = convex outline.
    pub fallback: u8,
}

/// Is the outline usable: simple, counter-clockwise, containing the node, without spikes?
pub fn shape_ok(ring: &[V2], mouth: &[Option<V2>], centre: V2) -> bool {
    ring.len() >= 3
        && signed_area(ring) > 0.0
        && self_crossing(ring).is_none()
        && point_in_polygon(centre, ring)
        && spike(ring, mouth).is_none()
}

/// The first outline corner (not at a road mouth) sharper than MIN_CORNER_DEG.
pub fn spike(ring: &[V2], mouth: &[Option<V2>]) -> Option<V2> {
    let n = ring.len();
    let limit = MIN_CORNER_DEG.to_radians();
    (0..n).filter(|&k| mouth.get(k).is_none_or(|m| m.is_none())).find_map(|k| {
        let (p, q, r) = (ring[(k + n - 1) % n], ring[k], ring[(k + 1) % n]);
        let (a, b) = (p - q, r - q);
        if a.len() < 1e-6 || b.len() < 1e-6 {
            return None;
        }
        let ang = a.cross(b).atan2(a.dot(b)).abs();
        (ang < limit).then_some(q)
    })
}

/// Builds the shape of the junction at `node` from its legs.
pub fn junction_shape(
    node: u32,
    centre: V2,
    legs: &[Leg],
    chains: &[Chain],
    kerb_radius: &dyn Fn(u8) -> f64,
) -> JunctionShape {
    // A junction reaches at most twice the widest road's half width plus the largest kerb radius
    // along each road: roads meeting at a very shallow angle (an exit ramp's gore) then run side
    // by side beyond it instead of the junction swallowing them.
    let widest = legs.iter().map(|l| chains[l.chain].half_width_at(l.s(&chains[l.chain], 0.0))).fold(0.0, f64::max);
    let largest_kerb = legs.iter().map(|l| kerb_radius(l.class(&chains[l.chain]))).fold(0.0, f64::max);
    let reach = REACH_HALF_WIDTHS * widest + largest_kerb;
    let mut legs: Vec<(Leg, V2)> =
        legs.iter().map(|l| (Leg { u_max: l.u_max.min(reach), ..*l }, l.direction(&chains[l.chain], centre))).collect();
    let east = V2::new(1.0, 0.0);
    legs.sort_by(|a, b| east.angle_to(a.1).total_cmp(&east.angle_to(b.1)));
    let n = legs.len();

    // Corners with the kerb radius, or sharp where the edges cross (`rounded` false).
    let attempt = |rounded: bool| {
        let corners: Vec<Corner> = (0..n)
            .map(|i| {
                let (a, da) = legs[i];
                let (b, db) = legs[(i + 1) % n];
                let (ca, cb) = (&chains[a.chain], &chains[b.chain]);
                let r = if rounded { kerb_radius(a.class(ca)).min(kerb_radius(b.class(cb))) } else { 0.0 };
                corner(centre, a, ca, da, b, cb, db, r)
            })
            .collect();
        let cuts: Vec<f64> = (0..n)
            .map(|i| {
                let left = corners[i].ua;
                let right = corners[(i + n - 1) % n].ub;
                left.max(right).max(MIN_CUT_M).min(legs[i].0.u_max)
            })
            .collect();
        let (ring, mouth) = outline(&legs, chains, &cuts, Some(&corners));
        (cuts, ring, mouth)
    };

    // A usable outline that also covers every road up to where its surface starts.
    let covers = |ring: &[V2], mouth: &[Option<V2>], cuts: &[f64]| {
        shape_ok(ring, mouth, centre)
            && legs.iter().zip(cuts).all(|((l, _), &cut)| {
                let c = &chains[l.chain];
                cut < 2.0 || [0.25, 0.5, 0.75].iter().all(|&f| point_in_polygon(l.centre(c, cut * f), ring))
            })
    };
    let mut fallback = 0;
    let (mut cuts, mut ring, mut mouth) = attempt(true);
    if !covers(&ring, &mouth, &cuts) {
        // Sharp corners where the road edges cross: they always follow each road's sides.
        fallback = 1;
        (cuts, ring, mouth) = attempt(false);
    }
    if !covers(&ring, &mouth, &cuts) {
        fallback = 1;
        (ring, mouth) = outline(&legs, chains, &cuts, None);
    }
    if !covers(&ring, &mouth, &cuts) {
        // Longer cuts: every leg at least as far out as the widest crossing road.
        fallback = 2;
        let widest =
            legs.iter().map(|(l, _)| chains[l.chain].half_width_at(l.s(&chains[l.chain], 0.0))).fold(0.0, f64::max);
        for (i, cut) in cuts.iter_mut().enumerate() {
            *cut = cut.max(widest + 1.0).min(legs[i].0.u_max);
        }
        (ring, mouth) = outline(&legs, chains, &cuts, None);
    }
    if !covers(&ring, &mouth, &cuts) {
        // Convex outline of the road mouths and the node.
        fallback = 3;
        let mut pts: Vec<(V2, Option<V2>)> = Vec::new();
        for (i, (l, _)) in legs.iter().enumerate() {
            let c = &chains[l.chain];
            let m = l.out_left(c, cuts[i]);
            pts.push((l.right(c, cuts[i]), Some(-m)));
            pts.push((l.left(c, cuts[i]), Some(m)));
            // The roads' sides up to their cuts, so a road bending inside the junction stays
            // covered.
            let steps = (cuts[i] / 2.0).ceil() as usize;
            for k in 0..steps {
                let u = cuts[i] * k as f64 / steps as f64;
                pts.push((l.left(c, u), None));
                pts.push((l.right(c, u), None));
            }
        }
        pts.push((centre, None));
        let hull = convex_hull(&pts);
        ring = hull.iter().map(|p| p.0).collect();
        mouth = hull.iter().map(|p| p.1).collect();
    }

    // On the level closest to the ground among its roads (a bridge landing on a street joins it
    // at street level).
    let level = legs
        .iter()
        .map(|(l, _)| l.piece(&chains[l.chain]).level)
        .min_by_key(|lv| (lv.unsigned_abs(), *lv))
        .unwrap_or(0);
    let class = legs.iter().map(|(l, _)| l.class(&chains[l.chain])).min().unwrap_or(0);
    JunctionShape {
        node,
        centre,
        level,
        ring,
        mouth,
        cuts: legs.iter().zip(&cuts).map(|((l, _), &c)| (*l, c)).collect(),
        class,
        fallback,
    }
}

/// The outline from the legs' cuts, with the kerb corners (`None`: straight corners between the
/// road mouths).
fn outline(
    legs: &[(Leg, V2)],
    chains: &[Chain],
    cuts: &[f64],
    corners: Option<&[Corner]>,
) -> (Vec<V2>, Vec<Option<V2>>) {
    let n = legs.len();
    let mut ring = Vec::new();
    let mut mouth = Vec::new();
    for i in 0..n {
        let (a, _) = legs[i];
        let ca = &chains[a.chain];
        // The same outward vectors as the road surface's end points.
        let m = a.out_left(ca, cuts[i]);
        ring.push(a.right(ca, cuts[i]));
        mouth.push(Some(-m));
        ring.push(a.left(ca, cuts[i]));
        mouth.push(Some(m));
        let Some(corners) = corners else { continue };
        let c = &corners[i];
        // Back along a's left edge to the corner…
        for &(u, p) in a.edge(ca, true).iter().rev() {
            if u < cuts[i] - 1e-6 && u > c.ua + 1e-6 {
                ring.push(p);
                mouth.push(None);
            }
        }
        for &p in &c.points {
            ring.push(p);
            mouth.push(None);
        }
        // …and out along the next leg's right edge to its cut.
        let j = (i + 1) % n;
        let (b, _) = legs[j];
        let cb = &chains[b.chain];
        for &(u, p) in &b.edge(cb, false) {
            if u > c.ub + 1e-6 && u < cuts[j] - 1e-6 {
                ring.push(p);
                mouth.push(None);
            }
        }
    }
    // Drop repeated points (a corner may start exactly at a cut), keeping mouth marks.
    let mut clean_ring: Vec<V2> = Vec::with_capacity(ring.len());
    let mut clean_mouth: Vec<Option<V2>> = Vec::with_capacity(ring.len());
    for (p, mo) in ring.into_iter().zip(mouth) {
        if let Some(&last) = clean_ring.last()
            && (p - last).len() < 1e-6
        {
            let k = clean_mouth.len() - 1;
            clean_mouth[k] = clean_mouth[k].or(mo);
            continue;
        }
        clean_ring.push(p);
        clean_mouth.push(mo);
    }
    while clean_ring.len() > 1 && (clean_ring[0] - clean_ring[clean_ring.len() - 1]).len() < 1e-6 {
        let mo = clean_mouth.pop().flatten();
        clean_ring.pop();
        clean_mouth[0] = clean_mouth[0].or(mo);
    }
    (clean_ring, clean_mouth)
}

/// Counter-clockwise convex hull (monotone chain), keeping each point's tag.
fn convex_hull<T: Copy>(pts: &[(V2, T)]) -> Vec<(V2, T)> {
    let mut p = pts.to_vec();
    p.sort_by(|a, b| a.0.x.total_cmp(&b.0.x).then(a.0.y.total_cmp(&b.0.y)));
    if p.len() < 3 {
        return p;
    }
    let cross = |o: V2, a: V2, b: V2| (a - o).cross(b - o);
    let mut lower: Vec<(V2, T)> = Vec::new();
    for &q in &p {
        while lower.len() >= 2 && cross(lower[lower.len() - 2].0, lower[lower.len() - 1].0, q.0) <= 1e-12 {
            lower.pop();
        }
        lower.push(q);
    }
    let mut upper: Vec<(V2, T)> = Vec::new();
    for &q in p.iter().rev() {
        while upper.len() >= 2 && cross(upper[upper.len() - 2].0, upper[upper.len() - 1].0, q.0) <= 1e-12 {
            upper.pop();
        }
        upper.push(q);
    }
    lower.pop();
    upper.pop();
    lower.extend(upper);
    lower
}

#[allow(clippy::too_many_arguments)]
fn corner(node: V2, a: Leg, ca: &Chain, da: V2, b: Leg, cb: &Chain, db: V2, r: f64) -> Corner {
    let theta = da.angle_to(db).to_degrees();
    let ea = a.edge(ca, true);
    let eb = b.edge(cb, false);
    let (a0, b0) = (ea[0].1, eb[0].1);
    // The edges already meet at the node (a straight road, the inside of a ring).
    if (a0 - b0).len() < 0.01 {
        return Corner { ua: 0.0, ub: 0.0, points: vec![a0] };
    }
    if theta < 180.0 - STRAIGHT_DEG {
        let mut radius = r;
        loop {
            if radius > 0.05 {
                let oa = a.offset_edge(ca, true, radius);
                let ob = b.offset_edge(cb, false, radius);
                if let Some((ua, ub, x)) = first_crossing(&oa, &ob) {
                    let (ta, tb) = (a.left(ca, ua), b.right(cb, ub));
                    return Corner { ua, ub, points: arc(x, ta, tb) };
                }
                radius = if radius > 1.0 { radius / 2.0 } else { 0.0 };
            } else {
                if let Some((ua, ub, x)) = first_crossing(&ea, &eb) {
                    return Corner { ua, ub, points: vec![x] };
                }
                break;
            }
        }
        // Nothing fits (legs almost on top of each other): close straight at their reach.
        return Corner { ua: a.u_max, ub: b.u_max, points: Vec::new() };
    }
    if theta > 180.0 + STRAIGHT_DEG {
        // The outside of a bend: a curve around the node.
        let (va, vb) = (a0 - node, b0 - node);
        let sweep = va.angle_to(vb);
        let steps = ((sweep / CORNER_STEP_RAD).ceil() as usize).max(1);
        let a_ang = va.y.atan2(va.x);
        let points = (0..=steps)
            .map(|k| {
                let f = k as f64 / steps as f64;
                let ang = a_ang + sweep * f;
                let rad = va.len() + (vb.len() - va.len()) * f;
                node + V2::new(ang.cos(), ang.sin()) * rad
            })
            .collect();
        return Corner { ua: 0.0, ub: 0.0, points };
    }
    // Nearly straight: join the edges where they leave the node.
    Corner { ua: 0.0, ub: 0.0, points: vec![a0, b0] }
}

/// A circular arc from `a` to `b` around `centre`, the short way.
fn arc(centre: V2, a: V2, b: V2) -> Vec<V2> {
    let (va, vb) = (a - centre, b - centre);
    let sweep = va.cross(vb).atan2(va.dot(vb));
    let steps = ((sweep.abs() / CORNER_STEP_RAD).ceil() as usize).max(1);
    let a_ang = va.y.atan2(va.x);
    (0..=steps)
        .map(|k| {
            let f = k as f64 / steps as f64;
            if k == 0 {
                return a;
            }
            if k == steps {
                return b;
            }
            let ang = a_ang + sweep * f;
            let rad = va.len() + (vb.len() - va.len()) * f;
            centre + V2::new(ang.cos(), ang.sin()) * rad
        })
        .collect()
}

/// Where two polylines (given as distance-from-node, point) first cross: the crossing with the
/// smallest combined distance from the node.
fn first_crossing(a: &[(f64, V2)], b: &[(f64, V2)]) -> Option<(f64, f64, V2)> {
    let mut best: Option<(f64, f64, V2)> = None;
    for i in 0..a.len().saturating_sub(1) {
        for j in 0..b.len().saturating_sub(1) {
            if let Some((t, u)) = segment_cross(a[i].1, a[i + 1].1, b[j].1, b[j + 1].1) {
                let ua = a[i].0 + (a[i + 1].0 - a[i].0) * t;
                let ub = b[j].0 + (b[j + 1].0 - b[j].0) * u;
                if best.is_none_or(|(x, y, _)| ua + ub < x + y) {
                    best = Some((ua, ub, a[i].1.lerp(a[i + 1].1, t)));
                }
            }
        }
    }
    best
}

/// The legs of every junction node: (node, legs).
pub fn junction_legs(chains: &[Chain]) -> Vec<(u32, Vec<Leg>)> {
    let mut by_node: Vec<(u32, Vec<Leg>)> = Vec::new();
    for (ci, c) in chains.iter().enumerate() {
        let len = c.length();
        for (end, at_start, other) in [(c.start, true, c.end), (c.end, false, c.start)] {
            let Some(End::Junction(node)) = end else { continue };
            let u_max = match other {
                Some(End::Junction(_)) => len / 2.0,
                _ => (len - DEAD_END_KEEP_M).max(len / 2.0),
            };
            let leg = Leg { chain: ci, at_start, u_max };
            match by_node.iter_mut().find(|(n, _)| *n == node) {
                Some((_, legs)) => legs.push(leg),
                None => by_node.push((node, vec![leg])),
            }
        }
    }
    by_node
}

/// Bends road ends apart where they meet at a junction at less than MIN_ENTRY_DEG, so every road
/// enters its junction cleanly. The less important road (higher class index, then the shorter)
/// moves; it turns away from its neighbour, never past its other neighbour.
pub fn spread_legs(chains: &mut [Chain], node_pos: &dyn Fn(u32) -> V2) {
    let min = MIN_ENTRY_DEG.to_radians();
    for (node, legs) in junction_legs(chains) {
        let centre = node_pos(node);
        let n = legs.len();
        let mut angle: Vec<f64> = legs.iter().map(|l| dir_angle(l.direction(&chains[l.chain], centre))).collect();
        let rank: Vec<(u8, f64)> =
            legs.iter().map(|l| (l.class(&chains[l.chain]), -chains[l.chain].length())).collect();
        let original = angle.clone();
        let mut moved = vec![false; n];
        for _ in 0..n * n {
            let mut order: Vec<usize> = (0..n).collect();
            order.sort_by(|&a, &b| angle[a].total_cmp(&angle[b]));
            let tight = (0..n).find_map(|k| {
                let (i, j) = (order[k], order[(k + 1) % n]);
                let gap = (angle[j] - angle[i]).rem_euclid(std::f64::consts::TAU);
                (gap < min - 1e-6).then_some((k, i, j, gap))
            });
            let Some((k, i, j, gap)) = tight else { break };
            // i is just clockwise of j. Move the less important one away from the other.
            let (mover, away_ccw) = if rank[i] > rank[j] { (i, false) } else { (j, true) };
            let other_side = if away_ccw { order[(k + 2) % n] } else { order[(k + n - 1) % n] };
            let room = if away_ccw {
                (angle[other_side] - angle[mover]).rem_euclid(std::f64::consts::TAU)
            } else {
                (angle[mover] - angle[other_side]).rem_euclid(std::f64::consts::TAU)
            };
            let want = min - gap;
            let step = want.min((room - min).max(0.0));
            if step < 1e-4 {
                break;
            }
            angle[mover] += if away_ccw { step } else { -step };
            moved[mover] = true;
        }
        let widest = legs.iter().map(|l| chains[l.chain].half_width_at(l.s(&chains[l.chain], 0.0))).fold(0.0, f64::max);
        for (k, l) in legs.iter().enumerate() {
            if !moved[k] {
                continue;
            }
            // Long enough for the bent road to clear its neighbour: at its original angle the two
            // roads only separate after (both half widths) / sin(angle).
            let gap = (0..n)
                .filter(|&j| j != k)
                .map(|j| {
                    let d = (original[k] - original[j]).rem_euclid(std::f64::consts::TAU);
                    d.min(std::f64::consts::TAU - d)
                })
                .fold(std::f64::consts::PI, f64::min)
                .max(5f64.to_radians());
            let c = &mut chains[l.chain];
            let hw = c.half_width_at(l.s(c, 0.0));
            let clear = (hw + widest) / gap.sin();
            let dir = V2::new(angle[k].cos(), angle[k].sin());
            // Leave the junction straight at the new angle, clear of the junction surface, then
            // turn on one arc towards the road's far end (a road bent back onto its drawn line
            // would need an S-curve).
            let new_gap = (0..n)
                .filter(|&j| j != k)
                .map(|j| {
                    let d = (angle[k] - angle[j]).rem_euclid(std::f64::consts::TAU);
                    d.min(std::f64::consts::TAU - d)
                })
                .fold(std::f64::consts::PI, f64::min)
                .max(MIN_ENTRY_DEG.to_radians() * 0.5);
            let lead = BEND_LEAD_FACTOR * (hw + widest) / new_gap.sin();
            let end = if l.at_start { c.pts[0] } else { c.pts[c.pts.len() - 1] };
            if !c.turn_end_from(l.at_start, end, dir, lead, (BEND_RADIUS_HALF_WIDTHS * hw).max(BEND_MIN_M), 1.6 * hw) {
                let len = (BEND_HALF_WIDTHS * hw).max(BEND_MIN_M).max(clear).min(l.u_max * 0.9);
                c.bend_end(l.at_start, dir, len);
            }
        }
    }
}

fn dir_angle(d: V2) -> f64 {
    d.y.atan2(d.x)
}

/// The two legs that form the road passing straight through the junction (the most important
/// pair within THROUGH_DEG of a straight line), as indices into `cuts`.
pub fn through_pair(j: &JunctionShape, chains: &[Chain]) -> Option<(usize, usize)> {
    let n = j.cuts.len();
    let dirs: Vec<V2> = j.cuts.iter().map(|(l, _)| l.direction(&chains[l.chain], j.centre)).collect();
    let mut best: Option<(u16, f64, usize, usize)> = None;
    for a in 0..n {
        for b in a + 1..n {
            let dev = (dirs[a].angle_to(dirs[b]).to_degrees() - 180.0).abs();
            if dev > THROUGH_DEG {
                continue;
            }
            let (ca, cb) =
                (j.cuts[a].0.class(&chains[j.cuts[a].0.chain]), j.cuts[b].0.class(&chains[j.cuts[b].0.chain]));
            let key = (u16::from(ca) + u16::from(cb), dev);
            if best.is_none_or(|(k, d, _, _)| (key.0, key.1) < (k, d)) {
                best = Some((key.0, key.1, a, b));
            }
        }
    }
    best.map(|(_, _, a, b)| (a, b))
}
