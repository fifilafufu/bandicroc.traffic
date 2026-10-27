//! Developer tool: prints every junction of a saved model (which shape it got, and each road
//! end's cut and reach), to debug a junction seen in `render`.
//!
//! `cargo run -p tm-roads --example junctions -- model.json`

use tm_roads::{RoadModel, SANDBOX_ORIGIN, Style};

fn main() {
    let Some(file) = std::env::args().nth(1) else {
        eprintln!("usage: junctions <model.json>");
        std::process::exit(2);
    };
    let model: RoadModel = match std::fs::read_to_string(&file).map(|t| serde_json::from_str(&t)) {
        Ok(Ok(m)) => m,
        _ => {
            eprintln!("cannot read {file}");
            std::process::exit(2);
        }
    };
    let profile = tm_profile::load(tm_profile::BUILT_IN_PL, "pl.json").expect("built-in profile");
    let style = Style::from_profile(&profile);
    for line in tm_roads::describe_junctions(&model, &style) {
        println!("{line}");
    }
    let mesh = tm_roads::build(&model, &style, SANDBOX_ORIGIN);
    println!("{} problem(s): {:?}", mesh.report.issues.len(), mesh.report.issues);
    // The marking pieces at each problem's place.
    for issue in &mesh.report.issues {
        for m in mesh.markings.iter().filter(|m| m.vertices.iter().any(|v| (*v - issue.at).len() < 1e-6)) {
            println!("  marking colour {} level {} vertices {:?}", m.color, m.level, m.vertices);
        }
    }
}
