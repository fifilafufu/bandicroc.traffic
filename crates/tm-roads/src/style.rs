//! Everything the road drawing takes from the country profile.

use tm_profile::{Carriageways, CentreLine, LaneLine, MarkingColor, Profile};

/// How a road class is drawn (the profile's `display` block).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ClassStyle {
    pub kerb_radius_m: f64,
    pub curve_radius_m: f64,
    /// Taper length per metre of width change.
    pub taper_ratio: f64,
    pub centre_line: CentreLine,
    pub edge_lines: bool,
    /// Long (P-1a) or short (P-1b) lines between lanes.
    pub long_lane_line: bool,
    pub lane_width_m: f64,
    /// Paved shoulder outside the outer edge line.
    pub shoulder_m: f64,
    /// Paved strip next to the median.
    pub inner_shoulder_m: f64,
    pub median_m: f64,
    pub carriageways: Carriageways,
    pub max_lanes_per_direction: u8,
    pub max_lanes_one_way: u8,
    /// A ramp joining a road of this class: its acceleration lane (parallel stretch, before the
    /// taper) and, for a ramp leaving it, its deceleration lane; then the taper of the added lane.
    pub acceleration_m: f64,
    pub deceleration_m: f64,
    pub ramp_taper_m: f64,
}

/// The shortest acceleration or deceleration lane drawn (where the speeds need less or none).
pub const MIN_SPEED_CHANGE_M: f64 = 30.0;

impl ClassStyle {
    pub const FALLBACK: ClassStyle = ClassStyle {
        kerb_radius_m: 6.0,
        curve_radius_m: 20.0,
        taper_ratio: 8.0,
        centre_line: CentreLine::Double,
        edge_lines: false,
        long_lane_line: false,
        lane_width_m: 3.0,
        shoulder_m: 0.0,
        inner_shoulder_m: 0.0,
        median_m: 0.0,
        carriageways: Carriageways::Single,
        max_lanes_per_direction: 2,
        max_lanes_one_way: 2,
        acceleration_m: MIN_SPEED_CHANGE_M,
        deceleration_m: MIN_SPEED_CHANGE_M,
        ramp_taper_m: 50.0,
    };

    /// Is a two-way road with these lanes built as two carriageways with a median?
    pub fn dual(&self, left: u8, right: u8) -> bool {
        left > 0
            && right > 0
            && self.median_m > 0.0
            && match self.carriageways {
                Carriageways::Single => false,
                Carriageways::DualWhenMultilane => left.min(right) >= 2,
                Carriageways::Dual => true,
            }
    }
}

/// A dashed line type: width, dash and gap (metres).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Dash {
    pub width_m: f64,
    pub dash_m: f64,
    pub gap_m: f64,
}

/// Stripes of an excluded area (P-21): stripe width and gap across the stripes, slope along :
/// across against the border lines.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Excluded {
    pub stripe_m: f64,
    pub gap_m: f64,
    pub slope: f64,
}

/// Marking line types (from the country's regulation); colours as 0 = white, 1 = yellow.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MarkingStyle {
    pub lane_long: Dash,
    pub lane_short: Dash,
    pub lane_drop: Dash,
    pub junction_lane: Dash,
    pub junction_centre: Dash,
    pub junction_edge: Dash,
    pub centre_width_m: f64,
    pub centre_spacing_m: f64,
    pub edge_width_m: f64,
    pub give_way_base_m: f64,
    pub give_way_height_m: f64,
    pub give_way_gap_m: f64,
    pub excluded_narrow: Excluded,
    pub excluded_wide: Excluded,
    pub lane: u8,
    pub edge: u8,
    pub centre: u8,
    pub one_way_left_edge: u8,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Style {
    /// Class keys in profile order; a road's class index is its position here.
    pub class_keys: Vec<String>,
    pub classes: Vec<ClassStyle>,
    pub markings: MarkingStyle,
}

impl Style {
    pub fn from_profile(profile: &Profile) -> Style {
        let color = |c: MarkingColor| match c {
            MarkingColor::White => 0,
            MarkingColor::Yellow => 1,
        };
        let m = &profile.drawing.markings;
        let l = &m.lines;
        let excluded = |e: &tm_profile::ExcludedArea| Excluded {
            stripe_m: f64::from(e.stripe_m),
            gap_m: f64::from(e.gap_m),
            slope: f64::from(e.slope),
        };
        let dash = |d: &tm_profile::DashedLine| Dash {
            width_m: f64::from(d.width_m),
            dash_m: f64::from(d.dash_m),
            gap_m: f64::from(d.gap_m),
        };
        Style {
            class_keys: profile.road_classes.iter().map(|c| c.key.clone()).collect(),
            classes: profile
                .road_classes
                .iter()
                .map(|c| {
                    let d = &c.display;
                    let cs = &d.cross_section;
                    // Lane lengths from speeds (WR-D-32-2 § 6): v² differences over 2 × rate, with
                    // speeds in km/h (÷ 3.6²); the road's rural design speed counts.
                    let r = &profile.drawing.ramps;
                    let speed = c
                        .design_speed_kmh
                        .rural
                        .as_ref()
                        .or(c.design_speed_kmh.street.as_ref())
                        .map_or(f64::from(r.ramp_design_speed_kmh), |s| f64::from(s.standard));
                    let merge = f64::from(r.merge_speed_share) * speed;
                    let ramp = f64::from(r.ramp_design_speed_kmh);
                    let change = (merge * merge - ramp * ramp).max(0.0) / (2.0 * 3.6 * 3.6);
                    let decel =
                        if r.fast_classes.contains(&c.key) { r.deceleration_fast_mps2 } else { r.deceleration_mps2 };
                    let taper = r
                        .tapers
                        .iter()
                        .find(|t| speed >= f64::from(t.min_design_speed_kmh))
                        .map_or(50.0, |t| f64::from(t.length_m));
                    ClassStyle {
                        kerb_radius_m: f64::from(d.kerb_radius_m),
                        curve_radius_m: f64::from(d.curve_radius_m),
                        taper_ratio: f64::from(d.taper_ratio),
                        centre_line: d.centre_line,
                        edge_lines: d.edge_lines,
                        long_lane_line: d.lane_line == LaneLine::Long,
                        lane_width_m: f64::from(cs.lane_width_m),
                        shoulder_m: f64::from(cs.shoulder_m),
                        inner_shoulder_m: f64::from(cs.inner_shoulder_m),
                        median_m: f64::from(cs.median_m),
                        carriageways: cs.carriageways,
                        max_lanes_per_direction: d.max_lanes_per_direction,
                        max_lanes_one_way: d.max_lanes_one_way,
                        acceleration_m: (change / f64::from(r.acceleration_mps2)).max(MIN_SPEED_CHANGE_M),
                        deceleration_m: (change / f64::from(decel)).max(MIN_SPEED_CHANGE_M),
                        ramp_taper_m: taper,
                    }
                })
                .collect(),
            markings: MarkingStyle {
                lane_long: dash(&l.lane_long),
                lane_short: dash(&l.lane_short),
                lane_drop: dash(&l.lane_drop),
                junction_lane: dash(&l.junction_lane),
                junction_centre: dash(&l.junction_centre),
                junction_edge: dash(&l.junction_edge),
                centre_width_m: f64::from(l.centre.width_m),
                centre_spacing_m: f64::from(l.centre.spacing_m),
                edge_width_m: f64::from(l.edge.width_m),
                give_way_base_m: f64::from(l.give_way.base_m),
                give_way_height_m: f64::from(l.give_way.height_m),
                give_way_gap_m: f64::from(l.give_way.gap_m),
                excluded_narrow: excluded(&l.excluded_narrow),
                excluded_wide: excluded(&l.excluded_wide),
                lane: color(m.colors.lane),
                edge: color(m.colors.edge),
                centre: color(m.colors.centre),
                one_way_left_edge: color(m.colors.one_way_left_edge),
            },
        }
    }

    /// The class index of a key (unknown keys: the last, least important class).
    pub fn class_index(&self, key: &str) -> u8 {
        self.class_keys.iter().position(|k| k == key).unwrap_or(self.class_keys.len().saturating_sub(1)) as u8
    }

    pub fn class(&self, index: u8) -> ClassStyle {
        self.classes.get(index as usize).copied().unwrap_or(ClassStyle::FALLBACK)
    }
}
