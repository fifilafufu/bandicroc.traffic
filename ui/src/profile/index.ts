// The active country profile, loaded and validated by the Rust core (crate tm-profile).
// Outside the Tauri window (browser preview, tests) the bundled file is used instead.
// If a reload fails, the last good profile stays in use and the error is shown.

import { useSyncExternalStore } from "react";
import { invoke, isTauri } from "@tauri-apps/api/core";
import bundled from "../../../data/profiles/pl.json";
import { logError } from "../errors/log";
import type { LocalizedText } from "../glossary";
import { msg, type Message } from "../i18n/message";
import type { LosLevel } from "../theme/presets";

export type LosBoundedLevel = Exclude<LosLevel, "F">;
export type Status = "draft" | "verified" | "calibrated";
export type Mode = "car" | "truck" | "bus" | "bike" | "walk";

export interface SpeedRule {
  standard: number;
  standardOneCarriageway?: number;
  allowed: number[];
}

export interface RoadClass {
  key: string;
  rank: number;
  name: LocalizedText;
  function: LocalizedText;
  designSpeedKmh: { rural: SpeedRule | null; street: SpeedRule | null };
  lanesPerDirection: number;
  freeFlowSpeedKmh: { urban: number; rural: number };
  capacityPcuHLane: { urban: number; rural: number };
  bpr: { alpha: number; beta: number };
  modes: Mode[];
  display: {
    widthPx: number;
    color: { light: string; dark: string };
    laneMarkings: boolean;
    centreLine: "none" | "single" | "double";
    edgeLines: boolean;
    kerbRadiusM: number;
    curveRadiusM: number;
    taperRatio: number;
    laneLine: "long" | "short";
    crossSection: {
      laneWidthM: number;
      shoulderM: number;
      innerShoulderM: number;
      medianM: number;
      carriageways: "single" | "dualWhenMultilane" | "dual";
    };
    /** Most lanes per direction the regulation allows (two-way road), and on a one-way road. */
    maxLanesPerDirection: number;
    maxLanesOneWay: number;
  };
}

export type MarkingColor = "white" | "yellow";

export interface DashedLine {
  code: string;
  widthM: number;
  dashM: number;
  gapM: number;
}

export interface ExcludedArea {
  code: string;
  stripeM: number;
  gapM: number;
  slope: number;
}

export interface Ramps {
  rampDesignSpeedKmh: number;
  mergeSpeedShare: number;
  accelerationMps2: number;
  decelerationMps2: number;
  decelerationFastMps2: number;
  fastClasses: string[];
  tapers: { minDesignSpeedKmh: number; lengthM: number }[];
}

export interface Drawing {
  laneWidthM: number;
  ramps: Ramps;
  markings: {
    lines: {
      laneLong: DashedLine;
      laneShort: DashedLine;
      laneDrop: DashedLine;
      junctionLane: DashedLine;
      junctionCentre: DashedLine;
      junctionEdge: DashedLine;
      centre: { code: string; widthM: number; spacingM: number };
      edge: { code: string; widthM: number };
      giveWay: { code: string; baseM: number; heightM: number; gapM: number };
      /** Excluded areas (gores): narrow and wide variants; stripes run at 1 : slope. */
      excludedNarrow: ExcludedArea;
      excludedWide: ExcludedArea;
    };
    colors: { lane: MarkingColor; edge: MarkingColor; centre: MarkingColor; oneWayLeftEdge: MarkingColor };
  };
}

export interface ParameterInfo {
  status: Status;
  sources: string[];
  note: LocalizedText;
}

export interface OsmRule {
  highway: string[];
  refPattern?: string;
  class?: string;
  classFromTag?: string;
  classFromCategory?: boolean;
}

export interface Profile {
  id: string;
  name: LocalizedText;
  sources: { id: string; title: string; url?: string }[];
  parameters: Record<string, ParameterInfo>;
  roadClasses: RoadClass[];
  connections: { from: string; allowed: string[]; interchangeRequired: boolean }[];
  adminCategories: { id: string; name: LocalizedText; osmCategory: string[]; refPattern: string; standardClass: string }[];
  osmClassification: { categoryTag: string; rules: OsmRule[] };
  los: { metric: "vc"; upperBounds: Record<LosBoundedLevel, number> };
  drawing: Drawing;
}

export interface ProfileState {
  profile: Profile | null;
  error: Message | null;
  loading: boolean;
}

let state: ProfileState = isTauri()
  ? { profile: null, error: null, loading: true }
  : { profile: bundled as unknown as Profile, error: null, loading: false };
const listeners = new Set<() => void>();

function set(next: Partial<ProfileState>) {
  state = { ...state, ...next };
  listeners.forEach((l) => l());
}

function isMessage(e: unknown): e is Message {
  return typeof e === "object" && e !== null && "key" in e && "params" in e;
}

async function fetchProfile(command: "get_profile" | "reload_profile"): Promise<boolean> {
  set({ loading: true });
  try {
    const profile = await invoke<Profile>(command);
    set({ profile, error: null, loading: false });
    return true;
  } catch (e) {
    if (!isMessage(e)) logError(`${command} failed`, e);
    set({ error: isMessage(e) ? e : msg("error.internal"), loading: false });
    return false;
  }
}

if (isTauri()) void fetchProfile("get_profile");

/** Re-reads the profile file (in development, straight from data/profiles). */
export function reloadProfile(): Promise<boolean> {
  if (!isTauri()) return Promise.resolve(true);
  return fetchProfile("reload_profile");
}

export function useProfileState(): ProfileState {
  return useSyncExternalStore(
    (l) => {
      listeners.add(l);
      return () => listeners.delete(l);
    },
    () => state,
  );
}

export function useProfile(): Profile | null {
  return useProfileState().profile;
}
