# Road graphics (step 1.3): design notes

How the map draws roads, for working on 1.3b (markings, roundabouts), 1.3c (lane editing) and later
LOS colouring (2.3) and particles (4.4). Decisions: D29–D32 in `decisions.md`; values in
`parameters.md` ("Lane width on the map" … "Water line widths").

## Pipeline (Rust, crate `tm-roadgfx`, built at load time, ~0.1 s for Poznań)

1. **Strokes** (`stroke.rs`): edges are chained through every node where exactly two edges meet,
   whatever their class, lanes or level, so OSM splits leave no seams. A stroke is cut into
   *runs* (one per edge) only for colour and picking; runs share their end points exactly.
2. **Shape** (`lib.rs::shape`): Douglas–Peucker 0.75 m, then corner rounding with the class's
   `curveRadiusM` (never more than half a segment, ends pinned). Width = lanes × `laneWidthM`,
   with smoothstep tapers of `taperLengthM` centred on each lane change. Original positions are
   carried as tags so run boundaries land in the right place.
3. **Junctions** (`junction.rs`): one shape per node with ≥ 3 edge ends. Each leg is used only
   along its straight stretch; legs are cut back so a kerb curve of `kerbRadiusM` fits between
   neighbours; corners come from the drawn surface; a quadratic kerb curve is used only if its
   control point lies between the two roads. Every shape is checked (corner on its kerb, no
   spike, no fold-over outside the roads); a failing one falls back to the minimal shape at the
   node; remaining failures are reported in `RoadMesh::junction_issues` (Poznań test: must be 0).
   The legs' own surfaces still run up to the node, so merging ramps overlap instead of gapping.
4. **Faces** (`faces.rs`): small areas enclosed by short links between junction nodes (the
   middle of a dual-carriageway crossing) are filled without kerb; real islands stay.
5. **Outward vectors**: each vertex has `outward` (grows the shape where it has a kerb: sides,
   dead ends, start of a bridge) and `lineOutward` (city-scale line style: also across every road
   end). Junction shapes are not widened in the line style.
6. **Binary format "BCR3"** (`RoadMesh::to_bytes`): grouped by level (lowest first); positions as
   f32 lon/lat offsets from an origin (deck `LNGLAT_OFFSETS`), i16 outward vectors, u32 triangle
   indices per level, per-fill edge/class/kind. Decoder: `ui/src/network/roadMesh.ts`.

## Drawing (UI, `ui/src/map/RoadMeshLayer.ts`)

- One custom deck.gl layer per level; buffers uploaded once (~20 bytes/vertex). Each draw: kerb
  pass (grown by the kerb width in the kerb colour), then the surface pass, from the same
  buffers. Fills cover any outline that falls inside a road, so only the outer kerb of each level
  shows and bridges are outlined over the roads below.
- Colour: `mix(asphalt, classColour, classMix)`; `classMix` = 1 at city scale, 0 from zoom 15.5
  (one asphalt colour in the detailed view). Asphalt/kerb colours: Settings "Roads in the
  detailed view". Tunnels: colours mixed halfway towards the page.
- Line style: every vertex pushed out by the class's `widthPx` × `lineScale(zoom)` (fades out
  between zoom 14 and 15.5). Kerb: 0.2 m, at least 1.5 px, fades in between zoom 13 and 14.5.
- Picking: the shader encodes the edge index as the picking colour, so `pick.index` is the edge.
  Selected road: its pieces extracted (`edgeMesh`) and drawn with an accent kerb.

## Base map

Water, forest and green outlines are simplified and their corners rounded in `tm-osm/basemap.rs`
(reusing `tm_roadgfx::smooth`), sent as 6-decimal GeoJSON (~14 MB for Poznań) and drawn by
MapLibre under the roads; water lines get metric widths (`ui/src/map/baseMapStyle.ts`). The base
map is stored in the city cache: bump `NETWORK_FORMAT_VERSION` when its processing changes.

## Debugging

- `cargo run -p tm-osm --release --example junction -- osm/Poznan.osm.pbf <way> [--all]`
- Browser preview without Rust: `window.__bandicroc.loadCity(meshBytes, info, baseMap)` with the
  files written by the ignored Poznań test (see CLAUDE.md "How to run and test").
- The browser pane must be visible for fresh screenshots; the preview runs at 1.25× scaling.

## Open for 1.3b / 1.3c

- Markings: per-run lane counts per direction are known in Rust (`Run`); markings should be
  offset lines along the shaped centreline, following tapers and stopping at junction setbacks.
- Roundabouts: currently ordinary strokes between junction nodes; need ring detection
  (`junction=roundabout`) and a ring-shaped surface.
- Lane editing: rebuilding the whole mesh takes ~0.1 s; a local rebuild can come later.
