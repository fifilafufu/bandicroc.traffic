//! Developer tool: show how roads with a given name end up classified in the built network,
//! by length, with the reason for each class.
//! `cargo run -p tm-osm --release --example inspect -- osm/Poznan.osm.pbf "Aleja Niepodległości"`

use std::collections::BTreeMap;
use tm_osm::{NoProgress, build, read_pbf};

fn main() {
    let mut args = std::env::args().skip(1);
    let path = args.next().expect("usage: inspect <file.osm.pbf> <road name>...");
    let names: Vec<String> = args.collect();
    let profile = tm_profile::load(tm_profile::BUILT_IN_PL, "pl.json").expect("profile");
    let raw = read_pbf(std::path::Path::new(&path), &NoProgress).expect("read");
    let (n, _) = build(&raw, &profile, &path, &NoProgress).expect("build");
    for name in &names {
        let mut by: BTreeMap<String, f32> = BTreeMap::new();
        for e in n.edges.iter().filter(|e| e.name.as_deref() == Some(name.as_str())) {
            let key = format!("{:<2} {:?}/{:?}", n.class_keys[e.class as usize], e.class_source, e.upgrade);
            *by.entry(key).or_default() += e.length_m;
        }
        println!("== {name}");
        for (k, m) in by {
            println!("   {m:>7.0} m  {k}");
        }
    }
}
