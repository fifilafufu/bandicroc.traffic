//! Tidying the road model so junctions come out clean whatever is drawn (and, later, whatever
//! OpenStreetMap contains):
//!
//! - a road end left near a road or junction (a sliver or a gap) is joined to it;
//! - junctions closer together than their shapes need (or whose shapes overlap) become one
//!   junction, and the short roads between them disappear;
//! - roads that end up shorter than MIN_ROAD_M are removed.
//!
//! Shallow entry angles are handled when drawing (road ends are bent apart, see
//! `junction::spread_legs`), so the model keeps the user's lines.

use crate::build::junction_shapes;
use crate::chain::{End, Section, chains};
use crate::edit::{END_SNAP_M, MIN_ROAD_M};
use crate::geom::{V2, point_in_polygon};
use crate::junction::spread_legs;
use crate::model::{PathRef, RoadModel};
use crate::style::Style;

/// A road end this much farther than the two roads' half widths from another road is left alone.
pub const SNAP_GAP_M: f64 = 1.5;
/// Two junctions are merged when the road between them would keep less than this much surface.
pub const MIN_BODY_M: f64 = 1.0;
/// Junctions whose shapes overlap are merged up to this many times the merge reach apart.
const OVERLAP_REACH: f64 = 1.5;
/// At most this many tidying steps per edit.
const MAX_STEPS: usize = 64;

/// Tidies the model; returns the number of fixes made.
pub fn tidy(m: &mut RoadModel, style: &Style) -> usize {
    let mut fixes = fix_slots(m, style);
    for _ in 0..MAX_STEPS {
        let fixed =
            drop_overlapping(m, style) || snap_dead_end(m, style) || merge_close_junctions(m, style) || drop_tiny(m);
        if !fixed {
            break;
        }
        fixes += 1;
    }
    fixes
}

fn half_width(style: &Style, m: &RoadModel, road: usize) -> f64 {
    let r = &m.roads[road];
    Section::of(style, style.class_index(&r.props.class), r.props.lanes_backward, r.props.lanes_forward).total() / 2.0
}

fn node_at(m: &RoadModel, id: u32) -> V2 {
    m.node(id).map_or(V2::default(), |n| n.at)
}

/// Removes one road drawn on top of another (same level): a road between the same two nodes as a
/// more important one and running alongside it, or a dead-end road lying mostly inside another
/// road's surface. Returns true if it did.
fn drop_overlapping(m: &mut RoadModel, style: &Style) -> bool {
    let rank = |m: &RoadModel, i: usize| {
        let r = &m.roads[i];
        (style.class_index(&r.props.class), std::cmp::Reverse(r.props.lanes_forward + r.props.lanes_backward))
    };
    for i in 0..m.roads.len() {
        let r = &m.roads[i];
        if m.is_slot_node(r.from) || m.is_slot_node(r.to) {
            continue;
        }
        let pts = sample_every(m.path(r), 2.0);
        if pts.len() < 2 {
            continue;
        }
        let hw = half_width(style, m, i);
        let dead_end = m.degree(r.from) == 1 || m.degree(r.to) == 1;
        for j in (0..m.roads.len()).filter(|&j| j != i) {
            let o = &m.roads[j];
            if o.props.level != r.props.level || rank(m, j) > rank(m, i) {
                continue;
            }
            let same_ends = (o.from == r.from && o.to == r.to) || (o.from == r.to && o.to == r.from);
            if !same_ends && !dead_end {
                continue;
            }
            let reach = half_width(style, m, j) + if same_ends { hw } else { hw / 2.0 };
            let path = m.path(o);
            let inside = pts.iter().filter(|&&p| (path.closest(p).1 - p).len() <= reach).count();
            // Ignore the part near a shared node (every road meeting another starts inside it).
            if inside as f64 > 0.6 * pts.len() as f64 && (same_ends || inside > 3) {
                let id = m.roads[i].id;
                m.roads.retain(|x| x.id != id);
                remove_orphans(m);
                return true;
            }
        }
    }
    false
}

/// Points along a path every `step` metres (and its ends).
fn sample_every(p: PathRef<'_>, step: f64) -> Vec<V2> {
    let len = p.length();
    let n = (len / step).ceil().max(1.0) as usize;
    (0..=n).map(|k| p.point_at(len * k as f64 / n as f64)).collect()
}

/// Joins one dead end that lies close to another road or junction. Returns true if it did.
fn snap_dead_end(m: &mut RoadModel, style: &Style) -> bool {
    for n in m.nodes.clone() {
        if m.degree(n.id) != 1 || m.is_slot_node(n.id) {
            continue;
        }
        let Some(ri) = m.roads.iter().position(|r| r.from == n.id || r.to == n.id) else { continue };
        let road = m.roads[ri].clone();
        let other_end = if road.from == n.id { road.to } else { road.from };
        let hw = half_width(style, m, ri);
        // A stub sticking out of a junction no farther than the crossing roads reach (a road drawn
        // past the road it meets) is removed.
        if m.degree(other_end) >= 3 {
            let reach = (0..m.roads.len())
                .filter(|&oi| oi != ri && (m.roads[oi].from == other_end || m.roads[oi].to == other_end))
                .map(|oi| half_width(style, m, oi))
                .fold(0.0, f64::max);
            if m.path(&road).length() <= reach + SNAP_GAP_M {
                m.roads.remove(ri);
                remove_orphans(m);
                return true;
            }
        }
        // The nearest other road (not this one, not one sharing its far end) within reach.
        let mut best: Option<(f64, usize, f64)> = None;
        for (oi, o) in m.roads.iter().enumerate() {
            if oi == ri || o.props.level != road.props.level || o.from == other_end || o.to == other_end {
                continue;
            }
            let (d, q) = m.path(o).closest(n.at);
            let gap = (q - n.at).len() - half_width(style, m, oi);
            if gap <= hw + SNAP_GAP_M && best.is_none_or(|b| gap < b.0) {
                best = Some((gap, oi, d));
            }
        }
        let Some((_, oi, d)) = best else { continue };
        let target_road = m.roads[oi].id;
        let len = m.path(&m.roads[oi]).length();
        let target = if d < END_SNAP_M + hw {
            m.roads[oi].from
        } else if d > len - END_SNAP_M - hw {
            m.roads[oi].to
        } else {
            split(m, target_road, d)
        };
        merge_nodes(m, target, n.id, false);
        return true;
    }
    false
}

/// Cuts road `id` at distance `d` and returns the new node.
fn split(m: &mut RoadModel, id: u32, d: f64) -> u32 {
    let Some(road) = m.road(id).cloned() else { return 0 };
    let path = m.path(&road);
    let (a, mid, b) = path.split(d);
    let node = m.new_id();
    m.nodes.push(crate::model::Node { id: node, at: mid });
    let new_id = m.new_id();
    if let Some(r) = m.roads.iter_mut().find(|r| r.id == id) {
        r.to = node;
        r.path = a;
        r.end_slot = None;
    }
    m.roads.push(crate::model::Road {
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
    crate::edit::move_slots(m, id, new_id);
    node
}

/// Moves every road end at node `gone` to node `keep` (and `keep` to the middle of both when
/// `middle`), then removes `gone`.
fn merge_nodes(m: &mut RoadModel, keep: u32, gone: u32, middle: bool) {
    if keep == gone {
        return;
    }
    let at = if middle { node_at(m, keep).lerp(node_at(m, gone), 0.5) } else { node_at(m, keep) };
    if let Some(n) = m.nodes.iter_mut().find(|n| n.id == keep) {
        n.at = at;
    }
    for r in &mut m.roads {
        if r.from == gone {
            r.from = keep;
        }
        if r.to == gone {
            r.to = keep;
        }
        if r.to == keep
            && let Some(last) = r.path.last_mut()
        {
            last.to = at;
        }
    }
    m.nodes.retain(|n| n.id != gone);
}

/// Merges the two junctions of one road stretch that is too short for both junction shapes, or
/// two junctions whose shapes overlap. Returns true if it did.
fn merge_close_junctions(m: &mut RoadModel, style: &Style) -> bool {
    let mut cs = chains(m, style);
    let node_pos = |n: u32| node_at(m, n);
    spread_legs(&mut cs, &node_pos);
    let shapes = junction_shapes(m, &cs, style);
    // A chain between two junctions that leaves (almost) no surface between their shapes.
    for (ci, c) in cs.iter().enumerate() {
        let (Some(End::Junction(a)), Some(End::Junction(b))) = (c.start, c.end) else { continue };
        let cut = |at_start: bool| {
            shapes
                .iter()
                .flat_map(|j| &j.cuts)
                .find(|(l, _)| l.chain == ci && l.at_start == at_start)
                .map_or(0.0, |x| x.1)
        };
        if cut(true) + cut(false) + MIN_BODY_M < c.length()
            || (node_at(m, a) - node_at(m, b)).len() > merge_reach(m, style, a, b)
        {
            continue;
        }
        let roads: Vec<u32> = c.pieces.iter().map(|p| p.road).collect();
        m.roads.retain(|r| !roads.contains(&r.id));
        if a != b {
            let (da, db) = (m.degree(a), m.degree(b));
            let (keep, gone) = if db > da { (b, a) } else { (a, b) };
            merge_nodes(m, keep, gone, da == db);
        }
        remove_orphans(m);
        return true;
    }
    // Two junctions whose shapes overlap.
    for (i, ja) in shapes.iter().enumerate() {
        for jb in shapes.iter().skip(i + 1).filter(|jb| jb.level == ja.level) {
            let touching = ja.ring.iter().any(|&p| point_in_polygon(p, &jb.ring))
                || jb.ring.iter().any(|&p| point_in_polygon(p, &ja.ring));
            if touching && (ja.centre - jb.centre).len() <= OVERLAP_REACH * merge_reach(m, style, ja.node, jb.node) {
                merge_nodes(m, ja.node, jb.node, true);
                // Roads that now start and end at the merged node and are short disappear.
                let short: Vec<u32> = m
                    .roads
                    .iter()
                    .filter(|r| r.from == r.to && m.path(r).length() < 4.0 * MIN_ROAD_M)
                    .map(|r| r.id)
                    .collect();
                m.roads.retain(|r| !short.contains(&r.id));
                remove_orphans(m);
                return true;
            }
        }
    }
    false
}

/// Two junctions are merged only when their nodes are at most this far apart: the widest road's
/// half width at each and the largest kerb radius. Farther apart they stay separate (merging
/// them would pull roads far out of place, and merged junctions would keep growing).
fn merge_reach(m: &RoadModel, style: &Style, a: u32, b: u32) -> f64 {
    let at = |n: u32| (0..m.roads.len()).filter(move |&i| m.roads[i].from == n || m.roads[i].to == n);
    let hw = |n: u32| at(n).map(|i| half_width(style, m, i)).fold(0.0, f64::max);
    let kerb = at(a)
        .chain(at(b))
        .map(|i| style.class(style.class_index(&m.roads[i].props.class)).kerb_radius_m)
        .fold(0.0, f64::max);
    hw(a) + hw(b) + kerb
}

/// Removes roads shorter than MIN_ROAD_M (left after merging). Returns true if it did.
fn drop_tiny(m: &mut RoadModel) -> bool {
    let tiny: Vec<u32> = m
        .roads
        .iter()
        .filter(|r| PathRef { start: node_at(m, r.from), segs: &r.path }.length() < MIN_ROAD_M)
        .map(|r| r.id)
        .collect();
    if tiny.is_empty() {
        return false;
    }
    for id in tiny {
        let Some(r) = m.road(id).cloned() else { continue };
        m.roads.retain(|x| x.id != id);
        // Keep the network connected: the ends of a removed piece become one node.
        if r.from != r.to && m.degree(r.from) > 0 && m.degree(r.to) > 0 {
            merge_nodes(m, r.from, r.to, true);
        }
    }
    remove_orphans(m);
    true
}

fn remove_orphans(m: &mut RoadModel) {
    let used: Vec<u32> = m.roads.iter().flat_map(|r| [r.from, r.to]).collect();
    m.nodes.retain(|n| used.contains(&n.id));
}

/// Drops lane slots that no longer fit (their road is gone, its end is no longer free, or it has
/// fewer lanes now, or two slots claim the same lane). Returns the number dropped.
fn fix_slots(m: &mut RoadModel, style: &Style) -> usize {
    let chains = chains(m, style);
    let ports = crate::ports::ports(m, &chains);
    let mut taken: Vec<crate::model::LaneSlot> = Vec::new();
    let mut dropped = 0;
    for r in &mut m.roads {
        for slot in [&mut r.start_slot, &mut r.end_slot] {
            let Some(sl) = *slot else { continue };
            let fits = crate::ports::port_of(&ports, &sl).and_then(|p| crate::ports::slice(p, &sl)).is_some();
            if !fits || taken.iter().any(|t| t.overlaps(&sl)) {
                *slot = None;
                dropped += 1;
            } else {
                taken.push(sl);
            }
        }
    }
    dropped
}
