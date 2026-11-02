// The road model of the Sandbox, as exchanged with Rust (crate tm-roads; JSON field names match).

import type { Message } from "../i18n/message";

export interface V2 {
  x: number;
  y: number;
}

export interface RoadProps {
  /** Road class key from the profile. */
  class: string;
  lanesForward: number;
  lanesBackward: number;
  /** 0 ground, 1 bridge, −1 tunnel. */
  level: number;
}

export interface Seg {
  to: V2;
  arc?: { centre: V2; ccw: boolean };
}

/** Some lanes of a road's free end (counted from the left looking out of that end). */
export interface LaneSlot {
  road: number;
  /** The road's `to` end (else its `from` end). */
  atEnd: boolean;
  first: number;
  count: number;
}

export interface Road extends RoadProps {
  id: number;
  from: number;
  to: number;
  path: Seg[];
  /** The road's start or end is attached to lanes of another road's end (a split or merge). */
  startSlot?: LaneSlot;
  endSlot?: LaneSlot;
  /** Carries an added acceleration or deceleration lane (a ramp joins or leaves along it)… */
  addedLane?: boolean;
  /** …with this taper (metres). */
  taperM?: number;
}

export interface RoadModel {
  nodes: { id: number; at: V2 }[];
  roads: Road[];
  nextId: number;
}

export type Edit =
  | {
      type: "addRoad";
      points: V2[];
      props: RoadProps;
      snapM: number;
      startSlot?: LaneSlot;
      endSlot?: LaneSlot;
      /** The road's start (end) goes beside a narrower road's free end, which continues its lanes
       *  along this edge (looking out of the road's end). */
      startAlign?: "left" | "right";
      endAlign?: "left" | "right";
      /** When the road becomes a ramp: the taper of its added lane (metres). */
      rampTaperM?: number;
    }
  | { type: "addRoundabout"; centre: V2; radiusM: number; props: RoadProps }
  | { type: "setRoad"; id: number; props: RoadProps }
  | { type: "deleteRoad"; id: number }
  | { type: "splitRoad"; id: number; at: V2 }
  | { type: "clear" };

export interface EditOutcome {
  model: RoadModel;
  created: number[];
}

/** A lane at a free road end (offsets from the end's middle, left positive looking out of it). */
export interface PortLane {
  left: number;
  right: number;
  /** Traffic heads into the road on this lane. */
  inbound: boolean;
  usedBy: number | null;
}

/** A free road end where roads can attach to some of its lanes. */
export interface Port {
  road: number;
  atEnd: boolean;
  node: number;
  origin: V2;
  /** Out of the road, and to its left (unit vectors). */
  dir: V2;
  side: V2;
  edgeLeft: number;
  edgeRight: number;
  lanes: PortLane[];
  level: number;
}

/** A guide line along a road, for snapping. */
export interface Guide {
  road: number;
  kind: "laneCentre" | "laneEdge" | "road";
  points: V2[];
}

export interface SandboxInfo {
  ports: Port[];
  guides: Guide[];
}

/** The result of a planned edit while drawing (see tm_roads::Preview). */
export interface PreviewResult {
  outcome: EditOutcome | null;
  error: Message | null;
  problems: Message[];
}

export const EMPTY_MODEL: RoadModel = { nodes: [], roads: [], nextId: 1 };

/** Where the Sandbox lies on the map (tm_roads::SANDBOX_ORIGIN). */
export const SANDBOX_ORIGIN: [number, number] = [16.93, 52.41];

// The same equirectangular projection as Rust (tm_roads::Projection).
const EARTH_RADIUS_M = 6_371_008.8;
const KY = (EARTH_RADIUS_M * Math.PI) / 180;
const KX = KY * Math.cos((SANDBOX_ORIGIN[1] * Math.PI) / 180);

export function toLocal(lon: number, lat: number): V2 {
  return { x: (lon - SANDBOX_ORIGIN[0]) * KX, y: (lat - SANDBOX_ORIGIN[1]) * KY };
}

export function toLonLat(p: V2): [number, number] {
  return [SANDBOX_ORIGIN[0] + p.x / KX, SANDBOX_ORIGIN[1] + p.y / KY];
}

export function propsOf(road: Road): RoadProps {
  return { class: road.class, lanesForward: road.lanesForward, lanesBackward: road.lanesBackward, level: road.level };
}

/** Points along a road's path (arcs in short steps), for drawing previews. */
export function roadPoints(model: RoadModel, road: Road): V2[] {
  const start = model.nodes.find((n) => n.id === road.from)?.at;
  if (!start) return [];
  const out: V2[] = [start];
  let from = start;
  for (const s of road.path) {
    if (s.arc) {
      const c = s.arc.centre;
      const a0 = Math.atan2(from.y - c.y, from.x - c.x);
      let a1 = Math.atan2(s.to.y - c.y, s.to.x - c.x);
      if (s.arc.ccw && a1 <= a0) a1 += 2 * Math.PI;
      if (!s.arc.ccw && a1 >= a0) a1 -= 2 * Math.PI;
      const r = Math.hypot(from.x - c.x, from.y - c.y);
      const steps = Math.max(2, Math.ceil(Math.abs(a1 - a0) / 0.05));
      for (let k = 1; k < steps; k++) {
        const a = a0 + ((a1 - a0) * k) / steps;
        out.push({ x: c.x + Math.cos(a) * r, y: c.y + Math.sin(a) * r });
      }
    }
    out.push(s.to);
    from = s.to;
  }
  return out;
}
