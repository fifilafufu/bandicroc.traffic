// The imported road network on the UI side: summary, map geometry and the selected road.
// The network itself lives in Rust; the UI holds only what it draws.

import { useSyncExternalStore } from "react";
import { invoke, isTauri } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";
import { logError } from "../errors/log";
import { showError } from "../errors/store";
import i18n from "../i18n";
import { msg } from "../i18n/message";
import { onJobFinished, startJob } from "../jobs/store";
import { decodeRoadMesh, type RoadMesh } from "./roadMesh";

export const IMPORT_JOB = "osmImport";
const LAST_FILE_KEY = "bandicroc.lastOsmFile";

export interface NetworkInfo {
  fileName: string;
  fromCache: boolean;
  nodes: number;
  edges: number;
  links: number;
  /** [minLon, minLat, maxLon, maxLat] */
  bounds: [number, number, number, number];
  classKeys: string[];
}

export interface NetworkState {
  info: NetworkInfo | null;
  /** Road surfaces for the map, built in Rust. */
  roadMesh: RoadMesh | null;
  /** Water, forests and green areas (GeoJSON FeatureCollection) for the map's base layer. */
  baseMap: GeoJSON.FeatureCollection | null;
  /** Index of the selected road (edge), or null. */
  selected: number | null;
}

let state: NetworkState = { info: null, roadMesh: null, baseMap: null, selected: null };
const listeners = new Set<() => void>();

function set(next: Partial<NetworkState>) {
  state = { ...state, ...next };
  listeners.forEach((l) => l());
}

function remember(path: string | null) {
  try {
    if (path) localStorage.setItem(LAST_FILE_KEY, path);
    else localStorage.removeItem(LAST_FILE_KEY);
  } catch {
    // Not remembered; the user can open the file again.
  }
}

function lastFile(): string | null {
  try {
    return localStorage.getItem(LAST_FILE_KEY);
  } catch {
    return null;
  }
}

/** Fetches what Rust has loaded. Returns false if no network is loaded yet. */
async function refresh(): Promise<boolean> {
  try {
    const info = await invoke<NetworkInfo | null>("network_info");
    if (!info) return false;
    const [meshBytes, baseBytes] = await Promise.all([invoke<ArrayBuffer>("road_mesh_bytes"), invoke<ArrayBuffer>("base_map_geojson")]);
    const baseMap = JSON.parse(new TextDecoder().decode(baseBytes)) as GeoJSON.FeatureCollection;
    set({ info, roadMesh: decodeRoadMesh(meshBytes), baseMap, selected: null });
    return true;
  } catch (e) {
    logError("loading the network for the map failed", e);
    showError(msg("error.internal"), true);
    return false;
  }
}

export async function importFile(path: string): Promise<void> {
  remember(path);
  await startJob("import_osm", { path }, IMPORT_JOB);
}

/** Opens the system file dialog for an OSM extract and imports it. */
export async function chooseAndImport(): Promise<void> {
  if (!isTauri()) {
    showError(msg("core.unavailable"));
    return;
  }
  try {
    const path = await open({
      multiple: false,
      directory: false,
      filters: [{ name: i18n.t("import.fileFilter"), extensions: ["pbf", "osm"] }],
    });
    if (typeof path === "string") await importFile(path);
  } catch (e) {
    logError("file dialog failed", e);
    showError(msg("error.internal"), true);
  }
}

export function selectEdge(index: number | null): void {
  if (state.selected !== index) set({ selected: index });
}

if (isTauri()) {
  onJobFinished((event) => {
    if (event.kind !== IMPORT_JOB) return;
    if (event.outcome.type === "completed") void refresh();
    // A file that can no longer be read should not be reopened automatically next time.
    if (event.outcome.type === "failed" && event.outcome.error.key === "import.error.read") remember(null);
  });
  // After a reload of the window Rust may still hold the network; otherwise reopen the last
  // file (fast, thanks to the city cache).
  void refresh().then((loaded) => {
    const last = lastFile();
    if (!loaded && last) void importFile(last);
  });
}

if (import.meta.env.DEV) {
  // Dev-only hook for checking the map in a plain browser (no Rust): load the files written by
  // `cargo test -p tm-osm --release -- --ignored` (road mesh, info, base map).
  (window as unknown as { __bandicroc?: object }).__bandicroc = {
    loadCity(meshBytes: ArrayBuffer, info: NetworkInfo, baseMap: GeoJSON.FeatureCollection | null = null) {
      set({ info, roadMesh: decodeRoadMesh(meshBytes), baseMap, selected: null });
    },
    state: () => state,
  };
}

export function useNetwork(): NetworkState {
  return useSyncExternalStore(
    (l) => {
      listeners.add(l);
      return () => listeners.delete(l);
    },
    () => state,
  );
}
