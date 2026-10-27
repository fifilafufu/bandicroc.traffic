//! Road network: nodes, undirected edges for drawing and directed links for assignment.
//!
//! An **edge** is a road segment between two nodes (junctions or dead ends) with its shape; the
//! map draws and picks edges. Each edge has one or two directed **links** (one per allowed
//! direction), which carry what the traffic model needs: lanes, free-flow speed and capacity.
//! Edges are stored in drawing order (lowest road class first), so higher classes are drawn on top.

mod basemap;

pub use basemap::{BaseMap, City, CoverArea, LandCover, WaterLine, WaterLineKind};
use serde::{Deserialize, Serialize};

/// Bump when the layout changes, so old caches are rebuilt instead of misread.
pub const NETWORK_FORMAT_VERSION: u32 = 6;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Network {
    pub nodes: Vec<Node>,
    pub edges: Vec<Edge>,
    pub links: Vec<Link>,
    /// Shape points of all edges, `[lon, lat]` in degrees; each edge refers to a range.
    pub points: Vec<[f64; 2]>,
    /// Road class keys by index (`Edge::class`), in the profile's hierarchy order.
    pub class_keys: Vec<String>,
    pub bounds: Bounds,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Bounds {
    pub min_lon: f64,
    pub min_lat: f64,
    pub max_lon: f64,
    pub max_lat: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Node {
    pub osm_id: i64,
    pub lon: f64,
    pub lat: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Area {
    Urban,
    Rural,
}

/// How a road got its class (shown in the road info panel, so students see the reasoning).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ClassSource {
    /// The official class tag in OSM.
    OfficialTag,
    /// The road number (e.g. A2, S11).
    RoadNumber,
    /// The standard class of the administrative category (national, county…).
    Category,
    /// Only the OSM road type was available.
    OsmType,
    /// A ramp: the class of the most important road it serves.
    Ramp,
}

/// Why a class was raised above what the rules gave, if it was.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ClassUpgrade {
    None,
    /// The cross-section (lanes per direction) belongs to a higher class.
    Lanes,
    /// Most of the named route has a higher class.
    RouteContinuity,
}

/// Where a link's free-flow speed came from (shown in the road info panel).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SpeedSource {
    /// A numeric `maxspeed` tag.
    MaxspeedTag,
    /// A speed zone code such as "PL:urban".
    ZoneCode,
    /// No speed information in OSM: the class default from the profile.
    ClassDefault,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Edge {
    pub from: u32,
    pub to: u32,
    /// Index into `Network::points`.
    pub first_point: u32,
    pub point_count: u32,
    /// Index into `Network::class_keys`.
    pub class: u8,
    pub class_source: ClassSource,
    pub upgrade: ClassUpgrade,
    pub ramp: bool,
    /// Part of a roundabout ring (`junction=roundabout` or `circular`); drawn as a fitted ring.
    pub roundabout: bool,
    /// Vertical level from OSM (`layer`, or bridge = 1, tunnel = −1); drawn from low to high.
    pub layer: i8,
    pub area: Area,
    pub length_m: f32,
    pub osm_way: i64,
    pub name: Option<String>,
    /// Road numbers, e.g. "S11;E261".
    pub road_ref: Option<String>,
    /// Link in the edge's drawing direction (from → to), if that direction is open.
    pub forward: Option<u32>,
    /// Link in the opposite direction, if open.
    pub backward: Option<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Link {
    pub edge: u32,
    pub from: u32,
    pub to: u32,
    pub lanes: u8,
    /// Posted limit in this direction, if OSM has one.
    pub maxspeed_kmh: Option<f32>,
    pub free_flow_speed_kmh: f32,
    pub speed_source: SpeedSource,
    /// All lanes together, in passenger car units per hour.
    pub capacity_pcu_h: f32,
    pub length_m: f32,
}

impl Network {
    pub fn edge_points(&self, edge: &Edge) -> &[[f64; 2]] {
        let start = edge.first_point as usize;
        &self.points[start..start + edge.point_count as usize]
    }

    /// Free-flow travel time of a link in seconds.
    pub fn free_flow_time_s(link: &Link) -> f32 {
        link.length_m / (link.free_flow_speed_kmh / 3.6)
    }
}

/// Great-circle distance in metres (haversine, mean Earth radius).
pub fn distance_m(a: [f64; 2], b: [f64; 2]) -> f64 {
    const EARTH_RADIUS_M: f64 = 6_371_008.8;
    let (lon1, lat1, lon2, lat2) = (a[0].to_radians(), a[1].to_radians(), b[0].to_radians(), b[1].to_radians());
    let h = ((lat2 - lat1) / 2.0).sin().powi(2) + lat1.cos() * lat2.cos() * ((lon2 - lon1) / 2.0).sin().powi(2);
    2.0 * EARTH_RADIUS_M * h.sqrt().asin()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn distance_matches_known_values() {
        // One degree of latitude is about 111.2 km.
        let d = distance_m([16.9, 52.0], [16.9, 53.0]);
        assert!((d - 111_195.0).abs() < 50.0, "{d}");
        // Two points in central Poznań, about 400 m apart.
        let d = distance_m([16.9287, 52.4071], [16.9342, 52.4084]);
        assert!((350.0..450.0).contains(&d), "{d}");
    }

    #[test]
    fn free_flow_time() {
        let link = Link {
            edge: 0,
            from: 0,
            to: 1,
            lanes: 1,
            maxspeed_kmh: None,
            free_flow_speed_kmh: 36.0,
            speed_source: SpeedSource::ClassDefault,
            capacity_pcu_h: 800.0,
            length_m: 1000.0,
        };
        assert!((Network::free_flow_time_s(&link) - 100.0).abs() < 1e-3);
    }
}
