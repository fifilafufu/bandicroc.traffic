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

/** Base map under the roads. */
export const LANDSCAPE_KEYS = ["water", "forest", "green"] as const;
export type LandscapeKey = (typeof LANDSCAPE_KEYS)[number];

/** Road surfaces in the detailed view: one asphalt colour for every road, the kerb outline and the
 *  two marking colours (which lines use which comes from the country profile). */
export const ROAD_SURFACE_KEYS = ["asphalt", "kerb", "markingWhite", "markingYellow"] as const;
export type RoadSurfaceKey = (typeof ROAD_SURFACE_KEYS)[number];

export const COLOR_CATEGORIES = {
  los: LOS_LEVELS,
  landscape: LANDSCAPE_KEYS,
  roadSurface: ROAD_SURFACE_KEYS,
} as const;
/** Categories with a fixed set of keys and preset colours. */
export type FixedColorCategory = keyof typeof COLOR_CATEGORIES;
/** Categories whose keys come from the country profile (road classes); defaults from the profile. */
export const PROFILE_COLOR_CATEGORIES = ["roadClass"] as const;
export type ProfileColorCategory = (typeof PROFILE_COLOR_CATEGORIES)[number];
export type ColorCategory = FixedColorCategory | ProfileColorCategory;

export const PRESET_IDS = ["default", "deuteranopia", "protanopia", "tritanopia"] as const;
export type PresetId = (typeof PRESET_IDS)[number];

/** Which simulated colour vision a preset is optimised for (used by the tests). */
export const PRESET_TARGET: Record<PresetId, "all" | "deuteranopia" | "protanopia" | "tritanopia"> = {
  default: "all",
  deuteranopia: "deuteranopia",
  protanopia: "protanopia",
  tritanopia: "tritanopia",
};

export type CategoryColors = { [C in FixedColorCategory]: Record<(typeof COLOR_CATEGORIES)[C][number], string> };

// Muted pastels under the roads, separated mainly by lightness so they work for every colour
// vision type (checked in palette.test.ts); every preset uses them, and they can be changed.
const LANDSCAPE: Record<Theme, Record<LandscapeKey, string>> = {
  light: { water: "#A9D3EA", forest: "#A8C999", green: "#D3E3B9" },
  dark: { water: "#15394A", forest: "#2F432D", green: "#262D21" },
};

// One neutral asphalt grey for every road when zoomed in (width shows the road's size); the kerb is
// darker in light mode and lighter in dark mode, so roads stand out on both (palette.test.ts).
const ROAD_SURFACE: Record<Theme, Record<RoadSurfaceKey, string>> = {
  light: { asphalt: "#8E9195", kerb: "#5A5D62", markingWhite: "#FFFFFF", markingYellow: "#F7D046" },
  dark: { asphalt: "#5E6064", kerb: "#A9ACB0", markingWhite: "#E9E9E6", markingYellow: "#E2B93B" },
};

const los = (colors: readonly string[]) =>
  Object.fromEntries(LOS_LEVELS.map((level, i) => [level, colors[i]!])) as Record<LosLevel, string>;

export const PRESETS: Record<PresetId, Record<Theme, CategoryColors>> = {
  default: {
    light: { landscape: LANDSCAPE.light, roadSurface: ROAD_SURFACE.light, los: los(["#1294D0", "#078487", "#766803", "#783601", "#740113", "#261869"]) },
    dark: { landscape: LANDSCAPE.dark, roadSurface: ROAD_SURFACE.dark, los: los(["#0B77A8", "#039599", "#B29E16", "#FC9C4E", "#FFB4A7", "#FFD0E8"]) },
  },
  deuteranopia: {
    light: { landscape: LANDSCAPE.light, roadSurface: ROAD_SURFACE.light, los: los(["#028FF3", "#8C5EC6", "#993392", "#8D0362", "#710233", "#580008"]) },
    dark: { landscape: LANDSCAPE.dark, roadSurface: ROAD_SURFACE.dark, los: los(["#0276AE", "#2487F1", "#AC8BF9", "#F88DED", "#FEAFD9", "#FED4C2"]) },
  },
  protanopia: {
    light: { landscape: LANDSCAPE.light, roadSurface: ROAD_SURFACE.light, los: los(["#1193D7", "#4D66E6", "#A11A9A", "#8D0362", "#77002F", "#481E00"]) },
    dark: { landscape: LANDSCAPE.dark, roadSurface: ROAD_SURFACE.dark, los: los(["#216DD5", "#CE5BB5", "#FD6AA9", "#FF94A7", "#FFB785", "#FFD4B9"]) },
  },
  tritanopia: {
    light: { landscape: LANDSCAPE.light, roadSurface: ROAD_SURFACE.light, los: los(["#2AA049", "#637E00", "#656102", "#6B3F01", "#74011A", "#550129"]) },
    dark: { landscape: LANDSCAPE.dark, roadSurface: ROAD_SURFACE.dark, los: los(["#057F64", "#6B931B", "#A9A123", "#FE9B50", "#FFB4A7", "#FDD3D3"]) },
  },
};
