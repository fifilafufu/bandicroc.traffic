// Theme state: "system" follows Windows (light/dark), or the user picks one explicitly.
// The choice is remembered between sessions. Interface colours and the user's data colours
// (preset + custom colours) are applied as CSS custom properties on <html>.

import { useSyncExternalStore } from "react";
import { resolveColors } from "./colorSettings";
import { getColorSettings, subscribeColors } from "./colorStore";
import { UI_PALETTES, type Theme } from "./palette";
import { COLOR_CATEGORIES, type ColorCategory, type FixedColorCategory } from "./presets";

export const THEME_MODES = ["system", "light", "dark"] as const;
export type ThemeMode = (typeof THEME_MODES)[number];

const STORAGE_KEY = "bandicroc.theme";
const darkQuery = window.matchMedia("(prefers-color-scheme: dark)");

function isThemeMode(value: unknown): value is ThemeMode {
  return typeof value === "string" && (THEME_MODES as readonly string[]).includes(value);
}

function readStoredMode(): ThemeMode {
  try {
    const stored = localStorage.getItem(STORAGE_KEY);
    return isThemeMode(stored) ? stored : "system";
  } catch {
    return "system";
  }
}

let mode: ThemeMode = readStoredMode();
const listeners = new Set<() => void>();

export function resolveTheme(m: ThemeMode, systemDark: boolean): Theme {
  return m === "system" ? (systemDark ? "dark" : "light") : m;
}

/** CSS variable for a data colour, e.g. --los-a. */
export function colorVar(category: ColorCategory, key: string): string {
  return `--${category}-${key.toLowerCase()}`;
}

function cssVariables(theme: Theme): Record<string, string> {
  const ui = UI_PALETTES[theme];
  const vars: Record<string, string> = {
    "--bg": ui.bg,
    "--surface": ui.surface,
    "--border": ui.border,
    "--text": ui.text,
    "--text-muted": ui.textMuted,
    "--accent": ui.accent,
    "--problem": ui.problem,
  };
  const data = resolveColors(getColorSettings(), theme);
  for (const category of Object.keys(COLOR_CATEGORIES) as FixedColorCategory[]) {
    for (const [key, hex] of Object.entries(data[category])) vars[colorVar(category, key)] = hex;
  }
  return vars;
}

function apply() {
  const resolved = resolveTheme(mode, darkQuery.matches);
  const root = document.documentElement;
  root.dataset.theme = resolved;
  root.style.colorScheme = resolved;
  for (const [name, value] of Object.entries(cssVariables(resolved))) {
    root.style.setProperty(name, value);
  }
  listeners.forEach((l) => l());
}

export function setThemeMode(next: ThemeMode): void {
  mode = next;
  try {
    localStorage.setItem(STORAGE_KEY, next);
  } catch {
    // Not saved, but the switch still works for this session.
  }
  apply();
}

function applyIfChanged() {
  if (document.documentElement.dataset.theme !== resolveTheme(mode, darkQuery.matches)) apply();
}

darkQuery.addEventListener("change", apply);
// Fallback in case the WebView misses the media-query change event: the user changes the
// Windows theme outside the app, so re-check whenever the window gets focus back.
window.addEventListener("focus", applyIfChanged);
document.addEventListener("visibilitychange", applyIfChanged);
subscribeColors(apply);
apply();

const subscribe = (listener: () => void) => {
  listeners.add(listener);
  return () => listeners.delete(listener);
};

export function useThemeMode(): ThemeMode {
  return useSyncExternalStore(subscribe, () => mode);
}

/** The theme actually shown (light or dark), after resolving "system". */
export function useResolvedTheme(): Theme {
  return useSyncExternalStore(subscribe, () => resolveTheme(mode, darkQuery.matches));
}
