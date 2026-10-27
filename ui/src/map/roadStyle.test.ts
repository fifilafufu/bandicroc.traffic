import { describe, expect, it } from "vitest";
import {
  bridgeKerbPx,
  kerbOpacity,
  kerbPx,
  lineFade,
  lineScale,
  markingGrowPx,
  markingOpacity,
  metresPerPixel,
  pixelScale,
  shadowDepth,
  shadowGeometry,
  tunnelColor,
} from "./roadStyle";

describe("road drawing rules", () => {
  it("shows simple lines at city scale and real roads close up", () => {
    expect(lineFade(12)).toBe(1);
    expect(lineFade(14)).toBe(1);
    expect(lineFade(15.5)).toBe(0);
    expect(lineScale(17)).toBe(0);
    expect(pixelScale(10)).toBe(0.35);
    expect(pixelScale(18)).toBe(2.5);
    // Smooth: no jumps while zooming in small steps.
    for (let z = 10; z < 18; z += 0.05) expect(Math.abs(lineScale(z + 0.05) - lineScale(z))).toBeLessThan(0.1);
  });

  it("brings in the kerb outline only when zoomed in", () => {
    expect(kerbOpacity(12)).toBe(0);
    expect(kerbOpacity(15)).toBe(1);
  });

  it("draws kerbs at their real width, but never thinner than 2.5 pixels", () => {
    // Poznań, zoom 15: about 1.46 m per pixel.
    expect(metresPerPixel(15, 52.4)).toBeCloseTo(1.457, 2);
    expect(kerbPx(15, 52.4)).toBe(2.5);
    expect(kerbPx(20, 52.4)).toBeCloseTo(0.4 / metresPerPixel(20, 52.4), 6);
    expect(kerbPx(20, 52.4)).toBeGreaterThan(4);
  });

  it("shows markings only close up, at least 1.3 pixels wide", () => {
    expect(markingOpacity(15)).toBe(0);
    expect(markingOpacity(17)).toBe(1);
    // A 12 cm line at zoom 16 (0.73 m per pixel) is widened to 1.3 px; at zoom 21 it is real size.
    const px16 = 0.12 / metresPerPixel(16, 52.4) + 2 * markingGrowPx(16, 52.4, 0.12);
    expect(px16).toBeCloseTo(1.3, 6);
    expect(markingGrowPx(21, 52.4, 0.12)).toBe(0);
  });

  it("draws bridges with a strong outline and a sharp shadow that keeps its size in metres", () => {
    expect(bridgeKerbPx(14, 52.4)).toBe(3.75);
    expect(bridgeKerbPx(21, 52.4)).toBeCloseTo(1.5 * kerbPx(21, 52.4), 6);
    const near = shadowGeometry(19, 52.4);
    expect(Math.hypot(...near.offsetPx)).toBeCloseTo(3 / metresPerPixel(19, 52.4), 6);
    // Little blur: under a metre beyond the road.
    expect(near.spreadPx).toBeCloseTo(0.8 / metresPerPixel(19, 52.4), 6);
    expect(shadowGeometry(14, 52.4).spreadPx).toBe(1.5);
    expect(near.offsetPx[0]).toBeGreaterThan(0);
    expect(near.offsetPx[1]).toBeLessThan(0); // south: map pixel offsets point north
    expect(Math.hypot(...shadowGeometry(12, 52.4).offsetPx)).toBe(3);
    expect(shadowDepth(2)).toBeLessThan(shadowDepth(1));
  });

  it("fades tunnels towards the page", () => {
    expect(tunnelColor([100, 100, 100, 255], [200, 200, 200, 255])).toEqual([150, 150, 150, 255]);
  });
});
