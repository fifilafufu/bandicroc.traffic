//! The clean road system (D36), independent of OpenStreetMap.
//!
//! A road ([`Road`]) runs between two nodes along a smooth centreline of straight lines and
//! circular curves, with lanes per direction, a road class and a level (ground, bridge, tunnel).
//! Everything drawn is generated from that ([`build`]):
//!
//! 1. **Chains** ([`chain`]): roads joined end to end through nodes where only two road ends
//!    meet, so a road split for a lane change stays one continuous surface; widths are lanes ×
//!    the one lane width, with smooth tapers (design values from the profile) where lanes change.
//! 2. **Junctions** ([`junction`]): wherever three or more road ends meet, one shape with rounded
//!    kerb corners; each road surface starts exactly on the junction's outline.
//! 3. **Surfaces**, **kerb outline** (outward vectors), **bridge lift** and **markings**
//!    ([`markings`]), in the same binary format as before, so the map layers are shared.
//! 4. **Geometry checks** ([`check`]) on every build.
//!
//! The Sandbox edits the model with [`apply`]: every edit takes a model and returns a new one.

mod build;
pub mod chain;
pub mod check;
mod edit;
mod geom;
mod info;
pub mod junction;
pub mod markings;
mod mesh;
mod model;
pub mod ports;
pub mod split;
mod style;
#[cfg(test)]
mod tests;
mod tidy;

pub use build::{LIFT_M, MARKING_CLEARANCE_M, build, describe_junctions};
pub use check::{GeometryReport, Issue, IssueKind};
pub use edit::{
    Align, END_SNAP_M, Edit, EditOutcome, MAX_LANES, MAX_LEVEL, MAX_RING_M, MIN_LEVEL, MIN_RING_M, MIN_ROAD_M, apply,
};
pub use geom::{Projection, V2};
pub use info::{Guide, GuideKind, Preview, SandboxInfo, info, preview, preview_bytes, problem_messages};
pub use mesh::{Fill, FillKind, MESH_MAGIC, Marking, NO_ROAD, OUTWARD_SCALE, RoadMesh, Stats};
pub use model::{Arc, LaneSlot, Node, PathRef, Road, RoadModel, RoadProps, Seg, path_through, reverse_path};
pub use style::{ClassStyle, Dash, MarkingStyle, Style};
pub use tidy::{MIN_BODY_M, SNAP_GAP_M, tidy};

/// Where the Sandbox lies on the map (Poznań's centre, so the map's scale is the same as for the
/// test city; the Sandbox shows no base map).
pub const SANDBOX_ORIGIN: [f64; 2] = [16.93, 52.41];
