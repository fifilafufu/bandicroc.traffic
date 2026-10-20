import Ajv2020 from "ajv/dist/2020";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { PROJECT_ROOT, flatten, loadLocale, read, sourceFiles } from "../i18n/testUtils";

const dir = join(PROJECT_ROOT, "data", "glossary");
const schema = JSON.parse(readFileSync(join(dir, "glossary.schema.json"), "utf8"));
const glossary = JSON.parse(readFileSync(join(dir, "terms.json"), "utf8"));
const terms: { id: string; related: string[] }[] = glossary.terms;
const ids = new Set(terms.map((t) => t.id));

describe("glossary", () => {
  it("matches the schema (every term complete in Polish and English)", () => {
    const validate = new Ajv2020({ allErrors: true }).compile(schema);
    const valid = validate(glossary);
    expect(validate.errors ?? [], "schema errors").toEqual([]);
    expect(valid).toBe(true);
  });

  it("has unique ids", () => {
    expect(ids.size).toBe(terms.length);
  });

  it("only links to related terms that exist", () => {
    const broken = terms.flatMap((t) => t.related.filter((r) => !ids.has(r)).map((r) => `${t.id} → ${r}`));
    expect(broken).toEqual([]);
  });

  it("uses the agreed LOS terminology: level of service (LOS) / poziom swobody ruchu (PSR)", () => {
    const los = glossary.terms.find((t: { id: string }) => t.id === "los");
    expect(los.term).toEqual({ pl: "Poziom swobody ruchu", en: "Level of service" });
    expect(los.abbr).toEqual({ pl: "PSR", en: "LOS" });
  });

  it("has an entry for every LOS level, linked from the LOS entry", () => {
    const los = glossary.terms.find((t: { id: string }) => t.id === "los");
    for (const level of ["A", "B", "C", "D", "E", "F"]) {
      const id = `los-${level.toLowerCase()}`;
      const entry = glossary.terms.find((t: { id: string }) => t.id === id);
      expect(entry, id).toBeDefined();
      expect(entry.losLevel).toBe(level);
      expect(entry.abbr).toEqual({ pl: `PSR ${level}`, en: `LOS ${level}` });
      expect(los.related).toContain(id);
    }
  });

  it("names every glossary level in both languages", () => {
    const levels = new Set(terms.map((t) => (t as unknown as { level: number }).level));
    for (const lang of ["pl", "en"]) {
      const keys = flatten(loadLocale(lang));
      for (const level of levels) expect(keys.has(`glossary.levels.${level}`), `${lang}: level ${level}`).toBe(true);
    }
  });

  it("every <Term id=...> used in the UI exists", () => {
    const used = new Set<string>();
    for (const file of sourceFiles("ui/src", [".tsx"])) {
      for (const m of read(file).matchAll(/<Term\s+id="([^"]+)"/g)) used.add(m[1]!);
    }
    expect(used.size).toBeGreaterThan(0);
    expect([...used].filter((id) => !ids.has(id))).toEqual([]);
  });
});
