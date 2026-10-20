// Base map drawing rules (MapLibre style values), kept free of map code so they can be tested.

import { metresPerPixel } from "./roadStyle";

/** Typical widths of water drawn as a line (rivers too narrow to be mapped as water areas). */
export const WATER_LINE_WIDTH_M = { river: 12, canal: 8, stream: 2.5 } as const;
type WaterLineKind = keyof typeof WATER_LINE_WIDTH_M;

/** Never thinner than this, so small streams stay visible at city scale. */
const MIN_PX: Record<WaterLineKind, number> = { river: 1, canal: 0.8, stream: 0.4 };

/** MapLibre `line-width` for water lines: at least a hairline at city scale, the real width in
 *  metres from zoom 13 on (an exponential base-2 curve between two metric stops is exactly
 *  metric, because one zoom level halves the metres per pixel). */
export function waterLineWidth(latDeg: number): unknown[] {
  const kinds = Object.keys(WATER_LINE_WIDTH_M) as WaterLineKind[];
  const at = (zoom: number) => [
    "match",
    ["get", "c"],
    ...kinds.flatMap((k) => [k, Math.max(MIN_PX[k], WATER_LINE_WIDTH_M[k] / metresPerPixel(zoom, latDeg))]),
    1,
  ];
  return ["interpolate", ["exponential", 2], ["zoom"], 10, at(10), 13, at(13), 22, at(22)];
}

/** The width in pixels the expression gives for one kind at one of its stops (for tests). */
export function waterLineWidthAt(latDeg: number, kind: WaterLineKind, zoom: number): number {
  return Math.max(MIN_PX[kind], WATER_LINE_WIDTH_M[kind] / metresPerPixel(zoom, latDeg));
}
