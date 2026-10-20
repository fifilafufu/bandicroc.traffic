import { describe, expect, it } from "vitest";
import { CVD_SIMULATIONS, contrastRatio, deltaE, hexToLinear, linearToLab, simulate } from "./color";
import { LOS_ENCODING } from "./encoding";
import { THEMES, UI_PALETTES } from "./palette";
import { LOS_LEVELS, PRESETS, PRESET_IDS, PRESET_TARGET } from "./presets";
import { flatten, loadLocale } from "../i18n/testUtils";

// LOS colours are drawn as lines (non-text graphics): WCAG 2.1 asks for 3:1 against the background.
const MIN_GRAPHIC_CONTRAST = 3;
// Body and muted text: WCAG AA for normal-size text.
const MIN_TEXT_CONTRAST = 4.5;
// Minimum CIE76 difference between any two LOS colours: default preset under every vision type,
// colour-blind presets under normal vision and their target deficiency.
const MIN_DELTA_E_DEFAULT = 10;
const MIN_DELTA_E_TARGETED = 15;

function minPairDeltaE(colors: readonly string[], vision: string): { value: number; pair: string } {
  const labs = colors.map((c) => linearToLab(simulate(hexToLinear(c), CVD_SIMULATIONS[vision]!)));
  let best = { value: Infinity, pair: "" };
  for (let i = 0; i < labs.length; i++) {
    for (let j = i + 1; j < labs.length; j++) {
      const d = deltaE(labs[i]!, labs[j]!);
      if (d < best.value) best = { value: d, pair: `${LOS_LEVELS[i]}–${LOS_LEVELS[j]}` };
    }
  }
  return best;
}

describe("interface colours", () => {
  for (const theme of THEMES) {
    it(`${theme}: text is readable on background and surfaces`, () => {
      const p = UI_PALETTES[theme];
      for (const text of [p.text, p.textMuted]) {
        for (const background of [p.bg, p.surface]) {
          expect(contrastRatio(text, background), `${text} on ${background}`).toBeGreaterThanOrEqual(MIN_TEXT_CONTRAST);
        }
      }
    });
  }
});

for (const preset of PRESET_IDS) {
  for (const theme of THEMES) {
    describe(`LOS colours: ${preset} preset, ${theme} theme`, () => {
      const colors = LOS_LEVELS.map((level) => PRESETS[preset][theme].los[level]);
      const bg = UI_PALETTES[theme].bg;

      it(`have at least ${MIN_GRAPHIC_CONTRAST}:1 contrast with the background`, () => {
        expect(colors.filter((c) => contrastRatio(c, bg) < MIN_GRAPHIC_CONTRAST)).toEqual([]);
      });

      it("change lightness steadily from A to F (order readable without hue)", () => {
        const lightness = colors.map((c) => linearToLab(hexToLinear(c))[0]);
        for (let i = 1; i < lightness.length; i++) {
          if (theme === "light") expect(lightness[i]!).toBeLessThan(lightness[i - 1]!);
          else expect(lightness[i]!).toBeGreaterThan(lightness[i - 1]!);
        }
      });

      const target = PRESET_TARGET[preset];
      const checks: [string, number][] =
        target === "all"
          ? Object.keys(CVD_SIMULATIONS).map((v) => [v, MIN_DELTA_E_DEFAULT])
          : [
              ["normal", MIN_DELTA_E_TARGETED],
              [target, MIN_DELTA_E_TARGETED],
            ];
      for (const [vision, min] of checks) {
        it(`stay distinguishable with ${vision} vision (ΔE ≥ ${min})`, () => {
          const { value, pair } = minPairDeltaE(colors, vision);
          expect(value, `closest pair ${pair}`).toBeGreaterThanOrEqual(min);
        });
      }

      if (target !== "all") {
        it(`separate colours better than the default preset for ${target}`, () => {
          const defaults = LOS_LEVELS.map((level) => PRESETS.default[theme].los[level]);
          expect(minPairDeltaE(colors, target).value).toBeGreaterThan(minPairDeltaE(defaults, target).value);
        });
      }
    });
  }
}

describe("congestion is not shown by colour alone", () => {
  it("line width grows clearly from A to F", () => {
    const widths = LOS_LEVELS.map((l) => LOS_ENCODING[l].widthFactor);
    for (let i = 1; i < widths.length; i++) expect(widths[i]! / widths[i - 1]!).toBeGreaterThanOrEqual(1.2);
  });

  it("gaps shrink towards solid lines as traffic gets heavier", () => {
    const gapShare = LOS_LEVELS.map((l) => {
      const dash = LOS_ENCODING[l].dash;
      return dash ? dash[1] / (dash[0] + dash[1]) : 0;
    });
    for (let i = 1; i < gapShare.length; i++) expect(gapShare[i]!).toBeLessThanOrEqual(gapShare[i - 1]!);
    expect(gapShare[gapShare.length - 1]).toBe(0);
  });
});

it("every preset has a name and description in both languages", () => {
  for (const lang of ["pl", "en"]) {
    const keys = flatten(loadLocale(lang));
    for (const id of PRESET_IDS) {
      expect(keys.has(`settings.colors.presets.${id}.name`), `${lang}: ${id}.name`).toBe(true);
      expect(keys.has(`settings.colors.presets.${id}.description`), `${lang}: ${id}.description`).toBe(true);
    }
  }
});

it("the colour maths matches known values", () => {
  expect(contrastRatio("#000000", "#FFFFFF")).toBeCloseTo(21, 5);
  expect(linearToLab(hexToLinear("#FFFFFF"))[0]).toBeCloseTo(100, 1);
});
