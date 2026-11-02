//! From the road model to the drawing: chains, junction shapes, road surfaces, bridge lift,
//! markings and the geometry checks.

use crate::chain::{Chain, End, Section, chains};
use crate::check::{GeometryReport, IssueKind, check_covered, check_surfaces};
use crate::geom::{
    Projection, V2, point_in_polygon, segment_cross, self_crossing, signed_area, smoothstep, triangulate,
};
use crate::junction::{JunctionShape, junction_legs, junction_shape, spike, spread_legs};
use crate::markings::{GIVE_WAY_GAP_M, chain_markings, junction_markings};
use crate::mesh::Marking;
use crate::mesh::{Fill, FillKind, RoadMesh, Stats};
use crate::model::RoadModel;
use crate::split::{attach_branches, check_split, split_surfaces};
use crate::style::Style;

/// A bridge rises over this distance from where it leaves a lower road: its outline and shadow
/// grow from nothing, so the road flows onto the bridge without a seam.
pub const LIFT_M: f64 = 25.0;
/// Markings stop this far before a junction.
pub const MARKING_CLEARANCE_M: f64 = 0.5;
/// …and this far before a dead end.
const DEAD_END_CLEARANCE_M: f64 = 0.3;
/// Points along a bridge's rise are this far apart.
const LIFT_STEP_M: f64 = 2.5;
/// Outward vectors are at most this long (very sharp corners).
const MAX_OUTWARD: f64 = 3.0;
/// A median ends this far before a junction (room to turn) and is drawn where it is at least
/// MIN_MEDIAN_M wide; its ends are rounded.
pub const MEDIAN_NOSE_M: f64 = 2.0;
/// A median island is drawn only where the median has at least this share of its full width.
const MEDIAN_FULL_SHARE: f64 = 0.95;
const MIN_MEDIAN_M: f64 = 0.3;
/// Lane and centre lines stop this far behind give-way triangles.
const GIVE_WAY_CLEARANCE_M: f64 = 0.5;

pub fn build(model: &RoadModel, style: &Style, origin: [f64; 2]) -> RoadMesh {
    let mut chains = chains(model, style);
    // Road ends meeting at a shallow angle are bent apart first.
    let node_pos = |n: u32| model.node(n).map_or(V2::default(), |n| n.at);
    spread_legs(&mut chains, &node_pos);
    // Branches attached to some lanes of a road end start exactly on them.
    let splits = attach_branches(model, &mut chains, style);
    let chains = chains;
    let mut report = GeometryReport::default();
    let mut fills: Vec<Fill> = Vec::new();
    let mut markings = Vec::new();

    // Junction shapes first: they decide where each road surface starts.
    let shapes = junction_shapes(model, &chains, style);
    let mut cut0 = vec![0.0; chains.len()];
    let mut cut1 = vec![0.0; chains.len()];
    for j in &shapes {
        for &(leg, cut) in &j.cuts {
            if leg.at_start {
                cut0[leg.chain] = cut;
            } else {
                cut1[leg.chain] = cut;
            }
        }
    }
    let junction_level = |node: u32| shapes.iter().find(|j| j.node == node).map_or(0, |j| j.level);

    // Priority roads and give-way legs decide where lines stop at each road end.
    let marks: Vec<_> = shapes.iter().map(|j| junction_markings(j, &chains, style)).collect();
    let give_way_stop = GIVE_WAY_GAP_M + style.markings.give_way_height_m + GIVE_WAY_CLEARANCE_M;
    let mut clear0 = vec![MARKING_CLEARANCE_M; chains.len()];
    let mut clear1 = vec![MARKING_CLEARANCE_M; chains.len()];
    for (j, m) in shapes.iter().zip(&marks) {
        for (k, &(leg, _)) in j.cuts.iter().enumerate() {
            let clear = if m.gives_way[k] {
                give_way_stop
            } else if m.priority[k] {
                0.0
            } else {
                MARKING_CLEARANCE_M
            };
            if leg.at_start {
                clear0[leg.chain] = clear;
            } else {
                clear1[leg.chain] = clear;
            }
        }
    }

    // Road surfaces.
    let mut lifts: Vec<Box<dyn Fn(f64) -> f64>> = Vec::with_capacity(chains.len());
    for (ci, c) in chains.iter().enumerate() {
        let lift = lift_fn(c, cut0[ci], c.length() - cut1[ci], &junction_level);
        let (a, b) = (cut0[ci], c.length() - cut1[ci]);
        if b - a > 1e-6 {
            surfaces(c, a, b, &*lift, &mut fills, &mut report, style);
            islands(c, a, b, &*lift, style, &mut fills, &mut markings);
            let clear = |end: Option<End>, junction: f64| match end {
                Some(End::Junction(_)) => junction,
                Some(End::DeadEnd(_)) => DEAD_END_CLEARANCE_M,
                Some(End::Split(_) | End::Branch(_)) | None => 0.0,
            };
            markings.extend(chain_markings(c, a + clear(c.start, clear0[ci]), b - clear(c.end, clear1[ci]), style));
        }
        lifts.push(lift);
    }

    // Gores and islands between branches, kerbs across unused lanes.
    for g in &splits {
        let class = model.road(g.port.road).map_or(0, |r| style.class_index(&r.props.class));
        let taper = model.road(g.port.road).and_then(|r| r.taper_m);
        split_surfaces(g, &chains, style, g.port.level, class, taper, &mut fills, &mut markings);
        check_split(g, &chains, &mut report);
    }

    // Junction surfaces and their markings.
    let mut fallbacks = 0;
    for m in marks {
        markings.extend(m.markings);
    }
    for j in &shapes {
        let lift = if j.level > 0 {
            j.cuts
                .iter()
                .map(|&(leg, cut)| {
                    let c = &chains[leg.chain];
                    lifts[leg.chain](if leg.at_start { cut } else { c.length() - cut })
                })
                .fold(1.0f64, f64::min)
        } else {
            0.0
        };
        fills.push(junction_fill(j, lift as f32, &mut report));
        if j.fallback > 0 {
            fallbacks += 1;
        }
        for &(leg, cut) in &j.cuts {
            let c = &chains[leg.chain];
            for p in [leg.left(c, cut), leg.right(c, cut)] {
                let gap = j.ring.iter().map(|&q| (q - p).len()).fold(f64::INFINITY, f64::min);
                report.samples += 1;
                // A road end on the outline, or inside the junction's surface (a convex fallback
                // outline), leaves no gap.
                if gap > 1e-6 && !point_in_polygon(p, &j.ring) {
                    report.add(IssueKind::MouthGap, p, Some(leg.piece(c).road), gap);
                }
            }
        }
    }

    // Junction shapes of different junctions on one level never overlap.
    for (i, a) in shapes.iter().enumerate() {
        for b in shapes.iter().skip(i + 1).filter(|b| b.level == a.level) {
            report.samples += 1;
            if let Some(at) = overlap(&a.ring, &b.ring) {
                report.add(IssueKind::JunctionOverlap, at, None, 0.0);
            }
        }
    }
    check_surfaces(&fills, &markings, &mut report);
    // The middle of every road as drawn (road ends bent apart at a junction move off the model's
    // line on purpose).
    let middles: Vec<(V2, i8, u32)> = chains
        .iter()
        .flat_map(|c| c.pieces.iter().map(move |p| (c.centre_at((p.s0 + p.s1) / 2.0), p.level, p.road)))
        .collect();
    // A road's middle may lie inside a junction on another level (a short bridge piece landing on
    // a street): test on the surface of either.
    let mut middle_report = GeometryReport::default();
    check_covered(&fills, &middles, &mut middle_report);
    for issue in middle_report.issues {
        let landed = shapes.iter().any(|j| point_in_polygon(issue.at, &j.ring));
        if !landed {
            report.issues.push(issue);
        }
    }
    report.samples += middle_report.samples;

    let stats = Stats {
        roads: model.roads.len(),
        chains: chains.len(),
        junctions: shapes.len(),
        vertices: fills.iter().map(|f| f.vertices.len()).sum(),
        triangles: fills.iter().map(|f| f.triangles.len()).sum(),
        marking_vertices: markings.iter().map(|m| m.vertices.len()).sum(),
        junction_fallbacks: fallbacks,
    };
    fills.sort_by_key(|f| (f.level, f.kind));
    RoadMesh { projection: Projection::new(origin), fills, markings, stats, report }
}

/// One line per junction (node, fallback, and each leg's road, cut and reach), for debugging.
pub fn describe_junctions(model: &RoadModel, style: &Style) -> Vec<String> {
    let mut chains = chains(model, style);
    let node_pos = |n: u32| model.node(n).map_or(V2::default(), |n| n.at);
    spread_legs(&mut chains, &node_pos);
    junction_shapes(model, &chains, style)
        .iter()
        .map(|j| {
            let legs: Vec<String> = j
                .cuts
                .iter()
                .map(|(l, cut)| format!("road {} cut {cut:.1}/{:.1}", l.piece(&chains[l.chain]).road, l.u_max))
                .collect();
            format!(
                "node {} at ({:.1}, {:.1}) fallback {}: {}",
                j.node,
                j.centre.x,
                j.centre.y,
                j.fallback,
                legs.join(", ")
            )
        })
        .collect()
}

/// The shape of every junction.
pub(crate) fn junction_shapes(model: &RoadModel, chains: &[Chain], style: &Style) -> Vec<JunctionShape> {
    let kerb = |class: u8| style.class(class).kerb_radius_m;
    junction_legs(chains)
        .into_iter()
        .map(|(node, legs)| {
            let centre = model.node(node).map_or(V2::default(), |n| n.at);
            junction_shape(node, centre, &legs, chains, &kerb)
        })
        .collect()
}

/// Lift along a chain (see `LIFT_M`): 0 on the ground; on a bridge, rising from each place where
/// it leaves a lower road (a lower neighbouring piece, or a junction on a lower level).
fn lift_fn<'a>(c: &'a Chain, a: f64, b: f64, junction_level: &dyn Fn(u32) -> i8) -> Box<dyn Fn(f64) -> f64 + 'a> {
    let mut landings: Vec<(f64, i8)> = Vec::new();
    for w in c.pieces.windows(2) {
        landings.push((w[0].s1, w[0].level.min(w[1].level)));
    }
    if let Some(End::Junction(n)) = c.start {
        landings.push((a, junction_level(n)));
    }
    if let Some(End::Junction(n)) = c.end {
        landings.push((b, junction_level(n)));
    }
    Box::new(move |s: f64| {
        let level = c.piece_at(s).level;
        if level <= 0 {
            return 0.0;
        }
        landings
            .iter()
            .filter(|&&(_, lower)| lower < level)
            .map(|&(at, _)| smoothstep((s - at).abs() / LIFT_M))
            .fold(1.0, f64::min)
    })
}

fn limit(v: V2) -> V2 {
    let l = v.len();
    if l > MAX_OUTWARD { v * (MAX_OUTWARD / l) } else { v }
}

/// The road surface of a chain between distances `a` and `b`, one fill per road.
fn surfaces(
    c: &Chain,
    a: f64,
    b: f64,
    lift: &dyn Fn(f64) -> f64,
    fills: &mut Vec<Fill>,
    report: &mut GeometryReport,
    style: &Style,
) {
    let mut ss: Vec<f64> = vec![a];
    ss.extend(c.s.iter().copied().filter(|&s| s > a + 1e-6 && s < b - 1e-6));
    // A bridge rises over its first and last metres (see LIFT_M): extra points there, so the lift
    // grows smoothly instead of across one long triangle.
    for p in c.pieces.iter().filter(|p| p.level > 0) {
        let steps = (LIFT_M / LIFT_STEP_M) as usize;
        for k in 1..=steps {
            let d = k as f64 * LIFT_STEP_M;
            ss.extend(
                [p.s0 + d, p.s1 - d, a + d, b - d]
                    .into_iter()
                    .filter(|&s| s > a + 1e-6 && s < b - 1e-6 && s > p.s0 && s < p.s1),
            );
        }
    }
    ss.push(b);
    ss.sort_by(f64::total_cmp);
    ss.dedup_by(|x, y| (*x - *y).abs() < 1e-6);
    let dead_start = matches!(c.start, Some(End::DeadEnd(_))) && a < 1e-9;
    let dead_end = matches!(c.end, Some(End::DeadEnd(_))) && b > c.length() - 1e-9;
    let junction_start = matches!(c.start, Some(End::Junction(_)));
    let junction_end = matches!(c.end, Some(End::Junction(_)));

    // Folds and widths along the whole stretch.
    for w in ss.windows(2) {
        let (s0, s1) = (w[0], w[1]);
        let dir = (c.centre_at(s1) - c.centre_at(s0)).norm();
        for (e0, e1) in [(c.left_at(s0), c.left_at(s1)), (c.right_at(s0), c.right_at(s1))] {
            report.samples += 1;
            if (e1 - e0).dot(dir) < -1e-6 {
                report.add(IssueKind::Fold, e0, Some(c.piece_at(s0).road), (e1 - e0).len());
            }
        }
    }
    for &s in &ss {
        let (sec, steady) = c.section_at(s);
        if steady {
            let p = c.piece_at(s);
            let want = Section::of(style, p.class, p.left, p.right);
            let lanes = (sec.lanes_l + sec.lanes_r) - f64::from(p.left + p.right) * sec.lane_w;
            report.samples += 1;
            if (sec.total() - want.total()).abs() > 0.01 || lanes.abs() > 0.01 {
                report.add(IssueKind::Width, c.centre_at(s), Some(p.road), sec.total() - want.total());
            }
        }
    }

    for p in &c.pieces {
        let (lo, hi) = (p.s0.max(a), p.s1.min(b));
        if hi - lo < 1e-6 {
            continue;
        }
        let here: Vec<f64> = ss.iter().copied().filter(|&s| s >= lo - 1e-9 && s <= hi + 1e-9).collect();
        if here.len() < 2 {
            continue;
        }
        let mut f = Fill {
            level: p.level,
            class: p.class,
            kind: FillKind::Road,
            road: Some(p.road),
            vertices: Vec::with_capacity(here.len() * 2),
            outward: Vec::with_capacity(here.len() * 2),
            line_outward: Vec::with_capacity(here.len() * 2),
            lift: Vec::with_capacity(here.len() * 2),
            triangles: Vec::with_capacity(here.len() * 2),
        };
        for (k, &s) in here.iter().enumerate() {
            let m = c.miter_at(s);
            let dir = c.dir_at(s);
            // Kerbs wrap around dead ends; road ends at junctions get no kerb across them, but the
            // city-scale line reaches into the junction.
            let at_a = (s - a).abs() < 1e-9;
            let at_b = (s - b).abs() < 1e-9;
            let along = if at_a && dead_start {
                -dir
            } else if at_b && dead_end {
                dir
            } else {
                V2::default()
            };
            let line_along = if at_a && junction_start {
                -dir
            } else if at_b && junction_end {
                dir
            } else {
                along
            };
            let lf = lift(s) as f32;
            for (pos, side) in [(c.left_at(s), m), (c.right_at(s), -m)] {
                f.vertices.push(pos);
                f.outward.push(limit(side + along));
                f.line_outward.push(limit(side + line_along));
                f.lift.push(lf);
            }
            if k > 0 {
                let (l0, r0, l1, r1) = (2 * k as u32 - 2, 2 * k as u32 - 1, 2 * k as u32, 2 * k as u32 + 1);
                f.triangles.push([l0, r0, l1]);
                f.triangles.push([r0, r1, l1]);
            }
        }
        fills.push(f);
    }
}

/// The first point where two outlines overlap (a corner of one inside the other, or crossing
/// edges); touching along a shared edge does not count.
fn overlap(a: &[V2], b: &[V2]) -> Option<V2> {
    let inside = |p: V2, ring: &[V2]| point_in_polygon(p, ring) && ring.iter().all(|&q| (q - p).len() > 1e-3);
    if let Some(&p) = a.iter().find(|&&p| inside(p, b)) {
        return Some(p);
    }
    if let Some(&p) = b.iter().find(|&&p| inside(p, a)) {
        return Some(p);
    }
    for i in 0..a.len() {
        let (a0, a1) = (a[i], a[(i + 1) % a.len()]);
        for j in 0..b.len() {
            let (b0, b1) = (b[j], b[(j + 1) % b.len()]);
            if let Some((t, u)) = segment_cross(a0, a1, b0, b1)
                && t > 1e-3
                && t < 1.0 - 1e-3
                && u > 1e-3
                && u < 1.0 - 1e-3
            {
                return Some(a0.lerp(a1, t));
            }
        }
    }
    None
}

/// The median of a dual carriageway as islands between the two carriageways, with rounded ends
/// MEDIAN_NOSE_M before junctions.
fn islands(
    c: &Chain,
    a: f64,
    b: f64,
    lift: &dyn Fn(f64) -> f64,
    style: &Style,
    fills: &mut Vec<Fill>,
    marks: &mut Vec<Marking>,
) {
    // At a split the median runs on into the island between the branches (no nose there).
    let flat = |end: Option<End>| matches!(end, Some(End::Split(_) | End::Branch(_)));
    let nose = |end: Option<End>| match end {
        Some(End::Junction(_)) => MEDIAN_NOSE_M,
        _ if flat(end) => 0.0,
        _ => 1.0,
    };
    let (a, b) = (a + nose(c.start), b - nose(c.end));
    if b - a < 1.0 {
        return;
    }
    let mut ss: Vec<f64> = vec![a];
    ss.extend(c.s.iter().copied().filter(|&s| s > a + 1e-6 && s < b - 1e-6));
    ss.push(b);
    // The median island is drawn where the median has its full width; where it narrows (a taper
    // to a road without one) it ends with a nose and the narrowing strip is marked as an excluded
    // area instead of shrinking to a sliver.
    let full = |s: f64| c.piece_section(c.piece_index(s)).median;
    let wide = |s: f64| {
        let m = c.section_at(s).0.median;
        m >= MIN_MEDIAN_M && m >= MEDIAN_FULL_SHARE * full(s).max(m)
    };
    narrowing_medians(c, &ss, &wide, style, marks);
    // Runs of points where the median is wide enough.
    let mut runs: Vec<Vec<f64>> = Vec::new();
    let mut run: Vec<f64> = Vec::new();
    for &s in &ss {
        if wide(s) {
            run.push(s);
        } else if !run.is_empty() {
            runs.push(std::mem::take(&mut run));
        }
    }
    if !run.is_empty() {
        runs.push(run);
    }
    for run in runs.into_iter().filter(|r| r.len() > 1) {
        let p = *c.piece_at(run[run.len() / 2]);
        let side = |s: f64| {
            let o = c.section_at(s).0.offsets();
            let (m, at) = (c.miter_at(s), c.centre_at(s));
            (at + m * o[3], at + m * o[4], m, c.dir_at(s))
        };
        // Outline: along the left side forwards, round the end, back along the right side, round
        // the start (counter-clockwise).
        let mut ring: Vec<(V2, V2)> = Vec::new();
        let cap = |ring: &mut Vec<(V2, V2)>, from: V2, to: V2, out: V2| {
            let mid = from.lerp(to, 0.5);
            let r = (to - from).len() / 2.0;
            let v0 = from - mid;
            for k in 1..8 {
                let ang = std::f64::consts::PI * k as f64 / 8.0;
                let (cs, sn) = (ang.cos(), ang.sin());
                let v = v0 * cs + out * (r * sn);
                ring.push((mid + v, v.norm()));
            }
        };
        for &s in run.iter().rev() {
            let (l, _, m, _) = side(s);
            ring.push((l, m.norm()));
        }
        let (l0, r0, _, d0) = side(run[0]);
        if !(flat(c.start) && run[0] <= a + 1e-6) {
            cap(&mut ring, l0, r0, -d0);
        }
        for &s in &run {
            let (_, r, m, _) = side(s);
            ring.push((r, -m.norm()));
        }
        let (l1, r1, _, d1) = side(run[run.len() - 1]);
        if !(flat(c.end) && run[run.len() - 1] >= b - 1e-6) {
            cap(&mut ring, r1, l1, d1);
        }
        let pts: Vec<V2> = ring.iter().map(|p| p.0).collect();
        if signed_area(&pts) <= 0.0 {
            continue;
        }
        let triangles = triangulate(&pts);
        let lf = lift(run[run.len() / 2]) as f32;
        fills.push(Fill {
            level: p.level,
            class: p.class,
            kind: FillKind::Island,
            road: Some(p.road),
            outward: ring.iter().map(|p| p.1).collect(),
            line_outward: vec![V2::default(); pts.len()],
            lift: vec![lf; pts.len()],
            vertices: pts,
            triangles,
        });
    }
}

/// Where a median narrows inside a taper, the paved strip between the directions is marked as an
/// excluded area (border lines and stripes, PL P-21).
fn narrowing_medians(c: &Chain, ss: &[f64], wide: &dyn Fn(f64) -> bool, style: &Style, marks: &mut Vec<Marking>) {
    let mut run: Vec<f64> = Vec::new();
    let mut runs: Vec<Vec<f64>> = Vec::new();
    for &s in ss {
        let m = c.section_at(s).0.median;
        if m >= MIN_MEDIAN_M && !wide(s) {
            run.push(s);
        } else if !run.is_empty() {
            runs.push(std::mem::take(&mut run));
        }
    }
    if !run.is_empty() {
        runs.push(run);
    }
    for run in runs.into_iter().filter(|r| r.len() > 1) {
        let (s0, s1) = (run[0], run[run.len() - 1]);
        // Points every half metre (the median changes smoothly).
        let n = ((s1 - s0) / 0.5).ceil().max(1.0) as usize;
        let us: Vec<f64> = (0..=n).map(|k| (s1 - s0) * k as f64 / n as f64).collect();
        let at = |u: f64| {
            let s = s0 + u;
            let o = c.section_at(s).0.offsets();
            let (m, p) = (c.miter_at(s), c.centre_at(s));
            (p + m * o[3], p + m * o[4])
        };
        let p = c.piece_at((s0 + s1) / 2.0);
        let ex = if style.class(p.class).long_lane_line {
            style.markings.excluded_wide
        } else {
            style.markings.excluded_narrow
        };
        crate::split::excluded_area(&us, &at, false, false, ex, [true, true], style, p.level, marks);
    }
}

fn junction_fill(j: &JunctionShape, lift: f32, report: &mut GeometryReport) -> Fill {
    let ring = &j.ring;
    let n = ring.len();
    let area = signed_area(ring);
    report.samples += 1;
    if n < 3 || area <= 0.0 || self_crossing(ring).is_some() || !point_in_polygon(j.centre, ring) {
        let at = self_crossing(ring).unwrap_or(j.centre);
        report.add(IssueKind::JunctionOutline, at, None, area);
    }
    if let Some(at) = spike(ring, &j.mouth) {
        report.add(IssueKind::Spike, at, None, 0.0);
    }
    let triangles = triangulate(ring);
    let tri_area: f64 = triangles
        .iter()
        .map(|t| {
            let [a, b, c] = t.map(|i| ring[i as usize]);
            ((b - a).cross(c - a) / 2.0).abs()
        })
        .sum();
    if (tri_area - area.abs()).abs() > 1e-6 * area.abs().max(1.0) {
        report.add(IssueKind::JunctionTriangles, j.centre, None, tri_area - area.abs());
    }
    // Outward along the outline: the corner's miter of its two edges; road mouths keep the road's.
    let edge_normal = |k: usize| {
        let (p, q) = (ring[k], ring[(k + 1) % n]);
        let d = (q - p).norm();
        V2::new(d.y, -d.x)
    };
    let outward: Vec<V2> = (0..n)
        .map(|k| match j.mouth[k] {
            Some(m) => m,
            None => {
                let (n1, n2) = (edge_normal((k + n - 1) % n), edge_normal(k));
                let sum = n1 + n2;
                let d = 1.0 + n1.dot(n2);
                limit(if d > 1e-6 { sum * (1.0 / d) } else { n2 })
            }
        })
        .collect();
    Fill {
        level: j.level,
        class: j.class,
        kind: FillKind::Junction,
        road: None,
        vertices: ring.clone(),
        line_outward: outward.clone(),
        outward,
        lift: vec![lift; n],
        triangles,
    }
}
