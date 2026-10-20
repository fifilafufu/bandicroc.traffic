//! OpenStreetMap import (.osm.pbf and .osm XML) into a road network, classified using profile rules.
//!
//! Reading produces [`RawData`] (road ways with their tags, plus node coordinates); [`build`]
//! turns it into a [`tm_network::Network`] using the country profile. Both file formats go
//! through the same builder, so the small XML fixtures in the tests exercise the same code as
//! real `.osm.pbf` extracts.

mod basemap;
mod build;
mod pbf;
mod speed;
mod xml;

pub use basemap::{build_base_map, land_cover, water_line};
pub use build::{BuildSummary, build};
pub use pbf::read_pbf;
pub use xml::read_xml;

use std::collections::HashMap;
use tm_msg::Message;

/// One OSM way that has a `highway` tag.
#[derive(Debug, Clone, PartialEq)]
pub struct RawWay {
    pub id: i64,
    pub nodes: Vec<i64>,
    pub tags: HashMap<String, String>,
}

/// A multipolygon relation with land cover tags (only its way members matter here).
#[derive(Debug, Clone, PartialEq)]
pub struct RawRelation {
    pub id: i64,
    pub tags: HashMap<String, String>,
    pub members: Vec<RelationMember>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RelationMember {
    pub way: i64,
    /// Outer ring part (otherwise an inner ring, i.e. a hole).
    pub outer: bool,
}

/// What the importer needs from an OSM file.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RawData {
    /// Road ways (with a `highway` tag).
    pub ways: Vec<RawWay>,
    /// `[lon, lat]` by OSM node id.
    pub coords: HashMap<i64, [f64; 2]>,
    /// Ways for the base map: land cover areas, rivers, and members of land cover multipolygons.
    pub cover_ways: Vec<RawWay>,
    /// Land cover multipolygon relations.
    pub relations: Vec<RawRelation>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ImportError {
    Cancelled,
    Failed(Message),
}

/// Progress reporting and cancellation, supplied by the job runner (or a no-op in tests).
pub trait Progress {
    /// `fraction` from 0 to 1 for the whole import.
    fn report(&self, fraction: f32);
    fn cancelled(&self) -> bool;
}

/// For callers that do not need progress (tests, command-line tools).
pub struct NoProgress;

impl Progress for NoProgress {
    fn report(&self, _: f32) {}
    fn cancelled(&self) -> bool {
        false
    }
}
