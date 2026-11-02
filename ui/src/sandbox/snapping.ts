// Snapping while drawing in the Sandbox: to road ends and junctions, to lane centres and lane
// edges, to angle steps and to parallel or perpendicular with a nearby road, and to a grid. Each
// kind can be switched off; holding Alt switches all of them off for a moment. Pure functions,
// so they are tested without the map.

import type { Guide, LaneSlot, Port, V2 } from "./model";

export interface SnapSettings {
  ends: boolean;
  lanes: boolean;
  angle: boolean;
  parallel: boolean;
  grid: boolean;
}

export const DEFAULT_SNAP: SnapSettings = { ends: true, lanes: true, angle: true, parallel: true, grid: false };

/** Angle steps in degrees, grid size in metres, and how close (in degrees) a direction must be to
 *  an angle step or a road's direction to snap to it. */
export const ANGLE_STEP_DEG = 15;
export const GRID_M = 5;
export const ANGLE_TOLERANCE_DEG = 4;
/** Parallel and perpendicular snapping looks for roads within this many snap radii. */
const PARALLEL_REACH = 20;

export type SnapKind = "end" | "roadEnd" | "laneCentre" | "laneEdge" | "angle" | "parallel" | "perpendicular" | "grid";

/** How a road joins a free road end of a different width: along its left edge, centred (a
 *  taper on both sides) or along its right edge. */
export type Alignment = "left" | "centre" | "right";
export const ALIGNMENTS: readonly Alignment[] = ["left", "centre", "right"];

/** Joining a free road end: the alignments possible there and the one chosen. Sides are seen
 *  looking out of that road end (`drawSide` is the same choice seen in the drawing direction). */
export interface Join {
  port: Port;
  options: readonly Alignment[];
  chosen: Alignment;
  drawSide: Alignment;
  /** The new road is the wider one: its end goes beside the road end, which continues its lanes
   *  along this edge, looking out of the new road's end (tm_roads::Align). */
  beside: "left" | "right" | null;
  valid: boolean;
  /** Where the new road's end will sit across the road end (offsets looking out of it, left
   *  positive): its middle and half width, shown before the click. */
  footprint: { centre: number; half: number };
}

export interface Snap {
  at: V2;
  kind: SnapKind | null;
  /** A line to show while snapped (the angle or road direction), in metres. */
  guide: [V2, V2] | null;
  /** Lanes of a free road end the new road would attach to (lane snapping at a road end). */
  slot: { port: Port; slot: LaneSlot; valid: boolean } | null;
  /** Joining a free road end (lane snapping at a road end). */
  join?: Join | null;
}

export interface SnapContext {
  /** Road ends and junctions. */
  nodes: readonly V2[];
  ports: readonly Port[];
  guides: readonly Guide[];
  /** The previous point of the road being drawn (angle and parallel snapping need it). */
  from: V2 | null;
  /** How close (in metres) the pointer must be to snap. */
  radiusM: number;
  /** Lanes of the new road (how many lanes of a road end it takes). */
  lanes: number;
  /** An alignment the user chose with Tab, for the road end it was chosen at. */
  alignment?: { port: string; alignment: Alignment } | null;
}

/** Identifies a road end (for remembering the alignment chosen there). */
export const portKey = (port: Port) => `${port.road}:${port.atEnd ? 1 : 0}`;

const swap = (a: Alignment): Alignment => (a === "left" ? "right" : a === "right" ? "left" : a);

const sub = (a: V2, b: V2): V2 => ({ x: a.x - b.x, y: a.y - b.y });
const add = (a: V2, b: V2): V2 => ({ x: a.x + b.x, y: a.y + b.y });
const mul = (a: V2, f: number): V2 => ({ x: a.x * f, y: a.y * f });
const dot = (a: V2, b: V2) => a.x * b.x + a.y * b.y;
const len = (a: V2) => Math.hypot(a.x, a.y);

/** The point of segment a–b closest to p. */
function closestOnSegment(p: V2, a: V2, b: V2): V2 {
  const ab = sub(b, a);
  const l2 = dot(ab, ab);
  const f = l2 < 1e-12 ? 0 : Math.min(1, Math.max(0, dot(sub(p, a), ab) / l2));
  return add(a, mul(ab, f));
}

/** The point of a polyline closest to p, and the direction of that piece. */
export function closestOnLine(p: V2, points: readonly V2[]): { at: V2; dir: V2; dist: number } | null {
  let best: { at: V2; dir: V2; dist: number } | null = null;
  for (let i = 0; i + 1 < points.length; i++) {
    const at = closestOnSegment(p, points[i]!, points[i + 1]!);
    const dist = len(sub(at, p));
    if (!best || dist < best.dist) {
      const d = sub(points[i + 1]!, points[i]!);
      const l = len(d);
      best = { at, dir: l > 1e-9 ? mul(d, 1 / l) : { x: 1, y: 0 }, dist };
    }
  }
  return best;
}

/** The lanes of a port a new road with `lanes` lanes takes when pointing at lane `lane`
 *  (the run of lanes starting there, moved left if it would run past the right edge). */
export function slotAt(port: Port, lane: number, lanes: number): { slot: LaneSlot; valid: boolean } {
  const n = port.lanes.length;
  const count = Math.max(1, Math.min(lanes, n));
  const first = Math.max(0, Math.min(lane, n - count));
  const run = port.lanes.slice(first, first + count);
  return { slot: { road: port.road, atEnd: port.atEnd, first, count }, valid: run.every((l) => l.usedBy === null) };
}

/** Where a slot starts: the middle of its lanes on the road end (as tm_roads::ports::slice). */
export function slotCentre(port: Port, slot: LaneSlot): V2 {
  const n = port.lanes.length;
  const last = slot.first + slot.count - 1;
  // A road continuing these lanes keeps the road's shoulder on its inner sides too
  // (as tm_roads::ports::slice_straight).
  const shoulder = Math.max(port.edgeLeft - (port.lanes[0]?.left ?? port.edgeLeft), (port.lanes[n - 1]?.right ?? port.edgeRight) - port.edgeRight);
  const left = slot.first === 0 ? port.edgeLeft : port.lanes[slot.first]!.left + shoulder;
  const right = last === n - 1 ? port.edgeRight : port.lanes[last]!.right - shoulder;
  return add(port.origin, mul(port.side, (left + right) / 2));
}

/** The run of `count` free lanes nearest one edge of a port (left or right), or the run at that
 *  edge marked invalid when none is free. */
export function edgeSlot(port: Port, count: number, side: "left" | "right"): { slot: LaneSlot; valid: boolean } {
  const n = port.lanes.length;
  const c = Math.max(1, Math.min(count, n));
  const starts = Array.from({ length: n - c + 1 }, (_, i) => (side === "left" ? i : n - c - i));
  const free = starts.find((f) => port.lanes.slice(f, f + c).every((l) => l.usedBy === null));
  const first = free ?? starts[0]!;
  return { slot: { road: port.road, atEnd: port.atEnd, first, count: c }, valid: free !== undefined };
}

/** Joining a free road end with a road of `lanes` lanes: the alignments possible and the one
 *  the pointer (or Tab) picks. `leaving`: the new road starts there (else it ends there). */
export function joinAt(p: V2, port: Port, lanes: number, leaving: boolean, chosen: Alignment | null): Snap {
  const n = port.lanes.length;
  const used = port.lanes.some((l) => l.usedBy !== null);
  const options: Alignment[] = used || lanes < n ? ["left", "right"] : lanes > n ? ["left", "centre", "right"] : ["centre"];
  if (!used && lanes < n) options.splice(1, 0, "centre");
  // The pointer's third of the road end picks the side.
  const across = dot(sub(p, port.origin), port.side);
  const third = (port.edgeLeft - port.edgeRight) / 3;
  const pointed: Alignment = across > port.edgeLeft - third ? "left" : across < port.edgeRight + third ? "right" : "centre";
  const pick = chosen && options.includes(chosen) ? chosen : options.includes(pointed) ? pointed : options.includes("centre") ? "centre" : options[0]!;
  const drawSide = leaving ? pick : swap(pick);
  const none = { at: port.origin, kind: "roadEnd" as const, guide: null };
  // The new road's width: the road end's, plus or minus its lane width per extra lane.
  const laneW = port.lanes[0] ? port.lanes[0].left - port.lanes[0].right : 0;
  const half = (port.edgeLeft - port.edgeRight) / 2 + ((lanes - n) * laneW) / 2;
  const join = (chosen: Alignment, footprint: Join["footprint"], valid: boolean, beside: Join["beside"] = null): Join => ({
    port,
    options,
    chosen,
    drawSide,
    beside,
    valid,
    footprint,
  });
  if (pick === "centre") {
    return { ...none, slot: null, join: join(pick, { centre: (port.edgeLeft + port.edgeRight) / 2, half }, !used) };
  }
  if (lanes < n || used) {
    const { slot, valid } = edgeSlot(port, lanes, pick);
    const last = slot.first + slot.count - 1;
    const shoulder = Math.max(port.edgeLeft - port.lanes[0]!.left, port.lanes[n - 1]!.right - port.edgeRight);
    const l = slot.first === 0 ? port.edgeLeft : port.lanes[slot.first]!.left + shoulder;
    const r = last === n - 1 ? port.edgeRight : port.lanes[last]!.right - shoulder;
    return { ...none, at: slotCentre(port, slot), slot: { port, slot, valid }, join: join(pick, { centre: (l + r) / 2, half: (l - r) / 2 }, valid) };
  }
  // The new road is wider: it sits beside the road end, flush with the chosen edge; seen from its
  // own end the sides swap.
  const centre = pick === "left" ? port.edgeLeft - half : port.edgeRight + half;
  return { ...none, slot: null, join: join(pick, { centre, half }, true, swap(pick) as "left" | "right") };
}

/** The lane of a port under the pointer, if it is near the road end. */
export function portLaneAt(p: V2, port: Port, radiusM: number): number | null {
  const d = sub(p, port.origin);
  const along = dot(d, port.dir);
  const across = dot(d, port.side);
  if (Math.abs(along) > radiusM) return null;
  const i = port.lanes.findIndex((l) => across <= l.left + 1e-9 && across >= l.right - 1e-9);
  return i >= 0 ? i : null;
}

/** Snaps a pointer position (metres) by the enabled kinds, in order of priority. */
export function snapPoint(p: V2, s: SnapSettings, ctx: SnapContext): Snap {
  const none: Snap = { at: p, kind: null, guide: null, slot: null };
  // A free road end: join it, aligned to one of its edges or centred.
  if (s.lanes) {
    for (const port of ctx.ports) {
      if (portLaneAt(p, port, ctx.radiusM) === null) continue;
      const chosen = ctx.alignment?.port === portKey(port) ? ctx.alignment.alignment : null;
      return joinAt(p, port, ctx.lanes, ctx.from === null, chosen);
    }
  }
  if (s.ends) {
    let best: V2 | null = null;
    for (const n of ctx.nodes) {
      const d = len(sub(n, p));
      if (d <= ctx.radiusM && (!best || d < len(sub(best, p)))) best = n;
    }
    if (best) return { ...none, at: best, kind: "end" };
  }
  if (s.lanes) {
    let best: { at: V2; kind: SnapKind; dist: number } | null = null;
    for (const g of ctx.guides) {
      if (g.kind === "road") continue;
      const c = closestOnLine(p, g.points);
      // Lane centres win over edges at the same distance.
      const dist = c ? c.dist - (g.kind === "laneCentre" ? 0.05 : 0) : Infinity;
      if (c && c.dist <= ctx.radiusM && (!best || dist < best.dist)) {
        best = { at: c.at, kind: g.kind === "laneCentre" ? "laneCentre" : "laneEdge", dist };
      }
    }
    if (best) return { ...none, at: best.at, kind: best.kind };
  }
  const from = ctx.from;
  if (from && (s.angle || s.parallel)) {
    const d = sub(p, from);
    const dist = len(d);
    if (dist > 1e-6) {
      const ang = Math.atan2(d.y, d.x);
      const candidates: { ang: number; kind: SnapKind }[] = [];
      if (s.parallel) {
        // The nearest road to the pointer or the previous point.
        let road: { dir: V2; dist: number } | null = null;
        for (const g of ctx.guides) {
          if (g.kind !== "road") continue;
          for (const q of [p, from]) {
            const c = closestOnLine(q, g.points);
            if (c && c.dist <= PARALLEL_REACH * ctx.radiusM && (!road || c.dist < road.dist)) road = c;
          }
        }
        if (road) {
          const base = Math.atan2(road.dir.y, road.dir.x);
          for (const k of [0, 1, 2, 3]) candidates.push({ ang: base + (k * Math.PI) / 2, kind: k % 2 === 0 ? "parallel" : "perpendicular" });
        }
      }
      if (s.angle) {
        const step = (ANGLE_STEP_DEG * Math.PI) / 180;
        candidates.push({ ang: Math.round(ang / step) * step, kind: "angle" });
      }
      const tol = (ANGLE_TOLERANCE_DEG * Math.PI) / 180;
      const diff = (a: number) => Math.abs(Math.atan2(Math.sin(a - ang), Math.cos(a - ang)));
      const best = candidates.filter((c) => diff(c.ang) <= tol).sort((a, b) => diff(a.ang) - diff(b.ang))[0];
      if (best) {
        const dir = { x: Math.cos(best.ang), y: Math.sin(best.ang) };
        let along = dot(d, dir);
        if (s.grid) along = Math.max(GRID_M, Math.round(along / GRID_M) * GRID_M);
        const at = add(from, mul(dir, along));
        return { ...none, at, kind: best.kind, guide: [from, add(from, mul(dir, Math.max(along, dist) * 1.5))] };
      }
    }
  }
  if (s.grid) {
    return { ...none, at: { x: Math.round(p.x / GRID_M) * GRID_M, y: Math.round(p.y / GRID_M) * GRID_M }, kind: "grid" };
  }
  return none;
}

/** Length (metres) and compass bearing (degrees, 0 = north, clockwise) of the segment a → b. */
export function measure(a: V2, b: V2): { lengthM: number; bearingDeg: number } {
  const d = sub(b, a);
  const bearing = ((Math.atan2(d.x, d.y) * 180) / Math.PI + 360) % 360;
  return { lengthM: len(d), bearingDeg: bearing };
}
