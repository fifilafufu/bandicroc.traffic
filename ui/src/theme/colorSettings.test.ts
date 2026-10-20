import { describe, expect, it } from "vitest";
import {
  DEFAULT_COLOR_SETTINGS,
  normalizeHex,
  parseColorSettings,
  resolveColors,
  withOverride,
  type ColorSettings,
} from "./colorSettings";
import { PRESETS } from "./presets";

describe("stored colour settings", () => {
  it("fall back to defaults when missing or broken", () => {
    expect(parseColorSettings(null)).toEqual(DEFAULT_COLOR_SETTINGS);
    expect(parseColorSettings("{not json")).toEqual(DEFAULT_COLOR_SETTINGS);
    expect(parseColorSettings("42")).toEqual(DEFAULT_COLOR_SETTINGS);
  });

  it("keep valid values and drop invalid ones", () => {
    const parsed = parseColorSettings(
      JSON.stringify({
        preset: "deuteranopia",
        overrides: {
          light: { los: { A: "#123abc", B: "red", Z: "#000000" }, unknownCategory: { x: "#000000" } },
          dark: "nonsense",
        },
      }),
    );
    expect(parsed.preset).toBe("deuteranopia");
    expect(parsed.overrides.light).toEqual({ los: { A: "#123ABC" } });
    expect(parsed.overrides.dark).toEqual({});
  });

  it("ignore an unknown preset", () => {
    expect(parseColorSettings(JSON.stringify({ preset: "rainbow" })).preset).toBe("default");
  });
});

describe("resolving colours", () => {
  it("uses the preset, with custom colours on top, per theme", () => {
    let s: ColorSettings = { ...DEFAULT_COLOR_SETTINGS, preset: "protanopia" };
    s = withOverride(s, "light", "los", "F", "#000000");
    const light = resolveColors(s, "light");
    const dark = resolveColors(s, "dark");
    expect(light.los.F).toBe("#000000");
    expect(light.los.A).toBe(PRESETS.protanopia.light.los.A);
    expect(dark.los.F).toBe(PRESETS.protanopia.dark.los.F);
  });

  it("removes a custom colour on reset", () => {
    const s = withOverride(withOverride(DEFAULT_COLOR_SETTINGS, "dark", "los", "C", "#ABCDEF"), "dark", "los", "C", null);
    expect(s.overrides.dark).toEqual({});
    expect(resolveColors(s, "dark").los.C).toBe(PRESETS.default.dark.los.C);
  });
});

it("normalises typed hex codes", () => {
  expect(normalizeHex("1294d0")).toBe("#1294D0");
  expect(normalizeHex(" #abcdef ")).toBe("#ABCDEF");
  expect(normalizeHex("#12345")).toBeNull();
  expect(normalizeHex("blue")).toBeNull();
});
