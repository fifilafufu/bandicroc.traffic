// Level of service from the V/C ratio, using the thresholds of the active country profile.
// A level applies when V/C is at most its upper bound (checked from A upwards); F is above E.

import { formatNumber } from "./i18n/format";
import type { Language } from "./i18n/language";
import type { LosBoundedLevel } from "./profile";
import { LOS_LEVELS, type LosLevel } from "./theme/presets";

export type LosUpperBounds = Record<LosBoundedLevel, number>;

export interface LosRange {
  level: LosLevel;
  /** Exclusive lower bound (undefined for A). */
  min?: number;
  /** Inclusive upper bound (undefined for F). */
  max?: number;
}

export function losRanges(bounds: LosUpperBounds): LosRange[] {
  let previous: number | undefined;
  return LOS_LEVELS.map((level) => {
    const max = level === "F" ? undefined : bounds[level];
    const range: LosRange = { level, min: previous, max };
    previous = max;
    return range;
  });
}

export function losForVc(vc: number, bounds: LosUpperBounds): LosLevel {
  for (const level of LOS_LEVELS) {
    if (level === "F" || vc <= bounds[level]) return level;
  }
  return "F";
}

/** "≤ 0,60", "0,60–0,70", "> 1,00" in the given language. */
export function formatLosRange(range: LosRange, lang: Language): string {
  const f = (v: number) => formatNumber(v, lang, 2);
  if (range.min === undefined && range.max !== undefined) return `≤ ${f(range.max)}`;
  if (range.max === undefined && range.min !== undefined) return `> ${f(range.min)}`;
  return `${f(range.min ?? 0)}–${f(range.max ?? 0)}`;
}
