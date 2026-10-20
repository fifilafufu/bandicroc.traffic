// Road class colours for the map: the profile's default per theme, or the user's custom colour.

import type { Profile } from "../profile";
import type { ColorSettings } from "./colorSettings";
import type { Theme } from "./palette";

export function roadClassColor(profile: Profile, settings: ColorSettings, theme: Theme, classKey: string): string {
  const custom = settings.overrides[theme].roadClass?.[classKey];
  const cls = profile.roadClasses.find((c) => c.key === classKey);
  return custom ?? cls?.display.color[theme] ?? "#888888";
}

/** Colours by class index (profile order), as RGBA arrays for the map layer. */
export function roadClassRgba(profile: Profile, settings: ColorSettings, theme: Theme): [number, number, number, number][] {
  return profile.roadClasses.map((c) => hexToRgba(roadClassColor(profile, settings, theme, c.key)));
}

export function hexToRgba(hex: string, alpha = 255): [number, number, number, number] {
  const n = parseInt(hex.slice(1), 16);
  return [(n >> 16) & 255, (n >> 8) & 255, n & 255, alpha];
}
