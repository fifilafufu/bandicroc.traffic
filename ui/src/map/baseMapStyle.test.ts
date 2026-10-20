import { describe, expect, it } from "vitest";
import { WATER_LINE_WIDTH_M, waterLineWidth, waterLineWidthAt } from "./baseMapStyle";
import { metresPerPixel } from "./roadStyle";

describe("water lines", () => {
  it("are drawn at their real width when zoomed in", () => {
    // Zoom 22 stop: 12 m river in pixels at Poznań's latitude.
    expect(waterLineWidthAt(52.4, "river", 22)).toBeCloseTo(12 / metresPerPixel(22, 52.4), 6);
    // Between the metric stops the base-2 curve stays metric: at zoom 17.5 it is the real width.
    const [z0, z1] = [13, 22];
    const [w0, w1] = [waterLineWidthAt(52.4, "river", z0), waterLineWidthAt(52.4, "river", z1)];
    const z = 17.5;
    const interpolated = w0 * (w1 / w0) ** ((z - z0) / (z1 - z0));
    expect(interpolated).toBeCloseTo(WATER_LINE_WIDTH_M.river / metresPerPixel(z, 52.4), 6);
  });

  it("stay visible at city scale and keep their order", () => {
    for (const zoom of [10, 13, 22]) {
      const [s, c, r] = (["stream", "canal", "river"] as const).map((k) => waterLineWidthAt(52.4, k, zoom));
      expect(s).toBeGreaterThan(0.3);
      expect(s).toBeLessThanOrEqual(c!);
      expect(c).toBeLessThanOrEqual(r!);
    }
    expect(waterLineWidth(52.4)[0]).toBe("interpolate");
  });
});
