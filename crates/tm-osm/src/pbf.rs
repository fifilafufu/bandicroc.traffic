//! Reading `.osm.pbf` files in three passes: land cover relations (to know which ways form
//! multipolygons), then road and base-map ways, then the coordinates of just the nodes those ways
//! use. Progress covers 0–0.8 of the import (building takes the rest).

use crate::basemap::{land_cover, water_line};
use crate::{ImportError, Progress, RawData, RawRelation, RawWay, RelationMember};
use osmpbf::{BlobDecode, BlobReader, Element, RelMemberType};
use std::collections::{HashMap, HashSet};
use std::path::Path;
use tm_msg::Message;

/// Progress shares of the three passes (they add up to 0.8).
const PASSES: [(f32, f32); 3] = [(0.0, 0.15), (0.15, 0.35), (0.5, 0.3)];

fn tags_of<'a>(tags: impl Iterator<Item = (&'a str, &'a str)>) -> HashMap<String, String> {
    tags.map(|(k, v)| (k.to_owned(), v.to_owned())).collect()
}

pub fn read_pbf(path: &Path, progress: &dyn Progress) -> Result<RawData, ImportError> {
    let file_name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let size = std::fs::metadata(path)
        .map_err(|e| {
            log::error!("cannot read {}: {e}", path.display());
            ImportError::Failed(Message::new("import.error.read").text("file", &file_name))
        })?
        .len()
        .max(1) as f32;
    let corrupt = |e: osmpbf::Error| {
        log::error!("invalid OSM PBF {}: {e}", path.display());
        ImportError::Failed(Message::new("import.error.format").text("file", &file_name))
    };
    let report = |pass: usize, offset: u64| {
        let (start, share) = PASSES[pass];
        progress.report(start + share * offset as f32 / size);
    };

    // Pass 1: land cover multipolygons and the ways they are made of.
    let mut relations = Vec::new();
    let mut member_ways: HashSet<i64> = HashSet::new();
    for_each_block(path, &corrupt, progress, |offset, block| {
        report(0, offset);
        for element in block.elements() {
            if let Element::Relation(r) = element {
                if !r.tags().any(|(k, v)| k == "type" && v == "multipolygon") {
                    continue;
                }
                let tags = tags_of(r.tags());
                if land_cover(&tags).is_none() {
                    continue;
                }
                let members: Vec<RelationMember> = r
                    .members()
                    .filter(|m| m.member_type == RelMemberType::Way)
                    .map(|m| RelationMember { way: m.member_id, outer: m.role().map_or(true, |role| role != "inner") })
                    .collect();
                member_ways.extend(members.iter().map(|m| m.way));
                relations.push(RawRelation { id: r.id(), tags, members });
            }
        }
    })?;

    // Pass 2: roads, and ways for the base map.
    let mut ways = Vec::new();
    let mut cover_ways = Vec::new();
    let mut needed: HashSet<i64> = HashSet::new();
    for_each_block(path, &corrupt, progress, |offset, block| {
        report(1, offset);
        for element in block.elements() {
            if let Element::Way(way) = element {
                let is_road = way.tags().any(|(k, _)| k == "highway");
                let is_member = member_ways.contains(&way.id());
                let is_cover = way.tags().any(|(k, _)| matches!(k, "natural" | "landuse" | "leisure" | "waterway"));
                if !(is_road || is_member || is_cover) {
                    continue;
                }
                let tags = tags_of(way.tags());
                let cover = is_member || land_cover(&tags).is_some() || water_line(&tags).is_some();
                if !(is_road || cover) {
                    continue;
                }
                let nodes: Vec<i64> = way.refs().collect();
                needed.extend(nodes.iter().copied());
                let raw = RawWay { id: way.id(), nodes, tags };
                if is_road && cover {
                    cover_ways.push(raw.clone());
                    ways.push(raw);
                } else if is_road {
                    ways.push(raw);
                } else {
                    cover_ways.push(raw);
                }
            }
        }
    })?;
    if ways.is_empty() {
        return Err(ImportError::Failed(Message::new("import.error.noRoads").text("file", &file_name)));
    }

    // Pass 3: coordinates of the nodes those ways use.
    let mut coords: HashMap<i64, [f64; 2]> = HashMap::with_capacity(needed.len());
    for_each_block(path, &corrupt, progress, |offset, block| {
        report(2, offset);
        for element in block.elements() {
            match element {
                Element::DenseNode(n) if needed.contains(&n.id()) => {
                    coords.insert(n.id(), [n.lon(), n.lat()]);
                }
                Element::Node(n) if needed.contains(&n.id()) => {
                    coords.insert(n.id(), [n.lon(), n.lat()]);
                }
                _ => {}
            }
        }
    })?;
    log::info!(
        "read {} road ways, {} base map ways, {} land cover relations and {} nodes from {}",
        ways.len(),
        cover_ways.len(),
        relations.len(),
        coords.len(),
        path.display()
    );
    Ok(RawData { ways, coords, cover_ways, relations })
}

/// Calls `f` for every data block with the block's byte offset; stops early on cancellation.
fn for_each_block(
    path: &Path,
    corrupt: &dyn Fn(osmpbf::Error) -> ImportError,
    progress: &dyn Progress,
    mut f: impl FnMut(u64, &osmpbf::PrimitiveBlock),
) -> Result<(), ImportError> {
    let reader = BlobReader::from_path(path).map_err(corrupt)?;
    for blob in reader {
        if progress.cancelled() {
            return Err(ImportError::Cancelled);
        }
        let blob = blob.map_err(corrupt)?;
        let offset = blob.offset().map(|o| o.0).unwrap_or(0);
        if let BlobDecode::OsmData(block) = blob.decode().map_err(corrupt)? {
            f(offset, &block);
        }
    }
    Ok(())
}
