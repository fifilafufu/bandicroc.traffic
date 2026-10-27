//! Road markings: thin lines along the drawn roads, from the profile's rules.
//!
//! - Lines between lanes of the same direction: dashed (only where the width is steady, so they
//!   never cut through a taper).
//! - Centre line between the two directions of a two-way road: solid; double where the class asks
//!   for it, or where both directions have two or more lanes.
//! - Edge lines along both sides of main roads: solid. The left edge of a one-way carriageway may
//!   have its own colour (yellow in the USA).
//!
//! Every line is an offset of the road's centreline (so it follows curves and tapers) and stops
//! where a junction shape begins. Each line is drawn as a thin strip with a side vector per vertex,
//! so the map can keep it at least one pixel wide when zoomed out.

use crate::geom::V2;
use crate::{Shaped, Style};
use tm_profile::CentreLine;

/// Edge lines sit this far inside the kerb.
const EDGE_INSET_M: f64 = 0.3;

/// One marking line piece, ready to draw.
#[derive(Debug, Clone, PartialEq)]
pub struct Marking {
    pub level: i8,
    /// 0 = white, 1 = yellow.
    pub color: u8,
    pub vertices: Vec<V2>,
    /// Per vertex: unit side vector pointing away from the line's centre.
    pub side: Vec<V2>,
    pub triangles: Vec<[u32; 3]>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Line {
    EdgeLeft,
    EdgeRight,
    /// 0 = a single centre line; 1 and 2 = the two lines of a double one.
    Centre(u8),
    /// Between left-half lanes k and k + 1 (counted from the left edge).
    LaneLeft(u8),
    /// Between right-half lanes k and k + 1 (counted from the right edge).
    LaneRight(u8),
}

/// The markings of one stroke. `blocked` holds the stretches (from, to) covered by junctions.
pub(crate) fn stroke_markings(sh: &Shaped, style: &Style, blocked: &[(f64, f64)]) -> Vec<Marking> {
    let n = sh.pts.len();
    if n < 2 {
        return Vec::new();
    }
    let lw = style.lane_width_m;
    let mk = &style.markings;
    let run_of = |i: usize| sh.run_start.partition_point(|&k| k <= i).saturating_sub(1).min(sh.runs.len() - 1);

    // Lines present at point i (for segment class `run`), with their offsets from the centreline.
    let lines_at = |i: usize, run: usize| -> Vec<(Line, f64)> {
        let class = style.class(sh.runs[run].class);
        let (hw, wl, wr) = (sh.hw[i], sh.wl[i], sh.wr[i]);
        let mut out = Vec::new();
        if class.edge_lines {
            out.push((Line::EdgeLeft, hw - EDGE_INSET_M));
            out.push((Line::EdgeRight, -hw + EDGE_INSET_M));
        }
        let two_way = wl > 0.01 && wr > 0.01;
        if two_way && class.centre_line != CentreLine::None {
            let c = hw - wl;
            let wide = wl >= 2.0 * lw - 0.01 && wr >= 2.0 * lw - 0.01;
            if class.centre_line == CentreLine::Double || wide {
                let d = (mk.double_spacing_m + mk.line_width_m) / 2.0;
                out.push((Line::Centre(1), c + d));
                out.push((Line::Centre(2), c - d));
            } else {
                out.push((Line::Centre(0), c));
            }
        }
        if class.lane_markings && sh.steady[i] {
            let lanes = |w: f64| (w / lw).round() as u8;
            for k in 1..lanes(wl) {
                out.push((Line::LaneLeft(k), hw - f64::from(k) * lw));
            }
            for k in 1..lanes(wr) {
                out.push((Line::LaneRight(k), -hw + f64::from(k) * lw));
            }
        }
        out
    };
    let color = |line: Line, i: usize| -> u8 {
        match line {
            Line::Centre(_) => mk.centre,
            Line::LaneLeft(_) | Line::LaneRight(_) => mk.lane,
            // The traffic's left edge of a one-way carriageway.
            Line::EdgeLeft if sh.wl[i] <= 0.01 => mk.one_way_left_edge,
            Line::EdgeRight if sh.wr[i] <= 0.01 => mk.one_way_left_edge,
            Line::EdgeLeft | Line::EdgeRight => mk.edge,
        }
    };
    let dashed = |line: Line| matches!(line, Line::LaneLeft(_) | Line::LaneRight(_));
    let period = mk.lane_dash_m + mk.lane_gap_m;

    let mut open: Vec<OpenLine> = Vec::new();
    let mut done: Vec<OpenLine> = Vec::new();
    for i in 0..n - 1 {
        let run = run_of(i);
        let level = sh.runs[run].layer;
        let (s0, s1) = (sh.s[i], sh.s[i + 1]);
        if level < 0 || s1 - s0 < 1e-9 {
            continue; // no markings in tunnels
        }
        let (a, b) = (lines_at(i, run), lines_at(i + 1, run));
        // Allowed stretches of this segment: outside junctions (and, for dashes, on the dashes).
        let free = subtract(&[(s0, s1)], blocked);
        for &(line, off0) in &a {
            let Some(&(_, off1)) = b.iter().find(|(l, _)| *l == line) else { continue };
            let pieces =
                if dashed(line) { intersect(&free, &dashes(s0, s1, mk.lane_dash_m, period)) } else { free.clone() };
            for (p0, p1) in pieces {
                let at = |s: f64| {
                    let f = (s - s0) / (s1 - s0);
                    let m = sh.miter[i].lerp(sh.miter[i + 1], f);
                    let off = off0 + (off1 - off0) * f;
                    (sh.pts[i].lerp(sh.pts[i + 1], f) + m * off, m.norm())
                };
                let (q0, q1) = (at(p0), at(p1));
                let col = color(line, i);
                // Continue an open polyline that ends exactly here, else start a new one.
                match open
                    .iter_mut()
                    .find(|o| o.line == line && o.color == col && o.level == level && (o.end - p0).abs() < 1e-6)
                {
                    Some(o) => {
                        o.pts.push(q1);
                        o.end = p1;
                    }
                    None => open.push(OpenLine { line, color: col, level, pts: vec![q0, q1], end: p1 }),
                }
            }
        }
        // Close the polylines that did not reach the end of this segment.
        let (keep, finished): (Vec<_>, Vec<_>) = open.into_iter().partition(|o| (o.end - s1).abs() < 1e-6);
        done.extend(finished);
        open = keep;
    }
    done.extend(open);
    done.into_iter()
        .filter(|o| o.pts.len() >= 2)
        .map(|o| strip(&o.pts, mk.line_width_m / 2.0, o.color, o.level))
        .collect()
}

/// A marking line being built: its points (position, side vector) and where along the road it
/// ends so far.
struct OpenLine {
    line: Line,
    color: u8,
    level: i8,
    pts: Vec<(V2, V2)>,
    end: f64,
}

/// A thin strip along the points: two vertices per point, `half` metres either side.
fn strip(pts: &[(V2, V2)], half: f64, color: u8, level: i8) -> Marking {
    let mut vertices = Vec::with_capacity(pts.len() * 2);
    let mut side = Vec::with_capacity(pts.len() * 2);
    for &(p, s) in pts {
        vertices.push(p + s * half);
        vertices.push(p - s * half);
        side.push(s);
        side.push(-s);
    }
    let triangles = (0..pts.len() as u32 - 1)
        .flat_map(|k| {
            let (l0, r0, l1, r1) = (2 * k, 2 * k + 1, 2 * k + 2, 2 * k + 3);
            [[l0, r0, l1], [r0, r1, l1]]
        })
        .collect();
    Marking { level, color, vertices, side, triangles }
}

/// The dash stretches between `s0` and `s1` (dashes start every `period` metres from 0).
fn dashes(s0: f64, s1: f64, dash: f64, period: f64) -> Vec<(f64, f64)> {
    let mut out = Vec::new();
    let mut k = (s0 / period).floor();
    loop {
        let (a, b) = (k * period, k * period + dash);
        if a >= s1 {
            break;
        }
        let (a, b) = (a.max(s0), b.min(s1));
        if b > a + 1e-6 {
            out.push((a, b));
        }
        k += 1.0;
    }
    out
}

/// Parts of the intervals `a` not covered by any of `b`.
fn subtract(a: &[(f64, f64)], b: &[(f64, f64)]) -> Vec<(f64, f64)> {
    let mut out = a.to_vec();
    for &(c0, c1) in b {
        out = out
            .into_iter()
            .flat_map(|(x0, x1)| {
                let mut parts = Vec::new();
                if c0 > x0 {
                    parts.push((x0, x1.min(c0)));
                }
                if c1 < x1 {
                    parts.push((x0.max(c1), x1));
                }
                parts.into_iter().filter(|(p, q)| q - p > 1e-6)
            })
            .collect();
    }
    out
}

/// Overlaps of two sets of intervals.
fn intersect(a: &[(f64, f64)], b: &[(f64, f64)]) -> Vec<(f64, f64)> {
    let mut out = Vec::new();
    for &(a0, a1) in a {
        for &(b0, b1) in b {
            let (x0, x1) = (a0.max(b0), a1.min(b1));
            if x1 > x0 + 1e-6 {
                out.push((x0, x1));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn interval_helpers() {
        assert_eq!(subtract(&[(0.0, 10.0)], &[(2.0, 3.0), (8.0, 12.0)]), vec![(0.0, 2.0), (3.0, 8.0)]);
        assert_eq!(dashes(10.0, 30.0, 4.0, 12.0), vec![(12.0, 16.0), (24.0, 28.0)]);
        assert_eq!(intersect(&[(0.0, 13.0)], &[(12.0, 16.0)]), vec![(12.0, 13.0)]);
    }
}
