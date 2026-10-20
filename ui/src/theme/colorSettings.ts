// Colour settings: a preset plus per-theme overrides chosen with the colour picker.
// Pure functions only (no storage, no DOM), so they are easy to test.

import { THEMES, type Theme } from "./palette";
import {
  COLOR_CATEGORIES,
  PRESETS,
  PRESET_IDS,
  PROFILE_COLOR_CATEGORIES,
  type CategoryColors,
  type ColorCategory,
  type FixedColorCategory,
  type PresetId,
} from "./presets";

/** Keys of profile categories (road class codes such as "GP"). */
const PROFILE_KEY = /^[A-Za-z0-9]{1,8}$/;

export type Overrides = Partial<Record<ColorCategory, Record<string, string>>>;

export interface ColorSettings {
  preset: PresetId;
  /** Custom colours per theme; anything not overridden comes from the preset. */
  overrides: Record<Theme, Overrides>;
}

export const DEFAULT_COLOR_SETTINGS: ColorSettings = {
  preset: "default",
  overrides: { light: {}, dark: {} },
};

const HEX = /^#[0-9A-F]{6}$/i;

export function isHexColor(value: unknown): value is string {
  return typeof value === "string" && HEX.test(value);
}

export function normalizeHex(value: string): string | null {
  const v = value.trim();
  const withHash = v.startsWith("#") ? v : `#${v}`;
  return isHexColor(withHash) ? withHash.toUpperCase() : null;
}

/** Reads stored settings; anything invalid or unknown is dropped, so bad data never breaks the app. */
export function parseColorSettings(raw: string | null): ColorSettings {
  if (!raw) return DEFAULT_COLOR_SETTINGS;
  let data: unknown;
  try {
    data = JSON.parse(raw);
  } catch {
    return DEFAULT_COLOR_SETTINGS;
  }
  if (typeof data !== "object" || data === null) return DEFAULT_COLOR_SETTINGS;
  const obj = data as { preset?: unknown; overrides?: unknown };
  const preset = (PRESET_IDS as readonly unknown[]).includes(obj.preset) ? (obj.preset as PresetId) : "default";

  const overrides: Record<Theme, Overrides> = { light: {}, dark: {} };
  const rawOverrides = (typeof obj.overrides === "object" && obj.overrides) as Record<string, unknown> | false;
  for (const theme of THEMES) {
    const perTheme = rawOverrides && rawOverrides[theme];
    if (typeof perTheme !== "object" || perTheme === null) continue;
    const categories: ColorCategory[] = [...(Object.keys(COLOR_CATEGORIES) as FixedColorCategory[]), ...PROFILE_COLOR_CATEGORIES];
    for (const category of categories) {
      const perCategory = (perTheme as Record<string, unknown>)[category];
      if (typeof perCategory !== "object" || perCategory === null) continue;
      const keyOk = (k: string) =>
        category in COLOR_CATEGORIES ? (COLOR_CATEGORIES[category as FixedColorCategory] as readonly string[]).includes(k) : PROFILE_KEY.test(k);
      const valid = Object.entries(perCategory).filter(([k, v]) => keyOk(k) && isHexColor(v));
      if (valid.length > 0) {
        overrides[theme][category] = Object.fromEntries(valid.map(([k, v]) => [k, (v as string).toUpperCase()]));
      }
    }
  }
  return { preset, overrides };
}

/** The colours actually in use for a theme: preset values with the user's overrides on top. */
export function resolveColors(settings: ColorSettings, theme: Theme): CategoryColors {
  const base = PRESETS[settings.preset][theme];
  const result = {} as Record<string, Record<string, string>>;
  for (const category of Object.keys(COLOR_CATEGORIES) as FixedColorCategory[]) {
    result[category] = { ...base[category], ...settings.overrides[theme][category] };
  }
  return result as CategoryColors;
}

export function withOverride(
  settings: ColorSettings,
  theme: Theme,
  category: ColorCategory,
  key: string,
  hex: string | null,
): ColorSettings {
  const current = { ...settings.overrides[theme][category] };
  if (hex === null) delete current[key];
  else current[key] = hex.toUpperCase();
  const perTheme: Overrides = { ...settings.overrides[theme], [category]: current };
  if (Object.keys(current).length === 0) delete perTheme[category];
  return { ...settings, overrides: { ...settings.overrides, [theme]: perTheme } };
}
