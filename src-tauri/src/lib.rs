//! Tauri application shell: window, logging, IPC commands and the background job queue.
//! All simulation logic lives in the `tm-*` crates; this crate only wires them to the UI.

mod demo;
mod network;
mod profile;
mod sandbox;

use std::backtrace::Backtrace;
use std::sync::Arc;
use tauri::{Emitter, Manager, State};
use tauri_plugin_log::{RotationStrategy, Target, TargetKind};
use tm_jobs::{EventSink, JobId, JobRunner};
use tm_msg::Message;

/// Event name for job updates sent to the UI.
const JOB_EVENT: &str = "job";
const LOG_FILE_NAME: &str = "bandicroc";
const MAX_LOG_FILE_BYTES: u128 = 5 * 1024 * 1024;
const KEPT_LOG_FILES: usize = 5;

/// Short status line about the simulation core, shown in the UI to prove the
/// Rust → UI message-key path works.
#[tauri::command]
fn core_info() -> Message {
    Message::new("core.info").text("version", tm_core::CORE_VERSION)
}

/// Folder with the log files, shown in error messages so users can send them.
#[tauri::command]
fn log_dir(app: tauri::AppHandle) -> Option<String> {
    app.path().app_log_dir().ok().map(|p| p.display().to_string())
}

#[tauri::command]
fn start_demo_job(kind: String, jobs: State<JobRunner>) -> Result<JobId, Message> {
    let work = match kind.as_str() {
        "demoSlow" => demo::slow,
        "demoFail" => demo::fail,
        "demoCrash" => demo::crash,
        _ => return Err(Message::new("error.unknownJob").text("kind", kind)),
    };
    log::info!("starting demo job {kind}");
    Ok(jobs.submit(&kind, false, work))
}

#[tauri::command]
fn cancel_job(id: JobId, jobs: State<JobRunner>) -> bool {
    log::info!("cancel requested for job {id}");
    jobs.cancel(id)
}

/// Panics anywhere (including inside jobs) are written to the log with their location and a
/// backtrace. Jobs catch their own panics; this hook makes sure the details are not lost.
fn install_panic_logger() {
    std::panic::set_hook(Box::new(|info| {
        let thread = std::thread::current();
        log::error!("panic in thread '{}': {info}\n{}", thread.name().unwrap_or("unnamed"), Backtrace::force_capture());
    }));
}

pub fn run() {
    let log_plugin = tauri_plugin_log::Builder::new()
        .targets([
            Target::new(TargetKind::LogDir { file_name: Some(LOG_FILE_NAME.into()) }),
            Target::new(TargetKind::Stdout),
        ])
        .level(log::LevelFilter::Info)
        .max_file_size(MAX_LOG_FILE_BYTES)
        .rotation_strategy(RotationStrategy::KeepSome(KEPT_LOG_FILES))
        .build();

    tauri::Builder::default()
        .plugin(log_plugin)
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            install_panic_logger();
            let handle = app.handle().clone();
            let sink: EventSink = Arc::new(move |event| {
                if let Err(e) = handle.emit(JOB_EVENT, &event) {
                    log::error!("could not send job event to the UI: {e}");
                }
            });
            app.manage(JobRunner::new(sink));
            app.manage(profile::ProfileState::default());
            app.manage(network::NetworkState::default());
            // Load the profile now so problems show up in the log at start-up; the UI asks for it later.
            let _ = app.state::<profile::ProfileState>().load(app.handle());
            log::info!("bandicroc.traffic {} started", tm_core::CORE_VERSION);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            core_info,
            log_dir,
            start_demo_job,
            cancel_job,
            profile::get_profile,
            profile::reload_profile,
            network::import_osm,
            network::network_info,
            network::road_mesh_bytes,
            network::base_map_geojson,
            network::edge_info,
            sandbox::sandbox_edit,
            sandbox::sandbox_mesh,
            sandbox::sandbox_info,
            sandbox::sandbox_preview
        ])
        .run(tauri::generate_context!())
        .expect("failed to start the Tauri application");
}
