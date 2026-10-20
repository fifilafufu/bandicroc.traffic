//! The imported city: OSM import as a background job (with the city cache), binary road
//! geometry and the base map (GeoJSON) for the map, and details of one road for the info panel.

use crate::profile::ProfileState;
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Instant, UNIX_EPOCH};
use tauri::{AppHandle, Manager, State};
use tm_jobs::{JobContext, JobError, JobId, JobRunner};
use tm_msg::Message;
use tm_network::{Area, City, ClassSource, ClassUpgrade, Network, SpeedSource};
use tm_osm::{ImportError, Progress};

pub const IMPORT_JOB: &str = "osmImport";

pub struct LoadedNetwork {
    pub city: City,
    /// Road surfaces for the map (format: `tm_roadgfx::RoadMesh::to_bytes`), built at load time.
    pub road_mesh: Vec<u8>,
    pub file_name: String,
    pub from_cache: bool,
}

#[derive(Default)]
pub struct NetworkState(Mutex<Option<Arc<LoadedNetwork>>>);

impl NetworkState {
    fn get(&self) -> Option<Arc<LoadedNetwork>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    fn set(&self, loaded: LoadedNetwork) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = Some(Arc::new(loaded));
    }
}

/// Connects the importer's progress to the job: stage message plus cancellation.
struct JobProgress<'a>(&'a JobContext);

impl Progress for JobProgress<'_> {
    fn report(&self, fraction: f32) {
        let stage = if fraction < 0.8 { "import.stage.reading" } else { "import.stage.building" };
        self.0.progress(fraction, Some(Message::new(stage)));
    }

    fn cancelled(&self) -> bool {
        self.0.is_cancelled()
    }
}

fn file_name(path: &Path) -> String {
    path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

fn import(app: &AppHandle, path: &Path, ctx: &JobContext) -> Result<Message, JobError> {
    let name = file_name(path);
    let started = Instant::now();
    let profile = app.state::<ProfileState>().get(app).map_err(JobError::Failed)?;
    let meta = std::fs::metadata(path).map_err(|e| {
        log::error!("cannot open {}: {e}", path.display());
        JobError::Failed(Message::new("import.error.read").text("file", &name))
    })?;
    let modified = meta.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs());
    let profile_json = serde_json::to_string(&*profile).unwrap_or_default();
    let key = tm_project::cache_key(&path.to_string_lossy(), meta.len(), modified, &profile_json);
    let cache_path = app.path().app_cache_dir().map(|d| d.join("networks").join(tm_project::cache_file_name(key))).ok();

    if let Some(city) = cache_path.as_deref().and_then(|p| tm_project::load_city(p, key)) {
        let road_mesh = road_mesh(&city.network, &profile);
        let summary = done_message("import.done.cache", &city.network, &name, started);
        app.state::<NetworkState>().set(LoadedNetwork { city, road_mesh, file_name: name, from_cache: true });
        ctx.progress(1.0, None);
        return Ok(summary);
    }

    let progress = JobProgress(ctx);
    let to_job_error = |e: ImportError| match e {
        ImportError::Cancelled => JobError::Cancelled,
        ImportError::Failed(m) => JobError::Failed(m),
    };
    let is_xml = path.extension().is_some_and(|e| e.eq_ignore_ascii_case("osm"));
    let raw = if is_xml {
        let xml = std::fs::read_to_string(path)
            .map_err(|_| JobError::Failed(Message::new("import.error.read").text("file", &name)))?;
        tm_osm::read_xml(&xml, &name).map_err(to_job_error)?
    } else {
        tm_osm::read_pbf(path, &progress).map_err(to_job_error)?
    };
    let (network, _) = tm_osm::build(&raw, &profile, &name, &progress).map_err(to_job_error)?;
    let city = City { network, base_map: tm_osm::build_base_map(&raw) };
    if let Some(cache_path) = &cache_path
        && let Err(e) = tm_project::save_city(cache_path, key, &city)
    {
        // Not fatal: the import worked, the next open is just slower.
        log::warn!("could not save the city cache {}: {e}", cache_path.display());
    }
    let road_mesh = road_mesh(&city.network, &profile);
    let summary = done_message("import.done.file", &city.network, &name, started);
    app.state::<NetworkState>().set(LoadedNetwork { city, road_mesh, file_name: name, from_cache: false });
    Ok(summary)
}

fn road_mesh(network: &Network, profile: &tm_profile::Profile) -> Vec<u8> {
    let started = Instant::now();
    let mesh = tm_roadgfx::build(network, &tm_roadgfx::ClassStyle::from_profile(profile, &network.class_keys));
    let bytes = mesh.to_bytes();
    let s = mesh.stats;
    log::info!(
        "road mesh: {} strokes, {} junctions, {} triangles, {:.1} MB in {:?}",
        s.strokes,
        s.junctions,
        s.triangles,
        bytes.len() as f64 / 1e6,
        started.elapsed()
    );
    bytes
}

fn done_message(key: &'static str, network: &Network, file: &str, started: Instant) -> Message {
    let km: f32 = network.edges.iter().map(|e| e.length_m).sum::<f32>() / 1000.0;
    Message::new(key)
        .text("file", file)
        .num("roads", network.edges.len() as f64)
        .num("km", f64::from(km.round()))
        .num("seconds", (started.elapsed().as_secs_f64() * 10.0).round() / 10.0)
}

#[tauri::command]
pub fn import_osm(path: String, app: AppHandle, jobs: State<JobRunner>) -> JobId {
    let path = PathBuf::from(path);
    log::info!("import requested: {}", path.display());
    let handle = app.clone();
    // A newer import replaces one that is still running.
    jobs.submit(IMPORT_JOB, true, move |ctx| import(&handle, &path, ctx))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NetworkInfo {
    file_name: String,
    from_cache: bool,
    nodes: usize,
    edges: usize,
    links: usize,
    /// [min_lon, min_lat, max_lon, max_lat]
    bounds: [f64; 4],
    class_keys: Vec<String>,
}

#[tauri::command]
pub fn network_info(state: State<NetworkState>) -> Option<NetworkInfo> {
    state.get().map(|l| {
        let n = &l.city.network;
        NetworkInfo {
            file_name: l.file_name.clone(),
            from_cache: l.from_cache,
            nodes: n.nodes.len(),
            edges: n.edges.len(),
            links: n.links.len(),
            bounds: [n.bounds.min_lon, n.bounds.min_lat, n.bounds.max_lon, n.bounds.max_lat],
            class_keys: n.class_keys.clone(),
        }
    })
}

/// Road surfaces as raw bytes (format: `tm_roadgfx::RoadMesh::to_bytes`).
#[tauri::command]
pub fn road_mesh_bytes(state: State<NetworkState>) -> Result<tauri::ipc::Response, Message> {
    let loaded = state.get().ok_or_else(|| Message::new("network.none"))?;
    Ok(tauri::ipc::Response::new(loaded.road_mesh.clone()))
}

/// Water, forests and green areas as GeoJSON (UTF-8 bytes) for the map's base layer.
#[tauri::command]
pub fn base_map_geojson(state: State<NetworkState>) -> Result<tauri::ipc::Response, Message> {
    let loaded = state.get().ok_or_else(|| Message::new("network.none"))?;
    Ok(tauri::ipc::Response::new(loaded.city.base_map.to_geojson().into_bytes()))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DirectionInfo {
    lanes: u8,
    maxspeed_kmh: Option<f32>,
    free_flow_speed_kmh: f32,
    speed_source: &'static str,
    capacity_pcu_h: f32,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EdgeInfo {
    index: u32,
    name: Option<String>,
    road_ref: Option<String>,
    class_key: String,
    /// How the class was chosen: officialTag, roadNumber, category, osmType or ramp.
    class_source: &'static str,
    /// Why it was raised, if it was: none, lanes or routeContinuity.
    upgrade: &'static str,
    ramp: bool,
    area: &'static str,
    length_m: f32,
    osm_way: i64,
    forward: Option<DirectionInfo>,
    backward: Option<DirectionInfo>,
}

#[tauri::command]
pub fn edge_info(index: u32, state: State<NetworkState>) -> Result<EdgeInfo, Message> {
    let loaded = state.get().ok_or_else(|| Message::new("network.none"))?;
    let n = &loaded.city.network;
    let edge = n.edges.get(index as usize).ok_or_else(|| Message::new("network.unknownRoad"))?;
    let direction = |link: Option<u32>| {
        link.map(|l| {
            let link = &n.links[l as usize];
            DirectionInfo {
                lanes: link.lanes,
                maxspeed_kmh: link.maxspeed_kmh,
                free_flow_speed_kmh: link.free_flow_speed_kmh,
                speed_source: match link.speed_source {
                    SpeedSource::MaxspeedTag => "maxspeedTag",
                    SpeedSource::ZoneCode => "zoneCode",
                    SpeedSource::ClassDefault => "classDefault",
                },
                capacity_pcu_h: link.capacity_pcu_h,
            }
        })
    };
    Ok(EdgeInfo {
        index,
        name: edge.name.clone(),
        road_ref: edge.road_ref.clone(),
        class_key: n.class_keys[edge.class as usize].clone(),
        class_source: match edge.class_source {
            ClassSource::OfficialTag => "officialTag",
            ClassSource::RoadNumber => "roadNumber",
            ClassSource::Category => "category",
            ClassSource::OsmType => "osmType",
            ClassSource::Ramp => "ramp",
        },
        upgrade: match edge.upgrade {
            ClassUpgrade::None => "none",
            ClassUpgrade::Lanes => "lanes",
            ClassUpgrade::RouteContinuity => "routeContinuity",
        },
        ramp: edge.ramp,
        area: match edge.area {
            Area::Urban => "urban",
            Area::Rural => "rural",
        },
        length_m: edge.length_m,
        osm_way: edge.osm_way,
        forward: direction(edge.forward),
        backward: direction(edge.backward),
    })
}
