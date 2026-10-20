//! The base map under the roads: water, forests and green areas, and rivers as lines.
//! Purely visual context for orientation; the traffic model does not use it.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum LandCover {
    Water,
    Forest,
    /// Parks, gardens, allotments, cemeteries, grass and meadows.
    Green,
}

impl LandCover {
    /// Key used by the UI (colour settings, map styling).
    pub fn key(self) -> &'static str {
        match self {
            LandCover::Water => "water",
            LandCover::Forest => "forest",
            LandCover::Green => "green",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum WaterLineKind {
    River,
    Canal,
    Stream,
}

impl WaterLineKind {
    pub fn key(self) -> &'static str {
        match self {
            WaterLineKind::River => "river",
            WaterLineKind::Canal => "canal",
            WaterLineKind::Stream => "stream",
        }
    }
}

/// One polygon: an outer ring and its holes, `[lon, lat]`, rings closed (first = last).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CoverArea {
    pub cover: LandCover,
    pub outer: Vec<[f64; 2]>,
    pub holes: Vec<Vec<[f64; 2]>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WaterLine {
    pub kind: WaterLineKind,
    pub points: Vec<[f64; 2]>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct BaseMap {
    pub areas: Vec<CoverArea>,
    pub water_lines: Vec<WaterLine>,
}

/// Everything imported for one city: the road network and the base map.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct City {
    pub network: crate::Network,
    pub base_map: BaseMap,
}

impl BaseMap {
    /// GeoJSON FeatureCollection for MapLibre: polygons with property `c` = water/forest/green,
    /// lines with `c` = river/canal/stream. Coordinates rounded to 6 decimals (about 0.1 m), so the
    /// importer's smoothed curves stay smooth.
    pub fn to_geojson(&self) -> String {
        use std::fmt::Write;
        fn ring(out: &mut String, pts: &[[f64; 2]]) {
            out.push('[');
            for (i, p) in pts.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                let _ = write!(out, "[{:.6},{:.6}]", p[0], p[1]);
            }
            out.push(']');
        }
        let mut out = String::from(r#"{"type":"FeatureCollection","features":["#);
        let mut first = true;
        let mut sep = |out: &mut String| {
            if !std::mem::take(&mut first) {
                out.push(',');
            }
        };
        for a in &self.areas {
            sep(&mut out);
            let _ = write!(
                out,
                r#"{{"type":"Feature","properties":{{"c":"{}"}},"geometry":{{"type":"Polygon","coordinates":["#,
                a.cover.key()
            );
            ring(&mut out, &a.outer);
            for h in &a.holes {
                out.push(',');
                ring(&mut out, h);
            }
            out.push_str("]}}");
        }
        for l in &self.water_lines {
            sep(&mut out);
            let _ = write!(
                out,
                r#"{{"type":"Feature","properties":{{"c":"{}"}},"geometry":{{"type":"LineString","coordinates":"#,
                l.kind.key()
            );
            ring(&mut out, &l.points);
            out.push_str("}}");
        }
        out.push_str("]}");
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn geojson_has_polygons_with_holes_and_lines() {
        let map = BaseMap {
            areas: vec![CoverArea {
                cover: LandCover::Forest,
                outer: vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 0.0]],
                holes: vec![vec![[0.2, 0.1], [0.3, 0.1], [0.3, 0.2], [0.2, 0.1]]],
            }],
            water_lines: vec![WaterLine { kind: WaterLineKind::River, points: vec![[16.9, 52.4], [16.95, 52.41]] }],
        };
        let json = map.to_geojson();
        let v: serde_json::Value = serde_json::from_str(&json).expect("valid JSON");
        let f = &v["features"];
        assert_eq!(f[0]["properties"]["c"], "forest");
        assert_eq!(f[0]["geometry"]["coordinates"].as_array().unwrap().len(), 2, "outer + hole");
        assert_eq!(f[1]["geometry"]["type"], "LineString");
        assert_eq!(f[1]["geometry"]["coordinates"][1][0], 16.95);
        assert_eq!(BaseMap::default().to_geojson(), r#"{"type":"FeatureCollection","features":[]}"#);
    }
}
