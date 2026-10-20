import { useEffect, useMemo, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { AttributionControl, Map as MapLibreMap, NavigationControl, setWorkerUrl, type GeoJSONSource } from "maplibre-gl";
// MapLibre 6 finds its worker next to its own module at run time, which breaks once Vite has
// bundled it. Importing the worker through Vite bundles it for dev and release alike.
import maplibreWorkerUrl from "maplibre-gl/dist/maplibre-gl-worker.mjs?worker&url";
import "maplibre-gl/dist/maplibre-gl.css";
import { MapboxOverlay } from "@deck.gl/mapbox";
import { logError } from "../errors/log";
import { edgeMesh, vertexEdges, vertexStyle } from "../network/roadMesh";
import { selectEdge, useNetwork } from "../network/store";
import { useProfile } from "../profile";
import { useResolvedTheme } from "../theme";
import { resolveColors } from "../theme/colorSettings";
import { useColorSettings } from "../theme/colorStore";
import { UI_PALETTES } from "../theme/palette";
import { hexToRgba, roadClassRgba } from "../theme/roadColors";
import { RoadMeshLayer, meshCoordinates } from "./RoadMeshLayer";
import { waterLineWidth } from "./baseMapStyle";
import { kerbOpacity, kerbPx, lineFade, lineScale, tunnelColor } from "./roadStyle";

setWorkerUrl(maplibreWorkerUrl);

const EMPTY: GeoJSON.FeatureCollection = { type: "FeatureCollection", features: [] };
const INITIAL_CENTER: [number, number] = [16.93, 52.41];

/** Flat, top-down map: base map (water, greenery) by MapLibre, roads on top by deck.gl.
 *  No tile server: everything is drawn from the imported city. */
export function MapView() {
  const { t } = useTranslation();
  const container = useRef<HTMLDivElement>(null);
  const map = useRef<MapLibreMap | null>(null);
  const overlay = useRef<MapboxOverlay | null>(null);
  const styleReady = useRef(false);
  const [zoom, setZoom] = useState(12);
  const { roadMesh, baseMap, info, selected } = useNetwork();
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
  const edges = useMemo(() => roadMesh?.levels.map(vertexEdges) ?? [], [roadMesh]);
  const colors = useMemo(() => (profile ? roadClassRgba(profile, colorSettings, theme) : []), [profile, colorSettings, theme]);
  const halfWidthsPx = useMemo(() => profile?.roadClasses.map((c) => c.display.widthPx / 2) ?? [], [profile]);
  // Colours change only with the theme or colour settings.
  const styles = useMemo(() => {
    const bg = hexToRgba(ui.bg);
    const tunnel = colors.map((c) => tunnelColor(c, bg));
    return roadMesh?.levels.map((m) => vertexStyle(m, m.level < 0 ? tunnel : colors, halfWidthsPx)) ?? [];
  }, [roadMesh, colors, halfWidthsPx, ui.bg]);
  const selection = useMemo(() => {
    const mesh = roadMesh && selected !== null ? edgeMesh(roadMesh, selected) : null;
    return mesh ? { mesh, styles: vertexStyle(mesh, colors, halfWidthsPx), edges: vertexEdges(mesh) } : null;
  }, [roadMesh, selected, colors, halfWidthsPx]);

  useEffect(() => {
    const o = overlay.current;
    if (!o) return;
    if (!roadMesh || styles.length !== roadMesh.levels.length) {
      o.setProps({ layers: [] });
      return;
    }
    const lat = roadMesh.origin[1];
    const kerb = hexToRgba(surface.kerb);
    const asphalt = hexToRgba(surface.asphalt);
    const tunnelAsphalt = tunnelColor(asphalt, hexToRgba(ui.bg));
    // Class colours at city scale, one asphalt colour when zoomed in (blending with the line style).
    const common = {
      ...meshCoordinates(roadMesh.origin),
      lineScale: lineScale(zoom),
      classMix: lineFade(zoom),
      kerbPx: kerbPx(zoom, lat),
      asphalt,
    };
    // Level by level from the lowest: each level's kerbs, then its surfaces (inside the layer).
    const layers = roadMesh.levels.map(
      (mesh, i) =>
        new RoadMeshLayer({
          ...common,
          id: `roads-${mesh.level}`,
          mesh,
          styles: styles[i]!,
          edges: edges[i]!,
          asphalt: mesh.level < 0 ? tunnelAsphalt : asphalt,
          kerbColor: [kerb[0], kerb[1], kerb[2], mesh.level < 0 ? 0 : Math.round(255 * kerbOpacity(zoom))],
          pickable: true,
        }),
    );
    if (selection) {
      layers.push(
        new RoadMeshLayer({
          ...common,
          id: "selected",
          mesh: selection.mesh,
          styles: selection.styles,
          edges: selection.edges,
          kerbPx: common.kerbPx + 3,
          kerbColor: hexToRgba(ui.accent),
        }),
      );
    }
    o.setProps({
      layers,
      // The picking colour of a road surface is its edge index.
      onClick: (pick) => selectEdge(pick.layer?.id.startsWith("roads-") && pick.index >= 0 ? pick.index : null),
      getCursor: ({ isHovering, isDragging }) => (isDragging ? "grabbing" : isHovering ? "pointer" : "grab"),
    });
  }, [roadMesh, edges, styles, selection, surface, zoom, ui.accent, ui.bg]);

  return <div ref={container} className="map" />;
}

function applyLand(m: MapLibreMap, land: Record<"water" | "forest" | "green", string>) {
  m.setPaintProperty("green", "fill-color", ["match", ["get", "c"], "forest", land.forest, land.green]);
  m.setPaintProperty("water", "fill-color", land.water);
  m.setPaintProperty("rivers", "line-color", land.water);
}
