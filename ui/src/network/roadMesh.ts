// Decodes the road surfaces built in Rust (format: tm_roadgfx::RoadMesh::to_bytes, "BCR5") and
// prepares the small per-vertex arrays the map needs (colour, picking). The large arrays
// (positions, outward vectors, triangles) are views into the received buffer: nothing is copied.

export const MESH_MAGIC = 0x35524342; // "BCR5" little-endian
export const NO_EDGE = 0xffffffff;
/** Outward vectors are stored as i16 = value × 8192. */
export const OUTWARD_SCALE = 8192;

export interface MeshLevel {
  /** Vertical level (tunnels < 0, ground 0, bridges > 0). Levels are drawn from the lowest. */
  level: number;
  fillCount: number;
  vertexCount: number;
  /** lon/lat offsets from the mesh origin, in degrees (2 per vertex). */
  positions: Float32Array;
  /** Outward vectors × OUTWARD_SCALE (2 per vertex): moving a vertex along it grows the surface
   *  where it has a kerb (used for the kerb outline). */
  outward: Int16Array;
  /** The same for the city-scale line style, which also widens across every road end. */
  lineOutward: Int16Array;
  /** First vertex of each fill; length fillCount + 1. */
  fillStarts: Uint32Array;
  /** Triangle vertex indices within the level. */
  indices: Uint32Array;
  /** Edge of each fill (NO_EDGE = none). */
  edges: Uint32Array;
  /** Road class index (profile order) of each fill. */
  classes: Uint8Array;
  /** 0 road surface, 1 junction shape. */
  kinds: Uint8Array;
  /** Per vertex 0…255: how far a bridge has risen above the level below (0 on the ground and
   *  where it leaves a lower road); its shadow and strong outline grow with it. */
  lift: Uint8Array;
  /** Road markings on this level (thin strips; see MarkingLayer). */
  markings: Markings;
}

export interface Markings {
  vertexCount: number;
  /** lon/lat offsets from the mesh origin, in degrees (2 per vertex). */
  positions: Float32Array;
  /** Side vectors × OUTWARD_SCALE (2 per vertex): pushing along them keeps a line visible. */
  side: Int16Array;
  /** 0 white, 1 yellow (per vertex). */
  colors: Uint8Array;
  indices: Uint32Array;
}

export interface RoadMesh {
  /** [lon, lat] that all positions are offsets from. */
  origin: [number, number];
  levels: MeshLevel[];
}

export function decodeRoadMesh(buffer: ArrayBuffer): RoadMesh {
  const view = new DataView(buffer);
  if (buffer.byteLength < 24 || view.getUint32(0, true) !== MESH_MAGIC) throw new Error("not a road mesh buffer");
  const levelCount = view.getUint32(4, true);
  const origin: [number, number] = [view.getFloat64(8, true), view.getFloat64(16, true)];
  const levels: MeshLevel[] = [];
  let offset = 24;
  const need = (bytes: number) => {
    if (offset + bytes > buffer.byteLength) throw new Error("road mesh buffer too short");
  };
  for (let l = 0; l < levelCount; l++) {
    need(24);
    const level = view.getInt32(offset, true);
    const fillCount = view.getUint32(offset + 4, true);
    const vertexCount = view.getUint32(offset + 8, true);
    const indexCount = view.getUint32(offset + 12, true);
    const markVertices = view.getUint32(offset + 16, true);
    const markIndices = view.getUint32(offset + 20, true);
    offset += 24;
    const pad4 = (n: number) => Math.ceil(n / 4) * 4;
    need(vertexCount * 16 + (fillCount + 1) * 4 + indexCount * 4 + fillCount * 4 + pad4(2 * fillCount) + pad4(vertexCount));
    const take = <T>(make: (o: number) => T, bytes: number): T => {
      const value = make(offset);
      offset += bytes;
      return value;
    };
    const surfaces = {
      positions: take((o) => new Float32Array(buffer, o, vertexCount * 2), vertexCount * 8),
      outward: take((o) => new Int16Array(buffer, o, vertexCount * 2), vertexCount * 4),
      lineOutward: take((o) => new Int16Array(buffer, o, vertexCount * 2), vertexCount * 4),
      fillStarts: take((o) => new Uint32Array(buffer, o, fillCount + 1), (fillCount + 1) * 4),
      indices: take((o) => new Uint32Array(buffer, o, indexCount), indexCount * 4),
      edges: take((o) => new Uint32Array(buffer, o, fillCount), fillCount * 4),
      classes: take((o) => new Uint8Array(buffer, o, fillCount), fillCount),
      kinds: take((o) => new Uint8Array(buffer, o, fillCount), pad4(2 * fillCount) - fillCount),
      lift: take((o) => new Uint8Array(buffer, o, vertexCount), pad4(vertexCount)),
    };
    need(markVertices * 12 + pad4(markVertices) + markIndices * 4);
    const markings: Markings = {
      vertexCount: markVertices,
      positions: take((o) => new Float32Array(buffer, o, markVertices * 2), markVertices * 8),
      side: take((o) => new Int16Array(buffer, o, markVertices * 2), markVertices * 4),
      colors: take((o) => new Uint8Array(buffer, o, markVertices), pad4(markVertices)),
      indices: take((o) => new Uint32Array(buffer, o, markIndices), markIndices * 4),
    };
    levels.push({ level, fillCount, vertexCount, ...surfaces, markings });
  }
  return { origin, levels };
}

const EMPTY_MARKINGS: Markings = {
  vertexCount: 0,
  positions: new Float32Array(0),
  side: new Int16Array(0),
  colors: new Uint8Array(0),
  indices: new Uint32Array(0),
};

type Rgb = readonly [number, number, number] | readonly [number, number, number, number];

/** Per-vertex RGBA: the class colour, and in alpha the city-scale half width in 1/16 px. Junction
 *  shapes are not widened: in the line style the roads' own (square) ends already join, and a
 *  widened junction would show as a dot. */
export function vertexStyle(m: MeshLevel, colors: readonly Rgb[], halfWidthPx: readonly number[]): Uint8Array {
  const out = new Uint8Array(m.vertexCount * 4);
  for (let f = 0; f < m.fillCount; f++) {
    const cls = m.classes[f]!;
    const c = colors[cls] ?? [128, 128, 128];
    const w = m.kinds[f] === 1 ? 0 : Math.min(255, Math.round((halfWidthPx[cls] ?? 1) * 16));
    for (let v = m.fillStarts[f]!; v < m.fillStarts[f + 1]!; v++) {
      out[4 * v] = c[0];
      out[4 * v + 1] = c[1];
      out[4 * v + 2] = c[2];
      out[4 * v + 3] = w;
    }
  }
  return out;
}

/** Per-vertex edge index for picking (−1 = not pickable). */
export function vertexEdges(m: MeshLevel): Float32Array {
  const out = new Float32Array(m.vertexCount);
  for (let f = 0; f < m.fillCount; f++) {
    const e = m.edges[f]!;
    out.fill(e === NO_EDGE ? -1 : e, m.fillStarts[f]!, m.fillStarts[f + 1]!);
  }
  return out;
}

/** Fill kind of medians (islands between carriageways), drawn above the road in their own colour. */
export const ISLAND_KIND = 2;

/** A level split into its road and junction surfaces and its medians (islands). Rust writes the
 *  fills of a level sorted by kind, so the islands are its last fills and their triangles the last
 *  indices: the road part is a view, only the islands' indices are copied. */
export function splitIslands(m: MeshLevel): { roads: MeshLevel; islands: MeshLevel | null } {
  let k0 = m.fillCount;
  while (k0 > 0 && m.kinds[k0 - 1] === ISLAND_KIND) k0--;
  if (k0 === m.fillCount) return { roads: m, islands: null };
  const v0 = m.fillStarts[k0]!;
  let i0 = m.indices.length;
  while (i0 > 0 && m.indices[i0 - 3]! >= v0) i0 -= 3;
  const cut = (from: number, to: number) => ({
    fillCount: to - from,
    fillStarts: m.fillStarts.subarray(from, to + 1),
    edges: m.edges.subarray(from, to),
    classes: m.classes.subarray(from, to),
    kinds: m.kinds.subarray(from, to),
  });
  const roads: MeshLevel = {
    ...m,
    ...cut(0, k0),
    vertexCount: v0,
    positions: m.positions.subarray(0, 2 * v0),
    outward: m.outward.subarray(0, 2 * v0),
    lineOutward: m.lineOutward.subarray(0, 2 * v0),
    lift: m.lift.subarray(0, v0),
    indices: m.indices.subarray(0, i0),
  };
  const islandStarts = Uint32Array.from(m.fillStarts.subarray(k0), (s) => s - v0);
  const islands: MeshLevel = {
    ...m,
    ...cut(k0, m.fillCount),
    fillStarts: islandStarts,
    vertexCount: m.vertexCount - v0,
    positions: m.positions.subarray(2 * v0),
    outward: m.outward.subarray(2 * v0),
    lineOutward: m.lineOutward.subarray(2 * v0),
    lift: m.lift.subarray(v0),
    indices: Uint32Array.from(m.indices.subarray(i0), (i) => i - v0),
    markings: EMPTY_MARKINGS,
  };
  return { roads, islands };
}

/** The fills of a level that `keep` accepts, as a mesh of their own (in the same order, so the
 *  islands stay last), with the level's markings. Null when no fill is kept. */
export function filterFills(m: MeshLevel, keep: (f: number) => boolean): MeshLevel | null {
  const kept: number[] = [];
  for (let f = 0; f < m.fillCount; f++) if (keep(f)) kept.push(f);
  if (kept.length === 0) return null;
  const remap = new Int32Array(m.vertexCount).fill(-1);
  const fillStarts = new Uint32Array(kept.length + 1);
  let v = 0;
  kept.forEach((f, k) => {
    fillStarts[k] = v;
    for (let i = m.fillStarts[f]!; i < m.fillStarts[f + 1]!; i++) remap[i] = v++;
  });
  fillStarts[kept.length] = v;
  const vertexCount = v;
  const positions = new Float32Array(vertexCount * 2);
  const outward = new Int16Array(vertexCount * 2);
  const lineOutward = new Int16Array(vertexCount * 2);
  const lift = new Uint8Array(vertexCount);
  for (let i = 0; i < m.vertexCount; i++) {
    const j = remap[i]!;
    if (j < 0) continue;
    positions.set(m.positions.subarray(2 * i, 2 * i + 2), 2 * j);
    outward.set(m.outward.subarray(2 * i, 2 * i + 2), 2 * j);
    lineOutward.set(m.lineOutward.subarray(2 * i, 2 * i + 2), 2 * j);
    lift[j] = m.lift[i]!;
  }
  const indices: number[] = [];
  for (let t = 0; t + 2 < m.indices.length; t += 3) {
    const [a, b, c] = [remap[m.indices[t]!]!, remap[m.indices[t + 1]!]!, remap[m.indices[t + 2]!]!];
    if (a >= 0 && b >= 0 && c >= 0) indices.push(a, b, c);
  }
  return {
    level: m.level,
    fillCount: kept.length,
    vertexCount,
    positions,
    outward,
    lineOutward,
    fillStarts,
    indices: Uint32Array.from(indices),
    edges: Uint32Array.from(kept, (f) => m.edges[f]!),
    classes: Uint8Array.from(kept, (f) => m.classes[f]!),
    kinds: Uint8Array.from(kept, (f) => m.kinds[f]!),
    lift,
    markings: m.markings,
  };
}

/** The road surface pieces of one edge (not junctions), as a small mesh of their own, for
 *  highlighting the selected road. Null when the edge has no surface. */
export function edgeMesh(mesh: RoadMesh, edge: number): MeshLevel | null {
  const parts: { m: MeshLevel; f: number }[] = [];
  for (const m of mesh.levels) {
    for (let f = 0; f < m.fillCount; f++) if (m.edges[f] === edge && m.kinds[f] === 0) parts.push({ m, f });
  }
  if (parts.length === 0) return null;
  const vertexCount = parts.reduce((n, { m, f }) => n + m.fillStarts[f + 1]! - m.fillStarts[f]!, 0);
  // Ribbons: 2 vertices per cross-section, 2 triangles per step.
  const indexCount = parts.reduce((n, { m, f }) => n + (m.fillStarts[f + 1]! - m.fillStarts[f]! - 2) * 3, 0);
  const positions = new Float32Array(vertexCount * 2);
  const outward = new Int16Array(vertexCount * 2);
  const lineOutward = new Int16Array(vertexCount * 2);
  const lift = new Uint8Array(vertexCount);
  const indices = new Uint32Array(indexCount);
  const fillStarts = new Uint32Array(parts.length + 1);
  let v = 0;
  let i = 0;
  parts.forEach(({ m, f }, k) => {
    const [a, b] = [m.fillStarts[f]!, m.fillStarts[f + 1]!];
    fillStarts[k] = v;
    positions.set(m.positions.subarray(2 * a, 2 * b), 2 * v);
    outward.set(m.outward.subarray(2 * a, 2 * b), 2 * v);
    lineOutward.set(m.lineOutward.subarray(2 * a, 2 * b), 2 * v);
    lift.set(m.lift.subarray(a, b), v);
    for (let s = 0; s + 3 < b - a; s += 2) {
      const [l0, r0, l1, r1] = [v + s, v + s + 1, v + s + 2, v + s + 3];
      indices.set([l0, r0, l1, r0, r1, l1], i);
      i += 6;
    }
    v += b - a;
  });
  fillStarts[parts.length] = v;
  const level = Math.max(...parts.map(({ m }) => m.level));
  return {
    level,
    fillCount: parts.length,
    vertexCount,
    positions,
    outward,
    lineOutward,
    fillStarts,
    indices,
    edges: new Uint32Array(parts.length).fill(edge),
    classes: Uint8Array.from(parts.map(({ m, f }) => m.classes[f]!)),
    kinds: new Uint8Array(parts.length),
    lift,
    markings: EMPTY_MARKINGS,
  };
}
