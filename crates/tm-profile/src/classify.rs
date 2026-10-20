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
    /// Ramp or slip road (`*_link`); step 1.2 may re-assign it to the class of the road it serves.
    pub ramp: bool,
    /// Index of the rule that decided, so the UI can explain why a road got its class.
    pub rule: usize,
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
            class.map(|class| Classification { class, ramp, rule: i })
        })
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
