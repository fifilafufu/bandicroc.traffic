//! The active country profile: loaded at start-up, reloadable from the UI, shared with jobs.
//! A broken profile never stops the app; the error is shown in the profile panel instead.

use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};
use tauri::{AppHandle, Manager, State};
use tm_msg::Message;
use tm_profile::Profile;

const PROFILE_FILE: &str = "pl.json";

#[derive(Default)]
pub struct ProfileState(Mutex<Option<Result<Arc<Profile>, Message>>>);

/// In development the profile is read from the project folder, so edits to
/// `data/profiles/pl.json` show up on "Reload" without a rebuild. Installed apps read the copy
/// bundled as a resource.
fn profile_path(app: &AppHandle) -> Result<PathBuf, Message> {
    if cfg!(debug_assertions) {
        Ok(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..").join("data").join("profiles").join(PROFILE_FILE))
    } else {
        app.path()
            .resolve(format!("profiles/{PROFILE_FILE}"), tauri::path::BaseDirectory::Resource)
            .map_err(|_| Message::new("profile.error.io").text("file", PROFILE_FILE))
    }
}

fn read_and_load(app: &AppHandle) -> Result<Arc<Profile>, Message> {
    let path = profile_path(app)?;
    let json = std::fs::read_to_string(&path).map_err(|e| {
        log::error!("cannot read profile {}: {e}", path.display());
        Message::new("profile.error.io").text("file", PROFILE_FILE)
    })?;
    match tm_profile::load(&json, PROFILE_FILE) {
        Ok(profile) => {
            log::info!("loaded profile '{}' from {}", profile.id, path.display());
            Ok(Arc::new(profile))
        }
        Err(e) => {
            log::warn!("profile {} rejected: {e}", path.display());
            Err(e.message)
        }
    }
}

impl ProfileState {
    pub fn load(&self, app: &AppHandle) -> Result<Arc<Profile>, Message> {
        let result = read_and_load(app);
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = Some(result.clone());
        result
    }

    /// The loaded profile, loading it on first use.
    pub fn get(&self, app: &AppHandle) -> Result<Arc<Profile>, Message> {
        let cached = self.0.lock().unwrap_or_else(PoisonError::into_inner).clone();
        cached.unwrap_or_else(|| self.load(app))
    }
}

#[tauri::command]
pub fn get_profile(app: AppHandle, state: State<ProfileState>) -> Result<Profile, Message> {
    state.get(&app).map(|p| (*p).clone())
}

#[tauri::command]
pub fn reload_profile(app: AppHandle, state: State<ProfileState>) -> Result<Profile, Message> {
    log::info!("profile reload requested");
    state.load(&app).map(|p| (*p).clone())
}
