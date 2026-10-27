use super::*;

fn pl() -> Profile {
    load(BUILT_IN_PL, "pl.json").expect("the built-in Polish profile must load")
}

fn tags(pairs: &[(&str, &str)]) -> Tags {
    pairs.iter().map(|(k, v)| ((*k).to_owned(), (*v).to_owned())).collect()
}

fn class_of(profile: &Profile, pairs: &[(&str, &str)]) -> Option<String> {
    profile.classify(&tags(pairs)).map(|c| c.class)
}

#[test]
fn polish_profile_has_the_seven_classes_in_hierarchy_order() {
    let p = pl();
    let keys: Vec<&str> = p.road_classes.iter().map(|c| c.key.as_str()).collect();
    assert_eq!(keys, ["A", "S", "GP", "G", "Z", "L", "D"]);
    let ranks: Vec<u8> = p.road_classes.iter().map(|c| c.rank).collect();
    assert_eq!(ranks, [1, 2, 3, 4, 5, 6, 7]);
}

/// Values copied from the regulation (Dz.U. 2022 poz. 1518, § 13, with the 2025 amendment for
/// GP). If someone edits the profile, this test shows whether it still matches the law.
#[test]
fn design_speeds_match_the_regulation() {
    let p = pl();
    let rural = |k: &str| p.road_class(k).unwrap().design_speed_kmh.rural.clone().map(|r| r.standard);
    let street = |k: &str| p.road_class(k).unwrap().design_speed_kmh.street.clone().map(|r| r.standard);
    assert_eq!(
        ["A", "S", "GP", "G", "Z", "L", "D"].map(rural),
        [Some(140), Some(130), Some(110), Some(100), Some(80), Some(60), Some(40)]
    );
    assert_eq!(
        ["A", "S", "GP", "G", "Z", "L", "D"].map(street),
        [None, None, Some(70), Some(60), Some(50), Some(40), Some(30)]
    );
    let gp = p.road_class("GP").unwrap().design_speed_kmh.rural.clone().unwrap();
    assert_eq!(gp.standard_one_carriageway, Some(100), "2025 amendment: single-carriageway GP");
}

#[test]
fn standard_lanes_match_the_regulation() {
    let p = pl();
    let lanes: Vec<u8> = p.road_classes.iter().map(|c| c.lanes_per_direction).collect();
    assert_eq!(lanes, [2, 2, 2, 1, 1, 1, 1], "§ 15: A, S, GP 2/2; others two-way 1/2");
}

#[test]
fn higher_classes_are_faster_and_carry_more_per_lane() {
    let p = pl();
    for pair in p.road_classes.windows(2) {
        let (hi, lo) = (&pair[0], &pair[1]);
        assert!(hi.free_flow_speed_kmh.urban >= lo.free_flow_speed_kmh.urban, "{} vs {}", hi.key, lo.key);
        assert!(hi.free_flow_speed_kmh.rural >= lo.free_flow_speed_kmh.rural, "{} vs {}", hi.key, lo.key);
        assert!(hi.capacity_pcu_h_lane.urban >= lo.capacity_pcu_h_lane.urban, "{} vs {}", hi.key, lo.key);
        assert!(hi.display.width_px > lo.display.width_px, "{} vs {}", hi.key, lo.key);
    }
}

#[test]
fn motorways_and_expressways_connect_only_to_main_roads() {
    let p = pl();
    let a = p.connections.iter().find(|c| c.from == "A").unwrap();
    assert_eq!(a.allowed, ["A", "S", "GP", "G"]);
    let s = p.connections.iter().find(|c| c.from == "S").unwrap();
    assert_eq!(s.allowed, ["A", "S", "GP", "G", "Z"]);
}

mod classification {
    use super::*;

    #[test]
    fn the_official_class_tag_wins() {
        let p = pl();
        assert_eq!(class_of(&p, &[("highway", "primary"), ("highway:class:pl", "Z")]), Some("Z".into()));
        assert_eq!(class_of(&p, &[("highway", "residential"), ("highway:class:pl", "gp")]), Some("GP".into()));
        // Unknown values are ignored and the next rules decide.
        assert_eq!(class_of(&p, &[("highway", "tertiary"), ("highway:class:pl", "X")]), Some("Z".into()));
    }

    #[test]
    fn motorway_tagged_roads_split_into_a_and_s_by_number() {
        let p = pl();
        assert_eq!(class_of(&p, &[("highway", "motorway"), ("ref", "A2;E30")]), Some("A".into()));
        assert_eq!(class_of(&p, &[("highway", "motorway"), ("ref", "S5")]), Some("S".into()));
        assert_eq!(class_of(&p, &[("highway", "motorway"), ("ref", "E261;S11")]), Some("S".into()));
        assert_eq!(class_of(&p, &[("highway", "trunk"), ("ref", "S11")]), Some("S".into()));
        // Shared sections (S roads running on a motorway) are motorway.
        assert_eq!(class_of(&p, &[("highway", "motorway"), ("ref", "A2;S5;S11")]), Some("A".into()));
    }

    #[test]
    fn administrative_category_gives_the_standard_class() {
        let p = pl();
        assert_eq!(class_of(&p, &[("highway", "primary"), ("ref", "92")]), Some("GP".into()), "national road");
        assert_eq!(class_of(&p, &[("highway", "primary"), ("ref", "196")]), Some("G".into()), "voivodeship road");
        assert_eq!(class_of(&p, &[("highway", "tertiary"), ("ref", "2401P")]), Some("Z".into()), "county road");
        assert_eq!(
            class_of(&p, &[("highway", "unclassified"), ("ref", "123456P")]),
            Some("L".into()),
            "municipal road"
        );
        assert_eq!(
            class_of(&p, &[("highway", "secondary"), ("highway:category:pl", "Wojewódzka")]),
            Some("G".into()),
            "category tag, any letter case"
        );
    }

    #[test]
    fn numeric_category_codes_are_understood() {
        let p = pl();
        assert_eq!(class_of(&p, &[("highway", "tertiary"), ("highway:category:pl", "2")]), Some("G".into()));
        let c = p.classify(&tags(&[("highway", "tertiary"), ("highway:category:pl", "3")])).unwrap();
        assert_eq!((c.class.as_str(), p.rule_kind(c.rule)), ("Z", RuleKind::Category));
    }

    #[test]
    fn two_lanes_each_way_make_a_collector_a_main_road() {
        let p = pl();
        // Aleja Niepodległości in Poznań: county road (Z by category) with 2 + 2 lanes.
        let al = |extra: &[(&str, &str)]| {
            let mut t = vec![("highway", "tertiary"), ("highway:category:pl", "3")];
            t.extend_from_slice(extra);
            p.classify(&tags(&t)).unwrap()
        };
        let two_way = al(&[("lanes", "4")]);
        assert_eq!((two_way.class.as_str(), two_way.upgrade), ("G", Some(0)));
        assert_eq!(al(&[("lanes", "2"), ("oneway", "yes")]).class, "G", "one carriageway of a dual road");
        assert_eq!(al(&[("lanes", "2")]).class, "Z", "1 + 1 lanes: stays a collector");
        assert_eq!(al(&[("lanes:forward", "2"), ("lanes:backward", "1")]).class, "G");
        // Not for access roads, ramps, or roads with an official class.
        assert_eq!(class_of(&p, &[("highway", "residential"), ("lanes", "2"), ("oneway", "yes")]), Some("D".into()));
        assert_eq!(class_of(&p, &[("highway", "tertiary_link"), ("lanes", "2"), ("oneway", "yes")]), Some("Z".into()));
        assert_eq!(
            class_of(&p, &[("highway", "tertiary"), ("highway:class:pl", "Z"), ("lanes", "4")]),
            Some("Z".into())
        );
    }

    #[test]
    fn falls_back_to_the_osm_road_type() {
        let p = pl();
        assert_eq!(class_of(&p, &[("highway", "trunk")]), Some("GP".into()));
        assert_eq!(class_of(&p, &[("highway", "primary")]), Some("GP".into()));
        assert_eq!(class_of(&p, &[("highway", "secondary")]), Some("G".into()));
        assert_eq!(class_of(&p, &[("highway", "tertiary")]), Some("Z".into()));
        assert_eq!(class_of(&p, &[("highway", "unclassified")]), Some("L".into()));
        assert_eq!(class_of(&p, &[("highway", "residential")]), Some("D".into()));
        assert_eq!(class_of(&p, &[("highway", "living_street")]), Some("D".into()));
    }

    #[test]
    fn non_car_ways_are_not_part_of_the_road_network() {
        let p = pl();
        for highway in ["footway", "cycleway", "service", "track", "path", "steps", "construction"] {
            assert_eq!(class_of(&p, &[("highway", highway)]), None, "{highway}");
        }
        assert_eq!(p.classify(&tags(&[("name", "no highway tag")])), None);
    }

    #[test]
    fn ramps_are_flagged() {
        let p = pl();
        let c = p.classify(&tags(&[("highway", "motorway_link"), ("ref", "A2")])).unwrap();
        assert!(c.ramp);
        assert_eq!(c.class, "A");
        assert!(!p.classify(&tags(&[("highway", "primary")])).unwrap().ramp);
    }
}

mod errors {
    use super::*;

    fn broken(edit: impl Fn(&mut serde_json::Value)) -> ProfileError {
        let mut value: serde_json::Value = serde_json::from_str(BUILT_IN_PL).unwrap();
        edit(&mut value);
        load(&value.to_string(), "pl.json").expect_err("the edited profile must be rejected")
    }

    #[test]
    fn syntax_errors_report_line_and_column() {
        let e = load("{\n  \"id\": \"pl\",\n  oops\n}", "pl.json").unwrap_err();
        assert_eq!(e.key(), "profile.error.syntax");
        assert_eq!(e.message.params.get("line"), Some(&tm_msg::Param::Num(3.0)));
    }

    #[test]
    fn a_missing_field_is_named_with_its_path() {
        let e = broken(|v| {
            v["roadClasses"][2].as_object_mut().unwrap().remove("bpr");
        });
        assert_eq!(e.key(), "profile.error.missingField");
        assert_eq!(e.field(), Some("roadClasses[2].bpr"));
    }

    #[test]
    fn a_misspelt_field_is_reported() {
        let e = broken(|v| {
            v["roadClasses"][0]["capacityPcuHLanes"] = serde_json::json!(1);
        });
        assert_eq!(e.key(), "profile.error.unknownField");
        assert_eq!(e.field(), Some("roadClasses[0].capacityPcuHLanes"));
    }

    #[test]
    fn a_wrong_type_is_reported_with_its_path() {
        let e = broken(|v| v["roadClasses"][3]["capacityPcuHLane"]["urban"] = serde_json::json!("lots"));
        assert_eq!(e.key(), "profile.error.invalidValue");
        assert_eq!(e.field(), Some("roadClasses[3].capacityPcuHLane.urban"));
    }

    #[test]
    fn an_unknown_mode_is_reported() {
        let e = broken(|v| v["roadClasses"][0]["modes"] = serde_json::json!(["car", "hovercraft"]));
        assert_eq!(e.key(), "profile.error.unknownValue");
        assert_eq!(e.field(), Some("roadClasses[0].modes[1]"));
    }

    #[test]
    fn rules_must_point_to_existing_classes() {
        let e = broken(|v| v["osmClassification"]["rules"][5]["class"] = serde_json::json!("X"));
        assert_eq!(e.key(), "profile.error.unknownClass");
        assert_eq!(e.field(), Some("osmClassification.rules[5].class"));
    }

    #[test]
    fn values_must_be_positive_and_bounds_increasing() {
        let e = broken(|v| v["roadClasses"][1]["capacityPcuHLane"]["rural"] = serde_json::json!(0));
        assert_eq!((e.key(), e.field()), ("profile.error.notPositive", Some("roadClasses[1].capacityPcuHLane.rural")));
        let e = broken(|v| v["los"]["upperBounds"]["C"] = serde_json::json!(0.65));
        assert_eq!((e.key(), e.field()), ("profile.error.notIncreasing", Some("los.upperBounds.C")));
    }

    #[test]
    fn duplicate_classes_and_bad_patterns_are_rejected() {
        let e = broken(|v| v["roadClasses"][6]["key"] = serde_json::json!("A"));
        assert_eq!(e.key(), "profile.error.duplicateClass");
        let e = broken(|v| v["adminCategories"][0]["refPattern"] = serde_json::json!("(unclosed"));
        assert_eq!((e.key(), e.field()), ("profile.error.badPattern", Some("adminCategories[0].refPattern")));
    }

    #[test]
    fn upgrades_must_raise_the_class() {
        let e = broken(|v| v["osmClassification"]["upgrades"][0]["toClass"] = serde_json::json!("D"));
        assert_eq!(
            (e.key(), e.field()),
            ("profile.error.upgradeNotHigher", Some("osmClassification.upgrades[0].fromClasses[0]"))
        );
    }

    #[test]
    fn colours_must_be_hex() {
        let e = broken(|v| v["roadClasses"][2]["display"]["color"]["dark"] = serde_json::json!("grey"));
        assert_eq!((e.key(), e.field()), ("profile.error.badColor", Some("roadClasses[2].display.color.dark")));
    }

    #[test]
    fn drawing_values_must_be_positive_and_marking_colours_known() {
        let e = broken(|v| v["drawing"]["markings"]["lines"]["laneShort"]["gapM"] = serde_json::json!(0));
        assert_eq!((e.key(), e.field()), ("profile.error.notPositive", Some("drawing.markings.lines.laneShort.gapM")));
        let e = broken(|v| v["roadClasses"][6]["display"]["crossSection"]["medianM"] = serde_json::json!(-1));
        assert_eq!(
            (e.key(), e.field()),
            ("profile.error.negative", Some("roadClasses[6].display.crossSection.medianM"))
        );
        let e = broken(|v| v["roadClasses"][0]["display"]["maxLanesPerDirection"] = serde_json::json!(1));
        assert_eq!(e.key(), "profile.error.maxLanes");
        let e = broken(|v| v["drawing"]["markings"]["colors"]["centre"] = serde_json::json!("red"));
        assert_eq!(e.field(), Some("drawing.markings.colors.centre"));
    }

    #[test]
    fn a_rule_needs_exactly_one_way_to_pick_a_class() {
        let e = broken(|v| v["osmClassification"]["rules"][3]["classFromCategory"] = serde_json::json!(true));
        assert_eq!(e.key(), "profile.error.ruleNeedsOneClassSource");
    }
}
