//! Strokes: chains of edges merged into one continuous road (a "spine").
//!
//! OSM splits a road into many ways (at bridges, lane changes, speed limit changes…); the
//! importer splits again at junctions. Drawing each piece separately gives seams, wobbles and
//! width jumps, so the pieces are chained back together: through every node where only two edges
//! meet, and through a junction along the road's straightest continuation (same level, similar
//! class or the same name, consistent one-way direction). The road may change class, lanes or
//! level along a stroke; it is still drawn as one surface (with a taper or a level change), and it
//! is cut into pieces by edge only for colour and picking.

use crate::geom::{Projection, V2};
use std::collections::HashMap;
use tm_network::Network;

/// A road continues through a junction only if it turns by less than this.
const MAX_THROUGH_TURN_DEG: f64 = 40.0;
/// Direction of an edge at a node, measured over this distance.
const DIRECTION_REACH_M: f64 = 12.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StrokeEdge {
    pub edge: u32,
    /// Traversed from `to` to `from`.
    pub reversed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stroke {
    pub edges: Vec<StrokeEdge>,
    pub start_node: u32,
    pub end_node: u32,
    /// A ring without any junction (it ends where it starts, at a node of degree 2).
    pub closed: bool,
}

/// End of an edge at a node: `(edge, at_from)`.
pub type EdgeEnd = (u32, bool);

/// Edge ends at every node, for the usable edges only.
pub fn node_ends(network: &Network, usable: &[bool]) -> Vec<Vec<EdgeEnd>> {
    let mut ends = vec![Vec::new(); network.nodes.len()];
    for (i, e) in network.edges.iter().enumerate() {
        if usable[i] {
            ends[e.from as usize].push((i as u32, true));
            ends[e.to as usize].push((i as u32, false));
        }
    }
    ends
}

/// At every junction (three or more edge ends), pairs the edge ends that continue each other:
/// `pairs[a] = b` and `pairs[b] = a`. Edges in `no_through` (roundabout rings) are never paired.
pub fn through_pairs(
    network: &Network,
    usable: &[bool],
    ends: &[Vec<EdgeEnd>],
    projection: &Projection,
    no_through: &dyn Fn(u32) -> bool,
) -> HashMap<EdgeEnd, EdgeEnd> {
    let mut pairs = HashMap::new();
    for (node, here) in ends.iter().enumerate() {
        if here.len() < 3 {
            continue;
        }
        let centre = projection.to_local([network.nodes[node].lon, network.nodes[node].lat]);
        let info: Vec<(EdgeEnd, V2)> = here
            .iter()
            .filter(|&&(e, _)| usable[e as usize] && !no_through(e))
            .map(|&end| (end, end_direction(network, end, centre, projection)))
            .collect();
        let mut candidates = Vec::new();
        for i in 0..info.len() {
            for j in i + 1..info.len() {
                let ((a, da), (b, db)) = (info[i], info[j]);
                if a.0 == b.0 {
                    continue; // a loop edge
                }
                if let Some(score) = continuation_score(network, a, da, b, db) {
                    candidates.push((score, a, b));
                }
            }
        }
        candidates.sort_by(|x, y| x.0.total_cmp(&y.0));
        for (_, a, b) in candidates {
            if !pairs.contains_key(&a) && !pairs.contains_key(&b) {
                pairs.insert(a, b);
                pairs.insert(b, a);
            }
        }
    }
    pairs
}

/// Direction away from the node along one edge end, over the first few metres.
fn end_direction(network: &Network, (edge, at_from): EdgeEnd, centre: V2, projection: &Projection) -> V2 {
    let pts = network.edge_points(&network.edges[edge as usize]);
    let mut last = centre;
    let ordered: Box<dyn Iterator<Item = &[f64; 2]>> =
        if at_from { Box::new(pts.iter()) } else { Box::new(pts.iter().rev()) };
    for p in ordered {
        last = projection.to_local(*p);
        if (last - centre).len() >= DIRECTION_REACH_M {
            break;
        }
    }
    (last - centre).norm()
}

/// How well edge end `b` continues edge end `a` (lower is better), or `None` if it does not.
fn continuation_score(network: &Network, a: EdgeEnd, da: V2, b: EdgeEnd, db: V2) -> Option<f64> {
    let (ea, eb) = (&network.edges[a.0 as usize], &network.edges[b.0 as usize]);
    if ea.layer != eb.layer || ea.ramp != eb.ramp {
        return None;
    }
    // Coming in along a and leaving along b: the two directions away from the node are opposite.
    let turn = (-da.dot(db)).clamp(-1.0, 1.0).acos().to_degrees();
    if turn > MAX_THROUGH_TURN_DEG {
        return None;
    }
    let two_way = |e: &tm_network::Edge| e.forward.is_some() && e.backward.is_some();
    // Traffic leaving the node along an edge end, and arriving along it.
    let out_of = |(e, at_from): EdgeEnd| {
        let e = &network.edges[e as usize];
        if at_from { e.forward.is_some() } else { e.backward.is_some() }
    };
    let into = |(e, at_from): EdgeEnd| {
        let e = &network.edges[e as usize];
        if at_from { e.backward.is_some() } else { e.forward.is_some() }
    };
    if two_way(ea) != two_way(eb) {
        return None;
    }
    if !two_way(ea) && !((into(a) && out_of(b)) || (into(b) && out_of(a))) {
        return None;
    }
    let same = |x: &Option<String>, y: &Option<String>| x.is_some() && x == y;
    let same_name = same(&ea.name, &eb.name) || same(&ea.road_ref, &eb.road_ref);
    let class_gap = f64::from(ea.class.abs_diff(eb.class));
    if class_gap > 1.0 && !same_name {
        return None;
    }
    Some(turn + 12.0 * class_gap + if same_name { 0.0 } else { 10.0 })
}

pub fn build_strokes(
    network: &Network,
    usable: &[bool],
    ends: &[Vec<EdgeEnd>],
    pairs: &HashMap<EdgeEnd, EdgeEnd>,
) -> Vec<Stroke> {
    let edges = &network.edges;
    let start_of = |s: StrokeEdge| {
        let e = &edges[s.edge as usize];
        if s.reversed { e.to } else { e.from }
    };
    let end_of = |s: StrokeEdge| {
        let e = &edges[s.edge as usize];
        if s.reversed { e.from } else { e.to }
    };
    // The edge end that continues the road: the other one where exactly two meet, else the
    // paired one at a junction.
    let other = |node: u32, arrived: EdgeEnd| -> Option<EdgeEnd> {
        let here = &ends[node as usize];
        if here.len() == 2 {
            return here.iter().copied().find(|&end| end != arrived);
        }
        pairs.get(&arrived).copied()
    };

    let mut used = vec![false; edges.len()];
    let mut strokes = Vec::new();
    for first in 0..edges.len() {
        if !usable[first] || used[first] {
            continue;
        }
        used[first] = true;
        let first = StrokeEdge { edge: first as u32, reversed: false };
        let mut chain = vec![first];
        let mut closed = false;

        // Forwards from the end of the first edge.
        loop {
            let last = *chain.last().unwrap_or(&first);
            let arrived = (last.edge, last.reversed);
            let Some((edge, at_from)) = other(end_of(last), arrived) else {
                break;
            };
            if edge == first.edge {
                closed = true;
                break;
            }
            if used[edge as usize] {
                break;
            }
            used[edge as usize] = true;
            chain.push(StrokeEdge { edge, reversed: !at_from });
        }
        // Backwards from the start of the first edge.
        if !closed {
            let mut before = Vec::new();
            let mut head = first;
            loop {
                let arrived = (head.edge, !head.reversed);
                let Some((edge, at_from)) = other(start_of(head), arrived) else {
                    break;
                };
                if used[edge as usize] {
                    break;
                }
                used[edge as usize] = true;
                head = StrokeEdge { edge, reversed: at_from };
                before.push(head);
            }
            before.reverse();
            before.extend(chain);
            chain = before;
        }
        let (start_node, end_node) = (start_of(chain[0]), end_of(*chain.last().unwrap_or(&first)));
        // A loop that closes at a junction is drawn as a road with both ends at that junction.
        let closed = closed && ends[start_node as usize].len() == 2;
        strokes.push(Stroke { edges: chain, start_node, end_node, closed });
    }
    strokes
}
