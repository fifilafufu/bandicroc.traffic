//! Automated geometry checks, run on every build (they are cheap for a Sandbox and are part of
//! the tests for whole cities):
//!
//! - junction outlines are simple (no crossing edges), counter-clockwise, contain their node and
//!   are fully covered by their triangles;
//! - every road reaches its junction: the road surface's two end points lie on the junction
//!   outline (or inside it, for a convex fallback outline), so there is no gap;
//! - road surfaces never fold back on themselves (an edge running backwards);
//! - wherever the width is steady it is the lanes × the lane width;
//! - every marking lies on the road surface;
//! - every road's middle is covered by surface;
//! - outward vectors are finite and limited.

use crate::geom::V2;
use crate::mesh::{Fill, Marking};
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum IssueKind {
    /// A junction outline crosses itself, runs clockwise, or does not contain its node.
    JunctionOutline,
    /// A junction's triangles do not cover its outline exactly.
    JunctionTriangles,
    /// A road surface does not end exactly on its junction's outline.
    MouthGap,
    /// A road edge runs backwards (the surface folds over itself, e.g. in a curve too tight for
    /// the road's width).
    Fold,
    /// A steady width differs from lanes × lane width.
    Width,
    /// A marking lies (partly) off the road surface.
    MarkingOffRoad,
    /// A road's middle is not covered by surface.
    Uncovered,
    /// An outward vector is not finite or too long.
    Outward,
    /// A junction outline has a corner sharper than MIN_CORNER_DEG (other than at a road mouth).
    Spike,
    /// The shapes of two junctions on the same level overlap.
    JunctionOverlap,
    /// A branch does not start exactly on the lanes it is attached to.
    SplitGap,
    /// Two branches of a split cross or overlap after their gore.
    BranchOverlap,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Issue {
    pub kind: IssueKind,
    pub at: V2,
    pub road: Option<u32>,
    /// The size of the problem (metres), where it has one.
    pub amount: f64,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct GeometryReport {
    /// Points tested.
    pub samples: usize,
    pub issues: Vec<Issue>,
}

impl GeometryReport {
    pub fn is_clean(&self) -> bool {
        self.issues.is_empty()
    }

    pub fn count(&self, kind: IssueKind) -> usize {
        self.issues.iter().filter(|i| i.kind == kind).count()
    }

    pub(crate) fn add(&mut self, kind: IssueKind, at: V2, road: Option<u32>, amount: f64) {
        self.issues.push(Issue { kind, at, road, amount });
    }
}

/// Triangles indexed on a grid, for "is this point on a road surface?".
pub(crate) struct Coverage<'a> {
    fills: &'a [Fill],
    cell: f64,
    grid: HashMap<(i64, i64), Vec<(usize, usize)>>,
}

impl<'a> Coverage<'a> {
    pub(crate) fn new(fills: &'a [Fill]) -> Self {
        let cell = 20.0;
        let mut grid: HashMap<(i64, i64), Vec<(usize, usize)>> = HashMap::new();
        for (f, fill) in fills.iter().enumerate() {
            for (t, tri) in fill.triangles.iter().enumerate() {
                let p = tri.map(|i| fill.vertices[i as usize]);
                let x0 = p.iter().map(|v| v.x).fold(f64::INFINITY, f64::min);
                let x1 = p.iter().map(|v| v.x).fold(f64::NEG_INFINITY, f64::max);
                let y0 = p.iter().map(|v| v.y).fold(f64::INFINITY, f64::min);
                let y1 = p.iter().map(|v| v.y).fold(f64::NEG_INFINITY, f64::max);
                for gx in (x0 / cell).floor() as i64..=(x1 / cell).floor() as i64 {
                    for gy in (y0 / cell).floor() as i64..=(y1 / cell).floor() as i64 {
                        grid.entry((gx, gy)).or_default().push((f, t));
                    }
                }
            }
        }
        Coverage { fills, cell, grid }
    }

    /// Is `p` on a surface of `level` (within `tolerance` metres)?
    pub(crate) fn covered(&self, p: V2, level: i8, tolerance: f64) -> bool {
        let key = ((p.x / self.cell).floor() as i64, (p.y / self.cell).floor() as i64);
        self.grid.get(&key).is_some_and(|list| {
            list.iter().any(|&(f, t)| {
                let fill = &self.fills[f];
                fill.level == level && {
                    let [a, b, c] = fill.triangles[t].map(|i| fill.vertices[i as usize]);
                    inside_triangle(p, a, b, c, tolerance)
                }
            })
        })
    }
}

fn inside_triangle(p: V2, a: V2, b: V2, c: V2, tolerance: f64) -> bool {
    let area = (b - a).cross(c - a);
    if area.abs() < 1e-12 {
        return false;
    }
    let s = area.signum();
    let side = |u: V2, v: V2| s * (v - u).cross(p - u) / (v - u).len().max(1e-12);
    side(a, b) >= -tolerance && side(b, c) >= -tolerance && side(c, a) >= -tolerance
}

/// Checks that need the finished surfaces: markings on the road, outward vectors.
pub(crate) fn check_surfaces(fills: &[Fill], markings: &[Marking], report: &mut GeometryReport) {
    let coverage = Coverage::new(fills);
    for m in markings {
        for &v in &m.vertices {
            report.samples += 1;
            if !coverage.covered(v, m.level, 0.02) {
                report.add(IssueKind::MarkingOffRoad, v, None, 0.0);
            }
        }
    }
    for f in fills {
        for (&o, &v) in f.outward.iter().zip(&f.vertices) {
            if !o.is_finite() || o.len() > 3.01 {
                report.add(IssueKind::Outward, v, f.road, o.len());
            }
        }
    }
}

/// Is every point covered by surface on its level?
pub(crate) fn check_covered(fills: &[Fill], points: &[(V2, i8, u32)], report: &mut GeometryReport) {
    let coverage = Coverage::new(fills);
    for &(p, level, road) in points {
        report.samples += 1;
        if !coverage.covered(p, level, 0.02) {
            report.add(IssueKind::Uncovered, p, Some(road), 0.0);
        }
    }
}
