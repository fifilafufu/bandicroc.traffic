use super::*;
use tm_network::{Area, Bounds, ClassSource, ClassUpgrade, Edge, Link, Node, SpeedSource};

const ORIGIN: [f64; 2] = [16.9, 52.4];
/// Class indices as in the Polish profile.
const A: u8 = 0;
const GP: u8 = 2;
pub(crate) const G: u8 = 3;
pub(crate) const L: u8 = 5;

pub(crate) fn styles() -> Vec<ClassStyle> {
    let s = |lane, kerb, curve, taper| ClassStyle {
        lane_width_m: lane,
        kerb_radius_m: kerb,
        curve_radius_m: curve,
        taper_length_m: taper,
    };
    vec![
        s(3.75, 15.0, 300.0, 150.0),
        s(3.75, 15.0, 200.0, 120.0),
        s(3.5, 12.0, 80.0, 60.0),
        s(3.5, 10.0, 50.0, 40.0),
        s(3.0, 8.0, 30.0, 30.0),
        s(2.75, 6.0, 15.0, 20.0),
        s(2.5, 5.0, 10.0, 15.0),
    ]
}

/// A road for the test network: node ids, extra shape points (metres), and attributes.
pub(crate) struct Way {
    pub nodes: (u32, u32),
    pub via: Vec<(f64, f64)>,
    pub class: u8,
    pub layer: i8,
    pub forward: u8,
    pub backward: u8,
}

pub(crate) fn way(from: u32, to: u32, class: u8) -> Way {
    Way { nodes: (from, to), via: vec![], class, layer: 0, forward: 1, backward: 1 }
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
            layer: w.layer,
            area: Area::Urban,
            length_m,
            osm_way: i as i64,
            name: None,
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
    let hw = 2.75; // 2 lanes × 2.75 m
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
    assert!(covered(&mesh, V2::new(3.5, 3.5)), "rounded corner is filled");
    assert!(!covered(&mesh, V2::new(6.0, 6.0)), "the curve does not reach the corner of the block");
    // The outline follows the curve: centre of the kerb circle at (8.75, 8.75), radius 6.
    let on_curve = V2::new(8.75, 8.75) - V2::new(1.0, 1.0).norm() * 6.2;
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
    for w in widths.windows(2) {
        assert!(w[1].1 >= w[0].1 - 1e-9, "never narrows");
        let dx = w[1].0 - w[0].0;
        if dx > 1e-6 {
            // Smoothstep over 40 m: steepest slope 1.5 × 7 m / 40 m.
            assert!((w[1].1 - w[0].1) / dx <= 1.5 * 7.0 / 40.0 + 1e-6, "jump at x = {}", w[0].0);
        }
    }
    // The taper is centred on the change and as long as the class's taper length.
    assert!(widths.iter().any(|&(x, w)| (x - 200.0).abs() < 1e-6 && (w - 10.5).abs() < 1e-6));
    assert!(widths.iter().filter(|&&(x, _)| x < 179.0).all(|&(_, w)| (w - 7.0).abs() < 1e-6));
    assert!(widths.iter().filter(|&&(x, _)| x > 221.0).all(|&(_, w)| (w - 14.0).abs() < 1e-6));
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
        assert!(turn < 12f64.to_radians(), "jagged: {}°", turn.to_degrees());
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
fn where_a_bridge_starts_its_outline_crosses_the_road() {
    let nodes = [(0.0, 0.0), (100.0, 0.0), (200.0, 0.0)];
    let mesh = build(&network(&nodes, vec![way(0, 1, G), Way { layer: 1, ..way(1, 2, G) }]), &styles());
    assert_eq!(mesh.stats.strokes, 1, "one continuous road");
    let ground = mesh.fills.iter().find(|f| f.level == 0).unwrap();
    let bridge = mesh.fills.iter().find(|f| f.level == 1).unwrap();
    // The bridge's outline goes across its start (drawn over the ground road), the ground road's
    // outline does not go across its end.
    assert!(bridge.outward[0].x < -0.5 && bridge.outward[1].x < -0.5);
    let n = ground.outward.len();
    assert!(ground.outward[n - 1].x.abs() < 1e-9 && ground.outward[n - 2].x.abs() < 1e-9);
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
        for y in [-3.7, -2.0, 0.0, 2.0, 3.7] {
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
        for side in [-1.8, 0.0, 1.8] {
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
    assert_eq!((fills, vertices), (mesh.fills.len(), mesh.stats.vertices));
    assert_eq!(indices, 3 * mesh.stats.triangles);
    let size = 40 + vertices * 16 + (fills + 1) * 4 + indices * 4 + fills * 4 + (2 * fills).div_ceil(4) * 4;
    assert_eq!(b.len(), size);
    // Outward vectors as i16 × 8192.
    let outward0 = i16::from_le_bytes(b[40 + vertices * 8..42 + vertices * 8].try_into().unwrap());
    assert_eq!(outward0, (mesh.fills[0].outward[0].x * OUTWARD_SCALE).round() as i16);
    // Triangle indices stay within the level's vertices.
    let index_start = 40 + vertices * 16 + (fills + 1) * 4;
    assert!((0..indices).all(|i| (u32_at(index_start + 4 * i) as usize) < vertices));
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
