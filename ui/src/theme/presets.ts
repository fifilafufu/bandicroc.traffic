// User-customisable colour categories and the built-in presets.
//
// Each step that introduces a new kind of coloured data adds its category here (road classes
// in 1.2, zones in 1.3, particles by origin and mode in 4.4); presets.test.ts then checks it
// automatically for every preset and theme.
//
// LOS presets: lightness changes steadily from A to F (darker in light mode, brighter in dark
// mode) and hue follows an ordered path, so the scale reads as calm → alarming for everyone.
// - default:      blue → teal → olive → brown → red → violet; distinguishable under all three
//                 deficiencies (ΔE ≥ 10).
// - deuteranopia, protanopia: blue → violet → magenta → red → brown/peach, no green or teal
//                 (ΔE ≥ 15 under the target deficiency, and better than the default preset).
// - tritanopia:   green → olive/yellow → orange → red, avoiding blue/yellow pairs (ΔE ≥ 15).
// Values were found by a search over hue paths with fixed lightness steps; see decision D21.

import type { Theme } from "./palette";

export const LOS_LEVELS = ["A", "B", "C", "D", "E", "F"] as const;
export type LosLevel = (typeof LOS_LEVELS)[number];

export const COLOR_CATEGORIES = {
  los: LOS_LEVELS,
} as const;
export type ColorCategory = keyof typeof COLOR_CATEGORIES;

export const PRESET_IDS = ["default", "deuteranopia", "protanopia", "tritanopia"] as const;
export type PresetId = (typeof PRESET_IDS)[number];

/** Which simulated colour vision a preset is optimised for (used by the tests). */
export const PRESET_TARGET: Record<PresetId, "all" | "deuteranopia" | "protanopia" | "tritanopia"> = {
  default: "all",
  deuteranopia: "deuteranopia",
  protanopia: "protanopia",
  tritanopia: "tritanopia",
};

export type CategoryColors = { [C in ColorCategory]: Record<(typeof COLOR_CATEGORIES)[C][number], string> };

const los = (colors: readonly string[]) =>
  Object.fromEntries(LOS_LEVELS.map((level, i) => [level, colors[i]!])) as Record<LosLevel, string>;

export const PRESETS: Record<PresetId, Record<Theme, CategoryColors>> = {
  default: {
    light: { los: los(["#1294D0", "#078487", "#766803", "#783601", "#740113", "#261869"]) },
    dark: { los: los(["#0B77A8", "#039599", "#B29E16", "#FC9C4E", "#FFB4A7", "#FFD0E8"]) },
  },
  deuteranopia: {
    light: { los: los(["#028FF3", "#8C5EC6", "#993392", "#8D0362", "#710233", "#580008"]) },
    dark: { los: los(["#0276AE", "#2487F1", "#AC8BF9", "#F88DED", "#FEAFD9", "#FED4C2"]) },
  },
  protanopia: {
    light: { los: los(["#1193D7", "#4D66E6", "#A11A9A", "#8D0362", "#77002F", "#481E00"]) },
    dark: { los: los(["#216DD5", "#CE5BB5", "#FD6AA9", "#FF94A7", "#FFB785", "#FFD4B9"]) },
  },
  tritanopia: {
    light: { los: los(["#2AA049", "#637E00", "#656102", "#6B3F01", "#74011A", "#550129"]) },
    dark: { los: los(["#057F64", "#6B931B", "#A9A123", "#FE9B50", "#FFB4A7", "#FDD3D3"]) },
  },
};
