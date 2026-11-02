// The Sandbox: the road model being edited, its history (undo/redo), the drawing built from it
// by Rust, the selected road and the active tool. Rust keeps no state: every edit sends the model
// and gets a new one back (crate tm-roads).
//
// While drawing, the pointer is snapped (see snapping.ts) and a preview of the edit (the real
// road, with its junction or split, or the reason it cannot be built) is fetched from Rust.

import { useSyncExternalStore } from "react";
import { CoreError, callCore, callCoreBytes } from "../core";
import { logError } from "../errors/log";
import { showError } from "../errors/store";
import { msg, type Message } from "../i18n/message";
import { decodeRoadMesh, type RoadMesh } from "../network/roadMesh";
import {
  EMPTY_MODEL,
  type Edit,
  type EditOutcome,
  type LaneSlot,
  type PreviewResult,
  type RoadModel,
  type RoadProps,
  type SandboxInfo,
  type V2,
} from "./model";
import { DEFAULT_SNAP, portKey, snapPoint, type Alignment, type Snap, type SnapSettings } from "./snapping";

export type Tool = "select" | "road" | "curve" | "roundabout" | "split";

/** Clicks needed to draw with each tool. */
export const TOOL_CLICKS: Record<Tool, number> = { select: 1, road: 2, curve: 3, roundabout: 1, split: 1 };

export const DEFAULT_RING_RADIUS_M = 16;
/** A ramp's taper: shorter than the guideline's 50–100 m by default (it reads better at Sandbox
 *  scale); the user can change it (tm_roads MIN_RAMP_TAPER_M … MAX_RAMP_TAPER_M). */
export const DEFAULT_RAMP_TAPER_M = 30;
export const MIN_RAMP_TAPER_M = 10;
export const MAX_RAMP_TAPER_M = 150;
const HISTORY_LIMIT = 100;
const MODE_KEY = "bandicroc.mode";
const MODEL_KEY = "bandicroc.sandbox";
const SNAP_KEY = "bandicroc.snap";
const TAPER_KEY = "bandicroc.rampTaper";

/** The pointer while drawing: the snapped position and how it was snapped. */
export interface Pointer {
  raw: V2;
  snap: Snap;
  /** Screen position (pixels in the map), for the label next to it. */
  screen: [number, number];
}

/** The preview of the planned edit while drawing. */
export interface DraftPreview {
  mesh: RoadMesh | null;
  /** The reason the placement is not possible or would be broken, if any. */
  problem: Message | null;
}

export interface SandboxState {
  /** The Sandbox is shown instead of the imported city. */
  active: boolean;
  model: RoadModel;
  past: readonly RoadModel[];
  future: readonly RoadModel[];
  mesh: RoadMesh | null;
  /** Free road ends and guide lines (for snapping and attaching to lanes). */
  info: SandboxInfo | null;
  selected: number | null;
  tool: Tool;
  /** Points clicked so far with a drawing tool… */
  draft: readonly V2[];
  /** …and the lanes the road's start is attached to, if it starts on some lanes of a road end… */
  draftSlot: LaneSlot | null;
  /** …or the edge it is aligned to, if it starts beside a narrower road's end. */
  draftAlign: "left" | "right" | null;
  /** An alignment chosen with Tab at a road end (until the pointer leaves it). */
  alignment: { port: string; alignment: Alignment } | null;
  pointer: Pointer | null;
  preview: DraftPreview | null;
  /** Properties of new roads. */
  props: RoadProps;
  ringRadiusM: number;
  /** Taper of a ramp's added lane (metres). */
  rampTaperM: number;
  snap: SnapSettings;
  /** Snapping is off while Alt is held. */
  snapOff: boolean;
}

function load<T>(key: string, fallback: T): T {
  try {
    const text = localStorage.getItem(key);
    return text ? (JSON.parse(text) as T) : fallback;
  } catch {
    return fallback;
  }
}

function save(key: string, value: unknown) {
  try {
    localStorage.setItem(key, JSON.stringify(value));
  } catch {
    // Not remembered; nothing is lost in this session.
  }
}

let state: SandboxState = {
  active: load<string>(MODE_KEY, "city") === "sandbox",
  model: load(MODEL_KEY, EMPTY_MODEL),
  past: [],
  future: [],
  mesh: null,
  info: null,
  selected: null,
  tool: "road",
  draft: [],
  draftSlot: null,
  draftAlign: null,
  alignment: null,
  pointer: null,
  preview: null,
  props: { class: "L", lanesForward: 1, lanesBackward: 1, level: 0 },
  ringRadiusM: DEFAULT_RING_RADIUS_M,
  rampTaperM: load<number>(TAPER_KEY, DEFAULT_RAMP_TAPER_M),
  snap: { ...DEFAULT_SNAP, ...load<Partial<SnapSettings>>(SNAP_KEY, {}) },
  snapOff: false,
};
const listeners = new Set<() => void>();

function set(next: Partial<SandboxState>) {
  state = { ...state, ...next };
  listeners.forEach((l) => l());
}

function report(context: string, e: unknown) {
  if (e instanceof CoreError) {
    showError(e.msg);
  } else {
    logError(context, e);
    showError(msg("error.internal"), true);
  }
}

let meshRequest = 0;
async function rebuild(model: RoadModel) {
  const request = ++meshRequest;
  try {
    const [bytes, info] = await Promise.all([
      callCoreBytes("sandbox_mesh", { model }),
      callCore<SandboxInfo>("sandbox_info", { model }),
    ]);
    // Only the latest request counts (edits can follow each other quickly).
    if (request === meshRequest) set({ mesh: decodeRoadMesh(bytes), info });
  } catch (e) {
    report("building the sandbox roads failed", e);
  }
}

function setModel(model: RoadModel, history: Pick<SandboxState, "past" | "future">) {
  const selected = state.selected !== null && model.roads.some((r) => r.id === state.selected) ? state.selected : null;
  set({ model, ...history, selected, preview: null });
  save(MODEL_KEY, model);
  void rebuild(model);
}

export async function applyEdit(edit: Edit): Promise<EditOutcome | null> {
  try {
    const outcome = await callCore<EditOutcome>("sandbox_edit", { model: state.model, edit });
    setModel(outcome.model, { past: [...state.past, state.model].slice(-HISTORY_LIMIT), future: [] });
    return outcome;
  } catch (e) {
    report("sandbox edit failed", e);
    return null;
  }
}

export function undo() {
  const prev = state.past[state.past.length - 1];
  if (!prev) return;
  setModel(prev, { past: state.past.slice(0, -1), future: [state.model, ...state.future] });
}

export function redo() {
  const next = state.future[0];
  if (!next) return;
  setModel(next, { past: [...state.past, state.model], future: state.future.slice(1) });
}

export function setSandboxActive(active: boolean) {
  save(MODE_KEY, active ? "sandbox" : "city");
  set({ active, draft: [], draftSlot: null, draftAlign: null, preview: null });
  if (active && !state.mesh) void rebuild(state.model);
}

export function setTool(tool: Tool) {
  set({ tool, draft: [], draftSlot: null, draftAlign: null, preview: null });
}

export function setNewRoadProps(props: Partial<RoadProps>) {
  set({ props: { ...state.props, ...props } });
}

export function setRingRadius(radiusM: number) {
  set({ ringRadiusM: radiusM });
}

export function setRampTaper(taperM: number) {
  const t = Math.min(MAX_RAMP_TAPER_M, Math.max(MIN_RAMP_TAPER_M, taperM));
  save(TAPER_KEY, t);
  set({ rampTaperM: t });
}

export function setSnap(snap: Partial<SnapSettings>) {
  const next = { ...state.snap, ...snap };
  save(SNAP_KEY, next);
  set({ snap: next });
}

/** Alt held: snapping is off until it is released. */
export function setSnapOff(off: boolean) {
  if (state.snapOff !== off) set({ snapOff: off });
}

export function selectRoad(id: number | null) {
  if (state.selected !== id) set({ selected: id });
}

export function cancelDraft() {
  if (state.draft.length || state.preview) set({ draft: [], draftSlot: null, draftAlign: null, preview: null });
}

/** The snapped position for a pointer position (metres), with the current tool and settings. */
export function snapFor(raw: V2, radiusM: number): Snap {
  const drawing = state.tool === "road" || state.tool === "curve" || state.tool === "roundabout";
  const settings = state.snapOff || !drawing ? { ends: false, lanes: false, angle: false, parallel: false, grid: false } : state.snap;
  const roadTool = state.tool === "road" || state.tool === "curve";
  const nodes = state.model.nodes.map((n) => n.at);
  return snapPoint(raw, { ...settings, lanes: settings.lanes && roadTool }, {
    nodes,
    ports: state.info?.ports ?? [],
    guides: state.info?.guides ?? [],
    from: state.draft[state.draft.length - 1] ?? null,
    radiusM,
    lanes: state.props.lanesForward + state.props.lanesBackward,
    alignment: state.alignment,
  });
}

/** Tab at a road end: the next possible alignment (left edge, centred, right edge). */
export function cycleAlignment(): boolean {
  const p = state.pointer;
  const join = p?.snap.join;
  if (!p || !join || join.options.length < 2) return false;
  const next = join.options[(join.options.indexOf(join.chosen) + 1) % join.options.length]!;
  set({ alignment: { port: portKey(join.port), alignment: next } });
  pointerMove(p.raw, p.screen, lastRadiusM);
  return true;
}

let lastRadiusM = 0;

/** The pointer moved over the map (while a drawing tool is active). */
export function pointerMove(raw: V2, screen: [number, number], radiusM: number) {
  lastRadiusM = radiusM;
  let snap = snapFor(raw, radiusM);
  // A Tab choice lasts while the pointer stays at that road end.
  if (state.alignment && (!snap.join || portKey(snap.join.port) !== state.alignment.port)) {
    set({ alignment: null });
    snap = snapFor(raw, radiusM);
  }
  set({ pointer: { raw, snap, screen } });
  schedulePreview(radiusM);
}

export function pointerLeave() {
  if (state.pointer) set({ pointer: null, preview: null });
}

/** The edit the current draft and pointer would make. */
function plannedEdit(at: V2, endSlot: LaneSlot | null, snapM: number, endAlign: "left" | "right" | null = null): Edit | null {
  const { tool, props, draft } = state;
  if (tool === "roundabout") return { type: "addRoundabout", centre: at, radiusM: state.ringRadiusM, props };
  if ((tool !== "road" && tool !== "curve") || draft.length === 0) return null;
  return {
    type: "addRoad",
    points: [...draft, at],
    props,
    snapM,
    ...(state.draftSlot ? { startSlot: state.draftSlot } : {}),
    ...(endSlot ? { endSlot } : {}),
    ...(state.draftAlign ? { startAlign: state.draftAlign } : {}),
    ...(endAlign ? { endAlign } : {}),
    rampTaperM: state.rampTaperM,
  };
}

/** A centred join at a road end needs the end itself (even with "Ends" snapping off). */
const joinSnapM = (snap: Snap, snapM: number) => (snap.kind === "roadEnd" ? Math.max(snapM, JOIN_M) : snapM);
const JOIN_M = 0.5;

let previewBusy = false;
let previewAgain = false;
function schedulePreview(radiusM: number) {
  if (previewBusy) {
    previewAgain = true;
    return;
  }
  const p = state.pointer;
  const slot = p?.snap.slot?.valid ? p.snap.slot.slot : null;
  const edit = p
    ? plannedEdit(p.snap.at, slot, joinSnapM(p.snap, state.snap.ends && !state.snapOff ? radiusM : 0), p.snap.join?.beside ?? null)
    : null;
  if (!edit) {
    if (state.preview) set({ preview: null });
    return;
  }
  previewBusy = true;
  const model = state.model;
  void callCoreBytes("sandbox_preview", { model, edit })
    .then((bytes) => {
      if (model !== state.model) return;
      set({ preview: decodePreview(bytes) });
    })
    .catch((e: unknown) => logError("sandbox preview failed", e))
    .finally(() => {
      previewBusy = false;
      if (previewAgain) {
        previewAgain = false;
        schedulePreview(radiusM);
      }
    });
}

/** `u32 json_length`, the preview as JSON, then the road mesh bytes (see tm_roads::preview_bytes). */
export function decodePreview(bytes: ArrayBuffer): DraftPreview {
  const n = new DataView(bytes).getUint32(0, true);
  const result = JSON.parse(new TextDecoder().decode(new Uint8Array(bytes, 4, n))) as PreviewResult;
  const rest = bytes.byteLength - 4 - n;
  const mesh = rest > 0 ? decodeRoadMesh(bytes.slice(4 + n)) : null;
  return { mesh, problem: result.error ?? result.problems[0] ?? null };
}

/** A click on the map with the current tool. `road` is the road under the pointer (if any);
 *  `snapM` is how far (in metres) a click may be from a node or road to join it. */
export function mapClick(raw: V2, road: number | null, snapM: number) {
  const { tool, props } = state;
  if (tool === "select") {
    selectRoad(road);
    return;
  }
  if (tool === "split") {
    if (road !== null) void applyEdit({ type: "splitRoad", id: road, at: raw });
    return;
  }
  const snap = snapFor(raw, snapM);
  const at = snap.at;
  const slot = snap.slot?.valid ? snap.slot.slot : null;
  const beside = snap.join?.beside ?? null;
  const joinM = joinSnapM(snap, state.snap.ends && !state.snapOff ? snapM : 0);
  if (tool === "roundabout") {
    void applyEdit({ type: "addRoundabout", centre: at, radiusM: state.ringRadiusM, props });
    return;
  }
  const draft = [...state.draft, at];
  if (draft.length < TOOL_CLICKS[tool]) {
    // The first click may pick lanes of a road end to start from.
    set({ draft, ...(draft.length === 1 ? { draftSlot: slot, draftAlign: beside } : {}) });
    return;
  }
  const edit = plannedEdit(at, slot, joinM, beside);
  set({ draft: [], draftSlot: null, draftAlign: null, preview: null });
  if (edit) void applyEdit(edit);
}

export function getSandbox(): SandboxState {
  return state;
}

export function useSandbox(): SandboxState {
  return useSyncExternalStore(
    (l) => {
      listeners.add(l);
      return () => listeners.delete(l);
    },
    () => state,
  );
}

if (import.meta.env.DEV) {
  // Dev-only hook for checks in the browser preview.
  (window as unknown as { __sandbox?: object }).__sandbox = {
    applyEdit,
    getSandbox,
    undo,
    redo,
    setTool,
    selectRoad,
    setSandboxActive,
    pointerMove,
    mapClick,
    setSnap,
    cycleAlignment,
    setNewRoadProps,
  };
}
if (state.active) void rebuild(state.model);
