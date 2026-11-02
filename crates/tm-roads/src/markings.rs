//! Road markings from the country's marking regulation (PL: Dz.U. 2019 poz. 2311, annex 2;
//! line types and sizes come from the profile):
//!
//! - between lanes of one direction: dashed (P-1a long on fast classes, P-1b short on others),
//!   anchored at the inner side of the carriageway, so they continue straight through tapers;
//! - a lane that starts or ends (lane added or dropped, merge): P-1c next to it, over the taper
//!   and DROP_M beyond;
//! - between the two directions of a single carriageway: double solid (P-4);
//! - edge lines (P-7b) where the class has a paved shoulder or strip, on both edges of every
//!   carriageway (inner edges too on dual carriageways);
//! - through a junction along the priority road: lane lines P-1d, centre line P-1e, edge lines
//!   P-7a across side-road mouths (solid where no road joins);
//! - give-way triangles (P-13) across the incoming lanes of roads that give way;
//! - flow arrows (a map aid, not a marking): faint arrows in the middle of every lane.
//!
//! Every line is an offset of the centreline, so it follows curves and tapers exactly.

use crate::chain::{Chain, Piece, Section};
use crate::geom::{V2, closest_on_segment, point_in_polygon};
use crate::junction::{JunctionShape, Leg, through_pair};
use crate::mesh::Marking;
use crate::style::{Dash, Style};
use tm_profile::CentreLine;

/// The lane line next to an added or dropped lane is P-1c over the taper and this far beyond
/// (the regulation's minimum length of a P-1c line).
pub const DROP_M: f64 = 50.0;
/// No markings on a road stretch shorter than this (between two junctions close together), and
/// no solid line piece shorter than MIN_LINE_M.
pub const MIN_MARKED_M: f64 = 4.0;
const MIN_LINE_M: f64 = 1.0;
/// Flow arrows: every ARROW_SPACING_M along each lane, none closer than ARROW_END_M to a road end.
pub const ARROW_SPACING_M: f64 = 30.0;
const ARROW_END_M: f64 = 8.0;
/// Arrow size for a 3.5 m lane (scaled with the lane width): length, shaft half width, head length
/// and head half width.
const ARROW: [f64; 4] = [2.4, 0.12, 0.9, 0.45];
/// Marking colour code for flow arrows (drawn faint by the map).
pub const ARROW_COLOR: u8 = 2;
/// Give-way triangles sit this far before the junction outline.
pub const GIVE_WAY_GAP_M: f64 = 0.3;
/// A lane line exists where its lane is at least this share of a lane wide (inside tapers).
const LANE_FORMED: f64 = 0.3;

/// A point of a line: distance along it, position, and side vector.
type LinePoint = (f64, V2, V2);

/// Line kind: dashed or solid, width, colour.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Kind {
    dash: Option<Dash>,
    width: f64,
    color: u8,
}

/// A line along a piece: its offset and kind at `s` (None = not here).
type LineFn<'a> = Box<dyn Fn(f64, &Section) -> Option<(f64, Kind)> + 'a>;

/// The markings of a chain between distances `a` and `b` (flow arrows included).
pub fn chain_markings(c: &Chain, a: f64, b: f64, style: &Style) -> Vec<Marking> {
    let mk = &style.markings;
    let mut out = Vec::new();
    if b - a < MIN_MARKED_M {
        return out;
    }
    for (pi, p) in c.pieces.iter().enumerate() {
        let (lo, hi) = (p.s0.max(a), p.s1.min(b));
        if hi - lo < 0.2 {
            continue;
        }
        let class = style.class(p.class);
        let lane_dash = if class.long_lane_line { mk.lane_long } else { mk.lane_short };
        let lane_kind = Kind { dash: Some(lane_dash), width: lane_dash.width_m, color: mk.lane };
        let drop_kind = Kind { dash: Some(mk.lane_drop), width: mk.lane_drop.width_m, color: mk.lane };
        let mut ss: Vec<f64> = vec![lo];
        ss.extend(c.s.iter().copied().filter(|&s| s > lo + 1e-6 && s < hi - 1e-6));
        // Where a lane line turns into a P-1c line (DROP_M from a lane change).
        ss.extend([p.s0 + DROP_M, p.s1 - DROP_M].into_iter().filter(|&s| s > lo + 1e-6 && s < hi - 1e-6));
        ss.push(hi);
        ss.sort_by(f64::total_cmp);
        let two_way = p.left > 0 && p.right > 0;

        let mut lines: Vec<LineFn> = Vec::new();
        let ew = mk.edge_width_m;
        if class.edge_lines {
            let (lc, rc) = match (p.left, p.right) {
                (0, _) => (mk.one_way_left_edge, mk.edge),
                (_, 0) => (mk.edge, mk.one_way_left_edge),
                _ => (mk.edge, mk.edge),
            };
            let edge = move |color| Kind { dash: None, width: ew, color };
            lines.push(Box::new(move |_, sec| Some((sec.offsets()[1] - ew / 2.0, edge(lc)))));
            lines.push(Box::new(move |_, sec| Some((sec.offsets()[6] + ew / 2.0, edge(rc)))));
            // Inner edges of a dual carriageway.
            let inner = mk.edge;
            lines.push(Box::new(move |_, sec| (sec.median > 0.3).then(|| (sec.offsets()[2] + ew / 2.0, edge(inner)))));
            lines.push(Box::new(move |_, sec| (sec.median > 0.3).then(|| (sec.offsets()[5] - ew / 2.0, edge(inner)))));
        }
        if two_way && class.centre_line != CentreLine::None {
            let w = mk.centre_width_m;
            let gap = mk.centre_spacing_m / 2.0 + w / 2.0;
            let centre = Kind { dash: None, width: w, color: mk.centre };
            for side in [1.0, -1.0] {
                lines
                    .push(Box::new(move |_, sec| (sec.median <= 0.3).then(|| (sec.offsets()[2] + side * gap, centre))));
            }
        }
        // Lane lines, anchored at the inner side of each direction's lanes; the line next to a
        // lane that appears or ends nearby is P-1c.
        for (left, most) in [(true, near_max(c, pi, |q| q.left)), (false, near_max(c, pi, |q| q.right))] {
            // The line next to an added acceleration or deceleration lane is P-1c all along.
            let added = if left { p.added_left } else { p.added_right };
            for k in 1..most {
                let kf = f64::from(k);
                lines.push(Box::new(move |s, sec| {
                    let zone = if left { sec.lanes_l } else { sec.lanes_r };
                    (kf * sec.lane_w < zone - LANE_FORMED * sec.lane_w).then(|| {
                        let fewest = near_min(c, pi, s, if left { |q: &Piece| q.left } else { |q: &Piece| q.right });
                        let kind = if k >= fewest || (added && k + 1 == most) { drop_kind } else { lane_kind };
                        let o = sec.offsets();
                        (if left { o[2] + kf * sec.lane_w } else { o[5] - kf * sec.lane_w }, kind)
                    })
                }));
            }
        }

        for line in &lines {
            // Runs of consecutive points with the same kind.
            let mut runs: Vec<(Kind, Vec<LinePoint>)> = Vec::new();
            let mut broken = true;
            for &s in &ss {
                let (sec, _) = c.section_at(s);
                // No lines where the road bends tighter than it is wide (they would leave it).
                match line(s, &sec).filter(|_| !c.held_at(s)) {
                    Some((o, kind)) => {
                        let m = c.miter_at(s);
                        let pt = (s, c.centre_at(s) + m * o, m);
                        match runs.last_mut() {
                            Some((k, pts)) if !broken && *k == kind => pts.push(pt),
                            // A change of kind continues from the previous point (no gap).
                            Some((_, pts)) if !broken => {
                                let from = pts[pts.len() - 1];
                                runs.push((kind, vec![from, pt]));
                            }
                            _ => runs.push((kind, vec![pt])),
                        }
                        broken = false;
                    }
                    None => broken = true,
                }
            }
            for (kind, run) in runs.into_iter().filter(|(_, r)| r.len() > 1) {
                emit(&mut out, &run, kind, p.level);
            }
        }
        arrows(&mut out, c, p, lo, hi);
    }
    out
}

/// Fewest lanes on a side within DROP_M of `s` (neighbouring pieces count near the boundary).
fn near_min(c: &Chain, pi: usize, s: f64, side: fn(&Piece) -> u8) -> u8 {
    let p = &c.pieces[pi];
    let mut n = side(p);
    if pi > 0 && s - p.s0 < DROP_M {
        n = n.min(side(&c.pieces[pi - 1]));
    }
    if pi + 1 < c.pieces.len() && p.s1 - s < DROP_M {
        n = n.min(side(&c.pieces[pi + 1]));
    }
    n
}

/// Most lanes on a side among a piece and its neighbours (lines for lanes that appear or end).
fn near_max(c: &Chain, pi: usize, side: fn(&Piece) -> u8) -> u8 {
    let mut n = side(&c.pieces[pi]);
    if pi > 0 {
        n = n.max(side(&c.pieces[pi - 1]));
    }
    if pi + 1 < c.pieces.len() {
        n = n.max(side(&c.pieces[pi + 1]));
    }
    n
}

/// A line along points: solid, or cut into dashes counted from distance 0.
fn emit(out: &mut Vec<Marking>, run: &[LinePoint], kind: Kind, level: i8) {
    let half = kind.width / 2.0;
    match kind.dash {
        Some(d) => {
            for (d0, d1) in dashes(run[0].0, run[run.len() - 1].0, d.dash_m, d.dash_m + d.gap_m) {
                let pts = cut(run, d0, d1);
                if pts.len() > 1 {
                    out.push(strip(&pts, half, kind.color, level));
                }
            }
        }
        None => {
            if run[run.len() - 1].0 - run[0].0 >= MIN_LINE_M {
                out.push(strip(run, half, kind.color, level));
            }
        }
    }
}

/// Faint flow arrows in the middle of every full lane, pointing the way traffic goes.
fn arrows(out: &mut Vec<Marking>, c: &Chain, p: &Piece, lo: f64, hi: f64) {
    let mut s = (lo / ARROW_SPACING_M).floor() * ARROW_SPACING_M + ARROW_SPACING_M / 2.0;
    while s < hi {
        if s >= lo + ARROW_END_M && s <= hi - ARROW_END_M {
            let (sec, steady) = c.section_at(s);
            if steady {
                let o = sec.offsets();
                let (m, dir, centre) = (c.miter_at(s), c.dir_at(s), c.centre_at(s));
                for k in 0..p.left {
                    let off = o[2] + (f64::from(k) + 0.5) * sec.lane_w;
                    out.push(arrow(centre + m * off, -dir, sec.lane_w, p.level));
                }
                for k in 0..p.right {
                    let off = o[5] - (f64::from(k) + 0.5) * sec.lane_w;
                    out.push(arrow(centre + m * off, dir, sec.lane_w, p.level));
                }
            }
        }
        s += ARROW_SPACING_M;
    }
}

/// An arrow centred at `at`, pointing along `dir`.
fn arrow(at: V2, dir: V2, lane_w: f64, level: i8) -> Marking {
    let k = lane_w / 3.5;
    let [len, shaft, head, head_w] = ARROW.map(|v| v * k);
    let side = dir.left();
    let p = |x: f64, y: f64| at + dir * x + side * y;
    let (back, neck) = (-len / 2.0, len / 2.0 - head);
    let vertices = vec![
        p(back, -shaft),
        p(neck, -shaft),
        p(neck, shaft),
        p(back, shaft),
        p(neck, -head_w),
        p(len / 2.0, 0.0),
        p(neck, head_w),
    ];
    Marking {
        level,
        color: ARROW_COLOR,
        side: vec![V2::default(); vertices.len()],
        vertices,
        triangles: vec![[0, 1, 2], [0, 2, 3], [4, 5, 6]],
    }
}

/// The lines at a road end, in the leg's frame (offsets left positive, looking away from the
/// node).
#[derive(Debug, Clone, Default)]
pub struct EndLines {
    pub centre: Option<f64>,
    /// Lane lines on the leg's left and right, from the middle outwards.
    pub lanes_left: Vec<f64>,
    pub lanes_right: Vec<f64>,
    pub edge_left: Option<f64>,
    pub edge_right: Option<f64>,
    /// The incoming lanes (traffic heading for the junction): inner and outer offset.
    pub incoming: Option<(f64, f64)>,
}

/// The lines of a chain at distance `s`, seen from the node at its start (`at_start`) or end.
pub fn end_lines(c: &Chain, s: f64, at_start: bool, style: &Style) -> EndLines {
    let p = c.piece_at(s);
    let class = style.class(p.class);
    let (sec, _) = c.section_at(s);
    let o = sec.offsets();
    let ew = style.markings.edge_width_m;
    let lanes_l: Vec<f64> = (1..p.left).map(|k| o[2] + f64::from(k) * sec.lane_w).collect();
    let lanes_r: Vec<f64> = (1..p.right).map(|k| o[5] - f64::from(k) * sec.lane_w).collect();
    let centre =
        (p.left > 0 && p.right > 0 && sec.median <= 0.3 && class.centre_line != CentreLine::None).then_some(o[2]);
    let (el, er) = if class.edge_lines { (Some(o[1] - ew / 2.0), Some(o[6] + ew / 2.0)) } else { (None, None) };
    let neg = |v: Vec<f64>| v.into_iter().map(|x| -x).collect::<Vec<_>>();
    if at_start {
        EndLines {
            centre,
            lanes_left: lanes_l,
            lanes_right: lanes_r,
            edge_left: el,
            edge_right: er,
            incoming: (p.left > 0).then_some((o[2], o[1])),
        }
    } else {
        EndLines {
            centre: centre.map(|x| -x),
            lanes_left: neg(lanes_r),
            lanes_right: neg(lanes_l),
            edge_left: er.map(|x| -x),
            edge_right: el.map(|x| -x),
            incoming: (p.right > 0).then_some((-o[5], -o[6])),
        }
    }
}

/// What a junction draws: lines continued along the priority road, and which legs give way.
pub struct JunctionMarks {
    pub markings: Vec<Marking>,
    /// Per leg (as in `JunctionShape::cuts`): does it give way?
    pub gives_way: Vec<bool>,
    /// Per leg: is it part of the priority road?
    pub priority: Vec<bool>,
}

/// Lines through a junction along its priority road and give-way triangles on the other legs.
pub fn junction_markings(j: &JunctionShape, chains: &[Chain], style: &Style) -> JunctionMarks {
    let mk = &style.markings;
    let n = j.cuts.len();
    let mut out = Vec::new();
    let mut gives_way = vec![false; n];
    let mut priority = vec![false; n];
    let Some((a, b)) = through_pair(j, chains) else {
        return JunctionMarks { markings: out, gives_way, priority };
    };
    priority[a] = true;
    priority[b] = true;
    let leg_info = |i: usize| {
        let (l, cut) = j.cuts[i];
        let c = &chains[l.chain];
        (l, cut, c, end_lines(c, l.s(c, cut), l.at_start, style))
    };
    let (la, cut_a, ca, ea) = leg_info(a);
    let (lb, cut_b, cb, eb) = leg_info(b);
    let point = |l: &Leg, c: &Chain, cut: f64, off: f64| l.centre(c, cut) + l.out_left(c, cut) * off;
    let mut connect = |oa: f64, ob: f64, kind: Kind| {
        let pa = point(&la, ca, cut_a, oa);
        let pb = point(&lb, cb, cut_b, ob);
        let (da, db) = (la.out_dir(ca, cut_a), lb.out_dir(cb, cut_b));
        let k = (pb - pa).len() / 3.0;
        let (p1, p2) = (pa - da * k, pb - db * k);
        let steps = 16;
        let mut pts: Vec<LinePoint> = Vec::with_capacity(steps + 1);
        let (mut dist, mut prev) = (0.0, pa);
        for i in 0..=steps {
            let t = i as f64 / steps as f64;
            let u = 1.0 - t;
            let q = pa * (u * u * u) + p1 * (3.0 * u * u * t) + p2 * (3.0 * u * t * t) + pb * (t * t * t);
            let tan = (pa * (-3.0 * u * u)
                + p1 * (3.0 * u * u - 6.0 * u * t)
                + p2 * (6.0 * u * t - 3.0 * t * t)
                + pb * (3.0 * t * t))
                .norm();
            dist += (q - prev).len();
            prev = q;
            pts.push((dist, q, tan.left()));
        }
        // Only the dashes on the junction's surface (a line between legs at an angle may cut
        // across a kerb corner).
        let mut dashes = Vec::new();
        emit(&mut dashes, &pts, kind, j.level);
        out.extend(dashes.into_iter().filter(|d| d.vertices.iter().all(|&v| on_shape(v, &j.ring))));
    };
    let jl = Kind { dash: Some(mk.junction_lane), width: mk.junction_lane.width_m, color: mk.lane };
    let jc = Kind { dash: Some(mk.junction_centre), width: mk.junction_centre.width_m, color: mk.centre };
    if let (Some(x), Some(y)) = (ea.centre, eb.centre) {
        connect(x, y, jc);
    }
    for (xs, ys) in [(&ea.lanes_left, &eb.lanes_right), (&ea.lanes_right, &eb.lanes_left)] {
        for (&x, &y) in xs.iter().zip(ys.iter()) {
            connect(x, y, jl);
        }
    }
    // Edges: dashed across the side where roads join, solid where the kerb runs on.
    let side_roads = |from: usize, to: usize| (1..n).map(|k| (from + k) % n).take_while(|&k| k != to).count() > 0;
    let edge = |dashed: bool| Kind {
        dash: dashed.then_some(mk.junction_edge),
        width: if dashed { mk.junction_edge.width_m } else { mk.edge_width_m },
        color: mk.edge,
    };
    if let (Some(x), Some(y)) = (ea.edge_left, eb.edge_right) {
        connect(x, y, edge(side_roads(a, b)));
    }
    if let (Some(x), Some(y)) = (ea.edge_right, eb.edge_left) {
        connect(x, y, edge(side_roads(b, a)));
    }

    // Give way: every other leg that is not more important than the priority road.
    let major = la.class(ca).min(lb.class(cb));
    for i in (0..n).filter(|&i| i != a && i != b) {
        let (l, cut, c, e) = leg_info(i);
        if l.class(c) < major {
            continue;
        }
        let Some((inner, outer)) = e.incoming else { continue };
        gives_way[i] = true;
        let (base, height, gap) = (mk.give_way_base_m, mk.give_way_height_m, mk.give_way_gap_m);
        let sign = if outer > inner { 1.0 } else { -1.0 };
        let (u0, u1) = (cut + GIVE_WAY_GAP_M, cut + GIVE_WAY_GAP_M + height);
        let level = c.piece_at(l.s(c, cut)).level;
        let mut x = inner + sign * gap;
        while sign * (outer - (x + sign * base)) >= 0.05 {
            let (x1, xm) = (x + sign * base, x + sign * base / 2.0);
            let (p0, p1, tip) = (point(&l, c, u0, x), point(&l, c, u0, x1), point(&l, c, u1, xm));
            let ccw = (p1 - p0).cross(tip - p0) > 0.0;
            out.push(Marking {
                level,
                color: mk.lane,
                vertices: vec![p0, p1, tip],
                side: vec![V2::default(); 3],
                triangles: vec![if ccw { [0, 1, 2] } else { [1, 0, 2] }],
            });
            x += sign * (base + gap);
        }
    }
    JunctionMarks { markings: out, gives_way, priority }
}

/// Is `p` inside the outline, or within a few centimetres of it?
fn on_shape(p: V2, ring: &[V2]) -> bool {
    point_in_polygon(p, ring)
        || (0..ring.len()).any(|k| {
            let (a, b) = (ring[k], ring[(k + 1) % ring.len()]);
            (a.lerp(b, closest_on_segment(p, a, b)) - p).len() < 0.02
        })
}

/// The part of a line between distances `d0` and `d1`.
fn cut(run: &[LinePoint], d0: f64, d1: f64) -> Vec<LinePoint> {
    let at = |d: f64| {
        let k = run.partition_point(|p| p.0 <= d).clamp(1, run.len() - 1) - 1;
        let (a, b) = (run[k], run[k + 1]);
        let f = if b.0 - a.0 > 1e-12 { ((d - a.0) / (b.0 - a.0)).clamp(0.0, 1.0) } else { 0.0 };
        (d, a.1.lerp(b.1, f), a.2.lerp(b.2, f))
    };
    let mut out = vec![at(d0)];
    out.extend(run.iter().copied().filter(|p| p.0 > d0 + 1e-6 && p.0 < d1 - 1e-6));
    out.push(at(d1));
    out
}

/// A thin strip along the points, `half` metres either side.
fn strip(pts: &[LinePoint], half: f64, color: u8, level: i8) -> Marking {
    let mut vertices = Vec::with_capacity(pts.len() * 2);
    let mut side = Vec::with_capacity(pts.len() * 2);
    for &(_, p, m) in pts {
        vertices.push(p + m * half);
        vertices.push(p - m * half);
        side.push(m);
        side.push(-m);
    }
    let triangles = (0..pts.len() as u32 - 1)
        .flat_map(|k| {
            let (l0, r0, l1, r1) = (2 * k, 2 * k + 1, 2 * k + 2, 2 * k + 3);
            [[l0, r0, l1], [r0, r1, l1]]
        })
        .collect();
    Marking { level, color, vertices, side, triangles }
}

/// The dash stretches between `s0` and `s1` (a dash starts every `period` metres from 0).
fn dashes(s0: f64, s1: f64, dash: f64, period: f64) -> Vec<(f64, f64)> {
    let mut out = Vec::new();
    let mut k = (s0 / period).floor();
    loop {
        let (a, b) = (k * period, k * period + dash);
        if a >= s1 {
            break;
        }
        let (a, b) = (a.max(s0), b.min(s1));
        if b > a + 0.05 {
            out.push((a, b));
        }
        k += 1.0;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dashes_repeat_from_zero() {
        assert_eq!(dashes(10.0, 30.0, 4.0, 12.0), vec![(12.0, 16.0), (24.0, 28.0)]);
        assert_eq!(dashes(13.0, 14.0, 4.0, 12.0), vec![(13.0, 14.0)]);
    }
}
