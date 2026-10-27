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

/** Real kerb outline width; on screen never thinner than KERB_MIN_PX, so roads have a clear edge. */
export const KERB_M = 0.4;
export const KERB_MIN_PX = 2.5;

/** Ground metres per screen pixel (512-pixel tiles, as in MapLibre). */
export function metresPerPixel(zoom: number, latDeg: number): number {
  return (78_271.517 * Math.cos((latDeg * Math.PI) / 180)) / 2 ** zoom;
}

export function kerbPx(zoom: number, latDeg: number): number {
  return Math.max(KERB_MIN_PX, KERB_M / metresPerPixel(zoom, latDeg));
}

/** Markings appear between zoom 15.5 and 16.5 (at city scale they would only be noise). */
export const markingOpacity = (zoom: number) => ramp01(zoom - 15.5);

/** Markings are drawn at their real width but stay at least MARKING_MIN_PX wide: the extra
 *  pixels on each side of a line of `lineWidthM` metres. */
export const MARKING_MIN_PX = 1.3;
export function markingGrowPx(zoom: number, latDeg: number, lineWidthM: number): number {
  return Math.max(0, (MARKING_MIN_PX - lineWidthM / metresPerPixel(zoom, latDeg)) / 2);
}

/** Bridges and flyovers: a strong outline (1.5 × the kerb, at least 3 px) … */
export function bridgeKerbPx(zoom: number, latDeg: number): number {
  return Math.max(3, 1.5 * kerbPx(zoom, latDeg));
}

/** … and a fairly sharp drop shadow towards the lower right: 3 m (at least 3 px) away, blurred
 *  over only 0.8 m (at least 1.5 px) beyond the road. Higher levels cast it on everything below. */
export const SHADOW_OFFSET_M = 3;
export const SHADOW_SPREAD_M = 0.8;
export const SHADOW_MIN_SPREAD_PX = 1.5;
export function shadowGeometry(zoom: number, latDeg: number): { offsetPx: [number, number]; spreadPx: number } {
  const mpp = metresPerPixel(zoom, latDeg);
  const offset = Math.max(3, SHADOW_OFFSET_M / mpp);
  // Pixel offsets in map orientation: x east, y north; lower right = east and south.
  return { offsetPx: [offset * 0.6, -offset * 0.8], spreadPx: Math.max(SHADOW_MIN_SPREAD_PX, SHADOW_SPREAD_M / mpp) };
}

/** Darkness of the shadow in the middle (shared among its passes, fading outwards); darker on a
 *  dark page, where light shadows vanish. */
export const shadowAlpha = (dark: boolean) => (dark ? 0.55 : 0.3);

/** Flow arrows on the lanes: a faint map aid (not a road marking). */
export const ARROW_OPACITY = 0.28;

/** Depth of a level's first shadow pass: higher levels nearer, so their shadows also fall on the
 *  bridges below them. */
export const shadowDepth = (level: number) => 0.9 - 0.01 * Math.max(0, level);

/** Bridge outline: near-black on a light page; on a dark page (where black would vanish) the
 *  light text colour. */
export const BRIDGE_OUTLINE_LIGHT: Rgba = [28, 28, 30, 255];
export function bridgeKerbColor(dark: boolean, text: Rgba): Rgba {
  return dark ? text : BRIDGE_OUTLINE_LIGHT;
}

/** Tunnels: halfway between the road colour and the page, so they read as "below ground". */
export function tunnelColor(c: Rgba, bg: Rgba): Rgba {
  return [0, 1, 2].map((i) => Math.round((c[i]! + bg[i]!) / 2)).concat(c[3]) as Rgba;
}
