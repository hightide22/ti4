use std::{collections::BTreeMap, path::PathBuf, sync::Arc};
use ti4_core::{
    board::Board,
    catalog::load_tactical,
    hex::Hex,
    production::Profile,
    tactical::{Kind, Location, TacticalState, Unit},
    technology::{Catalog, Technology, Upgrade},
};

fn card(alias: &str, types: &[&str], requirements: Option<&str>) -> Technology {
    serde_json::from_value(serde_json::json!({
        "alias": alias, "types": types, "requirements": requirements,
        "source": "base"
    }))
    .unwrap()
}

fn setup() -> TacticalState {
    let mut state = TacticalState::new(BTreeMap::from([(0, 3)]));
    let profile = Profile {
        cost_halves: 6,
        move_value: 2,
        capacity: 6,
        capacity_used: 1,
        combat_hits_on: 9,
        combat_dice: 1,
        sustain: false,
        production: None,
        ..Profile::default()
    };
    state.technology.catalog = Arc::new(Catalog::new(
        vec![
            card("amd", &["PROPULSION"], None),
            card("aida", &["WARFARE"], None),
            card("cv2", &["UNITUPGRADE"], Some("BB")),
            card("gd", &["PROPULSION"], Some("B")),
            card("st", &["CYBERNETIC"], None),
        ],
        vec![Upgrade {
            technology: "cv2".into(),
            faction: None,
            kind: Kind::Carrier,
            profile,
        }],
    ));
    state.technology.factions.insert(0, "sol".into());
    state
        .technology
        .owned
        .insert(0, ["amd".into(), "aida".into()].into());
    let h = Hex { q: 0, r: 0 };
    state.planet_owners.insert((h, "centauri".into()), 0);
    state
        .technology
        .specialties
        .insert((h, "centauri".into()), vec!["PROPULSION".into()]);
    state.units.insert(
        1,
        Unit {
            id: 1,
            owner: 0,
            kind: Kind::Carrier,
            location: Location::Space(h),
            move_value: 1,
            capacity: 4,
            capacity_used: 1,
            damaged: false,
            combat_hits_on: 9,
            combat_dice: 1,
            sustain: false,
        },
    );
    state
}

#[test]
fn research_validates_before_exhausting_and_upgrades_existing_units() {
    let mut state = setup();
    assert!(state.research(0, "cv2", &[], false).is_err());
    assert!(!state.technology.has(0, "cv2"));
    state
        .research(0, "cv2", &["centauri".into()], false)
        .unwrap();
    assert!(state.technology.has(0, "cv2"));
    assert!(state.production.exhausted.contains(&(0, "centauri".into())));
    assert_eq!(
        (state.units[&1].move_value, state.units[&1].capacity),
        (2, 6)
    );
    assert_eq!(state.production.profiles[&(0, Kind::Carrier)].capacity, 6);
    assert!(state.research(0, "cv2", &[], false).is_err());
}

#[test]
fn valefar_tokens_replace_faction_tech_and_restore_unit_profiles() {
    let mut state = setup();
    state.technology.factions.insert(0, "nekro".into());
    state.technology.factions.insert(1, "sol".into());
    let catalog = Arc::make_mut(&mut state.technology.catalog);
    for (alias, faction, upgrade) in [("solcarrier", "sol", true), ("solinf", "sol", false)] {
        let mut tech = card(
            alias,
            if upgrade {
                &["UNITUPGRADE"]
            } else {
                &["BIOTIC"]
            },
            None,
        );
        tech.faction = Some(faction.into());
        catalog.cards.insert(alias.into(), tech);
    }
    catalog.upgrades.push(Upgrade {
        technology: "solcarrier".into(),
        faction: Some("sol".into()),
        kind: Kind::Carrier,
        profile: Profile {
            move_value: 3,
            capacity: 8,
            ..Profile::default()
        },
    });
    state.production.profiles.insert(
        (0, Kind::Carrier),
        Profile {
            move_value: 1,
            capacity: 4,
            ..Profile::default()
        },
    );
    state.technology.owned.insert(
        1,
        ["solcarrier".into(), "solinf".into(), "cv2".into()].into(),
    );
    state.gain_from_player(0, 1, "solcarrier", Some(0)).unwrap();
    assert_eq!(state.units[&1].capacity, 8);
    assert!(state.gain_from_player(0, 1, "solinf", None).is_err());
    state.gain_from_player(0, 1, "cv2", None).unwrap();
    assert_eq!(state.units[&1].capacity, 8);
    state.gain_from_player(0, 1, "solinf", Some(0)).unwrap();
    assert!(!state.technology.has(0, "solcarrier"));
    assert!(state.technology.has(0, "solinf"));
    assert_eq!(state.units[&1].capacity, 6);
    assert!(state.gain_from_player(0, 1, "solinf", Some(1)).is_err());
}

#[test]
fn schematics_only_waives_war_sun_prerequisites_after_a_technology_is_owned() {
    let mut state = setup();
    let catalog = Arc::make_mut(&mut state.technology.catalog);
    catalog
        .cards
        .insert("ws".into(), card("ws", &["UNITUPGRADE"], Some("RRRY")));
    catalog.upgrades.push(Upgrade {
        technology: "ws".into(),
        faction: None,
        kind: Kind::WarSun,
        profile: Profile::default(),
    });
    state.publicized_schematics = true;
    assert!(state.research(0, "ws", &[], false).is_err());
    state.technology.owned.insert(1, ["ws".into()].into());
    state.publicized_schematics = false;
    assert!(state.research(0, "ws", &[], false).is_err());
    state.publicized_schematics = true;
    state.research(0, "ws", &[], false).unwrap();
    assert!(state.production.war_sun.contains(&0));
    assert!(state.research(0, "cv2", &[], false).is_err());
}

#[test]
fn algorithm_and_specialty_cannot_be_spent_twice() {
    let mut state = setup();
    Arc::make_mut(&mut state.technology.catalog)
        .cards
        .get_mut("cv2")
        .unwrap()
        .requirements = Some("BBB".into());
    state.production.exhausted.insert((0, "centauri".into()));
    assert!(state
        .research(0, "cv2", &["centauri".into()], true)
        .is_err());
    assert!(!state.technology.exhausted.contains(&(0, "aida".into())));
    state.production.exhausted.clear();
    state
        .research(0, "cv2", &["centauri".into()], true)
        .unwrap();
    assert!(state.technology.exhausted.contains(&(0, "aida".into())));
    assert!(state
        .research(0, "gd", &["centauri".into()], false)
        .is_err());
    state.research(0, "gd", &[], false).unwrap();
    assert!(state.technology.movement(0).gravity_drive);
    assert!(state.technology.movement(0).antimass);
}

#[test]
fn bundled_catalog_loads_research_and_upgrades() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .to_path_buf();
    let resources = root.join("assets/source/asyncti4/src/main/resources");
    if !resources.exists() {
        return;
    }
    let board =
        Board::from_json(&std::fs::read_to_string(root.join("maps/three_player.json")).unwrap())
            .unwrap();
    let state = load_tactical(&board, &resources).unwrap();
    assert!(state.technology.catalog.cards.contains_key("cv2"));
    assert!(state
        .technology
        .catalog
        .upgrades
        .iter()
        .any(|u| u.technology == "cv2" && u.kind == Kind::Carrier));
    assert_eq!(state.technology.factions.len(), 3);
}

#[test]
fn multiple_specialties_are_matched_independently_of_order() {
    let mut state = setup();
    let h = Hex { q: 0, r: 0 };
    Arc::make_mut(&mut state.technology.catalog)
        .cards
        .get_mut("cv2")
        .unwrap()
        .requirements = Some("BBG".into());
    state.technology.specialties.insert(
        (h, "centauri".into()),
        vec!["PROPULSION".into(), "BIOTIC".into()],
    );
    state.planet_owners.insert((h, "newalbion".into()), 0);
    state
        .technology
        .specialties
        .insert((h, "newalbion".into()), vec!["PROPULSION".into()]);
    state
        .research(0, "cv2", &["centauri".into(), "newalbion".into()], false)
        .unwrap();
}
