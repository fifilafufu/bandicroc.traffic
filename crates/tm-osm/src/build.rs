//! Turning raw OSM roads into a network: classify, split at junctions, resolve ramp classes,
//! and give each direction its lanes, free-flow speed and capacity from the profile.

use crate::speed::{self, Maxspeed};
use crate::{ImportError, Progress, RawData};
use std::collections::{HashMap, HashSet};
use tm_msg::Message;
use tm_network::{Area, Bounds, ClassSource, ClassUpgrade, Edge, Link, Network, Node, SpeedSource, distance_m};
use tm_profile::{Area as ProfileArea, Profile, RoadClass, RuleKind};

/// Progress share of the build (reading takes the first 80 %).
const BUILD_START: f32 = 0.8;
const MAX_LANES: u8 = 8;

#[derive(Debug, Clone, PartialEq)]
pub struct BuildSummary {
    pub nodes: usize,
    pub edges: usize,
    pub links: usize,
    /// Road length in km per class, in profile order.
    pub length_km_by_class: Vec<f64>,
}

/// How one OSM way is classified (before splitting).
#[derive(Clone, Copy)]
struct WayClass {
    class: usize,
    ramp: bool,
    /// Class given explicitly (official class tag); never changed afterwards.
    fixed: bool,
    source: ClassSource,
    upgrade: ClassUpgrade,
    layer: i8,
}

/// A run of consecutive nodes of one way that all have coordinates, split at junctions later.
struct Run {
    way: usize,
    info: WayClass,
    nodes: Vec<i64>,
}

struct Segment {
    way: usize,
    info: WayClass,
    nodes: Vec<i64>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Oneway {
    No,
    Forward,
    Backward,
}

pub fn build(
    data: &RawData,
    profile: &Profile,
    file_name: &str,
    progress: &dyn Progress,
) -> Result<(Network, BuildSummary), ImportError> {
    let runs = classify_and_split_gaps(data, profile);
    if runs.is_empty() {
        return Err(ImportError::Failed(Message::new("import.error.noRoads").text("file", file_name)));
    }
    let mut segments = split_at_junctions(runs);
    resolve_ramp_classes(&mut segments);
    // Drawing order: lowest level first (tunnels, ground, bridges), and within a level the lowest
    // class first, so main roads and overpasses are drawn on top.
    segments.sort_by_key(|s| (s.info.layer, std::cmp::Reverse(s.info.class)));

    let mut network = Network {
        nodes: Vec::new(),
        edges: Vec::with_capacity(segments.len()),
        links: Vec::with_capacity(segments.len() * 2),
        points: Vec::new(),
        class_keys: profile.road_classes.iter().map(|c| c.key.clone()).collect(),
        bounds: Bounds { min_lon: f64::MAX, min_lat: f64::MAX, max_lon: f64::MIN, max_lat: f64::MIN },
    };
    let mut node_index: HashMap<i64, u32> = HashMap::new();
    let mut length_km_by_class = vec![0.0; profile.road_classes.len()];

    for (i, seg) in segments.iter().enumerate() {
        if i % 4096 == 0 {
            if progress.cancelled() {
                return Err(ImportError::Cancelled);
            }
            progress.report(BUILD_START + (1.0 - BUILD_START) * i as f32 / segments.len() as f32);
        }
        let way = &data.ways[seg.way];
        let class = &profile.road_classes[seg.info.class];
        let mut node_id = |osm: i64, network: &mut Network| -> u32 {
            *node_index.entry(osm).or_insert_with(|| {
                let [lon, lat] = data.coords[&osm];
                network.nodes.push(Node { osm_id: osm, lon, lat });
                (network.nodes.len() - 1) as u32
            })
        };
        let from = node_id(seg.nodes[0], &mut network);
        let to = node_id(seg.nodes[seg.nodes.len() - 1], &mut network);

        let first_point = network.points.len() as u32;
        let mut length_m = 0.0;
        for (k, osm) in seg.nodes.iter().enumerate() {
            let p = data.coords[osm];
            if k > 0 {
                length_m += distance_m(network.points[network.points.len() - 1], p);
            }
            let b = &mut network.bounds;
            (b.min_lon, b.min_lat, b.max_lon, b.max_lat) =
                (b.min_lon.min(p[0]), b.min_lat.min(p[1]), b.max_lon.max(p[0]), b.max_lat.max(p[1]));
            network.points.push(p);
        }
        length_km_by_class[seg.info.class] += length_m / 1000.0;

        let tag = |k: &str| way.tags.get(k).map(String::as_str);
        let highway = tag("highway").unwrap_or_default();
        let oneway = oneway(&tag, highway);
        let main_speed = tag("maxspeed").and_then(|v| speed::parse(v, &profile.osm_speeds));
        let area = area(&tag, main_speed, class, seg.info.ramp, profile);

        let edge_index = network.edges.len() as u32;
        let make_link = |dir_from: u32, dir_to: u32, forward: bool, network: &mut Network| -> u32 {
            let lanes = lanes(&tag, oneway, forward, class);
            let directional = tag(if forward { "maxspeed:forward" } else { "maxspeed:backward" })
                .and_then(|v| speed::parse(v, &profile.osm_speeds));
            let limit = directional.or(main_speed);
            let (free_flow_speed_kmh, speed_source) = match limit {
                Some(m) => (
                    m.kmh() * profile.osm_speeds.maxspeed_factor.get(to_profile_area(area)),
                    if matches!(m, Maxspeed::Zone(..)) { SpeedSource::ZoneCode } else { SpeedSource::MaxspeedTag },
                ),
                None => (class.free_flow_speed_kmh.get(to_profile_area(area)), SpeedSource::ClassDefault),
            };
            network.links.push(Link {
                edge: edge_index,
                from: dir_from,
                to: dir_to,
                lanes,
                maxspeed_kmh: limit.map(Maxspeed::kmh),
                free_flow_speed_kmh,
                speed_source,
                capacity_pcu_h: class.capacity_pcu_h_lane.get(to_profile_area(area)) * f32::from(lanes),
                length_m: length_m as f32,
            });
            (network.links.len() - 1) as u32
        };
        let forward = (oneway != Oneway::Backward).then(|| make_link(from, to, true, &mut network));
        let backward = (oneway != Oneway::Forward).then(|| make_link(to, from, false, &mut network));

        network.edges.push(Edge {
            from,
            to,
            first_point,
            point_count: seg.nodes.len() as u32,
            class: seg.info.class as u8,
            class_source: seg.info.source,
            upgrade: seg.info.upgrade,
            ramp: seg.info.ramp,
            roundabout: matches!(tag("junction"), Some("roundabout" | "circular")),
            layer: seg.info.layer,
            area,
            length_m: length_m as f32,
            osm_way: way.id,
            name: tag("name").map(str::to_owned),
            road_ref: tag("ref").map(str::to_owned),
            forward,
            backward,
        });
    }
    progress.report(1.0);

    let summary = BuildSummary {
        nodes: network.nodes.len(),
        edges: network.edges.len(),
        links: network.links.len(),
        length_km_by_class,
    };
    log::info!(
        "built network from {file_name}: {} nodes, {} edges, {} links",
        summary.nodes,
        summary.edges,
        summary.links
    );
    Ok((network, summary))
}

/// Classifies every road way and splits it where nodes are missing (ways cut by the edge of
/// an extract), so a road is never joined across a gap.
fn classify_and_split_gaps(data: &RawData, profile: &Profile) -> Vec<Run> {
    let mut classes: Vec<Option<WayClass>> = data
        .ways
        .iter()
        .map(|way| {
            let c = profile.classify(&way.tags)?;
            let class = profile.road_classes.iter().position(|rc| rc.key == c.class)?;
            let kind = profile.rule_kind(c.rule);
            Some(WayClass {
                class,
                ramp: c.ramp,
                fixed: kind == RuleKind::OfficialTag,
                source: match kind {
                    RuleKind::OfficialTag => ClassSource::OfficialTag,
                    RuleKind::RoadNumber => ClassSource::RoadNumber,
                    RuleKind::Category => ClassSource::Category,
                    RuleKind::OsmType => ClassSource::OsmType,
                },
                upgrade: if c.upgrade.is_some() { ClassUpgrade::Lanes } else { ClassUpgrade::None },
                layer: layer(&way.tags),
            })
        })
        .collect();
    if profile.osm_classification.route_continuity {
        apply_route_continuity(data, profile, &mut classes);
    }

    let mut runs = Vec::new();
    for (i, way) in data.ways.iter().enumerate() {
        let Some(info) = classes[i] else { continue };
        let mut current: Vec<i64> = Vec::new();
        for &n in &way.nodes {
            if data.coords.contains_key(&n) {
                if current.last() != Some(&n) {
                    current.push(n);
                }
            } else if current.len() >= 2 {
                runs.push(Run { way: i, info, nodes: std::mem::take(&mut current) });
            } else {
                current.clear();
            }
        }
        if current.len() >= 2 {
            runs.push(Run { way: i, info, nodes: current });
        }
    }
    runs
}

/// A node becomes a network node if it ends a run or is shared by two or more runs (or used
/// twice by one, as in a loop); runs are split there into segments.
fn split_at_junctions(runs: Vec<Run>) -> Vec<Segment> {
    let mut uses: HashMap<i64, u32> = HashMap::new();
    let mut ends: HashSet<i64> = HashSet::new();
    for run in &runs {
        for &n in &run.nodes {
            *uses.entry(n).or_default() += 1;
        }
        ends.insert(run.nodes[0]);
        ends.insert(run.nodes[run.nodes.len() - 1]);
    }
    let is_node = |n: i64| ends.contains(&n) || uses.get(&n).copied().unwrap_or(0) >= 2;

    let mut segments = Vec::new();
    for run in runs {
        let mut start = 0;
        for j in 1..run.nodes.len() {
            if is_node(run.nodes[j]) {
                segments.push(Segment { way: run.way, info: run.info, nodes: run.nodes[start..=j].to_vec() });
                start = j;
            }
        }
    }
    segments
}

/// A ramp belongs to the most important road it serves: it takes the highest class among the
/// non-ramp roads at its ends, passing through chains of ramps. Ramps with an official class
/// tag keep it; ramps that touch no main road keep the class from their own tags.
fn resolve_ramp_classes(segments: &mut [Segment]) {
    let mut at_node: HashMap<i64, Vec<usize>> = HashMap::new();
    for (i, s) in segments.iter().enumerate() {
        at_node.entry(s.nodes[0]).or_default().push(i);
        at_node.entry(s.nodes[s.nodes.len() - 1]).or_default().push(i);
    }
    // Some(class) once known: non-ramp roads and fixed ramps are known from the start.
    let mut resolved: Vec<Option<usize>> =
        segments.iter().map(|s| (!s.info.ramp || s.info.fixed).then_some(s.info.class)).collect();
    loop {
        let mut changed = false;
        for i in 0..segments.len() {
            if resolved[i].is_some() {
                continue;
            }
            let ends = [segments[i].nodes[0], segments[i].nodes[segments[i].nodes.len() - 1]];
            let best =
                ends.iter().flat_map(|n| at_node[n].iter()).filter(|&&j| j != i).filter_map(|&j| resolved[j]).min(); // lower index = higher class
            if let Some(class) = best {
                resolved[i] = Some(class);
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    for (s, r) in segments.iter_mut().zip(resolved) {
        if let Some(class) = r
            && s.info.ramp
            && !s.info.fixed
        {
            s.info.class = class;
            s.info.source = ClassSource::Ramp;
            s.info.upgrade = ClassUpgrade::None;
        }
    }
}

/// A road's function belongs to the whole route, not to each short piece: connected ways with
/// the same name form a route, and its stretches in the profile's upgradable classes (e.g. Z, L)
/// are raised to the class covering most of the route's length. Never lowers a class; ramps and
/// roads with an official class tag are left alone.
fn apply_route_continuity(data: &RawData, profile: &Profile, classes: &mut [Option<WayClass>]) {
    let raisable: HashSet<usize> = profile
        .osm_classification
        .upgrades
        .iter()
        .flat_map(|u| u.from_classes.iter())
        .filter_map(|k| profile.road_classes.iter().position(|c| &c.key == k))
        .collect();
    // Route name of each way that may take part (named, not a ramp, no official class).
    let names: Vec<Option<&str>> = (0..data.ways.len())
        .map(|i| {
            let c = classes[i]?;
            (!c.ramp && !c.fixed).then(|| data.ways[i].tags.get("name").map(String::as_str)).flatten()
        })
        .collect();

    // Union-find over ways that share an end node and a name.
    let mut parent: Vec<usize> = (0..data.ways.len()).collect();
    fn root(parent: &mut [usize], mut i: usize) -> usize {
        while parent[i] != i {
            parent[i] = parent[parent[i]];
            i = parent[i];
        }
        i
    }
    let mut first_at: HashMap<(i64, &str), usize> = HashMap::new();
    for (i, (way, name)) in data.ways.iter().zip(&names).enumerate() {
        let Some(name) = *name else { continue };
        let nodes = &way.nodes;
        for end in [nodes.first(), nodes.last()].into_iter().flatten() {
            match first_at.get(&(*end, name)) {
                Some(&j) => {
                    let (a, b) = (root(&mut parent, i), root(&mut parent, j));
                    parent[a] = b;
                }
                None => {
                    first_at.insert((*end, name), i);
                }
            }
        }
    }

    // Length per class in each route, then the dominant class.
    let way_length = |i: usize| -> f64 {
        let pts: Vec<[f64; 2]> = data.ways[i].nodes.iter().filter_map(|n| data.coords.get(n).copied()).collect();
        pts.windows(2).map(|w| distance_m(w[0], w[1])).sum()
    };
    let mut length_by_route: HashMap<usize, HashMap<usize, f64>> = HashMap::new();
    for i in 0..data.ways.len() {
        if names[i].is_some() {
            let r = root(&mut parent, i);
            *length_by_route.entry(r).or_default().entry(classes[i].unwrap().class).or_default() += way_length(i);
        }
    }
    let dominant: HashMap<usize, usize> = length_by_route
        .into_iter()
        .filter_map(|(r, by_class)| {
            by_class.into_iter().max_by(|a, b| a.1.total_cmp(&b.1).then(b.0.cmp(&a.0))).map(|(class, _)| (r, class))
        })
        .collect();
    for i in 0..data.ways.len() {
        if names[i].is_none() {
            continue;
        }
        let r = root(&mut parent, i);
        let info = classes[i].as_mut().unwrap();
        if let Some(&best) = dominant.get(&r)
            && best < info.class
            && raisable.contains(&info.class)
        {
            info.class = best;
            info.upgrade = ClassUpgrade::RouteContinuity;
        }
    }
}

/// Vertical level for drawing: bridges above ground (their `layer`, at least 1), tunnels below
/// (their `layer`, at most −1), everything else on the ground. A `layer` tag alone does not lift a
/// road (mappers use it for ordering, e.g. a street under a railway), and a road through a
/// building passage (`tunnel=building_passage`) or under a roof (`covered`) is at street level.
fn layer(tags: &HashMap<String, String>) -> i8 {
    let bridge = tags.get("bridge").is_some_and(|v| v != "no");
    let tunnel = tags.get("tunnel").is_some_and(|v| v != "no" && v != "building_passage");
    let tagged = tags.get("layer").and_then(|v| v.trim().parse::<i8>().ok());
    match (bridge, tunnel) {
        (true, _) => tagged.unwrap_or(1).clamp(1, 5),
        (false, true) => tagged.unwrap_or(-1).clamp(-5, -1),
        (false, false) => 0,
    }
}

fn oneway<'a>(tag: &dyn Fn(&str) -> Option<&'a str>, highway: &str) -> Oneway {
    match tag("oneway").map(str::trim) {
        Some("yes" | "true" | "1") => Oneway::Forward,
        Some("-1" | "reverse") => Oneway::Backward,
        Some(_) => Oneway::No,
        // OSM implies one-way traffic on motorways, their ramps and roundabouts.
        None if matches!(highway, "motorway" | "motorway_link") => Oneway::Forward,
        None if matches!(tag("junction"), Some("roundabout" | "circular")) => Oneway::Forward,
        None => Oneway::No,
    }
}

fn lanes<'a>(tag: &dyn Fn(&str) -> Option<&'a str>, oneway: Oneway, forward: bool, class: &RoadClass) -> u8 {
    let parse = |k: &str| tag(k).and_then(|v| v.trim().parse::<u8>().ok()).filter(|n| *n > 0);
    let directional = parse(if forward { "lanes:forward" } else { "lanes:backward" });
    let from_total = parse("lanes").map(|total| if oneway == Oneway::No { (total / 2).max(1) } else { total });
    directional.or(from_total).unwrap_or(class.lanes_per_direction).clamp(1, MAX_LANES)
}

/// Urban or rural: a zone code decides; otherwise a high speed limit means rural (not for
/// ramps, or for classes that are never streets, such as motorways, whose limits are always
/// high); otherwise the profile default.
fn area<'a>(
    tag: &dyn Fn(&str) -> Option<&'a str>,
    maxspeed: Option<Maxspeed>,
    class: &RoadClass,
    ramp: bool,
    profile: &Profile,
) -> Area {
    let speeds = &profile.osm_speeds;
    if let Some(a) = speed::zone_area(|t| tag(t), speeds) {
        return to_network_area(a);
    }
    let can_be_street = class.design_speed_kmh.street.is_some();
    if let Some(Maxspeed::Numeric(v)) = maxspeed
        && can_be_street
        && !ramp
        && v >= speeds.rural_if_maxspeed_at_least
    {
        return Area::Rural;
    }
    to_network_area(speeds.default_area)
}

fn to_network_area(a: ProfileArea) -> Area {
    match a {
        ProfileArea::Urban => Area::Urban,
        ProfileArea::Rural => Area::Rural,
    }
}

fn to_profile_area(a: Area) -> ProfileArea {
    match a {
        Area::Urban => ProfileArea::Urban,
        Area::Rural => ProfileArea::Rural,
    }
}

#[cfg(test)]
mod tests;
