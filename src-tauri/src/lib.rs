//! Tauri application shell: window, IPC commands and (from step 0.4) the job queue.
//! All simulation logic lives in the `tm-*` crates; this crate only wires them to the UI.

use tm_msg::Message;

/// Short status line about the simulation core, shown in the UI to prove the
/// Rust → UI message-key path works.
#[tauri::command]
fn core_info() -> Message {
    Message::new("core.info").text("version", tm_core::CORE_VERSION)
}

pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![core_info])
        .run(tauri::generate_context!())
        .expect("failed to start the Tauri application");
}
