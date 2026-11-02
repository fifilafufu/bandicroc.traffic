//! Editing the road model (the Sandbox tools). Every edit takes the current model and returns a
//! new one, so the UI keeps the history (undo/redo) and Rust keeps no hidden state.
//!
//! Roads join by themselves: a road that starts or ends on a node or on another road (within the
//! snap distance) joins it there, and a road that crosses another road on the same level makes a
//! junction at the crossing. A road on another level (a bridge or tunnel) passes over or under.

use crate::chain::Section;
use crate::geom::{V2, cumulative, segment_cross};
use crate::model::{Arc, LaneSlot, Node, PathRef, Road, RoadModel, RoadProps, Seg, path_through};
use crate::style::Style;
use crate::tidy::tidy;
use serde::{Deserialize, Serialize};
use tm_msg::Message;

/// Shortest road the tools create.
pub const MIN_ROAD_M: f64 = 2.0;
/// A cut this close to a road's end uses the end node instead (no tiny pieces).
pub const END_SNAP_M: f64 = 1.0;
/// Most lanes per direction.
pub const MAX_LANES: u8 = 6;
/// Lowest and highest level (tunnel, ground, bridges).
pub const MIN_LEVEL: i8 = -1;
pub const MAX_LEVEL: i8 = 2;
/// Roundabout ring radius (centreline) limits.
pub const MIN_RING_M: f64 = 8.0;
pub const MAX_RING_M: f64 = 60.0;
/// Ring nodes are added so that no ring arc turns more than this.
const MAX_RING_ARC_DEG: f64 = 100.0;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Edit {
    /// A road through the clicked points (two points: straight; three: one curve; more: a smooth
    /// line with a curve at every inner point).
    #[serde(rename_all = "camelCase")]
    AddRoad {
        points: Vec<V2>,
        props: RoadProps,
        snap_m: f64,
        /// Attach the road's start (or end) to these lanes of another road's free end: the road
        /// then starts exactly on them and continues them (its lanes follow from the slot).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        start_slot: Option<LaneSlot>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        end_slot: Option<LaneSlot>,
        /// The road's start (or end) meets the free end of a road with fewer lanes, which then
        /// continues this road's lanes along one edge (looking out of this road's end): this end
        /// is placed beside it so those lanes run straight on, and the narrower road becomes a
        /// lane-level branch of this one (the same result as drawing the roads the other way round).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        start_align: Option<Align>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        end_align: Option<Align>,
        /// When the road becomes a ramp: the taper of its added lane in metres (else the
        /// profile's value for the road's speed).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        ramp_taper_m: Option<f64>,
    },
    /// A roundabout ring (counter-clockwise, right-hand traffic). Roads on the same level that
    /// cross the ring are joined to it and their pieces inside the ring removed.
    #[serde(rename_all = "camelCase")]
    AddRoundabout {
        centre: V2,
        radius_m: f64,
        props: RoadProps,
    },
    SetRoad {
        id: u32,
        props: RoadProps,
    },
    DeleteRoad {
        id: u32,
    },
    /// Cut a road in two at the point closest to `at` (e.g. to change the lanes of one part).
    SplitRoad {
        id: u32,
        at: V2,
    },
    Clear,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EditOutcome {
    pub model: RoadModel,
    /// Roads created by the edit (to select them).
    pub created: Vec<u32>,
}

/// Applies an edit, then tidies the result (see `tidy`).
/// Which edge of a road end another road's lanes are aligned with (looking out of the road end).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Align {
    Left,
    Right,
}

/// How a new road's two ends attach: to some lanes of another road's end (`slots`), or as the wider
/// road beside a narrower road's end (`align`).
#[derive(Debug, Clone, Copy, Default)]
struct Ends {
    slots: [Option<LaneSlot>; 2],
    align: [Option<Align>; 2],
    /// A ramp's taper (metres), if the user chose one.
    taper: Option<f64>,
}

pub fn apply(model: &RoadModel, edit: &Edit, style: &Style) -> Result<EditOutcome, Message> {
    let class_keys = &style.class_keys;
    let mut m = model.clone();
    let mut created = Vec::new();
    match edit {
        Edit::AddRoad { points, props, snap_m, start_slot, end_slot, start_align, end_align, ramp_taper_m } => {
            check_props(props, class_keys)?;
            let taper = ramp_taper_m.map(|t| t.clamp(MIN_RAMP_TAPER_M, MAX_RAMP_TAPER_M));
            let ends = Ends { slots: [*start_slot, *end_slot], align: [*start_align, *end_align], taper };
            created = add_road(&mut m, points, props, snap_m.max(0.0), ends, style)?;
        }
        Edit::AddRoundabout { centre, radius_m, props } => {
            check_props(props, class_keys)?;
            if !(MIN_RING_M..=MAX_RING_M).contains(radius_m) {
                return Err(Message::new("sandbox.error.roundaboutSize").num("min", MIN_RING_M).num("max", MAX_RING_M));
            }
            created = add_roundabout(&mut m, *centre, *radius_m, props);
        }
        Edit::SetRoad { id, props } => {
            check_props(props, class_keys)?;
            let road = m.roads.iter_mut().find(|r| r.id == *id).ok_or_else(|| unknown(*id))?;
            road.props = props.clone();
        }
        Edit::DeleteRoad { id } => {
            if m.road(*id).is_none() {
                return Err(unknown(*id));
            }
            m.roads.retain(|r| r.id != *id);
            remove_orphans(&mut m);
        }
        Edit::SplitRoad { id, at } => {
            let road = m.road(*id).ok_or_else(|| unknown(*id))?;
            let path = m.path(road);
            let (d, _) = path.closest(*at);
            if d < END_SNAP_M || d > path.length() - END_SNAP_M {
                return Err(Message::new("sandbox.error.splitAtEnd"));
            }
            split_road(&mut m, *id, d);
            created.push(*id);
        }
        Edit::Clear => {
            m.nodes.clear();
            m.roads.clear();
        }
    }
    tidy(&mut m, style);
    created.retain(|id| m.road(*id).is_some());
    Ok(EditOutcome { model: m, created })
}

fn unknown(id: u32) -> Message {
    Message::new("sandbox.error.unknownRoad").num("id", f64::from(id))
}

fn check_props(props: &RoadProps, class_keys: &[String]) -> Result<(), Message> {
    if !class_keys.is_empty() && !class_keys.contains(&props.class) {
        return Err(Message::new("sandbox.error.unknownClass").text("class", &props.class));
    }
    if props.lanes_forward == 0 && props.lanes_backward == 0 {
        return Err(Message::new("sandbox.error.noLanes"));
    }
    if props.lanes_forward > MAX_LANES || props.lanes_backward > MAX_LANES {
        return Err(Message::new("sandbox.error.tooManyLanes").num("max", f64::from(MAX_LANES)));
    }
    if !(MIN_LEVEL..=MAX_LEVEL).contains(&props.level) {
        return Err(Message::new("sandbox.error.level"));
    }
    Ok(())
}

/// Removes nodes that no road uses.
fn remove_orphans(m: &mut RoadModel) {
    let used: Vec<u32> = m.roads.iter().flat_map(|r| [r.from, r.to]).collect();
    m.nodes.retain(|n| used.contains(&n.id));
}

fn add_node(m: &mut RoadModel, at: V2) -> u32 {
    let id = m.new_id();
    m.nodes.push(Node { id, at });
    id
}

/// Cuts a road at distance `d` (or uses its end node when `d` is that close to an end) and
/// returns the node. The first part keeps the road's id.
fn split_road(m: &mut RoadModel, id: u32, d: f64) -> u32 {
    let Some(road) = m.road(id).cloned() else { return 0 };
    let path = m.path(&road);
    let len = path.length();
    if d < END_SNAP_M {
        return road.from;
    }
    if d > len - END_SNAP_M {
        return road.to;
    }
    let (a, mid, b) = path.split(d);
    let node = add_node(m, mid);
    let new_id = m.new_id();
    if let Some(r) = m.roads.iter_mut().find(|r| r.id == id) {
        r.to = node;
        r.path = a;
        r.end_slot = None;
    }
    m.roads.push(Road {
        id: new_id,
        from: node,
        to: road.to,
        path: b,
        props: road.props.clone(),
        start_slot: None,
        end_slot: road.end_slot,
        added_lane: road.added_lane,
        taper_m: road.taper_m,
    });
    move_slots(m, id, new_id);
    node
}

/// Slots on road `old`'s `to` end now belong to road `new` (after cutting `old` in two).
pub(crate) fn move_slots(m: &mut RoadModel, old: u32, new: u32) {
    for r in &mut m.roads {
        for slot in [&mut r.start_slot, &mut r.end_slot].into_iter().flatten() {
            if slot.road == old && slot.at_end {
                slot.road = new;
            }
        }
    }
}

/// The node for a point: an existing node within `snap`, else a point on a road within `snap`
/// (which is cut there), else a new node.
fn attach(m: &mut RoadModel, p: V2, snap: f64) -> u32 {
    let near_node =
        m.nodes.iter().map(|n| (n.id, (n.at - p).len())).filter(|&(_, d)| d <= snap).min_by(|a, b| a.1.total_cmp(&b.1));
    if let Some((id, _)) = near_node {
        return id;
    }
    let near_road = m
        .roads
        .iter()
        .map(|r| {
            let (d, q) = m.path(r).closest(p);
            (r.id, d, (q - p).len())
        })
        .filter(|&(_, _, dist)| dist <= snap)
        .min_by(|a, b| a.2.total_cmp(&b.2));
    if let Some((id, d, _)) = near_road {
        return split_road(m, id, d);
    }
    add_node(m, p)
}

fn node_at(m: &RoadModel, id: u32) -> V2 {
    m.node(id).map_or(V2::default(), |n| n.at)
}

/// Moves the last point of a path exactly onto `to`.
fn end_at(mut segs: Vec<Seg>, to: V2) -> Vec<Seg> {
    if let Some(last) = segs.last_mut() {
        last.to = to;
    }
    segs
}

fn add_road(
    m: &mut RoadModel,
    points: &[V2],
    props: &RoadProps,
    snap: f64,
    ends: Ends,
    style: &Style,
) -> Result<Vec<u32>, Message> {
    let slots = ends.slots;
    let mut pts: Vec<V2> = points.to_vec();
    pts.dedup_by(|a, b| (*a - *b).len() < 0.05);
    let too_short = || Message::new("sandbox.error.tooShort").num("min", MIN_ROAD_M);
    if pts.len() < 2 || !pts.iter().all(|p| p.is_finite()) {
        return Err(too_short());
    }
    let total: f64 = pts.windows(2).map(|w| (w[1] - w[0]).len()).sum();
    if total < MIN_ROAD_M {
        return Err(too_short());
    }
    // Ends attached to lanes start exactly on them; the road's lanes follow from the slot.
    let mut props = props.clone();
    let last = pts.len() - 1;
    let mut slot_nodes = [None, None];
    let mut slots = slots;
    if slots.iter().any(Option::is_some) {
        let ports = crate::ports::ports(m, &crate::chain::chains(m, style));
        for (k, slot) in slots.into_iter().enumerate() {
            let Some(slot) = &slot else { continue };
            let port = crate::ports::port_of(&ports, slot).ok_or_else(|| Message::new("sandbox.error.noPort"))?;
            // Placed where a road continuing these lanes straight on starts (tm_roads::ports::slice_straight).
            let sl = crate::ports::slice_straight(port, slot).ok_or_else(|| Message::new("sandbox.error.badSlot"))?;
            if port.lanes[slot.first as usize..(slot.first + slot.count) as usize].iter().any(|l| l.used_by.is_some()) {
                return Err(Message::new("sandbox.error.laneTaken"));
            }
            // At the road's start it leaves the port: the port's inbound lanes run against the road.
            let (fwd, back) = if k == 0 { (sl.outbound, sl.inbound) } else { (sl.inbound, sl.outbound) };
            props.lanes_forward = fwd;
            props.lanes_backward = back;
            props.level = port.level;
            let at = if k == 0 { 0 } else { last };
            if slot.first == 0 && usize::from(slot.count) == port.lanes.len() {
                // Every lane of the road end: an ordinary continuation, joined at its node (a
                // corner is then rounded like any other bend).
                pts[at] = node_at(m, port.node);
                slot_nodes[k] = Some(port.node);
                slots[k] = None;
                continue;
            }
            pts[at] = sl.centre;
            slot_nodes[k] = Some(add_node(m, sl.centre));
        }
    }
    // Ends aligned beside a narrower road's free end: a node of their own for now (placed exactly
    // once the road exists), and the narrower road's end to attach afterwards.
    let mut aligned: [Option<(Align, crate::ports::Port)>; 2] = [None, None];
    if ends.align.iter().any(Option::is_some) {
        let ports = crate::ports::ports(m, &crate::chain::chains(m, style));
        let lanes = usize::from(props.lanes_forward + props.lanes_backward);
        for (k, align) in ends.align.into_iter().enumerate() {
            let Some(align) = align else { continue };
            let at = pts[if k == 0 { 0 } else { last }];
            let port = ports
                .iter()
                .filter(|p| p.lanes.len() < lanes && p.lanes.iter().all(|l| l.used_by.is_none()))
                .filter(|p| (p.origin - at).len() <= snap.max(ALIGN_REACH_M))
                .min_by(|a, b| (a.origin - at).len().total_cmp(&(b.origin - at).len()))
                .ok_or_else(|| Message::new("sandbox.error.alignNoEnd"))?;
            props.level = port.level;
            slot_nodes[k] = Some(add_node(m, port.origin));
            aligned[k] = Some((align, port.clone()));
        }
    }
    // A one-way road meeting another road at a shallow angle, in its direction of travel and on the
    // right of its traffic, joins (or leaves) it as a ramp along an added lane, not at a junction.
    let mut ramps: [Option<RampPlan>; 2] = [None, None];
    for k in 0..2 {
        if slots[k].is_some() || ends.align[k].is_some() || slot_nodes[k].is_some() {
            continue;
        }
        if let Some(plan) = ramp_plan(m, &pts, k == 1, &props, snap, ends.taper, style)? {
            slot_nodes[k] = Some(add_node(m, pts[if k == 0 { 0 } else { last }]));
            ramps[k] = Some(plan);
        }
    }
    let props = &props;
    let start = slot_nodes[0].unwrap_or_else(|| attach(m, pts[0], snap));
    let end = slot_nodes[1].unwrap_or_else(|| attach(m, pts[last], snap));
    pts[0] = node_at(m, start);
    pts[last] = node_at(m, end);
    let segs = path_through(&pts);
    let path = PathRef { start: pts[0], segs: &segs };
    let len = path.length();
    if len < MIN_ROAD_M || (start == end && pts.len() < 3) {
        return Err(too_short());
    }

    // Crossings with roads on the same level become junctions.
    let mine = path.sample();
    let my_s = cumulative(&mine);
    let mut cuts: Vec<(f64, V2)> = Vec::new();
    for r in m.roads.iter().filter(|r| r.props.level == props.level) {
        let theirs = m.path(r).sample();
        for i in 0..mine.len() - 1 {
            for j in 0..theirs.len().saturating_sub(1) {
                if let Some((t, _)) = segment_cross(mine[i], mine[i + 1], theirs[j], theirs[j + 1]) {
                    let s = my_s[i] + t * (my_s[i + 1] - my_s[i]);
                    if s > END_SNAP_M && s < len - END_SNAP_M {
                        cuts.push((s, mine[i].lerp(mine[i + 1], t)));
                    }
                }
            }
        }
    }
    cuts.sort_by(|a, b| a.0.total_cmp(&b.0));
    cuts.dedup_by(|a, b| (a.0 - b.0).abs() < END_SNAP_M);
    let mut nodes = Vec::with_capacity(cuts.len());
    for &(_, x) in &cuts {
        // Cut the crossed road (it may already have been cut by an earlier crossing).
        let crossed = m
            .roads
            .iter()
            .filter(|r| r.props.level == props.level)
            .map(|r| {
                let (d, q) = m.path(r).closest(x);
                (r.id, d, (q - x).len())
            })
            .min_by(|a, b| a.2.total_cmp(&b.2));
        let node = match m.nodes.iter().find(|n| (n.at - x).len() <= END_SNAP_M) {
            Some(n) => n.id,
            None => match crossed {
                Some((id, d, dist)) if dist < 0.05 => split_road(m, id, d),
                _ => add_node(m, x),
            },
        };
        nodes.push(node);
    }

    // The new road, cut at its junctions.
    let mut created = Vec::new();
    let mut from = start;
    let mut rest = segs.clone();
    let mut done = 0.0;
    for (&(s, _), &node) in cuts.iter().zip(&nodes) {
        if node == from {
            continue;
        }
        let here = PathRef { start: node_at(m, from), segs: &rest };
        let (before, _, after) = here.split(s - done);
        let id = m.new_id();
        m.roads.push(Road {
            id,
            from,
            to: node,
            path: end_at(before, node_at(m, node)),
            props: props.clone(),
            start_slot: if created.is_empty() { slots[0] } else { None },
            end_slot: None,
            added_lane: false,
            taper_m: None,
        });
        created.push(id);
        from = node;
        rest = after;
        done = s;
    }
    let id = m.new_id();
    m.roads.push(Road {
        id,
        from,
        to: end,
        path: end_at(rest, node_at(m, end)),
        props: props.clone(),
        start_slot: if created.is_empty() { slots[0] } else { None },
        end_slot: slots[1],
        added_lane: false,
        taper_m: None,
    });
    created.push(id);
    for (k, a) in aligned.into_iter().enumerate() {
        let Some((align, narrow)) = a else { continue };
        let road = if k == 0 { created[0] } else { id };
        align_beside(m, road, k == 1, align, &narrow, style)?;
    }
    for (k, plan) in ramps.into_iter().enumerate() {
        let Some(plan) = plan else { continue };
        let ramp = if k == 0 { created[0] } else { id };
        build_ramp(m, ramp, k == 1, plan, style)?;
    }
    Ok(created)
}

/// Ramps meet a road at most this many degrees from its direction.
pub const RAMP_MAX_DEG: f64 = 30.0;
/// …no closer than this (metres) to the road's ends.
const RAMP_END_GAP_M: f64 = 2.0;
/// An off-ramp's far end lies at least this far (metres) beyond where it leaves the road.
const RAMP_MIN_ON_M: f64 = 15.0;
/// The taper a user may choose for a ramp's added lane (metres).
pub const MIN_RAMP_TAPER_M: f64 = 10.0;
pub const MAX_RAMP_TAPER_M: f64 = 150.0;

/// A ramp's road end on another road: the road, the distance along it, and whether the ramp's
/// traffic runs in the road's direction.
#[derive(Debug, Clone, Copy)]
struct RampPlan {
    road: u32,
    d: f64,
    forward: bool,
    taper: f64,
}

/// Is the end (`at_end`) of a new road drawn through `pts` a ramp joining (or leaving) another
/// road? An error when it is one but the road has too little room for its added lane.
fn ramp_plan(
    m: &RoadModel,
    pts: &[V2],
    at_end: bool,
    props: &RoadProps,
    snap: f64,
    taper: Option<f64>,
    style: &Style,
) -> Result<Option<RampPlan>, Message> {
    // Only one-way roads (traffic in the drawing direction) become ramps.
    if props.lanes_backward > 0 || props.lanes_forward == 0 || pts.len() < 2 {
        return Ok(None);
    }
    let n = pts.len();
    let (p, q) = if at_end { (pts[n - 1], pts[n - 2]) } else { (pts[0], pts[1]) };
    // The direction of travel at that end.
    let travel = if at_end { (p - q).norm() } else { (q - p).norm() };
    if m.nodes.iter().any(|node| (node.at - p).len() <= snap.max(RAMP_END_GAP_M)) {
        return Ok(None);
    }
    let best = m
        .roads
        .iter()
        .filter(|r| r.props.level == props.level)
        .map(|r| {
            let path = m.path(r);
            let (d, x) = path.closest(p);
            (r, d, x, path.length())
        })
        .filter(|&(r, _, x, _)| {
            let hw =
                Section::of(style, style.class_index(&r.props.class), r.props.lanes_backward, r.props.lanes_forward)
                    .total()
                    / 2.0;
            (x - p).len() <= hw.max(snap)
        })
        .min_by(|a, b| (a.2 - p).len().total_cmp(&(b.2 - p).len()));
    let Some((r, d, x, len)) = best else { return Ok(None) };
    if d < RAMP_END_GAP_M || d > len - RAMP_END_GAP_M {
        return Ok(None);
    }
    let path = m.path(r);
    let tangent = (path.point_at((d + 0.5).min(len)) - path.point_at((d - 0.5).max(0.0))).norm();
    let cos_max = RAMP_MAX_DEG.to_radians().cos();
    let forward = if travel.dot(tangent) >= cos_max {
        true
    } else if travel.dot(-tangent) >= cos_max {
        false
    } else {
        return Ok(None);
    };
    let dir = if forward { tangent } else { -tangent };
    let lanes = if forward { r.props.lanes_forward } else { r.props.lanes_backward };
    // The ramp's other end lies on the right of the road's traffic.
    if lanes == 0 || dir.cross(q - x) >= 0.0 {
        return Ok(None);
    }
    // Both kinds start at the chosen point and run on in the direction of travel: an on-ramp's
    // acceleration lane then its taper, an off-ramp's taper (the lane opening) then its
    // deceleration lane, where the ramp leaves.
    let class = style.class(style.class_index(&r.props.class));
    let taper = taper.unwrap_or(class.ramp_taper_m);
    let need = if at_end { class.acceleration_m } else { class.deceleration_m } + taper;
    let room = if forward { len - d } else { d };
    if room < need + RAMP_END_GAP_M {
        return Err(Message::new("sandbox.error.rampRoom").num("need", need.ceil()));
    }
    // An off-ramp leaves where its deceleration lane ends: it must still head on from there.
    if !at_end && (pts[n - 1] - x).dot(dir) < need + RAMP_MIN_ON_M {
        return Err(Message::new("sandbox.error.rampShort").num("need", (need + RAMP_MIN_ON_M).ceil()));
    }
    Ok(Some(RampPlan { road: r.id, d, forward, taper }))
}

/// Joins the end of `ramp` (its start if not `at_end`) to the road of `plan` along an added lane:
/// the road is cut around it and the stretch with the added lane drawn as a road of its own
/// (in the direction of travel, moved sideways so the road's lanes run straight on), with the
/// road's lanes and the ramp attached to its lanes (lane-level connections, D38).
fn build_ramp(m: &mut RoadModel, ramp: u32, at_end: bool, plan: RampPlan, style: &Style) -> Result<(), Message> {
    let main = m.road(plan.road).cloned().ok_or_else(|| unknown(plan.road))?;
    let class = style.class(style.class_index(&main.props.class));
    let added = m.road(ramp).map_or(1, |r| r.props.lanes_forward.max(1));
    let len = if at_end { class.acceleration_m } else { class.deceleration_m };
    // The stretch with the added lane, along the road: after the ramp joins, before it leaves.
    let sign = if plan.forward { 1.0 } else { -1.0 };
    let (a, b) = if at_end {
        (plan.d, plan.d + sign * len)
    } else {
        (plan.d + sign * plan.taper, plan.d + sign * (plan.taper + len))
    };
    let (lo, hi) = (a.min(b), a.max(b));
    let hi_node = split_road(m, plan.road, hi);
    let lo_node = split_road(m, plan.road, lo);
    let before = plan.road;
    let mid = m
        .roads
        .iter()
        .find(|r| r.from == lo_node && r.to == hi_node)
        .map(|r| r.id)
        .ok_or_else(|| unknown(plan.road))?;
    let after = m.roads.iter().find(|r| r.from == hi_node).map(|r| r.id).ok_or_else(|| unknown(plan.road))?;
    let mid_road = m.road(mid).cloned().ok_or_else(|| unknown(mid))?;
    // The stretch in the direction of travel, moved to the right of the traffic so that its other
    // lanes continue the road's lanes exactly.
    let mut line = m.path(&mid_road).sample();
    if !plan.forward {
        line.reverse();
    }
    let (n_t, n_o) = if plan.forward {
        (main.props.lanes_forward, main.props.lanes_backward)
    } else {
        (main.props.lanes_backward, main.props.lanes_forward)
    };
    let ci = style.class_index(&main.props.class);
    let shift = (Section::of(style, ci, n_o, n_t + added).total() - Section::of(style, ci, n_o, n_t).total()) / 2.0;
    let moved: Vec<V2> = (0..line.len())
        .map(|i| {
            let t = (line[(i + 1).min(line.len() - 1)] - line[i.saturating_sub(1)]).norm();
            line[i] - t.left() * shift
        })
        .collect();
    m.roads.retain(|r| r.id != mid);
    let start = add_node(m, moved[0]);
    let end = add_node(m, moved[moved.len() - 1]);
    let with_lane = m.new_id();
    m.roads.push(Road {
        id: with_lane,
        from: start,
        to: end,
        path: end_at(path_through(&moved), moved[moved.len() - 1]),
        props: RoadProps { lanes_forward: n_t + added, lanes_backward: n_o, ..main.props.clone() },
        start_slot: None,
        end_slot: None,
        added_lane: true,
        taper_m: Some(plan.taper),
    });
    // Its start, looking back against the traffic: the added lanes first (they are on the
    // traffic's right), then the road's lanes. Its end, looking on: the opposite lanes, the
    // road's lanes, then the added lanes.
    let rest = n_t + n_o;
    let start_lanes = LaneSlot { road: with_lane, at_end: false, first: added, count: rest };
    let end_lanes = LaneSlot { road: with_lane, at_end: true, first: 0, count: rest };
    let ramp_slot = if at_end {
        LaneSlot { road: with_lane, at_end: false, first: 0, count: added }
    } else {
        LaneSlot { road: with_lane, at_end: true, first: rest, count: added }
    };
    // Upstream (in the direction of travel) the road continues into the start, downstream out of
    // the end.
    let (up, up_at_end, down, down_at_end) =
        if plan.forward { (before, true, after, false) } else { (after, false, before, true) };
    for (road, road_at_end, slot) in
        [(up, up_at_end, start_lanes), (down, down_at_end, end_lanes), (ramp, at_end, ramp_slot)]
    {
        let r = m.roads.iter_mut().find(|r| r.id == road).ok_or_else(|| unknown(road))?;
        if road_at_end {
            r.end_slot = Some(slot);
        } else {
            r.start_slot = Some(slot);
        }
    }
    // Every attached road end exactly on the middle of its lanes.
    let ports = crate::ports::ports(m, &crate::chain::chains(m, style));
    let mut moves = Vec::new();
    for (road, road_at_end, slot) in
        [(up, up_at_end, start_lanes), (down, down_at_end, end_lanes), (ramp, at_end, ramp_slot)]
    {
        let port = crate::ports::port_of(&ports, &slot).ok_or_else(|| Message::new("sandbox.error.noPort"))?;
        let sl =
            if road == ramp { crate::ports::slice(port, &slot) } else { crate::ports::slice_straight(port, &slot) }
                .ok_or_else(|| Message::new("sandbox.error.badSlot"))?;
        let node = m.road(road).map(|r| if road_at_end { r.to } else { r.from }).ok_or_else(|| unknown(road))?;
        moves.push((node, sl.centre));
    }
    for (node, at) in moves {
        move_node(m, node, at);
    }
    Ok(())
}

/// Places the end of `road` (its `to` end if `at_end`) beside the narrower free road end
/// `narrow`, so the lanes along `align` continue it exactly, and attaches the narrower road to
/// those lanes.
fn align_beside(
    m: &mut RoadModel,
    road: u32,
    at_end: bool,
    align: Align,
    narrow: &crate::ports::Port,
    style: &Style,
) -> Result<(), Message> {
    let count = narrow.lanes.len() as u8;
    let node = m.road(road).map(|r| if at_end { r.to } else { r.from }).ok_or_else(|| unknown(road))?;
    let lanes = m.road(road).map_or(0, |r| r.props.lanes_forward + r.props.lanes_backward);
    let first = match align {
        Align::Left => 0,
        Align::Right => lanes - count,
    };
    let slot = LaneSlot { road, at_end, first, count };
    let target = narrow.origin;
    // A straight road whose other end is free moves sideways as a whole (it stays parallel to
    // what was drawn); otherwise only this end moves.
    let other = m.road(road).and_then(|r| {
        let straight = r.path.len() == 1 && r.path[0].arc.is_none();
        let other = if at_end { r.from } else { r.to };
        (straight && m.degree(other) == 1).then_some(other)
    });
    let mut sl = None;
    // The slot's middle depends on where the end is (its direction moves a little): a few rounds.
    for _ in 0..3 {
        let ports = crate::ports::ports(m, &crate::chain::chains(m, style));
        let port = crate::ports::port_of(&ports, &slot).ok_or_else(|| Message::new("sandbox.error.alignNoEnd"))?;
        let s = crate::ports::slice_straight(port, &slot).ok_or_else(|| Message::new("sandbox.error.badSlot"))?;
        let shift = target - s.centre;
        move_node(m, node, node_at(m, node) + shift);
        if let Some(o) = other {
            move_node(m, o, node_at(m, o) + shift);
        }
        sl = Some(s);
    }
    let sl = sl.ok_or_else(|| Message::new("sandbox.error.badSlot"))?;
    // The narrower road's lanes must run the same way as the lanes it continues.
    let narrow_road = m.road(narrow.road).ok_or_else(|| unknown(narrow.road))?;
    let want = if narrow.at_end { (sl.inbound, sl.outbound) } else { (sl.outbound, sl.inbound) };
    if (narrow_road.props.lanes_forward, narrow_road.props.lanes_backward) != want {
        return Err(Message::new("sandbox.error.laneDirections"));
    }
    let r = m.roads.iter_mut().find(|r| r.id == narrow.road).ok_or_else(|| unknown(narrow.road))?;
    if narrow.at_end {
        r.end_slot = Some(slot);
    } else {
        r.start_slot = Some(slot);
    }
    Ok(())
}

fn add_roundabout(m: &mut RoadModel, centre: V2, radius: f64, props: &RoadProps) -> Vec<u32> {
    // Roads on the same level that cross the ring are cut where they cross it…
    let mut hits = Vec::new();
    for r in m.roads.iter().filter(|r| r.props.level == props.level) {
        let pts = m.path(r).sample();
        for w in pts.windows(2) {
            for t in circle_hits(w[0], w[1], centre, radius) {
                hits.push(w[0].lerp(w[1], t));
            }
        }
    }
    let mut ring_nodes = Vec::new();
    for x in hits {
        let crossed = m
            .roads
            .iter()
            .filter(|r| r.props.level == props.level)
            .map(|r| {
                let (d, q) = m.path(r).closest(x);
                (r.id, d, (q - x).len())
            })
            .min_by(|a, b| a.2.total_cmp(&b.2));
        if let Some((id, d, dist)) = crossed
            && dist < 0.05
        {
            let node = split_road(m, id, d);
            // Exactly on the ring.
            let at = centre + (node_at(m, node) - centre).norm() * radius;
            move_node(m, node, at);
            ring_nodes.push(node);
        }
    }
    // …and their pieces inside the ring removed.
    let inside: Vec<u32> = m
        .roads
        .iter()
        .filter(|r| r.props.level == props.level)
        .filter(|r| {
            let p = m.path(r);
            (p.point_at(p.length() / 2.0) - centre).len() < radius - 0.5
        })
        .map(|r| r.id)
        .collect();
    m.roads.retain(|r| !inside.contains(&r.id));
    remove_orphans(m);
    ring_nodes.retain(|id| m.node(*id).is_some());
    ring_nodes.sort_unstable();
    ring_nodes.dedup();

    // Nodes around the ring, so that no arc turns too far.
    let angle = |p: V2| {
        let a = (p - centre).y.atan2((p - centre).x);
        if a < 0.0 { a + std::f64::consts::TAU } else { a }
    };
    let mut angles: Vec<(f64, Option<u32>)> = ring_nodes.iter().map(|&id| (angle(node_at(m, id)), Some(id))).collect();
    if angles.is_empty() {
        angles.push((0.0, None));
    }
    angles.sort_by(|a, b| a.0.total_cmp(&b.0));
    let max_gap = MAX_RING_ARC_DEG.to_radians();
    let mut all = Vec::new();
    for k in 0..angles.len() {
        let (a, id) = angles[k];
        let next = if k + 1 < angles.len() { angles[k + 1].0 } else { angles[0].0 + std::f64::consts::TAU };
        all.push((a, id));
        let gap = next - a;
        let extra = (gap / max_gap).ceil() as usize - 1;
        for e in 1..=extra {
            all.push((a + gap * e as f64 / (extra + 1) as f64, None));
        }
    }
    let ids: Vec<u32> = all
        .iter()
        .map(|&(a, id)| id.unwrap_or_else(|| add_node(m, centre + V2::new(a.cos(), a.sin()) * radius)))
        .collect();
    let ring_props = RoadProps {
        lanes_forward: props.lanes_forward.max(props.lanes_backward).max(1),
        lanes_backward: 0,
        ..props.clone()
    };
    let mut created = Vec::new();
    for k in 0..ids.len() {
        let (from, to) = (ids[k], ids[(k + 1) % ids.len()]);
        let id = m.new_id();
        let arc = Arc { centre, ccw: true };
        m.roads.push(Road {
            id,
            from,
            to,
            path: vec![Seg { to: node_at(m, to), arc: Some(arc) }],
            props: ring_props.clone(),
            start_slot: None,
            end_slot: None,
            added_lane: false,
            taper_m: None,
        });
        created.push(id);
    }
    created
}

/// Moves a node, keeping the roads that end there attached.
/// How far (metres) from a narrower road's free end a road end aligned beside it may be drawn.
const ALIGN_REACH_M: f64 = 1.0;

fn move_node(m: &mut RoadModel, id: u32, at: V2) {
    if let Some(n) = m.nodes.iter_mut().find(|n| n.id == id) {
        n.at = at;
    }
    for r in m.roads.iter_mut().filter(|r| r.to == id) {
        if let Some(last) = r.path.last_mut() {
            last.to = at;
        }
    }
}

/// Fractions along the segment `a–b` where it crosses the circle.
fn circle_hits(a: V2, b: V2, c: V2, r: f64) -> Vec<f64> {
    let d = b - a;
    let f = a - c;
    let (qa, qb, qc) = (d.dot(d), 2.0 * f.dot(d), f.dot(f) - r * r);
    let disc = qb * qb - 4.0 * qa * qc;
    if qa < 1e-12 || disc < 0.0 {
        return Vec::new();
    }
    let sq = disc.sqrt();
    [(-qb - sq) / (2.0 * qa), (-qb + sq) / (2.0 * qa)].into_iter().filter(|t| (0.0..1.0).contains(t)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn props(level: i8) -> RoadProps {
        RoadProps { class: "L".into(), lanes_forward: 1, lanes_backward: 1, level }
    }

    fn add(m: &RoadModel, pts: &[(f64, f64)], level: i8) -> RoadModel {
        let points = pts.iter().map(|&(x, y)| V2::new(x, y)).collect();
        apply(
            m,
            &Edit::AddRoad {
                points,
                props: props(level),
                snap_m: 3.0,
                start_slot: None,
                end_slot: None,
                start_align: None,
                end_align: None,
                ramp_taper_m: None,
            },
            &crate::tests::style(),
        )
        .unwrap()
        .model
    }

    #[test]
    fn crossing_roads_make_a_crossroads_and_a_bridge_does_not() {
        let m = add(&RoadModel::default(), &[(-50.0, 0.0), (50.0, 0.0)], 0);
        let m2 = add(&m, &[(0.0, -50.0), (0.0, 50.0)], 0);
        assert_eq!(m2.roads.len(), 4);
        let centre = m2.nodes.iter().find(|n| n.at.len() < 1e-6).expect("a node at the crossing");
        assert_eq!(m2.degree(centre.id), 4);
        let m3 = add(&m, &[(0.0, -50.0), (0.0, 50.0)], 1);
        assert_eq!(m3.roads.len(), 2, "a bridge passes over");
    }

    #[test]
    fn a_road_ending_on_another_makes_a_t_junction() {
        let m = add(&RoadModel::default(), &[(-50.0, 0.0), (50.0, 0.0)], 0);
        let m = add(&m, &[(10.0, 40.0), (10.0, 1.5)], 0);
        assert_eq!(m.roads.len(), 3);
        let t = m.nodes.iter().find(|n| m.degree(n.id) == 3).expect("a T junction");
        assert!((t.at - V2::new(10.0, 0.0)).len() < 1e-6);
        // Every road starts and ends exactly at its nodes.
        for r in &m.roads {
            let p = m.path(r);
            assert!((p.end() - m.node(r.to).unwrap().at).len() < 1e-9);
        }
    }

    #[test]
    fn a_roundabout_on_a_crossroads_replaces_the_middle() {
        let m = add(&RoadModel::default(), &[(-80.0, 0.0), (80.0, 0.0)], 0);
        let m = add(&m, &[(0.0, -80.0), (0.0, 80.0)], 0);
        let out = apply(
            &m,
            &Edit::AddRoundabout { centre: V2::default(), radius_m: 20.0, props: props(0) },
            &crate::tests::style(),
        )
        .unwrap();
        let m = out.model;
        assert!(out.created.len() >= 4);
        // Four approaches and the ring; nothing inside the ring.
        assert!(m.nodes.iter().all(|n| n.at.len() > 19.9));
        assert_eq!(m.nodes.iter().filter(|n| m.degree(n.id) == 3).count(), 4);
        for id in &out.created {
            let r = m.road(*id).unwrap();
            assert_eq!((r.props.lanes_forward, r.props.lanes_backward), (1, 0));
        }
    }

    #[test]
    fn bad_edits_give_messages() {
        let m = RoadModel::default();
        let style = crate::tests::style();
        let short = apply(
            &m,
            &Edit::AddRoad {
                points: vec![V2::default(), V2::new(1.0, 0.0)],
                props: props(0),
                snap_m: 0.0,
                start_slot: None,
                end_slot: None,
                start_align: None,
                end_align: None,
                ramp_taper_m: None,
            },
            &style,
        );
        assert_eq!(short.unwrap_err().key, "sandbox.error.tooShort");
        let unknown = RoadProps { class: "X".into(), ..props(0) };
        let class = apply(
            &m,
            &Edit::AddRoad {
                points: vec![V2::default(), V2::new(10.0, 0.0)],
                props: unknown,
                snap_m: 0.0,
                start_slot: None,
                end_slot: None,
                start_align: None,
                end_align: None,
                ramp_taper_m: None,
            },
            &style,
        );
        assert_eq!(class.unwrap_err().key, "sandbox.error.unknownClass");
        assert_eq!(
            apply(&m, &Edit::DeleteRoad { id: 7 }, &crate::tests::style()).unwrap_err().key,
            "sandbox.error.unknownRoad"
        );
    }
}
