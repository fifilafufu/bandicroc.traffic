// Road drawing rules, kept free of map/GPU code so they can be tested.
//
// The road surfaces come from Rust at their real size (lanes × lane width, rounded junctions,
// tapers). At city scale every road is widened by a few pixels per class, which gives the simple
// line style; this fades out as you zoom in, leaving the real roads with a thin kerb outline.
// Zooming only changes these few numbers, never the GPU buffers, so it stays smooth on weak PCs.

export type Rgba = [number, number, number, number];

const ramp01 = (x: number) => Math.min(1, Math.max(0, x));

/** City-scale line width multiplier: ~0.4× the profile width for a whole city, 2.5× close up. */
export function pixelScale(zoom: number): number {
  return Math.min(2.5, Math.max(0.35, 2 ** ((zoom - 13) / 1.5)));
}

/** The line style fades out between zoom 14 and 15.5, leaving the real road size. */
export const lineFade = (zoom: number) => ramp01((15.5 - zoom) / 1.5);

/** Extra half width in pixels per unit of the profile's `widthPx`, at this zoom. */
export const lineScale = (zoom: number) => pixelScale(zoom) * lineFade(zoom);

/** The kerb outline fades in between zoom 13 and 14.5. */
export const kerbOpacity = (zoom: number) => ramp01((zoom - 13) / 1.5);

/** Real kerb outline width; on screen never thinner than KERB_MIN_PX, so roads stay clearly outlined. */
export const KERB_M = 0.2;
export const KERB_MIN_PX = 1.5;

/** Ground metres per screen pixel (512-pixel tiles, as in MapLibre). */
export function metresPerPixel(zoom: number, latDeg: number): number {
  return (78_271.517 * Math.cos((latDeg * Math.PI) / 180)) / 2 ** zoom;
}

export function kerbPx(zoom: number, latDeg: number): number {
  return Math.max(KERB_MIN_PX, KERB_M / metresPerPixel(zoom, latDeg));
}

/** Tunnels: halfway between the road colour and the page, so they read as "below ground". */
export function tunnelColor(c: Rgba, bg: Rgba): Rgba {
  return [0, 1, 2].map((i) => Math.round((c[i]! + bg[i]!) / 2)).concat(c[3]) as Rgba;
}
