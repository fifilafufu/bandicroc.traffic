//! Reading `.osm` XML (as written by JOSM or returned by the Overpass API). Used for small files
//! and for the hand-written test networks.

use crate::basemap::{land_cover, water_line};
use crate::{ImportError, RawData, RawRelation, RawWay, RelationMember};
use quick_xml::events::{BytesStart, Event};
use quick_xml::{Reader, XmlVersion};
use std::collections::{HashMap, HashSet};
use tm_msg::Message;

enum Current {
    None,
    Way(RawWay),
    Relation(RawRelation),
}

pub fn read_xml(xml: &str, file_name: &str) -> Result<RawData, ImportError> {
    let bad = || ImportError::Failed(Message::new("import.error.format").text("file", file_name));
    let mut reader = Reader::from_str(xml);
    let mut coords = HashMap::new();
    let mut all_ways: Vec<RawWay> = Vec::new();
    let mut relations: Vec<RawRelation> = Vec::new();
    let mut current = Current::None;

    loop {
        let event = reader.read_event().map_err(|e| {
            log::error!("invalid OSM XML {file_name}: {e}");
            bad()
        })?;
        let (start, is_empty) = match &event {
            Event::Start(e) => (Some(e), false),
            Event::Empty(e) => (Some(e), true),
            _ => (None, false),
        };
        if let Some(e) = start {
            match e.name().as_ref() {
                "node" => {
                    let parsed = (
                        attr(e, "id").map(|v| v.parse::<i64>()),
                        attr(e, "lat").map(|v| v.parse::<f64>()),
                        attr(e, "lon").map(|v| v.parse::<f64>()),
                    );
                    if let (Some(Ok(id)), Some(Ok(lat)), Some(Ok(lon))) = parsed {
                        coords.insert(id, [lon, lat]);
                    }
                }
                "way" => {
                    let id = attr(e, "id").and_then(|v| v.parse().ok()).ok_or_else(bad)?;
                    let way = RawWay { id, nodes: Vec::new(), tags: HashMap::new() };
                    if is_empty {
                        all_ways.push(way);
                    } else {
                        current = Current::Way(way);
                    }
                }
                "relation" if !is_empty => {
                    let id = attr(e, "id").and_then(|v| v.parse().ok()).ok_or_else(bad)?;
                    current = Current::Relation(RawRelation { id, tags: HashMap::new(), members: Vec::new() });
                }
                "nd" => {
                    if let (Current::Way(way), Some(r)) = (&mut current, attr(e, "ref").and_then(|v| v.parse().ok())) {
                        way.nodes.push(r);
                    }
                }
                "member" => {
                    if let Current::Relation(rel) = &mut current
                        && attr(e, "type").as_deref() == Some("way")
                        && let Some(r) = attr(e, "ref").and_then(|v| v.parse().ok())
                    {
                        rel.members.push(RelationMember { way: r, outer: attr(e, "role").as_deref() != Some("inner") });
                    }
                }
                "tag" => {
                    if let (Some(k), Some(v)) = (attr(e, "k"), attr(e, "v")) {
                        match &mut current {
                            Current::Way(w) => {
                                w.tags.insert(k, v);
                            }
                            Current::Relation(r) => {
                                r.tags.insert(k, v);
                            }
                            Current::None => {}
                        }
                    }
                }
                _ => {}
            }
        }
        match event {
            Event::End(e) if matches!(e.name().as_ref(), "way" | "relation") => {
                match std::mem::replace(&mut current, Current::None) {
                    Current::Way(w) => all_ways.push(w),
                    Current::Relation(r) => relations.push(r),
                    Current::None => {}
                }
            }
            Event::Eof => break,
            _ => {}
        }
    }

    relations
        .retain(|r| r.tags.get("type").map(String::as_str) == Some("multipolygon") && land_cover(&r.tags).is_some());
    let members: HashSet<i64> = relations.iter().flat_map(|r| r.members.iter().map(|m| m.way)).collect();
    let mut data = RawData { coords, relations, ..RawData::default() };
    for way in all_ways {
        if members.contains(&way.id) || land_cover(&way.tags).is_some() || water_line(&way.tags).is_some() {
            data.cover_ways.push(way.clone());
        }
        if way.tags.contains_key("highway") {
            data.ways.push(way);
        }
    }
    if data.ways.is_empty() {
        return Err(ImportError::Failed(Message::new("import.error.noRoads").text("file", file_name)));
    }
    Ok(data)
}

fn attr(e: &BytesStart, name: &str) -> Option<String> {
    e.try_get_attribute(name)
        .ok()
        .flatten()
        .and_then(|a| a.normalized_value(XmlVersion::Implicit1_0).ok().map(|v| v.into_owned()))
}
