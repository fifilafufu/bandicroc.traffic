# Road graphics (steps 1.3a and C2): design notes

How the map draws roads, for working on lane editing (B2), sidewalks (C3), LOS colouring (S4) and
particles (S6). Decisions: D29–D32 and D34 in `decisions.md`; values in `parameters.md` ("Lane
width on the map" … "Bridges and flyovers").

## Pipeline (Rust, crate `tm-roadgfx`, built at load time, ~0.4 s for Poznań)

1. **Spines** (`stroke.rs`): edges are chained through every node where exactly two edges meet,
   and through junctions along the road's straightest continuation (`through_pairs`: turn < 40°,
   same level, both ramps or neither, consistent one-way flow, class gap ≤ 1 or the same
   name/ref; best score first). A road is therefore simplified, rounded and tapered as one
   stroke instead of piece by piece. Roundabout ring edges never continue through. A stroke is
   cut into *runs* (one per edge) only for colour and picking; runs share their end points.
2. **Rings** (`ring.rs`): each closed `junction=roundabout` ring is fitted by least squares as a
   circle (Kåsa) or, if clearly oval, an ellipse; accepted only if every OSM point is close.
   Ring edges are replaced by arcs of the fitted shape; roads joining a ring bend onto it over
   their last 20 m.
3. **Shape** (`lib.rs::shape`, `geom.rs`): Douglas–Peucker 1.0 m, then corner rounding with the
   class's `curveRadiusM`, each bend shrunk until the curve stays within `MAX_OFFSET_M` (1.5 m)
   of the OSM line (checked against the original points). Widths (`width.rs`): left and right
   halves from the lanes against/along the stroke × one lane width; pieces whose two tapers do
   not fit are flattened (no bulges); tapers of `taperRatio` × width change, centred where there
   is room. Taper sample points are inserted (never two within 0.5 m: a near-zero step has a
   random direction and would make a spike).
4. **Junctions** (`junction.rs`): one shape per node with ≥ 3 edge ends. A leg is a stroke seen
   from the node at distance `at`, direction `sign` (a road passing through gives two legs). Each
   leg is used only along its straight stretch (ring legs: along the curve, with the usual legs
   as a fallback); legs are cut back so a kerb curve of `kerbRadiusM` fits; corners come from the
   drawn surface; every shape is checked (corner on its kerb, no spike, no fold-over); a failing
   one falls back to the minimal shape; remaining failures go to `RoadMesh::junction_issues`
   (Poznań test: must be 0). The result also says how far each leg is covered (markings stop
   there).
5. **Faces** (`faces.rs`): small areas enclosed by short pieces between junction nodes (the
   middle of a dual-carriageway crossing) are filled without kerb; real islands stay.
6. **Markings** (`markings.rs`): offsets of the drawn centreline from the left/right widths:
   edge lines, single or double centre lines, dashed lane lines (only where the width is
   steady); colours by role from the profile (`drawing.markings.colors`); stop at junctions.
7. **Outward vectors and lift**: each vertex has `outward` (grows the shape where it has a kerb:
   sides and dead ends; never across a junction end or where a bridge starts) and `lineOutward` (city-scale line style: also across every road
   end). Junction shapes are not widened in the line style. Markings have a side vector instead.
   On levels above ground each vertex has a *lift* (0…1): 0 where a bridge leaves a lower road,
   rising to 1 over `LIFT_M` (25 m); a junction where a bridge lands is on the lower level.
8. **Binary format "BCR5"** (`RoadMesh::to_bytes`): grouped by level (lowest first); per level the
   surfaces (f32 lon/lat offsets from an origin, i16 outward vectors, u32 triangle indices,
   per-fill edge/class/kind, u8 lift per vertex) and the markings (positions, i16 side vectors, u8 colour, indices).
   Decoder: `ui/src/network/roadMesh.ts`.

## Drawing (UI, `ui/src/map/RoadMeshLayer.ts`, `MarkingLayer.ts`)

- One road layer per level; buffers uploaded once (~24 bytes/vertex). Each draw: for levels above
  ground a drop shadow (five passes grown and shifted to the lower right, translucent black; each
  pass depth-tested at its own depth so overlapping pieces never darken twice), the kerb pass
  (grown by the kerb width in the kerb colour; on bridges growing with the lift to the strong
  near-black outline), then the surface pass. Shadow offset and spread also grow with the lift, so
  where a bridge leaves the ground its shadow is hidden under the road. Fills cover any outline that falls inside a road, so only
  the outer kerb of each level shows and bridges are outlined over the roads below. The level's
  markings follow in their own layer (from zoom 15.5, at least 1 px wide).
- Colour: `mix(asphalt, classColour, classMix)`; `classMix` = 1 at city scale, 0 from zoom 15.5
  (one asphalt colour in the detailed view). Asphalt, kerb and marking colours: Settings "Roads in
  the detailed view". Tunnels: colours mixed halfway towards the page, no markings.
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
- `cargo run -p tm-osm --release --example near -- osm/Poznan.osm.pbf <lon> <lat> [radius_m] [--sections]`:
  edges and drawn pieces around a point seen on the map (with `--sections`, every cross-section
  width, which shows bulges and spikes).
- Browser preview without Rust: `window.__bandicroc.loadCity(meshBytes, info, baseMap)` with the
  files written by the ignored Poznań test (see CLAUDE.md "How to run and test"); `window.__map`
  is the MapLibre map (e.g. `__map.jumpTo({center: [lon, lat], zoom: 18})`). Stop the preview
  server afterwards (it holds port 1420).
- The browser pane must be visible for fresh screenshots; the preview runs at 1.25× scaling.

## Consistency rules and checks (D35)

- Levels: only real bridges and tunnels leave the ground; short gaps inside one bridge/tunnel join
  it; short tunnels with nothing above are passages on street level; a junction sits on the level
  nearest the ground among its roads.
- Lanes: see `width.rs` (equal neighbours within 100 m, turn lanes before junctions kept).
- Joins: every road bends onto one common point per junction (anchors: road ends and junctions;
  shift interpolated between anchors < 30 m apart, else faded over 15 m); stubs < 3.5 m dropped.
- `build_checked` runs `check.rs` (junctions connected, joints shared, widths = lanes, no lane
  spikes); the Poznań test fails on any problem.

## Open points

- Lane editing (B2): rebuilding the whole mesh takes ~0.4 s; a local rebuild can come later.
- Sidewalks (C3): a pale strip outside the kerb from the left/right widths, per class default.
