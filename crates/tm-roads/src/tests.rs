//! The Sandbox cases: every one is built from edits, as a user would draw it, and must pass every
//! geometry check.

use super::*;

pub(crate) fn style() -> Style {
    let profile = tm_profile::load(tm_profile::BUILT_IN_PL, "pl.json").expect("built-in profile");
    Style::from_profile(&profile)
}

fn props(class: &str, fwd: u8, back: u8, level: i8) -> RoadProps {
    RoadProps { class: class.into(), lanes_forward: fwd, lanes_backward: back, level }
}

fn road(m: &RoadModel, pts: &[(f64, f64)], p: RoadProps) -> RoadModel {
    let points = pts.iter().map(|&(x, y)| V2::new(x, y)).collect();
    apply(
        m,
        &Edit::AddRoad {
            points,
            props: p,
            snap_m: 3.0,
            start_slot: None,
            end_slot: None,
            start_align: None,
            end_align: None,
            ramp_taper_m: None,
        },
        &style(),
    )
    .expect("edit")
    .model
}

fn built(m: &RoadModel) -> RoadMesh {
    let mesh = build(m, &style(), SANDBOX_ORIGIN);
    assert!(mesh.report.is_clean(), "geometry problems: {:#?}", mesh.report.issues);
    assert!(mesh.report.samples > 0);
    mesh
}

fn width_at(mesh: &RoadMesh, road: u32, x: f64) -> f64 {
    // Width of the road surface across the line x = const (roads along the x axis).
    let mut ys: Vec<f64> = Vec::new();
    for f in mesh.fills.iter().filter(|f| f.road == Some(road)) {
        for t in &f.triangles {
            let p = t.map(|i| f.vertices[i as usize]);
            for (a, b) in [(p[0], p[1]), (p[1], p[2]), (p[2], p[0])] {
                if (a.x - x) * (b.x - x) <= 0.0 && (a.x - b.x).abs() > 1e-9 {
                    ys.push(a.y + (b.y - a.y) * (x - a.x) / (b.x - a.x));
                }
            }
        }
    }
    ys.iter().copied().fold(f64::NEG_INFINITY, f64::max) - ys.iter().copied().fold(f64::INFINITY, f64::min)
}

#[test]
fn straight_road() {
    let m = road(&RoadModel::default(), &[(0.0, 0.0), (100.0, 0.0)], props("G", 1, 1, 0));
    let mesh = built(&m);
    assert_eq!(mesh.stats.junctions, 0);
    // G: two 3.5 m lanes and a 0.5 m paved strip on each side.
    assert!((width_at(&mesh, m.roads[0].id, 50.0) - 8.0).abs() < 1e-6);
    // A double solid centre line (P-4: two 0.12 m lines 0.12 m apart) along the middle.
    for side in [1.0, -1.0] {
        assert!(mesh.markings.iter().any(|k| k.vertices.iter().all(|v| (side * v.y - 0.12).abs() < 0.07)));
    }
    // Faint flow arrows, both ways.
    assert!(mesh.markings.iter().filter(|k| k.color == markings::ARROW_COLOR).count() >= 4);
}

#[test]
fn curve() {
    let m = road(&RoadModel::default(), &[(0.0, 0.0), (60.0, 0.0), (60.0, 60.0)], props("Z", 1, 1, 0));
    let mesh = built(&m);
    assert_eq!(mesh.stats.junctions, 0);
    // Every surface vertex is half a road width from the arc's centre line.
    let centre = V2::new(0.0, 60.0);
    for f in &mesh.fills {
        for v in &f.vertices {
            let d = (*v - centre).len();
            assert!((d - 56.5).abs() < 0.05 || (d - 63.5).abs() < 0.05, "{d}");
        }
    }
}

#[test]
fn t_junction() {
    let m = road(&RoadModel::default(), &[(-80.0, 0.0), (80.0, 0.0)], props("G", 1, 1, 0));
    let m = road(&m, &[(0.0, 60.0), (0.0, 2.0)], props("L", 1, 1, 0));
    let mesh = built(&m);
    assert_eq!(mesh.stats.junctions, 1);
    assert_eq!(m.roads.len(), 3);
}

#[test]
fn crossroads_and_skewed_crossroads() {
    let m = road(&RoadModel::default(), &[(-80.0, 0.0), (80.0, 0.0)], props("G", 2, 2, 0));
    let m = road(&m, &[(0.0, -80.0), (0.0, 80.0)], props("Z", 1, 1, 0));
    let mesh = built(&m);
    assert_eq!(mesh.stats.junctions, 1);
    let m = road(&RoadModel::default(), &[(-80.0, 0.0), (80.0, 0.0)], props("G", 1, 1, 0));
    let m = road(&m, &[(-40.0, -70.0), (40.0, 70.0)], props("L", 1, 1, 0));
    built(&m);
}

#[test]
fn roundabout_with_four_approaches() {
    let m = road(&RoadModel::default(), &[(-100.0, 0.0), (100.0, 0.0)], props("Z", 1, 1, 0));
    let m = road(&m, &[(0.0, -100.0), (0.0, 100.0)], props("L", 1, 1, 0));
    let out =
        apply(&m, &Edit::AddRoundabout { centre: V2::default(), radius_m: 18.0, props: props("Z", 1, 0, 0) }, &style())
            .unwrap();
    let mesh = built(&out.model);
    assert_eq!(mesh.stats.junctions, 4);
    // Nothing is drawn on the island.
    for f in &mesh.fills {
        for v in &f.vertices {
            assert!(v.len() > 18.0 - 2.0 - 0.01, "{v:?}");
        }
    }
}

#[test]
fn roundabout_alone_is_a_closed_ring() {
    let out = apply(
        &RoadModel::default(),
        &Edit::AddRoundabout { centre: V2::default(), radius_m: 15.0, props: props("Z", 1, 0, 0) },
        &style(),
    )
    .unwrap();
    let mesh = built(&out.model);
    assert_eq!((mesh.stats.chains, mesh.stats.junctions), (1, 0));
}

#[test]
fn lane_change_tapers_on_the_wider_road() {
    let m = road(&RoadModel::default(), &[(0.0, 0.0), (300.0, 0.0)], props("G", 1, 1, 0));
    let id = m.roads[0].id;
    let out = apply(&m, &Edit::SplitRoad { id, at: V2::new(150.0, 0.0) }, &style()).unwrap();
    let second = out.model.roads.iter().find(|r| r.id != id).unwrap().id;
    let m = apply(&out.model, &Edit::SetRoad { id: second, props: props("G", 2, 1, 0) }, &style()).unwrap().model;
    let mesh = built(&m);
    assert_eq!(mesh.stats.chains, 1, "one continuous road");
    // 2 lanes before the change, 3 after the taper (G: 12 m per metre of width change → 42 m);
    // each width includes the two 0.5 m paved strips.
    assert!((width_at(&mesh, id, 100.0) - 8.0).abs() < 1e-6);
    assert!((width_at(&mesh, second, 150.5) - 8.0).abs() < 0.05);
    let mid = width_at(&mesh, second, 171.0);
    assert!(mid > 8.5 && mid < 11.0, "{mid}");
    assert!((width_at(&mesh, second, 250.0) - 11.5).abs() < 1e-6);
    // Lane lines only where the width is steady.
    let lane_lines = mesh.markings.iter().filter(|k| k.vertices.iter().all(|v| v.x > 150.0 + 41.0)).count();
    assert!(lane_lines > 0);
}

#[test]
fn bridge_over_a_road() {
    let m = road(&RoadModel::default(), &[(-100.0, 0.0), (100.0, 0.0)], props("G", 1, 1, 0));
    let m = road(&m, &[(0.0, -100.0), (0.0, 100.0)], props("G", 1, 1, 1));
    let mesh = built(&m);
    assert_eq!(mesh.stats.junctions, 0, "no junction between levels");
    let bridge: Vec<&Fill> = mesh.fills.iter().filter(|f| f.level == 1).collect();
    assert!(!bridge.is_empty());
    // A bridge with free ends is lifted all along.
    assert!(bridge.iter().all(|f| f.lift.iter().all(|&l| l > 0.99)));
}

#[test]
fn bridge_landing_on_streets_rises_from_them() {
    let m = road(&RoadModel::default(), &[(-150.0, -60.0), (-150.0, 60.0)], props("G", 1, 1, 0));
    let m = road(&m, &[(150.0, -60.0), (150.0, 60.0)], props("G", 1, 1, 0));
    let m = road(&m, &[(0.0, -100.0), (0.0, 100.0)], props("G", 1, 1, 0));
    let m = road(&m, &[(-150.0, 0.0), (150.0, 0.0)], props("G", 1, 1, 1));
    let mesh = built(&m);
    assert_eq!(mesh.stats.junctions, 2, "the bridge lands on both side streets, not on the middle one");
    let lifts: Vec<(f64, f32)> = mesh
        .fills
        .iter()
        .filter(|f| f.level == 1)
        .flat_map(|f| f.vertices.iter().zip(&f.lift).map(|(v, &l)| (v.x, l)))
        .collect();
    assert!(lifts.iter().any(|&(x, l)| x < -130.0 && l < 0.05), "low where it leaves the street");
    assert!(lifts.iter().filter(|&&(x, _)| x.abs() < 50.0).all(|&(_, l)| l > 0.99), "fully up over the middle street");
}

#[test]
fn one_way_road_and_dead_end_have_kerbs_all_round() {
    let m = road(&RoadModel::default(), &[(0.0, 0.0), (80.0, 0.0)], props("GP", 2, 0, 0));
    let mesh = built(&m);
    let f = &mesh.fills[0];
    // The first two vertices (the start cap) push backwards as well as sideways.
    assert!(f.outward[0].x < -0.5 && f.outward[1].x < -0.5);
}

#[test]
fn y_junction_and_sharp_side_road() {
    let m = road(&RoadModel::default(), &[(-100.0, 0.0), (0.0, 0.0)], props("G", 1, 1, 0));
    let m = road(&m, &[(0.0, 0.0), (80.0, 40.0)], props("G", 1, 1, 0));
    let m = road(&m, &[(0.0, 0.0), (80.0, -40.0)], props("Z", 1, 1, 0));
    built(&m);
    let m = road(&RoadModel::default(), &[(-100.0, 0.0), (100.0, 0.0)], props("G", 1, 1, 0));
    let m = road(&m, &[(20.0, 0.0), (90.0, 25.0)], props("L", 1, 1, 0));
    built(&m);
}

#[test]
fn bytes_have_the_map_format() {
    let m = road(&RoadModel::default(), &[(0.0, 0.0), (100.0, 0.0)], props("G", 1, 1, 0));
    let bytes = build(&m, &style(), SANDBOX_ORIGIN).to_bytes();
    assert_eq!(&bytes[0..4], b"BCR5");
    assert_eq!(u32::from_le_bytes(bytes[4..8].try_into().unwrap()), 1);
    assert_eq!(bytes.len() % 4, 0);
}

/// A road drawn without snapping (as OpenStreetMap data arrives).
fn loose(m: &RoadModel, pts: &[(f64, f64)], p: RoadProps) -> RoadModel {
    let points = pts.iter().map(|&(x, y)| V2::new(x, y)).collect();
    apply(
        m,
        &Edit::AddRoad {
            points,
            props: p,
            snap_m: 0.0,
            start_slot: None,
            end_slot: None,
            start_align: None,
            end_align: None,
            ramp_taper_m: None,
        },
        &style(),
    )
    .expect("edit")
    .model
}

fn junction_count(m: &RoadModel) -> usize {
    m.nodes.iter().filter(|n| m.degree(n.id) >= 3).count()
}

#[test]
fn a_road_ending_near_another_joins_it() {
    let m = loose(&RoadModel::default(), &[(-80.0, 0.0), (80.0, 0.0)], props("G", 1, 1, 0));
    // Ends 1.5 m short of the main road's edge.
    let m = loose(&m, &[(10.0, 60.0), (10.0, 5.5)], props("L", 1, 1, 0));
    assert_eq!(junction_count(&m), 1);
    built(&m);
}

#[test]
fn a_road_overshooting_another_is_trimmed() {
    let m = loose(&RoadModel::default(), &[(-80.0, 0.0), (80.0, 0.0)], props("G", 1, 1, 0));
    let m = loose(&m, &[(10.0, 60.0), (10.0, -2.5)], props("L", 1, 1, 0));
    assert_eq!(junction_count(&m), 1);
    assert_eq!(m.roads.len(), 3, "no stub left on the far side");
    built(&m);
}

#[test]
fn three_roads_ending_almost_at_one_point_meet_in_one_junction() {
    let m = loose(&RoadModel::default(), &[(-60.0, 0.0), (0.0, 0.0)], props("G", 1, 1, 0));
    let m = loose(&m, &[(60.0, 10.0), (2.0, 1.0)], props("G", 1, 1, 0));
    let m = loose(&m, &[(5.0, -60.0), (1.0, -2.0)], props("Z", 1, 1, 0));
    assert_eq!(junction_count(&m), 1);
    let mesh = built(&m);
    assert_eq!(mesh.stats.junctions, 1);
}

#[test]
fn a_shallow_side_road_is_bent_to_enter_cleanly() {
    let m = loose(&RoadModel::default(), &[(-80.0, 0.0), (80.0, 0.0)], props("G", 1, 1, 0));
    let m = road(&m, &[(70.0, 12.0), (0.0, 0.0)], props("L", 1, 1, 0));
    let mesh = built(&m);
    assert_eq!(mesh.stats.junctions, 1);
}

#[test]
fn a_road_ending_next_to_a_roundabout_joins_the_ring() {
    let ring = apply(
        &RoadModel::default(),
        &Edit::AddRoundabout { centre: V2::default(), radius_m: 16.0, props: props("Z", 1, 0, 0) },
        &style(),
    )
    .unwrap()
    .model;
    let m = loose(&ring, &[(70.0, 3.0), (21.0, 2.0)], props("L", 1, 1, 0));
    assert_eq!(junction_count(&m), 1);
    built(&m);
}

#[test]
fn side_roads_close_together_become_one_junction() {
    let m = loose(&RoadModel::default(), &[(-80.0, 0.0), (80.0, 0.0)], props("G", 1, 1, 0));
    let m = road(&m, &[(0.0, 60.0), (0.0, 0.0)], props("L", 1, 1, 0));
    let m = road(&m, &[(8.0, -60.0), (8.0, 0.0)], props("L", 1, 1, 0));
    assert_eq!(junction_count(&m), 1, "a staggered pair 8 m apart becomes a crossroads");
    built(&m);
}

#[test]
fn careless_drawing_never_breaks_a_junction() {
    // Deterministic pseudo-random roads (a small LCG), drawn without snapping.
    let mut seed: u64 = 0x5eed_b0ad;
    let mut rnd = move || {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((seed >> 33) as f64) / f64::from(1u32 << 31)
    };
    let classes = ["GP", "G", "Z", "L", "D"];
    for round in 0..80 {
        let mut m = RoadModel::default();
        for _ in 0..10 {
            let (x0, y0, x1, y1) =
                (rnd() * 200.0 - 100.0, rnd() * 200.0 - 100.0, rnd() * 200.0 - 100.0, rnd() * 200.0 - 100.0);
            if (x1 - x0).hypot(y1 - y0) < 20.0 {
                continue;
            }
            let class = classes[(rnd() * classes.len() as f64) as usize % classes.len()];
            let lanes = 1 + (rnd() * 2.0) as u8;
            let points = vec![V2::new(x0, y0), V2::new(x1, y1)];
            if let Ok(out) = apply(
                &m,
                &Edit::AddRoad {
                    points,
                    props: props(class, lanes, 1, 0),
                    snap_m: 0.0,
                    start_slot: None,
                    end_slot: None,
                    start_align: None,
                    end_align: None,
                    ramp_taper_m: None,
                },
                &style(),
            ) {
                m = out.model;
            }
        }
        let mesh = build(&m, &style(), SANDBOX_ORIGIN);
        if std::env::var("CARELESS_DUMP").is_ok() {
            let file =
                std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../target/careless-{round}.json"));
            let _ = std::fs::write(&file, serde_json::to_string(&m).unwrap_or_default());
            eprintln!("round {round}: {} junctions, {} fallbacks", mesh.stats.junctions, mesh.stats.junction_fallbacks);
        }
        let bad: Vec<_> = mesh
            .report
            .issues
            .iter()
            // Everything that shows on screen; two separate junction shapes overlapping does not
            // (same surface colour, kerbs drawn underneath), so it is only reported.
            .filter(|i| i.kind != IssueKind::JunctionOverlap)
            .collect();
        if !bad.is_empty() {
            // Saved for `cargo run -p tm-roads --example render -- <file>`.
            let file =
                std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../target/careless-{round}.json"));
            let _ = std::fs::write(&file, serde_json::to_string(&m).unwrap_or_default());
        }
        assert!(bad.is_empty(), "round {round}: {bad:#?}");
    }
}

#[test]
fn a_d_road_with_too_many_lanes_still_shows_its_directions() {
    let m = road(&RoadModel::default(), &[(0.0, 0.0), (120.0, 0.0)], props("D", 4, 2, 0));
    let mesh = built(&m);
    // D is a single carriageway: a double solid centre line divides the 4 + 2 lanes.
    let arrows: Vec<&Marking> = mesh.markings.iter().filter(|k| k.color == markings::ARROW_COLOR).collect();
    let east = arrows.iter().filter(|a| a.vertices[5].x > a.vertices[0].x).count();
    let west = arrows.len() - east;
    assert_eq!(east, 2 * west, "four lanes one way, two the other");
}

#[test]
fn a_minor_road_gives_way_at_a_t_junction() {
    let m = road(&RoadModel::default(), &[(-80.0, 0.0), (80.0, 0.0)], props("G", 1, 1, 0));
    let m = road(&m, &[(0.0, 60.0), (0.0, 1.0)], props("L", 1, 1, 0));
    let mesh = built(&m);
    let triangles = mesh.markings.iter().filter(|k| k.vertices.len() == 3).count();
    assert!(triangles >= 2, "give-way triangles across the incoming lane");
}

/// A road attached to some lanes of another road's end (at its start or its end).
fn branch(m: &RoadModel, pts: &[(f64, f64)], class: &str, start: Option<LaneSlot>, end: Option<LaneSlot>) -> RoadModel {
    let points = pts.iter().map(|&(x, y)| V2::new(x, y)).collect();
    let edit = Edit::AddRoad {
        points,
        props: props(class, 1, 1, 0),
        snap_m: 0.0,
        start_slot: start,
        end_slot: end,
        start_align: None,
        end_align: None,
        ramp_taper_m: None,
    };
    apply(m, &edit, &style()).expect("edit").model
}

fn slot(road: u32, at_end: bool, first: u8, count: u8) -> Option<LaneSlot> {
    Some(LaneSlot { road, at_end, first, count })
}

fn gores(mesh: &RoadMesh) -> usize {
    mesh.fills.iter().filter(|f| f.road.is_none() && f.kind == FillKind::Junction).count()
}

#[test]
fn a_four_lane_one_way_road_splits_two_and_two() {
    let m = road(&RoadModel::default(), &[(0.0, 0.0), (100.0, 0.0)], props("G", 4, 0, 0));
    let trunk = m.roads[0].id;
    let m = branch(&m, &[(100.0, 5.0), (190.0, 45.0)], "G", slot(trunk, true, 0, 2), None);
    let m = branch(&m, &[(100.0, -5.0), (190.0, -45.0)], "G", slot(trunk, true, 2, 2), None);
    assert_eq!(m.roads.len(), 3);
    for r in m.roads.iter().filter(|r| r.id != trunk) {
        assert_eq!((r.props.lanes_forward, r.props.lanes_backward), (2, 0), "each branch continues two lanes");
    }
    let mesh = built(&m);
    assert_eq!(mesh.stats.junctions, 0, "a clean split, not a junction blob");
    // An ordinary road forks like a fork in the road: the kerbs meet in a point, nothing between.
    assert_eq!((gores(&mesh), stripes(&mesh)), (0, 0), "no filler between the branches");
}

/// Excluded-area stripes (four-corner pieces without side vectors).
fn stripes(mesh: &RoadMesh) -> usize {
    mesh.markings.iter().filter(|k| k.vertices.len() == 4 && k.side.iter().all(|s| s.len() == 0.0)).count()
}

#[test]
fn a_fast_road_exit_gets_a_hatched_gore() {
    let m = road(&RoadModel::default(), &[(0.0, 0.0), (100.0, 0.0)], props("GP", 4, 0, 0));
    let trunk = m.roads[0].id;
    let m = branch(&m, &[(100.0, 7.0), (260.0, 60.0)], "GP", slot(trunk, true, 0, 2), None);
    let m = branch(&m, &[(100.0, -7.0), (260.0, -60.0)], "GP", slot(trunk, true, 2, 2), None);
    let mesh = built(&m);
    assert_eq!(gores(&mesh), 1, "a paved gore between the branches");
    assert!(stripes(&mesh) >= 4, "P-21 stripes in the gore");
}

#[test]
fn a_four_lane_one_way_road_splits_three_and_one() {
    let m = road(&RoadModel::default(), &[(0.0, 0.0), (100.0, 0.0)], props("G", 4, 0, 0));
    let trunk = m.roads[0].id;
    let m = branch(&m, &[(100.0, 2.0), (200.0, 20.0)], "G", slot(trunk, true, 0, 3), None);
    let m = branch(&m, &[(100.0, -6.0), (180.0, -60.0)], "Z", slot(trunk, true, 3, 1), None);
    let lanes: Vec<u8> = m.roads.iter().filter(|r| r.id != trunk).map(|r| r.props.lanes_forward).collect();
    assert_eq!(lanes, vec![3, 1]);
    let mesh = built(&m);
    assert_eq!(gores(&mesh), 0);
}

#[test]
fn a_divided_road_splits_into_its_two_carriageways() {
    let m = road(&RoadModel::default(), &[(0.0, 0.0), (120.0, 0.0)], props("GP", 2, 2, 0));
    let trunk = m.roads[0].id;
    // Left: the two lanes heading into the trunk; right: the two leaving it.
    let m = branch(&m, &[(120.0, 6.0), (210.0, 50.0)], "GP", slot(trunk, true, 0, 2), None);
    let m = branch(&m, &[(120.0, -6.0), (210.0, -50.0)], "GP", slot(trunk, true, 2, 2), None);
    let branches: Vec<(u8, u8)> =
        m.roads.iter().filter(|r| r.id != trunk).map(|r| (r.props.lanes_forward, r.props.lanes_backward)).collect();
    assert_eq!(branches, vec![(0, 2), (2, 0)], "each carriageway continues as a one-way road");
    let mesh = built(&m);
    // The median runs on as an island between the branches.
    assert!(mesh.fills.iter().any(|f| f.kind == FillKind::Island && f.road.is_none()));
}

#[test]
fn two_roads_merge_into_one() {
    let m = road(&RoadModel::default(), &[(100.0, 0.0), (200.0, 0.0)], props("G", 4, 0, 0));
    let trunk = m.roads[0].id;
    // Looking out of the trunk's start (westwards) its lanes all head into it.
    let m = branch(&m, &[(10.0, -45.0), (100.0, -5.0)], "G", None, slot(trunk, false, 0, 2));
    let m = branch(&m, &[(10.0, 45.0), (100.0, 5.0)], "G", None, slot(trunk, false, 2, 2));
    for r in m.roads.iter().filter(|r| r.id != trunk) {
        assert_eq!((r.props.lanes_forward, r.props.lanes_backward), (2, 0), "both flow into the trunk");
    }
    let mesh = built(&m);
    assert_eq!((mesh.stats.junctions, gores(&mesh)), (0, 0));
}

#[test]
fn one_branch_leaves_the_other_lanes_free_with_a_kerb() {
    let m = road(&RoadModel::default(), &[(0.0, 0.0), (100.0, 0.0)], props("G", 4, 0, 0));
    let trunk = m.roads[0].id;
    let m = branch(&m, &[(100.0, 5.0), (190.0, 45.0)], "G", slot(trunk, true, 0, 2), None);
    let mesh = built(&m);
    assert!(mesh.fills.iter().any(|f| f.road == Some(trunk) && f.vertices.len() == 4), "a kerb across the free lanes");
    // The free lanes can still take a branch; taken lanes cannot.
    let taken = apply(
        &m,
        &Edit::AddRoad {
            points: vec![V2::new(100.0, 0.0), V2::new(190.0, -45.0)],
            props: props("G", 1, 1, 0),
            snap_m: 0.0,
            start_slot: slot(trunk, true, 1, 2),
            end_slot: None,
            start_align: None,
            end_align: None,
            ramp_taper_m: None,
        },
        &style(),
    );
    assert_eq!(taken.unwrap_err().key, "sandbox.error.laneTaken");
}

#[test]
fn a_slot_is_dropped_when_its_lanes_are_gone() {
    let m = road(&RoadModel::default(), &[(0.0, 0.0), (100.0, 0.0)], props("G", 4, 0, 0));
    let trunk = m.roads[0].id;
    let m = branch(&m, &[(100.0, -5.0), (190.0, -45.0)], "G", slot(trunk, true, 2, 2), None);
    let m = apply(&m, &Edit::SetRoad { id: trunk, props: props("G", 2, 0, 0) }, &style()).unwrap().model;
    assert!(m.slots().is_empty(), "lanes 3 and 4 no longer exist");
    built(&m);
}

#[test]
fn info_lists_free_road_ends_with_their_lanes_and_guides() {
    let m = road(&RoadModel::default(), &[(0.0, 0.0), (100.0, 0.0)], props("G", 4, 0, 0));
    let trunk = m.roads[0].id;
    let m = branch(&m, &[(100.0, 5.0), (190.0, 45.0)], "G", slot(trunk, true, 0, 2), None);
    let i = info(&m, &style());
    let end = i.ports.iter().find(|p| p.road == trunk && p.at_end).expect("the trunk's end is still a port");
    assert_eq!(end.lanes.len(), 4);
    let used: Vec<bool> = end.lanes.iter().map(|l| l.used_by.is_some()).collect();
    assert_eq!(used, vec![true, true, false, false], "the branch took the two left lanes");
    assert!(end.lanes.iter().all(|l| !l.inbound), "a one-way road: every lane leaves it");
    // Lane centres of the trunk: one per lane.
    let centres = i.guides.iter().filter(|g| g.road == trunk && g.kind == GuideKind::LaneCentre).count();
    assert!(centres >= 4);
    assert!(i.guides.iter().any(|g| g.road == trunk && g.kind == GuideKind::Road));
}

#[test]
fn preview_shows_the_result_or_why_it_cannot_be_built() {
    let m = road(&RoadModel::default(), &[(0.0, 0.0), (100.0, 0.0)], props("G", 4, 0, 0));
    let trunk = m.roads[0].id;
    let add = |start| Edit::AddRoad {
        points: vec![V2::new(100.0, 5.0), V2::new(190.0, 45.0)],
        props: props("G", 1, 1, 0),
        snap_m: 0.0,
        start_slot: start,
        end_slot: None,
        start_align: None,
        end_align: None,
        ramp_taper_m: None,
    };
    let (ok, mesh) = preview(&m, &add(slot(trunk, true, 0, 2)), &style(), SANDBOX_ORIGIN);
    assert!(ok.error.is_none() && ok.problems.is_empty(), "{ok:?}");
    assert!(mesh.is_some_and(|mesh| gores(&mesh) == 0), "one branch: no gore yet, a kerb across the free lanes");
    let (bad, mesh) = preview(&m, &add(slot(trunk, true, 7, 2)), &style(), SANDBOX_ORIGIN);
    assert_eq!(bad.error.map(|e| e.key.to_string()).as_deref(), Some("sandbox.error.badSlot"));
    assert!(mesh.is_none());
    // The bytes for the map: the JSON length, the JSON (padded to 4 bytes), then the mesh.
    let bytes = preview_bytes(&m, &add(slot(trunk, true, 0, 2)), &style(), SANDBOX_ORIGIN);
    let n = u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) as usize;
    assert_eq!((4 + n) % 4, 0);
    assert_eq!(u32::from_le_bytes([bytes[4 + n], bytes[5 + n], bytes[6 + n], bytes[7 + n]]), MESH_MAGIC);
}

#[test]
fn picking_every_lane_of_a_road_end_simply_continues_the_road() {
    let m = road(&RoadModel::default(), &[(90.0, 0.0), (0.0, 0.0)], props("L", 1, 1, 0));
    let first = m.roads[0].id;
    // As drawn with lane snapping: a 90° corner through both lanes of the end.
    let m = branch(&m, &[(0.0, 0.0), (0.0, -80.0)], "L", slot(first, true, 0, 2), None);
    assert!(m.slots().is_empty(), "an ordinary join, not a branch");
    assert_eq!(m.roads.len(), 2);
    assert_eq!(m.roads[0].to, m.roads[1].from, "joined at the road end's node");
    built(&m);
}

/// The drawn points of a road's chain after building (bends, branches and all).
fn drawn(m: &RoadModel, id: u32) -> Vec<V2> {
    let mut cs = chain::chains(m, &style());
    let node_pos = |n: u32| m.node(n).map_or(V2::default(), |n| n.at);
    junction::spread_legs(&mut cs, &node_pos);
    split::attach_branches(m, &mut cs, &style());
    cs.into_iter().find(|c| c.pieces.iter().any(|p| p.road == id)).map(|c| c.pts).unwrap_or_default()
}

#[test]
fn a_branch_turning_at_a_right_angle_never_swings_out() {
    let m = road(&RoadModel::default(), &[(0.0, 0.0), (100.0, 0.0)], props("G", 4, 0, 0));
    let trunk = m.roads[0].id;
    let m = branch(&m, &[(100.0, 3.5), (220.0, 3.5)], "G", slot(trunk, true, 0, 2), None);
    let m = branch(&m, &[(100.0, -3.5), (100.0, -110.0)], "G", slot(trunk, true, 2, 2), None);
    built(&m);
    let turning = m.roads.iter().find(|r| m.node(r.to).is_some_and(|n| n.at.y < -100.0)).expect("turning branch").id;
    let pts = drawn(&m, turning);
    let reach = pts.iter().map(|p| p.x).fold(f64::MIN, f64::max);
    assert!(reach < 100.0 + 30.0, "turns close to the drawn corner (reaches x = {reach:.1})");
    // One turn, never back and forth: the direction changes the same way all along.
    let turns: Vec<f64> = pts.windows(3).map(|w| (w[1] - w[0]).cross(w[2] - w[1])).filter(|t| t.abs() > 1e-6).collect();
    assert!(turns.iter().all(|t| *t < 0.0) || turns.iter().all(|t| *t > 0.0), "no S-curve");
}

#[test]
fn side_roads_at_shallow_angles_enter_close_to_a_right_angle() {
    for leaving in [true, false] {
        for deg in [15.0_f64, 30.0, 45.0] {
            let m = road(&RoadModel::default(), &[(-100.0, 0.0), (100.0, 0.0)], props("G", 1, 1, 0));
            let (sn, cs) = deg.to_radians().sin_cos();
            let far = (80.0 * cs, 80.0 * sn);
            let pts = if leaving { [(0.0, 0.0), far] } else { [far, (0.0, 0.0)] };
            let m = road(&m, &pts, props("L", 1, 1, 0));
            built(&m);
            let side = m.roads.iter().find(|r| r.props.class == "L").expect("side road").id;
            let mut p = drawn(&m, side);
            if !leaving {
                p.reverse();
            }
            // Its direction 10 m out from the junction.
            let k = p.iter().position(|q| q.len() > 10.0).expect("long enough");
            let dir = (p[k] - p[k - 1]).norm();
            let entry = dir.y.atan2(dir.x).to_degrees();
            assert!(
                entry >= 55.0,
                "{deg}° side road ({}) enters at {entry:.0}°",
                if leaving { "leaving" } else { "joining" }
            );
        }
    }
}

/// A road whose end is placed beside a narrower road's free end.
fn beside(m: &RoadModel, pts: &[(f64, f64)], p: RoadProps, align: Align) -> Result<RoadModel, tm_msg::Message> {
    let points = pts.iter().map(|&(x, y)| V2::new(x, y)).collect();
    let edit = Edit::AddRoad {
        points,
        props: p,
        snap_m: 0.0,
        start_slot: None,
        end_slot: None,
        start_align: None,
        end_align: Some(align),
        ramp_taper_m: None,
    };
    apply(m, &edit, &style()).map(|o| o.model)
}

#[test]
fn roads_of_different_widths_join_the_same_way_whichever_comes_first() {
    // A 3-lane road (2 lanes eastwards, 1 westwards) and a 2-lane road continuing it eastwards.
    for (align, first, narrow) in [(Align::Left, 0, (1, 1)), (Align::Right, 1, (2, 0))] {
        // Wide first: the narrow road picks the wide road's lanes along that edge.
        let w = road(&RoadModel::default(), &[(0.0, 0.0), (100.0, 0.0)], props("G", 2, 1, 0));
        let wide = w.roads[0].id;
        // Continuing the two edge lanes: 3 × 3.5 m lanes, 0.5 m shoulders, the narrow road keeps
        // its shoulder on the inner side too, so its middle is 1.75 m to the side.
        let side = if align == Align::Left { 1.75 } else { -1.75 };
        let edit = Edit::AddRoad {
            points: vec![V2::new(100.0, side), V2::new(200.0, side)],
            props: props("G", narrow.0, narrow.1, 0),
            snap_m: 0.0,
            start_slot: slot(wide, true, first, 2),
            end_slot: None,
            start_align: None,
            end_align: None,
            ramp_taper_m: None,
        };
        let a = apply(&w, &edit, &style()).expect("wide first").model;
        // Narrow first: the wide road ends beside it.
        let n = road(&RoadModel::default(), &[(100.0, 0.0), (200.0, 0.0)], props("G", narrow.0, narrow.1, 0));
        let b = beside(&n, &[(0.0, 0.0), (100.0, 0.0)], props("G", 2, 1, 0), align).expect("narrow first");
        for m in [&a, &b] {
            let slots = m.slots();
            assert_eq!(slots.len(), 1, "{align:?}: the narrow road is a lane-level branch");
            assert_eq!((slots[0].2.first, slots[0].2.count), (first, 2), "{align:?}: the same lanes");
            let mesh = built(m);
            assert!(mesh.fills.iter().any(|f| f.vertices.len() == 4), "{align:?}: a square step across the free lane");
        }
        // The narrow road's lanes and the wide road's lanes along that edge run in one straight line.
        let pts = |m: &RoadModel, lanes: (u8, u8)| {
            let r = m.roads.iter().find(|r| (r.props.lanes_forward, r.props.lanes_backward) == lanes).expect("road");
            (m.node(r.from).map(|n| n.at).unwrap_or_default(), m.node(r.to).map(|n| n.at).unwrap_or_default())
        };
        for m in [&a, &b] {
            let (w0, w1) = pts(m, (2, 1));
            let (n0, n1) = pts(m, narrow);
            assert!((w0.y - w1.y).abs() < 0.01 && (n0.y - n1.y).abs() < 0.01, "{align:?}: both straight");
            assert!(((n0.y - w1.y) - side).abs() < 0.01, "{align:?}: the narrow road continues the edge lanes");
        }
    }
}

#[test]
fn aligning_lanes_that_run_the_wrong_way_is_refused_with_a_reason() {
    let n = road(&RoadModel::default(), &[(100.0, 0.0), (200.0, 0.0)], props("G", 1, 1, 0));
    // Its right edge would continue the two eastbound lanes: a two-way road cannot.
    let err = beside(&n, &[(0.0, 0.0), (100.0, 0.0)], props("G", 2, 1, 0), Align::Right).unwrap_err();
    assert_eq!(err.key, "sandbox.error.laneDirections");
    // Nowhere near a narrower road's end.
    let err = beside(&n, &[(0.0, 50.0), (60.0, 50.0)], props("G", 2, 1, 0), Align::Left).unwrap_err();
    assert_eq!(err.key, "sandbox.error.alignNoEnd");
}

#[test]
fn a_wider_road_started_from_a_narrower_road_end_continues_its_lanes_along_an_edge() {
    // A 2-lane road (1 + 1) eastwards, then a 3-lane road (2 east + 1 west) drawn on from its end.
    // Looking out of the wide road's start (westwards) its lanes left to right: the two eastbound
    // ones (heading into it), then the westbound one. The two-way narrow road can only continue
    // the right pair; the left pair runs one way and is refused.
    for (align, ok) in [(Align::Left, false), (Align::Right, true)] {
        let n = road(&RoadModel::default(), &[(0.0, 0.0), (100.0, 0.0)], props("G", 1, 1, 0));
        let narrow = n.roads[0].id;
        let edit = Edit::AddRoad {
            points: vec![V2::new(100.0, 0.0), V2::new(200.0, 0.0)],
            props: props("G", 2, 1, 0),
            snap_m: 0.0,
            start_slot: None,
            end_slot: None,
            start_align: Some(align),
            end_align: None,
            ramp_taper_m: None,
        };
        let m = apply(&n, &edit, &style()).map(|o| o.model);
        if !ok {
            assert_eq!(m.unwrap_err().key, "sandbox.error.laneDirections");
            continue;
        }
        let m = m.expect("aligned on the right");
        let slots = m.slots();
        assert_eq!(slots.len(), 1, "the narrow road is a lane-level branch");
        assert_eq!((slots[0].0, slots[0].2.first, slots[0].2.count), (narrow, 1, 2));
        let mesh = built(&m);
        assert!(mesh.fills.iter().any(|f| f.vertices.len() == 4), "a square step");
        let wide = m.roads.iter().find(|r| r.id != narrow).expect("wide road");
        let (a, b) =
            (m.node(wide.from).map(|n| n.at).unwrap_or_default(), m.node(wide.to).map(|n| n.at).unwrap_or_default());
        assert!((a.y - b.y).abs() < 0.01, "the wide road stays straight");
    }
}

#[test]
fn an_on_ramp_joins_along_an_acceleration_lane_and_an_off_ramp_leaves_along_a_deceleration_lane() {
    let g = style().class(style().class_index("G"));
    for on in [true, false] {
        let m = road(&RoadModel::default(), &[(0.0, 0.0), (420.0, 0.0)], props("G", 2, 0, 0));
        let pts: &[(f64, f64)] = if on { &[(-20.0, -50.0), (100.0, 0.0)] } else { &[(150.0, 0.0), (420.0, -60.0)] };
        let m = road(&m, pts, props("Z", 1, 0, 0));
        let mesh = built(&m);
        assert_eq!(mesh.stats.junctions, 0, "on {on}: a ramp, not a junction");
        let with_lane: Vec<&Road> = m.roads.iter().filter(|r| r.added_lane).collect();
        assert_eq!(with_lane.len(), 1, "on {on}: one stretch with an added lane");
        let w = with_lane[0];
        assert_eq!((w.props.lanes_forward, w.props.lanes_backward), (3, 0));
        let (a, b) = (m.node(w.from).map(|n| n.at).unwrap_or_default(), m.node(w.to).map(|n| n.at).unwrap_or_default());
        let want = if on { g.acceleration_m } else { g.deceleration_m };
        assert!(((b - a).len() - want).abs() < 1.0, "on {on}: the lane is {:.0} m, wants {want:.0} m", (b - a).len());
        // The main road's lanes run straight on: its pieces before and after stay on one line.
        for r in m.roads.iter().filter(|r| r.props.class == "G" && !r.added_lane) {
            for n in [r.from, r.to] {
                let y = m.node(n).map_or(0.0, |n| n.at.y);
                assert!(y.abs() < 0.01, "on {on}: the main road stays straight (node at y = {y:.3})");
            }
        }
        assert_eq!(m.slots().len(), 3, "on {on}: the road before, the road after and the ramp are lane-level");
        // The added lane tapers away (or opens) over the taper length, with a lane-drop line along it.
        let wedge = mesh.fills.iter().any(|f| f.road == Some(w.id) && f.vertices.len() > 4);
        assert!(wedge, "on {on}: a tapered end of the added lane");
        let drop_w = style().markings.lane_drop.width_m;
        assert!(
            mesh.markings
                .iter()
                .any(|k| k.vertices.len() == 4 && ((k.vertices[0] - k.vertices[1]).len() - drop_w).abs() < 0.01)
        );
    }
}

#[test]
fn a_ramp_needs_room_for_its_added_lane_and_two_way_roads_still_make_junctions() {
    let m = road(&RoadModel::default(), &[(0.0, 0.0), (420.0, 0.0)], props("G", 2, 0, 0));
    // Too close to the road's end for the acceleration lane and its taper.
    let edit = Edit::AddRoad {
        points: vec![V2::new(250.0, -50.0), V2::new(370.0, 0.0)],
        props: props("Z", 1, 0, 0),
        snap_m: 3.0,
        start_slot: None,
        end_slot: None,
        start_align: None,
        end_align: None,
        ramp_taper_m: None,
    };
    assert_eq!(apply(&m, &edit, &style()).unwrap_err().key, "sandbox.error.rampRoom");
    // A two-way side road at the same angle is a junction, as before.
    let j = road(&m, &[(-20.0, -50.0), (100.0, 0.0)], props("L", 1, 1, 0));
    assert!(j.roads.iter().all(|r| !r.added_lane));
    assert_eq!(built(&j).stats.junctions, 1);
}

#[test]
fn an_off_ramp_lane_opens_where_the_user_clicked_with_the_chosen_taper() {
    let m = road(&RoadModel::default(), &[(0.0, 0.0), (420.0, 0.0)], props("G", 2, 0, 0));
    for taper in [20.0, 60.0] {
        let edit = Edit::AddRoad {
            points: vec![V2::new(150.0, 0.0), V2::new(420.0, -60.0)],
            props: props("Z", 1, 0, 0),
            snap_m: 3.0,
            start_slot: None,
            end_slot: None,
            start_align: None,
            end_align: None,
            ramp_taper_m: Some(taper),
        };
        let m = apply(&m, &edit, &style()).expect("off-ramp").model;
        let w = m.roads.iter().find(|r| r.added_lane).expect("added lane");
        assert_eq!(w.taper_m, Some(taper));
        // The lane opens at the clicked point (x = 150) over the taper, then runs on.
        let start = m.node(w.from).map_or(0.0, |n| n.at.x);
        assert!((start - (150.0 + taper)).abs() < 0.5, "taper {taper}: the full lane starts at x = {start:.1}");
        let mesh = built(&m);
        let wedge = mesh.fills.iter().find(|f| f.road == Some(w.id) && f.vertices.len() > 4).expect("opening taper");
        let from = wedge.vertices.iter().map(|v| v.x).fold(f64::MAX, f64::min);
        assert!((from - 150.0).abs() < 0.5, "taper {taper}: the lane begins at x = {from:.1}");
    }
}
