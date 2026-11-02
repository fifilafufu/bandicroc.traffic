//! Ports: the lanes at a road's free end, where other roads can attach to some of the lanes (a
//! split into branches, or branches merging into one road).
//!
//! Looking out of the road end, lanes are counted from the left. With right-hand traffic the
//! lanes heading into the road are on the left and those leaving it on the right. A branch takes
//! a run of neighbouring lanes (a *slot*); its own lanes follow from them, so it continues exactly
//! those lanes.

use crate::chain::{Chain, End, Section};
use crate::geom::V2;
use crate::model::{LaneSlot, RoadModel};
use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PortLane {
    /// Left and right boundary, as offsets from the road end's middle (left positive, looking
    /// out of the road).
    pub left: f64,
    pub right: f64,
    /// Traffic heads into the road on this lane.
    pub inbound: bool,
    /// The road attached to this lane, if any.
    pub used_by: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Port {
    pub road: u32,
    /// The road's `to` end (else its `from` end).
    pub at_end: bool,
    pub node: u32,
    /// The middle of the road end, the direction out of the road and the unit vector to its
    /// left (offsets are measured along it).
    pub origin: V2,
    pub dir: V2,
    pub side: V2,
    pub edge_left: f64,
    pub edge_right: f64,
    pub lanes: Vec<PortLane>,
    pub level: i8,
    #[serde(skip)]
    pub section: Section,
}

/// A slot's place on its port and the cross-section it gives the branch.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Slice {
    /// The middle of the slot (where the branch starts) and its boundaries (offsets).
    pub centre: V2,
    pub left: f64,
    pub right: f64,
    pub inbound: u8,
    pub outbound: u8,
    /// Looking out of the port (inbound lanes on the left).
    pub section: Section,
}

/// The ports of every free road end (a node only that road uses), from the built chains.
pub fn ports(model: &RoadModel, chains: &[Chain]) -> Vec<Port> {
    let slots = model.slots();
    let mut out = Vec::new();
    for c in chains {
        for at_chain_start in [true, false] {
            let end = if at_chain_start { c.start } else { c.end };
            let node = match end {
                Some(End::DeadEnd(n) | End::Split(n)) => n,
                _ => continue,
            };
            let s = if at_chain_start { 0.0 } else { c.length() };
            let piece = c.piece_at(if at_chain_start { 0.0 } else { (c.length() - 1e-9).max(0.0) });
            let Some(road) = model.road(piece.road) else { continue };
            // Branch ends are attached, not free.
            if (road.from == node && road.start_slot.is_some()) || (road.to == node && road.end_slot.is_some()) {
                continue;
            }
            let at_end = road.to == node;
            let (sec, _) = c.section_at(s);
            let o = sec.offsets();
            let lw = sec.lane_w;
            let (nl, nr) = (piece.left, piece.right);
            // Lanes left to right in the chain's direction: (left, right, moves along the chain).
            let mut lanes: Vec<(f64, f64, bool)> = (0..nl)
                .map(|i| {
                    let k = f64::from(nl - i);
                    (o[2] + k * lw, o[2] + (k - 1.0) * lw, false)
                })
                .chain((0..nr).map(|j| {
                    let k = f64::from(j);
                    (o[5] - k * lw, o[5] - (k + 1.0) * lw, true)
                }))
                .collect();
            let dir = c.dir_at(if at_chain_start { 1e-6 } else { c.length() - 1e-6 });
            let m = c.miter_at(s).norm();
            let (dir, side, edge_left, edge_right, section) = if at_chain_start {
                // Looking out of the start: mirrored, and lanes along the chain head into it.
                lanes = lanes.into_iter().rev().map(|(l, r, along)| (-r, -l, along)).collect();
                (-dir, -m, -o[7], -o[0], sec.mirrored())
            } else {
                lanes = lanes.into_iter().map(|(l, r, along)| (l, r, !along)).collect();
                (dir, m, o[0], o[7], sec)
            };
            // After mapping, the flag means "heads into the road".
            let lanes: Vec<PortLane> = lanes
                .into_iter()
                .enumerate()
                .map(|(i, (left, right, inbound))| PortLane {
                    left,
                    right,
                    inbound,
                    used_by: slots
                        .iter()
                        .find(|(_, _, sl)| {
                            sl.road == road.id
                                && sl.at_end == at_end
                                && (sl.first as usize..(sl.first + sl.count) as usize).contains(&i)
                        })
                        .map(|(id, _, _)| *id),
                })
                .collect();
            out.push(Port {
                road: road.id,
                at_end,
                node,
                origin: c.centre_at(s),
                dir,
                side,
                edge_left,
                edge_right,
                lanes,
                level: piece.level,
                section,
            });
        }
    }
    out
}

/// The slice of a port a slot takes, or None if the slot does not fit the port.
pub fn slice(port: &Port, slot: &LaneSlot) -> Option<Slice> {
    slice_with(port, slot, false)
}

/// The slice of a branch that continues the road straight on: it has the road's shoulder on its
/// inner sides too (overlapping its neighbours), so its cross-section already matches its own
/// and its outer edge runs on without a bump.
pub fn slice_straight(port: &Port, slot: &LaneSlot) -> Option<Slice> {
    slice_with(port, slot, true)
}

fn slice_with(port: &Port, slot: &LaneSlot, straight: bool) -> Option<Slice> {
    let n = port.lanes.len();
    let (first, count) = (slot.first as usize, slot.count as usize);
    if count == 0 || first + count > n {
        return None;
    }
    let lanes = &port.lanes[first..first + count];
    // Inbound lanes must all be left of the outbound ones (they always are on a port).
    let inbound = lanes.iter().filter(|l| l.inbound).count();
    if lanes.iter().take(inbound).any(|l| !l.inbound) {
        return None;
    }
    let left = if first == 0 { port.edge_left } else { lanes[0].left };
    let right = if first + count == n { port.edge_right } else { lanes[count - 1].right };
    let shoulder = if straight { port.section.shoulder_l.max(port.section.shoulder_r) } else { 0.0 };
    let (outer_l, outer_r) =
        (if first == 0 { left } else { left + shoulder }, if first + count == n { right } else { right - shoulder });
    let lw = port.section.lane_w;
    // The gap between the inbound and outbound lanes of the slot (a median), if any.
    let middle = if inbound > 0 && inbound < count { lanes[inbound - 1].right - lanes[inbound].left } else { 0.0 };
    let section = Section {
        shoulder_l: outer_l - lanes[0].left,
        lanes_l: inbound as f64 * lw,
        inner_l: 0.0,
        median: middle.max(0.0),
        inner_r: 0.0,
        lanes_r: (count - inbound) as f64 * lw,
        shoulder_r: lanes[count - 1].right - outer_r,
        lane_w: lw,
    };
    Some(Slice {
        centre: port.origin + port.side * ((outer_l + outer_r) / 2.0),
        left,
        right,
        inbound: inbound as u8,
        outbound: (count - inbound) as u8,
        section,
    })
}

/// The port a slot refers to.
pub fn port_of<'a>(ports: &'a [Port], slot: &LaneSlot) -> Option<&'a Port> {
    ports.iter().find(|p| p.road == slot.road && p.at_end == slot.at_end)
}
