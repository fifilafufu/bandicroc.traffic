//! Classifying OSM roads into the profile's road classes, using the profile's ordered rules.
//! Step 1.2 (OSM import) calls this for every way with a `highway` tag.

use crate::model::Profile;
use std::collections::HashMap;

/// OSM tags of one way.
pub type Tags = HashMap<String, String>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Classification {
    /// Road class key, e.g. "GP".
    pub class: String,
    /// Ramp or slip road (`*_link`); the importer re-assigns it to the class of the road it serves.
    pub ramp: bool,
    /// Index of the rule that decided, so the UI can explain why a road got its class.
    pub rule: usize,
    /// Set if an upgrade rule raised the class (index into `osmClassification.upgrades`).
    pub upgrade: Option<usize>,
}

/// How a rule picks the class, for explanations in the UI.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RuleKind {
    /// The official class tag (e.g. `highway:class:pl`).
    OfficialTag,
    /// A road number pattern (A…, S…).
    RoadNumber,
    /// The standard class of the administrative category.
    Category,
    /// The OSM highway type alone.
    OsmType,
}

/// Lanes in the busier direction according to the tags only (no class default), if tagged.
pub fn tagged_lanes_per_direction(tags: &Tags) -> Option<u8> {
    let num = |k: &str| tags.get(k).and_then(|v| v.trim().parse::<u8>().ok()).filter(|n| *n > 0);
    let directional = num("lanes:forward").max(num("lanes:backward"));
    if directional.is_some() {
        return directional;
    }
    let total = num("lanes")?;
    let oneway = matches!(tags.get("oneway").map(|v| v.trim()), Some("yes" | "true" | "1" | "-1" | "reverse"))
        || matches!(tags.get("junction").map(String::as_str), Some("roundabout" | "circular"))
        || matches!(tags.get("highway").map(String::as_str), Some("motorway" | "motorway_link"));
    Some(if oneway { total } else { (total / 2).max(1) })
}

impl Profile {
    /// Returns the class for a road, or `None` if the profile does not treat it as part of the
    /// road network for cars (footways, service roads, tracks…).
    pub fn classify(&self, tags: &Tags) -> Option<Classification> {
        let highway = tags.get("highway")?;
        let refs: Vec<&str> = tags.get("ref").map(|r| r.split(';').map(str::trim).collect()).unwrap_or_default();
        let ramp = highway.ends_with("_link");

        self.osm_classification.rules.iter().enumerate().find_map(|(i, rule)| {
            let highway_ok = rule.highway.iter().any(|h| h == "*" || h == highway);
            let ref_ok = match &self.patterns.rules[i] {
                None => true,
                Some(re) => refs.iter().any(|r| re.is_match(r)),
            };
            if !(highway_ok && ref_ok) {
                return None;
            }
            let class = if let Some(fixed) = &rule.class {
                Some(fixed.clone())
            } else if let Some(tag) = &rule.class_from_tag {
                tags.get(tag).map(|v| v.trim().to_uppercase()).filter(|v| self.road_class(v).is_some())
            } else {
                self.category_class(tags, &refs)
            };
            class.map(|class| self.apply_upgrades(Classification { class, ramp, rule: i, upgrade: None }, tags))
        })
    }

    pub fn rule_kind(&self, rule: usize) -> RuleKind {
        let r = &self.osm_classification.rules[rule];
        if r.class_from_tag.is_some() {
            RuleKind::OfficialTag
        } else if r.class_from_category {
            RuleKind::Category
        } else if r.ref_pattern.is_some() {
            RuleKind::RoadNumber
        } else {
            RuleKind::OsmType
        }
    }

    /// Raises the class where the cross-section shows a higher function. Never for ramps or
    /// for roads with an official class tag.
    fn apply_upgrades(&self, mut c: Classification, tags: &Tags) -> Classification {
        if c.ramp || self.rule_kind(c.rule) == RuleKind::OfficialTag {
            return c;
        }
        let Some(lanes) = tagged_lanes_per_direction(tags) else {
            return c;
        };
        for (i, up) in self.osm_classification.upgrades.iter().enumerate() {
            if lanes >= up.min_lanes_per_direction && up.from_classes.contains(&c.class) {
                c.class = up.to_class.clone();
                c.upgrade = Some(i);
                break;
            }
        }
        c
    }

    /// Standard class of the road's administrative category, from the category tag or the road
    /// number format.
    fn category_class(&self, tags: &Tags, refs: &[&str]) -> Option<String> {
        let tagged = tags.get(&self.osm_classification.category_tag).map(|v| v.trim().to_lowercase());
        self.admin_categories
            .iter()
            .zip(&self.patterns.categories)
            .find(|(cat, re)| {
                let by_tag = tagged.as_deref().is_some_and(|t| cat.osm_category.iter().any(|c| c == t));
                by_tag || refs.iter().any(|r| re.is_match(r))
            })
            .map(|(cat, _)| cat.standard_class.clone())
    }
}
