// Decodes the road surfaces built in Rust (format: tm_roadgfx::RoadMesh::to_bytes, "BCR3") and
// prepares the small per-vertex arrays the map needs (colour, picking). The large arrays
// (positions, outward vectors, triangles) are views into the received buffer: nothing is copied.

export const MESH_MAGIC = 0x33524342; // "BCR3" little-endian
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
    need(16);
    const level = view.getInt32(offset, true);
    const fillCount = view.getUint32(offset + 4, true);
    const vertexCount = view.getUint32(offset + 8, true);
    const indexCount = view.getUint32(offset + 12, true);
    offset += 16;
    const pad4 = (n: number) => Math.ceil(n / 4) * 4;
    need(vertexCount * 16 + (fillCount + 1) * 4 + indexCount * 4 + fillCount * 4 + pad4(2 * fillCount));
    const take = <T>(make: (o: number) => T, bytes: number): T => {
      const value = make(offset);
      offset += bytes;
      return value;
    };
    levels.push({
      level,
      fillCount,
      vertexCount,
      positions: take((o) => new Float32Array(buffer, o, vertexCount * 2), vertexCount * 8),
      outward: take((o) => new Int16Array(buffer, o, vertexCount * 2), vertexCount * 4),
      lineOutward: take((o) => new Int16Array(buffer, o, vertexCount * 2), vertexCount * 4),
      fillStarts: take((o) => new Uint32Array(buffer, o, fillCount + 1), (fillCount + 1) * 4),
      indices: take((o) => new Uint32Array(buffer, o, indexCount), indexCount * 4),
      edges: take((o) => new Uint32Array(buffer, o, fillCount), fillCount * 4),
      classes: take((o) => new Uint8Array(buffer, o, fillCount), fillCount),
      kinds: take((o) => new Uint8Array(buffer, o, fillCount), pad4(2 * fillCount) - fillCount),
    });
  }
  return { origin, levels };
}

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
  };
}
