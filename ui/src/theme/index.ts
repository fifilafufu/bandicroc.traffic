// Theme state: "system" follows Windows (light/dark), or the user picks one explicitly.
// The choice is remembered between sessions; the palette is applied as CSS custom properties.

import { useSyncExternalStore } from "react";
import { LOS_LEVELS, PALETTES, type ThemePalette } from "./palette";

export const THEME_MODES = ["system", "light", "dark"] as const;
export type ThemeMode = (typeof THEME_MODES)[number];
export type ResolvedTheme = "light" | "dark";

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

export function resolveTheme(m: ThemeMode, systemDark: boolean): ResolvedTheme {
  return m === "system" ? (systemDark ? "dark" : "light") : m;
}

function cssVariables(p: ThemePalette): Record<string, string> {
  const vars: Record<string, string> = {
    "--bg": p.bg,
    "--surface": p.surface,
    "--border": p.border,
    "--text": p.text,
    "--text-muted": p.textMuted,
    "--accent": p.accent,
  };
  LOS_LEVELS.forEach((level, i) => (vars[`--los-${level.toLowerCase()}`] = p.los[i]!));
  return vars;
}

function apply() {
  const resolved = resolveTheme(mode, darkQuery.matches);
  const root = document.documentElement;
  root.dataset.theme = resolved;
  root.style.colorScheme = resolved;
  for (const [name, value] of Object.entries(cssVariables(PALETTES[resolved]))) {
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
apply();

const subscribe = (listener: () => void) => {
  listeners.add(listener);
  return () => listeners.delete(listener);
};

export function useThemeMode(): ThemeMode {
  return useSyncExternalStore(subscribe, () => mode);
}
