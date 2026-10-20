//! Strokes: chains of edges merged into one continuous road wherever exactly two edges meet.
//!
//! OSM splits a road into many ways (at bridges, lane changes, speed limit changes…); the
//! importer splits again at junctions. Drawing each piece separately gives seams and bulges, so
//! the pieces are chained back together through every node where only two edges meet. The road
//! may change class, lanes or level along a stroke; it is still drawn as one surface (with a
//! taper or a level change), and it is cut into pieces by edge only for colour and picking.

use tm_network::Network;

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
type EdgeEnd = (u32, bool);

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

pub fn build_strokes(network: &Network, usable: &[bool], ends: &[Vec<EdgeEnd>]) -> Vec<Stroke> {
    let edges = &network.edges;
    let start_of = |s: StrokeEdge| {
        let e = &edges[s.edge as usize];
        if s.reversed { e.to } else { e.from }
    };
    let end_of = |s: StrokeEdge| {
        let e = &edges[s.edge as usize];
        if s.reversed { e.from } else { e.to }
    };
    // The other edge end at a node where exactly two meet.
    let other = |node: u32, arrived: EdgeEnd| -> Option<EdgeEnd> {
        let here = &ends[node as usize];
        if here.len() != 2 {
            return None;
        }
        here.iter().copied().find(|&end| end != arrived)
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
        strokes.push(Stroke { edges: chain, start_node, end_node, closed });
    }
    strokes
}
