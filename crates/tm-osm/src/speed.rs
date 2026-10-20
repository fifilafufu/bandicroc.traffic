//! Interpreting OSM speed tags: numeric limits ("50", "30 mph") and zone codes ("PL:urban").

use tm_profile::{Area, OsmSpeeds};

const KMH_PER_MPH: f32 = 1.609_344;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Maxspeed {
    /// A numeric limit in km/h.
    Numeric(f32),
    /// A zone code from the profile: its legal speed and whether it is urban or rural.
    Zone(f32, Area),
}

impl Maxspeed {
    pub fn kmh(self) -> f32 {
        match self {
            Maxspeed::Numeric(v) | Maxspeed::Zone(v, _) => v,
        }
    }
}

/// Parses a `maxspeed` value. "none", "signals", "walk" and unknown codes give `None`.
pub fn parse(value: &str, speeds: &OsmSpeeds) -> Option<Maxspeed> {
    let v = value.trim();
    if let Some(zone) = speeds.zones.iter().find(|z| z.code.eq_ignore_ascii_case(v)) {
        return Some(Maxspeed::Zone(zone.speed_kmh, zone.area));
    }
    let (number, unit) = v.split_at(v.find(|c: char| !(c.is_ascii_digit() || c == '.')).unwrap_or(v.len()));
    let n: f32 = number.parse().ok().filter(|n: &f32| *n > 0.0)?;
    match unit.trim() {
        "" | "km/h" | "kmh" | "kph" => Some(Maxspeed::Numeric(n)),
        "mph" => Some(Maxspeed::Numeric(n * KMH_PER_MPH)),
        _ => None,
    }
}

/// A zone code anywhere in the tags the profile lists (e.g. `maxspeed:type=PL:urban`).
pub fn zone_area<'a>(tag_value: impl Fn(&str) -> Option<&'a str>, speeds: &OsmSpeeds) -> Option<Area> {
    speeds.zone_tags.iter().find_map(|tag| {
        let value = tag_value(tag)?;
        speeds.zones.iter().find(|z| z.code.eq_ignore_ascii_case(value.trim())).map(|z| z.area)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn speeds() -> OsmSpeeds {
        tm_profile::load(tm_profile::BUILT_IN_PL, "pl.json").unwrap().osm_speeds
    }

    #[test]
    fn parses_numbers_units_and_zone_codes() {
        let s = speeds();
        assert_eq!(parse("50", &s), Some(Maxspeed::Numeric(50.0)));
        assert_eq!(parse(" 70 km/h", &s), Some(Maxspeed::Numeric(70.0)));
        assert!((parse("30 mph", &s).unwrap().kmh() - 48.28).abs() < 0.01);
        assert_eq!(parse("PL:urban", &s), Some(Maxspeed::Zone(50.0, Area::Urban)));
        assert_eq!(parse("pl:motorway", &s), Some(Maxspeed::Zone(140.0, Area::Rural)));
        for v in ["none", "signals", "walk", "", "0", "DE:urban"] {
            assert_eq!(parse(v, &s), None, "{v}");
        }
    }
}
