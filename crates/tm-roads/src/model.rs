//! The road model: nodes and roads. A road runs from one node to another along a path of
//! straight lines and circular arcs, and has lanes per direction, a class and a level.
//! Everything drawn on the map is generated from this (see `build`).

use crate::geom::{V2, closest_on_segment};
use serde::{Deserialize, Serialize};
use std::f64::consts::TAU;

/// Arcs are drawn as straight pieces turning at most this much…
const ARC_STEP_RAD: f64 = 3.0 * std::f64::consts::PI / 180.0;
/// …and at most this long.
const ARC_STEP_M: f64 = 1.5;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RoadModel {
    pub nodes: Vec<Node>,
    pub roads: Vec<Road>,
    /// The next free id for a node or road.
    pub next_id: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Node {
    pub id: u32,
    /// Position in local metres (x east, y north) around the map origin.
    pub at: V2,
}

/// What a road is, apart from where it runs.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RoadProps {
    /// Road class key from the profile (e.g. "G").
    pub class: String,
    /// Lanes in the drawing direction (right of the centreline, right-hand traffic)…
    pub lanes_forward: u8,
    /// …and against it (left of the centreline).
    pub lanes_backward: u8,
    /// 0 = ground, above 0 = bridge, below 0 = tunnel.
    pub level: i8,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Road {
    pub id: u32,
    pub from: u32,
    pub to: u32,
    /// From the `from` node's position to the `to` node's position.
    pub path: Vec<Seg>,
    #[serde(flatten)]
    pub props: RoadProps,
    /// The road's start is attached to some lanes of another road's end (a branch of a split or
    /// merge); its `from` node then sits on those lanes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start_slot: Option<LaneSlot>,
    /// The same for the road's end.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end_slot: Option<LaneSlot>,
    /// The outermost lane on the right of the road's direction is an added acceleration or
    /// deceleration lane (a ramp joins or leaves there): where a branch does not continue it at a
    /// road end, it tapers away (or opens) instead of ending in a kerb step, and the line next to
    /// it is a lane-drop line (P-1c).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub added_lane: bool,
    /// The taper of the added lane (metres); none: the profile's value for the road's speed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub taper_m: Option<f64>,
}

/// Some lanes of a road's end: lanes are counted from the left looking out of that end (the
/// lanes heading into the road on the left, those leaving it on the right, right-hand traffic).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LaneSlot {
    /// The road whose end it is.
    pub road: u32,
    /// Its `to` end (else its `from` end).
    pub at_end: bool,
    pub first: u8,
    pub count: u8,
}

impl LaneSlot {
    pub fn overlaps(&self, o: &LaneSlot) -> bool {
        self.road == o.road
            && self.at_end == o.at_end
            && self.first < o.first + o.count
            && o.first < self.first + self.count
    }
}

impl Road {
    /// The slot at the start (`true`) or end of the road.
    pub fn slot(&self, at_start: bool) -> Option<LaneSlot> {
        if at_start { self.start_slot } else { self.end_slot }
    }
}

/// One piece of a path: a straight line or a circular arc to `to`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Seg {
    pub to: V2,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub arc: Option<Arc>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Arc {
    pub centre: V2,
    /// Counter-clockwise (left turn) or clockwise.
    pub ccw: bool,
}

impl Seg {
    pub fn line(to: V2) -> Self {
        Seg { to, arc: None }
    }

    /// Length of this piece when it starts at `from`.
    pub fn length(&self, from: V2) -> f64 {
        match self.arc {
            None => (self.to - from).len(),
            Some(a) => arc_radius(a, from, self.to) * arc_sweep(a, from, self.to),
        }
    }

    /// The point at distance `d` from `from` along this piece.
    fn point_at(&self, from: V2, d: f64) -> V2 {
        let len = self.length(from);
        let f = if len > 1e-12 { (d / len).clamp(0.0, 1.0) } else { 0.0 };
        match self.arc {
            None => from.lerp(self.to, f),
            Some(a) => arc_point(a, from, self.to, f),
        }
    }

    /// Distance along this piece of the point closest to `q`.
    fn closest(&self, from: V2, q: V2) -> f64 {
        match self.arc {
            None => closest_on_segment(q, from, self.to) * (self.to - from).len(),
            Some(a) => {
                let sweep = arc_sweep(a, from, self.to);
                let start = from - a.centre;
                let to_q = q - a.centre;
                let mut ang = if a.ccw { start.angle_to(to_q) } else { to_q.angle_to(start) };
                if ang > sweep {
                    // Outside the arc: the nearer end.
                    let after = ang - sweep;
                    let before = TAU - ang;
                    ang = if after < before { sweep } else { 0.0 };
                }
                ang * arc_radius(a, from, self.to)
            }
        }
    }
}

fn arc_radius(a: Arc, from: V2, to: V2) -> f64 {
    ((from - a.centre).len() + (to - a.centre).len()) / 2.0
}

/// The angle swept from `from` to `to` in the arc's direction, in (0, 2π].
fn arc_sweep(a: Arc, from: V2, to: V2) -> f64 {
    let (u, v) = (from - a.centre, to - a.centre);
    let ang = if a.ccw { u.angle_to(v) } else { v.angle_to(u) };
    if ang < 1e-12 { TAU } else { ang }
}

/// The point a fraction `f` along the arc (the radius changes linearly if the ends differ
/// slightly, so the arc always meets both ends exactly).
fn arc_point(a: Arc, from: V2, to: V2, f: f64) -> V2 {
    let (u, v) = (from - a.centre, to - a.centre);
    let sweep = arc_sweep(a, from, to);
    let ang = u.y.atan2(u.x) + if a.ccw { sweep * f } else { -sweep * f };
    let r = u.len() + (v.len() - u.len()) * f;
    a.centre + V2::new(ang.cos(), ang.sin()) * r
}

/// A path that starts at `start`.
#[derive(Debug, Clone, Copy)]
pub struct PathRef<'a> {
    pub start: V2,
    pub segs: &'a [Seg],
}

impl PathRef<'_> {
    pub fn end(&self) -> V2 {
        self.segs.last().map_or(self.start, |s| s.to)
    }

    pub fn length(&self) -> f64 {
        let mut from = self.start;
        let mut total = 0.0;
        for s in self.segs {
            total += s.length(from);
            from = s.to;
        }
        total
    }

    /// The path as points: lines by their ends, arcs in short pieces.
    pub fn sample(&self) -> Vec<V2> {
        let mut out = vec![self.start];
        let mut from = self.start;
        for s in self.segs {
            if let Some(a) = s.arc {
                let sweep = arc_sweep(a, from, s.to);
                let len = s.length(from);
                let steps = ((sweep / ARC_STEP_RAD).ceil()).max((len / ARC_STEP_M).ceil()).max(1.0) as usize;
                for k in 1..steps {
                    out.push(arc_point(a, from, s.to, k as f64 / steps as f64));
                }
            }
            out.push(s.to);
            from = s.to;
        }
        out
    }

    /// The point at distance `d` along the path.
    pub fn point_at(&self, d: f64) -> V2 {
        let mut from = self.start;
        let mut left = d;
        for s in self.segs {
            let len = s.length(from);
            if left <= len {
                return s.point_at(from, left);
            }
            left -= len;
            from = s.to;
        }
        self.end()
    }

    /// Distance along the path of the point closest to `q`, and that point.
    pub fn closest(&self, q: V2) -> (f64, V2) {
        let mut from = self.start;
        let mut acc = 0.0;
        let mut best = (0.0, self.start, (self.start - q).len());
        for s in self.segs {
            let d = s.closest(from, q);
            let p = s.point_at(from, d);
            let dist = (p - q).len();
            if dist < best.2 {
                best = (acc + d, p, dist);
            }
            acc += s.length(from);
            from = s.to;
        }
        (best.0, best.1)
    }

    /// The path cut at distance `d`: the pieces before and after, and the cut point.
    pub fn split(&self, d: f64) -> (Vec<Seg>, V2, Vec<Seg>) {
        let mut before = Vec::new();
        let mut from = self.start;
        let mut left = d;
        for (k, s) in self.segs.iter().enumerate() {
            let len = s.length(from);
            if left < len || k + 1 == self.segs.len() {
                let mid = s.point_at(from, left);
                before.push(Seg { to: mid, arc: s.arc });
                let mut after = vec![Seg { to: s.to, arc: s.arc }];
                after.extend_from_slice(&self.segs[k + 1..]);
                return (before, mid, after);
            }
            before.push(*s);
            left -= len;
            from = s.to;
        }
        (before, self.end(), Vec::new())
    }
}

/// The same path walked from its end to its start.
pub fn reverse_path(start: V2, segs: &[Seg]) -> Vec<Seg> {
    let mut points = vec![start];
    points.extend(segs.iter().map(|s| s.to));
    (0..segs.len())
        .rev()
        .map(|k| Seg { to: points[k], arc: segs[k].arc.map(|a| Arc { centre: a.centre, ccw: !a.ccw }) })
        .collect()
}

/// A smooth path through the clicked points: straight lines between them, and at every inner
/// point the largest circular curve that fits (a curve may use half of a line shared with
/// another curve, or all of a line to an end). With three points this is one even curve.
pub fn path_through(points: &[V2]) -> Vec<Seg> {
    let n = points.len();
    if n < 2 {
        return Vec::new();
    }
    let mut segs = Vec::new();
    let mut last = points[0];
    for i in 1..n - 1 {
        let (p, c, q) = (points[i - 1], points[i], points[i + 1]);
        let (din, dout) = ((c - p).norm(), (q - c).norm());
        let turn = din.cross(dout).atan2(din.dot(dout));
        if turn.abs() < 0.5_f64.to_radians() || din.len() < 0.5 || dout.len() < 0.5 {
            segs.push(Seg::line(c));
            last = c;
            continue;
        }
        let share = |a: usize, b: usize| {
            let len = (points[b] - points[a]).len();
            if a == 0 || b == n - 1 { len } else { len / 2.0 }
        };
        // The line before may already be partly used by the previous curve.
        let t = share(i - 1, i).min((c - last).len()).min(share(i, i + 1));
        if t < 0.05 {
            segs.push(Seg::line(c));
            last = c;
            continue;
        }
        let r = t / (turn.abs() / 2.0).tan();
        let t1 = c - din * t;
        let t2 = c + dout * t;
        let side = if turn > 0.0 { din.left() } else { -din.left() };
        if (t1 - last).len() > 1e-6 {
            segs.push(Seg::line(t1));
        }
        segs.push(Seg { to: t2, arc: Some(Arc { centre: t1 + side * r, ccw: turn > 0.0 }) });
        last = t2;
    }
    if segs.is_empty() || (points[n - 1] - last).len() > 1e-6 {
        segs.push(Seg::line(points[n - 1]));
    }
    segs
}

impl RoadModel {
    pub fn node(&self, id: u32) -> Option<&Node> {
        self.nodes.iter().find(|n| n.id == id)
    }

    pub fn road(&self, id: u32) -> Option<&Road> {
        self.roads.iter().find(|r| r.id == id)
    }

    pub fn path<'a>(&self, road: &'a Road) -> PathRef<'a> {
        PathRef { start: self.node(road.from).map_or(V2::default(), |n| n.at), segs: &road.path }
    }

    pub(crate) fn new_id(&mut self) -> u32 {
        let id = self.next_id.max(1);
        self.next_id = id + 1;
        id
    }

    /// Every lane slot in use: (branch road, branch end is its start, slot).
    pub fn slots(&self) -> Vec<(u32, bool, LaneSlot)> {
        self.roads
            .iter()
            .flat_map(|r| [(r.id, true, r.start_slot), (r.id, false, r.end_slot)])
            .filter_map(|(id, start, slot)| slot.map(|s| (id, start, s)))
            .collect()
    }

    /// Does a node take part in a lane split or merge (a trunk end with branches, or a branch
    /// end)? Such nodes are never snapped or merged by tidying.
    pub fn is_slot_node(&self, node: u32) -> bool {
        self.roads.iter().any(|r| (r.start_slot.is_some() && r.from == node) || (r.end_slot.is_some() && r.to == node))
            || self
                .slots()
                .iter()
                .any(|(_, _, s)| self.road(s.road).is_some_and(|t| (if s.at_end { t.to } else { t.from }) == node))
    }

    /// Number of road ends at each node.
    pub fn degree(&self, node: u32) -> usize {
        self.roads.iter().map(|r| usize::from(r.from == node) + usize::from(r.to == node)).sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: V2, b: V2) -> bool {
        (a - b).len() < 1e-9
    }

    #[test]
    fn a_quarter_arc_has_the_right_length_and_points() {
        let segs = [Seg { to: V2::new(0.0, 10.0), arc: Some(Arc { centre: V2::default(), ccw: true }) }];
        let p = PathRef { start: V2::new(10.0, 0.0), segs: &segs };
        assert!((p.length() - 10.0 * std::f64::consts::FRAC_PI_2).abs() < 1e-9);
        let mid = p.point_at(p.length() / 2.0);
        assert!((mid.len() - 10.0).abs() < 1e-9 && (mid.x - mid.y).abs() < 1e-9);
        let (d, q) = p.closest(V2::new(20.0, 20.0));
        assert!((d - p.length() / 2.0).abs() < 1e-9 && close(q, mid));
        let pts = p.sample();
        assert!(pts.len() > 10 && close(pts[pts.len() - 1], V2::new(0.0, 10.0)));
    }

    #[test]
    fn splitting_keeps_the_shape() {
        let segs = path_through(&[V2::new(0.0, 0.0), V2::new(50.0, 0.0), V2::new(50.0, 50.0)]);
        let p = PathRef { start: V2::new(0.0, 0.0), segs: &segs };
        let len = p.length();
        let (a, mid, b) = p.split(len * 0.3);
        let pa = PathRef { start: V2::new(0.0, 0.0), segs: &a };
        let pb = PathRef { start: mid, segs: &b };
        assert!((pa.length() + pb.length() - len).abs() < 1e-6);
        assert!(close(pb.end(), V2::new(50.0, 50.0)));
        assert!(close(pa.point_at(len * 0.2), p.point_at(len * 0.2)));
        assert!((pb.point_at(len * 0.4) - p.point_at(len * 0.7)).len() < 1e-6);
    }

    #[test]
    fn three_points_make_one_even_curve_tangent_to_both_lines() {
        let segs = path_through(&[V2::new(0.0, 0.0), V2::new(40.0, 0.0), V2::new(40.0, 40.0)]);
        // The whole of both lines is used: one arc from start to end.
        assert_eq!(segs.len(), 1);
        let arc = segs[0].arc.unwrap();
        assert!(arc.ccw && close(arc.centre, V2::new(0.0, 40.0)));
    }

    #[test]
    fn reversing_twice_gives_the_same_path() {
        let segs = path_through(&[V2::new(0.0, 0.0), V2::new(30.0, 5.0), V2::new(60.0, -20.0), V2::new(90.0, 0.0)]);
        let rev = reverse_path(V2::new(0.0, 0.0), &segs);
        let back = reverse_path(V2::new(90.0, 0.0), &rev);
        assert_eq!(back.len(), segs.len());
        for (a, b) in back.iter().zip(&segs) {
            assert!(close(a.to, b.to) && a.arc.map(|x| x.ccw) == b.arc.map(|x| x.ccw));
        }
    }
}
