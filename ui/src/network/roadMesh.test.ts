import { describe, expect, it } from "vitest";
import { MESH_MAGIC, NO_EDGE, OUTWARD_SCALE, decodeRoadMesh, edgeMesh, filterFills, vertexEdges, vertexStyle } from "./roadMesh";

interface TestFill {
  /** [x, y] offsets in degrees. */
  vertices: [number, number][];
  /** Per vertex 0…255 (default 0). */
  lift?: number[];
  outward?: [number, number][];
  triangles: [number, number, number][];
  edge: number | null;
  cls: number;
  kind?: number;
}

/** Builds a buffer the way tm_roadgfx::RoadMesh::to_bytes does (its layout is tested in Rust).
 *  Line outward vectors are the kerb ones mirrored, so the test can tell them apart. */
interface TestMarking {
  vertices: [number, number][];
  side: [number, number][];
  color: number;
  triangles: [number, number, number][];
}

function encodeRoadMesh(
  origin: [number, number],
  levels: { level: number; fills: TestFill[]; markings?: TestMarking[] }[],
): ArrayBuffer {
  const bytes: number[] = [];
  const view = new DataView(new ArrayBuffer(8));
  const put = (setter: (v: DataView) => void, n: number) => {
    setter(view);
    for (let i = 0; i < n; i++) bytes.push(view.getUint8(i));
  };
  const u32 = (v: number) => put((d) => d.setUint32(0, v, true), 4);
  put((d) => d.setUint32(0, MESH_MAGIC, true), 4);
  u32(levels.length);
  put((d) => d.setFloat64(0, origin[0], true), 8);
  put((d) => d.setFloat64(0, origin[1], true), 8);
  for (const { level, fills, markings = [] } of levels) {
    const vertexCount = fills.reduce((n, f) => n + f.vertices.length, 0);
    const indexCount = fills.reduce((n, f) => n + f.triangles.length * 3, 0);
    const markVertices = markings.reduce((n, m) => n + m.vertices.length, 0);
    const markIndices = markings.reduce((n, m) => n + m.triangles.length * 3, 0);
    put((d) => d.setInt32(0, level, true), 4);
    [fills.length, vertexCount, indexCount, markVertices, markIndices].forEach(u32);
    for (const f of fills) for (const [x, y] of f.vertices) [x, y].forEach((c) => put((d) => d.setFloat32(0, c, true), 4));
    for (const sign of [1, -1])
      for (const f of fills)
        f.vertices.forEach((_, i) => {
          const o = f.outward?.[i] ?? [0, 0];
          o.forEach((c) => put((d) => d.setInt16(0, Math.round(sign * c * OUTWARD_SCALE), true), 2));
        });
    let start = 0;
    const starts = [0];
    for (const f of fills) starts.push((start += f.vertices.length));
    starts.forEach(u32);
    fills.forEach((f, k) => f.triangles.flat().forEach((i) => u32(i + starts[k]!)));
    fills.forEach((f) => u32(f.edge ?? NO_EDGE));
    fills.forEach((f) => bytes.push(f.cls));
    fills.forEach((f) => bytes.push(f.kind ?? 0));
    while (bytes.length % 4 !== 0) bytes.push(0);
    for (const f of fills) f.vertices.forEach((_, i) => bytes.push(f.lift?.[i] ?? 0));
    while (bytes.length % 4 !== 0) bytes.push(0);
    for (const m of markings) for (const [x, y] of m.vertices) [x, y].forEach((c) => put((d) => d.setFloat32(0, c, true), 4));
    for (const m of markings)
      for (const [x, y] of m.side) [x, y].forEach((c) => put((d) => d.setInt16(0, Math.round(c * OUTWARD_SCALE), true), 2));
    for (const m of markings) m.vertices.forEach(() => bytes.push(m.color));
    while (bytes.length % 4 !== 0) bytes.push(0);
    let base = 0;
    for (const m of markings) {
      m.triangles.flat().forEach((i) => u32(i + base));
      base += m.vertices.length;
    }
  }
  return Uint8Array.from(bytes).buffer;
}

/** A straight road piece from x0 to x1 (two cross-sections per step). */
const ribbon = (x0: number, x1: number, edge: number, cls: number): TestFill => ({
  vertices: [[x0, 0.001], [x0, -0.001], [(x0 + x1) / 2, 0.001], [(x0 + x1) / 2, -0.001], [x1, 0.001], [x1, -0.001]],
  outward: [[0, 1], [0, -1], [0, 1], [0, -1], [0, 1], [0, -1]],
  triangles: [[0, 1, 2], [1, 3, 2], [2, 3, 4], [3, 5, 4]],
  edge,
  cls,
});

const junction: TestFill = {
  vertices: [[0, 0], [0.001, -0.001], [0.001, 0.001], [-0.001, 0.001]],
  outward: [[0, 0], [0.7, -0.7], [0.7, 0.7], [-0.7, 0.7]],
  triangles: [[0, 1, 2], [0, 2, 3]],
  edge: 5,
  cls: 1,
  kind: 1,
};

const buffer = encodeRoadMesh([16.9, 52.4], [
  {
    level: 0,
    fills: [ribbon(0, 0.01, 5, 3), junction, ribbon(0.01, 0.02, 6, 3)],
    markings: [
      { vertices: [[0, 0], [0, 0], [0.01, 0], [0.01, 0]], side: [[0, 1], [0, -1], [0, 1], [0, -1]], color: 1, triangles: [[0, 1, 2], [1, 3, 2]] },
      { vertices: [[0.012, 0], [0.012, 0], [0.014, 0]], side: [[0, 1], [0, -1], [0, 1]], color: 0, triangles: [[0, 1, 2]] },
    ],
  },
  { level: 1, fills: [{ ...ribbon(-0.01, 0.01, 9, 1), lift: [0, 0, 128, 128, 255, 255] }] },
]);

describe("road mesh", () => {
  it("decodes levels, vertices, triangles and per-fill attributes without copying", () => {
    const mesh = decodeRoadMesh(buffer);
    expect(mesh.origin).toEqual([16.9, 52.4]);
    expect(mesh.levels.map((l) => l.level)).toEqual([0, 1]);
    const ground = mesh.levels[0]!;
    expect([ground.fillCount, ground.vertexCount, ground.indices.length]).toEqual([3, 16, 30]);
    expect(Array.from(ground.fillStarts)).toEqual([0, 6, 10, 16]);
    expect(Array.from(ground.edges)).toEqual([5, 5, 6]);
    expect(Array.from(ground.classes)).toEqual([3, 1, 3]);
    expect(Array.from(ground.kinds)).toEqual([0, 1, 0]);
    // Junction triangles are offset to the junction's own vertices.
    expect(Array.from(ground.indices.subarray(12, 18))).toEqual([6, 7, 8, 6, 8, 9]);
    expect(ground.positions[2 * 6 + 1]).toBe(0);
    expect(ground.outward[1]).toBe(OUTWARD_SCALE);
    expect(ground.lineOutward[1]).toBe(-OUTWARD_SCALE);
    expect(ground.positions.buffer).toBe(buffer);
    expect(mesh.levels[1]!.edges[0]).toBe(9);
    // Markings: vertices, side vectors, colours and triangles (offset to each line's vertices).
    const marks = ground.markings;
    expect([marks.vertexCount, marks.indices.length]).toEqual([7, 9]);
    expect(Array.from(marks.colors)).toEqual([1, 1, 1, 1, 0, 0, 0]);
    expect(marks.side[1]).toBe(OUTWARD_SCALE);
    expect(Array.from(marks.indices.subarray(6))).toEqual([4, 5, 6]);
    expect(marks.positions[8]).toBeCloseTo(0.012, 6);
    expect(mesh.levels[1]!.markings.vertexCount).toBe(0);
    expect(Array.from(ground.lift)).toEqual(new Array(16).fill(0));
    expect(Array.from(mesh.levels[1]!.lift)).toEqual([0, 0, 128, 128, 255, 255]);
  });

  it("rejects buffers that are not a road mesh", () => {
    expect(() => decodeRoadMesh(new ArrayBuffer(32))).toThrow();
    expect(() => decodeRoadMesh(buffer.slice(0, 60))).toThrow();
  });

  it("colours vertices by class and stores the city-scale half width", () => {
    const ground = decodeRoadMesh(buffer).levels[0]!;
    const colors: [number, number, number][] = [[0, 0, 0], [10, 20, 30], [0, 0, 0], [100, 110, 120]];
    const styles = vertexStyle(ground, colors, [0, 3, 0, 1.5]);
    expect(Array.from(styles.subarray(0, 4))).toEqual([100, 110, 120, 24]);
    // Junction shapes keep their real size in the line style.
    expect(Array.from(styles.subarray(6 * 4, 7 * 4))).toEqual([10, 20, 30, 0]);
    expect(Array.from(vertexEdges(ground).subarray(5, 7))).toEqual([5, 5]);
  });

  it("extracts the surface of one road for highlighting (not the junction)", () => {
    const mesh = decodeRoadMesh(buffer);
    const one = edgeMesh(mesh, 5)!;
    expect([one.fillCount, one.vertexCount, one.indices.length]).toEqual([1, 6, 12]);
    expect(Array.from(one.indices)).toEqual([0, 1, 2, 1, 3, 2, 2, 3, 4, 3, 5, 4]);
    expect(edgeMesh(mesh, 9)!.level).toBe(1);
    expect(Array.from(edgeMesh(mesh, 9)!.lift)).toEqual([0, 0, 128, 128, 255, 255]);
    expect(edgeMesh(mesh, 42)).toBeNull();
  });

  it("keeps chosen fills with their own triangles (for the drawing preview)", () => {
    const ground = decodeRoadMesh(buffer).levels[0]!;
    // The junction and the second road: junction triangles are copied as they are.
    const part = filterFills(ground, (f) => ground.kinds[f] !== 0 || ground.edges[f] === 6)!;
    expect([part.fillCount, part.vertexCount]).toEqual([2, 10]);
    expect(Array.from(part.fillStarts)).toEqual([0, 4, 10]);
    expect(Array.from(part.indices.subarray(0, 6))).toEqual([0, 1, 2, 0, 2, 3]);
    expect(Array.from(part.indices.subarray(6, 9))).toEqual([4, 5, 6]);
    expect(Array.from(part.edges)).toEqual([5, 6]);
    expect(Array.from(part.kinds)).toEqual([1, 0]);
    expect(part.positions[2 * 4]).toBeCloseTo(0.01, 6);
    expect(part.markings).toBe(ground.markings);
    expect(filterFills(ground, () => false)).toBeNull();
  });
});
