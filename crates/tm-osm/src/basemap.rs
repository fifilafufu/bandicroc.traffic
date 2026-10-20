//! The base map: water, forests and green areas (closed ways and multipolygons with holes) and
//! rivers as lines. Outlines are smoothed like the roads: simplified (2 m for water, 5 m for greenery), then their
//! corners rounded (never by more than half a side, so they stay in place). Generic OSM tagging,
//! not country-specific.

use crate::{RawData, RawWay};
use std::collections::HashMap;
use tm_network::{BaseMap, CoverArea, LandCover, WaterLine, WaterLineKind};
use tm_roadgfx::{CurveDetail, Projection, smooth};

/// Curves of the base map: coarser than roads (it is large and only a background); gentle bends
/// of natural outlines are left as they are.
const CURVES: CurveDetail = CurveDetail {
    tolerance_m: 0.5,
    max_step: 30.0 * std::f64::consts::PI / 180.0,
    min_turn: 18.0 * std::f64::consts::PI / 180.0,
    min_steps: 1,
};
/// Rivers drawn as lines: simplify tolerance and rounding radius.
const RIVER_SIMPLIFY_M: f64 = 2.0;
const RIVER_RADIUS_M: f64 = 40.0;

/// Simplify tolerance and corner rounding radius per kind of area (water edges are the most
/// visible, so they keep the most detail).
fn smoothing_m(cover: LandCover) -> (f64, f64) {
    match cover {
        LandCover::Water => (2.0, 25.0),
        LandCover::Forest => (5.0, 25.0),
        LandCover::Green => (5.0, 20.0),
    }
}

/// Smaller areas are left out: tiny grass strips along roads make up most of the data but are
/// invisible at city scale and add nothing at street scale (keeps the map light on weak PCs).
fn min_area_m2(cover: LandCover) -> f64 {
    match cover {
        LandCover::Water => 200.0,
        LandCover::Forest => 1_000.0,
        LandCover::Green => 2_500.0,
    }
}

/// Area of a ring in m² (shoelace formula in local metres).
fn ring_area_m2(ring: &[[f64; 2]]) -> f64 {
    let lat0 = ring[0][1].to_radians();
    let (kx, ky) = (111_320.0 * lat0.cos(), 110_540.0);
    let mut sum = 0.0;
    for w in ring.windows(2) {
        sum += (w[0][0] * kx) * (w[1][1] * ky) - (w[1][0] * kx) * (w[0][1] * ky);
    }
    sum.abs() / 2.0
}

pub fn land_cover(tags: &HashMap<String, String>) -> Option<LandCover> {
    let t = |k: &str| tags.get(k).map(String::as_str);
    match (t("natural"), t("landuse"), t("leisure"), t("waterway")) {
        (Some("water"), ..) | (_, Some("reservoir" | "basin"), ..) | (.., Some("riverbank")) => Some(LandCover::Water),
        (Some("wood"), ..) | (_, Some("forest"), ..) => Some(LandCover::Forest),
        (Some("grassland" | "heath" | "scrub"), ..)
        | (
            _,
            Some("grass" | "meadow" | "village_green" | "recreation_ground" | "allotments" | "cemetery" | "orchard"),
            ..,
        )
        | (_, _, Some("park" | "garden" | "recreation_ground"), _) => Some(LandCover::Green),
        _ => None,
    }
}

pub fn water_line(tags: &HashMap<String, String>) -> Option<WaterLineKind> {
    match tags.get("waterway").map(String::as_str) {
        Some("river") => Some(WaterLineKind::River),
        Some("canal") => Some(WaterLineKind::Canal),
        Some("stream") => Some(WaterLineKind::Stream),
        _ => None,
    }
}

pub fn build_base_map(data: &RawData) -> BaseMap {
    let coords =
        |nodes: &[i64]| -> Option<Vec<[f64; 2]>> { nodes.iter().map(|n| data.coords.get(n).copied()).collect() };
    let mut map = BaseMap::default();

    for way in &data.cover_ways {
        if let Some(cover) = land_cover(&way.tags)
            && is_closed(&way.nodes)
            && let Some(ring) = coords(&way.nodes)
            && ring_area_m2(&ring) >= min_area_m2(cover)
            && let Some(outer) = smooth_ring(&ring, cover)
        {
            map.areas.push(CoverArea { cover, outer, holes: Vec::new() });
        }
        if let Some(kind) = water_line(&way.tags) {
            // Split where the extract cut the river off, like roads.
            let mut part: Vec<[f64; 2]> = Vec::new();
            for n in &way.nodes {
                match data.coords.get(n) {
                    Some(p) => part.push(*p),
                    None => flush_line(&mut map, kind, &mut part),
                }
            }
            flush_line(&mut map, kind, &mut part);
        }
    }

    let by_id: HashMap<i64, &RawWay> = data.cover_ways.iter().map(|w| (w.id, w)).collect();
    let mut dropped = 0;
    for rel in &data.relations {
        let Some(cover) = land_cover(&rel.tags) else {
            continue;
        };
        let pieces = |outer: bool| -> Vec<Vec<i64>> {
            rel.members
                .iter()
                .filter(|m| m.outer == outer)
                .filter_map(|m| by_id.get(&m.way).map(|w| w.nodes.clone()))
                .collect()
        };
        let (outers, open_outer) = assemble_rings(pieces(true));
        let (inners, _) = assemble_rings(pieces(false));
        dropped += open_outer;
        let inner_rings: Vec<Vec<[f64; 2]>> = inners.iter().filter_map(|r| coords(r)).collect();
        for ring in outers.iter().filter_map(|r| coords(r)).filter(|r| ring_area_m2(r) >= min_area_m2(cover)) {
            let holes: Vec<Vec<[f64; 2]>> = inner_rings
                .iter()
                .filter(|h| point_in_ring(h[0], &ring))
                .filter_map(|h| smooth_ring(h, cover))
                .collect();
            if let Some(outer) = smooth_ring(&ring, cover) {
                map.areas.push(CoverArea { cover, outer, holes });
            }
        }
    }
    if dropped > 0 {
        // Typically areas cut by the edge of the extract; their river lines are still drawn.
        log::info!("base map: {dropped} multipolygon outlines could not be closed and were skipped");
    }
    map
}

fn flush_line(map: &mut BaseMap, kind: WaterLineKind, part: &mut Vec<[f64; 2]>) {
    let points = smooth_lonlat(&std::mem::take(part), RIVER_SIMPLIFY_M, RIVER_RADIUS_M);
    if points.len() >= 2 {
        map.water_lines.push(WaterLine { kind, points });
    }
}

fn is_closed(nodes: &[i64]) -> bool {
    nodes.len() >= 4 && nodes.first() == nodes.last()
}

/// Joins way pieces end to end into closed rings. Returns the rings and how many pieces could
/// not be closed (outlines cut by the edge of an extract).
fn assemble_rings(pieces: Vec<Vec<i64>>) -> (Vec<Vec<i64>>, usize) {
    let mut rings = Vec::new();
    let mut open: Vec<Vec<i64>> = Vec::new();
    for p in pieces.into_iter().filter(|p| p.len() >= 2) {
        if is_closed(&p) {
            rings.push(p);
        } else {
            open.push(p);
        }
    }
    let mut used = vec![false; open.len()];
    let mut by_end: HashMap<i64, Vec<usize>> = HashMap::new();
    for (i, p) in open.iter().enumerate() {
        by_end.entry(p[0]).or_default().push(i);
        by_end.entry(p[p.len() - 1]).or_default().push(i);
    }
    let mut unclosed = 0;
    for start in 0..open.len() {
        if used[start] {
            continue;
        }
        used[start] = true;
        let mut ring = open[start].clone();
        loop {
            if ring.len() >= 4 && ring.first() == ring.last() {
                rings.push(ring);
                break;
            }
            let end = ring[ring.len() - 1];
            let next = by_end.get(&end).and_then(|c| c.iter().copied().find(|&j| !used[j]));
            let Some(j) = next else {
                unclosed += 1;
                break;
            };
            used[j] = true;
            let piece = &open[j];
            if piece[0] == end {
                ring.extend_from_slice(&piece[1..]);
            } else {
                ring.extend(piece.iter().rev().skip(1));
            }
        }
    }
    (rings, unclosed)
}

fn point_in_ring(p: [f64; 2], ring: &[[f64; 2]]) -> bool {
    let mut inside = false;
    let mut j = ring.len() - 1;
    for i in 0..ring.len() {
        let (a, b) = (ring[i], ring[j]);
        if (a[1] > p[1]) != (b[1] > p[1]) && p[0] < (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1]) + a[0] {
            inside = !inside;
        }
        j = i;
    }
    inside
}

/// Smooths a closed ring; `None` if too little is left to draw.
fn smooth_ring(ring: &[[f64; 2]], cover: LandCover) -> Option<Vec<[f64; 2]>> {
    let (simplify_m, radius_m) = smoothing_m(cover);
    let s = smooth_lonlat(ring, simplify_m, radius_m);
    (s.len() >= 4).then_some(s)
}

/// Simplifies and rounds a line or closed ring, in metres around its first point.
fn smooth_lonlat(points: &[[f64; 2]], simplify_m: f64, radius_m: f64) -> Vec<[f64; 2]> {
    if points.len() < 3 {
        return points.to_vec();
    }
    let p = Projection::new(points[0]);
    let local: Vec<_> = points.iter().map(|q| p.to_local(*q)).collect();
    smooth(&local, simplify_m, radius_m, CURVES).into_iter().map(|v| p.to_lonlat(v)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::read_xml;

    const FIXTURE: &str = r#"<osm>
      <node id="1" lat="52.40" lon="16.90"/><node id="2" lat="52.40" lon="16.91"/>
      <node id="3" lat="52.41" lon="16.91"/><node id="4" lat="52.41" lon="16.90"/>
      <node id="11" lat="52.402" lon="16.902"/><node id="12" lat="52.402" lon="16.904"/>
      <node id="13" lat="52.404" lon="16.904"/><node id="14" lat="52.404" lon="16.902"/>
      <node id="21" lat="52.42" lon="16.90"/><node id="22" lat="52.42" lon="16.91"/><node id="23" lat="52.43" lon="16.905"/>
      <node id="31" lat="52.39" lon="16.89"/><node id="32" lat="52.395" lon="16.95"/>
      <node id="40" lat="52.38" lon="16.90"/>
      <!-- a road, so the file counts as a road file -->
      <way id="900"><nd ref="1"/><nd ref="2"/><tag k="highway" v="residential"/></way>
      <!-- forest multipolygon: outer ring made of two ways, with a clearing (hole) -->
      <way id="101"><nd ref="1"/><nd ref="2"/><nd ref="3"/></way>
      <way id="102"><nd ref="1"/><nd ref="4"/><nd ref="3"/></way>
      <way id="103"><nd ref="11"/><nd ref="12"/><nd ref="13"/><nd ref="14"/><nd ref="11"/></way>
      <relation id="500"><member type="way" ref="101" role="outer"/><member type="way" ref="102" role="outer"/>
        <member type="way" ref="103" role="inner"/><tag k="type" v="multipolygon"/><tag k="landuse" v="forest"/></relation>
      <!-- a park as a closed way -->
      <way id="200"><nd ref="21"/><nd ref="22"/><nd ref="23"/><nd ref="21"/><tag k="leisure" v="park"/></way>
      <!-- a river line -->
      <way id="300"><nd ref="31"/><nd ref="32"/><tag k="waterway" v="river"/><tag k="name" v="Warta"/></way>
      <!-- a lake cut by the extract (node 99 missing): skipped, never drawn wrongly -->
      <way id="400"><nd ref="40"/><nd ref="99"/><nd ref="1"/><nd ref="40"/><tag k="natural" v="water"/></way>
    </osm>"#;

    #[test]
    fn reads_areas_with_holes_and_rivers() {
        let raw = read_xml(FIXTURE, "base.osm").unwrap();
        let map = build_base_map(&raw);
        let forest = map.areas.iter().find(|a| a.cover == LandCover::Forest).expect("forest");
        assert_eq!(forest.outer.first(), forest.outer.last(), "closed ring");
        assert_eq!(forest.holes.len(), 1, "the clearing");
        assert!(map.areas.iter().any(|a| a.cover == LandCover::Green), "park");
        assert!(!map.areas.iter().any(|a| a.cover == LandCover::Water), "cut-off lake skipped");
        assert_eq!(map.water_lines.len(), 1);
        assert_eq!(map.water_lines[0].kind, WaterLineKind::River);
    }

    #[test]
    fn classifies_land_cover_tags() {
        let t = |k: &str, v: &str| HashMap::from([(k.to_owned(), v.to_owned())]);
        assert_eq!(land_cover(&t("natural", "water")), Some(LandCover::Water));
        assert_eq!(land_cover(&t("landuse", "forest")), Some(LandCover::Forest));
        assert_eq!(land_cover(&t("landuse", "allotments")), Some(LandCover::Green));
        assert_eq!(land_cover(&t("leisure", "park")), Some(LandCover::Green));
        assert_eq!(land_cover(&t("landuse", "farmland")), None, "fields stay background");
        assert_eq!(land_cover(&t("building", "yes")), None);
    }

    #[test]
    fn area_of_a_ring() {
        // About 100 m × 100 m at Poznań's latitude.
        let lat = 52.4_f64;
        let dlon = 100.0 / (111_320.0 * lat.to_radians().cos());
        let dlat = 100.0 / 110_540.0;
        let ring = vec![[16.9, lat], [16.9 + dlon, lat], [16.9 + dlon, lat + dlat], [16.9, lat + dlat], [16.9, lat]];
        assert!((ring_area_m2(&ring) - 10_000.0).abs() < 1.0);
    }

    #[test]
    fn rings_join_pieces_in_either_direction() {
        let (rings, open) = assemble_rings(vec![vec![1, 2, 3], vec![5, 4, 3], vec![5, 6, 1], vec![7, 8]]);
        assert_eq!(rings.len(), 1);
        assert_eq!(open, 1, "the 7-8 piece cannot close");
        let r = &rings[0];
        assert_eq!((r.first(), r.last(), r.len()), (Some(&1), Some(&1), 7));
    }

    #[test]
    fn smoothing_drops_tiny_wiggles_and_rounds_corners_in_place() {
        // A straight line with 0.5 m wiggles collapses to its ends.
        let wiggly: Vec<[f64; 2]> =
            (0..20).map(|i| [16.9 + i as f64 * 1e-4, 52.4 + if i % 2 == 0 { 0.0 } else { 4e-6 }]).collect();
        assert_eq!(smooth_lonlat(&wiggly, RIVER_SIMPLIFY_M, RIVER_RADIUS_M).len(), 2);
        // A 50 m corner becomes a curve, with the ends where they were.
        let corner = vec![[16.9, 52.4], [16.9007, 52.4], [16.9007, 52.4005]];
        let out = smooth_lonlat(&corner, 2.0, 25.0);
        assert!(out.len() > 5);
        assert_eq!((out[0], out[out.len() - 1]), (corner[0], corner[2]));
    }
}
