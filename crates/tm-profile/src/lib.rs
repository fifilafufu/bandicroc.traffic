//! Country profiles: road classes, capacities, speeds, OSM classification rules and model
//! parameters, loaded and validated from JSON.
//!
//! The simulation core never hardcodes country values; everything comes from a [`Profile`].
//! Loading fails with a translatable [`Message`] that names the broken field, e.g.
//! `profile.error.missingField { field: "roadClasses[2].bpr" }`, never with a panic.

mod classify;
mod error;
mod model;

pub use classify::{Classification, RuleKind, Tags, tagged_lanes_per_direction};
pub use error::ProfileError;
pub use model::*;

/// Built-in profiles shipped with the app (the files in `data/profiles`).
pub const BUILT_IN_PL: &str = include_str!("../../../data/profiles/pl.json");

/// Parses and validates a profile. `file` is only used in error messages.
pub fn load(json: &str, file: &str) -> Result<Profile, ProfileError> {
    let deserializer = &mut serde_json::Deserializer::from_str(json);
    let mut profile: Profile =
        serde_path_to_error::deserialize(deserializer).map_err(|e| error::from_serde(e, file))?;
    profile.validate(file)?;
    Ok(profile)
}

#[cfg(test)]
mod tests;
