//! Developer tool: show the edges and the drawn road pieces around one point, to debug road
//! graphics seen on the map.
//! `cargo run -p tm-osm --release --example near -- osm/Poznan.osm.pbf 16.91584 52.40747 [radius_m] [--sections] [--tags]`

use tm_osm::{NoProgress, build, read_pbf};
use tm_roadgfx::{FillKind, Style, V2};

fn main() {
    let mut args = std::env::args().skip(1);
    let path = args.next().expect("usage: near <file.osm.pbf> <lon> <lat> [radius_m]");
    let lon: f64 = args.next().expect("lon").parse().expect("lon");
    let lat: f64 = args.next().expect("lat").parse().expect("lat");
    let radius: f64 = args.next().map_or(40.0, |r| r.parse().expect("radius"));
    let sections = std::env::args().any(|a| a == "--sections");
    let show_tags = std::env::args().any(|a| a == "--tags");
    let profile = tm_profile::load(tm_profile::BUILT_IN_PL, "pl.json").expect("profile");
    let raw = read_pbf(std::path::Path::new(&path), &NoProgress).expect("read");
    let (n, _) = build(&raw, &profile, &path, &NoProgress).expect("build");
    let mesh = tm_roadgfx::build(&n, &Style::from_profile(&profile, &n.class_keys));
    let p = mesh.projection;
    let base = p.to_local([lon, lat]);
    let rel = |v: V2| format!("({:7.1},{:7.1})", v.x - base.x, v.y - base.y);
    println!("around {lon},{lat} (metres east/north of it), radius {radius} m");
    for (i, e) in n.edges.iter().enumerate() {
        let pts: Vec<V2> = n.edge_points(e).iter().map(|q| p.to_local(*q)).collect();
        if !pts.iter().any(|q| (*q - base).len() < radius) {
            continue;
        }
        let lanes = |l: Option<u32>| l.map_or(0, |k| n.links[k as usize].lanes);
        println!(
            "edge {i:>6} way {:>10} {:<2} layer {} lanes {}+{} len {:6.1} m nodes {}->{} {}{} {:?}",
            e.osm_way,
            n.class_keys[e.class as usize],
            e.layer,
            lanes(e.forward),
            lanes(e.backward),
            e.length_m,
            e.from,
            e.to,
            if e.roundabout { "roundabout " } else { "" },
            if e.ramp { "ramp " } else { "" },
            e.name.as_deref().unwrap_or("")
        );
        println!("        {}", pts.iter().map(|q| rel(*q)).collect::<Vec<_>>().join(" "));
        if show_tags && let Some(w) = raw.ways.iter().find(|w| w.id == e.osm_way) {
            let mut tags: Vec<String> = w.tags.iter().map(|(k, v)| format!("{k}={v}")).collect();
            tags.sort();
            println!("        tags: {}", tags.join(", "));
        }
    }
    for f in &mesh.fills {
        if !f.vertices.iter().any(|v| (*v - base).len() < radius) {
            continue;
        }
        let far = f.vertices.iter().map(|v| (*v - base).len()).fold(0.0, f64::max);
        println!(
            "{:?} level {} edge {:?}: {} vertices, reaches {:.1} m from the point",
            f.kind,
            f.level,
            f.edge,
            f.vertices.len(),
            far
        );
        if f.kind == FillKind::Junction || f.vertices.len() < 12 {
            println!("        {}", f.vertices.iter().map(|v| rel(*v)).collect::<Vec<_>>().join(" "));
        } else if sections {
            // Cross-sections of a road piece: left and right vertex and the width between them.
            for pair in f.vertices.chunks(2) {
                println!("        {} {} width {:.2}", rel(pair[0]), rel(pair[1]), (pair[0] - pair[1]).len());
            }
        }
    }
}
