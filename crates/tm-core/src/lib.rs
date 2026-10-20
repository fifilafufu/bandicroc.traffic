//! Facade over the model pipeline: Scenario -> Results, warm start and incremental recalculation.

/// Version of the simulation core, shown in the app's about box and logs.
pub const CORE_VERSION: &str = env!("CARGO_PKG_VERSION");

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn core_version_is_set() {
        assert!(!CORE_VERSION.is_empty());
    }
}
