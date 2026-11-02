//! Splits and merges at lane level: a road end whose lanes are shared out among branches (or
//! branches whose lanes join into one road).
//!
//! - Each branch starts exactly on its lanes: its first cross-section is the slice of the trunk's
//!   end it takes, and it leaves along the trunk's direction, then tapers to its own
//!   cross-section and curves smoothly onto its own line. The trunk's end and the branches' starts
//!   share their edges, so there is no blob and no taper of the whole road.
//! - Between two neighbouring branches: where they start side by side (lanes of one carriageway),
//!   a paved gore marked as an excluded area (PL: P-21 with P-7b border lines; chevrons when
//!   traffic passes on both sides in the same direction, straight stripes otherwise) up to a
//!   rounded kerb nose; where a median separates them, the median continues as an island between
//!   them and ends with a rounded nose.
//! - Lanes of the trunk no branch takes end with a kerb across them.

use crate::chain::{Chain, End, Section};
use crate::geom::{V2, signed_area, triangulate};
use crate::mesh::{Fill, FillKind, Marking};
use crate::model::{LaneSlot, RoadModel};
use crate::ports::{Port, Slice, port_of, ports, slice};
use crate::style::Style;

/// A branch leaves along the trunk over at least this many of its half widths (and BRANCH_MIN_M).
const BRANCH_HALF_WIDTHS: f64 = 10.0;
const BRANCH_MIN_M: f64 = 60.0;
/// The departure keeps heading along the trunk for this share of its length (a gradual
/// separation, like a real fork) and takes at most BRANCH_SHARE of the branch.
const BRANCH_ALONG: f64 = 0.4;
const BRANCH_SHARE: f64 = 0.6;
/// A branch's turn away from the trunk has a radius of at least this many of its half widths.
const BRANCH_MIN_RADIUS_HALF_WIDTHS: f64 = 4.0;
/// …and, where a sharp turn needs a tighter one, never below this (the inner edge never folds).
const BRANCH_FOLD_HALF_WIDTHS: f64 = 1.6;
/// Branches of fast roads (classes with long lane lines) turn with at least this radius.
const BRANCH_FAST_RADIUS_M: f64 = 300.0;
/// A branch's widening is this much longer than the stretch over which it moves its own width
/// change away from its neighbour.
const BRANCH_TAPER_MARGIN: f64 = 1.5;
/// A branch heading within STRAIGHT_DEG of the road over its first STRAIGHT_CHECK_M continues it
/// straight on.
const STRAIGHT_DEG: f64 = 3.0;
const STRAIGHT_CHECK_M: f64 = 20.0;
/// A paved gore between branches ends with a kerb nose where the branches are this far apart…
pub const GORE_NOSE_M: f64 = 3.0;
/// …and a median island between branches ends where they are this much farther apart than at the
/// split.
pub const ISLAND_OPEN_M: f64 = 6.0;
/// Gores and islands reach at most this far, and at most this share of the shorter branch.
const GORE_MAX_M: f64 = 80.0;
const GORE_MAX_SHARE: f64 = 0.8;
/// Gore edges are followed in steps of this length.
const GORE_STEP_M: f64 = 0.5;
/// A gap narrower than this counts as branches starting side by side.
const TOUCHING_M: f64 = 0.3;

/// A branch attached to a trunk end.
#[derive(Debug, Clone)]
pub struct Branch {
    pub chain: usize,
    /// The slot is at the branch chain's start (else its end).
    pub at_start: bool,
    pub slot: LaneSlot,
    pub slice: Slice,
    /// Traffic on the branch leaves the trunk (else it heads into it).
    pub leaving: bool,
}

/// All branches of one trunk end.
#[derive(Debug, Clone)]
pub struct SplitGroup {
    pub port: Port,
    /// Left to right (by first lane).
    pub branches: Vec<Branch>,
}

/// Attaches every branch chain to its trunk's lanes (start position, direction and
/// cross-section) and marks the chain ends; returns the splits.
pub fn attach_branches(model: &RoadModel, chains: &mut [Chain], style: &Style) -> Vec<SplitGroup> {
    let ports = ports(model, chains);
    let mut groups: Vec<SplitGroup> = Vec::new();
    for (road, slot_at_start, slot) in model.slots() {
        let Some(port) = port_of(&ports, &slot) else { continue };
        let Some(r) = model.road(road) else { continue };
        // A branch continuing the road straight on keeps its full shoulders from the start.
        let straight = {
            let p = model.path(r);
            let len = p.length();
            let (a, b) = if slot_at_start {
                (p.point_at(0.0), p.point_at(len.min(STRAIGHT_CHECK_M)))
            } else {
                (p.point_at(len), p.point_at((len - STRAIGHT_CHECK_M).max(0.0)))
            };
            (b - a).norm().dot(port.dir) > STRAIGHT_DEG.to_radians().cos()
        };
        let sliced = if straight { crate::ports::slice_straight(port, &slot) } else { slice(port, &slot) };
        let Some(sl) = sliced else { continue };
        let node = if slot_at_start { r.from } else { r.to };
        let Some((ci, chain_start)) = chains.iter().enumerate().find_map(|(ci, c)| {
            if c.start.map(End::node) == Some(node) && c.pieces.first().is_some_and(|p| p.road == road) {
                Some((ci, true))
            } else if c.end.map(End::node) == Some(node) && c.pieces.last().is_some_and(|p| p.road == road) {
                Some((ci, false))
            } else {
                None
            }
        }) else {
            continue;
        };
        let c = &mut chains[ci];
        // Leave along the trunk, from the middle of the slot.
        let hw = (sl.left - sl.right) / 2.0;
        let class = style.class(c.pieces[if chain_start { 0 } else { c.pieces.len() - 1 }].class);
        // A circular turn with the class's curve radius (never so tight that the inner edge folds),
        // else (a curved road) the gradual bend.
        let mut radius = class.curve_radius_m.max(BRANCH_MIN_RADIUS_HALF_WIDTHS * hw);
        if class.long_lane_line {
            // Fast roads: an exit or entry parts gradually (a long, narrow gore).
            radius = radius.max(BRANCH_FAST_RADIUS_M);
        }
        if !c.turn_end_from(chain_start, sl.centre, port.dir, 0.0, radius, BRANCH_FOLD_HALF_WIDTHS * hw) {
            let len = (BRANCH_HALF_WIDTHS * hw).max(BRANCH_MIN_M);
            c.bend_end_from(chain_start, sl.centre, port.dir, len, BRANCH_ALONG, BRANCH_SHARE);
        }
        // Start with the slot's cross-section (in the chain's direction), taper to its own.
        let from = if chain_start { sl.section } else { sl.section.mirrored() };
        let own = c.piece_section(if chain_start { 0 } else { c.pieces.len() - 1 });
        let change = (from.total() - own.total()).abs().max(offset_shift(&from, &own));
        // Never widen faster than the branch moves away from its neighbour (on a turn of radius r
        // it has moved x² / 2r sideways after x metres).
        let apart = (2.0 * radius * change).sqrt() * BRANCH_TAPER_MARGIN;
        c.taper_end(chain_start, from, (class.taper_ratio * change).max(apart).max(1.0).min(c.length() * 0.9));
        if chain_start {
            c.start = Some(End::Branch(node));
        } else {
            c.end = Some(End::Branch(node));
        }
        // Traffic on the branch leaves the trunk when the slot's lanes are outbound.
        let leaving = sl.outbound > 0;
        let branch = Branch { chain: ci, at_start: chain_start, slot, slice: sl, leaving };
        match groups.iter_mut().find(|g| g.port.road == port.road && g.port.at_end == port.at_end) {
            Some(g) => g.branches.push(branch),
            None => groups.push(SplitGroup { port: port.clone(), branches: vec![branch] }),
        }
    }
    // Mark the trunk ends.
    for g in &mut groups {
        g.branches.sort_by_key(|b| b.slot.first);
        for c in chains.iter_mut() {
            if c.start == Some(End::DeadEnd(g.port.node)) && c.pieces.first().is_some_and(|p| p.road == g.port.road) {
                c.start = Some(End::Split(g.port.node));
            }
            if c.end == Some(End::DeadEnd(g.port.node)) && c.pieces.last().is_some_and(|p| p.road == g.port.road) {
                c.end = Some(End::Split(g.port.node));
            }
        }
    }
    groups
}

fn offset_shift(a: &Section, b: &Section) -> f64 {
    let (x, y) = (a.offsets(), b.offsets());
    (0..8).map(|i| (x[i] - y[i]).abs()).fold(0.0, f64::max)
}

/// A branch's edge facing its neighbour, `u` metres from the split (`right` = its right edge
/// looking out of the trunk).
fn inner_edge(c: &Chain, b: &Branch, right: bool, u: f64) -> V2 {
    let len = c.length();
    if b.at_start {
        if right { c.right_at(u.min(len)) } else { c.left_at(u.min(len)) }
    } else if right {
        c.left_at((len - u).max(0.0))
    } else {
        c.right_at((len - u).max(0.0))
    }
}

/// Is the trunk's median (or a gap) between two neighbouring slots?
fn gap_between(a: &Branch, b: &Branch) -> f64 {
    (a.slice.right - b.slice.left).abs()
}

/// The gores and islands between neighbouring branches, the kerbs across unused lanes, and the
/// gore markings. `level` and `class` of the trunk end.
#[allow(clippy::too_many_arguments)]
pub fn split_surfaces(
    g: &SplitGroup,
    chains: &[Chain],
    style: &Style,
    level: i8,
    class: u8,
    taper_m: Option<f64>,
    fills: &mut Vec<Fill>,
    marks: &mut Vec<Marking>,
) {
    for w in g.branches.windows(2) {
        let (a, b) = (&w[0], &w[1]);
        // Not neighbours (free lanes between them): no gore.
        if b.slot.first != a.slot.first + a.slot.count {
            continue;
        }
        let (ca, cb) = (&chains[a.chain], &chains[b.chain]);
        let reach = (ca.length().min(cb.length()) * GORE_MAX_SHARE).min(GORE_MAX_M);
        let steps = (reach / GORE_STEP_M).ceil() as usize;
        let at = |u: f64| (inner_edge(ca, a, true, u), inner_edge(cb, b, false, u));
        let g0 = gap_between(a, b);
        let touching = g0 < TOUCHING_M;
        // Touching branches of an ordinary road part like a fork in the road: each keeps its own
        // kerb and the kerbs meet in a point, with nothing between them. Only fast roads (the
        // classes with long lane lines: motorway-style exits) get a paved, hatched gore.
        if touching && !style.class(class).long_lane_line {
            continue;
        }
        let open = if touching { GORE_NOSE_M } else { g0 + ISLAND_OPEN_M };
        let mut us = vec![0.0];
        for k in 1..=steps {
            let u = reach * k as f64 / steps as f64;
            us.push(u);
            let (pa, pb) = at(u);
            if (pa - pb).len() >= open {
                break;
            }
        }
        let un = *us.last().unwrap_or(&0.0);
        if un < 1.0 {
            continue;
        }
        // Outline: along a's edge out, round the nose, back along b's edge.
        let mut ring: Vec<(V2, V2)> = Vec::new();
        for &u in &us {
            ring.push((at(u).0, V2::default()));
        }
        let (pa, pb) = at(un);
        let mid = pa.lerp(pb, 0.5);
        let r = (pa - pb).len() / 2.0;
        let away = {
            let d = (mid - at((un - 1.0).max(0.0)).0.lerp(at((un - 1.0).max(0.0)).1, 0.5)).norm();
            if d.len() < 1e-9 { g.port.dir } else { d }
        };
        let v0 = pa - mid;
        // Turn from a's side over the far end to b's side (the side facing away from the split).
        let sign = if v0.cross(away) >= 0.0 { 1.0 } else { -1.0 };
        for k in 1..12 {
            let ang = sign * std::f64::consts::PI * k as f64 / 12.0;
            let (cs, sn) = (ang.cos(), ang.sin());
            let v = V2::new(v0.x * cs - v0.y * sn, v0.x * sn + v0.y * cs);
            ring.push((mid + v, v.norm()));
        }
        for &u in us.iter().rev() {
            ring.push((at(u).1, V2::default()));
        }
        let _ = r;
        ring.dedup_by(|x, y| (x.0 - y.0).len() < 1e-6);
        let mut pts: Vec<V2> = ring.iter().map(|p| p.0).collect();
        let mut outward: Vec<V2> = ring.iter().map(|p| p.1).collect();
        if signed_area(&pts) < 0.0 {
            pts.reverse();
            outward.reverse();
        }
        if pts.len() < 3 {
            continue;
        }
        let triangles = triangulate(&pts);
        if touching {
            // Paved gore: kerb only round the nose.
            fills.push(Fill {
                level,
                class,
                kind: FillKind::Junction,
                road: None,
                line_outward: outward.clone(),
                outward,
                lift: vec![0.0; pts.len()],
                vertices: pts,
                triangles,
            });
            let same_way = a.leaving == b.leaving;
            // The gore stays narrow up to its nose (GORE_NOSE_M): the narrow variant.
            let ex = style.markings.excluded_narrow;
            // A branch with edge lines already draws the border on its side.
            let has_edge = |c: &Chain| style.class(c.pieces[0].class).edge_lines;
            let borders = [!has_edge(ca), !has_edge(cb)];
            excluded_area(&us, &at, a.leaving, same_way, ex, borders, style, level, marks);
        } else {
            // Median island: kerbs all round except across the split, where it joins the trunk's
            // median.
            let side_out: Vec<V2> = (0..pts.len())
                .map(|k| {
                    let n = pts.len();
                    let (p, q, s) = (pts[(k + n - 1) % n], pts[k], pts[(k + 1) % n]);
                    let e1 = (q - p).norm();
                    let e2 = (s - q).norm();
                    let n1 = V2::new(e1.y, -e1.x);
                    let n2 = V2::new(e2.y, -e2.x);
                    let sum = n1 + n2;
                    let d = 1.0 + n1.dot(n2);
                    if d > 1e-6 { sum * (1.0 / d) } else { n2 }
                })
                .collect();
            let (a0, b0) = at(0.0);
            let outward: Vec<V2> = pts
                .iter()
                .zip(side_out)
                .map(|(&p, o)| {
                    // At the split end, only sideways (no kerb across the join).
                    if (p - a0).len() < 1e-6 || (p - b0).len() < 1e-6 {
                        let along = (b0 - a0).norm();
                        o - along * o.dot(along)
                    } else {
                        o
                    }
                })
                .collect();
            fills.push(Fill {
                level,
                class,
                kind: FillKind::Island,
                road: None,
                line_outward: vec![V2::default(); pts.len()],
                outward,
                lift: vec![0.0; pts.len()],
                vertices: pts,
                triangles,
            });
        }
    }
    // Unused lanes of the trunk end get a kerb across them; an added acceleration or deceleration
    // lane tapers away (or opens) along the road continuing beside it instead.
    let added = chains.iter().flat_map(|c| &c.pieces).any(|p| p.road == g.port.road && (p.added_right || p.added_left));
    let n = g.port.lanes.len();
    let mut used = vec![false; n];
    for b in &g.branches {
        let first = (b.slot.first as usize).min(n);
        let last = ((b.slot.first + b.slot.count) as usize).min(n);
        used[first..last].fill(true);
    }
    let mut i = 0;
    while i < n {
        if used[i] {
            i += 1;
            continue;
        }
        let j = (i..n).find(|&k| used[k]).unwrap_or(n);
        let left = if i == 0 { g.port.edge_left } else { g.port.lanes[i].left };
        let right = if j == n { g.port.edge_right } else { g.port.lanes[j - 1].right };
        let (o, side, dir) = (g.port.origin, g.port.side, g.port.dir);
        if added && (i == 0 || j == n) && j > i {
            // Outer edge from the lane's outer edge to the neighbouring road's edge (its lane
            // boundary plus its shoulder), inner edge along that lane boundary.
            let (outer, inner) = if i == 0 { (left, right) } else { (right, left) };
            let toward = (outer - inner).signum();
            let target = inner + toward * style.class(class).shoulder_m;
            let len = taper_m.unwrap_or(style.class(class).ramp_taper_m);
            taper_wedge(
                o,
                side,
                dir,
                outer,
                inner,
                target,
                len,
                style.class(class).edge_lines,
                style,
                level,
                class,
                g.port.road,
                fills,
                marks,
            );
            i = j;
            continue;
        }
        let back = 0.05;
        let (l0, r0) = (o + side * left - dir * back, o + side * right - dir * back);
        let (l1, r1) = (o + side * left, o + side * right);
        let (sl, sr) = (if i == 0 { side } else { V2::default() }, if j == n { -side } else { V2::default() });
        fills.push(Fill {
            level,
            class,
            kind: FillKind::Road,
            road: Some(g.port.road),
            vertices: vec![r0, r1, l1, l0],
            outward: vec![sr, sr + dir, sl + dir, sl],
            line_outward: vec![sr, sr + dir, sl + dir, sl],
            lift: vec![0.0; 4],
            triangles: vec![[0, 1, 2], [0, 2, 3]],
        });
        i = j;
    }
}

/// The surface of a lane tapering away over `len` metres along `dir` from a road end at `o`:
/// across (offsets along `side`) from `outer` to `inner`, its outer edge closing smoothly to
/// `target`; with the edge line along it where the class has edge lines.
#[allow(clippy::too_many_arguments)]
fn taper_wedge(
    o: V2,
    side: V2,
    dir: V2,
    outer: f64,
    inner: f64,
    target: f64,
    len: f64,
    edge_line: bool,
    style: &Style,
    level: i8,
    class: u8,
    road: u32,
    fills: &mut Vec<Fill>,
    marks: &mut Vec<Marking>,
) {
    let steps = (len / WEDGE_STEP_M).ceil().max(2.0) as usize;
    let toward = (outer - inner).signum();
    let mut vertices = Vec::with_capacity(2 * steps + 2);
    let mut outward = Vec::with_capacity(2 * steps + 2);
    let mut edge: Vec<(V2, V2)> = Vec::new();
    let bw = style.markings.edge_width_m;
    for k in 0..=steps {
        let t = k as f64 / steps as f64;
        let u = len * t - if k == 0 { 0.05 } else { 0.0 };
        let f = t * t * (3.0 - 2.0 * t);
        let off = outer + (target - outer) * f;
        let a = o + dir * u + side * off;
        // The outer edge's outward direction (perpendicular to its slope).
        let slope = (target - outer) * 6.0 * t * (1.0 - t) / len;
        let out = (side * toward - dir * (slope * toward)).norm();
        vertices.push(a);
        outward.push(out);
        vertices.push(o + dir * u + side * inner);
        outward.push(V2::default());
        // The edge line runs on the lane side of the shoulder, as on the road itself.
        if edge_line && (off - target) * toward > bw {
            edge.push((a - out * (style.class(class).shoulder_m + bw / 2.0), -out));
        }
    }
    let triangles = (0..steps as u32)
        .flat_map(|k| {
            let (a0, b0, a1, b1) = (2 * k, 2 * k + 1, 2 * k + 2, 2 * k + 3);
            [[a0, b0, a1], [b0, b1, a1]]
        })
        .collect();
    fills.push(Fill {
        level,
        class,
        kind: FillKind::Road,
        road: Some(road),
        line_outward: outward.clone(),
        lift: vec![0.0; vertices.len()],
        vertices,
        outward,
        triangles,
    });
    if edge.len() >= 2 {
        marks.push(strip(&edge, bw / 2.0, style.markings.edge, level));
    }
}

/// Points along a tapering added lane's edge, every this many metres.
const WEDGE_STEP_M: f64 = 2.0;

/// The excluded-area marking between two edges given by `at(u)` (a gore, or a narrowing median):
/// border lines along both edges and stripes at 1:`slope` to them (chevrons pointing at the
/// oncoming traffic where it passes on both sides in the same direction, straight stripes
/// otherwise).
#[allow(clippy::too_many_arguments)]
pub(crate) fn excluded_area(
    us: &[f64],
    at: &dyn Fn(f64) -> (V2, V2),
    leaving: bool,
    same_way: bool,
    ex: crate::style::Excluded,
    borders: [bool; 2],
    style: &Style,
    level: i8,
    marks: &mut Vec<Marking>,
) {
    let mk = &style.markings;
    let bw = mk.edge_width_m;
    let un = us[us.len() - 1];
    // Border lines (P-7b) just inside both edges, up to the nose (unless a road's own edge line
    // already runs there).
    for left in [true, false].into_iter().filter(|&l| borders[if l { 0 } else { 1 }]) {
        let pts: Vec<(V2, V2)> = us
            .iter()
            .map(|&u| {
                let (pa, pb) = at(u);
                let (p, q) = if left { (pa, pb) } else { (pb, pa) };
                let inward = (q - p).norm();
                (p + inward * (bw / 2.0), inward)
            })
            .collect();
        marks.push(strip(&pts, bw / 2.0, mk.edge, level));
    }
    // Stripes: along the gore every period; each from an edge to the middle line, rising 1 in
    // `slope` from the edge.
    let along = (ex.stripe_m + ex.gap_m) * (1.0 + ex.slope * ex.slope).sqrt();
    let mut u = along;
    while u < un - 0.5 {
        let (pa, pb) = at(u);
        let half = (pa - pb).len() / 2.0;
        // Stripes start where the area is wide enough to hold them cleanly (past the borders).
        if half > bw + ex.stripe_m.max(bw) {
            // The middle point the stripe reaches lies `slope × half` farther along (chevrons: on
            // the side traffic comes from; straight stripes: towards the same side for both).
            let reach = ex.slope * (half - bw);
            for (side, from_a) in [(0, true), (1, false)] {
                let towards_split = if same_way { leaving } else { side == 0 };
                let um = if towards_split { u - reach } else { u + reach };
                if um <= 0.5 || um >= un - 0.5 {
                    continue;
                }
                let (qa, qb) = at(um);
                let mid = qa.lerp(qb, 0.5);
                let (p, q) = if from_a { (pa, pb) } else { (pb, pa) };
                let start = p + (q - p).norm() * bw;
                let d = (mid - start).norm();
                let n = d.left();
                let w = ex.stripe_m / 2.0;
                marks.push(Marking {
                    level,
                    color: mk.edge,
                    vertices: vec![start + n * w, start - n * w, mid - n * w, mid + n * w],
                    side: vec![V2::default(); 4],
                    triangles: vec![[0, 1, 2], [0, 2, 3]],
                });
            }
        }
        u += along;
    }
}

fn strip(pts: &[(V2, V2)], half: f64, color: u8, level: i8) -> Marking {
    let mut vertices = Vec::with_capacity(pts.len() * 2);
    let mut side = Vec::with_capacity(pts.len() * 2);
    for w in 0..pts.len() {
        let (p, _) = pts[w];
        let d = if w + 1 < pts.len() { pts[w + 1].0 - p } else { p - pts[w - 1].0 };
        let m = d.norm().left();
        vertices.push(p + m * half);
        vertices.push(p - m * half);
        side.push(m);
        side.push(-m);
    }
    let triangles = (0..pts.len().saturating_sub(1) as u32)
        .flat_map(|k| {
            let (l0, r0, l1, r1) = (2 * k, 2 * k + 1, 2 * k + 2, 2 * k + 3);
            [[l0, r0, l1], [r0, r1, l1]]
        })
        .collect();
    Marking { level, color, vertices, side, triangles }
}

/// Checks of a split: every branch starts exactly on its lanes (its two edges at the trunk's lane
/// boundaries), and neighbouring branches never cross after their gore.
pub fn check_split(g: &SplitGroup, chains: &[Chain], report: &mut crate::check::GeometryReport) {
    use crate::check::IssueKind;
    for b in &g.branches {
        let c = &chains[b.chain];
        let (l, r) = if b.at_start {
            (c.left_at(0.0), c.right_at(0.0))
        } else {
            (c.right_at(c.length()), c.left_at(c.length()))
        };
        // The branch's full cross-section (with the shoulders a straight continuation keeps).
        let half = b.slice.section.total() / 2.0;
        let (want_l, want_r) = (b.slice.centre + g.port.side * half, b.slice.centre - g.port.side * half);
        let gap = (l - want_l).len().max((r - want_r).len());
        report.samples += 1;
        if gap > 0.01 {
            report.add(IssueKind::SplitGap, l, c.pieces.first().map(|p| p.road), gap);
        }
    }
    for w in g.branches.windows(2) {
        let (a, b) = (&w[0], &w[1]);
        if b.slot.first != a.slot.first + a.slot.count {
            continue;
        }
        let (ca, cb) = (&chains[a.chain], &chains[b.chain]);
        let reach = ca.length().min(cb.length());
        // Past the start the facing edges never cross (a paved strip appearing on a branch's
        // inner side may narrow the gap a little, which is fine).
        let side_at = |u: f64| {
            let (pa, pb) = (inner_edge(ca, a, true, u), inner_edge(cb, b, false, u));
            (pa - pb).dot(g.port.side)
        };
        // A straight continuation's shoulder overlaps its neighbour on purpose.
        let outer = |b: &Branch| {
            let mid = (b.slice.centre - g.port.origin).dot(g.port.side);
            let half = b.slice.section.total() / 2.0;
            (mid + half, mid - half)
        };
        let allowed = (outer(a).1 - a.slice.right).abs() + (outer(b).0 - b.slice.left).abs();
        let mut u = 2.0;
        while u < reach {
            report.samples += 1;
            if side_at(u) < -0.05 - allowed {
                report.add(IssueKind::BranchOverlap, inner_edge(ca, a, true, u), None, -side_at(u));
                break;
            }
            u += 1.0;
        }
    }
}
