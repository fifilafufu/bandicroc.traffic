//! Editing the road model (the Sandbox tools). Every edit takes the current model and returns a
//! new one, so the UI keeps the history (undo/redo) and Rust keeps no hidden state.
//!
//! Roads join by themselves: a road that starts or ends on a node or on another road (within the
//! snap distance) joins it there, and a road that crosses another road on the same level makes a
//! junction at the crossing. A road on another level (a bridge or tunnel) passes over or under.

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
pub fn apply(model: &RoadModel, edit: &Edit, style: &Style) -> Result<EditOutcome, Message> {
    let class_keys = &style.class_keys;
    let mut m = model.clone();
    let mut created = Vec::new();
    match edit {
        Edit::AddRoad { points, props, snap_m, start_slot, end_slot } => {
            check_props(props, class_keys)?;
            created = add_road(&mut m, points, props, snap_m.max(0.0), [*start_slot, *end_slot], style)?;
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
    slots: [Option<LaneSlot>; 2],
    style: &Style,
) -> Result<Vec<u32>, Message> {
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
    if slots.iter().any(Option::is_some) {
        let ports = crate::ports::ports(m, &crate::chain::chains(m, style));
        for (k, slot) in slots.iter().enumerate() {
            let Some(slot) = slot else { continue };
            let port = crate::ports::port_of(&ports, slot).ok_or_else(|| Message::new("sandbox.error.noPort"))?;
            let sl = crate::ports::slice(port, slot).ok_or_else(|| Message::new("sandbox.error.badSlot"))?;
            if port.lanes[slot.first as usize..(slot.first + slot.count) as usize].iter().any(|l| l.used_by.is_some()) {
                return Err(Message::new("sandbox.error.laneTaken"));
            }
            // At the road's start it leaves the port: the port's inbound lanes run against the road.
            let (fwd, back) = if k == 0 { (sl.outbound, sl.inbound) } else { (sl.inbound, sl.outbound) };
            props.lanes_forward = fwd;
            props.lanes_backward = back;
            props.level = port.level;
            let at = if k == 0 { 0 } else { last };
            pts[at] = sl.centre;
            slot_nodes[k] = Some(add_node(m, sl.centre));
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
    });
    created.push(id);
    Ok(created)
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
        });
        created.push(id);
    }
    created
}

/// Moves a node, keeping the roads that end there attached.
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
            &Edit::AddRoad { points, props: props(level), snap_m: 3.0, start_slot: None, end_slot: None },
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
