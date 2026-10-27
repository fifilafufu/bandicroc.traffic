//! Road graphics: the road network as clean surfaces for the map, built once per city.
//!
//! 1. **Strokes** ([`stroke`]): edges are chained into continuous roads ("spines"), through every
//!    node where only two edges meet and through junctions along the straightest continuation,
//!    so a road keeps one steady shape and width instead of being cut at every side street.
//! 2. **Rings** ([`ring`]): roundabouts are replaced by their best-fitting circle or ellipse.
//! 3. **Shape**: each stroke's centreline is simplified and its corners rounded, never moving more
//!    than a fixed distance from the OSM line; its width comes from the lane counts with the same
//!    width for every lane, with gradual tapers from design values and no bulges ([`width`]).
//! 4. **Junctions**: every junction node becomes one shape: the legs' kerb lines joined with
//!    rounded corners. A road passing through gives two legs, a road ending there one.
//! 5. **Outline**: every vertex carries an *outward* vector. The map draws each level (lowest
//!    first) twice: once pushed outward by the kerb width in the kerb colour, then the surfaces
//!    on top. Whatever outline falls inside a road or junction is covered, so only the outer kerb
//!    of the whole level shows, and each level (tunnel, ground, bridge…) has its own outline.
//!    Pushing outward by a few pixels also gives the plain line style at city scale.
//! 6. **Markings** ([`markings`]): lane, centre and edge lines from the profile.
//!
//! Road surfaces are cut into pieces by edge (for colour and picking), but neighbouring pieces
//! share their end points exactly, so the surface stays continuous.

mod check;
mod faces;
mod geom;
mod junction;
mod markings;
mod ring;
mod stroke;
#[cfg(test)]
mod tests;
mod width;

use check::JunctionToCheck;
pub use check::{GeometryIssue, GeometryReport};
use faces::{ShortLink, enclosed_faces};
pub use geom::{CurveDetail, Projection, V2, round_corners, simplify, smooth};
use geom::{Original, round_corners_bounded, smoothstep};

pub use junction::{JunctionIssue, JunctionProblem};
use junction::{Leg, junction_shape};
pub use markings::Marking;
use ring::Rings;
pub use ring::{Ring, RingShape};
use std::cmp::Reverse;
use std::collections::HashMap;
use stroke::{Stroke, build_strokes, node_ends, through_pairs};
use tm_network::Network;
use tm_profile::{CentreLine, MarkingColor, Profile};

/// How a road class is drawn (from the profile's `display` block).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ClassStyle {
    pub kerb_radius_m: f64,
    pub curve_radius_m: f64,
    /// Taper length per metre of width change.
    pub taper_ratio: f64,
    pub lane_markings: bool,
    pub centre_line: CentreLine,
    pub edge_lines: bool,
}

impl ClassStyle {
    const FALLBACK: ClassStyle = ClassStyle {
        kerb_radius_m: 6.0,
        curve_radius_m: 20.0,
        taper_ratio: 8.0,
        lane_markings: false,
        centre_line: CentreLine::None,
        edge_lines: false,
    };
}

/// Marking values from the profile; colours as 0 = white, 1 = yellow.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MarkingStyle {
    pub line_width_m: f64,
    pub lane_dash_m: f64,
    pub lane_gap_m: f64,
    pub double_spacing_m: f64,
    pub lane: u8,
    pub edge: u8,
    pub centre: u8,
    pub one_way_left_edge: u8,
}

/// Everything the road graphics take from the country profile.
#[derive(Debug, Clone, PartialEq)]
pub struct Style {
    /// By class index of the network (`Network::class_keys`).
    pub classes: Vec<ClassStyle>,
    /// Drawn width of every lane.
    pub lane_width_m: f64,
    pub markings: MarkingStyle,
}

impl Style {
    pub fn from_profile(profile: &Profile, class_keys: &[String]) -> Style {
        let classes = class_keys
            .iter()
            .map(|key| {
                profile.road_classes.iter().find(|c| &c.key == key).map_or(ClassStyle::FALLBACK, |c| ClassStyle {
                    kerb_radius_m: f64::from(c.display.kerb_radius_m),
                    curve_radius_m: f64::from(c.display.curve_radius_m),
                    taper_ratio: f64::from(c.display.taper_ratio),
                    lane_markings: c.display.lane_markings,
                    centre_line: c.display.centre_line,
                    edge_lines: c.display.edge_lines,
                })
            })
            .collect();
        let m = &profile.drawing.markings;
        let color = |c: MarkingColor| match c {
            MarkingColor::White => 0,
            MarkingColor::Yellow => 1,
        };
        Style {
            classes,
            lane_width_m: f64::from(profile.drawing.lane_width_m),
            markings: MarkingStyle {
                line_width_m: f64::from(m.lines.lane_short.width_m),
                lane_dash_m: f64::from(m.lines.lane_short.dash_m),
                lane_gap_m: f64::from(m.lines.lane_short.gap_m),
                double_spacing_m: f64::from(m.lines.centre.spacing_m),
                lane: color(m.colors.lane),
                edge: color(m.colors.edge),
                centre: color(m.colors.centre),
                one_way_left_edge: color(m.colors.one_way_left_edge),
            },
        }
    }

    fn class(&self, class: u8) -> ClassStyle {
        self.classes.get(class as usize).copied().unwrap_or(ClassStyle::FALLBACK)
    }
}

/// OSM centreline points closer than this to the simplified line are dropped (removes the small
/// wobbles of hand-drawn OSM lines).
pub const SIMPLIFY_TOLERANCE_M: f64 = 1.0;
/// The drawn centreline never strays farther than this from the OSM centreline (roundabouts
/// fitted to a ring, and roads joined to them, follow the ring instead).
pub const MAX_OFFSET_M: f64 = 1.5;
/// Where roads meet, every road bends onto one common point (the main road's drawn line, or the
/// fitted roundabout ring) over at most this distance, so roads always reach each other.
pub const JOIN_M: f64 = 15.0;
/// A road between two junction nodes no longer than the crossing roads' width plus this (and
/// at most FACE_MAX_LINK_M) can enclose a paved area inside a junction (see `faces`).
const FACE_EXTRA_M: f64 = 12.0;
const FACE_MAX_LINK_M: f64 = 40.0;
/// Outward vectors are at most this long (sharp corners are limited).
const MAX_OUTWARD: f64 = 3.0;
/// Markings stop this far before the junction shape.
const MARKING_CLEARANCE_M: f64 = 0.5;
/// No markings on a piece between two junction nodes closer than this (inside a large junction
/// made of several nodes).
pub const NO_MARKING_LINK_M: f64 = 30.0;
/// A bridge "rises" over this distance from where it leaves a lower road: its shadow and strong
/// outline grow from nothing, so the road flows seamlessly onto the bridge.
pub const LIFT_M: f64 = 25.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FillKind {
    Road = 0,
    Junction = 1,
}

/// One road surface piece or junction shape, already cut into triangles.
#[derive(Debug, Clone, PartialEq)]
pub struct Fill {
    pub level: i8,
    pub class: u8,
    pub kind: FillKind,
    /// The edge it belongs to (for a junction: its most important road), for picking.
    pub edge: Option<u32>,
    pub vertices: Vec<V2>,
    /// Per vertex: moving every vertex by `outward × d` grows the shape by `d` where it has a
    /// kerb (the sides and dead ends), not where it joins another surface.
    pub outward: Vec<V2>,
    /// The same for the city-scale line style, which also widens across every road end so that
    /// lines meet without notches (junction shapes are not widened there).
    pub line_outward: Vec<V2>,
    /// Per vertex, 0…1: how far above the level below the surface is drawn (0 on the ground and
    /// where a bridge leaves a lower road, 1 on the bridge proper). The map grows a bridge's
    /// shadow and outline with it.
    pub lift: Vec<f32>,
    /// Indices into `vertices`.
    pub triangles: Vec<[u32; 3]>,
}

#[derive(Debug, Clone)]
pub struct RoadMesh {
    pub projection: Projection,
    pub fills: Vec<Fill>,
    pub markings: Vec<Marking>,
    /// The fitted roundabouts.
    pub rings: Vec<Ring>,
    /// Junction shapes that fail the shape check even in their minimal form (see `junction`).
    pub junction_issues: Vec<JunctionIssue>,
    pub stats: Stats,
    /// The geometry checks (only from `build_checked`).
    pub report: Option<GeometryReport>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Stats {
    pub strokes: usize,
    pub junctions: usize,
    /// Paved areas enclosed by short roads inside larger junctions.
    pub filled_faces: usize,
    /// Junctions whose rounded shape failed the check and were drawn in their minimal form.
    pub junction_fallbacks: usize,
    pub vertices: usize,
    pub triangles: usize,
    pub marking_vertices: usize,
    pub ring_circles: usize,
    pub ring_ellipses: usize,
    /// Roundabouts left as drawn in OSM (not closed, or neither a circle nor an ellipse).
    pub rings_unfitted: usize,
    /// Largest distance between a rounded curve and the OSM centreline (≤ MAX_OFFSET_M).
    pub max_offset_m: f64,
    /// Tiny dead-end pieces sticking out of a junction (an OSM way overshooting it), left out.
    pub stubs_removed: usize,
    /// Short tunnels with nothing above them, drawn at street level (see SHORT_TUNNEL_M).
    pub passages: usize,
}

/// One edge's stretch of a stroke.
#[derive(Debug, Clone, Copy)]
struct Run {
    edge: u32,
    class: u8,
    layer: i8,
    /// Lanes against and along the stroke's direction (left and right of its centreline).
    lanes_left: u8,
    lanes_right: u8,
}

/// A stroke after simplification, rounding and widths.
struct Shaped {
    pts: Vec<V2>,
    /// Distance along the drawn line.
    s: Vec<f64>,
    /// Half the road width.
    hw: Vec<f64>,
    /// Width of the left and right halves (lanes against and along the stroke's direction).
    wl: Vec<f64>,
    wr: Vec<f64>,
    /// The width is steady here (not inside a taper).
    steady: Vec<bool>,
    /// Side offset direction per point (left normal, lengthened at bends so the sides stay parallel).
    miter: Vec<V2>,
    runs: Vec<Run>,
    /// First point of each run; run k ends where run k + 1 starts (the last at the last point).
    run_start: Vec<usize>,
    /// The node where each run starts (run 0: the stroke's start node).
    run_node: Vec<u32>,
    start_node: u32,
    end_node: u32,
    closed: bool,
    /// Largest distance of a rounded curve from the OSM line.
    max_offset: f64,
    /// The steady pieces of the width profile (after the lane rules).
    pieces: Vec<width::Piece>,
}

impl Shaped {
    fn length(&self) -> f64 {
        self.s.last().copied().unwrap_or(0.0)
    }

    fn run_end(&self, k: usize) -> usize {
        self.run_start.get(k + 1).copied().unwrap_or(self.pts.len() - 1)
    }

    /// Centre, direction and half width at distance `s` along the line.
    fn section_at(&self, s: f64) -> (V2, V2, f64) {
        let n = self.pts.len();
        let k = self.s.partition_point(|&x| x <= s).clamp(1, n - 1) - 1;
        let span = self.s[k + 1] - self.s[k];
        let f = if span > 1e-9 { ((s - self.s[k]) / span).clamp(0.0, 1.0) } else { 0.0 };
        let dir = (self.pts[k + 1] - self.pts[k]).norm();
        (self.pts[k].lerp(self.pts[k + 1], f), dir, self.hw[k] + (self.hw[k + 1] - self.hw[k]) * f)
    }

    /// Direction of the line at point `i` (of the segment after it, or before it at the end).
    fn direction_at(&self, i: usize) -> V2 {
        let n = self.pts.len();
        if i + 1 < n { (self.pts[i + 1] - self.pts[i]).norm() } else { (self.pts[n - 1] - self.pts[n - 2]).norm() }
    }

    /// The run just after distance `s` (`forward`) or just before it.
    fn run_at(&self, s: f64, forward: bool) -> Run {
        let k = (0..self.runs.len())
            .rev()
            .find(|&k| {
                let start = self.s[self.run_start[k]];
                if forward { start <= s + 1e-6 } else { start < s - 1e-6 }
            })
            .unwrap_or(0);
        self.runs[k]
    }

    /// The drawn centreline between distances `a` and `b` (a < b).
    fn between(&self, a: f64, b: f64) -> Vec<V2> {
        let mut out = vec![self.section_at(a).0];
        out.extend((0..self.pts.len()).filter(|&k| self.s[k] > a + 1e-6 && self.s[k] < b - 1e-6).map(|k| self.pts[k]));
        out.push(self.section_at(b).0);
        out
    }
}

/// Short ground pieces between two pieces on the same bridge or tunnel level take that level
/// (see SHORT_LEVEL_GAP_M).
fn join_level_gaps(shaped: &mut [Shaped], junction: &dyn Fn(u32) -> bool) {
    for sh in shaped.iter_mut() {
        for k in 1..sh.runs.len().saturating_sub(1) {
            let (before, after) = (sh.runs[k - 1].layer, sh.runs[k + 1].layer);
            let length = sh.s[sh.run_end(k)] - sh.s[sh.run_start[k]];
            let free = !junction(sh.run_node[k]) && !junction(sh.run_node[k + 1]);
            if sh.runs[k].layer == 0 && before == after && before != 0 && length < SHORT_LEVEL_GAP_M && free {
                sh.runs[k].layer = before;
            }
        }
    }
}

/// Puts short tunnels that no road crosses over on street level (see SHORT_TUNNEL_M). Returns
/// how many.
fn street_level_passages(shaped: &mut [Shaped]) -> usize {
    // Segments of every road not in a tunnel, on a grid.
    const CELL: f64 = 50.0;
    let cell = |p: V2| ((p.x / CELL).floor() as i64, (p.y / CELL).floor() as i64);
    let mut grid: HashMap<(i64, i64), Vec<(V2, V2)>> = HashMap::new();
    for sh in shaped.iter() {
        for (k, run) in sh.runs.iter().enumerate() {
            if run.layer < 0 {
                continue;
            }
            for i in sh.run_start[k]..sh.run_end(k) {
                let (a, b) = (sh.pts[i], sh.pts[i + 1]);
                let (ca, cb) = (cell(a), cell(b));
                for gx in ca.0.min(cb.0)..=ca.0.max(cb.0) {
                    for gy in ca.1.min(cb.1)..=ca.1.max(cb.1) {
                        grid.entry((gx, gy)).or_default().push((a, b));
                    }
                }
            }
        }
    }
    // Does the segment a–b properly cross any of those (not just touch at an end)?
    let crossed = |a: V2, b: V2| {
        let (ca, cb) = (cell(a), cell(b));
        (ca.0.min(cb.0)..=ca.0.max(cb.0)).any(|gx| {
            (ca.1.min(cb.1)..=ca.1.max(cb.1)).any(|gy| {
                grid.get(&(gx, gy)).is_some_and(|list| {
                    list.iter().any(|&(c, d)| {
                        geom::intersect(a, b - a, c, d - c)
                            .is_some_and(|(t, u)| t > 1e-3 && t < 1.0 - 1e-3 && u > 1e-3 && u < 1.0 - 1e-3)
                    })
                })
            })
        })
    };
    let mut count = 0;
    for sh in shaped.iter_mut() {
        // Stretches of consecutive tunnel runs.
        let mut k = 0;
        while k < sh.runs.len() {
            if sh.runs[k].layer >= 0 {
                k += 1;
                continue;
            }
            let first = k;
            while k < sh.runs.len() && sh.runs[k].layer < 0 {
                k += 1;
            }
            let (a, b) = (sh.run_start[first], sh.run_end(k - 1));
            let short = sh.s[b] - sh.s[a] < SHORT_TUNNEL_M;
            if short && !(a..b).any(|i| crossed(sh.pts[i], sh.pts[i + 1])) {
                for run in &mut sh.runs[first..k] {
                    run.layer = 0;
                }
                count += 1;
            }
        }
    }
    count
}

/// A junction node seen along a stroke.
#[derive(Debug, Clone, Copy)]
struct Crossing {
    at: f64,
    node: u32,
}

/// Builds the road graphics of a whole network.
pub fn build(network: &Network, style: &Style) -> RoadMesh {
    build_with(network, style, false)
}

/// Builds the road graphics and runs the geometry checks (`RoadMesh::report`).
pub fn build_checked(network: &Network, style: &Style) -> RoadMesh {
    build_with(network, style, true)
}

/// A dead-end piece shorter than this that sticks out of a junction is left out (an OSM way
/// overshooting its junction by a metre or two).
pub const STUB_M: f64 = 3.5;
/// A tunnel shorter than this with no road crossing over it is a covered passage (under a building
/// or a railway, neither of which is on the map): it is drawn at street level, so the street does
/// not look broken.
pub const SHORT_TUNNEL_M: f64 = 50.0;
/// A ground piece shorter than this between two pieces of the same bridge or tunnel level (and no
/// junction at its ends) is on that level too: one bridge or tunnel, not two with a gap.
pub const SHORT_LEVEL_GAP_M: f64 = 30.0;

fn build_with(network: &Network, style: &Style, checked: bool) -> RoadMesh {
    let b = &network.bounds;
    let projection = Projection::new([(b.min_lon + b.max_lon) / 2.0, (b.min_lat + b.max_lat) / 2.0]);
    let mut usable: Vec<bool> = network.edges.iter().map(|e| e.point_count >= 2 && e.length_m > 0.05).collect();
    let mut ends = node_ends(network, &usable);
    // Tiny stubs: a short edge from a junction to a node no other road uses.
    let mut stubs_removed = 0;
    for (i, e) in network.edges.iter().enumerate() {
        let (df, dt) = (ends[e.from as usize].len(), ends[e.to as usize].len());
        if usable[i] && f64::from(e.length_m) < STUB_M && ((df == 1 && dt >= 3) || (dt == 1 && df >= 3)) {
            usable[i] = false;
            stubs_removed += 1;
        }
    }
    if stubs_removed > 0 {
        ends = node_ends(network, &usable);
    }
    let degree = |node: u32| ends[node as usize].len();
    let rings = ring::fit_rings(network, &usable, &projection);
    let pairs = through_pairs(network, &usable, &ends, &projection, &|e| network.edges[e as usize].roundabout);
    let strokes: Vec<Stroke> = build_strokes(network, &usable, &ends, &pairs);
    let is_junction = |node: u32| degree(node) >= 3;
    // First pass: every road on its own (roundabout nodes already on their ring).
    let mut shaped: Vec<(usize, Shaped)> = strokes
        .iter()
        .enumerate()
        .filter_map(|(i, s)| {
            shape(s, network, &projection, style, &rings, &rings.node_pos, &is_junction).map(|sh| (i, sh))
        })
        .collect();
    // Where a road passes through a junction, its drawn line is where the roads meet: the most
    // important road passing through (then the longest) sets the point.
    let mut meet: HashMap<u32, (u8, f64, V2)> = HashMap::new();
    for (_, sh) in &shaped {
        for k in 1..sh.runs.len() {
            let node = sh.run_node[k];
            if !is_junction(node) || rings.node_pos.contains_key(&node) {
                continue;
            }
            let class = sh.runs[k].class.min(sh.runs[k - 1].class);
            let candidate = (class, -sh.length(), sh.pts[sh.run_start[k]]);
            let better = |old: &(u8, f64, V2)| (candidate.0, candidate.1) < (old.0, old.1);
            if meet.get(&node).is_none_or(better) {
                meet.insert(node, candidate);
            }
        }
    }
    let mut snap = rings.node_pos.clone();
    snap.extend(meet.iter().map(|(&n, &(_, _, p))| (n, p)));
    // Second pass: roads that touch one of those points but do not pass exactly through it.
    for (i, sh) in shaped.iter_mut() {
        let mut nodes = vec![(0usize, sh.start_node), (sh.pts.len() - 1, sh.end_node)];
        nodes.extend((1..sh.runs.len()).map(|k| (sh.run_start[k], sh.run_node[k])));
        let off = nodes.iter().any(|&(at, n)| meet.get(&n).is_some_and(|&(_, _, p)| (p - sh.pts[at]).len() > 1e-6));
        if off && let Some(again) = shape(&strokes[*i], network, &projection, style, &rings, &snap, &is_junction) {
            *sh = again;
        }
    }
    let mut shaped: Vec<Shaped> = shaped.into_iter().map(|(_, sh)| sh).collect();
    join_level_gaps(&mut shaped, &is_junction);
    let passages = street_level_passages(&mut shaped);

    // Junction nodes along every stroke, in order.
    let crossings: Vec<Vec<Crossing>> = shaped
        .iter()
        .map(|sh| {
            let mut v = Vec::new();
            if sh.closed {
                return v;
            }
            if degree(sh.start_node) >= 3 {
                v.push(Crossing { at: 0.0, node: sh.start_node });
            }
            for k in 1..sh.runs.len() {
                if degree(sh.run_node[k]) >= 3 {
                    v.push(Crossing { at: sh.s[sh.run_start[k]], node: sh.run_node[k] });
                }
            }
            if degree(sh.end_node) >= 3 {
                v.push(Crossing { at: sh.length(), node: sh.end_node });
            }
            v
        })
        .collect();

    // Legs at every junction node: (stroke, at, sign, limit).
    let mut legs_at: Vec<Vec<(usize, f64, f64, f64)>> = vec![Vec::new(); network.nodes.len()];
    for (i, list) in crossings.iter().enumerate() {
        let length = shaped[i].length();
        for (j, c) in list.iter().enumerate() {
            for sign in [1.0, -1.0] {
                if (sign < 0.0 && c.at < 1e-6) || (sign > 0.0 && c.at > length - 1e-6) {
                    continue;
                }
                // Cut back at most to just before the next junction, or most of the way to an end.
                let next = if sign > 0.0 { list.get(j + 1) } else { j.checked_sub(1).and_then(|k| list.get(k)) };
                let limit = match next {
                    Some(n) => 0.45 * (n.at - c.at).abs(),
                    None => 0.9 * if sign > 0.0 { length - c.at } else { c.at },
                };
                legs_at[c.node as usize].push((i, c.at, sign, limit));
            }
        }
    }
    let node_centre = |node: u32| {
        snap.get(&node).copied().unwrap_or_else(|| {
            let n = &network.nodes[node as usize];
            projection.to_local([n.lon, n.lat])
        })
    };

    let mut fills = Vec::new();
    let mut junction_issues = Vec::new();
    let mut blocked: Vec<Vec<(f64, f64)>> = vec![Vec::new(); shaped.len()];
    let mut stats = Stats {
        strokes: shaped.len(),
        ring_circles: rings.rings.iter().filter(|r| r.shape == RingShape::Circle).count(),
        ring_ellipses: rings.rings.iter().filter(|r| r.shape == RingShape::Ellipse).count(),
        rings_unfitted: rings.unfitted,
        max_offset_m: shaped.iter().map(|s| s.max_offset).fold(0.0, f64::max),
        stubs_removed,
        passages,
        ..Stats::default()
    };
    let mut to_check = Vec::new();
    // One shape per junction node, from the roads meeting there.
    for (node, here) in legs_at.iter().enumerate() {
        if here.len() < 2 {
            continue;
        }
        let legs = |along_rings: bool| -> Vec<Leg> {
            here.iter()
                .map(|&(i, at, sign, limit)| {
                    let sh = &shaped[i];
                    let run = sh.run_at(at, sign > 0.0);
                    let kerb = style.class(run.class).kerb_radius_m;
                    let mut leg = Leg::new(sh, i, at, sign, run.class, run.layer, run.edge, kerb, limit);
                    if along_rings && rings.edge_ring.contains_key(&run.edge) {
                        // A fitted ring is a true curve, never straight for long: its leg follows
                        // the ring's tangent and may be cut back along the curve (the corners are
                        // taken from the drawn ring, and the shape check still guards the result).
                        leg.dir = sh.section_at(at).1 * sign;
                        leg.max_setback = limit.min(3.0 * kerb);
                    }
                    leg
                })
                .collect()
        };
        let centre = node_centre(node as u32);
        let on_ring =
            here.iter().any(|&(i, at, sign, _)| rings.edge_ring.contains_key(&shaped[i].run_at(at, sign > 0.0).edge));
        let mut junction = junction_shape(&shaped, legs(on_ring), centre);
        if on_ring && junction.fallback {
            // The rounded corners along the ring did not pass the check: try the usual legs
            // before settling for the minimal shape.
            junction = junction_shape(&shaped, legs(false), centre);
        }
        for &(i, at, sign, reach) in &junction.reach {
            let end = at + sign * (reach + MARKING_CLEARANCE_M);
            blocked[i].push((at.min(end), at.max(end)));
        }
        if checked {
            to_check.push(JunctionToCheck { centre, legs: junction.reach.clone() });
        }
        fills.push(junction.fill);
        junction_issues.extend(junction.issue);
        stats.junction_fallbacks += usize::from(junction.fallback);
        stats.junctions += 1;
    }

    // Short roads between two junction nodes (e.g. between the carriageways of a dual-carriageway
    // crossing): the area they enclose is paved too.
    let mut short_links = Vec::new();
    for (i, list) in crossings.iter().enumerate() {
        let sh = &shaped[i];
        for pair in list.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            let (run_a, run_b) = (sh.run_at(a.at, true), sh.run_at(b.at, false));
            if a.node == b.node || run_a.layer != run_b.layer {
                continue;
            }
            // The widest other road at either end.
            let widest_other = [(a, 1.0), (b, -1.0)]
                .iter()
                .flat_map(|&(c, inward)| {
                    legs_at[c.node as usize]
                        .iter()
                        .filter(move |&&(j, at, sign, _)| !(j == i && (at - c.at).abs() < 1e-6 && sign == inward))
                        .map(|&(j, at, _, _)| 2.0 * shaped[j].section_at(at).2)
                })
                .fold(0.0, f64::max);
            if b.at - a.at <= (widest_other + FACE_EXTRA_M).min(FACE_MAX_LINK_M) {
                let mid = sh.section_at((a.at + b.at) / 2.0);
                short_links.push(ShortLink {
                    from: a.node,
                    to: b.node,
                    pts: sh.between(a.at, b.at),
                    hw: mid.2,
                    class: run_a.class,
                    layer: run_a.layer,
                    edge: run_a.edge,
                });
            }
        }
    }
    for face in enclosed_faces(&short_links) {
        stats.filled_faces += 1;
        fills.push(face);
    }

    // A road end lands where every other road at its node is lower (a bridge coming down to a
    // junction on the ground); a ramp joining a bridge deck does not bring the deck down.
    let lands_at = |node: u32, edge: u32, layer: i8| {
        let others: Vec<i8> = ends[node as usize]
            .iter()
            .filter(|&&(e, _)| e != edge)
            .map(|&(e, _)| network.edges[e as usize].layer)
            .collect();
        !others.is_empty() && others.iter().all(|&l| l < layer)
    };
    // Inside large junctions (several nodes close together) the short pieces between the nodes
    // get no markings.
    for (i, list) in crossings.iter().enumerate() {
        for pair in list.windows(2) {
            if pair[1].at - pair[0].at < NO_MARKING_LINK_M {
                blocked[i].push((pair[0].at, pair[1].at));
            }
        }
    }
    let mut joint_gaps = Vec::new();
    for sh in &shaped {
        let mut previous_end: Option<(V2, V2)> = None;
        for (k, run) in sh.runs.iter().enumerate() {
            let (a, b) = (sh.run_start[k], sh.run_end(k));
            if b <= a {
                continue;
            }
            // Where this run leaves a lower road: a neighbouring run on a lower level, or a road
            // end at a node with a lower road.
            let mut landings = Vec::new();
            if run.layer > 0 {
                let lower = |other: Option<&Run>| other.is_some_and(|o| o.layer < run.layer);
                if lower(k.checked_sub(1).and_then(|p| sh.runs.get(p)))
                    || (k == 0 && !sh.closed && lands_at(sh.start_node, run.edge, run.layer))
                {
                    landings.push(sh.s[a]);
                }
                if lower(sh.runs.get(k + 1))
                    || (k + 1 == sh.runs.len() && !sh.closed && lands_at(sh.end_node, run.edge, run.layer))
                {
                    landings.push(sh.s[b]);
                }
            }
            // The kerb goes across a dead end only: a road joining a junction flows into the
            // junction shape, and where a bridge starts the road flows on seamlessly (the bridge's
            // own outline and shadow show that it is above). The city-scale line widens across
            // every end.
            let (first, last) = (k == 0 && !sh.closed, k + 1 == sh.runs.len() && !sh.closed);
            let kerb_ends = [first && degree(sh.start_node) < 3, last && degree(sh.end_node) < 3];
            let piece = ribbon(sh, a, b, *run, kerb_ends, [first, last], &landings);
            // Consecutive pieces of a road must share their end vertices exactly.
            let (n, v) = (piece.vertices.len(), &piece.vertices);
            if let Some((l, r)) = previous_end
                && ((v[0] - l).len() > 1e-9 || (v[1] - r).len() > 1e-9)
            {
                joint_gaps.push(GeometryIssue {
                    at: sh.pts[a],
                    edge: Some(run.edge),
                    amount: (v[0] - l).len().max((v[1] - r).len()),
                });
            }
            previous_end = Some((v[n - 2], v[n - 1]));
            fills.push(piece);
        }
    }

    let markings: Vec<Marking> =
        shaped.iter().zip(&blocked).flat_map(|(sh, blocked)| markings::stroke_markings(sh, style, blocked)).collect();

    // A junction (or paved face) on a bridge level rises like the roads meeting there: its lift is
    // the lowest lift of those roads near it, so it never casts a shadow of its own.
    let bridge_roads: Vec<usize> =
        (0..fills.len()).filter(|&i| fills[i].level > 0 && fills[i].kind == FillKind::Road).collect();
    for j in 0..fills.len() {
        if fills[j].level <= 0 || fills[j].kind != FillKind::Junction {
            continue;
        }
        let n = fills[j].vertices.len() as f64;
        let centre = fills[j].vertices.iter().fold(V2::default(), |a, &v| a + v) * (1.0 / n);
        let radius = fills[j].vertices.iter().map(|v| (*v - centre).len()).fold(0.0, f64::max) + 1.0;
        let level = fills[j].level;
        let low = bridge_roads
            .iter()
            .filter(|&&r| fills[r].level == level)
            .flat_map(|&r| fills[r].vertices.iter().zip(&fills[r].lift))
            .filter(|(v, _)| (**v - centre).len() <= radius)
            .map(|(_, &l)| l)
            .fold(f32::INFINITY, f32::min);
        if low.is_finite() {
            fills[j].lift.iter_mut().for_each(|l| *l = low);
        }
    }
    let report = checked.then(|| check::check(&shaped, &fills, &to_check, style.lane_width_m, joint_gaps));
    fills.sort_by_key(|f| (f.level, f.kind, Reverse(f.class)));
    stats.triangles = fills.iter().map(|f| f.triangles.len()).sum();
    stats.vertices = fills.iter().map(|f| f.vertices.len()).sum();
    stats.marking_vertices = markings.iter().map(|m| m.vertices.len()).sum();
    RoadMesh { projection, fills, markings, rings: rings.rings, junction_issues, stats, report }
}

/// Builds the drawn line of one stroke: simplified, rounded (or on its fitted ring), joined to
/// the common points in `snap` (node → where roads meet there), with widths and tapers.
/// `junction` says whether a node is a junction (for the lane rules).
fn shape(
    stroke: &Stroke,
    network: &Network,
    projection: &Projection,
    style: &Style,
    rings: &Rings,
    snap: &HashMap<u32, V2>,
    junction: &dyn Fn(u32) -> bool,
) -> Option<Shaped> {
    let on_ring = |edge: u32| rings.edge_ring.get(&edge).map(|&k| rings.rings[k]);
    let node_at = |node: u32| {
        let n = &network.nodes[node as usize];
        projection.to_local([n.lon, n.lat])
    };
    // Raw points with their distance along the original line.
    let mut pts: Vec<V2> = Vec::new();
    let mut t: Vec<f64> = Vec::new();
    // Where each edge after the first starts, along the original line.
    let mut starts_t = Vec::new();
    let mut runs = Vec::new();
    let mut run_node = Vec::new();
    for (k, se) in stroke.edges.iter().enumerate() {
        let e = &network.edges[se.edge as usize];
        let (from, to) = if se.reversed { (e.to, e.from) } else { (e.from, e.to) };
        let raw: Vec<V2> = {
            let r = network.edge_points(e);
            let ordered: Vec<V2> = if se.reversed {
                r.iter().rev().map(|p| projection.to_local(*p)).collect()
            } else {
                r.iter().map(|p| projection.to_local(*p)).collect()
            };
            match on_ring(se.edge) {
                // A roundabout piece: the fitted ring from node to node, in the travel direction.
                Some(ring) => {
                    let (a, z) = (ring.param(node_at(from)), ring.param(node_at(to)));
                    let mid = ring.param(ordered[ordered.len() / 2]);
                    let tau = std::f64::consts::TAU;
                    let ccw = (mid - a).rem_euclid(tau) <= (z - a).rem_euclid(tau) || (z - a).rem_euclid(tau) < 1e-9;
                    ring.arc(a, z, ccw)
                }
                None => ordered,
            }
        };
        for (j, v) in raw.into_iter().enumerate() {
            if k > 0 && j == 0 {
                continue; // the shared node
            }
            match pts.last() {
                None => t.push(0.0),
                Some(&last) => {
                    let d = (v - last).len();
                    if d < 1e-3 {
                        continue;
                    }
                    t.push(t.last().copied().unwrap_or(0.0) + d);
                }
            }
            pts.push(v);
        }
        if k + 1 < stroke.edges.len() {
            starts_t.push(t.last().copied().unwrap_or(0.0));
        }
        let lanes = |l: Option<u32>| l.map_or(0, |i| network.links[i as usize].lanes);
        let (along, against) = if se.reversed { (e.backward, e.forward) } else { (e.forward, e.backward) };
        runs.push(Run {
            edge: se.edge,
            class: e.class,
            layer: e.layer,
            lanes_left: lanes(against),
            lanes_right: lanes(along),
        });
        run_node.push(from);
    }
    if pts.len() < 2 {
        return None;
    }
    let all_ring = stroke.edges.iter().all(|se| on_ring(se.edge).is_some());
    let run_at = |tag: f64| starts_t.partition_point(|&b| b <= tag).min(runs.len() - 1);

    // Simplify, then round the corners within the offset bound (rings are already smooth).
    let (rounded, rounded_t, max_offset) = if all_ring {
        (pts.clone(), t.clone(), 0.0)
    } else {
        let keep = simplify(&pts, SIMPLIFY_TOLERANCE_M);
        let (dp, dp_t): (Vec<V2>, Vec<f64>) = keep.iter().map(|&i| (pts[i], t[i])).unzip();
        let original = Original { pts: &pts, t: &t };
        let radius = |tag: f64| style.class(runs[run_at(tag)].class).curve_radius_m;
        round_corners_bounded(&dp, &dp_t, radius, &original, MAX_OFFSET_M)
    };

    // Insert a point where each edge starts.
    let mut out = Vec::with_capacity(rounded.len() + starts_t.len());
    let mut run_start = vec![0usize];
    let mut b = 0;
    for i in 0..rounded.len() {
        while b < starts_t.len() && i > 0 && starts_t[b] < rounded_t[i] - 1e-6 {
            let (t0, t1) = (rounded_t[i - 1], rounded_t[i]);
            if starts_t[b] > t0 + 1e-6 {
                let f = (starts_t[b] - t0) / (t1 - t0);
                out.push(rounded[i - 1].lerp(rounded[i], f));
            }
            run_start.push(out.len() - 1);
            b += 1;
        }
        out.push(rounded[i]);
        while b < starts_t.len() && (starts_t[b] - rounded_t[i]).abs() <= 1e-6 {
            run_start.push(out.len() - 1);
            b += 1;
        }
    }
    while run_start.len() < runs.len() {
        run_start.push(out.len() - 1);
    }

    // Join the common points where roads meet. Anchors are the road's ends and the junctions
    // along it: shifted onto their common point (from `snap`), or held where they are (where other
    // roads meet this one's line). Between two anchors closer than 2 × JOIN_M the shift changes
    // linearly from one to the other; otherwise each shift fades out over JOIN_M. Ring pieces are
    // exact already.
    if !all_ring && !stroke.closed {
        let s0 = cumulative(&out);
        let last = out.len() - 1;
        let mut nodes: Vec<(usize, u32)> = vec![(0, stroke.start_node)];
        nodes.extend((1..runs.len()).filter(|&k| junction(run_node[k])).map(|k| (run_start[k], run_node[k])));
        nodes.push((last, stroke.end_node));
        let anchors: Vec<(f64, V2)> =
            nodes.iter().map(|&(i, node)| (s0[i], snap.get(&node).map_or(V2::default(), |&p| p - out[i]))).collect();
        if anchors.iter().any(|(_, d)| d.len() > 1e-9) {
            for (j, p) in out.iter_mut().enumerate() {
                let s = s0[j];
                let k = anchors.partition_point(|&(x, _)| x <= s + 1e-9);
                let before = k.checked_sub(1).map(|i| anchors[i]);
                let after = anchors.get(k).copied();
                let shift = match (before, after) {
                    (Some((sa, da)), Some((sb, db))) if sb - sa <= 2.0 * JOIN_M && sb - sa > 1e-9 => {
                        da.lerp(db, (s - sa) / (sb - sa))
                    }
                    _ => {
                        let fade = |a: Option<(f64, V2)>| {
                            a.map_or(V2::default(), |(x, d)| d * (1.0 - (s - x).abs() / JOIN_M).max(0.0))
                        };
                        fade(before) + fade(after)
                    }
                };
                *p = *p + shift;
            }
        }
    }

    // Widths: lanes × the lane width, with tapers where they change and no bulges.
    let mut s = cumulative(&out);
    let lw = style.lane_width_m;
    let pieces: Vec<width::Piece> = runs
        .iter()
        .enumerate()
        .map(|(k, r)| {
            let end = run_start.get(k + 1).copied().unwrap_or(out.len() - 1);
            width::Piece {
                s0: s[run_start[k]],
                s1: s[end],
                left: f64::from(r.lanes_left) * lw,
                right: f64::from(r.lanes_right) * lw,
                taper_ratio: style.class(r.class).taper_ratio,
                junction_start: junction(run_node[k]),
                junction_end: junction(run_node.get(k + 1).copied().unwrap_or(stroke.end_node)),
            }
        })
        .collect();
    let profile = width::profile(&pieces);
    if !profile.tapers.is_empty() {
        // More points inside the tapers, so the width changes smoothly.
        let total = *s.last().unwrap_or(&0.0);
        let mut extra: Vec<f64> = profile.sample_points().filter(|&x| x > 0.0 && x < total).collect();
        extra.sort_by(f64::total_cmp);
        (out, run_start) = insert_points(&out, &s, &run_start, &extra);
        s = cumulative(&out);
    }
    let (mut hw, mut wl, mut wr, mut steady) = (
        Vec::with_capacity(s.len()),
        Vec::with_capacity(s.len()),
        Vec::with_capacity(s.len()),
        Vec::with_capacity(s.len()),
    );
    for &x in &s {
        let (l, r) = profile.at(x);
        wl.push(l);
        wr.push(r);
        hw.push(((l + r) / 2.0).max(0.5));
        steady.push(profile.steady(x));
    }
    let miter = miters(&out, stroke.closed);
    Some(Shaped {
        pts: out,
        s,
        hw,
        wl,
        wr,
        steady,
        miter,
        runs,
        run_start,
        run_node,
        start_node: stroke.start_node,
        end_node: stroke.end_node,
        closed: stroke.closed,
        max_offset,
        pieces: profile.pieces,
    })
}

fn cumulative(pts: &[V2]) -> Vec<f64> {
    let mut s = Vec::with_capacity(pts.len());
    let mut acc = 0.0;
    for (i, p) in pts.iter().enumerate() {
        if i > 0 {
            acc += (*p - pts[i - 1]).len();
        }
        s.push(acc);
    }
    s
}

/// Inserts points at the given distances (sorted) unless a point (existing or just inserted) is
/// already within 0.5 m; keeps the run starts pointing at the same points. Two tapers meeting at
/// one spot sample the same distance twice: without this, the tiny segment between them would
/// have a random direction and a spike would stick out of the road there.
fn insert_points(pts: &[V2], s: &[f64], run_start: &[usize], at: &[f64]) -> (Vec<V2>, Vec<usize>) {
    let mut out = Vec::with_capacity(pts.len() + at.len());
    let mut new_index = Vec::with_capacity(pts.len());
    let mut a = 0;
    for i in 0..pts.len() {
        if i > 0 {
            let mut last = s[i - 1];
            while a < at.len() && at[a] < s[i] {
                if at[a] > last + 0.5 && at[a] < s[i] - 0.5 {
                    let f = (at[a] - s[i - 1]) / (s[i] - s[i - 1]);
                    out.push(pts[i - 1].lerp(pts[i], f));
                    last = at[a];
                }
                a += 1;
            }
        }
        new_index.push(out.len());
        out.push(pts[i]);
    }
    (out, run_start.iter().map(|&k| new_index[k]).collect())
}

/// Side offset directions: the left normal, averaged at bends and lengthened so that both sides
/// stay parallel to the centreline (limited at very sharp bends). Neighbours closer than 1 cm are
/// skipped: the direction of such a tiny step is only rounding noise.
fn miters(pts: &[V2], closed: bool) -> Vec<V2> {
    let n = pts.len();
    let apart = |p: V2, q: V2| (p - q).len() >= 0.01;
    (0..n)
        .map(|i| {
            let prev = (0..i).rev().map(|k| pts[k]).find(|&q| apart(q, pts[i])).or_else(|| {
                (closed && n > 2).then(|| (1..n - 1).rev().map(|k| pts[k]).find(|&q| apart(q, pts[i]))).flatten()
            });
            let next = (i + 1..n).map(|k| pts[k]).find(|&q| apart(q, pts[i])).or_else(|| {
                (closed && n > 2).then(|| (1..n - 1).map(|k| pts[k]).find(|&q| apart(q, pts[i]))).flatten()
            });
            let n_in = prev.map(|p| (pts[i] - p).norm().left());
            let n_out = next.map(|p| (p - pts[i]).norm().left());
            match (n_in, n_out) {
                (Some(a), Some(b)) => {
                    let m = (a + b).norm();
                    if m.len() < 0.5 {
                        return a;
                    }
                    m * (1.0 / m.dot(a).max(0.5))
                }
                (Some(a), None) | (None, Some(a)) => a,
                (None, None) => V2::new(0.0, 1.0),
            }
        })
        .collect()
}

/// The surface of one run (edge) of a stroke, from point `a` to point `b`. `kerb_ends` and
/// `line_ends` say whether the kerb outline and the city-scale line go across the start and the
/// end; `landings` are the distances where a bridge run leaves a lower road (its lift is 0 there).
fn ribbon(
    sh: &Shaped,
    a: usize,
    b: usize,
    run: Run,
    kerb_ends: [bool; 2],
    line_ends: [bool; 2],
    landings: &[f64],
) -> Fill {
    let n = (b - a + 1) * 2;
    let (mut vertices, mut outward, mut line_outward) =
        (Vec::with_capacity(n), Vec::with_capacity(n), Vec::with_capacity(n));
    let mut lift = Vec::with_capacity(n);
    for i in a..=b {
        let l = if run.layer <= 0 {
            0.0
        } else {
            let d = landings.iter().map(|&x| (sh.s[i] - x).abs()).fold(f64::INFINITY, f64::min);
            smoothstep(d / LIFT_M) as f32
        };
        lift.extend([l, l]);
        let side = sh.miter[i] * sh.hw[i];
        vertices.push(sh.pts[i] + side);
        vertices.push(sh.pts[i] - side);
        let along = |ends: [bool; 2]| match i {
            _ if i == a && ends[0] => -sh.direction_at(i),
            _ if i == b && ends[1] => sh.direction_at(i),
            _ => V2::default(),
        };
        for (out, ends) in [(&mut outward, kerb_ends), (&mut line_outward, line_ends)] {
            out.push(limit(sh.miter[i] + along(ends)));
            out.push(limit(-sh.miter[i] + along(ends)));
        }
    }
    let triangles = (0..(b - a) as u32)
        .flat_map(|k| {
            let (l0, r0, l1, r1) = (2 * k, 2 * k + 1, 2 * k + 2, 2 * k + 3);
            [[l0, r0, l1], [r0, r1, l1]]
        })
        .collect();
    Fill {
        level: run.layer,
        class: run.class,
        kind: FillKind::Road,
        edge: Some(run.edge),
        vertices,
        outward,
        line_outward,
        lift,
        triangles,
    }
}

fn limit(v: V2) -> V2 {
    let l = v.len();
    if l > MAX_OUTWARD { v * (MAX_OUTWARD / l) } else { v }
}

/// "BCR5" little-endian: marks the binary road mesh format.
pub const MESH_MAGIC: u32 = u32::from_le_bytes(*b"BCR5");
/// Fill edge value for "no edge".
pub const NO_EDGE: u32 = u32::MAX;
/// Outward vectors are stored as `i16` = value × this (range ±4).
pub const OUTWARD_SCALE: f64 = 8192.0;

impl RoadMesh {
    /// The mesh as raw bytes for the UI (little-endian), grouped by level from the lowest:
    /// `u32 magic "BCR5", u32 level_count, f64 origin_lon, f64 origin_lat`, then per level:
    /// `i32 level, u32 fill_count, u32 vertex_count, u32 index_count, u32 marking_vertex_count,
    /// u32 marking_index_count`,
    /// `f32[2 × vertex_count]` vertices (lon/lat offsets from the origin, degrees),
    /// `i16[2 × vertex_count]` kerb outward vectors and `i16[2 × vertex_count]` line outward vectors
    /// (both × `OUTWARD_SCALE`),
    /// `u32[fill_count + 1]` first vertex of each fill, `u32[index_count]` triangle vertex
    /// indices (within the level), `u32[fill_count]` edge (`NO_EDGE` = none),
    /// `u8[fill_count]` class, `u8[fill_count]` kind (0 road, 1 junction), padding to 4 bytes,
    /// `u8[vertex_count]` lift (0…255 for 0…1), padding to 4 bytes, then the markings: `f32[2 × marking_vertex_count]` vertices, `i16[2 × marking_vertex_count]`
    /// side vectors (× `OUTWARD_SCALE`), `u8[marking_vertex_count]` colour (0 white, 1 yellow),
    /// padding to 4 bytes, `u32[marking_index_count]` triangle vertex indices.
    /// Fills are in drawing order. Every section starts on a 4-byte boundary, so the UI can view
    /// it without copying.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut levels: Vec<i8> =
            self.fills.iter().map(|f| f.level).chain(self.markings.iter().map(|m| m.level)).collect();
        levels.sort_unstable();
        levels.dedup();

        let mut out = Vec::with_capacity(
            32 + self.stats.vertices * 16
                + self.stats.triangles * 12
                + self.fills.len() * 10
                + self.stats.marking_vertices * 20,
        );
        out.extend_from_slice(&MESH_MAGIC.to_le_bytes());
        out.extend_from_slice(&(levels.len() as u32).to_le_bytes());
        out.extend_from_slice(&self.projection.origin[0].to_le_bytes());
        out.extend_from_slice(&self.projection.origin[1].to_le_bytes());
        let pad = |out: &mut Vec<u8>| {
            while !out.len().is_multiple_of(4) {
                out.push(0);
            }
        };
        let push_v2 = |out: &mut Vec<u8>, p: V2| {
            let o = self.projection.offset_deg(p);
            out.extend_from_slice(&o[0].to_le_bytes());
            out.extend_from_slice(&o[1].to_le_bytes());
        };
        let push_i16 = |out: &mut Vec<u8>, v: V2| {
            for c in [v.x, v.y] {
                let q = (c * OUTWARD_SCALE).round().clamp(-32767.0, 32767.0) as i16;
                out.extend_from_slice(&q.to_le_bytes());
            }
        };
        for &level in &levels {
            // Fills are sorted by level.
            let fills: Vec<&Fill> = self.fills.iter().filter(|f| f.level == level).collect();
            let marks: Vec<&Marking> = self.markings.iter().filter(|m| m.level == level).collect();
            let mut starts = vec![0u32];
            for f in &fills {
                starts.push(starts[starts.len() - 1] + f.vertices.len() as u32);
            }
            let index_count: usize = fills.iter().map(|f| f.triangles.len() * 3).sum();
            let mark_vertices: usize = marks.iter().map(|m| m.vertices.len()).sum();
            let mark_indices: usize = marks.iter().map(|m| m.triangles.len() * 3).sum();
            out.extend_from_slice(&i32::from(level).to_le_bytes());
            for v in [fills.len(), starts[fills.len()] as usize, index_count, mark_vertices, mark_indices] {
                out.extend_from_slice(&(v as u32).to_le_bytes());
            }
            for &p in fills.iter().flat_map(|f| &f.vertices) {
                push_v2(&mut out, p);
            }
            for &v in fills.iter().flat_map(|f| &f.outward).chain(fills.iter().flat_map(|f| &f.line_outward)) {
                push_i16(&mut out, v);
            }
            for s in &starts {
                out.extend_from_slice(&s.to_le_bytes());
            }
            for (f, &base) in fills.iter().zip(&starts) {
                for i in f.triangles.iter().flatten() {
                    out.extend_from_slice(&(i + base).to_le_bytes());
                }
            }
            for f in &fills {
                out.extend_from_slice(&f.edge.unwrap_or(NO_EDGE).to_le_bytes());
            }
            out.extend(fills.iter().map(|f| f.class));
            out.extend(fills.iter().map(|f| f.kind as u8));
            pad(&mut out);
            out.extend(fills.iter().flat_map(|f| &f.lift).map(|&l| (l.clamp(0.0, 1.0) * 255.0).round() as u8));
            pad(&mut out);
            for &p in marks.iter().flat_map(|m| &m.vertices) {
                push_v2(&mut out, p);
            }
            for &v in marks.iter().flat_map(|m| &m.side) {
                push_i16(&mut out, v);
            }
            for m in &marks {
                out.extend(std::iter::repeat_n(m.color, m.vertices.len()));
            }
            pad(&mut out);
            let mut base = 0u32;
            for m in &marks {
                for i in m.triangles.iter().flatten() {
                    out.extend_from_slice(&(i + base).to_le_bytes());
                }
                base += m.vertices.len() as u32;
            }
        }
        out
    }
}
