//! What the Sandbox tools need besides the drawing: the free road ends with their lanes (for
//! attaching roads to some lanes) and guide lines along every road (lane centres, lane edges and
//! road edges, for snapping), and a preview of an edit (the result and its problems).

use crate::build::build;
use crate::chain::chains;
use crate::check::{Issue, IssueKind};
use crate::edit::{Edit, EditOutcome, apply};
use crate::geom::V2;
use crate::junction::spread_legs;
use crate::mesh::RoadMesh;
use crate::model::RoadModel;
use crate::ports::{Port, ports};
use crate::split::attach_branches;
use crate::style::Style;
use serde::Serialize;
use tm_msg::Message;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum GuideKind {
    /// The middle of a lane.
    LaneCentre,
    /// A line between two lanes, or a lane's outer edge.
    LaneEdge,
    /// The road's middle line (for parallel and perpendicular snapping).
    Road,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Guide {
    pub road: u32,
    pub kind: GuideKind,
    pub points: Vec<V2>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SandboxInfo {
    pub ports: Vec<Port>,
    pub guides: Vec<Guide>,
}

/// Ports and guides of the model as drawn.
pub fn info(model: &RoadModel, style: &Style) -> SandboxInfo {
    let mut cs = chains(model, style);
    let node_pos = |n: u32| model.node(n).map_or(V2::default(), |n| n.at);
    spread_legs(&mut cs, &node_pos);
    attach_branches(model, &mut cs, style);
    let mut guides = Vec::new();
    for c in &cs {
        for p in &c.pieces {
            let ss: Vec<f64> = std::iter::once(p.s0)
                .chain(c.s.iter().copied().filter(|&s| s > p.s0 + 1e-6 && s < p.s1 - 1e-6))
                .chain(std::iter::once(p.s1))
                .collect();
            if ss.len() < 2 {
                continue;
            }
            // Offsets of every lane centre and lane boundary at s (left positive).
            let lines = |s: f64| {
                let (sec, _) = c.section_at(s);
                let o = sec.offsets();
                let mut edges = vec![o[1], o[6]];
                let mut centres = Vec::new();
                for k in 0..p.left {
                    let k = f64::from(k);
                    edges.push(o[2] + k * sec.lane_w);
                    centres.push(o[2] + (k + 0.5) * sec.lane_w);
                }
                for k in 0..p.right {
                    let k = f64::from(k);
                    edges.push(o[5] - k * sec.lane_w);
                    centres.push(o[5] - (k + 0.5) * sec.lane_w);
                }
                edges.sort_by(f64::total_cmp);
                edges.dedup_by(|a, b| (*a - *b).abs() < 1e-6);
                (edges, centres)
            };
            let (edges0, centres0) = lines(ss[0]);
            for (kind, count) in [(GuideKind::LaneEdge, edges0.len()), (GuideKind::LaneCentre, centres0.len())] {
                for i in 0..count {
                    let points = ss
                        .iter()
                        .map(|&s| {
                            let (e, ce) = lines(s);
                            let list = if kind == GuideKind::LaneEdge { e } else { ce };
                            let o = list.get(i).copied().unwrap_or(0.0);
                            c.centre_at(s) + c.miter_at(s) * o
                        })
                        .collect();
                    guides.push(Guide { road: p.road, kind, points });
                }
            }
            guides.push(Guide {
                road: p.road,
                kind: GuideKind::Road,
                points: ss.iter().map(|&s| c.centre_at(s)).collect(),
            });
        }
    }
    SandboxInfo { ports: ports(model, &cs), guides }
}

/// Problems that make a placement invalid (shown in red while drawing).
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Preview {
    /// The edit's result, or the reason it cannot be done.
    pub outcome: Option<EditOutcome>,
    pub error: Option<Message>,
    /// Geometry problems the result would have (message keys `sandbox.problem.<kind>`).
    pub problems: Vec<Message>,
}

/// Applies an edit for the preview: the outcome (or error), the drawing and its problems.
pub fn preview(model: &RoadModel, edit: &Edit, style: &Style, origin: [f64; 2]) -> (Preview, Option<RoadMesh>) {
    match apply(model, edit, style) {
        Err(error) => (Preview { outcome: None, error: Some(error), problems: Vec::new() }, None),
        Ok(outcome) => {
            let mesh = build(&outcome.model, style, origin);
            let problems = problem_messages(&mesh.report.issues);
            (Preview { outcome: Some(outcome), error: None, problems }, Some(mesh))
        }
    }
}

/// One message per kind of problem (in a fixed order).
pub fn problem_messages(issues: &[Issue]) -> Vec<Message> {
    let mut kinds: Vec<IssueKind> =
        issues.iter().map(|i| i.kind).filter(|k| *k != IssueKind::JunctionOverlap).collect();
    kinds.sort_by_key(|k| *k as u8);
    let mut out: Vec<Message> = Vec::new();
    for k in kinds {
        let m = Message::new(match k {
            IssueKind::JunctionOutline | IssueKind::JunctionTriangles | IssueKind::Spike => "sandbox.problem.junction",
            IssueKind::MouthGap | IssueKind::Uncovered | IssueKind::SplitGap => "sandbox.problem.gap",
            IssueKind::Fold => "sandbox.problem.fold",
            IssueKind::Width | IssueKind::Outward => "sandbox.problem.shape",
            IssueKind::MarkingOffRoad => "sandbox.problem.markings",
            IssueKind::BranchOverlap | IssueKind::JunctionOverlap => "sandbox.problem.overlap",
        });
        if !out.contains(&m) {
            out.push(m);
        }
    }
    out
}

/// The preview as bytes for the map: `u32 json_length` (little-endian), the `Preview` as JSON,
/// then the road mesh bytes of the result (none if the edit is not possible).
pub fn preview_bytes(model: &RoadModel, edit: &Edit, style: &Style, origin: [f64; 2]) -> Vec<u8> {
    let (p, mesh) = preview(model, edit, style, origin);
    let mut json = serde_json::to_vec(&p).unwrap_or_default();
    // Padded with spaces so the mesh starts on a 4-byte boundary.
    while (json.len() + 4) % 4 != 0 {
        json.push(b' ');
    }
    let mut out = (json.len() as u32).to_le_bytes().to_vec();
    out.extend_from_slice(&json);
    if let Some(mesh) = mesh {
        out.extend_from_slice(&mesh.to_bytes());
    }
    out
}
