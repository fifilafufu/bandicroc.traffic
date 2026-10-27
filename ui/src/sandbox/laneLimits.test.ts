import { describe, expect, it } from "vitest";
import plProfile from "../../../data/profiles/pl.json";
import type { Profile } from "../profile";
import { laneWarning } from "./laneLimits";

const profile = plProfile as unknown as Profile;
const props = (cls: string, fwd: number, back: number) => ({ class: cls, lanesForward: fwd, lanesBackward: back, level: 0 });

describe("lane limits per class", () => {
  it("accepts the standard cross-sections", () => {
    expect(laneWarning(profile, props("D", 1, 1))).toBeNull();
    expect(laneWarning(profile, props("G", 2, 2))).toBeNull();
    expect(laneWarning(profile, props("D", 2, 0))).toBeNull(); // one-way D with two lanes is allowed
  });

  it("warns about a D road with 4 + 2 lanes and suggests the lowest class that allows them", () => {
    const w = laneWarning(profile, props("D", 4, 2));
    expect(w).not.toBeNull();
    expect(w!.max).toBe(1);
    expect(w!.oneWay).toBe(false);
    expect(w!.suggest?.key).toBe("G");
  });

  it("suggests nothing when no class allows the lanes", () => {
    expect(laneWarning(profile, props("L", 6, 6))!.suggest).toBeNull();
  });
});
