//! Automated geometry checks of a built road mesh (run by the tests and the Poznań real-data
//! test, not at load time):
//!
//! - **junctions connected**: every road reaches its junction point, and the junction centre and
//!   a band along every road from the centre out past the junction shape are covered by surface;
//! - **no gaps between consecutive pieces**: neighbouring pieces of a road share their end
//!   vertices exactly;
//! - **width matches the lane count**: wherever the width is steady it is lanes × lane width;
//! - **no isolated lane-count spikes**: no short piece in the middle of a road whose neighbours
//!   on both sides have the same lanes (turn lanes before a junction excepted).

use crate::geom::V2;
use crate::width::{self, SMOOTH_MAX_M};
use crate::{Fill, Shaped};
use std::collections::HashMap;

/// One problem found, at a place (local metres, see `RoadMesh::projection`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GeometryIssue {
    pub at: V2,
    pub edge: Option<u32>,
    /// The size of the problem (metres of gap, metres of width difference, piece length…).
    pub amount: f64,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct GeometryReport {
    /// Points tested for coverage.
    pub samples: usize,
    /// A road does not reach its junction point, or the junction area has a hole.
    pub junction_gaps: Vec<GeometryIssue>,
    /// Consecutive pieces of a road that do not share their end vertices.
    pub joint_gaps: Vec<GeometryIssue>,
    /// Steady width different from lanes × lane width.
    pub width_mismatches: Vec<GeometryIssue>,
    /// A short piece whose neighbours have the same lanes, left in the drawn widths.
    pub lane_spikes: Vec<GeometryIssue>,
}

impl GeometryReport {
    pub fn is_clean(&self) -> bool {
        self.junction_gaps.is_empty()
            && self.joint_gaps.is_empty()
            && self.width_mismatches.is_empty()
            && self.lane_spikes.is_empty()
    }
}

/// A junction to check: its centre and its legs (stroke, `at`, `sign`, how far the shape reaches).
pub(crate) struct JunctionToCheck {
    pub centre: V2,
    pub legs: Vec<(usize, f64, f64, f64)>,
}

/// Triangles indexed on a grid, for "is this point on a road surface?".
struct Coverage<'a> {
    fills: &'a [Fill],
    cell: f64,
    grid: HashMap<(i64, i64), Vec<(usize, usize)>>,
}

impl<'a> Coverage<'a> {
    fn new(fills: &'a [Fill]) -> Self {
        let cell = 25.0;
        let mut grid: HashMap<(i64, i64), Vec<(usize, usize)>> = HashMap::new();
        for (f, fill) in fills.iter().enumerate() {
            for (t, tri) in fill.triangles.iter().enumerate() {
                let p = tri.map(|i| fill.vertices[i as usize]);
                let (x0, x1) = (
                    p.iter().map(|v| v.x).fold(f64::INFINITY, f64::min),
                    p.iter().map(|v| v.x).fold(f64::NEG_INFINITY, f64::max),
                );
                let (y0, y1) = (
                    p.iter().map(|v| v.y).fold(f64::INFINITY, f64::min),
                    p.iter().map(|v| v.y).fold(f64::NEG_INFINITY, f64::max),
                );
                for gx in (x0 / cell).floor() as i64..=(x1 / cell).floor() as i64 {
                    for gy in (y0 / cell).floor() as i64..=(y1 / cell).floor() as i64 {
                        grid.entry((gx, gy)).or_default().push((f, t));
                    }
                }
            }
        }
        Coverage { fills, cell, grid }
    }

    /// Is `p` inside a road or junction surface (within `tolerance` metres)?
    fn covered(&self, p: V2, tolerance: f64) -> bool {
        let key = ((p.x / self.cell).floor() as i64, (p.y / self.cell).floor() as i64);
        self.grid.get(&key).is_some_and(|list| {
            list.iter().any(|&(f, t)| {
                let fill = &self.fills[f];
                let [a, b, c] = fill.triangles[t].map(|i| fill.vertices[i as usize]);
                inside_triangle(p, a, b, c, tolerance)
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
    // Signed distances to the three sides (positive inside).
    let side = |u: V2, v: V2| s * (v - u).cross(p - u) / (v - u).len().max(1e-12);
    side(a, b) >= -tolerance && side(b, c) >= -tolerance && side(c, a) >= -tolerance
}

/// `joint_gaps` are found while the pieces are built (see `build`).
pub(crate) fn check(
    shaped: &[Shaped],
    fills: &[Fill],
    junctions: &[JunctionToCheck],
    lane_width_m: f64,
    joint_gaps: Vec<GeometryIssue>,
) -> GeometryReport {
    let mut report = GeometryReport { joint_gaps, ..GeometryReport::default() };
    let coverage = Coverage::new(fills);

    // Junctions: every road reaches the junction point; centre and road bands covered.
    for j in junctions {
        let test = |p: V2, edge: Option<u32>, report: &mut GeometryReport| {
            report.samples += 1;
            if !coverage.covered(p, 0.05) {
                report.junction_gaps.push(GeometryIssue { at: p, edge, amount: 0.0 });
                return false;
            }
            true
        };
        if !test(j.centre, None, &mut report) {
            continue;
        }
        for &(i, at, sign, reach) in &j.legs {
            let sh = &shaped[i];
            let (origin, _, hw) = sh.section_at(at);
            let edge = Some(sh.run_at(at, sign > 0.0).edge);
            let off = (origin - j.centre).len();
            if off > 0.05 {
                report.junction_gaps.push(GeometryIssue { at: origin, edge, amount: off });
                continue;
            }
            let room = if sign > 0.0 { sh.length() - at } else { at };
            let until = (reach + 2.0).min(room);
            let mut d = 0.0;
            while d <= until {
                let (c, dir, hw_here) = sh.section_at(at + sign * d);
                let side = dir.left() * (0.8 * hw_here.min(hw));
                for p in [c, c + side, c - side] {
                    if !test(p, edge, &mut report) {
                        break;
                    }
                }
                d += 0.5;
            }
        }
    }

    for sh in shaped {
        // Steady widths are whole lanes.
        for (k, &s) in sh.s.iter().enumerate() {
            if !sh.steady[k] {
                continue;
            }
            let lanes = |w: f64| (w / lane_width_m).round() * lane_width_m;
            let (wl, wr) = (sh.wl[k], sh.wr[k]);
            let diff = (wl - lanes(wl)).abs() + (wr - lanes(wr)).abs() + ((2.0 * sh.hw[k]) - (wl + wr)).abs();
            if diff > 0.01 && wl + wr > 1.0 {
                let run = sh.run_at(s, true);
                report.width_mismatches.push(GeometryIssue { at: sh.pts[k], edge: Some(run.edge), amount: diff });
            }
        }
        // No short piece between two pieces with the same lanes.
        let p = &sh.pieces;
        for i in 1..p.len().saturating_sub(1) {
            let (a, b) = (&p[i - 1], &p[i + 1]);
            let same = (a.left - b.left).abs() < 0.01 && (a.right - b.right).abs() < 0.01;
            if same && p[i].s1 - p[i].s0 <= SMOOTH_MAX_M && !width::turn_lanes(Some(a), &p[i], Some(b)) {
                let at = sh.section_at((p[i].s0 + p[i].s1) / 2.0).0;
                let edge = Some(sh.run_at(p[i].s0, true).edge);
                report.lane_spikes.push(GeometryIssue { at, edge, amount: p[i].s1 - p[i].s0 });
            }
        }
    }
    report
}
