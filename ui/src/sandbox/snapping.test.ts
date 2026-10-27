import { describe, expect, it } from "vitest";
import type { Guide, Port } from "./model";
import { DEFAULT_SNAP, measure, slotAt, slotCentre, snapPoint, type SnapContext } from "./snapping";

// A four-lane one-way road ending at (100, 0), heading east; its lanes leave the road.
const port: Port = {
  road: 1,
  atEnd: true,
  node: 2,
  origin: { x: 100, y: 0 },
  dir: { x: 1, y: 0 },
  side: { x: 0, y: 1 },
  edgeLeft: 7.5,
  edgeRight: -7.5,
  lanes: [
    { left: 7, right: 3.5, inbound: false, usedBy: null },
    { left: 3.5, right: 0, inbound: false, usedBy: null },
    { left: 0, right: -3.5, inbound: false, usedBy: 9 },
    { left: -3.5, right: -7, inbound: false, usedBy: 9 },
  ],
  level: 0,
};
const road: Guide = { road: 1, kind: "road", points: [{ x: 0, y: 0 }, { x: 100, y: 0 }] };
const ctx = (over: Partial<SnapContext> = {}): SnapContext => ({
  nodes: [{ x: 0, y: 0 }],
  ports: [port],
  guides: [road],
  from: null,
  radiusM: 3,
  lanes: 2,
  ...over,
});

describe("snapping while drawing", () => {
  it("picks the lanes of a road end under the pointer, never running past its edge", () => {
    expect(slotAt(port, 0, 2)).toEqual({ slot: { road: 1, atEnd: true, first: 0, count: 2 }, valid: true });
    expect(slotAt(port, 3, 2).slot.first).toBe(2);
    expect(slotAt(port, 3, 2).valid).toBe(false); // those lanes are taken
    // The new road starts in the middle of its lanes (the edge lanes include the shoulder).
    expect(slotCentre(port, { road: 1, atEnd: true, first: 0, count: 2 })).toEqual({ x: 100, y: 3.75 });
  });

  it("snaps to the lanes of a road end first, then to road ends", () => {
    const s = snapPoint({ x: 100.5, y: 5 }, DEFAULT_SNAP, ctx());
    expect(s.kind).toBe("laneCentre");
    expect(s.slot?.slot.first).toBe(0);
    expect(snapPoint({ x: 1, y: 1 }, DEFAULT_SNAP, ctx()).kind).toBe("end");
    expect(snapPoint({ x: 1, y: 1 }, { ...DEFAULT_SNAP, ends: false, lanes: false }, ctx()).kind).toBe(null);
  });

  it("snaps the direction to 15° steps and to parallel or perpendicular with a nearby road", () => {
    const from = { x: 50, y: 10 };
    // Almost parallel to the road (2° off): parallel.
    const p = snapPoint({ x: 90, y: 11.4 }, { ...DEFAULT_SNAP, lanes: false }, ctx({ from }));
    expect(p.kind).toBe("parallel");
    expect(p.at.y).toBeCloseTo(10, 6);
    // Far from every road: the 45° step.
    const far = snapPoint({ x: 1050, y: 1053 }, { ...DEFAULT_SNAP, lanes: false }, ctx({ from: { x: 1000, y: 1000 }, guides: [] }));
    expect(far.kind).toBe("angle");
    expect(far.at.x - 1000).toBeCloseTo(far.at.y - 1000, 6);
  });

  it("snaps to the grid when nothing else applies", () => {
    const g = snapPoint({ x: 12.2, y: -7.6 }, { ends: false, lanes: false, angle: false, parallel: false, grid: true }, ctx());
    expect(g).toMatchObject({ kind: "grid", at: { x: 10, y: -10 } });
  });

  it("measures length and compass bearing", () => {
    expect(measure({ x: 0, y: 0 }, { x: 0, y: 10 })).toEqual({ lengthM: 10, bearingDeg: 0 });
    expect(measure({ x: 0, y: 0 }, { x: 10, y: 0 }).bearingDeg).toBeCloseTo(90, 9);
  });
});
