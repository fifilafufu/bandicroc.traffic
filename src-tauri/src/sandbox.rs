//! The Sandbox: road edits and the road drawing from the clean road system (`tm-roads`). The UI
//! keeps the model and its history; every call gets the model and returns a new one (or bytes).

use crate::profile::ProfileState;
use tauri::{AppHandle, State};
use tm_msg::Message;
use tm_roads::{Edit, EditOutcome, RoadModel, SANDBOX_ORIGIN, Style};

/// Applies one Sandbox edit to the model.
#[tauri::command]
pub fn sandbox_edit(
    app: AppHandle,
    profile: State<ProfileState>,
    model: RoadModel,
    edit: Edit,
) -> Result<EditOutcome, Message> {
    let style = Style::from_profile(&*profile.get(&app)?);
    tm_roads::apply(&model, &edit, &style)
}

/// The road drawing of the model as raw bytes (format: `tm_roads::RoadMesh::to_bytes`).
#[tauri::command]
pub fn sandbox_mesh(
    app: AppHandle,
    profile: State<ProfileState>,
    model: RoadModel,
) -> Result<tauri::ipc::Response, Message> {
    let style = Style::from_profile(&*profile.get(&app)?);
    let mesh = tm_roads::build(&model, &style, SANDBOX_ORIGIN);
    if !mesh.report.is_clean() {
        log::warn!("sandbox geometry check: {} problem(s): {:?}", mesh.report.issues.len(), mesh.report.issues);
    }
    Ok(tauri::ipc::Response::new(mesh.to_bytes()))
}

/// Free road ends with their lanes and guide lines along every road (for the drawing tools).
#[tauri::command]
pub fn sandbox_info(
    app: AppHandle,
    profile: State<ProfileState>,
    model: RoadModel,
) -> Result<tm_roads::SandboxInfo, Message> {
    let style = Style::from_profile(&*profile.get(&app)?);
    Ok(tm_roads::info(&model, &style))
}

/// A preview of an edit while drawing: `u32 json_length`, the JSON (`tm_roads::Preview`), then the
/// road mesh bytes of the result (if the edit is possible).
#[tauri::command]
pub fn sandbox_preview(
    app: AppHandle,
    profile: State<ProfileState>,
    model: RoadModel,
    edit: Edit,
) -> Result<tauri::ipc::Response, Message> {
    let style = Style::from_profile(&*profile.get(&app)?);
    Ok(tauri::ipc::Response::new(tm_roads::preview_bytes(&model, &edit, &style, SANDBOX_ORIGIN)))
}
