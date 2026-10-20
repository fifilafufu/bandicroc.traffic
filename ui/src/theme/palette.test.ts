import { describe, expect, it } from "vitest";
import { CVD_SIMULATIONS, contrastRatio, deltaE, hexToLinear, linearToLab, simulate } from "./color";
import { LOS_LEVELS, PALETTES } from "./palette";

// Minimum CIE76 difference between any two LOS colours, for every type of colour vision.
const MIN_DELTA_E = 10;
// LOS colours are drawn as lines (non-text graphics): WCAG 2.1 asks for 3:1 against the background.
const MIN_GRAPHIC_CONTRAST = 3;
// Body and muted text: WCAG AA for normal-size text.
const MIN_TEXT_CONTRAST = 4.5;

for (const [name, p] of Object.entries(PALETTES)) {
  describe(`${name} theme`, () => {
    it("has one LOS colour per level", () => {
      expect(p.los).toHaveLength(LOS_LEVELS.length);
    });

    it(`LOS colours have at least ${MIN_GRAPHIC_CONTRAST}:1 contrast with the background`, () => {
      const low = p.los.filter((c) => contrastRatio(c, p.bg) < MIN_GRAPHIC_CONTRAST);
      expect(low).toEqual([]);
    });

    it("text is readable on background and surfaces", () => {
      for (const text of [p.text, p.textMuted]) {
        for (const background of [p.bg, p.surface]) {
          expect(contrastRatio(text, background), `${text} on ${background}`).toBeGreaterThanOrEqual(MIN_TEXT_CONTRAST);
        }
      }
    });

    for (const [vision, matrix] of Object.entries(CVD_SIMULATIONS)) {
      it(`LOS colours stay distinguishable with ${vision} vision`, () => {
        const labs = p.los.map((c) => linearToLab(simulate(hexToLinear(c), matrix)));
        const tooClose: string[] = [];
        for (let i = 0; i < labs.length; i++) {
          for (let j = i + 1; j < labs.length; j++) {
            const d = deltaE(labs[i]!, labs[j]!);
            if (d < MIN_DELTA_E) tooClose.push(`${LOS_LEVELS[i]}–${LOS_LEVELS[j]}: ΔE ${d.toFixed(1)}`);
          }
        }
        expect(tooClose).toEqual([]);
      });
    }
  });
}

it("the colour maths matches known values", () => {
  expect(contrastRatio("#000000", "#FFFFFF")).toBeCloseTo(21, 5);
  expect(linearToLab(hexToLinear("#FFFFFF"))[0]).toBeCloseTo(100, 1);
});
