//! Road graphics: the road network as clean surfaces for the map, built once per city.
//!
//! 1. **Strokes** ([`stroke`]): edges are chained into continuous roads through every node where
//!    only two edges meet, so splits in OSM leave no seams.
//! 2. **Shape**: each stroke's centreline is simplified (OSM centrelines wiggle) and its corners
//!    are rounded with a radius per class; the width at every point comes from the real lane
//!    count, with smooth tapers where it changes.
//! 3. **Junctions**: every junction (or a tight cluster of junction nodes, e.g. where two dual
//!    carriageways cross) becomes one shape: the legs' kerb lines are joined with rounded corners.
//! 4. **Outline**: every vertex carries an *outward* vector. The map draws each level (lowest
//!    first) twice: once pushed outward by the kerb width in the kerb colour, then the surfaces
//!    on top. Whatever outline falls inside a road or junction is covered, so only the outer kerb
//!    of the whole level shows, and each level (tunnel, ground, bridge…) has its own outline.
//!    Pushing outward by a few pixels also gives the plain line style at city scale.
//!
//! Road surfaces are cut into pieces by edge (for colour and picking), but neighbouring pieces
//! share their end points exactly, so the surface stays continuous.

mod faces;
mod geom;
mod junction;
mod stroke;
#[cfg(test)]
mod tests;

use faces::enclosed_faces;
use geom::smoothstep;
pub use geom::{CurveDetail, Projection, V2, round_corners, simplify, smooth};
pub use junction::{JunctionIssue, JunctionProblem};
use junction::{Leg, junction_shape};
use std::cmp::Reverse;
use stroke::{Stroke, build_strokes, node_ends};
use tm_network::Network;
use tm_profile::Profile;

/// How a road class is drawn (from the profile's `display` block).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ClassStyle {
    pub lane_width_m: f64,
    pub kerb_radius_m: f64,
    pub curve_radius_m: f64,
    pub taper_length_m: f64,
}

impl ClassStyle {
    const FALLBACK: ClassStyle =
        ClassStyle { lane_width_m: 3.0, kerb_radius_m: 6.0, curve_radius_m: 20.0, taper_length_m: 30.0 };

    /// Styles by class index of the network (`Network::class_keys`), taken from the profile.
    pub fn from_profile(profile: &Profile, class_keys: &[String]) -> Vec<ClassStyle> {
        class_keys
            .iter()
            .map(|key| {
                profile.road_classes.iter().find(|c| &c.key == key).map_or(Self::FALLBACK, |c| ClassStyle {
                    lane_width_m: f64::from(c.display.lane_width_m),
                    kerb_radius_m: f64::from(c.display.kerb_radius_m),
                    curve_radius_m: f64::from(c.display.curve_radius_m),
                    taper_length_m: f64::from(c.display.taper_length_m),
                })
            })
            .collect()
    }
}

/// OSM centreline points closer than this to the simplified line are dropped.
const SIMPLIFY_TOLERANCE_M: f64 = 0.75;
/// A road between two junction nodes no longer than the crossing roads' width plus this (and
/// at most FACE_MAX_LINK_M) can enclose a paved area inside a junction (see `faces`).
const FACE_EXTRA_M: f64 = 12.0;
const FACE_MAX_LINK_M: f64 = 40.0;
/// Outward vectors are at most this long (sharp corners are limited).
const MAX_OUTWARD: f64 = 3.0;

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
    /// kerb (the sides, dead ends, the start of a bridge), not where it joins another surface.
    pub outward: Vec<V2>,
    /// The same for the city-scale line style, which also widens across every road end so that
    /// lines meet without notches (junction shapes are not widened there).
    pub line_outward: Vec<V2>,
    /// Indices into `vertices`.
    pub triangles: Vec<[u32; 3]>,
}

#[derive(Debug, Clone)]
pub struct RoadMesh {
    pub projection: Projection,
    pub fills: Vec<Fill>,
    /// Junction shapes that fail the shape check even in their minimal form (see `junction`).
    pub junction_issues: Vec<JunctionIssue>,
    pub stats: Stats,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Stats {
    pub strokes: usize,
    pub junctions: usize,
    /// Paved areas enclosed by short roads inside larger junctions.
    pub filled_faces: usize,
    /// Junctions whose rounded shape failed the check and were drawn in their minimal form.
    pub junction_fallbacks: usize,
    pub vertices: usize,
    pub triangles: usize,
}

/// One edge's stretch of a stroke.
#[derive(Debug, Clone, Copy)]
struct Run {
    edge: u32,
    class: u8,
    layer: i8,
    lanes: u8,
}

/// A stroke after simplification, rounding and widths.
struct Shaped {
    pts: Vec<V2>,
    /// Distance along the drawn line.
    s: Vec<f64>,
    /// Half the road width.
    hw: Vec<f64>,
    /// Side offset direction per point (left normal, lengthened at bends so the sides stay parallel).
    miter: Vec<V2>,
    runs: Vec<Run>,
    /// First point of each run; run k ends where run k + 1 starts (the last at the last point).
    run_start: Vec<usize>,
    start_node: u32,
    end_node: u32,
    closed: bool,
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

    /// Direction away from one end, measured over the first half metre or more.
    fn end_direction(&self, at_end: bool) -> V2 {
        let n = self.pts.len();
        let (from, step): (usize, isize) = if at_end { (n - 1, -1) } else { (0, 1) };
        let origin = self.pts[from];
        let mut i = from as isize + step;
        while i >= 0 && (i as usize) < n {
            let p = self.pts[i as usize];
            if (p - origin).len() >= 0.5 || i == 0 || i as usize == n - 1 {
                return (p - origin).norm();
            }
            i += step;
        }
        V2::new(1.0, 0.0)
    }
}

/// Builds the road graphics of a whole network.
pub fn build(network: &Network, styles: &[ClassStyle]) -> RoadMesh {
    let b = &network.bounds;
    let projection = Projection::new([(b.min_lon + b.max_lon) / 2.0, (b.min_lat + b.max_lat) / 2.0]);
    let style = |class: u8| styles.get(class as usize).copied().unwrap_or(ClassStyle::FALLBACK);
    let usable: Vec<bool> = network.edges.iter().map(|e| e.point_count >= 2 && e.length_m > 0.05).collect();
    let ends = node_ends(network, &usable);
    let degree = |node: u32| ends[node as usize].len();
    let shaped: Vec<Shaped> =
        build_strokes(network, &usable, &ends).iter().filter_map(|s| shape(s, network, &projection, &style)).collect();

    // Stroke ends at junction nodes.
    let mut legs_at: Vec<Vec<(usize, bool)>> = vec![Vec::new(); network.nodes.len()];
    for (i, sh) in shaped.iter().enumerate() {
        if sh.closed {
            continue;
        }
        for (node, at_end) in [(sh.start_node, false), (sh.end_node, true)] {
            if degree(node) >= 3 {
                legs_at[node as usize].push((i, at_end));
            }
        }
    }
    let end_width =
        |i: usize, at_end: bool| 2.0 * if at_end { *shaped[i].hw.last().unwrap_or(&0.0) } else { shaped[i].hw[0] };

    // Short roads between two junction nodes (e.g. between the carriageways of a dual-carriageway
    // crossing): the area they enclose is paved too.
    let mut short_links = Vec::new();
    for (i, sh) in shaped.iter().enumerate() {
        let (a, b) = (sh.start_node, sh.end_node);
        if sh.closed || a == b || degree(a) < 3 || degree(b) < 3 || sh.runs.iter().any(|r| r.layer != sh.runs[0].layer)
        {
            continue;
        }
        let widest_other = [a, b]
            .iter()
            .flat_map(|&n| legs_at[n as usize].iter())
            .filter(|&&(j, _)| j != i)
            .map(|&(j, at_end)| end_width(j, at_end))
            .fold(0.0, f64::max);
        if sh.length() <= (widest_other + FACE_EXTRA_M).min(FACE_MAX_LINK_M) {
            short_links.push(i);
        }
    }

    let mut fills = Vec::new();
    let mut junction_issues = Vec::new();
    let mut stats = Stats { strokes: shaped.len(), ..Stats::default() };
    // One shape per junction node, from the roads meeting there.
    for (node, here) in legs_at.iter().enumerate() {
        if here.len() < 2 {
            continue;
        }
        let legs: Vec<Leg> = here
            .iter()
            .map(|&(i, at_end)| {
                let sh = &shaped[i];
                let run = if at_end { sh.runs[sh.runs.len() - 1] } else { sh.runs[0] };
                let other = if at_end { sh.start_node } else { sh.end_node };
                let limit = sh.length() * if degree(other) >= 3 || other == node as u32 { 0.45 } else { 0.9 };
                let kerb = style(run.class).kerb_radius_m;
                Leg::new(sh, i, at_end, run.class, run.layer, run.edge, kerb, limit)
            })
            .collect();
        let centre = projection.to_local(node_lonlat(network, node as u32));
        let junction = junction_shape(&shaped, legs, centre);
        fills.push(junction.fill);
        junction_issues.extend(junction.issue);
        stats.junction_fallbacks += usize::from(junction.fallback);
        stats.junctions += 1;
    }
    for face in enclosed_faces(&shaped, &short_links) {
        stats.filled_faces += 1;
        fills.push(face);
    }

    for sh in &shaped {
        for (k, run) in sh.runs.iter().enumerate() {
            let (a, b) = (sh.run_start[k], sh.run_end(k));
            if b <= a {
                continue;
            }
            // The kerb goes across a dead end and across the start of a stretch on a higher level
            // than its neighbour (where a bridge starts); never across a road joining a junction,
            // which flows into the junction shape. The city-scale line widens across every end.
            let higher_than = |other: Option<&Run>| other.is_some_and(|o| o.layer < run.layer);
            let (first, last) = (k == 0 && !sh.closed, k + 1 == sh.runs.len() && !sh.closed);
            let kerb_ends = [
                (first && degree(sh.start_node) < 3) || higher_than(k.checked_sub(1).and_then(|p| sh.runs.get(p))),
                (last && degree(sh.end_node) < 3) || higher_than(sh.runs.get(k + 1)),
            ];
            fills.push(ribbon(sh, a, b, *run, kerb_ends, [first, last]));
        }
    }

    fills.sort_by_key(|f| (f.level, f.kind, Reverse(f.class)));
    stats.triangles = fills.iter().map(|f| f.triangles.len()).sum();
    stats.vertices = fills.iter().map(|f| f.vertices.len()).sum();
    RoadMesh { projection, fills, junction_issues, stats }
}

fn node_lonlat(network: &Network, node: u32) -> [f64; 2] {
    let n = &network.nodes[node as usize];
    [n.lon, n.lat]
}

/// Builds the drawn line of one stroke: simplified, rounded, with widths and tapers.
fn shape(
    stroke: &Stroke,
    network: &Network,
    projection: &Projection,
    style: &impl Fn(u8) -> ClassStyle,
) -> Option<Shaped> {
    // Raw points with their distance along the original line.
    let mut pts: Vec<V2> = Vec::new();
    let mut t: Vec<f64> = Vec::new();
    // Where each edge after the first starts, along the original line.
    let mut starts_t = Vec::new();
    let mut runs = Vec::new();
    for (k, se) in stroke.edges.iter().enumerate() {
        let e = &network.edges[se.edge as usize];
        let raw = network.edge_points(e);
        let ordered: Box<dyn Iterator<Item = &[f64; 2]>> =
            if se.reversed { Box::new(raw.iter().rev()) } else { Box::new(raw.iter()) };
        for (j, p) in ordered.enumerate() {
            if k > 0 && j == 0 {
                continue; // the shared node
            }
            let v = projection.to_local(*p);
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
        runs.push(Run { edge: se.edge, class: e.class, layer: e.layer, lanes: lanes(e.forward) + lanes(e.backward) });
    }
    if pts.len() < 2 {
        return None;
    }
    let run_at = |tag: f64| starts_t.partition_point(|&b| b <= tag).min(runs.len() - 1);

    // Simplify, then round the corners.
    let keep = simplify(&pts, SIMPLIFY_TOLERANCE_M);
    let (dp, dp_t): (Vec<V2>, Vec<f64>) = keep.iter().map(|&i| (pts[i], t[i])).unzip();
    let (rounded, rounded_t) = round_corners(&dp, &dp_t, |tag| style(runs[run_at(tag)].class).curve_radius_m);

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

    // Widths: lanes × lane width per edge, with smooth tapers where the width changes.
    let mut s = cumulative(&out);
    let width = |r: &Run| f64::from(r.lanes.max(1)) * style(r.class).lane_width_m;
    let tapers: Vec<(f64, f64, f64)> = (1..runs.len())
        .filter_map(|k| {
            let change = width(&runs[k]) - width(&runs[k - 1]);
            let length = style(runs[k].class).taper_length_m.max(style(runs[k - 1].class).taper_length_m);
            (change.abs() > 0.01).then_some((s[run_start[k]], change, length))
        })
        .collect();
    if !tapers.is_empty() {
        // More points inside the tapers, so the width changes smoothly.
        let total = *s.last().unwrap_or(&0.0);
        let mut extra: Vec<f64> = tapers
            .iter()
            .flat_map(|&(at, _, len)| (0..=10).map(move |i| at - len / 2.0 + len * f64::from(i) / 10.0))
            .filter(|&x| x > 0.0 && x < total)
            .collect();
        extra.sort_by(f64::total_cmp);
        (out, run_start) = insert_points(&out, &s, &run_start, &extra);
        s = cumulative(&out);
    }
    let base = width(&runs[0]);
    let hw: Vec<f64> = s
        .iter()
        .map(|&x| {
            let w =
                tapers.iter().fold(base, |w, &(at, change, len)| w + change * smoothstep((x - at + len / 2.0) / len));
            (w / 2.0).max(0.5)
        })
        .collect();
    let miter = miters(&out, stroke.closed);
    Some(Shaped {
        pts: out,
        s,
        hw,
        miter,
        runs,
        run_start,
        start_node: stroke.start_node,
        end_node: stroke.end_node,
        closed: stroke.closed,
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

/// Inserts points at the given distances (sorted) unless a point is already within 0.5 m; keeps
/// the run starts pointing at the same points.
fn insert_points(pts: &[V2], s: &[f64], run_start: &[usize], at: &[f64]) -> (Vec<V2>, Vec<usize>) {
    let mut out = Vec::with_capacity(pts.len() + at.len());
    let mut new_index = Vec::with_capacity(pts.len());
    let mut a = 0;
    for i in 0..pts.len() {
        if i > 0 {
            while a < at.len() && at[a] < s[i] {
                if at[a] > s[i - 1] + 0.5 && at[a] < s[i] - 0.5 {
                    let f = (at[a] - s[i - 1]) / (s[i] - s[i - 1]);
                    out.push(pts[i - 1].lerp(pts[i], f));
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
/// stay parallel to the centreline (limited at very sharp bends).
fn miters(pts: &[V2], closed: bool) -> Vec<V2> {
    let n = pts.len();
    (0..n)
        .map(|i| {
            let prev = if i > 0 {
                Some(pts[i - 1])
            } else if closed && n > 2 {
                Some(pts[n - 2])
            } else {
                None
            };
            let next = if i + 1 < n {
                Some(pts[i + 1])
            } else if closed && n > 2 {
                Some(pts[1])
            } else {
                None
            };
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
/// end.
fn ribbon(sh: &Shaped, a: usize, b: usize, run: Run, kerb_ends: [bool; 2], line_ends: [bool; 2]) -> Fill {
    let n = (b - a + 1) * 2;
    let (mut vertices, mut outward, mut line_outward) =
        (Vec::with_capacity(n), Vec::with_capacity(n), Vec::with_capacity(n));
    for i in a..=b {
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
        triangles,
    }
}

fn limit(v: V2) -> V2 {
    let l = v.len();
    if l > MAX_OUTWARD { v * (MAX_OUTWARD / l) } else { v }
}

/// "BCR3" little-endian: marks the binary road mesh format.
pub const MESH_MAGIC: u32 = u32::from_le_bytes(*b"BCR3");
/// Fill edge value for "no edge".
pub const NO_EDGE: u32 = u32::MAX;
/// Outward vectors are stored as `i16` = value × this (range ±4).
pub const OUTWARD_SCALE: f64 = 8192.0;

impl RoadMesh {
    /// The mesh as raw bytes for the UI (little-endian), grouped by level from the lowest:
    /// `u32 magic "BCR3", u32 level_count, f64 origin_lon, f64 origin_lat`, then per level:
    /// `i32 level, u32 fill_count, u32 vertex_count, u32 index_count`,
    /// `f32[2 × vertex_count]` vertices (lon/lat offsets from the origin, degrees),
    /// `i16[2 × vertex_count]` kerb outward vectors and `i16[2 × vertex_count]` line outward vectors
    /// (both × `OUTWARD_SCALE`),
    /// `u32[fill_count + 1]` first vertex of each fill, `u32[index_count]` triangle vertex
    /// indices (within the level), `u32[fill_count]` edge (`NO_EDGE` = none),
    /// `u8[fill_count]` class, `u8[fill_count]` kind (0 road, 1 junction), padding to 4 bytes.
    /// Fills are in drawing order. Every section starts on a 4-byte boundary, so the UI can view
    /// it without copying.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut levels: Vec<i8> = self.fills.iter().map(|f| f.level).collect();
        levels.dedup(); // fills are sorted by level

        let mut out =
            Vec::with_capacity(32 + self.stats.vertices * 16 + self.stats.triangles * 12 + self.fills.len() * 10);
        out.extend_from_slice(&MESH_MAGIC.to_le_bytes());
        out.extend_from_slice(&(levels.len() as u32).to_le_bytes());
        out.extend_from_slice(&self.projection.origin[0].to_le_bytes());
        out.extend_from_slice(&self.projection.origin[1].to_le_bytes());
        let mut rest = self.fills.as_slice();
        for &level in &levels {
            let count = rest.iter().take_while(|f| f.level == level).count();
            let (fills, tail) = rest.split_at(count);
            rest = tail;
            let mut starts = vec![0u32];
            for f in fills {
                starts.push(starts[starts.len() - 1] + f.vertices.len() as u32);
            }
            let index_count: usize = fills.iter().map(|f| f.triangles.len() * 3).sum();
            out.extend_from_slice(&i32::from(level).to_le_bytes());
            for v in [fills.len(), starts[fills.len()] as usize, index_count] {
                out.extend_from_slice(&(v as u32).to_le_bytes());
            }
            for p in fills.iter().flat_map(|f| &f.vertices) {
                let o = self.projection.offset_deg(*p);
                out.extend_from_slice(&o[0].to_le_bytes());
                out.extend_from_slice(&o[1].to_le_bytes());
            }
            for v in fills.iter().flat_map(|f| &f.outward).chain(fills.iter().flat_map(|f| &f.line_outward)) {
                for c in [v.x, v.y] {
                    let q = (c * OUTWARD_SCALE).round().clamp(-32767.0, 32767.0) as i16;
                    out.extend_from_slice(&q.to_le_bytes());
                }
            }
            for s in &starts {
                out.extend_from_slice(&s.to_le_bytes());
            }
            for (f, &base) in fills.iter().zip(&starts) {
                for i in f.triangles.iter().flatten() {
                    out.extend_from_slice(&(i + base).to_le_bytes());
                }
            }
            for f in fills {
                out.extend_from_slice(&f.edge.unwrap_or(NO_EDGE).to_le_bytes());
            }
            out.extend(fills.iter().map(|f| f.class));
            out.extend(fills.iter().map(|f| f.kind as u8));
            while out.len() % 4 != 0 {
                out.push(0);
            }
        }
        out
    }
}
