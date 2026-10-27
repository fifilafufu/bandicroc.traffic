//! Project storage: SQLite project file, edit log, undo/redo, autosave and city cache.
//!
//! So far: the city cache (step 1.2). An imported city (road network + base map) is saved next to a key built from the
//! source file and the profile; opening the same file again loads the network in a fraction of
//! the import time. A missing, outdated or damaged cache is simply rebuilt, never an error.

use std::fs;
use std::io::Write;
use std::path::Path;
use tm_network::{City, NETWORK_FORMAT_VERSION};

const MAGIC: &[u8; 4] = b"BCTN";
const HEADER_LEN: usize = 4 + 4 + 8;

/// FNV-1a: a stable 64-bit hash (std's hasher may change between Rust versions, which would
/// silently invalidate every cache).
fn fnv1a(parts: &[&[u8]]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for part in parts {
        for byte in part.iter().chain(&[0xff]) {
            hash ^= u64::from(*byte);
            hash = hash.wrapping_mul(0x0100_0000_01b3);
        }
    }
    hash
}

/// Identifies one import: the source file (path, size, modification time) and the exact
/// profile used. Any change gives a different key, so the cache is rebuilt.
pub fn cache_key(source_path: &str, size: u64, modified_secs: u64, profile_json: &str) -> u64 {
    fnv1a(&[source_path.as_bytes(), &size.to_le_bytes(), &modified_secs.to_le_bytes(), profile_json.as_bytes()])
}

/// File name for a cache entry, e.g. "3f2a…e1.network".
pub fn cache_file_name(key: u64) -> String {
    format!("{key:016x}.network")
}

/// Writes the cache atomically (temporary file, then rename), so a crash never leaves a
/// half-written cache behind.
pub fn save_city(path: &Path, key: u64, city: &City) -> std::io::Result<()> {
    let body = postcard::to_stdvec(city).map_err(std::io::Error::other)?;
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("tmp");
    {
        let mut file = fs::File::create(&tmp)?;
        file.write_all(MAGIC)?;
        file.write_all(&NETWORK_FORMAT_VERSION.to_le_bytes())?;
        file.write_all(&key.to_le_bytes())?;
        file.write_all(&body)?;
        file.sync_all()?;
    }
    fs::rename(&tmp, path)
}

/// Loads a cached city if it exists and matches `key` and the current format; otherwise
/// `None` (the caller imports again).
pub fn load_city(path: &Path, key: u64) -> Option<City> {
    let bytes = fs::read(path).ok()?;
    if bytes.len() < HEADER_LEN || &bytes[..4] != MAGIC {
        log::warn!("ignoring cache {}: not a network cache", path.display());
        return None;
    }
    let version = u32::from_le_bytes(bytes[4..8].try_into().ok()?);
    let stored_key = u64::from_le_bytes(bytes[8..16].try_into().ok()?);
    if version != NETWORK_FORMAT_VERSION || stored_key != key {
        return None;
    }
    match postcard::from_bytes(&bytes[HEADER_LEN..]) {
        Ok(city) => Some(city),
        Err(e) => {
            log::warn!("ignoring damaged cache {}: {e}", path.display());
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tm_network::{
        Area, BaseMap, Bounds, ClassSource, ClassUpgrade, CoverArea, Edge, LandCover, Link, Network, Node, SpeedSource,
    };

    fn sample() -> City {
        City {
            network: sample_network(),
            base_map: BaseMap {
                areas: vec![CoverArea {
                    cover: LandCover::Water,
                    outer: vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 0.0]],
                    holes: vec![],
                }],
                water_lines: vec![],
            },
        }
    }

    fn sample_network() -> Network {
        Network {
            nodes: vec![Node { osm_id: 1, lon: 16.9, lat: 52.4 }, Node { osm_id: 2, lon: 16.91, lat: 52.4 }],
            edges: vec![Edge {
                from: 0,
                to: 1,
                first_point: 0,
                point_count: 2,
                class: 3,
                class_source: ClassSource::Category,
                upgrade: ClassUpgrade::None,
                ramp: false,
                roundabout: false,
                layer: 0,
                area: Area::Urban,
                length_m: 680.0,
                osm_way: 100,
                name: Some("Testowa".into()),
                road_ref: Some("92".into()),
                forward: Some(0),
                backward: None,
            }],
            links: vec![Link {
                edge: 0,
                from: 0,
                to: 1,
                lanes: 2,
                maxspeed_kmh: Some(50.0),
                free_flow_speed_kmh: 42.5,
                speed_source: SpeedSource::MaxspeedTag,
                capacity_pcu_h: 3000.0,
                length_m: 680.0,
            }],
            points: vec![[16.9, 52.4], [16.91, 52.4]],
            class_keys: vec!["A".into(), "S".into(), "GP".into(), "G".into()],
            bounds: Bounds { min_lon: 16.9, min_lat: 52.4, max_lon: 16.91, max_lat: 52.4 },
        }
    }

    fn temp(name: &str) -> std::path::PathBuf {
        std::env::temp_dir().join(format!("bandicroc-test-{}-{name}", std::process::id()))
    }

    #[test]
    fn round_trip() {
        let path = temp("roundtrip.network");
        let key = cache_key("C:/osm/Poznan.osm.pbf", 43_858_787, 1_792_000_000, "{profile}");
        save_city(&path, key, &sample()).unwrap();
        assert_eq!(load_city(&path, key), Some(sample()));
        let _ = fs::remove_file(path);
    }

    #[test]
    fn any_change_to_file_or_profile_gives_a_new_key() {
        let base = cache_key("a.pbf", 10, 20, "p");
        assert_ne!(base, cache_key("b.pbf", 10, 20, "p"));
        assert_ne!(base, cache_key("a.pbf", 11, 20, "p"));
        assert_ne!(base, cache_key("a.pbf", 10, 21, "p"));
        assert_ne!(base, cache_key("a.pbf", 10, 20, "q"));
        assert_eq!(base, cache_key("a.pbf", 10, 20, "p"), "stable");
    }

    #[test]
    fn wrong_key_missing_or_damaged_cache_is_ignored() {
        let path = temp("damaged.network");
        save_city(&path, 1, &sample()).unwrap();
        assert_eq!(load_city(&path, 2), None, "other key");
        let mut bytes = fs::read(&path).unwrap();
        bytes.truncate(bytes.len() / 2);
        fs::write(&path, &bytes).unwrap();
        assert_eq!(load_city(&path, 1), None, "truncated");
        fs::write(&path, b"not a cache at all").unwrap();
        assert_eq!(load_city(&path, 1), None, "garbage");
        let _ = fs::remove_file(&path);
        assert_eq!(load_city(&path, 1), None, "missing");
    }
}
