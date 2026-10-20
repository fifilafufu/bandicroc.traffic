import { expect, it } from "vitest";
import { flatten, loadLocale } from "../i18n/testUtils";

// The road info card builds these keys from values sent by Rust (network.rs).
const SPEED_SOURCES = ["maxspeedTag", "zoneCode", "classDefault"];
const AREAS = ["urban", "rural"];
const CLASS_SOURCES = ["officialTag", "roadNumber", "category", "osmType", "ramp"];
const UPGRADES = ["lanes", "routeContinuity"];

it("names every speed source, area and classification reason in both languages", () => {
  for (const lang of ["pl", "en"]) {
    const keys = flatten(loadLocale(lang));
    for (const s of SPEED_SOURCES) expect(keys.has(`roadInfo.speedSource.${s}`), `${lang}: ${s}`).toBe(true);
    for (const a of AREAS) expect(keys.has(`roadInfo.areas.${a}`), `${lang}: ${a}`).toBe(true);
    for (const c of CLASS_SOURCES) expect(keys.has(`roadInfo.classSource.${c}`), `${lang}: ${c}`).toBe(true);
    for (const u of UPGRADES) expect(keys.has(`roadInfo.upgrade.${u}`), `${lang}: ${u}`).toBe(true);
  }
});
