import Ajv2020 from "ajv/dist/2020";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { PROJECT_ROOT } from "./i18n/testUtils";
import { formatLosRange, losForVc, losRanges } from "./los";

const bounds = { A: 0.6, B: 0.7, C: 0.8, D: 0.9, E: 1.0 };
const plain = (s: string) => s.replace(/[  ]/g, " ");

describe("LOS from V/C", () => {
  it("uses inclusive upper bounds, F above E", () => {
    expect(losForVc(0, bounds)).toBe("A");
    expect(losForVc(0.6, bounds)).toBe("A");
    expect(losForVc(0.6001, bounds)).toBe("B");
    expect(losForVc(0.85, bounds)).toBe("D");
    expect(losForVc(1.0, bounds)).toBe("E");
    expect(losForVc(1.0001, bounds)).toBe("F");
    expect(losForVc(3, bounds)).toBe("F");
  });

  it("lists contiguous ranges for the legend", () => {
    expect(losRanges(bounds)).toEqual([
      { level: "A", min: undefined, max: 0.6 },
      { level: "B", min: 0.6, max: 0.7 },
      { level: "C", min: 0.7, max: 0.8 },
      { level: "D", min: 0.8, max: 0.9 },
      { level: "E", min: 0.9, max: 1.0 },
      { level: "F", min: 1.0, max: undefined },
    ]);
  });

  it("formats ranges per language", () => {
    const [a, b, , , , f] = losRanges(bounds);
    expect(plain(formatLosRange(a!, "pl"))).toBe("≤ 0,60");
    expect(formatLosRange(b!, "en")).toBe("0.60–0.70");
    expect(plain(formatLosRange(f!, "pl"))).toBe("> 1,00");
  });
});

describe("country profiles", () => {
  const dir = join(PROJECT_ROOT, "data", "profiles");
  const schema = JSON.parse(readFileSync(join(dir, "profile.schema.json"), "utf8"));
  for (const id of ["pl"]) {
    const profile = JSON.parse(readFileSync(join(dir, `${id}.json`), "utf8"));

    it(`${id}: matches the schema`, () => {
      const validate = new Ajv2020({ allErrors: true }).compile(schema);
      validate(profile);
      expect(validate.errors ?? []).toEqual([]);
    });

    it(`${id}: LOS bounds increase from A to E`, () => {
      const values = ["A", "B", "C", "D", "E"].map((l) => profile.los.upperBounds[l] as number);
      for (let i = 1; i < values.length; i++) expect(values[i]!).toBeGreaterThan(values[i - 1]!);
    });
  }
});
