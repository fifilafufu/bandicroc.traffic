import { describe, expect, it } from "vitest";
import { flatten, loadLocale, read, sourceFiles } from "./testUtils";

const pl = flatten(loadLocale("pl"));
const en = flatten(loadLocale("en"));
const locales = { pl, en };

// {{variables}} and <tags> (rich-text components in <Trans>) must match between languages.
const placeholders = (text: string) =>
  [...text.matchAll(/\{\{\s*(\w+)|<(\/?\w+)>/g)].map((m) => m[1] ?? m[2]).sort();

describe("translation files", () => {
  it("have exactly the same keys in Polish and English", () => {
    expect([...pl.keys()].filter((k) => !en.has(k)), "keys missing in en.json").toEqual([]);
    expect([...en.keys()].filter((k) => !pl.has(k)), "keys missing in pl.json").toEqual([]);
  });

  it("have no empty texts", () => {
    for (const [lang, entries] of Object.entries(locales)) {
      const empty = [...entries].filter(([, v]) => v.trim() === "").map(([k]) => k);
      expect(empty, `empty texts in ${lang}.json`).toEqual([]);
    }
  });

  it("use the same {{placeholders}} and <tags> in both languages", () => {
    const mismatched = [...pl.keys()].filter(
      (k) => en.has(k) && placeholders(pl.get(k)!).join() !== placeholders(en.get(k)!).join(),
    );
    expect(mismatched).toEqual([]);
  });
});

// A key is dot-separated identifiers, e.g. "core.info" (so prose like Message::new("...") in docs is skipped).
const KEY = "[A-Za-z][\\w-]*(?:\\.[\\w-]+)+";

describe("keys used in code", () => {
  function expectKeysExist(keys: Set<string>, source: string) {
    for (const [lang, entries] of Object.entries(locales)) {
      const missing = [...keys].filter((k) => !entries.has(k));
      expect(missing, `${source} keys missing in ${lang}.json`).toEqual([]);
    }
  }

  it("Rust Message::new(...) keys exist in both languages", () => {
    const keys = new Set<string>();
    for (const file of [...sourceFiles("crates", [".rs"]), ...sourceFiles("src-tauri/src", [".rs"])]) {
      for (const m of read(file).matchAll(new RegExp(`Message::new\\(\\s*"(${KEY})"`, "g"))) {
        // Keys inside the tm-msg crate's own tests are examples, not real messages.
        if (!m[1]!.startsWith("test.")) keys.add(m[1]!);
      }
    }
    expect(keys.size).toBeGreaterThan(0);
    expectKeysExist(keys, "Rust");
  });

  it("UI t(...), msg(...) and <Trans i18nKey=...> keys exist in both languages", () => {
    const keys = new Set<string>();
    const appFiles = sourceFiles("ui/src", [".ts", ".tsx"]).filter((f) => !/\.test\.tsx?$|testUtils/.test(f));
    for (const file of appFiles) {
      const pattern = new RegExp(`\\b(?:t|msg)\\(\\s*["'](${KEY})["']|i18nKey="(${KEY})"`, "g");
      for (const m of read(file).matchAll(pattern)) {
        keys.add((m[1] ?? m[2])!);
      }
    }
    expect(keys.size).toBeGreaterThan(0);
    expectKeysExist(keys, "UI");
  });
});
