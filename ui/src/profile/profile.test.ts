import { readFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { PROJECT_ROOT, flatten, loadLocale } from "../i18n/testUtils";
import { contrastRatio, hexToLinear, linearToLab } from "../theme/color";
import { UI_PALETTES } from "../theme/palette";

const profile = JSON.parse(readFileSync(join(PROJECT_ROOT, "data", "profiles", "pl.json"), "utf8"));
const glossary = JSON.parse(readFileSync(join(PROJECT_ROOT, "data", "glossary", "terms.json"), "utf8"));
const glossaryIds = new Set(glossary.terms.map((t: { id: string }) => t.id));
const locales = { pl: flatten(loadLocale("pl")), en: flatten(loadLocale("en")) };

describe("Polish profile in the UI", () => {
  it("has a glossary entry for every road class (shown when clicking the class code)", () => {
    for (const c of profile.roadClasses) {
      expect(glossaryIds.has(`class-${profile.id}-${c.key.toLowerCase()}`), c.key).toBe(true);
    }
  });

  it("names every parameter group, status and mode in both languages", () => {
    const statuses = new Set(Object.values(profile.parameters).map((p) => (p as { status: string }).status));
    const modes = new Set(profile.roadClasses.flatMap((c: { modes: string[] }) => c.modes));
    for (const [lang, keys] of Object.entries(locales)) {
      for (const group of Object.keys(profile.parameters)) {
        expect(keys.has(`profile.parameters.${group}`), `${lang}: parameter ${group}`).toBe(true);
      }
      for (const status of statuses) expect(keys.has(`profile.status.${status}`), `${lang}: ${status}`).toBe(true);
      for (const mode of modes) expect(keys.has(`modes.${mode}`), `${lang}: mode ${mode}`).toBe(true);
    }
  });

  it("has map greys that are visible and ordered by class in both themes", () => {
    for (const theme of ["light", "dark"] as const) {
      const bg = UI_PALETTES[theme].bg;
      const lightness = profile.roadClasses.map((c: { key: string; display: { color: Record<string, string> } }) => {
        const hex = c.display.color[theme]!;
        expect(contrastRatio(hex, bg), `${theme} ${c.key} vs background`).toBeGreaterThanOrEqual(1.4);
        return linearToLab(hexToLinear(hex))[0];
      });
      for (let i = 1; i < lightness.length; i++) {
        // Higher classes stand out more: darker in light mode, lighter in dark mode.
        if (theme === "light") expect(lightness[i]!).toBeGreaterThan(lightness[i - 1]!);
        else expect(lightness[i]!).toBeLessThan(lightness[i - 1]!);
      }
    }
  });

  it("gives every parameter group sources that exist", () => {
    const sourceIds = new Set(profile.sources.map((s: { id: string }) => s.id));
    for (const [group, info] of Object.entries(profile.parameters)) {
      for (const s of (info as { sources: string[] }).sources) expect(sourceIds.has(s), `${group} → ${s}`).toBe(true);
    }
  });
});
