//! Chains: roads joined end to end through every node where only two road ends meet, so a road
//! that was split (for a lane change, or because it was drawn in parts) is drawn as one
//! continuous surface. Each chain gets its centreline, its cross-section along the way (shoulders,
//! lanes, inner strips and median from the class's design values, with smooth tapers where they
//! change) and its two outer edges.

use crate::geom::{V2, cumulative, smoothstep};
use crate::model::RoadModel;
use crate::style::Style;
use std::collections::HashMap;

/// Inside a taper the edges are sampled at least this often, so they stay smooth.
const TAPER_STEP_M: f64 = 1.0;
/// Side offsets are lengthened at bends so the edges stay parallel, but at most this much.
const MAX_MITER: f64 = 2.5;
/// Bent road ends are drawn in this many pieces.
const BEND_STEPS: usize = 16;
/// A branch's turn may go this far (degrees) past the drawn angle before heading to the drawn line.
const TURN_OVERSHOOT_DEG: f64 = 12.0;
/// Points of a reshaped road end closer than this (metres) are merged.
const MIN_PIECE_M: f64 = 0.01;

/// One road's stretch of a chain.
#[derive(Debug, Clone, Copy)]
pub struct Piece {
    pub road: u32,
    pub class: u8,
    pub level: i8,
    /// Lanes left and right of the chain's direction.
    pub left: u8,
    pub right: u8,
    pub s0: f64,
    pub s1: f64,
    /// The outermost lane on the chain's right (left) is an added acceleration or deceleration
    /// lane (see Road::added_lane).
    pub added_right: bool,
    pub added_left: bool,
}

/// Widths across a road from its left edge to its right edge (in the chain's direction), metres.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Section {
    pub shoulder_l: f64,
    pub lanes_l: f64,
    pub inner_l: f64,
    pub median: f64,
    pub inner_r: f64,
    pub lanes_r: f64,
    pub shoulder_r: f64,
    /// Width of one lane.
    pub lane_w: f64,
}

impl Section {
    pub fn of(style: &Style, class: u8, left: u8, right: u8) -> Section {
        let c = style.class(class);
        let lw = c.lane_width_m;
        let (l, r) = (f64::from(left) * lw, f64::from(right) * lw);
        if c.dual(left, right) {
            Section {
                shoulder_l: c.shoulder_m,
                lanes_l: l,
                inner_l: c.inner_shoulder_m,
                median: c.median_m,
                inner_r: c.inner_shoulder_m,
                lanes_r: r,
                shoulder_r: c.shoulder_m,
                lane_w: lw,
            }
        } else if left == 0 || right == 0 {
            // One-way: the strip on the traffic's left is the narrower inner one (as on each
            // carriageway of a dual road) where the class has one.
            let inner = if c.inner_shoulder_m > 0.0 { c.inner_shoulder_m } else { c.shoulder_m };
            let (sl, sr) = if right > 0 { (inner, c.shoulder_m) } else { (c.shoulder_m, inner) };
            Section { shoulder_l: sl, lanes_l: l, lanes_r: r, shoulder_r: sr, lane_w: lw, ..Section::default() }
        } else {
            Section {
                shoulder_l: c.shoulder_m,
                lanes_l: l,
                lanes_r: r,
                shoulder_r: c.shoulder_m,
                lane_w: lw,
                ..Section::default()
            }
        }
    }

    fn parts(&self) -> [f64; 8] {
        [
            self.shoulder_l,
            self.lanes_l,
            self.inner_l,
            self.median,
            self.inner_r,
            self.lanes_r,
            self.shoulder_r,
            self.lane_w,
        ]
    }

    fn from_parts(p: [f64; 8]) -> Section {
        Section {
            shoulder_l: p[0],
            lanes_l: p[1],
            inner_l: p[2],
            median: p[3],
            inner_r: p[4],
            lanes_r: p[5],
            shoulder_r: p[6],
            lane_w: p[7],
        }
    }

    /// The same section seen in the opposite direction.
    pub fn mirrored(&self) -> Section {
        Section {
            shoulder_l: self.shoulder_r,
            lanes_l: self.lanes_r,
            inner_l: self.inner_r,
            median: self.median,
            inner_r: self.inner_l,
            lanes_r: self.lanes_l,
            shoulder_r: self.shoulder_l,
            lane_w: self.lane_w,
        }
    }

    pub fn lerp(&self, o: &Section, f: f64) -> Section {
        let (a, b) = (self.parts(), o.parts());
        Section::from_parts(std::array::from_fn(|i| a[i] + (b[i] - a[i]) * f))
    }

    pub fn total(&self) -> f64 {
        self.parts()[..7].iter().sum()
    }

    /// Offsets (left positive, from the middle of the road) of the boundaries: left edge,
    /// left lanes' outer edge, left lanes' inner edge, median left, median right, right lanes'
    /// inner edge, right lanes' outer edge, right edge.
    pub fn offsets(&self) -> [f64; 8] {
        let p = self.parts();
        let mut o = [0.0; 8];
        o[0] = self.total() / 2.0;
        for i in 0..7 {
            o[i + 1] = o[i] - p[i];
        }
        o
    }

    /// The width change between two sections for the taper length: the change of the whole width,
    /// or the largest sideways move of any boundary if that is more.
    fn shift(&self, o: &Section) -> f64 {
        let (a, b) = (self.offsets(), o.offsets());
        (0..8).map(|i| (a[i] - b[i]).abs()).fold((self.total() - o.total()).abs(), f64::max)
    }
}

/// A cross-section change between two pieces, drawn on the wider piece.
#[derive(Debug, Clone, Copy)]
struct Taper {
    /// Where the pieces meet.
    at: f64,
    /// The taper runs from `at` this far (negative: backwards, on the piece before).
    len: f64,
    /// The other piece's section (at `at`).
    from: Section,
}

/// The end of a chain.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum End {
    /// A node where only this road ends.
    DeadEnd(u32),
    /// A node where three or more road ends meet.
    Junction(u32),
    /// A road end that splits into branches attached to some of its lanes (see `split`).
    Split(u32),
    /// A branch attached to some lanes of another road's end.
    Branch(u32),
}

impl End {
    pub fn node(self) -> u32 {
        match self {
            End::DeadEnd(n) | End::Junction(n) | End::Split(n) | End::Branch(n) => n,
        }
    }
}

pub struct Chain {
    pub pts: Vec<V2>,
    pub s: Vec<f64>,
    pub pieces: Vec<Piece>,
    sections: Vec<Section>,
    tapers: Vec<Taper>,
    /// A loop with no ends (e.g. a roundabout ring with no roads joining it).
    pub closed: bool,
    pub start: Option<End>,
    pub end: Option<End>,
    /// Per point: side offset direction (left normal, lengthened at bends).
    pub miter: Vec<V2>,
    /// Per point: half of the road width.
    pub hw: Vec<f64>,
    /// Per point: left and right edge.
    pub left: Vec<V2>,
    pub right: Vec<V2>,
    /// Per point: an edge was held in place here (a bend tighter than the road is wide), so
    /// lines that would leave the surface are not drawn.
    pub held: Vec<bool>,
}

impl Chain {
    pub fn length(&self) -> f64 {
        self.s.last().copied().unwrap_or(0.0)
    }

    /// Segment index and fraction for distance `s`.
    fn locate(&self, s: f64) -> (usize, f64) {
        let n = self.pts.len();
        let k = self.s.partition_point(|&x| x <= s).clamp(1, n - 1) - 1;
        let span = self.s[k + 1] - self.s[k];
        (k, if span > 1e-12 { ((s - self.s[k]) / span).clamp(0.0, 1.0) } else { 0.0 })
    }

    pub fn centre_at(&self, s: f64) -> V2 {
        let (k, f) = self.locate(s);
        self.pts[k].lerp(self.pts[k + 1], f)
    }

    pub fn left_at(&self, s: f64) -> V2 {
        let (k, f) = self.locate(s);
        self.left[k].lerp(self.left[k + 1], f)
    }

    pub fn right_at(&self, s: f64) -> V2 {
        let (k, f) = self.locate(s);
        self.right[k].lerp(self.right[k + 1], f)
    }

    pub fn miter_at(&self, s: f64) -> V2 {
        let (k, f) = self.locate(s);
        self.miter[k].lerp(self.miter[k + 1], f)
    }

    /// Direction of travel along the chain at `s`.
    pub fn dir_at(&self, s: f64) -> V2 {
        let (k, _) = self.locate(s);
        (self.pts[k + 1] - self.pts[k]).norm()
    }

    /// Is an edge held in place (see `held`) next to distance `s`?
    pub fn held_at(&self, s: f64) -> bool {
        let (k, _) = self.locate(s);
        self.held[k] || self.held[k + 1]
    }

    pub fn piece_index(&self, s: f64) -> usize {
        self.pieces.partition_point(|p| p.s1 <= s).min(self.pieces.len() - 1)
    }

    pub fn piece_at(&self, s: f64) -> &Piece {
        &self.pieces[self.piece_index(s)]
    }

    /// The cross-section at `s`, and whether it is steady (not in a taper).
    pub fn section_at(&self, s: f64) -> (Section, bool) {
        let mut sec = self.sections[self.piece_index(s)];
        let mut steady = true;
        for t in &self.tapers {
            let d = (s - t.at) / t.len;
            if (0.0..1.0).contains(&d) {
                sec = t.from.lerp(&sec, smoothstep(d));
                steady = false;
            }
        }
        (sec, steady)
    }

    /// The road end (start or end) begins with the cross-section `from` (in the chain's
    /// direction) and tapers to its own over `len` metres (at most 90 % of the road).
    pub fn taper_end(&mut self, at_start: bool, from: Section, len: f64) {
        let len = len.min(self.length() * 0.9).max(0.5);
        let total = self.length();
        self.tapers.push(Taper {
            at: if at_start { 0.0 } else { total },
            len: if at_start { len } else { -len },
            from,
        });
        finish(self);
    }

    /// The section a piece would have without tapers.
    pub fn piece_section(&self, index: usize) -> Section {
        self.sections[index]
    }

    /// Half the road width at `s`.
    pub fn half_width_at(&self, s: f64) -> f64 {
        self.section_at(s).0.total() / 2.0
    }

    /// Re-shapes the first (`at_start`) or last `len` metres so the road leaves its end node in
    /// direction `dir` (pointing away from the node) and joins its old line smoothly.
    pub fn bend_end(&mut self, at_start: bool, dir: V2, len: f64) {
        let node = if at_start { self.pts[0] } else { self.pts[self.pts.len() - 1] };
        self.bend_end_from(at_start, node, dir, len, 1.0 / 3.0, 0.45);
    }

    /// A branch leaving its trunk: the road end moves to `from`, leaves along `dir` and turns on a
    /// circular arc of at most `radius_m` into a straight line to the end of the road's first
    /// straight stretch (never swinging out and back, whatever the angle). Returns false (and
    /// changes nothing) when the road's start is not straight enough for that.
    /// `lead_m`: a straight stretch along `dir` before the turn (so it happens clear of a junction).
    #[allow(clippy::too_many_arguments)]
    pub fn turn_end_from(
        &mut self,
        at_start: bool,
        from: V2,
        dir: V2,
        lead_m: f64,
        radius_m: f64,
        min_radius_m: f64,
    ) -> bool {
        let total = self.length();
        // Work looking out of the road end: the points from that end inwards.
        let pts: Vec<V2> = if at_start { self.pts.clone() } else { self.pts.iter().rev().copied().collect() };
        if pts.len() < 2 || total < 1.0 {
            return false;
        }
        // The first straight stretch ends where the line turns by more than half a degree, or at
        // the first point where one road hands over to the next (each keeps its own points).
        let work_s = cumulative(&pts);
        let boundary = |d: f64| {
            self.pieces.iter().any(|p| {
                let b = if at_start { p.s1 } else { total - p.s0 };
                b < total - 1e-6 && (b - d).abs() < 1e-6
            })
        };
        let first = (pts[1] - pts[0]).norm();
        let mut j = 1;
        while j + 1 < pts.len()
            && !boundary(work_s[j])
            && (pts[j + 1] - pts[j]).norm().dot(first) > 0.5_f64.to_radians().cos()
        {
            j += 1;
        }
        let q = pts[j];
        let s_q: f64 = pts[..=j].windows(2).map(|w| (w[1] - w[0]).len()).sum();
        let mut curve = vec![from];
        if lead_m > 0.0 {
            if lead_m > 0.6 * (q - from).len() {
                return false;
            }
            curve.push(from + dir * lead_m);
        }
        let from = curve[curve.len() - 1];
        let v = q - from;
        let side = if dir.cross(v) >= 0.0 { 1.0 } else { -1.0 };
        let n = dir.left() * side;
        let vn = v.dot(n);
        if vn > 1e-6 {
            // The turn as drawn; the arc may turn a little further (it ends beside the drawn line
            // and heads back to q), never so far that the road swings out and back.
            let drawn = dir.angle_to(v).min(v.angle_to(dir));
            let max_sweep = drawn + TURN_OVERSHOOT_DEG.to_radians();
            // The largest radius that still leaves a tangent from the arc to q.
            let mut r = radius_m.min(0.8 * v.dot(v) / (2.0 * vn));
            let arc = |r: f64| {
                let c = from + n * r;
                let w = q - c;
                let beta = (r / w.len()).acos();
                let ang = w.y.atan2(w.x);
                let at = |a: f64| c + V2::new(a.cos(), a.sin()) * r;
                // The tangent point whose direction of travel heads to q.
                let t = [ang + beta, ang - beta]
                    .into_iter()
                    .map(at)
                    .find(|&t| (t - c).left().dot(q - t) * side > 0.0)
                    .unwrap_or_else(|| at(ang));
                let sweep = if side > 0.0 { (from - c).angle_to(t - c) } else { (t - c).angle_to(from - c) };
                (c, sweep)
            };
            while r > min_radius_m && arc(r).1 > max_sweep {
                r = (r * 0.85).max(min_radius_m);
            }
            if r < 1.0 {
                return false;
            }
            let (c, sweep) = arc(r);
            if sweep > max_sweep.max(std::f64::consts::FRAC_PI_6) * 1.5 {
                return false;
            }
            let at = |a: f64| c + V2::new(a.cos(), a.sin()) * r;
            let steps = ((sweep / 3.0_f64.to_radians()).max(sweep * r / 1.5)).ceil().max(1.0) as usize;
            let a0 = (from - c).y.atan2((from - c).x);
            // A tiny first piece exactly along `dir`, so the end's cross-section is square to it.
            if curve.len() == 1 {
                curve.push(from + dir * 0.02);
            }
            curve.extend((1..=steps).map(|k| at(a0 + side * sweep * k as f64 / steps as f64)));
        }
        // The arc may end right at q: no tiny last piece (its edges would point anywhere).
        if (q - curve[curve.len() - 1]).len() < MIN_PIECE_M && curve.len() > 1 {
            curve.pop();
        }
        curve.push(q);
        let new_len: f64 = curve.windows(2).map(|w| (w[1] - w[0]).len()).sum();
        let mut out: Vec<V2> = curve;
        out.extend(&pts[j + 1..]);
        out.dedup_by(|a, b| (*a - *b).len() < MIN_PIECE_M);
        if !at_start {
            out.reverse();
        }
        // Distances along the old line move with the new length of the replaced part.
        let delta = new_len - s_q;
        let map = |s: f64| {
            if at_start {
                if s <= s_q { s * new_len / s_q } else { s + delta }
            } else if s >= total - s_q {
                total - s_q + (s - (total - s_q)) * new_len / s_q
            } else {
                s
            }
        };
        for p in &mut self.pieces {
            p.s0 = map(p.s0);
            p.s1 = map(p.s1);
        }
        for t in &mut self.tapers {
            let end = map(t.at + t.len);
            t.at = map(t.at);
            t.len = end - t.at;
        }
        self.pts = out;
        self.s = cumulative(&self.pts);
        finish(self);
        true
    }

    /// Like `bend_end`, but the road end also moves to `from` (a branch starting exactly on the
    /// lanes it is attached to).
    /// `along` is the share of `len` the curve keeps heading along `dir` (its first handle), and
    /// the bend takes at most `share` of the road.
    pub fn bend_end_from(&mut self, at_start: bool, from: V2, dir: V2, len: f64, along: f64, share: f64) {
        let total = self.length();
        let len = len.min(total * share);
        if len < 0.5 {
            return;
        }
        let (node, q, tq) = if at_start {
            (from, self.centre_at(len), self.dir_at(len))
        } else {
            (from, self.centre_at(total - len), -self.dir_at(total - len - 1e-9))
        };
        // Cubic curve from the node (leaving along `dir`) to the old line (along its direction).
        let k = len / 3.0;
        let (p0, p1, p2, p3) = (node, node + dir * (len * along), q - tq * k, q);
        let mut curve: Vec<V2> = (0..=BEND_STEPS)
            .map(|i| {
                let t = i as f64 / BEND_STEPS as f64;
                let u = 1.0 - t;
                p0 * (u * u * u) + p1 * (3.0 * u * u * t) + p2 * (3.0 * u * t * t) + p3 * (t * t * t)
            })
            .collect();
        // A tiny first piece exactly along `dir`, so the road's end cross-section is square to it
        // (a branch then starts exactly on its lanes).
        curve.insert(1, p0 + dir * (len * 0.002).min(0.05));
        let new_len: f64 = curve.windows(2).map(|w| (w[1] - w[0]).len()).sum();
        let mut pts: Vec<V2> = Vec::with_capacity(self.pts.len() + BEND_STEPS);
        if at_start {
            pts.extend(&curve);
            pts.extend(self.pts.iter().zip(&self.s).filter(|&(_, &s)| s > len + 1e-6).map(|(&p, _)| p));
        } else {
            pts.extend(self.pts.iter().zip(&self.s).filter(|&(_, &s)| s < total - len - 1e-6).map(|(&p, _)| p));
            pts.extend(curve.iter().rev());
        }
        // Distances along the old line move with the new length of the bent part.
        let delta = new_len - len;
        let map = |s: f64| {
            if at_start {
                if s <= len { s * new_len / len } else { s + delta }
            } else if s >= total - len {
                total - len + (s - (total - len)) * new_len / len
            } else {
                s
            }
        };
        for p in &mut self.pieces {
            p.s0 = map(p.s0);
            p.s1 = map(p.s1);
        }
        for t in &mut self.tapers {
            let end = map(t.at + t.len);
            t.at = map(t.at);
            t.len = end - t.at;
        }
        self.pts = pts;
        self.s = cumulative(&self.pts);
        finish(self);
    }
}

/// Builds the chains of the whole model.
pub fn chains(model: &RoadModel, style: &Style) -> Vec<Chain> {
    let mut ends: HashMap<u32, Vec<(usize, bool)>> = HashMap::new();
    for (i, r) in model.roads.iter().enumerate() {
        ends.entry(r.from).or_default().push((i, true));
        ends.entry(r.to).or_default().push((i, false));
    }
    let degree = |n: u32| ends.get(&n).map_or(0, Vec::len);
    let end_kind = |n: u32| if degree(n) == 1 { End::DeadEnd(n) } else { End::Junction(n) };
    let mut used = vec![false; model.roads.len()];
    let mut out = Vec::new();

    // Walks along road `ri` (forward = from its start) until a node that is not a simple
    // continuation; returns the roads in order and the last node.
    let walk = |used: &mut Vec<bool>, ri: usize, forward: bool| {
        let mut seq = Vec::new();
        let (mut ri, mut forward) = (ri, forward);
        loop {
            used[ri] = true;
            seq.push((ri, forward));
            let r = &model.roads[ri];
            let next = if forward { r.to } else { r.from };
            if degree(next) != 2 {
                return (seq, next);
            }
            let arrival = (ri, !forward);
            let Some(&(nri, nstart)) = ends[&next].iter().find(|&&e| e != arrival) else {
                return (seq, next);
            };
            if used[nri] {
                return (seq, next);
            }
            ri = nri;
            forward = nstart;
        }
    };

    let mut starts: Vec<u32> = ends.keys().copied().filter(|&n| degree(n) != 2).collect();
    starts.sort_unstable();
    for node in starts {
        for &(ri, at_start) in &ends[&node] {
            if used[ri] {
                continue;
            }
            let (seq, last) = walk(&mut used, ri, at_start);
            if let Some(c) = make_chain(model, style, &seq, Some(end_kind(node)), Some(end_kind(last)), false) {
                out.push(c);
            }
        }
    }
    // What is left are loops through nodes with two road ends each.
    for ri in 0..model.roads.len() {
        if used[ri] {
            continue;
        }
        let (seq, _) = walk(&mut used, ri, true);
        if let Some(c) = make_chain(model, style, &seq, None, None, true) {
            out.push(c);
        }
    }
    out
}

fn make_chain(
    model: &RoadModel,
    style: &Style,
    seq: &[(usize, bool)],
    start: Option<End>,
    end: Option<End>,
    closed: bool,
) -> Option<Chain> {
    let mut pts: Vec<V2> = Vec::new();
    let mut meta = Vec::new();
    for &(ri, forward) in seq {
        let r = &model.roads[ri];
        let mut p = model.path(r).sample();
        if !forward {
            p.reverse();
        }
        if pts.is_empty() {
            pts.extend(p);
        } else {
            pts.extend(p.into_iter().skip(1));
        }
        let class = style.class_index(&r.props.class);
        let (left, right) = if forward {
            (r.props.lanes_backward, r.props.lanes_forward)
        } else {
            (r.props.lanes_forward, r.props.lanes_backward)
        };
        meta.push((r.id, class, r.props.level, left, right, r.added_lane && forward, r.added_lane && !forward));
    }
    pts.dedup_by(|a, b| (*a - *b).len() < 1e-6);
    if pts.len() < 2 {
        return None;
    }
    // The joints: the point nearest each road's first node.
    let mut joints: Vec<usize> = Vec::with_capacity(seq.len());
    for (k, &(ri, forward)) in seq.iter().enumerate() {
        if k == 0 {
            joints.push(0);
            continue;
        }
        let r = &model.roads[ri];
        let node = if forward { r.from } else { r.to };
        let at = model.node(node).map_or(V2::default(), |n| n.at);
        let from = joints[k - 1];
        let j = (from..pts.len()).min_by(|&a, &b| (pts[a] - at).len().total_cmp(&(pts[b] - at).len())).unwrap_or(from);
        joints.push(j);
    }

    // Round the corners where two roads meet at an angle.
    let mut rounded: Vec<V2> = Vec::with_capacity(pts.len());
    let mut new_joints = vec![0usize; joints.len()];
    let mut next_joint = 1;
    for (i, &p) in pts.iter().enumerate() {
        let here = next_joint;
        while next_joint < joints.len() && joints[next_joint] == i {
            next_joint += 1;
        }
        let is_joint = next_joint > here;
        if is_joint && i > 0 && i + 1 < pts.len() {
            let radius = |k: usize| style.class(meta[k].1).curve_radius_m;
            let r = radius(here - 1).min(radius(here));
            let arc = round_corner(pts[i - 1], p, pts[i + 1], r);
            let mid = rounded.len() + arc.len() / 2;
            rounded.extend(arc);
            new_joints[here..next_joint].fill(mid);
        } else {
            new_joints[here..next_joint].fill(rounded.len());
            rounded.push(p);
        }
    }
    let last = rounded.len().saturating_sub(1);
    new_joints[next_joint..].fill(last);
    let pts = rounded;
    let s = cumulative(&pts);
    let total = *s.last().unwrap_or(&0.0);
    if total < 1e-3 {
        return None;
    }
    let mut pieces: Vec<Piece> = meta
        .iter()
        .enumerate()
        .map(|(k, &(road, class, level, left, right, added_right, added_left))| Piece {
            road,
            class,
            level,
            left,
            right,
            added_right,
            added_left,
            s0: s[new_joints[k]],
            s1: if k + 1 < meta.len() { s[new_joints[k + 1]] } else { total },
        })
        .collect();
    pieces.retain(|p| p.s1 > p.s0 + 1e-9);
    if pieces.is_empty() {
        return None;
    }
    let sections: Vec<Section> = pieces.iter().map(|p| Section::of(style, p.class, p.left, p.right)).collect();

    // Tapers where the cross-section changes, on the wider piece.
    let mut tapers = Vec::new();
    let changes: Vec<usize> = (0..pieces.len().saturating_sub(1)).filter(|&k| sections[k] != sections[k + 1]).collect();
    let mut room_users = vec![0usize; pieces.len()];
    let wider = |k: usize| if sections[k].total() > sections[k + 1].total() { k } else { k + 1 };
    for &k in &changes {
        room_users[wider(k)] += 1;
    }
    for &k in &changes {
        let w = wider(k);
        let other = if w == k { k + 1 } else { k };
        let room = (pieces[w].s1 - pieces[w].s0) / room_users[w].max(1) as f64;
        let ratio = style.class(pieces[w].class).taper_ratio;
        let len = (ratio * sections[k].shift(&sections[k + 1])).min(room * 0.9).max(0.5);
        tapers.push(Taper { at: pieces[k].s1, len: if w == k { -len } else { len }, from: sections[other] });
    }

    let mut chain = Chain {
        pts,
        s,
        pieces,
        sections,
        tapers,
        closed,
        start,
        end,
        miter: Vec::new(),
        hw: Vec::new(),
        left: Vec::new(),
        right: Vec::new(),
        held: Vec::new(),
    };
    finish(&mut chain);
    Some(chain)
}

/// Taper points, miters and edges (after the centreline is final).
fn finish(c: &mut Chain) {
    densify_tapers(c);
    edges(c);
}

/// The corner at `b` (between `a` and `c`) replaced by a circular curve of radius `r`, shortened
/// so it uses at most 45 % of either neighbouring line.
fn round_corner(a: V2, b: V2, c: V2, r: f64) -> Vec<V2> {
    let (din, dout) = ((b - a).norm(), (c - b).norm());
    let turn = din.cross(dout).atan2(din.dot(dout));
    if turn.abs() < 1f64.to_radians() {
        return vec![b];
    }
    let room = 0.45 * (b - a).len().min((c - b).len());
    let t = (r * (turn.abs() / 2.0).tan()).min(room);
    let r = t / (turn.abs() / 2.0).tan();
    let t1 = b - din * t;
    let side = if turn > 0.0 { din.left() } else { -din.left() };
    let centre = t1 + side * r;
    let steps = ((turn.abs() / 3f64.to_radians()).ceil() as usize).max(2);
    let a0 = (t1 - centre).y.atan2((t1 - centre).x);
    (0..=steps)
        .map(|k| {
            let ang = a0 + turn * k as f64 / steps as f64;
            centre + V2::new(ang.cos(), ang.sin()) * r
        })
        .collect()
}

/// Adds points inside tapers (and exactly at their ends), so the edges follow the smooth width.
fn densify_tapers(c: &mut Chain) {
    if c.tapers.is_empty() {
        return;
    }
    let mut wanted: Vec<f64> = Vec::new();
    for t in &c.tapers {
        let (a, b) = if t.len > 0.0 { (t.at, t.at + t.len) } else { (t.at + t.len, t.at) };
        let steps = ((b - a) / TAPER_STEP_M).ceil().max(1.0) as usize;
        wanted.extend((0..=steps).map(|k| a + (b - a) * k as f64 / steps as f64));
    }
    let mut extra: Vec<(f64, V2)> = wanted
        .into_iter()
        .filter(|&s| s > 1e-6 && s < c.length() - 1e-6 && !c.s.iter().any(|&x| (x - s).abs() < 1e-6))
        .map(|s| (s, c.centre_at(s)))
        .collect();
    extra.sort_by(|a, b| a.0.total_cmp(&b.0));
    extra.dedup_by(|a, b| (a.0 - b.0).abs() < 1e-6);
    let mut pts = Vec::with_capacity(c.pts.len() + extra.len());
    let mut s = Vec::with_capacity(pts.capacity());
    let mut e = extra.into_iter().peekable();
    for (k, &p) in c.pts.iter().enumerate() {
        while let Some(&(se, pe)) = e.peek() {
            if se < c.s[k] {
                pts.push(pe);
                s.push(se);
                e.next();
            } else {
                break;
            }
        }
        pts.push(p);
        s.push(c.s[k]);
    }
    c.pts = pts;
    c.s = s;
}

/// Miters, half widths and edges per point.
fn edges(c: &mut Chain) {
    let n = c.pts.len();
    let normal = |k: usize| (c.pts[k + 1] - c.pts[k]).norm().left();
    let mut miter = Vec::with_capacity(n);
    for k in 0..n {
        let (prev, next) = if c.closed {
            // The last point repeats the first.
            let prev = if k == 0 { normal(n - 2) } else { normal(k - 1) };
            let next = if k == n - 1 { normal(0) } else { normal(k) };
            (prev, next)
        } else {
            (normal(k.saturating_sub(1).min(n - 2)), normal(k.min(n - 2)))
        };
        let sum = prev + next;
        let m = if sum.len() < 1e-9 {
            next
        } else {
            let b = sum.norm();
            let cos = b.dot(next).max(1.0 / MAX_MITER);
            b * (1.0 / cos)
        };
        miter.push(m);
    }
    let mut hw = Vec::with_capacity(n);
    let mut left = Vec::with_capacity(n);
    let mut right = Vec::with_capacity(n);
    for ((&p, &s), &m) in c.pts.iter().zip(&c.s).zip(&miter) {
        let h = c.half_width_at(s);
        hw.push(h);
        left.push(p + m * h);
        right.push(p - m * h);
    }
    // On the inside of a bend tighter than the road is wide the offset edge would run backwards
    // (fold over); there it stays put until the road has turned past it.
    let mut held = vec![false; n];
    for edge in [&mut left, &mut right] {
        for k in 1..n {
            let dir = c.pts[k] - c.pts[k - 1];
            if dir.len() < 1e-9 {
                continue;
            }
            let step = edge[k] - edge[k - 1];
            if step.dot(dir) < 0.0 {
                edge[k] = edge[k - 1];
                held[k] = true;
                held[k - 1] = true;
            }
        }
    }
    c.held = held;
    c.miter = miter;
    c.hw = hw;
    c.left = left;
    c.right = right;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sections_follow_the_class_rules() {
        let style = crate::tests::style();
        let g = style.class_index("G");
        let one = Section::of(&style, g, 1, 1);
        assert_eq!(one.median, 0.0);
        assert!((one.total() - (2.0 * 3.5 + 2.0 * 0.5)).abs() < 1e-9);
        let two = Section::of(&style, g, 2, 2);
        assert!(two.median > 0.0, "G with two lanes per direction is a dual carriageway");
        let a = Section::of(&style, style.class_index("A"), 2, 2);
        assert!((a.total() - (3.0 + 7.5 + 0.75 + 4.0 + 0.75 + 7.5 + 3.0)).abs() < 1e-9);
        let o = a.offsets();
        assert!((o[0] - a.total() / 2.0).abs() < 1e-9 && (o[7] + a.total() / 2.0).abs() < 1e-9);
    }
}
