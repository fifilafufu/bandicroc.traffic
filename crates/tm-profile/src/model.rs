//! Profile data types. Field names match the JSON (camelCase); unknown fields are rejected so a
//! typo in the file is reported instead of silently ignored.

use crate::error::ProfileError;
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

/// Text in both app languages.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Text {
    pub pl: String,
    pub en: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Profile {
    #[serde(rename = "$schema", default, skip_serializing)]
    pub schema: Option<String>,
    pub id: String,
    pub name: Text,
    pub sources: Vec<Source>,
    /// Status and sources of each parameter group, shown in the UI next to the values.
    pub parameters: HashMap<String, ParameterInfo>,
    pub road_classes: Vec<RoadClass>,
    pub connections: Vec<ConnectionRule>,
    pub admin_categories: Vec<AdminCategory>,
    pub osm_classification: OsmClassification,
    pub osm_speeds: OsmSpeeds,
    pub los: Los,
    /// How roads are drawn on the map (shared by every class).
    pub drawing: Drawing,
    /// Regular expressions compiled once at load time (classification runs for every OSM way).
    #[serde(skip)]
    pub(crate) patterns: Patterns,
}

/// Compiled `refPattern`s: one per classification rule (None if the rule has no pattern) and
/// one per administrative category.
#[derive(Debug, Clone, Default)]
pub(crate) struct Patterns {
    pub rules: Vec<Option<Regex>>,
    pub categories: Vec<Regex>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Source {
    pub id: String,
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Draft,
    Verified,
    Calibrated,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ParameterInfo {
    pub status: Status,
    pub sources: Vec<String>,
    pub note: Text,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct RoadClass {
    /// Short code, e.g. "GP".
    pub key: String,
    /// 1 = top of the hierarchy.
    pub rank: u8,
    pub name: Text,
    pub function: Text,
    pub design_speed_kmh: DesignSpeeds,
    /// Standard lanes per direction; OSM lane tags override this per road.
    pub lanes_per_direction: u8,
    pub free_flow_speed_kmh: ByArea,
    pub capacity_pcu_h_lane: ByArea,
    pub bpr: Bpr,
    pub modes: Vec<Mode>,
    pub display: Display,
}

/// Design speeds from the national regulation; `None` where the class does not exist
/// (e.g. motorways are never streets).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DesignSpeeds {
    pub rural: Option<SpeedRule>,
    pub street: Option<SpeedRule>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct SpeedRule {
    pub standard: u16,
    /// Different standard for single-carriageway roads, where the regulation gives one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub standard_one_carriageway: Option<u16>,
    /// Lower (or higher) values allowed in difficult conditions.
    pub allowed: Vec<u16>,
}

/// A value that differs between built-up (urban) and rural areas.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ByArea {
    pub urban: f32,
    pub rural: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bpr {
    pub alpha: f32,
    pub beta: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    Car,
    Truck,
    Bus,
    Bike,
    Walk,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Display {
    pub width_px: f32,
    /// Map colour per theme, "#RRGGBB" (users can override it in Settings).
    pub color: ThemeColors,
    /// Draw dashed lines between lanes of the same direction at close zoom.
    pub lane_markings: bool,
    /// Line between the two directions of a two-way road.
    pub centre_line: CentreLine,
    /// Solid lines along both edges of the carriageway.
    pub edge_lines: bool,
    /// Radius of the rounded kerb corners at junctions.
    pub kerb_radius_m: f32,
    /// Largest radius used to smooth the corners of OSM centrelines.
    pub curve_radius_m: f32,
    /// Taper length per metre of width change where the number of lanes changes (e.g. 12 = a
    /// 3.5 m lane appears over 42 m).
    pub taper_ratio: f32,
    /// Lines between lanes of the same direction: long (P-1a, above 70 km/h) or short (P-1b).
    pub lane_line: LaneLine,
    /// Drawn cross-section (lane width, shoulders, median) of the road system.
    pub cross_section: CrossSection,
    /// Most lanes per direction the regulation allows on a two-way road of this class…
    pub max_lanes_per_direction: u8,
    /// …and on a one-way road.
    pub max_lanes_one_way: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LaneLine {
    Long,
    Short,
}

/// The cross-section of a road of one class, from the design regulation.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct CrossSection {
    pub lane_width_m: f32,
    /// Paved shoulder outside the outer edge line (hard shoulder or outer strip); 0 = none.
    pub shoulder_m: f32,
    /// Paved strip between the inner edge line and the median on a dual carriageway.
    pub inner_shoulder_m: f32,
    /// Width of the median between the two carriageways of a dual-carriageway road.
    pub median_m: f32,
    pub carriageways: Carriageways,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Carriageways {
    /// One carriageway for both directions.
    Single,
    /// Two carriageways (with a median) when both directions have two or more lanes.
    DualWhenMultilane,
    /// Always two carriageways on a two-way road.
    Dual,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CentreLine {
    None,
    /// One solid line; two solid lines where both directions have two or more lanes.
    Single,
    /// Always two solid lines.
    Double,
}

/// Drawing values shared by every class.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Drawing {
    /// Drawn width of every lane, so the number of lanes can be read from a road's width.
    pub lane_width_m: f32,
    pub markings: Markings,
    pub ramps: Ramps,
}

/// Ramps joining or leaving a road along an added lane (acceleration and deceleration lanes).
/// Lengths follow from speeds: an acceleration lane is long enough to accelerate from the ramp's
/// design speed to `mergeSpeedShare` × the road's design speed at `accelerationMps2`; a
/// deceleration lane the reverse at `decelerationMps2` (`decelerationFastMps2` on `fastClasses`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Ramps {
    pub ramp_design_speed_kmh: f32,
    pub merge_speed_share: f32,
    pub acceleration_mps2: f32,
    pub deceleration_mps2: f32,
    pub deceleration_fast_mps2: f32,
    pub fast_classes: Vec<String>,
    /// Taper of the added lane by the road's design speed: the first rule (highest first) whose
    /// minimum speed is reached; the last one must start at 0.
    pub tapers: Vec<RampTaper>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct RampTaper {
    pub min_design_speed_kmh: u16,
    pub length_m: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Markings {
    pub lines: MarkingLines,
    pub colors: MarkingColors,
}

/// The line types of the country's marking regulation used on the map.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct MarkingLines {
    /// Between lanes of one direction on fast roads (PL: P-1a).
    pub lane_long: DashedLine,
    /// Between lanes of one direction on other roads (PL: P-1b).
    pub lane_short: DashedLine,
    /// Separating a lane that starts or ends (merge, lane drop; PL: P-1c).
    pub lane_drop: DashedLine,
    /// Lane lines continued through a junction along the priority road (PL: P-1d).
    pub junction_lane: DashedLine,
    /// Centre line continued through a junction (PL: P-1e).
    pub junction_centre: DashedLine,
    /// Edge line continued across a side road's mouth (PL: P-7a).
    pub junction_edge: DashedLine,
    /// Between the two directions (PL: P-4).
    pub centre: DoubleLine,
    /// Along the carriageway edges (PL: P-7b).
    pub edge: SolidLine,
    /// Where a minor road gives way (PL: P-13).
    pub give_way: GiveWayLine,
    /// Excluded area (gore between branches; PL: P-21a narrow, P-21b wide on fast roads).
    pub excluded_narrow: ExcludedArea,
    pub excluded_wide: ExcludedArea,
}

/// Stripes of an excluded area: stripe width and gap (measured across the stripes), and the
/// stripes' slope against the border lines (along : across).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct ExcludedArea {
    pub code: String,
    pub stripe_m: f32,
    pub gap_m: f32,
    pub slope: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct DashedLine {
    /// The regulation's code, e.g. "P-1a".
    pub code: String,
    pub width_m: f32,
    pub dash_m: f32,
    pub gap_m: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct SolidLine {
    pub code: String,
    pub width_m: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct DoubleLine {
    pub code: String,
    pub width_m: f32,
    /// Space between the two lines.
    pub spacing_m: f32,
}

/// A row of triangles across the lanes, pointing at the oncoming driver.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct GiveWayLine {
    pub code: String,
    pub base_m: f32,
    pub height_m: f32,
    pub gap_m: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct MarkingColors {
    pub lane: MarkingColor,
    pub edge: MarkingColor,
    pub centre: MarkingColor,
    /// Left edge of a one-way carriageway (yellow in the USA, like the centre line).
    pub one_way_left_edge: MarkingColor,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MarkingColor {
    White,
    Yellow,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ThemeColors {
    pub light: String,
    pub dark: String,
}

/// How OSM speed tags become free-flow speeds, and how roads are sorted into urban and rural.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct OsmSpeeds {
    /// Speed zone codes such as "PL:urban".
    pub zones: Vec<SpeedZone>,
    /// Tags that may hold a zone code.
    pub zone_tags: Vec<String>,
    /// Without a zone code, a road (other than ramps and the classes A/S) with a limit at least
    /// this high counts as rural.
    pub rural_if_maxspeed_at_least: f32,
    pub default_area: Area,
    /// Free-flow speed = OSM speed limit × factor.
    pub maxspeed_factor: ByArea,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct SpeedZone {
    pub code: String,
    pub speed_kmh: f32,
    pub area: Area,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Area {
    Urban,
    Rural,
}

impl ByArea {
    pub fn get(&self, area: Area) -> f32 {
        match area {
            Area::Urban => self.urban,
            Area::Rural => self.rural,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct ConnectionRule {
    pub from: String,
    pub allowed: Vec<String>,
    pub interchange_required: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct AdminCategory {
    pub id: String,
    pub name: Text,
    /// Values of the OSM category tag (`osmClassification.categoryTag`) for this category.
    pub osm_category: Vec<String>,
    /// Pattern of road numbers (`ref`) in this category.
    pub ref_pattern: String,
    pub standard_class: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct OsmClassification {
    /// OSM tag holding the administrative category, e.g. `highway:category:pl`.
    pub category_tag: String,
    pub rules: Vec<OsmRule>,
    /// Applied after the rules: raise a road's class when its cross-section shows a higher
    /// function (e.g. a "collector" with two lanes each way is really a main road).
    pub upgrades: Vec<UpgradeRule>,
    /// Raise short lower-class stretches of a named route to the route's dominant class.
    pub route_continuity: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct UpgradeRule {
    pub from_classes: Vec<String>,
    pub min_lanes_per_direction: u8,
    pub to_class: String,
}

/// One classification rule. Rules are tried in order; the first that yields a class wins.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct OsmRule {
    /// OSM `highway` values this rule applies to; "*" matches any value.
    pub highway: Vec<String>,
    /// Only matches if one of the road's numbers (`ref`, split at ';') matches this pattern.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ref_pattern: Option<String>,
    /// Fixed class for matching roads.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub class: Option<String>,
    /// Take the class from this tag's value if it is a known class key.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub class_from_tag: Option<String>,
    /// Take the standard class of the road's administrative category, if it can be determined.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub class_from_category: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Los {
    pub metric: LosMetric,
    pub upper_bounds: LosBounds,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LosMetric {
    Vc,
}

/// Inclusive upper V/C bounds of levels A to E; F is everything above E.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[allow(non_snake_case)]
pub struct LosBounds {
    pub A: f32,
    pub B: f32,
    pub C: f32,
    pub D: f32,
    pub E: f32,
}

impl Profile {
    pub fn road_class(&self, key: &str) -> Option<&RoadClass> {
        self.road_classes.iter().find(|c| c.key == key)
    }

    /// Checks everything the type system cannot (references between sections, ranges, patterns)
    /// and compiles the patterns.
    pub(crate) fn validate(&mut self, file: &str) -> Result<(), ProfileError> {
        let err = |key: &'static str, field: String| ProfileError::new(key, file, field);
        let keys: HashSet<&str> = self.road_classes.iter().map(|c| c.key.as_str()).collect();
        let known = |k: &str| keys.contains(k);

        if self.road_classes.is_empty() {
            return Err(err("profile.error.noClasses", "roadClasses".into()));
        }
        let mut seen = HashSet::new();
        let mut ranks = HashSet::new();
        for (i, c) in self.road_classes.iter().enumerate() {
            let at = |f: &str| format!("roadClasses[{i}].{f}");
            if !seen.insert(c.key.as_str()) {
                return Err(err("profile.error.duplicateClass", at("key")).with_text("class", &c.key));
            }
            if !ranks.insert(c.rank) {
                return Err(err("profile.error.duplicateRank", at("rank")));
            }
            if c.lanes_per_direction == 0 {
                return Err(err("profile.error.notPositive", at("lanesPerDirection")));
            }
            for (name, v) in [
                ("freeFlowSpeedKmh.urban", c.free_flow_speed_kmh.urban),
                ("freeFlowSpeedKmh.rural", c.free_flow_speed_kmh.rural),
                ("capacityPcuHLane.urban", c.capacity_pcu_h_lane.urban),
                ("capacityPcuHLane.rural", c.capacity_pcu_h_lane.rural),
                ("bpr.alpha", c.bpr.alpha),
                ("bpr.beta", c.bpr.beta),
                ("display.widthPx", c.display.width_px),
                ("display.kerbRadiusM", c.display.kerb_radius_m),
                ("display.curveRadiusM", c.display.curve_radius_m),
                ("display.taperRatio", c.display.taper_ratio),
                ("display.crossSection.laneWidthM", c.display.cross_section.lane_width_m),
            ] {
                if !(v.is_finite() && v > 0.0) {
                    return Err(err("profile.error.notPositive", at(name)));
                }
            }
            let cs = &c.display.cross_section;
            for (name, v) in [
                ("display.crossSection.shoulderM", cs.shoulder_m),
                ("display.crossSection.innerShoulderM", cs.inner_shoulder_m),
                ("display.crossSection.medianM", cs.median_m),
            ] {
                if !(v.is_finite() && v >= 0.0) {
                    return Err(err("profile.error.negative", at(name)));
                }
            }
            if c.display.max_lanes_per_direction < c.lanes_per_direction || c.display.max_lanes_one_way == 0 {
                return Err(err("profile.error.maxLanes", at("display.maxLanesPerDirection")));
            }
            for (theme, color) in [("light", &c.display.color.light), ("dark", &c.display.color.dark)] {
                if !is_hex_color(color) {
                    return Err(err("profile.error.badColor", at(&format!("display.color.{theme}"))));
                }
            }
            if c.modes.is_empty() {
                return Err(err("profile.error.empty", at("modes")));
            }
        }

        for (i, rule) in self.connections.iter().enumerate() {
            for (field, class) in std::iter::once(("from".to_owned(), &rule.from))
                .chain(rule.allowed.iter().enumerate().map(|(j, c)| (format!("allowed[{j}]"), c)))
            {
                if !known(class) {
                    return Err(err("profile.error.unknownClass", format!("connections[{i}].{field}"))
                        .with_text("class", class));
                }
            }
        }

        let mut categories = Vec::new();
        for (i, cat) in self.admin_categories.iter().enumerate() {
            if !known(&cat.standard_class) {
                return Err(err("profile.error.unknownClass", format!("adminCategories[{i}].standardClass"))
                    .with_text("class", &cat.standard_class));
            }
            match Regex::new(&cat.ref_pattern) {
                Ok(re) => categories.push(re),
                Err(_) => {
                    return Err(err("profile.error.badPattern", format!("adminCategories[{i}].refPattern")));
                }
            }
        }

        if self.osm_classification.rules.is_empty() {
            return Err(err("profile.error.empty", "osmClassification.rules".into()));
        }
        let mut rules = Vec::new();
        for (i, rule) in self.osm_classification.rules.iter().enumerate() {
            let at = |f: &str| format!("osmClassification.rules[{i}].{f}");
            let sources = [rule.class.is_some(), rule.class_from_tag.is_some(), rule.class_from_category]
                .iter()
                .filter(|b| **b)
                .count();
            if sources != 1 {
                return Err(err("profile.error.ruleNeedsOneClassSource", format!("osmClassification.rules[{i}]")));
            }
            if let Some(class) = &rule.class
                && !known(class)
            {
                return Err(err("profile.error.unknownClass", at("class")).with_text("class", class));
            }
            if rule.highway.is_empty() {
                return Err(err("profile.error.empty", at("highway")));
            }
            match rule.ref_pattern.as_deref().map(Regex::new) {
                None => rules.push(None),
                Some(Ok(re)) => rules.push(Some(re)),
                Some(Err(_)) => return Err(err("profile.error.badPattern", at("refPattern"))),
            }
        }

        for (i, zone) in self.osm_speeds.zones.iter().enumerate() {
            if !(zone.speed_kmh.is_finite() && zone.speed_kmh > 0.0) {
                return Err(err("profile.error.notPositive", format!("osmSpeeds.zones[{i}].speedKmh")));
            }
        }
        for (name, v) in [
            ("osmSpeeds.ruralIfMaxspeedAtLeast", self.osm_speeds.rural_if_maxspeed_at_least),
            ("osmSpeeds.maxspeedFactor.urban", self.osm_speeds.maxspeed_factor.urban),
            ("osmSpeeds.maxspeedFactor.rural", self.osm_speeds.maxspeed_factor.rural),
        ] {
            if !(v.is_finite() && v > 0.0) {
                return Err(err("profile.error.notPositive", name.to_owned()));
            }
        }

        for (i, up) in self.osm_classification.upgrades.iter().enumerate() {
            let at = |f: &str| format!("osmClassification.upgrades[{i}].{f}");
            let Some(to) = self.road_class(&up.to_class) else {
                return Err(err("profile.error.unknownClass", at("toClass")).with_text("class", &up.to_class));
            };
            for (j, from) in up.from_classes.iter().enumerate() {
                match self.road_class(from) {
                    None => {
                        return Err(err("profile.error.unknownClass", at(&format!("fromClasses[{j}]")))
                            .with_text("class", from));
                    }
                    Some(f) if f.rank <= to.rank => {
                        return Err(err("profile.error.upgradeNotHigher", at(&format!("fromClasses[{j}]"))));
                    }
                    Some(_) => {}
                }
            }
            if up.min_lanes_per_direction == 0 {
                return Err(err("profile.error.notPositive", at("minLanesPerDirection")));
            }
        }

        let b = self.los.upper_bounds;
        let bounds = [("A", b.A), ("B", b.B), ("C", b.C), ("D", b.D), ("E", b.E)];
        let mut previous = 0.0;
        for (level, value) in bounds {
            if !(value.is_finite() && value > previous) {
                return Err(err("profile.error.notIncreasing", format!("los.upperBounds.{level}")));
            }
            previous = value;
        }

        let l = &self.drawing.markings.lines;
        let mut values = vec![("drawing.laneWidthM".to_owned(), self.drawing.lane_width_m)];
        for (name, d) in [
            ("laneLong", &l.lane_long),
            ("laneShort", &l.lane_short),
            ("laneDrop", &l.lane_drop),
            ("junctionLane", &l.junction_lane),
            ("junctionCentre", &l.junction_centre),
            ("junctionEdge", &l.junction_edge),
        ] {
            for (field, v) in [("widthM", d.width_m), ("dashM", d.dash_m), ("gapM", d.gap_m)] {
                values.push((format!("drawing.markings.lines.{name}.{field}"), v));
            }
        }
        values.extend([
            ("drawing.markings.lines.centre.widthM".to_owned(), l.centre.width_m),
            ("drawing.markings.lines.centre.spacingM".to_owned(), l.centre.spacing_m),
            ("drawing.markings.lines.edge.widthM".to_owned(), l.edge.width_m),
            ("drawing.markings.lines.giveWay.baseM".to_owned(), l.give_way.base_m),
            ("drawing.markings.lines.giveWay.heightM".to_owned(), l.give_way.height_m),
            ("drawing.markings.lines.giveWay.gapM".to_owned(), l.give_way.gap_m),
        ]);
        for (name, e) in [("excludedNarrow", &l.excluded_narrow), ("excludedWide", &l.excluded_wide)] {
            for (field, v) in [("stripeM", e.stripe_m), ("gapM", e.gap_m), ("slope", e.slope)] {
                values.push((format!("drawing.markings.lines.{name}.{field}"), v));
            }
        }
        let r = &self.drawing.ramps;
        for (field, v) in [
            ("rampDesignSpeedKmh", r.ramp_design_speed_kmh),
            ("mergeSpeedShare", r.merge_speed_share),
            ("accelerationMps2", r.acceleration_mps2),
            ("decelerationMps2", r.deceleration_mps2),
            ("decelerationFastMps2", r.deceleration_fast_mps2),
        ] {
            values.push((format!("drawing.ramps.{field}"), v));
        }
        for (k, t) in r.tapers.iter().enumerate() {
            values.push((format!("drawing.ramps.tapers[{k}].lengthM"), t.length_m));
        }
        if r.merge_speed_share > 1.0 {
            return Err(err("profile.error.notPositive", "drawing.ramps.mergeSpeedShare".to_owned()));
        }
        // Highest speed first, ending with a rule for every speed.
        let sorted = r.tapers.windows(2).all(|w| w[0].min_design_speed_kmh > w[1].min_design_speed_kmh);
        if r.tapers.last().is_none_or(|t| t.min_design_speed_kmh != 0) || !sorted {
            return Err(err("profile.error.rampTapers", "drawing.ramps.tapers".to_owned()));
        }
        for (k, class) in r.fast_classes.iter().enumerate() {
            if !self.road_classes.iter().any(|c| &c.key == class) {
                return Err(err("profile.error.unknownClass", format!("drawing.ramps.fastClasses[{k}]"))
                    .with_text("class", class));
            }
        }
        for (name, v) in values {
            if !(v.is_finite() && v > 0.0) {
                return Err(err("profile.error.notPositive", name));
            }
        }

        self.patterns = Patterns { rules, categories };

        for (name, info) in &self.parameters {
            for source in &info.sources {
                if !self.sources.iter().any(|s| &s.id == source) {
                    return Err(err("profile.error.unknownSource", format!("parameters.{name}.sources"))
                        .with_text("source", source));
                }
            }
        }
        Ok(())
    }
}

fn is_hex_color(s: &str) -> bool {
    s.len() == 7 && s.starts_with('#') && s[1..].chars().all(|c| c.is_ascii_hexdigit())
}
