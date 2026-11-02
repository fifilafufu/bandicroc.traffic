import { describe, expect, it } from "vitest";
import type { Guide, Port } from "./model";
import { DEFAULT_SNAP, joinAt, measure, slotAt, slotCentre, snapPoint, type SnapContext } from "./snapping";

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
    // The new road starts in the middle of its lanes, with the road's 0.5 m shoulder on both sides
    // (it continues them straight on): from 7.5 m to −0.5 m.
    expect(slotCentre(port, { road: 1, atEnd: true, first: 0, count: 2 })).toEqual({ x: 100, y: 3.5 });
  });

  it("snaps to the lanes of a road end first, then to road ends", () => {
    const s = snapPoint({ x: 100.5, y: 5 }, DEFAULT_SNAP, ctx());
    expect(s.kind).toBe("roadEnd");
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

  it("joins a road end of another width aligned left, centred or right, picked by the pointer's side", () => {
    const free: Port = { ...port, lanes: port.lanes.map((l) => ({ ...l, usedBy: null })) };
    // A narrower new road (2 of 4 lanes): its lanes along the left edge, centred, or the right edge.
    expect(joinAt({ x: 100, y: 6 }, free, 2, true, null)).toMatchObject({ join: { chosen: "left" }, slot: { slot: { first: 0 } } });
    expect(joinAt({ x: 100, y: 0 }, free, 2, true, null)).toMatchObject({ join: { chosen: "centre" }, slot: null, at: { x: 100, y: 0 } });
    expect(joinAt({ x: 100, y: -6 }, free, 2, true, null)).toMatchObject({ join: { chosen: "right" }, slot: { slot: { first: 2 } } });
    // A wider new road (6 lanes): it goes beside the end; seen from its own end the sides swap.
    expect(joinAt({ x: 100, y: 6 }, free, 6, true, null).join).toMatchObject({ chosen: "left", beside: "right" });
    // Shown before the click: the 15 m end plus two 3.5 m lanes, flush left, centred or flush right.
    expect(joinAt({ x: 100, y: 6 }, free, 6, true, null).join?.footprint).toEqual({ centre: 7.5 - 11, half: 11 });
    expect(joinAt({ x: 100, y: 0 }, free, 6, true, null).join?.footprint).toEqual({ centre: 0, half: 11 });
    expect(joinAt({ x: 100, y: -6 }, free, 6, true, null).join?.footprint).toEqual({ centre: -7.5 + 11, half: 11 });
    // Tab's choice wins over the pointer; ending a road there flips left and right for the label.
    expect(joinAt({ x: 100, y: 6 }, free, 2, false, "right").join).toMatchObject({ chosen: "right", drawSide: "left" });
    // With lanes taken: only the free edge, never centred.
    const j = joinAt({ x: 100, y: 0 }, port, 2, true, null);
    expect(j.join?.options).toEqual(["left", "right"]);
    expect(j.slot).toMatchObject({ slot: { first: 0 }, valid: true });
    expect(joinAt({ x: 100, y: -6 }, port, 3, true, null).slot?.valid).toBe(false);
  });
});
