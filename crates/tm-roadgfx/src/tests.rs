use super::*;
use tm_network::{Area, Bounds, ClassSource, ClassUpgrade, Edge, Link, Node, SpeedSource};

const ORIGIN: [f64; 2] = [16.9, 52.4];
/// Class indices as in the Polish profile.
const A: u8 = 0;
const Z: u8 = 4;
const GP: u8 = 2;
pub(crate) const G: u8 = 3;
pub(crate) const L: u8 = 5;

/// The Polish profile's drawing values (classes A … D).
pub(crate) fn styles() -> Style {
    let s = |kerb, curve, taper, lanes, centre, edge| ClassStyle {
        kerb_radius_m: kerb,
        curve_radius_m: curve,
        taper_ratio: taper,
        lane_markings: lanes,
        centre_line: centre,
        edge_lines: edge,
    };
    use CentreLine::{None as No, Single};
    Style {
        classes: vec![
            s(15.0, 300.0, 37.0, true, No, true),
            s(15.0, 200.0, 31.0, true, No, true),
            s(12.0, 80.0, 16.0, true, Single, true),
            s(10.0, 50.0, 12.0, true, Single, true),
            s(8.0, 30.0, 8.0, true, Single, false),
            s(6.0, 15.0, 5.0, false, Single, false),
            s(5.0, 10.0, 3.0, false, No, false),
        ],
        lane_width_m: 3.5,
        markings: MarkingStyle {
            line_width_m: 0.12,
            lane_dash_m: 4.0,
            lane_gap_m: 8.0,
            double_spacing_m: 0.12,
            lane: 0,
            edge: 0,
            centre: 0,
            one_way_left_edge: 0,
        },
    }
}

/// A road for the test network: node ids, extra shape points (metres), and attributes.
pub(crate) struct Way {
    pub nodes: (u32, u32),
    pub via: Vec<(f64, f64)>,
    pub class: u8,
    pub layer: i8,
    pub forward: u8,
    pub backward: u8,
    pub roundabout: bool,
    pub name: Option<&'static str>,
}

pub(crate) fn way(from: u32, to: u32, class: u8) -> Way {
    Way { nodes: (from, to), via: vec![], class, layer: 0, forward: 1, backward: 1, roundabout: false, name: None }
}

/// Builds a network from node positions in metres around ORIGIN.
pub(crate) fn network(nodes: &[(f64, f64)], ways: Vec<Way>) -> Network {
    let p = Projection::new(ORIGIN);
    let to_lonlat = |(x, y): (f64, f64)| p.to_lonlat(V2::new(x, y));
    let mut net = Network {
        nodes: nodes
            .iter()
            .enumerate()
            .map(|(i, &xy)| {
                let [lon, lat] = to_lonlat(xy);
                Node { osm_id: i as i64, lon, lat }
            })
            .collect(),
        edges: vec![],
        links: vec![],
        points: vec![],
        class_keys: ["A", "S", "GP", "G", "Z", "L", "D"].map(String::from).to_vec(),
        bounds: Bounds {
            min_lon: ORIGIN[0] - 0.1,
            min_lat: ORIGIN[1] - 0.1,
            max_lon: ORIGIN[0] + 0.1,
            max_lat: ORIGIN[1] + 0.1,
        },
    };
    for (i, w) in ways.into_iter().enumerate() {
        let first_point = net.points.len() as u32;
        let mut shape = vec![nodes[w.nodes.0 as usize]];
        shape.extend(w.via);
        shape.push(nodes[w.nodes.1 as usize]);
        let length_m = shape.windows(2).map(|s| ((s[1].0 - s[0].0).hypot(s[1].1 - s[0].1)) as f32).sum();
        net.points.extend(shape.iter().map(|&xy| to_lonlat(xy)));
        let mut link = |lanes: u8, from, to| {
            (lanes > 0).then(|| {
                net.links.push(Link {
                    edge: i as u32,
                    from,
                    to,
                    lanes,
                    maxspeed_kmh: None,
                    free_flow_speed_kmh: 50.0,
                    speed_source: SpeedSource::ClassDefault,
                    capacity_pcu_h: 1000.0,
                    length_m,
                });
                net.links.len() as u32 - 1
            })
        };
        let forward = link(w.forward, w.nodes.0, w.nodes.1);
        let backward = link(w.backward, w.nodes.1, w.nodes.0);
        net.edges.push(Edge {
            from: w.nodes.0,
            to: w.nodes.1,
            first_point,
            point_count: shape.len() as u32,
            class: w.class,
            class_source: ClassSource::OsmType,
            upgrade: ClassUpgrade::None,
            ramp: false,
            roundabout: w.roundabout,
            layer: w.layer,
            area: Area::Urban,
            length_m,
            osm_way: i as i64,
            name: w.name.map(String::from),
            road_ref: None,
            forward,
            backward,
        });
    }
    net
}

/// Is `p` on a road surface grown outward by `grow` metres (0 = the surface itself)?
fn covered_grown(mesh: &RoadMesh, p: V2, grow: f64) -> bool {
    let inside = |a: V2, b: V2, c: V2| {
        let (d1, d2, d3) = ((b - a).cross(p - a), (c - b).cross(p - b), (a - c).cross(p - c));
        let has_neg = d1 < -1e-9 || d2 < -1e-9 || d3 < -1e-9;
        let has_pos = d1 > 1e-9 || d2 > 1e-9 || d3 > 1e-9;
        !(has_neg && has_pos)
    };
    mesh.fills.iter().any(|f| {
        let v = |i: u32| f.vertices[i as usize] + f.outward[i as usize] * grow;
        f.triangles.iter().any(|t| inside(v(t[0]), v(t[1]), v(t[2])))
    })
}

fn covered(mesh: &RoadMesh, p: V2) -> bool {
    covered_grown(mesh, p, 0.0)
}

/// The kerb outline shows at `p`: inside the grown surfaces (drawn first, in the kerb colour) but
/// not covered by any surface drawn on top.
fn outline_at(mesh: &RoadMesh, p: V2) -> bool {
    covered_grown(mesh, p, 0.5) && !covered(mesh, p)
}

fn junction(mesh: &RoadMesh) -> &Fill {
    mesh.fills.iter().find(|f| f.kind == FillKind::Junction).expect("a junction shape")
}

#[test]
fn a_road_split_into_several_ways_is_one_continuous_stroke() {
    let nodes = [(0.0, 0.0), (100.0, 0.0), (200.0, 0.0), (300.0, 0.0)];
    let mesh = build(&network(&nodes, vec![way(0, 1, G), way(1, 2, G), way(2, 3, G)]), &styles());
    assert_eq!(mesh.stats.strokes, 1);
    assert_eq!(mesh.stats.junctions, 0);
    // One surface piece per edge (for picking), each sharing its end points with the next.
    let roads: Vec<&Fill> = mesh.fills.iter().filter(|f| f.kind == FillKind::Road).collect();
    assert_eq!(roads.len(), 3);
    for pair in roads.windows(2) {
        let (a, b) = (&pair[0].vertices, &pair[1].vertices);
        let shared = a[a.len() - 2..].iter().zip(&b[..2]).all(|(p, q)| (*p - *q).len() < 1e-9);
        assert!(shared, "pieces must join exactly");
    }
    // Butt ends: nothing beyond the end nodes.
    assert!(mesh.fills.iter().flat_map(|f| &f.vertices).all(|v| v.x >= -1e-6 && v.x <= 300.0 + 1e-6));
    // Outline along both sides and across the dead ends, but not where the pieces meet.
    let hw = 3.5;
    for x in [50.0, 100.0, 150.0, 200.0, 250.0] {
        assert!(outline_at(&mesh, V2::new(x, hw + 0.25)) && outline_at(&mesh, V2::new(x, -hw - 0.25)));
        assert!(!outline_at(&mesh, V2::new(x, 0.0)) && !outline_at(&mesh, V2::new(x, hw - 0.1)));
    }
    assert!(outline_at(&mesh, V2::new(-0.25, 0.0)) && outline_at(&mesh, V2::new(300.25, 0.0)));
}

#[test]
fn a_crossroads_is_one_shape_with_rounded_corners_and_no_outline_inside() {
    let nodes = [(0.0, 0.0), (100.0, 0.0), (0.0, 100.0), (-100.0, 0.0), (0.0, -100.0)];
    let mesh = build(&network(&nodes, (1..5).map(|n| way(0, n, L)).collect()), &styles());
    assert_eq!(mesh.stats.junctions, 1);
    let hw = 3.5; // 2 lanes × 3.5 m (every lane is drawn equally wide)
    // The whole crossing is surface, so no outline shows inside it.
    for x in [-2.7, -1.0, 0.0, 1.0, 2.7] {
        for y in [-2.7, -1.0, 0.0, 1.0, 2.7] {
            assert!(covered(&mesh, V2::new(x, y)), "hole at {x}, {y}");
        }
    }
    for d in [5.0, 10.0, 30.0, 80.0] {
        for p in [V2::new(d, 0.0), V2::new(-d, hw - 0.1), V2::new(hw - 0.1, d), V2::new(0.0, -d)] {
            assert!(!outline_at(&mesh, p), "outline inside the road at {p:?}");
        }
    }
    // Rounded kerb corners (kerb radius 6 m): the corner is surface, the area behind the curve is not.
    assert!(covered(&mesh, V2::new(4.0, 4.0)), "rounded corner is filled");
    assert!(!covered(&mesh, V2::new(6.0, 6.0)), "the curve does not reach the corner of the block");
    // The outline follows the curve (its middle is at (5, 5)).
    let on_curve = V2::new(5.15, 5.15);
    assert!(outline_at(&mesh, on_curve), "kerb outline along the curve at {on_curve:?}");
    // The curves turn gradually.
    let ring = &junction(&mesh).vertices[1..];
    let n = ring.len();
    for k in 0..n {
        let (a, b, c) = (ring[(k + n - 1) % n], ring[k], ring[(k + 1) % n]);
        if b.x.abs() > hw + 0.01 && b.y.abs() > hw + 0.01 {
            let turn = (b - a).norm().dot((c - b).norm()).clamp(-1.0, 1.0).acos();
            assert!(turn < 25f64.to_radians(), "sharp kerb corner {}° at {b:?}", turn.to_degrees());
        }
    }
}

#[test]
fn a_t_junction_rounds_only_the_corners_on_the_side_road() {
    let nodes = [(0.0, 0.0), (100.0, 0.0), (-100.0, 0.0), (0.0, -100.0)];
    let mesh = build(&network(&nodes, vec![way(0, 1, G), way(2, 0, G), way(0, 3, L)]), &styles());
    assert_eq!(mesh.stats.junctions, 1);
    // The far side of the main road stays one straight kerb (y = +3.5).
    assert!(junction(&mesh).vertices.iter().all(|v| v.y <= 3.5 + 1e-6));
    for x in [-20.0, -5.0, 0.0, 5.0, 20.0] {
        assert!(outline_at(&mesh, V2::new(x, 3.75)), "far kerb at x = {x}");
    }
    // Rounded corners on the side road's side, nothing inside the main road.
    assert!(covered(&mesh, V2::new(3.7, -3.7)) && covered(&mesh, V2::new(-3.7, -3.7)));
    for x in [-20.0, -5.0, 0.0, 5.0, 20.0] {
        assert!(!outline_at(&mesh, V2::new(x, -3.4)), "outline inside the main road at x = {x}");
    }
}

#[test]
fn lane_changes_taper_smoothly() {
    let nodes = [(0.0, 0.0), (200.0, 0.0), (400.0, 0.0)];
    let mut wide = way(1, 2, G);
    (wide.forward, wide.backward) = (2, 2);
    let mesh = build(&network(&nodes, vec![way(0, 1, G), wide]), &styles());
    // Width at each cross-section of the surfaces (straight road: left/right vertex pairs).
    let mut widths: Vec<(f64, f64)> =
        mesh.fills.iter().flat_map(|f| f.vertices.chunks(2).map(|p| (p[0].x, (p[0] - p[1]).len()))).collect();
    widths.sort_by(|a, b| a.0.total_cmp(&b.0));
    assert!((widths[0].1 - 7.0).abs() < 1e-6 && (widths.last().unwrap().1 - 14.0).abs() < 1e-6);
    // Taper from the design ratio: 7 m of width change × 12 (class G) = 84 m.
    let taper = 84.0;
    for w in widths.windows(2) {
        assert!(w[1].1 >= w[0].1 - 1e-9, "never narrows");
        let dx = w[1].0 - w[0].0;
        if dx > 1e-6 {
            // Smoothstep: steepest slope 1.5 × the average.
            assert!((w[1].1 - w[0].1) / dx <= 1.5 * 7.0 / taper + 1e-6, "jump at x = {}", w[0].0);
        }
    }
    // The taper is centred on the change.
    assert!(widths.iter().any(|&(x, w)| (x - 200.0).abs() < 1e-6 && (w - 10.5).abs() < 1e-6));
    assert!(widths.iter().filter(|&&(x, _)| x < 200.0 - taper / 2.0 - 1.0).all(|&(_, w)| (w - 7.0).abs() < 1e-6));
    assert!(widths.iter().filter(|&&(x, _)| x > 200.0 + taper / 2.0 + 1.0).all(|&(_, w)| (w - 14.0).abs() < 1e-6));
    // No outline where the two pieces meet.
    assert!(!outline_at(&mesh, V2::new(200.0, 0.0)));
}

#[test]
fn wiggly_centrelines_become_smooth_curves_in_the_same_place() {
    // A 90° bend drawn with OSM-like noise.
    let mut via = Vec::new();
    for i in 1..20 {
        let noise = if i % 2 == 0 { 0.4 } else { -0.4 };
        via.push((f64::from(i) * 10.0, noise));
    }
    via.push((200.0, 0.0));
    for i in 1..20 {
        via.push((200.0 + if i % 2 == 0 { 0.4 } else { -0.4 }, f64::from(i) * 10.0));
    }
    let nodes = [(0.0, 0.0), (200.0, 200.0)];
    let mesh = build(&network(&nodes, vec![Way { via, ..way(0, 1, G) }]), &styles());
    // The drawn centreline: midpoints of the surface's cross-sections.
    let line: Vec<V2> = mesh.fills[0].vertices.chunks(2).map(|p| p[0].lerp(p[1], 0.5)).collect();
    for w in line.windows(3) {
        let turn = (w[1] - w[0]).norm().dot((w[2] - w[1]).norm()).clamp(-1.0, 1.0).acos();
        assert!(turn < 12f64.to_radians(), "jagged: {}° at {:?} in {:?}", turn.to_degrees(), w[1], line);
    }
    // Still on the road: within the bend's rounding of the original corner, and on it elsewhere.
    for p in &line {
        let off = p.y.abs().min((p.x - 200.0).abs());
        assert!(off < 15.0, "{p:?}");
        if p.x < 140.0 || p.y > 60.0 {
            assert!(off < 1.0, "moved away from the road: {p:?}");
        }
    }
}

#[test]
fn bridges_are_drawn_on_their_own_level_above_the_road_below() {
    let nodes = [(-100.0, 0.0), (100.0, 0.0), (0.0, -100.0), (0.0, 100.0)];
    let bridge = Way { layer: 1, ..way(2, 3, GP) };
    let mesh = build(&network(&nodes, vec![way(0, 1, L), bridge]), &styles());
    assert_eq!(mesh.stats.junctions, 0, "roads on different levels never join");
    let bytes = mesh.to_bytes();
    assert_eq!(u32::from_le_bytes(bytes[4..8].try_into().unwrap()), 2, "two levels");
    let first_level = i32::from_le_bytes(bytes[24..28].try_into().unwrap());
    assert_eq!(first_level, 0, "the lower level is drawn first");
    assert!(mesh.fills.iter().any(|f| f.level == 1));
}

#[test]
fn where_a_bridge_starts_the_road_flows_on_without_a_seam() {
    let nodes = [(0.0, 0.0), (100.0, 0.0), (200.0, 0.0)];
    let mesh = build(&network(&nodes, vec![way(0, 1, G), Way { layer: 1, ..way(1, 2, G) }]), &styles());
    assert_eq!(mesh.stats.strokes, 1, "one continuous road");
    let ground = mesh.fills.iter().find(|f| f.level == 0).unwrap();
    let bridge = mesh.fills.iter().find(|f| f.level == 1).unwrap();
    // Neither piece has an outline across the place where they meet: same end points, no
    // outward push along the road there.
    assert!(bridge.outward[0].x.abs() < 1e-9 && bridge.outward[1].x.abs() < 1e-9);
    let n = ground.outward.len();
    assert!(ground.outward[n - 1].x.abs() < 1e-9 && ground.outward[n - 2].x.abs() < 1e-9);
    assert!((bridge.vertices[0] - ground.vertices[n - 2]).len() < 1e-9);
    // The bridge rises from where it leaves the ground road: lift 0 there, 1 after LIFT_M.
    assert_eq!((bridge.lift[0], ground.lift[n - 1]), (0.0, 0.0));
    assert!((bridge.lift[bridge.lift.len() - 1] - 1.0).abs() < 1e-6, "{:?}", bridge.lift);
    assert!(bridge.lift.windows(2).all(|w| w[1] >= w[0]));
}

#[test]
fn a_junction_where_a_bridge_lands_is_on_the_lower_level() {
    // A bridge (level 1) ends at a junction with two ground roads.
    let nodes = [(0.0, 0.0), (-100.0, 0.0), (100.0, 0.0), (0.0, -100.0)];
    let ways = vec![Way { layer: 1, ..way(1, 0, G) }, way(0, 2, G), way(0, 3, L)];
    let mesh = build(&network(&nodes, ways), &styles());
    assert_eq!(junction(&mesh).level, 0);
}

#[test]
fn where_two_dual_carriageways_cross_there_is_one_junction_without_islands() {
    // Two roads, each with two one-way carriageways 16 m apart.
    let nodes = [
        (-8.0, -8.0),
        (8.0, -8.0),
        (8.0, 8.0),
        (-8.0, 8.0),
        (-150.0, -8.0),
        (150.0, -8.0),
        (150.0, 8.0),
        (-150.0, 8.0),
        (-8.0, -150.0),
        (8.0, -150.0),
        (8.0, 150.0),
        (-8.0, 150.0),
    ];
    let one_way = |from, to| Way { forward: 2, backward: 0, ..way(from, to, GP) };
    let ways = vec![
        // South carriageway eastbound, north carriageway westbound.
        one_way(4, 0),
        one_way(0, 1),
        one_way(1, 5),
        one_way(6, 2),
        one_way(2, 3),
        one_way(3, 7),
        // West carriageway southbound, east carriageway northbound.
        one_way(11, 3),
        one_way(3, 0),
        one_way(0, 8),
        one_way(9, 1),
        one_way(1, 2),
        one_way(2, 10),
    ];
    let mesh = build(&network(&nodes, ways), &styles());
    assert_eq!((mesh.stats.junctions, mesh.stats.filled_faces), (4, 1));
    // The whole crossing is one surface: no holes and no outline inside it.
    for x in [-11.0, -5.0, 0.0, 5.0, 11.0] {
        for y in [-11.0, -5.0, 0.0, 5.0, 11.0] {
            assert!(covered(&mesh, V2::new(x, y)), "hole at {x}, {y}");
        }
    }
    // The medians start beyond the junction, with their own kerbs.
    assert!(outline_at(&mesh, V2::new(60.0, 4.25)) && !covered(&mesh, V2::new(60.0, 0.0)));
}

#[test]
fn a_merging_ramp_blends_into_the_motorway_without_gaps() {
    // Motorway eastbound (2 lanes), a one-lane ramp joining from the south-west at about 8°.
    let ramp_start = (-200.0, -200.0 * 8f64.to_radians().tan());
    let nodes = [(-300.0, 0.0), (0.0, 0.0), (300.0, 0.0), ramp_start];
    let main = |from, to| Way { forward: 2, backward: 0, ..way(from, to, A) };
    let ramp = Way { forward: 1, backward: 0, ..way(3, 1, A) };
    let mesh = build(&network(&nodes, vec![main(0, 1), main(1, 2), ramp]), &styles());
    assert_eq!(mesh.stats.junctions, 1);
    // Every point of the motorway surface near the merge is covered, with no outline inside.
    for i in 0..=80 {
        let x = -60.0 + f64::from(i) * 1.5;
        for y in [-3.4, -2.0, 0.0, 2.0, 3.4] {
            assert!(covered(&mesh, V2::new(x, y)), "gap in the motorway at {x}, {y}");
            if y.abs() < 3.0 {
                assert!(!outline_at(&mesh, V2::new(x, y)), "outline in the motorway at {x}, {y}");
            }
        }
    }
    // And the ramp surface right up to the motorway.
    let dir = (V2::new(0.0, 0.0) - V2::new(ramp_start.0, ramp_start.1)).norm();
    for i in 0..60 {
        let c = V2::new(ramp_start.0, ramp_start.1) + dir * (140.0 + f64::from(i));
        for side in [-1.7, 0.0, 1.7] {
            assert!(covered(&mesh, c + dir.left() * side), "gap in the ramp at {c:?}");
        }
    }
}

#[test]
fn byte_layout() {
    let nodes = [(0.0, 0.0), (100.0, 0.0), (0.0, 100.0), (-100.0, 0.0)];
    let mesh = build(&network(&nodes, (1..4).map(|n| way(0, n, L)).collect()), &styles());
    let b = mesh.to_bytes();
    let u32_at = |i: usize| u32::from_le_bytes(b[i..i + 4].try_into().unwrap());
    assert_eq!(u32_at(0), MESH_MAGIC);
    assert_eq!(u32_at(4), 1);
    assert_eq!(f64::from_le_bytes(b[8..16].try_into().unwrap()), ORIGIN[0]);
    assert_eq!(f64::from_le_bytes(b[16..24].try_into().unwrap()), ORIGIN[1]);
    let (fills, vertices, indices) = (u32_at(28) as usize, u32_at(32) as usize, u32_at(36) as usize);
    let (mark_vertices, mark_indices) = (u32_at(40) as usize, u32_at(44) as usize);
    assert_eq!((fills, vertices), (mesh.fills.len(), mesh.stats.vertices));
    assert_eq!(indices, 3 * mesh.stats.triangles);
    assert_eq!(mark_vertices, mesh.stats.marking_vertices);
    assert!(mark_vertices > 0, "class L has a centre line");
    let header = 48;
    let fill_bytes = vertices * 16
        + (fills + 1) * 4
        + indices * 4
        + fills * 4
        + (2 * fills).div_ceil(4) * 4
        + vertices.div_ceil(4) * 4;
    let mark_bytes = mark_vertices * 12 + mark_vertices.div_ceil(4) * 4 + mark_indices * 4;
    assert_eq!(b.len(), header + fill_bytes + mark_bytes);
    // Outward vectors as i16 × 8192.
    let outward0 = i16::from_le_bytes(b[header + vertices * 8..header + 2 + vertices * 8].try_into().unwrap());
    assert_eq!(outward0, (mesh.fills[0].outward[0].x * OUTWARD_SCALE).round() as i16);
    // Triangle indices stay within the level's vertices, also for the markings.
    let index_start = header + vertices * 16 + (fills + 1) * 4;
    assert!((0..indices).all(|i| (u32_at(index_start + 4 * i) as usize) < vertices));
    let mark_index_start = header + fill_bytes + mark_vertices * 12 + mark_vertices.div_ceil(4) * 4;
    assert!((0..mark_indices).all(|i| (u32_at(mark_index_start + 4 * i) as usize) < mark_vertices));
}

#[test]
fn a_road_bending_right_after_a_junction_and_a_very_short_way_give_no_spike() {
    // Main road east–west; the side road leaves south and bends sharply east after 6 m, and a
    // 3 m connecting way joins the main road a little further on.
    let nodes = [(0.0, 0.0), (120.0, 0.0), (-120.0, 0.0), (60.0, -30.0), (20.0, 0.0), (20.0, -3.0), (20.0, -60.0)];
    let side = Way { via: vec![(0.0, -6.0), (4.0, -10.0), (30.0, -16.0)], ..way(0, 3, L) };
    let ways = vec![way(2, 0, G), way(0, 4, G), way(4, 1, G), side, way(4, 5, L), way(5, 6, L)];
    let mesh = build(&network(&nodes, ways), &styles());
    assert!(mesh.junction_issues.is_empty(), "{:?}", mesh.junction_issues);
    assert_eq!(mesh.stats.junction_fallbacks, 0);
    // Every point of every junction shape is on or right next to a road surface.
    for f in mesh.fills.iter().filter(|f| f.kind == FillKind::Junction) {
        for &v in &f.vertices {
            let near = mesh.fills.iter().filter(|r| r.kind == FillKind::Road).any(|r| {
                let grow = |i: u32| r.vertices[i as usize] + r.outward[i as usize] * 7.0;
                r.triangles.iter().any(|t| {
                    let (a, b, c) = (grow(t[0]), grow(t[1]), grow(t[2]));
                    let d = [(b - a).cross(v - a), (c - b).cross(v - b), (a - c).cross(v - c)];
                    !(d.iter().any(|&x| x < -1e-9) && d.iter().any(|&x| x > 1e-9))
                })
            });
            assert!(near, "junction point {v:?} sticks out beyond the roads");
        }
    }
}

/// Drawn centreline points of all road surfaces (midpoints of the cross-sections).
fn centreline(mesh: &RoadMesh) -> Vec<V2> {
    mesh.fills
        .iter()
        .filter(|f| f.kind == FillKind::Road)
        .flat_map(|f| f.vertices.chunks(2).map(|p| p[0].lerp(p[1], 0.5)))
        .collect()
}

#[test]
fn roads_continue_through_junctions_as_one_spine() {
    // Two straight roads crossing, each split at the crossing, plus a side street off one of them.
    let nodes = [(0.0, 0.0), (-200.0, 0.0), (200.0, 0.0), (0.0, -200.0), (0.0, 200.0), (100.0, 0.0), (100.0, 80.0)];
    let ways = vec![way(1, 0, G), way(0, 5, G), way(5, 2, G), way(3, 0, L), way(0, 4, L), way(5, 6, L)];
    let mesh = build(&network(&nodes, ways), &styles());
    // Main road (3 edges) one stroke, the crossing road one stroke, the side street one stroke.
    assert_eq!(mesh.stats.strokes, 3);
    assert_eq!(mesh.stats.junctions, 2);
    assert!(mesh.junction_issues.is_empty(), "{:?}", mesh.junction_issues);
}

#[test]
fn a_short_piece_with_more_lanes_does_not_bulge() {
    // Tadeusza Kosciuszki (way 291653792): one-way, 3 lanes, then 45 m with 5 lanes, then 3 lanes;
    // a side street joins where the 5-lane piece starts.
    let nodes = [(-200.0, 0.0), (0.0, 0.0), (45.0, 0.0), (250.0, 0.0), (0.0, 60.0)];
    let lanes = |from, to, n| Way { forward: n, backward: 0, ..way(from, to, G) };
    let ways = vec![lanes(0, 1, 3), lanes(1, 2, 5), lanes(2, 3, 3), way(1, 4, L)];
    let mesh = build(&network(&nodes, ways), &styles());
    let half = 1.5 * 3.5;
    for f in mesh.fills.iter().filter(|f| f.kind == FillKind::Road && f.vertices.iter().all(|v| v.y.abs() < 20.0)) {
        for v in &f.vertices {
            assert!((v.y.abs() - half).abs() < 1e-6, "the road bulges at {v:?}");
        }
    }
}

#[test]
fn the_drawn_line_never_strays_from_the_osm_line() {
    // A long winding road with OSM-like noise: a sine curve sampled every 6 m with jitter.
    let original: Vec<(f64, f64)> = (0..=200)
        .map(|i| {
            let x = f64::from(i) * 6.0;
            let jitter = [0.0, 0.6, -0.4, 0.2, -0.6][i as usize % 5];
            (x, 40.0 * (x / 150.0).sin() + jitter)
        })
        .collect();
    let nodes = [original[0], original[original.len() - 1]];
    let via = original[1..original.len() - 1].to_vec();
    let mesh = build(&network(&nodes, vec![Way { via, ..way(0, 1, Z) }]), &styles());
    assert!(mesh.stats.max_offset_m <= MAX_OFFSET_M + 1e-9);
    let dist = |p: V2, line: &[V2]| {
        line.windows(2)
            .map(|w| {
                let (a, b) = (w[0], w[1]);
                let f = ((p - a).dot(b - a) / (b - a).dot(b - a)).clamp(0.0, 1.0);
                (p - a.lerp(b, f)).len()
            })
            .fold(f64::INFINITY, f64::min)
    };
    let osm: Vec<V2> = original.iter().map(|&(x, y)| V2::new(x, y)).collect();
    let drawn = centreline(&mesh);
    for &p in &drawn {
        assert!(dist(p, &osm) <= MAX_OFFSET_M + 1e-6, "drawn point {p:?} strays from the OSM line");
    }
    for &p in &osm {
        assert!(dist(p, &drawn) <= MAX_OFFSET_M + 1e-6, "OSM point {p:?} is far from the drawn line");
    }
    // And it is smooth: no kinks above 12 degrees.
    for w in drawn.windows(3) {
        let turn = (w[1] - w[0]).norm().dot((w[2] - w[1]).norm()).clamp(-1.0, 1.0).acos();
        assert!(turn < 12f64.to_radians(), "kink of {} degrees at {:?}", turn.to_degrees(), w[1]);
    }
}

#[test]
fn a_roundabout_becomes_a_true_circle_with_its_legs_joined() {
    // A slightly irregular ring of radius ~20 m with four one-way pieces and four approach roads.
    let r = 20.0;
    let ring_pt = |deg: f64, wobble: f64| {
        let a = deg.to_radians();
        ((r + wobble) * a.cos(), (r + wobble) * a.sin())
    };
    let nodes = [
        ring_pt(0.0, 0.3),
        ring_pt(90.0, -0.3),
        ring_pt(180.0, 0.2),
        ring_pt(270.0, -0.2),
        (150.0, 0.0),
        (0.0, 150.0),
        (-150.0, 0.0),
        (0.0, -150.0),
    ];
    let piece = |from: u32, to: u32, a0: f64| Way {
        via: (1..6).map(|k| ring_pt(a0 + 15.0 * f64::from(k), if k % 2 == 0 { 0.4 } else { -0.4 })).collect(),
        forward: 1,
        backward: 0,
        roundabout: true,
        ..way(from, to, Z)
    };
    let ways = vec![
        piece(0, 1, 0.0),
        piece(1, 2, 90.0),
        piece(2, 3, 180.0),
        piece(3, 0, 270.0),
        way(4, 0, G),
        way(5, 1, Z),
        way(6, 2, G),
        way(7, 3, Z),
    ];
    let mesh = build(&network(&nodes, ways), &styles());
    assert_eq!((mesh.stats.ring_circles, mesh.stats.ring_ellipses), (1, 0));
    let ring = mesh.rings[0];
    assert!((ring.a - r).abs() < 0.5 && ring.centre.len() < 0.5, "{ring:?}");
    assert!(mesh.junction_issues.is_empty(), "{:?}", mesh.junction_issues);
    // The ring surface is a clean band around the fitted circle (one lane: 1.75 m either side).
    let ring_fills =
        mesh.fills.iter().filter(|f| f.kind == FillKind::Road && f.vertices.iter().all(|v| (v.len() - r).abs() < 3.0));
    for f in ring_fills {
        for v in &f.vertices {
            assert!(((*v - ring.centre).len() - ring.a).abs() < 1.75 + 0.05, "ring vertex {v:?} off the band");
        }
    }
    // The approach roads reach the ring: covered right next to it.
    assert!(covered(&mesh, V2::new(ring.centre.x + ring.a + 2.0, ring.centre.y)));
}

#[test]
fn markings_follow_the_profile_rules_and_stop_at_junctions() {
    // A two-way G road with 2 + 2 lanes crossed by a local street at x = 0.
    let nodes = [(-300.0, 0.0), (0.0, 0.0), (300.0, 0.0), (0.0, -100.0), (0.0, 100.0)];
    let main = |from, to| Way { forward: 2, backward: 2, ..way(from, to, G) };
    let ways = vec![main(0, 1), main(1, 2), way(3, 1, L), way(1, 4, L)];
    let mut style = styles();
    style.markings.centre = 1; // yellow centre lines, as in the USA
    let mesh = build(&network(&nodes, ways), &style);
    let on_main: Vec<&Marking> =
        mesh.markings.iter().filter(|m| m.vertices.iter().all(|v| v.y.abs() < 8.0 && v.x.abs() > 5.0)).collect();
    let ys = |m: &Marking| m.vertices.iter().map(|v| v.y).sum::<f64>() / m.vertices.len() as f64;
    // Double centre line (both directions have two lanes), yellow; lane lines and edge lines white.
    let centre: Vec<&&Marking> = on_main.iter().filter(|m| ys(m).abs() < 0.5).collect();
    assert!(!centre.is_empty() && centre.iter().all(|m| m.color == 1));
    assert!(centre.iter().any(|m| ys(m) > 0.05) && centre.iter().any(|m| ys(m) < -0.05), "two centre lines");
    let lanes: Vec<&&Marking> = on_main.iter().filter(|m| (ys(m).abs() - 3.5).abs() < 0.2).collect();
    assert!(lanes.len() > 20 && lanes.iter().all(|m| m.color == 0), "dashed lane lines");
    // Dashes are 4 m long.
    for m in &lanes {
        let len = (m.vertices[m.vertices.len() - 1] - m.vertices[0]).len();
        assert!(len <= 4.0 + 0.2, "dash of {len} m");
    }
    let edges: Vec<&&Marking> = on_main.iter().filter(|m| (ys(m).abs() - (7.0 - 0.3)).abs() < 0.2).collect();
    assert!(edges.len() >= 4 && edges.iter().all(|m| m.color == 0), "edge lines on both sides of both halves");
    // Nothing inside the junction.
    for m in &mesh.markings {
        for v in &m.vertices {
            assert!(!(v.x.abs() < 3.5 && v.y.abs() < 7.0), "marking inside the junction at {v:?}");
        }
    }
    // The local street has a single solid centre line and no edge lines.
    let local: Vec<&Marking> = mesh.markings.iter().filter(|m| m.vertices.iter().all(|v| v.y.abs() > 12.0)).collect();
    assert!(!local.is_empty() && local.iter().all(|m| m.vertices.iter().all(|v| v.x.abs() < 0.2)));
}

#[test]
fn two_tapers_meeting_at_one_spot_leave_no_spike() {
    // Swiety Marcin: 2 lanes, 3 lanes, then 4 lanes, each change tapered; the first taper ends
    // where the second begins.
    let nodes = [(-100.0, 0.0), (0.0, 0.0), (42.0, 0.0), (200.0, 0.0)];
    let lanes = |from, to, n| Way { forward: n, backward: 0, ..way(from, to, G) };
    let mesh = build(&network(&nodes, vec![lanes(0, 1, 2), lanes(1, 2, 3), lanes(2, 3, 4)]), &styles());
    for f in &mesh.fills {
        for pair in f.vertices.chunks(2) {
            let w = (pair[0] - pair[1]).len();
            assert!((7.0 - 1e-6..=14.0 + 1e-6).contains(&w), "width {w} at {:?}", pair[0]);
        }
    }
    // The drawn line never steps back or doubles a point.
    let line = centreline(&mesh);
    for w in line.windows(2) {
        assert!(w[1].x >= w[0].x - 1e-9 && (w[1] - w[0]).len() > 1e-3 || (w[1] - w[0]).len() < 1e-12);
    }
}

#[test]
fn the_geometry_checks_pass_on_every_test_network() {
    let one_way = |from, to, lanes, class| Way { forward: lanes, backward: 0, ..way(from, to, class) };
    let r = 20.0;
    let ring_pt = |deg: f64| {
        let a = f64::to_radians(deg);
        (r * a.cos(), r * a.sin())
    };
    let ring = |from: u32, to: u32, a0: f64| Way {
        via: (1..6).map(|k| ring_pt(a0 + 15.0 * f64::from(k))).collect(),
        forward: 1,
        backward: 0,
        roundabout: true,
        ..way(from, to, Z)
    };
    type Case = (&'static str, Vec<(f64, f64)>, Vec<Way>);
    let cases: Vec<Case> = vec![
        (
            "crossroads",
            vec![(0.0, 0.0), (100.0, 0.0), (0.0, 100.0), (-100.0, 0.0), (0.0, -100.0)],
            (1..5).map(|n| way(0, n, L)).collect(),
        ),
        (
            "T-junction",
            vec![(0.0, 0.0), (100.0, 0.0), (-100.0, 0.0), (0.0, -100.0)],
            vec![way(0, 1, G), way(2, 0, G), way(0, 3, L)],
        ),
        (
            "spines with a side street",
            vec![(0.0, 0.0), (-200.0, 0.0), (200.0, 0.0), (0.0, -200.0), (0.0, 200.0), (100.0, 0.0), (100.0, 80.0)],
            vec![way(1, 0, G), way(0, 5, G), way(5, 2, G), way(3, 0, L), way(0, 4, L), way(5, 6, L)],
        ),
        (
            "Koscuszki",
            vec![(-200.0, 0.0), (0.0, 0.0), (45.0, 0.0), (250.0, 0.0), (0.0, 60.0)],
            vec![one_way(0, 1, 3, G), one_way(1, 2, 5, G), one_way(2, 3, 3, G), way(1, 4, L)],
        ),
        (
            "turn lanes before a junction",
            vec![(-300.0, 0.0), (-60.0, 0.0), (0.0, 0.0), (300.0, 0.0), (0.0, 100.0), (0.0, -100.0)],
            vec![one_way(0, 1, 2, G), one_way(1, 2, 4, G), one_way(2, 3, 2, G), way(2, 4, L), way(5, 2, L)],
        ),
        (
            "merging ramp",
            vec![(-300.0, 0.0), (0.0, 0.0), (300.0, 0.0), (-200.0, -28.1)],
            vec![one_way(0, 1, 2, A), one_way(1, 2, 2, A), one_way(3, 1, 1, A)],
        ),
        (
            "roundabout",
            vec![
                ring_pt(0.0),
                ring_pt(90.0),
                ring_pt(180.0),
                ring_pt(270.0),
                (150.0, 0.0),
                (0.0, 150.0),
                (-150.0, 0.0),
                (0.0, -150.0),
            ],
            vec![
                ring(0, 1, 0.0),
                ring(1, 2, 90.0),
                ring(2, 3, 180.0),
                ring(3, 0, 270.0),
                way(4, 0, G),
                way(5, 1, Z),
                way(6, 2, G),
                way(7, 3, Z),
            ],
        ),
        (
            "bridge landing at a junction",
            vec![(0.0, 0.0), (-100.0, 0.0), (100.0, 0.0), (0.0, -100.0)],
            vec![Way { layer: 1, ..way(1, 0, G) }, way(0, 2, G), way(0, 3, L)],
        ),
    ];
    for (name, nodes, ways) in cases {
        let mesh = build_checked(&network(&nodes, ways), &styles());
        let report = mesh.report.expect("checked");
        assert!(report.samples > 0, "{name}: nothing tested");
        assert!(report.is_clean(), "{name}: {report:?}");
    }
}

#[test]
fn the_turn_lanes_before_a_junction_stay_and_a_lone_wide_piece_goes() {
    let one_way = |from, to, lanes| Way { forward: lanes, backward: 0, ..way(from, to, G) };
    // 2 lanes, then 60 m with 4 lanes ending at a junction, then 2 lanes.
    let nodes = [(-300.0, 0.0), (-60.0, 0.0), (0.0, 0.0), (300.0, 0.0), (0.0, 100.0), (0.0, -100.0)];
    let ways = vec![one_way(0, 1, 2), one_way(1, 2, 4), one_way(2, 3, 2), way(2, 4, L), way(5, 2, L)];
    let mesh = build(&network(&nodes, ways), &styles());
    // Widths of the cross-sections between x0 and x1 on the main road.
    let widths = |x0: f64, x1: f64| -> Vec<f64> {
        mesh.fills
            .iter()
            .filter(|f| f.kind == FillKind::Road)
            .flat_map(|f| f.vertices.chunks(2))
            // Cross-sections of the east–west main road (north–south across it).
            .filter(|p| p[0].x >= x0 && p[0].x <= x1 && (p[0] - p[1]).y.abs() > (p[0] - p[1]).x.abs())
            .map(|p| (p[0] - p[1]).len())
            .collect()
    };
    let near_junction = widths(-30.5, 0.1);
    assert!(!near_junction.is_empty() && near_junction.iter().all(|w| (w - 14.0).abs() < 0.01), "{near_junction:?}");
    assert!(widths(-300.0, -150.0).iter().all(|w| (w - 7.0).abs() < 0.01));
    // The same 4-lane piece with no junction at its end is flattened.
    let nodes = [(-300.0, 0.0), (-60.0, 0.0), (0.0, 0.0), (300.0, 0.0)];
    let mesh = build(&network(&nodes, vec![one_way(0, 1, 2), one_way(1, 2, 4), one_way(2, 3, 2)]), &styles());
    assert!(mesh.fills.iter().flat_map(|f| f.vertices.chunks(2)).all(|p| ((p[0] - p[1]).len() - 7.0).abs() < 0.01));
}

#[test]
fn a_tiny_stub_past_a_junction_is_left_out() {
    // A crossroads where one OSM way overshoots the junction by 1.5 m.
    let nodes = [(0.0, 0.0), (100.0, 0.0), (-100.0, 0.0), (0.0, 100.0), (0.0, -1.5)];
    let mesh = build(&network(&nodes, vec![way(1, 0, G), way(0, 2, G), way(3, 0, L), way(0, 4, L)]), &styles());
    assert_eq!(mesh.stats.stubs_removed, 1);
    // A real dead end of 30 m stays.
    let nodes = [(0.0, 0.0), (100.0, 0.0), (-100.0, 0.0), (0.0, 100.0), (0.0, -30.0)];
    let mesh = build(&network(&nodes, vec![way(1, 0, G), way(0, 2, G), way(3, 0, L), way(0, 4, L)]), &styles());
    assert_eq!(mesh.stats.stubs_removed, 0);
}

#[test]
fn a_side_road_meets_the_main_road_exactly_on_its_drawn_line() {
    // The main road wiggles (simplified away), the side road joins at a node on the wiggle.
    let nodes = [(-200.0, 0.0), (0.0, 1.2), (200.0, 0.0), (0.0, 120.0)];
    let main_a = Way { via: vec![(-100.0, -0.6), (-50.0, 0.7)], ..way(0, 1, G) };
    let main_b = Way { via: vec![(50.0, -0.8), (100.0, 0.6)], ..way(1, 2, G) };
    let mesh = build_checked(&network(&nodes, vec![main_a, main_b, way(1, 3, L)]), &styles());
    let report = mesh.report.clone().unwrap();
    assert!(report.is_clean(), "{report:?}");
    let side_end = mesh
        .fills
        .iter()
        .filter(|f| f.kind == FillKind::Road && f.vertices.iter().any(|v| v.y > 60.0))
        .flat_map(|f| f.vertices.chunks(2).map(|p| p[0].lerp(p[1], 0.5)))
        .min_by(|a, b| a.y.total_cmp(&b.y))
        .unwrap();
    let main_y =
        centreline(&mesh).into_iter().filter(|p| p.x.abs() < 2.0 && p.y < 5.0).map(|p| p.y).fold(f64::NAN, f64::max);
    assert!((side_end.y - main_y).abs() < 1e-6, "side road ends at {side_end:?}, main road at y = {main_y}");
}

#[test]
fn a_short_passage_is_on_street_level_but_a_tunnel_under_a_road_stays_below() {
    // A street with a 17 m "tunnel" (a passage under a building) and nothing above it.
    let nodes = [(0.0, 0.0), (100.0, 0.0), (117.0, 0.0), (200.0, 0.0)];
    let ways = vec![way(0, 1, L), Way { layer: -1, ..way(1, 2, L) }, way(2, 3, L)];
    let mesh = build_checked(&network(&nodes, ways), &styles());
    assert_eq!(mesh.stats.passages, 1);
    assert!(mesh.fills.iter().all(|f| f.level == 0), "the whole street on one level");
    assert!(mesh.report.unwrap().is_clean());
    // The same short tunnel under a crossing road stays a tunnel.
    let nodes = [(0.0, 0.0), (100.0, 0.0), (117.0, 0.0), (200.0, 0.0), (108.0, -50.0), (108.0, 50.0)];
    let ways = vec![way(0, 1, L), Way { layer: -1, ..way(1, 2, L) }, way(2, 3, L), way(4, 5, G)];
    let mesh = build(&network(&nodes, ways), &styles());
    assert_eq!(mesh.stats.passages, 0);
    assert!(mesh.fills.iter().any(|f| f.level == -1));
}

#[test]
fn a_short_ground_piece_between_two_tunnel_pieces_is_one_tunnel() {
    // Czechoslowacka: 11 m tunnel, 12 m ground, 99 m tunnel, under a crossing road.
    let nodes =
        [(0.0, 0.0), (50.0, 0.0), (61.0, 0.0), (73.0, 0.0), (172.0, 0.0), (250.0, 0.0), (120.0, -60.0), (120.0, 60.0)];
    let tunnel = |from, to| Way { layer: -1, ..way(from, to, Z) };
    let ways = vec![way(0, 1, Z), tunnel(1, 2), way(2, 3, Z), tunnel(3, 4), way(4, 5, Z), way(6, 7, G)];
    let mesh = build(&network(&nodes, ways), &styles());
    let tunnel_fills: Vec<&Fill> = mesh.fills.iter().filter(|f| f.level == -1).collect();
    assert_eq!(tunnel_fills.len(), 3, "the 12 m piece joins the tunnel");
    assert!(
        mesh.fills
            .iter()
            .filter(|f| f.level == 0 && f.kind == FillKind::Road)
            .all(|f| f.vertices.iter().all(|v| v.x < 50.5 || v.x > 171.5 || v.y.abs() > 8.0))
    );
}
