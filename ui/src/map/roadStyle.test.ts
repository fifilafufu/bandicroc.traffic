import { describe, expect, it } from "vitest";
import { kerbOpacity, kerbPx, lineFade, lineScale, metresPerPixel, pixelScale, tunnelColor } from "./roadStyle";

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

  it("draws kerbs at their real width, but never thinner than 1.5 pixels", () => {
    // Poznań, zoom 15: about 1.46 m per pixel.
    expect(metresPerPixel(15, 52.4)).toBeCloseTo(1.457, 2);
    expect(kerbPx(15, 52.4)).toBe(1.5);
    expect(kerbPx(20, 52.4)).toBeCloseTo(0.2 / metresPerPixel(20, 52.4), 6);
    expect(kerbPx(20, 52.4)).toBeGreaterThan(4);
  });

  it("fades tunnels towards the page", () => {
    expect(tunnelColor([100, 100, 100, 255], [200, 200, 200, 255])).toEqual([150, 150, 150, 255]);
  });
});
