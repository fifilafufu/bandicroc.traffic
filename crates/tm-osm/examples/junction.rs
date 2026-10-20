//! Developer tool: show the roads and the junction shapes around one OSM way, in metres around
//! its first node, to debug road graphics.
//! `cargo run -p tm-osm --release --example junction -- osm/Poznan.osm.pbf 245676632`

use tm_osm::{NoProgress, build, read_pbf};
use tm_roadgfx::{ClassStyle, FillKind, V2};

const RADIUS_M: f64 = 220.0;

fn main() {
    let mut args = std::env::args().skip(1);
    let path = args.next().expect("usage: junction <file.osm.pbf> <osm way id>");
    let way: i64 = args.next().expect("way id").parse().expect("way id");
    let profile = tm_profile::load(tm_profile::BUILT_IN_PL, "pl.json").expect("profile");
    let raw = read_pbf(std::path::Path::new(&path), &NoProgress).expect("read");
    let (n, _) = build(&raw, &profile, &path, &NoProgress).expect("build");
    let mesh = tm_roadgfx::build(&n, &ClassStyle::from_profile(&profile, &n.class_keys));
    let p = mesh.projection;
    let nodes: Vec<u32> = n.edges.iter().filter(|e| e.osm_way == way).flat_map(|e| [e.from, e.to]).collect();
    let Some(&first) = nodes.first() else {
        println!("way {way} not in the network");
        return;
    };
    let at = |node: u32| p.to_local([n.nodes[node as usize].lon, n.nodes[node as usize].lat]);
    let base = at(first);
    let rel = |v: V2| format!("({:7.1},{:7.1})", v.x - base.x, v.y - base.y);
    println!(
        "way {way}, origin node {} at {:.6},{:.6}",
        n.nodes[first as usize].osm_id, n.nodes[first as usize].lon, n.nodes[first as usize].lat
    );
    for (i, e) in n.edges.iter().enumerate() {
        let pts = n.edge_points(e);
        let near = pts.iter().any(|q| (p.to_local(*q) - base).len() < RADIUS_M);
        if !near {
            continue;
        }
        let lanes = |l: Option<u32>| l.map_or(0, |k| n.links[k as usize].lanes);
        println!(
            "edge {i:>6} way {:>10} {:<2} layer {} lanes {}+{} len {:6.1} m  {} -> {}  {:?}",
            e.osm_way,
            n.class_keys[e.class as usize],
            e.layer,
            lanes(e.forward),
            lanes(e.backward),
            e.length_m,
            rel(at(e.from)),
            rel(at(e.to)),
            e.name.as_deref().unwrap_or("")
        );
    }
    for f in mesh.fills.iter().filter(|f| f.kind == FillKind::Junction) {
        if (f.vertices[0] - base).len() > RADIUS_M {
            continue;
        }
        println!("junction at {} edge {:?}, {} vertices:", rel(f.vertices[0]), f.edge, f.vertices.len());
        for v in &f.vertices[1..] {
            print!(" {}", rel(*v));
        }
        println!();
    }
    for issue in mesh.junction_issues.iter().filter(|i| (i.centre - base).len() < RADIUS_M) {
        println!("ISSUE at {} {:?}", rel(issue.centre), issue.problem);
    }
    if std::env::args().any(|a| a == "--all") {
        for i in &mesh.junction_issues {
            let [lon, lat] = p.to_lonlat(i.centre);
            println!(
                "issue at {lon:.6},{lat:.6} edge {:?} {:?} (minimal form: {})",
                i.edge.map(|e| n.edges[e as usize].osm_way),
                i.problem,
                i.after_fallback
            );
        }
    }
    let s = mesh.stats;
    println!(
        "whole city: {} junctions, {} drawn in minimal form, {} still failing the check, {} filled faces",
        s.junctions,
        s.junction_fallbacks,
        mesh.junction_issues.len(),
        s.filled_faces
    );
}
