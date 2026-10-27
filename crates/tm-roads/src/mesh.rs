//! The generated drawing: surfaces and markings as triangles, in the binary format the map reads
//! ("BCR5", the same as the OSM road graphics, so the map layers are shared).

use crate::check::GeometryReport;
use crate::geom::{Projection, V2};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FillKind {
    Road = 0,
    Junction = 1,
    /// A median between the carriageways (drawn above the road, in its own colour).
    Island = 2,
}

/// One road piece or junction shape, already cut into triangles.
#[derive(Debug, Clone, PartialEq)]
pub struct Fill {
    pub level: i8,
    pub class: u8,
    pub kind: FillKind,
    /// The road it belongs to (for picking); junctions have none.
    pub road: Option<u32>,
    pub vertices: Vec<V2>,
    /// Per vertex: moving every vertex by `outward × d` grows the shape by `d` where it has a
    /// kerb (sides and dead ends), not where it joins another surface.
    pub outward: Vec<V2>,
    /// The same for the city-scale line style, which also reaches across road ends into the
    /// junctions so lines meet without notches.
    pub line_outward: Vec<V2>,
    /// Per vertex, 0…1: how far a bridge has risen (0 on the ground and where a bridge leaves a
    /// lower road); the map grows the bridge outline and shadow with it.
    pub lift: Vec<f32>,
    pub triangles: Vec<[u32; 3]>,
}

/// One marking line piece.
#[derive(Debug, Clone, PartialEq)]
pub struct Marking {
    pub level: i8,
    /// 0 = white, 1 = yellow.
    pub color: u8,
    pub vertices: Vec<V2>,
    /// Per vertex: side vector pointing away from the line's middle.
    pub side: Vec<V2>,
    pub triangles: Vec<[u32; 3]>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Stats {
    pub roads: usize,
    pub chains: usize,
    pub junctions: usize,
    pub vertices: usize,
    pub triangles: usize,
    pub marking_vertices: usize,
    /// Junctions whose rounded shape failed its check and were drawn in a simpler form.
    pub junction_fallbacks: usize,
}

#[derive(Debug, Clone)]
pub struct RoadMesh {
    pub projection: Projection,
    pub fills: Vec<Fill>,
    pub markings: Vec<Marking>,
    pub stats: Stats,
    pub report: GeometryReport,
}

/// "BCR5" little-endian: marks the binary road mesh format.
pub const MESH_MAGIC: u32 = u32::from_le_bytes(*b"BCR5");
/// Fill road value for "none".
pub const NO_ROAD: u32 = u32::MAX;
/// Outward vectors are stored as `i16` = value × this (range ±4).
pub const OUTWARD_SCALE: f64 = 8192.0;

impl RoadMesh {
    /// The mesh as raw bytes for the map (little-endian), grouped by level from the lowest:
    /// `u32 magic "BCR5", u32 level_count, f64 origin_lon, f64 origin_lat`, then per level:
    /// `i32 level, u32 fill_count, u32 vertex_count, u32 index_count, u32 marking_vertex_count,
    /// u32 marking_index_count`, `f32[2 × vertex_count]` vertices (lon/lat offsets from the
    /// origin, degrees), `i16[2 × vertex_count]` kerb outward and `i16[2 × vertex_count]` line
    /// outward vectors (× `OUTWARD_SCALE`), `u32[fill_count + 1]` first vertex of each fill,
    /// `u32[index_count]` triangle vertex indices, `u32[fill_count]` road id (`NO_ROAD` = none),
    /// `u8[fill_count]` class, `u8[fill_count]` kind, padding to 4 bytes, `u8[vertex_count]`
    /// lift, padding, then the markings: `f32[2 × n]` vertices, `i16[2 × n]` side vectors,
    /// `u8[n]` colour, padding, `u32[marking_index_count]` indices.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut levels: Vec<i8> =
            self.fills.iter().map(|f| f.level).chain(self.markings.iter().map(|m| m.level)).collect();
        levels.sort_unstable();
        levels.dedup();
        let mut out = Vec::with_capacity(32 + self.stats.vertices * 17 + self.stats.triangles * 12);
        out.extend_from_slice(&MESH_MAGIC.to_le_bytes());
        out.extend_from_slice(&(levels.len() as u32).to_le_bytes());
        out.extend_from_slice(&self.projection.origin[0].to_le_bytes());
        out.extend_from_slice(&self.projection.origin[1].to_le_bytes());
        let pad = |out: &mut Vec<u8>| {
            while !out.len().is_multiple_of(4) {
                out.push(0);
            }
        };
        let push_v2 = |out: &mut Vec<u8>, p: V2| {
            let o = self.projection.offset_deg(p);
            out.extend_from_slice(&o[0].to_le_bytes());
            out.extend_from_slice(&o[1].to_le_bytes());
        };
        let push_i16 = |out: &mut Vec<u8>, v: V2| {
            for c in [v.x, v.y] {
                let q = (c * OUTWARD_SCALE).round().clamp(-32767.0, 32767.0) as i16;
                out.extend_from_slice(&q.to_le_bytes());
            }
        };
        for &level in &levels {
            let fills: Vec<&Fill> = self.fills.iter().filter(|f| f.level == level).collect();
            let marks: Vec<&Marking> = self.markings.iter().filter(|m| m.level == level).collect();
            let mut starts = vec![0u32];
            for f in &fills {
                starts.push(starts[starts.len() - 1] + f.vertices.len() as u32);
            }
            let index_count: usize = fills.iter().map(|f| f.triangles.len() * 3).sum();
            let mark_vertices: usize = marks.iter().map(|m| m.vertices.len()).sum();
            let mark_indices: usize = marks.iter().map(|m| m.triangles.len() * 3).sum();
            out.extend_from_slice(&i32::from(level).to_le_bytes());
            for v in [fills.len(), starts[fills.len()] as usize, index_count, mark_vertices, mark_indices] {
                out.extend_from_slice(&(v as u32).to_le_bytes());
            }
            for &p in fills.iter().flat_map(|f| &f.vertices) {
                push_v2(&mut out, p);
            }
            for &v in fills.iter().flat_map(|f| &f.outward).chain(fills.iter().flat_map(|f| &f.line_outward)) {
                push_i16(&mut out, v);
            }
            for s in &starts {
                out.extend_from_slice(&s.to_le_bytes());
            }
            for (f, &base) in fills.iter().zip(&starts) {
                for i in f.triangles.iter().flatten() {
                    out.extend_from_slice(&(i + base).to_le_bytes());
                }
            }
            for f in &fills {
                out.extend_from_slice(&f.road.unwrap_or(NO_ROAD).to_le_bytes());
            }
            out.extend(fills.iter().map(|f| f.class));
            out.extend(fills.iter().map(|f| f.kind as u8));
            pad(&mut out);
            out.extend(fills.iter().flat_map(|f| &f.lift).map(|&l| (l.clamp(0.0, 1.0) * 255.0).round() as u8));
            pad(&mut out);
            for &p in marks.iter().flat_map(|m| &m.vertices) {
                push_v2(&mut out, p);
            }
            for &v in marks.iter().flat_map(|m| &m.side) {
                push_i16(&mut out, v);
            }
            for m in &marks {
                out.extend(std::iter::repeat_n(m.color, m.vertices.len()));
            }
            pad(&mut out);
            let mut base = 0u32;
            for m in &marks {
                for i in m.triangles.iter().flatten() {
                    out.extend_from_slice(&(i + base).to_le_bytes());
                }
                base += m.vertices.len() as u32;
            }
        }
        out
    }
}
