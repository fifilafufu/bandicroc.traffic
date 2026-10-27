import { useEffect, useMemo, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { AttributionControl, Map as MapLibreMap, NavigationControl, setWorkerUrl, type GeoJSONSource } from "maplibre-gl";
// MapLibre 6 finds its worker next to its own module at run time, which breaks once Vite has
// bundled it. Importing the worker through Vite bundles it for dev and release alike.
import maplibreWorkerUrl from "maplibre-gl/dist/maplibre-gl-worker.mjs?worker&url";
import "maplibre-gl/dist/maplibre-gl.css";
import type { Layer, PickingInfo } from "@deck.gl/core";
import { PathLayer, PolygonLayer, ScatterplotLayer } from "@deck.gl/layers";
import { MapboxOverlay } from "@deck.gl/mapbox";
import { logError } from "../errors/log";
import { edgeMesh, filterFills, splitIslands, vertexEdges, vertexStyle } from "../network/roadMesh";
import { selectEdge, useNetwork } from "../network/store";
import { SANDBOX_ORIGIN, toLocal, toLonLat, type Port, type V2 } from "../sandbox/model";
import { CursorLabel } from "../sandbox/CursorLabel";
import { cancelDraft, mapClick, pointerLeave, pointerMove, useSandbox } from "../sandbox/store";
import { useProfile } from "../profile";
import { useResolvedTheme } from "../theme";
import { resolveColors } from "../theme/colorSettings";
import { useColorSettings } from "../theme/colorStore";
import { UI_PALETTES } from "../theme/palette";
import { hexToRgba, roadClassRgba } from "../theme/roadColors";
import { MarkingLayer } from "./MarkingLayer";
import { RoadMeshLayer, meshCoordinates } from "./RoadMeshLayer";
import { waterLineWidth } from "./baseMapStyle";
import {
  bridgeKerbColor,
  bridgeKerbPx,
  kerbOpacity,
  kerbPx,
  lineFade,
  lineScale,
  markingGrowPx,
  markingOpacity,
  shadowAlpha,
  shadowDepth,
  shadowGeometry,
  tunnelColor,
  ARROW_OPACITY,
} from "./roadStyle";

setWorkerUrl(maplibreWorkerUrl);

const EMPTY: GeoJSON.FeatureCollection = { type: "FeatureCollection", features: [] };
const INITIAL_CENTER: [number, number] = [16.93, 52.41];
/** In the Sandbox a click this close (in pixels) to a node or road joins it. */
const SNAP_PX = 12;
const SANDBOX_ZOOM = 17;

/** Metres per screen pixel at a zoom level and latitude (MapLibre's 512 px tiles). */
function metresPerPixel(zoom: number, lat: number): number {
  return (40_075_016.686 * Math.cos((lat * Math.PI) / 180)) / (512 * 2 ** zoom);
}

type Rgba = [number, number, number, number];

/** Opacity of the drawing preview (the "ghost" of the planned road). */
const GHOST_OPACITY = 0.6;
/** How far (metres) the highlight of road-end lanes reaches back into the road. */
const LANE_HIGHLIGHT_M = 10;

const withAlpha = (c: Rgba, a: number): Rgba => [c[0], c[1], c[2], a];
const mix = (a: Rgba, b: Rgba, f: number): Rgba => [0, 1, 2, 3].map((i) => Math.round(a[i]! * (1 - f) + b[i]! * f)) as Rgba;

/** How far (metres) the outline of a new road's end reaches out of the road end it joins. */
const FOOTPRINT_M = 12;

/** The new road's end beside or on a road end: a quad from `centre - half` to `centre + half`
 *  across it, reaching FOOTPRINT_M out of it (lon/lat ring). */
function footprintQuad(port: Port, centre: number, half: number): [number, number][] {
  const at = (across: number, out: number): V2 => ({
    x: port.origin.x + port.side.x * across + port.dir.x * out,
    y: port.origin.y + port.side.y * across + port.dir.y * out,
  });
  return [at(centre + half, 0), at(centre - half, 0), at(centre - half, FOOTPRINT_M), at(centre + half, FOOTPRINT_M)].map(toLonLat);
}

/** One lane of a road end as a quad reaching back into the road (lon/lat ring). */
function laneQuad(port: Port, lane: number): [number, number][] {
  const l = port.lanes[lane]!;
  const left = lane === 0 ? port.edgeLeft : l.left;
  const right = lane === port.lanes.length - 1 ? port.edgeRight : l.right;
  const at = (across: number, back: number): V2 => ({
    x: port.origin.x + port.side.x * across - port.dir.x * back,
    y: port.origin.y + port.side.y * across - port.dir.y * back,
  });
  return [at(left, 0), at(right, 0), at(right, LANE_HIGHLIGHT_M), at(left, LANE_HIGHLIGHT_M)].map(toLonLat);
}

/** Flat, top-down map: base map (water, greenery) by MapLibre, roads on top by deck.gl.
 *  No tile server: everything is drawn from the imported city. */
export function MapView() {
  const { t } = useTranslation();
  const container = useRef<HTMLDivElement>(null);
  const map = useRef<MapLibreMap | null>(null);
  const overlay = useRef<MapboxOverlay | null>(null);
  const styleReady = useRef(false);
  const [zoom, setZoom] = useState(12);
  const network = useNetwork();
  const sandbox = useSandbox();
  // The Sandbox replaces the imported city on the map (same drawing, same layers).
  const roadMesh = sandbox.active ? sandbox.mesh : network.roadMesh;
  const baseMap = sandbox.active ? null : network.baseMap;
  const info = sandbox.active ? null : network.info;
  const selected = sandbox.active ? sandbox.selected : network.selected;
  // The road and junction layers, kept so the drawing preview can be added without rebuilding them.
  const baseLayers = useRef<Layer[]>([]);
  const draftLayers = useRef<Layer[]>([]);
  const showLayers = () => overlay.current?.setProps({ layers: [...baseLayers.current, ...draftLayers.current] });
  const profile = useProfile();
  const theme = useResolvedTheme();
  const colorSettings = useColorSettings();
  const ui = UI_PALETTES[theme];
  const resolved = useMemo(() => resolveColors(colorSettings, theme), [colorSettings, theme]);
  const land = resolved.landscape;
  const surface = resolved.roadSurface;

  // Latest values for the style-ready handler (it may fire after the effects below ran).
  const pending = useRef({ baseMap, land, info });
  pending.current = { baseMap, land, info };

  useEffect(() => {
    if (!container.current) return;
    const m = new MapLibreMap({
      container: container.current,
      style: {
        version: 8,
        sources: { base: { type: "geojson", data: EMPTY } },
        layers: [
          // Transparent: the page background (theme colour) shows through.
          { id: "background", type: "background", paint: { "background-color": "rgba(0, 0, 0, 0)" } },
          { id: "green", type: "fill", source: "base", filter: ["in", ["get", "c"], ["literal", ["forest", "green"]]], paint: { "fill-antialias": true } },
          { id: "water", type: "fill", source: "base", filter: ["==", ["get", "c"], "water"] },
          {
            id: "rivers",
            type: "line",
            source: "base",
            filter: ["in", ["get", "c"], ["literal", ["river", "canal", "stream"]]],
            layout: { "line-cap": "round", "line-join": "round" },
            paint: {
              // Real width in metres when zoomed in; set for the city's latitude once loaded.
              "line-width": waterLineWidth(INITIAL_CENTER[1]) as never,
            },
          },
        ],
      },
      center: INITIAL_CENTER,
      zoom: 12,
      attributionControl: false,
      dragRotate: false,
      pitchWithRotate: false,
      maxPitch: 0,
      renderWorldCopies: false,
    });
    m.touchZoomRotate.disableRotation();
    m.keyboard.disableRotation();
    m.addControl(new NavigationControl({ showCompass: false }), "bottom-right");
    // Thin roads are hard to hit exactly: picking accepts clicks a few pixels away.
    const o = new MapboxOverlay({ interleaved: false, layers: [], pickingRadius: 6 });
    m.addControl(o);
    m.on("zoom", () => setZoom(m.getZoom()));
    // Registered before the style can finish loading, so it is never missed.
    m.on("style.load", () => {
      styleReady.current = true;
      applyLand(m, pending.current.land);
      const bounds = pending.current.info?.bounds;
      if (bounds) m.setPaintProperty("rivers", "line-width", waterLineWidth((bounds[1] + bounds[3]) / 2) as never);
      (m.getSource("base") as GeoJSONSource | undefined)?.setData(pending.current.baseMap ?? EMPTY);
    });
    m.on("error", (e) => logError("map error", e.error));
    if (import.meta.env.DEV) (window as unknown as { __map?: MapLibreMap }).__map = m;
    map.current = m;
    overlay.current = o;
    return () => {
      styleReady.current = false;
      m.remove();
      map.current = null;
      overlay.current = null;
    };
  }, []);

  // Base map data and colours (applied now if the style is ready, else by the style.load handler).
  useEffect(() => {
    const m = map.current;
    if (m && styleReady.current) (m.getSource("base") as GeoJSONSource | undefined)?.setData(baseMap ?? EMPTY);
  }, [baseMap]);
  useEffect(() => {
    const m = map.current;
    if (m && styleReady.current) applyLand(m, land);
  }, [land]);

  // OpenStreetMap attribution (required by the data licence), in the current language.
  useEffect(() => {
    const m = map.current;
    if (!m) return;
    const control = new AttributionControl({ compact: false, customAttribution: t("map.attribution") });
    m.addControl(control, "bottom-left");
    return () => {
      // The map may already be gone (unmount, or React's double mount in development).
      if (map.current === m) m.removeControl(control);
    };
  }, [t]);

  // Entering the Sandbox: show its middle at street scale.
  useEffect(() => {
    const m = map.current;
    if (!m || !sandbox.active) return;
    m.jumpTo({ center: SANDBOX_ORIGIN, zoom: SANDBOX_ZOOM });
    setZoom(m.getZoom());
  }, [sandbox.active]);

  // Show the whole city when a network is loaded.
  useEffect(() => {
    const m = map.current;
    if (!m || !info) return;
    const [w, s, e, n] = info.bounds;
    m.fitBounds([w, s, e, n], { padding: 40, animate: false });
    setZoom(m.getZoom());
    if (styleReady.current) m.setPaintProperty("rivers", "line-width", waterLineWidth((s + n) / 2) as never);
  }, [info]);

  // Prepared once per city (stable references, so zooming never rebuilds GPU buffers).
  // Each level's road surfaces and its medians (islands, drawn above the road with their own kerb).
  const parts = useMemo(() => roadMesh?.levels.map(splitIslands) ?? [], [roadMesh]);
  const edges = useMemo(() => parts.map((p) => vertexEdges(p.roads)), [parts]);
  const islandEdges = useMemo(() => parts.map((p) => (p.islands ? vertexEdges(p.islands) : null)), [parts]);
  const colors = useMemo(() => (profile ? roadClassRgba(profile, colorSettings, theme) : []), [profile, colorSettings, theme]);
  const halfWidthsPx = useMemo(() => profile?.roadClasses.map((c) => c.display.widthPx / 2) ?? [], [profile]);
  // Colours change only with the theme or colour settings.
  const styles = useMemo(() => {
    const bg = hexToRgba(ui.bg);
    const tunnel = colors.map((c) => tunnelColor(c, bg));
    return parts.map(({ roads: m, islands }) => ({
      roads: vertexStyle(m, m.level < 0 ? tunnel : colors, halfWidthsPx),
      islands: islands ? vertexStyle(islands, colors, []) : null,
    }));
  }, [parts, colors, halfWidthsPx, ui.bg]);
  const selection = useMemo(() => {
    const mesh = roadMesh && selected !== null ? edgeMesh(roadMesh, selected) : null;
    return mesh ? { mesh, styles: vertexStyle(mesh, colors, halfWidthsPx), edges: vertexEdges(mesh) } : null;
  }, [roadMesh, selected, colors, halfWidthsPx]);

  useEffect(() => {
    const o = overlay.current;
    if (!o) return;
    if (!roadMesh || styles.length !== roadMesh.levels.length) {
      baseLayers.current = [];
      showLayers();
      return;
    }
    const lat = roadMesh.origin[1];
    const kerb = hexToRgba(surface.kerb);
    const asphalt = hexToRgba(surface.asphalt);
    const tunnelAsphalt = tunnelColor(asphalt, hexToRgba(ui.bg));
    const kerbAlpha = Math.round(255 * kerbOpacity(zoom));
    const bridgeKerb = bridgeKerbColor(theme === "dark", hexToRgba(ui.text));
    const shadow = shadowGeometry(zoom, lat);
    const shadowColor: [number, number, number, number] = [0, 0, 0, Math.round(255 * shadowAlpha(theme === "dark") * kerbOpacity(zoom))];
    const markingAlpha = markingOpacity(zoom);
    const markingGrow = markingGrowPx(zoom, lat, profile?.drawing.markings.lines.laneShort.widthM ?? 0.12);
    const white = hexToRgba(surface.markingWhite);
    const arrow: [number, number, number, number] = [white[0], white[1], white[2], Math.round(255 * ARROW_OPACITY)];
    // Class colours at city scale, one asphalt colour when zoomed in (blending with the line style).
    const common = {
      ...meshCoordinates(roadMesh.origin),
      lineScale: lineScale(zoom),
      classMix: lineFade(zoom),
      kerbPx: kerbPx(zoom, lat),
      asphalt,
    };
    // Level by level from the lowest: a bridge level's shadow on what is below, its kerbs, its
    // surfaces (inside the road layer), then its markings.
    const layers: Layer[] = parts.flatMap(({ roads: mesh, islands }, i) => {
      const bridge = mesh.level > 0;
      const road = new RoadMeshLayer({
        ...common,
        id: `roads-${mesh.level}`,
        mesh,
        styles: styles[i]!.roads,
        edges: edges[i]!,
        asphalt: mesh.level < 0 ? tunnelAsphalt : asphalt,
        // On a bridge the outline grows from the normal kerb (where it leaves the ground road)
        // to the strong bridge outline (see RoadMeshLayer, "lift").
        liftKerbPx: bridge ? bridgeKerbPx(zoom, lat) : common.kerbPx,
        kerbColor: [kerb[0], kerb[1], kerb[2], mesh.level < 0 ? 0 : kerbAlpha],
        liftKerbColor: [bridgeKerb[0], bridgeKerb[1], bridgeKerb[2], mesh.level < 0 ? 0 : kerbAlpha],
        shadow: bridge ? { color: shadowColor, ...shadow, depth: shadowDepth(mesh.level) } : null,
        pickable: true,
      });
      const level: Layer[] = [road];
      // The selected road's outline goes right above its level's surface, so its medians and
      // markings stay visible on top.
      if (selection && selection.mesh.level === mesh.level) {
        level.push(
          new RoadMeshLayer({
            ...common,
            id: "selected",
            mesh: selection.mesh,
            styles: selection.styles,
            edges: selection.edges,
            kerbPx: common.kerbPx + 3,
            liftKerbPx: common.kerbPx + 3,
            kerbColor: hexToRgba(ui.accent),
            liftKerbColor: hexToRgba(ui.accent),
          }),
        );
      }
      const islandStyles = styles[i]!.islands;
      if (islands && islandStyles && islandEdges[i]) {
        // Medians: a green strip with its own kerb, above the road (clicking it selects the road).
        level.push(
          new RoadMeshLayer({
            ...common,
            id: `roads-${mesh.level}-islands`,
            mesh: islands,
            styles: islandStyles,
            edges: islandEdges[i]!,
            lineScale: 0,
            classMix: 0,
            asphalt: hexToRgba(land.green),
            liftKerbPx: common.kerbPx,
            kerbColor: [kerb[0], kerb[1], kerb[2], kerbAlpha],
            liftKerbColor: [kerb[0], kerb[1], kerb[2], kerbAlpha],
            pickable: true,
          }),
        );
      }
      if (markingAlpha > 0 && mesh.markings.vertexCount > 0) {
        level.push(
          new MarkingLayer({
            ...meshCoordinates(roadMesh.origin),
            id: `markings-${mesh.level}`,
            markings: mesh.markings,
            growPx: markingGrow,
            white,
            yellow: hexToRgba(surface.markingYellow),
            arrow,
            opacity: markingAlpha,
          }),
        );
      }
      return level;
    });
    baseLayers.current = layers;
    showLayers();
  }, [roadMesh, parts, edges, islandEdges, styles, selection, surface, land, zoom, ui.accent, ui.bg, ui.text, theme, profile]);

  // The drawing preview: a semi-transparent "ghost" of what the planned edit adds (new roads, and
  // the junctions, gores and medians of the result, with markings), tinted red when it cannot be
  // built or would be broken; the snapped point, its guide line and the road-end lanes a new road
  // would take.
  const { pointer, preview, draft, tool, model } = sandbox;
  useEffect(() => {
    const drawing = sandbox.active && (tool === "road" || tool === "curve" || tool === "roundabout");
    if (!drawing) {
      draftLayers.current = [];
      showLayers();
      return;
    }
    const accent = hexToRgba(ui.accent);
    const problemColor = hexToRgba(ui.problem);
    const bad = preview?.problem != null || pointer?.snap.slot?.valid === false;
    const mark = bad ? problemColor : accent;
    const out: Layer[] = [];
    const ghost = preview?.mesh;
    if (ghost) {
      const lat = ghost.origin[1];
      const existing = new Set(model.roads.map((r) => r.id));
      const asphalt = hexToRgba(surface.asphalt);
      const kerbColor = withAlpha(bad ? problemColor : hexToRgba(surface.kerb), 255);
      const tint = (c: Rgba) => (bad ? mix(c, problemColor, 0.6) : c);
      const common = {
        ...meshCoordinates(ghost.origin),
        lineScale: lineScale(zoom),
        classMix: lineFade(zoom),
        kerbPx: kerbPx(zoom, lat),
        liftKerbPx: kerbPx(zoom, lat),
        kerbColor,
        liftKerbColor: kerbColor,
        opacity: GHOST_OPACITY,
      };
      const markingAlpha = markingOpacity(zoom);
      const white = hexToRgba(surface.markingWhite);
      for (const level of ghost.levels) {
        // Existing roads are already drawn underneath.
        const part = filterFills(level, (f) => level.kinds[f] !== 0 || !existing.has(level.edges[f]!));
        if (!part) continue;
        const { roads, islands } = splitIslands(part);
        out.push(
          new RoadMeshLayer({
            ...common,
            id: `ghost-${level.level}`,
            mesh: roads,
            styles: vertexStyle(roads, colors, halfWidthsPx),
            edges: vertexEdges(roads),
            asphalt: tint(asphalt),
          }),
        );
        if (islands) {
          out.push(
            new RoadMeshLayer({
              ...common,
              id: `ghost-${level.level}-islands`,
              mesh: islands,
              styles: vertexStyle(islands, colors, []),
              edges: vertexEdges(islands),
              lineScale: 0,
              classMix: 0,
              asphalt: tint(hexToRgba(land.green)),
            }),
          );
        }
        if (markingAlpha > 0 && level.markings.vertexCount > 0) {
          out.push(
            new MarkingLayer({
              ...meshCoordinates(ghost.origin),
              id: `ghost-markings-${level.level}`,
              markings: level.markings,
              growPx: markingGrowPx(zoom, lat, profile?.drawing.markings.lines.laneShort.widthM ?? 0.12),
              white,
              yellow: hexToRgba(surface.markingYellow),
              arrow: withAlpha(white, Math.round(255 * ARROW_OPACITY)),
              opacity: markingAlpha * GHOST_OPACITY,
            }),
          );
        }
      }
    }
    const snap = pointer?.snap ?? null;
    // Without a ghost (nothing planned yet, or the edit is not possible): a line from the clicked
    // points to the pointer.
    if (!ghost && draft.length > 0 && snap) {
      out.push(
        new PathLayer<V2[]>({
          id: "draft-line",
          data: [[...draft, snap.at]],
          getPath: (p) => p.map(toLonLat),
          getColor: mark,
          getWidth: 2,
          widthUnits: "pixels",
        }),
      );
    }
    const join = snap?.join;
    if (join && !snap?.slot) {
      // Joining the whole road end (centred, or a wider road beside it): its lanes, faintly…
      const lanes = join.port.lanes.map((_, i) => laneQuad(join.port, i));
      out.push(
        new PolygonLayer<[number, number][]>({
          id: "draft-lanes",
          data: lanes,
          getPolygon: (l) => l,
          getFillColor: withAlpha(join.valid ? accent : problemColor, 40),
          getLineColor: withAlpha(join.valid ? accent : problemColor, 160),
          getLineWidth: 1,
          lineWidthUnits: "pixels",
          stroked: true,
        }),
      );
    }
    if (join && draft.length === 0) {
      // …and, before the first click, where the new road's end will sit at its full width.
      const bad = !join.valid || preview?.problem != null;
      out.push(
        new PolygonLayer<[number, number][]>({
          id: "draft-footprint",
          data: [footprintQuad(join.port, join.footprint.centre, join.footprint.half)],
          getPolygon: (l) => l,
          getFillColor: withAlpha(bad ? problemColor : accent, 70),
          getLineColor: withAlpha(bad ? problemColor : accent, 255),
          getLineWidth: 2,
          lineWidthUnits: "pixels",
          stroked: true,
        }),
      );
    }
    if (snap?.slot) {
      // The lanes of the road end under the pointer: the ones the new road would take stand out,
      // lanes another road already uses are shaded.
      const { port, slot, valid } = snap.slot;
      const lanes = port.lanes.map((l, i) => ({
        ring: laneQuad(port, i),
        taken: l.usedBy !== null,
        picked: i >= slot.first && i < slot.first + slot.count,
      }));
      out.push(
        new PolygonLayer<(typeof lanes)[number]>({
          id: "draft-lanes",
          data: lanes,
          getPolygon: (l) => l.ring,
          getFillColor: (l) => (l.picked ? withAlpha(valid ? accent : problemColor, 150) : l.taken ? withAlpha(problemColor, 70) : [0, 0, 0, 0]),
          getLineColor: (l) => withAlpha(l.picked && !valid ? problemColor : accent, 230),
          getLineWidth: (l) => (l.picked ? 2 : 1),
          lineWidthUnits: "pixels",
          stroked: true,
        }),
      );
    }
    if (snap?.guide) {
      out.push(
        new PathLayer<[V2, V2]>({
          id: "draft-guide",
          data: [snap.guide],
          getPath: (g) => g.map(toLonLat),
          getColor: withAlpha(accent, 200),
          getWidth: 1.5,
          widthUnits: "pixels",
        }),
      );
    }
    out.push(
      new ScatterplotLayer<V2>({
        id: "draft-points",
        data: [...draft],
        getPosition: (p) => toLonLat(p),
        getFillColor: mark,
        getRadius: 4,
        radiusUnits: "pixels",
      }),
    );
    if (snap?.kind) {
      // The snapped point: a ring around it (at a road end: the middle of the new road's end).
      const ringAt = join
        ? {
            x: join.port.origin.x + join.port.side.x * join.footprint.centre,
            y: join.port.origin.y + join.port.side.y * join.footprint.centre,
          }
        : snap.at;
      out.push(
        new ScatterplotLayer<V2>({
          id: "draft-snap",
          data: [ringAt],
          getPosition: (p) => toLonLat(p),
          getLineColor: mark,
          getFillColor: withAlpha(mark, 60),
          getRadius: 7,
          radiusUnits: "pixels",
          stroked: true,
          getLineWidth: 2,
          lineWidthUnits: "pixels",
        }),
      );
    }
    draftLayers.current = out;
    showLayers();
  }, [sandbox.active, tool, pointer, preview, draft, model, zoom, colors, halfWidthsPx, surface, land, ui.accent, ui.problem, profile]);

  // Clicks, and the pointer while drawing. The picking colour of a road surface is its edge index (in
  // the Sandbox: the road id).
  useEffect(() => {
    const o = overlay.current;
    if (!o) return;
    const drawing = sandbox.active && sandbox.tool !== "select" && sandbox.tool !== "split";
    const roadAt = (pick: PickingInfo) => (pick.layer?.id.startsWith("roads-") && pick.index >= 0 ? pick.index : null);
    o.setProps({
      onClick: (pick) => {
        if (!sandbox.active) {
          selectEdge(roadAt(pick));
          return;
        }
        if (!pick.coordinate) return;
        const at = toLocal(pick.coordinate[0]!, pick.coordinate[1]!);
        const m = map.current;
        const snap = SNAP_PX * metresPerPixel(m?.getZoom() ?? SANDBOX_ZOOM, SANDBOX_ORIGIN[1]);
        mapClick(at, roadAt(pick), snap);
      },
      onHover: (pick) => {
        if (!drawing) return;
        if (!pick.coordinate) {
          pointerLeave();
          return;
        }
        const snap = SNAP_PX * metresPerPixel(map.current?.getZoom() ?? SANDBOX_ZOOM, SANDBOX_ORIGIN[1]);
        pointerMove(toLocal(pick.coordinate[0]!, pick.coordinate[1]!), [pick.x, pick.y], snap);
      },
      getCursor: ({ isHovering, isDragging }) =>
        isDragging ? "grabbing" : drawing ? "crosshair" : isHovering ? "pointer" : "grab",
    });
  }, [sandbox.active, sandbox.tool]);

  return (
    <>
      <div
        ref={container}
        className="map"
        onPointerLeave={pointerLeave}
        onContextMenu={(e) => {
          // Right-click cancels the road being drawn (like Esc).
          if (!sandbox.active) return;
          e.preventDefault();
          cancelDraft();
        }}
      />
      {sandbox.active && <CursorLabel />}
    </>
  );
}

function applyLand(m: MapLibreMap, land: Record<"water" | "forest" | "green", string>) {
  m.setPaintProperty("green", "fill-color", ["match", ["get", "c"], "forest", land.forest, land.green]);
  m.setPaintProperty("water", "fill-color", land.water);
  m.setPaintProperty("rivers", "line-color", land.water);
}
