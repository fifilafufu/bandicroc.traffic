//! Development bridge for the browser preview (where there is no Tauri): the Vite dev server runs
//! this tool for the Sandbox calls, so the preview uses exactly the same Rust code as the app.
//!
//! `core edit` reads `{"model": …, "edit": …}` and prints `{"ok": outcome}` or `{"error": message}`;
//! `core mesh` reads `{"model": …}` and prints the road mesh bytes; `core info` prints the ports
//! and guides as `{"ok": …}`; `core preview` reads `{"model", "edit"}` and prints the preview
//! bytes (`tm_roads::preview_bytes`). The profile is the built-in one.

use std::io::{Read, Write};
use tm_roads::{Edit, RoadModel, SANDBOX_ORIGIN, Style};

#[derive(serde::Deserialize)]
struct Input {
    model: RoadModel,
    #[serde(default)]
    edit: Option<Edit>,
}

fn main() {
    let command = std::env::args().nth(1).unwrap_or_default();
    let mut text = String::new();
    if std::io::stdin().read_to_string(&mut text).is_err() {
        std::process::exit(2);
    }
    let input: Input = match serde_json::from_str(&text) {
        Ok(i) => i,
        Err(e) => {
            eprintln!("bad input: {e}");
            std::process::exit(2);
        }
    };
    let profile = match tm_profile::load(tm_profile::BUILT_IN_PL, "pl.json") {
        Ok(p) => p,
        Err(e) => {
            eprintln!("profile: {e:?}");
            std::process::exit(2);
        }
    };
    let style = Style::from_profile(&profile);
    let mut out = std::io::stdout().lock();
    let written = match (command.as_str(), input.edit) {
        ("edit", Some(edit)) => {
            let reply = match tm_roads::apply(&input.model, &edit, &style) {
                Ok(outcome) => serde_json::json!({ "ok": outcome }),
                Err(message) => serde_json::json!({ "error": message }),
            };
            out.write_all(reply.to_string().as_bytes())
        }
        ("info", _) => {
            out.write_all(serde_json::json!({ "ok": tm_roads::info(&input.model, &style) }).to_string().as_bytes())
        }
        ("preview", Some(edit)) => out.write_all(&tm_roads::preview_bytes(&input.model, &edit, &style, SANDBOX_ORIGIN)),
        ("mesh", _) => {
            let mesh = tm_roads::build(&input.model, &style, SANDBOX_ORIGIN);
            if !mesh.report.is_clean() {
                eprintln!("geometry check: {:?}", mesh.report.issues);
            }
            out.write_all(&mesh.to_bytes())
        }
        _ => {
            eprintln!("usage: core edit|mesh|info|preview < input.json");
            std::process::exit(2);
        }
    };
    if written.is_err() {
        std::process::exit(1);
    }
}
