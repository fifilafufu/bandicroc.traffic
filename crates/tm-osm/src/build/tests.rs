use super::*;
use crate::{NoProgress, read_xml};

/// A small hand-made network around central Poznań coordinates covering the import rules.
const FIXTURE: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<osm version="0.6">
  <node id="1" lat="52.400" lon="16.900"/>
  <node id="2" lat="52.400" lon="16.905"/>
  <node id="3" lat="52.400" lon="16.910"/>
  <node id="4" lat="52.398" lon="16.905"/>
  <node id="5" lat="52.402" lon="16.905"/>
  <node id="6" lat="52.404" lon="16.905"/>
  <node id="7" lat="52.405" lon="16.906"/>
  <node id="8" lat="52.406" lon="16.907"/>
  <node id="10" lat="52.390" lon="16.920"/>
  <node id="12" lat="52.400" lon="16.920"/>
  <node id="11" lat="52.410" lon="16.920"/>
  <node id="13" lat="52.400" lon="16.915"/>
  <node id="20" lat="52.410" lon="16.930"/>
  <node id="21" lat="52.411" lon="16.931"/>
  <node id="22" lat="52.410" lon="16.932"/>
  <node id="30" lat="52.401" lon="16.912"/>
  <!-- national road 92: GP by road number; two-way, 4 lanes, 50 km/h -->
  <way id="100"><nd ref="1"/><nd ref="2"/><nd ref="3"/>
    <tag k="highway" v="primary"/><tag k="ref" v="92"/><tag k="lanes" v="4"/><tag k="maxspeed" v="50"/><tag k="name" v="Testowa"/></way>
  <!-- one-way residential street crossing it at node 2 -->
  <way id="101"><nd ref="4"/><nd ref="2"/><nd ref="5"/>
    <tag k="highway" v="residential"/><tag k="oneway" v="yes"/></way>
  <!-- expressway mapped as motorway (as usual in Poland): S by number, rural by zone code -->
  <way id="102"><nd ref="10"/><nd ref="12"/><nd ref="11"/>
    <tag k="highway" v="motorway"/><tag k="ref" v="S11"/><tag k="lanes" v="2"/><tag k="maxspeed" v="120"/><tag k="maxspeed:type" v="PL:expressway"/></way>
  <!-- unnumbered ramp from the expressway to the national road -->
  <way id="103"><nd ref="12"/><nd ref="13"/><nd ref="3"/>
    <tag k="highway" v="motorway_link"/></way>
  <!-- footway: not part of the car network -->
  <way id="104"><nd ref="1"/><nd ref="4"/><tag k="highway" v="footway"/></way>
  <!-- road whose node 99 is missing from the extract -->
  <way id="105"><nd ref="5"/><nd ref="99"/><nd ref="6"/><nd ref="7"/><tag k="highway" v="tertiary"/></way>
  <!-- one-way against the drawing direction -->
  <way id="106"><nd ref="7"/><nd ref="8"/><tag k="highway" v="unclassified"/><tag k="oneway" v="-1"/></way>
  <!-- roundabout: implied one-way, closed loop -->
  <way id="107"><nd ref="20"/><nd ref="21"/><nd ref="22"/><nd ref="20"/>
    <tag k="highway" v="tertiary"/><tag k="junction" v="roundabout"/></way>
  <!-- official class tag overrides the OSM type -->
  <way id="108"><nd ref="3"/><nd ref="30"/><tag k="highway" v="primary"/><tag k="highway:class:pl" v="Z"/></way>
</osm>"#;

fn network() -> (Network, BuildSummary, Profile) {
    let profile = tm_profile::load(tm_profile::BUILT_IN_PL, "pl.json").unwrap();
    let raw = read_xml(FIXTURE, "fixture.osm").unwrap();
    let (network, summary) = build(&raw, &profile, "fixture.osm", &NoProgress).unwrap();
    (network, summary, profile)
}

fn class_index(p: &Profile, key: &str) -> u8 {
    p.road_classes.iter().position(|c| c.key == key).unwrap() as u8
}

fn edges_of(n: &Network, way: i64) -> Vec<&Edge> {
    n.edges.iter().filter(|e| e.osm_way == way).collect()
}

fn link(n: &Network, id: Option<u32>) -> &Link {
    &n.links[id.expect("link expected") as usize]
}

#[test]
fn splits_roads_at_junctions_and_counts_everything() {
    let (n, summary, _) = network();
    assert_eq!(summary.edges, 11);
    assert_eq!(summary.links, 15);
    // Junctions and ends only; node 13 (inside the ramp) is just a shape point.
    assert_eq!(summary.nodes, 13);
    assert_eq!(edges_of(&n, 100).len(), 2, "national road split at the residential street");
    assert_eq!(edges_of(&n, 101).len(), 2);
    let ramp = edges_of(&n, 103)[0];
    assert_eq!(ramp.point_count, 3);
}

#[test]
fn excludes_non_car_ways_and_bridges_no_gaps() {
    let (n, _, _) = network();
    assert!(edges_of(&n, 104).is_empty(), "footway");
    let gap = edges_of(&n, 105);
    assert_eq!(gap.len(), 1, "only the part after the missing node remains");
    assert_eq!(gap[0].point_count, 2);
}

#[test]
fn classifies_by_number_tag_and_type() {
    let (n, _, p) = network();
    assert_eq!(edges_of(&n, 100)[0].class, class_index(&p, "GP"));
    assert_eq!(edges_of(&n, 101)[0].class, class_index(&p, "D"));
    assert_eq!(edges_of(&n, 102)[0].class, class_index(&p, "S"));
    assert_eq!(edges_of(&n, 106)[0].class, class_index(&p, "L"));
    assert_eq!(edges_of(&n, 108)[0].class, class_index(&p, "Z"), "official class tag");
}

#[test]
fn ramps_take_the_class_of_the_main_road_they_serve() {
    let (n, _, p) = network();
    let ramp = edges_of(&n, 103)[0];
    assert!(ramp.ramp);
    assert_eq!(ramp.class, class_index(&p, "S"), "S, not the A that 'motorway_link' alone suggests");
}

#[test]
fn one_way_rules() {
    let (n, _, _) = network();
    for e in edges_of(&n, 100) {
        assert!(e.forward.is_some() && e.backward.is_some(), "two-way");
    }
    for e in edges_of(&n, 101).into_iter().chain(edges_of(&n, 102)).chain(edges_of(&n, 103)).chain(edges_of(&n, 107)) {
        assert!(e.forward.is_some() && e.backward.is_none(), "one-way way {}", e.osm_way);
    }
    let reversed = edges_of(&n, 106)[0];
    assert!(reversed.forward.is_none() && reversed.backward.is_some());
    let l = link(&n, reversed.backward);
    assert_eq!((l.from, l.to), (reversed.to, reversed.from), "runs against the drawing direction");
}

#[test]
fn lanes_speed_and_capacity_per_direction() {
    let (n, _, p) = network();
    let gp = p.road_class("GP").unwrap();
    let national = link(&n, edges_of(&n, 100)[0].forward);
    assert_eq!(national.lanes, 2, "4 lanes on a two-way road = 2 per direction");
    assert_eq!(national.speed_source, SpeedSource::MaxspeedTag);
    assert!((national.free_flow_speed_kmh - 50.0 * 0.85).abs() < 1e-3, "urban: limit × 0.85");
    assert!((national.capacity_pcu_h - gp.capacity_pcu_h_lane.urban * 2.0).abs() < 1e-3);
    assert_eq!(edges_of(&n, 100)[0].area, Area::Urban);

    let expressway = edges_of(&n, 102)[0];
    assert_eq!(expressway.area, Area::Rural, "zone code PL:expressway");
    let s = link(&n, expressway.forward);
    assert!((s.free_flow_speed_kmh - 120.0 * 0.95).abs() < 1e-3);
    assert_eq!(s.capacity_pcu_h, p.road_class("S").unwrap().capacity_pcu_h_lane.rural * 2.0);

    let residential = link(&n, edges_of(&n, 101)[0].forward);
    assert_eq!(residential.lanes, 1);
    assert_eq!(residential.speed_source, SpeedSource::ClassDefault);
    assert_eq!(residential.free_flow_speed_kmh, p.road_class("D").unwrap().free_flow_speed_kmh.urban);
}

#[test]
fn lengths_and_bounds() {
    let (n, summary, p) = network();
    // 0.005° of longitude at 52.4° N ≈ 340 m.
    let first = edges_of(&n, 100).into_iter().find(|e| n.nodes[e.from as usize].osm_id == 1).unwrap();
    assert!((first.length_m - 340.0).abs() < 5.0, "{}", first.length_m);
    let gp_km = summary.length_km_by_class[class_index(&p, "GP") as usize];
    assert!((gp_km - 0.68).abs() < 0.01, "{gp_km}");
    assert!(n.bounds.min_lon <= 16.9 && n.bounds.max_lon >= 16.932);
    assert!(n.bounds.min_lat <= 52.39 && n.bounds.max_lat >= 52.411);
}

#[test]
fn draws_main_roads_on_top() {
    let (n, _, _) = network();
    assert!(n.edges.iter().all(|e| e.layer == 0));
    assert!(n.edges.windows(2).all(|w| w[0].class >= w[1].class), "lowest class first");
    assert!(n.links.iter().all(|l| n.edges[l.edge as usize].forward == Some(l_index(&n, l))
        || n.edges[l.edge as usize].backward == Some(l_index(&n, l))));
}

fn l_index(n: &Network, l: &Link) -> u32 {
    n.links.iter().position(|x| std::ptr::eq(x, l)).unwrap() as u32
}

/// Route continuity and drawing levels.
const ROUTE_FIXTURE: &str = r#"<osm>
  <node id="1" lat="52.40" lon="16.90"/><node id="2" lat="52.40" lon="16.92"/>
  <node id="3" lat="52.40" lon="16.925"/><node id="4" lat="52.40" lon="16.94"/>
  <node id="5" lat="52.41" lon="16.925"/><node id="6" lat="52.39" lon="16.925"/>
  <!-- "Długa": mostly two lanes each way (G by the lane rule), one short 1+1 stretch -->
  <way id="1"><nd ref="1"/><nd ref="2"/><tag k="highway" v="tertiary"/><tag k="name" v="Długa"/><tag k="lanes" v="4"/></way>
  <way id="2"><nd ref="2"/><nd ref="3"/><tag k="highway" v="tertiary"/><tag k="name" v="Długa"/><tag k="lanes" v="2"/></way>
  <way id="3"><nd ref="3"/><nd ref="4"/><tag k="highway" v="tertiary"/><tag k="name" v="Długa"/><tag k="lanes" v="4"/></way>
  <!-- a different street crossing it on a bridge: stays Z -->
  <way id="4"><nd ref="5"/><nd ref="3"/><nd ref="6"/><tag k="highway" v="tertiary"/><tag k="name" v="Krótka"/><tag k="bridge" v="yes"/></way>
</osm>"#;

#[test]
fn short_stretches_of_a_route_take_the_route_class() {
    let profile = tm_profile::load(tm_profile::BUILT_IN_PL, "pl.json").unwrap();
    let raw = read_xml(ROUTE_FIXTURE, "route.osm").unwrap();
    let (n, _) = build(&raw, &profile, "route.osm", &NoProgress).unwrap();
    let g = class_index(&profile, "G");
    let short = edges_of(&n, 2)[0];
    assert_eq!((short.class, short.upgrade), (g, ClassUpgrade::RouteContinuity), "the 1+1 stretch of Długa");
    assert_eq!(edges_of(&n, 1)[0].upgrade, ClassUpgrade::Lanes);
    assert_eq!(edges_of(&n, 4)[0].class, class_index(&profile, "Z"), "other street unchanged");
    assert_eq!(edges_of(&n, 1)[0].class_source, ClassSource::OsmType);
}

#[test]
fn bridges_are_drawn_above_ground_level_roads() {
    let profile = tm_profile::load(tm_profile::BUILT_IN_PL, "pl.json").unwrap();
    let raw = read_xml(ROUTE_FIXTURE, "route.osm").unwrap();
    let (n, _) = build(&raw, &profile, "route.osm", &NoProgress).unwrap();
    assert!(n.edges.windows(2).all(|w| w[0].layer <= w[1].layer), "levels ascend");
    assert_eq!(n.edges.last().unwrap().layer, 1, "the bridge comes last although its class is lower");
}

#[test]
fn only_real_bridges_and_tunnels_leave_the_ground() {
    let tags = |pairs: &[(&str, &str)]| pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
    assert_eq!(layer(&tags(&[("tunnel", "building_passage")])), 0, "a gateway under a building is at street level");
    assert_eq!(layer(&tags(&[("covered", "yes")])), 0);
    assert_eq!(layer(&tags(&[("layer", "-1")])), 0, "a layer tag alone does not make a tunnel");
    assert_eq!(layer(&tags(&[("layer", "1")])), 0);
    assert_eq!(layer(&tags(&[("tunnel", "yes")])), -1);
    assert_eq!(layer(&tags(&[("tunnel", "yes"), ("layer", "-2")])), -2);
    assert_eq!(layer(&tags(&[("bridge", "yes")])), 1);
    assert_eq!(layer(&tags(&[("bridge", "viaduct"), ("layer", "2")])), 2);
    assert_eq!(layer(&tags(&[("bridge", "yes"), ("layer", "0")])), 1, "a bridge is always above the ground");
}

#[test]
fn class_sources_are_recorded() {
    let (n, _, _) = network();
    assert_eq!(edges_of(&n, 100)[0].class_source, ClassSource::Category, "ref 92 = national road");
    assert_eq!(edges_of(&n, 102)[0].class_source, ClassSource::RoadNumber);
    assert_eq!(edges_of(&n, 103)[0].class_source, ClassSource::Ramp);
    assert_eq!(edges_of(&n, 108)[0].class_source, ClassSource::OfficialTag);
}

#[test]
fn a_file_without_roads_is_a_clear_error() {
    let profile = tm_profile::load(tm_profile::BUILT_IN_PL, "pl.json").unwrap();
    let only_footways = r#"<osm><node id="1" lat="52.4" lon="16.9"/><node id="2" lat="52.41" lon="16.9"/>
        <way id="1"><nd ref="1"/><nd ref="2"/><tag k="highway" v="footway"/></way></osm>"#;
    let raw = read_xml(only_footways, "paths.osm").unwrap();
    let err = build(&raw, &profile, "paths.osm", &NoProgress).unwrap_err();
    assert!(matches!(err, ImportError::Failed(m) if m.key == "import.error.noRoads"));
    let err = read_xml("<osm><broken", "bad.osm").unwrap_err();
    assert!(matches!(err, ImportError::Failed(m) if m.key == "import.error.format" || m.key == "import.error.noRoads"));
}

/// Real-data check on the Poznań extract (run with `cargo test -p tm-osm -- --ignored`;
/// needs osm/Poznan.osm.pbf, which is not in Git).
#[test]
#[ignore]
fn imports_the_poznan_extract() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../osm/Poznan.osm.pbf");
    let profile = tm_profile::load(tm_profile::BUILT_IN_PL, "pl.json").unwrap();
    let started = std::time::Instant::now();
    let raw = crate::read_pbf(&path, &NoProgress).unwrap();
    let read = started.elapsed();
    let (n, summary) = build(&raw, &profile, "Poznan.osm.pbf", &NoProgress).unwrap();
    println!("read {:?}, total {:?}", read, started.elapsed());
    println!("{} nodes, {} edges, {} links, {} points", summary.nodes, summary.edges, summary.links, n.points.len());
    // How often OSM says how many lanes a road has, and the drawn lane counts that result
    // (both directions together), per class: length-weighted.
    let tagged: std::collections::HashSet<i64> = raw
        .ways
        .iter()
        .filter(|w| ["lanes", "lanes:forward", "lanes:backward"].iter().any(|k| w.tags.contains_key(*k)))
        .map(|w| w.id)
        .collect();
    for (c, key) in profile.road_classes.iter().map(|c| &c.key).enumerate() {
        let mut total = 0.0;
        let mut with_tag = 0.0;
        let mut by_lanes = std::collections::BTreeMap::<u8, f64>::new();
        for e in n.edges.iter().filter(|e| e.class as usize == c) {
            let len = f64::from(e.length_m) / 1000.0;
            total += len;
            if tagged.contains(&e.osm_way) {
                with_tag += len;
            }
            let lanes = |l: Option<u32>| l.map_or(0, |i| n.links[i as usize].lanes);
            *by_lanes.entry(lanes(e.forward) + lanes(e.backward)).or_default() += len;
        }
        let share: Vec<String> =
            by_lanes.iter().map(|(l, km)| format!("{l} lanes {:.0} %", 100.0 * km / total.max(1e-9))).collect();
        println!(
            "  lanes {key:>2}: tagged on {:.0} % of the length; {}",
            100.0 * with_tag / total.max(1e-9),
            share.join(", ")
        );
    }
    for (key, km) in profile.road_classes.iter().map(|c| &c.key).zip(&summary.length_km_by_class) {
        println!("  {key:>2}: {km:8.1} km");
    }
    // Share of a road number's length in a class. Motorway sections shared with S roads
    // ("A2;S5;S11") are excluded from S checks; a few interchange ramps are tagged class A by
    // mappers (highway:class:pl), which the importer follows on purpose.
    let share = |number: &str, class: &str| -> f64 {
        let numbered: Vec<&tm_network::Edge> = n
            .edges
            .iter()
            .filter(|e| {
                e.road_ref.as_deref().is_some_and(|r| {
                    r.split(';').any(|x| x.trim() == number) && (number.starts_with('A') || !r.contains('A'))
                })
            })
            .collect();
        let total: f64 = numbered.iter().map(|e| f64::from(e.length_m)).sum();
        let in_class: f64 =
            numbered.iter().filter(|e| n.class_keys[e.class as usize] == class).map(|e| f64::from(e.length_m)).sum();
        in_class / total
    };
    for (number, class) in [("A2", "A"), ("S5", "S"), ("S11", "S")] {
        let s = share(number, class);
        println!("  {number}: {:.1} % class {class}", s * 100.0);
        assert!(s > 0.95, "{number} should be class {class}, got {s}");
    }
    assert!(summary.edges > 10_000);
    let started = std::time::Instant::now();
    let base = crate::build_base_map(&raw);
    println!(
        "base map in {:?}: {} areas ({} water, {} forest, {} green), {} water lines",
        started.elapsed(),
        base.areas.len(),
        base.areas.iter().filter(|a| a.cover == tm_network::LandCover::Water).count(),
        base.areas.iter().filter(|a| a.cover == tm_network::LandCover::Forest).count(),
        base.areas.iter().filter(|a| a.cover == tm_network::LandCover::Green).count(),
        base.water_lines.len()
    );
    let warta = raw.cover_ways.iter().filter(|w| w.tags.get("name").is_some_and(|n| n == "Warta")).count();
    assert!(warta > 0, "the Warta is in the data");
    assert!(base.water_lines.iter().any(|l| l.kind == tm_network::WaterLineKind::River));
    assert!(base.areas.iter().any(|a| a.cover == tm_network::LandCover::Water));
    // For checking the map in the browser preview (osm/ is not in Git).
    let dir = path.parent().unwrap();
    let b = n.bounds;
    let info = format!(
        r#"{{"fileName":"Poznan.osm.pbf","fromCache":false,"nodes":{},"edges":{},"links":{},"bounds":[{},{},{},{}],"classKeys":{:?}}}"#,
        n.nodes.len(),
        n.edges.len(),
        n.links.len(),
        b.min_lon,
        b.min_lat,
        b.max_lon,
        b.max_lat,
        n.class_keys
    );
    std::fs::write(dir.join("Poznan.info.json"), info).unwrap();
    let geojson = base.to_geojson();
    println!("base map GeoJSON: {:.1} MB", geojson.len() as f64 / 1e6);
    std::fs::write(dir.join("Poznan.basemap.json"), geojson).unwrap();
    let started = std::time::Instant::now();
    let mesh = tm_roadgfx::build_checked(&n, &tm_roadgfx::Style::from_profile(&profile, &n.class_keys));
    let built = started.elapsed();
    let bytes = mesh.to_bytes();
    let s = mesh.stats;
    println!(
        "road mesh in {built:?}: {} strokes, {} junctions ({} in minimal form), {} filled faces, {} vertices, {} triangles, {} marking vertices, {:.1} MB",
        s.strokes,
        s.junctions,
        s.junction_fallbacks,
        s.filled_faces,
        s.vertices,
        s.triangles,
        s.marking_vertices,
        bytes.len() as f64 / 1e6
    );
    println!(
        "roundabouts: {} circles, {} ellipses, {} left as drawn; largest distance from the OSM line {:.2} m",
        s.ring_circles, s.ring_ellipses, s.rings_unfitted, s.max_offset_m
    );
    // Geometry checks: junctions connected, no gaps between pieces, widths = lanes, no lane spikes.
    let report = mesh.report.as_ref().expect("checked");
    println!(
        "geometry checks: {} points tested; {} junction gaps, {} joint gaps, {} width mismatches, {} lane spikes; {} stubs left out",
        report.samples,
        report.junction_gaps.len(),
        report.joint_gaps.len(),
        report.width_mismatches.len(),
        report.lane_spikes.len(),
        s.stubs_removed
    );
    for (what, list) in [
        ("junction gap", &report.junction_gaps),
        ("joint gap", &report.joint_gaps),
        ("width mismatch", &report.width_mismatches),
        ("lane spike", &report.lane_spikes),
    ] {
        for issue in list.iter().take(8) {
            let [lon, lat] = mesh.projection.to_lonlat(issue.at);
            let way = issue.edge.map(|e| n.edges[e as usize].osm_way);
            println!("  {what} at {lon:.6},{lat:.6} way {way:?} ({:.2})", issue.amount);
        }
    }
    assert!(report.is_clean(), "the geometry checks found problems (listed above)");
    // Roads are cleaned up but never reshaped: within the bound everywhere.
    assert!(s.max_offset_m <= tm_roadgfx::MAX_OFFSET_M + 1e-9);
    assert!(s.ring_circles + s.ring_ellipses > 20, "Poznań has many roundabouts");
    // Shape check of every junction: no spikes, corners on their kerbs, no fold-over outside the roads.
    for issue in &mesh.junction_issues {
        let [lon, lat] = mesh.projection.to_lonlat(issue.centre);
        println!("  junction at {lon:.6},{lat:.6}: {:?}", issue.problem);
    }
    assert!(mesh.junction_issues.is_empty(), "{} junction shapes fail the check", mesh.junction_issues.len());
    assert!(s.junction_fallbacks * 1000 < s.junctions, "too many junctions need the minimal form");
    std::fs::write(dir.join("Poznan.mesh.bin"), bytes).unwrap();
}
