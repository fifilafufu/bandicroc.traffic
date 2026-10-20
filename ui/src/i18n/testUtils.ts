// Helpers shared by the i18n tests (Node only, never imported by the app).

import { readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

export const PROJECT_ROOT = fileURLToPath(new URL("../../../", import.meta.url));

export type LocaleTree = { [key: string]: string | LocaleTree };

export function loadLocale(lang: string): LocaleTree {
  return JSON.parse(readFileSync(join(PROJECT_ROOT, "data", "i18n", `${lang}.json`), "utf8"));
}

/** Flattens {"a": {"b": "x"}} into {"a.b": "x"}. */
export function flatten(tree: LocaleTree, prefix = ""): Map<string, string> {
  const out = new Map<string, string>();
  for (const [k, v] of Object.entries(tree)) {
    const key = prefix ? `${prefix}.${k}` : k;
    if (typeof v === "string") out.set(key, v);
    else for (const [ik, iv] of flatten(v, key)) out.set(ik, iv);
  }
  return out;
}

/** All files under `dir` (relative to the project root) with one of the given extensions. */
export function sourceFiles(dir: string, extensions: string[]): string[] {
  const base = join(PROJECT_ROOT, dir);
  return readdirSync(base, { recursive: true, encoding: "utf8" })
    .filter((f) => extensions.some((e) => f.endsWith(e)))
    .filter((f) => !f.includes("node_modules") && !f.includes("target"))
    .map((f) => join(base, f));
}

export function read(file: string): string {
  return readFileSync(file, "utf8");
}
