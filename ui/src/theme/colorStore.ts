// Holds the current colour settings, saves them between sessions and notifies subscribers
// (the theme module re-applies CSS variables; React components re-render).

import { useSyncExternalStore } from "react";
import { parseColorSettings, withOverride, type ColorSettings } from "./colorSettings";
import type { Theme } from "./palette";
import type { ColorCategory, PresetId } from "./presets";

const STORAGE_KEY = "bandicroc.colors";

function load(): ColorSettings {
  try {
    return parseColorSettings(localStorage.getItem(STORAGE_KEY));
  } catch {
    return parseColorSettings(null);
  }
}

let settings: ColorSettings = load();
const listeners = new Set<() => void>();

function update(next: ColorSettings) {
  settings = next;
  try {
    localStorage.setItem(STORAGE_KEY, JSON.stringify(next));
  } catch {
    // Not saved, but the change still applies for this session.
  }
  listeners.forEach((l) => l());
}

export function getColorSettings(): ColorSettings {
  return settings;
}

/** Switching preset keeps custom colours; "reset all" removes them. */
export function setColorPreset(preset: PresetId): void {
  update({ ...settings, preset });
}

export function setColorOverride(theme: Theme, category: ColorCategory, key: string, hex: string): void {
  update(withOverride(settings, theme, category, key, hex));
}

export function resetColor(theme: Theme, category: ColorCategory, key: string): void {
  update(withOverride(settings, theme, category, key, null));
}

export function resetAllColors(theme: Theme): void {
  update({ ...settings, overrides: { ...settings.overrides, [theme]: {} } });
}

export function subscribeColors(listener: () => void): () => void {
  listeners.add(listener);
  return () => listeners.delete(listener);
}

export function useColorSettings(): ColorSettings {
  return useSyncExternalStore(subscribeColors, getColorSettings);
}
