import Ajv2020 from "ajv/dist/2020";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { PROJECT_ROOT, read, sourceFiles } from "../i18n/testUtils";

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

  it("every <Term id=...> used in the UI exists", () => {
    const used = new Set<string>();
    for (const file of sourceFiles("ui/src", [".tsx"])) {
      for (const m of read(file).matchAll(/<Term\s+id="([^"]+)"/g)) used.add(m[1]!);
    }
    expect(used.size).toBeGreaterThan(0);
    expect([...used].filter((id) => !ids.has(id))).toEqual([]);
  });
});
