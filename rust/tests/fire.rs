use std::collections::BTreeMap;
use ti4_core::{
    board::Board,
    combat::Battle,
    fire::FireWindow,
    hex::Hex,
    production::{Ability, Profile},
    tactical::{Kind, Location, TacticalState, Unit},
};

fn unit(id: u64, owner: usize, kind: Kind, location: Location) -> Unit {
    Unit {
        id,
        owner,
        kind,
        location,
        move_value: 1,
        capacity: 0,
        capacity_used: 1,
        damaged: false,
        combat_hits_on: 8,
        combat_dice: 1,
        sustain: false,
    }
}

fn profile(barrage: Option<Ability>, cannon: Option<Ability>, deep: bool) -> Profile {
    Profile {
        barrage,
        space_cannon: cannon,
        deep_space_cannon: deep,
        ..Profile::default()
    }
}

#[test]
fn scramble_rerolls_all_bombardment_dice_before_assigning_hits() {
    let h = Hex { q: 0, r: 0 };
    let mut state = TacticalState::new(BTreeMap::new());
    state.planet_owners.insert((h, "a".into()), 1);
    state
        .units
        .insert(1, unit(1, 0, Kind::Dreadnought, Location::Space(h)));
    state.units.insert(
        2,
        unit(
            2,
            1,
            Kind::Infantry,
            Location::Planet {
                system: h,
                planet: "a".into(),
            },
        ),
    );
    state.production.profiles.insert(
        (0, Kind::Dreadnought),
        Profile {
            bombardment: Some(Ability {
                hits_on: 5,
                dice: 1,
            }),
            ..Profile::default()
        },
    );
    state.technology.owned.insert(0, ["ps".into()].into());
    let mut fire = FireWindow::bombardment(&state, h, 0, &BTreeMap::from([(1, "a".into())]))
        .unwrap()
        .unwrap();
    assert_eq!(
        fire.roll_with_scramble(&mut state, &[10, 10], true)
            .unwrap(),
        2
    );
    assert_eq!(fire.scramble_shooter(), Some(0));
    assert!(fire.assign(&mut state, 2, false).is_err());
    assert!(fire.reroll_scramble(&mut state, &[1]).is_err());
    assert_eq!(fire.reroll_scramble(&mut state, &[1, 1]).unwrap(), 0);
    assert!(fire.finished());
    assert!(state.units.contains_key(&2));
}

#[test]
fn x89_omega_omega_doubles_bombardment_and_exhausts_the_planet_even_on_a_miss() {
    let h = Hex { q: 0, r: 0 };
    let mut state = TacticalState::new(BTreeMap::new());
    state
        .technology
        .owned
        .entry(0)
        .or_default()
        .insert("x89c4".into());
    state.planet_owners.insert((h, "a".into()), 1);
    state
        .units
        .insert(1, unit(1, 0, Kind::Dreadnought, Location::Space(h)));
    for id in 2..5 {
        state.units.insert(
            id,
            unit(
                id,
                1,
                Kind::Infantry,
                Location::Planet {
                    system: h,
                    planet: "a".into(),
                },
            ),
        );
    }
    state.production.profiles.insert(
        (0, Kind::Dreadnought),
        Profile {
            bombardment: Some(Ability {
                hits_on: 5,
                dice: 1,
            }),
            ..Profile::default()
        },
    );
    let order = BTreeMap::from([(1, "a".into())]);
    let mut fire = FireWindow::bombardment(&state, h, 0, &order)
        .unwrap()
        .unwrap();
    assert_eq!(fire.roll(&mut state, &[10]).unwrap(), 2);
    assert_eq!(fire.pending(), 2);
    assert!(state.production.exhausted.contains(&(1, "a".into())));
    state.production.exhausted.clear();
    let mut fire = FireWindow::bombardment(&state, h, 0, &order)
        .unwrap()
        .unwrap();
    assert_eq!(fire.roll(&mut state, &[1]).unwrap(), 0);
    assert!(state.production.exhausted.contains(&(1, "a".into())));
}

#[test]
fn bombardment_can_target_an_empty_enemy_or_uncontrolled_planet() {
    let h = Hex { q: 0, r: 0 };
    let mut state = TacticalState::new(BTreeMap::new());
    state
        .planets
        .insert(h, ["a", "b", "c"].map(String::from).into_iter().collect());
    state.planet_owners.insert((h, "a".into()), 1);
    state.planet_owners.insert((h, "c".into()), 0);
    state
        .technology
        .owned
        .entry(0)
        .or_default()
        .insert("x89c4".into());
    state
        .units
        .insert(1, unit(1, 0, Kind::Dreadnought, Location::Space(h)));
    state.production.profiles.insert(
        (0, Kind::Dreadnought),
        Profile {
            bombardment: Some(Ability {
                hits_on: 5,
                dice: 1,
            }),
            ..Profile::default()
        },
    );
    assert_eq!(FireWindow::bombard_targets(&state, h, 0), vec!["a", "b"]);
    let mut fire = FireWindow::bombardment(&state, h, 0, &BTreeMap::from([(1, "a".into())]))
        .unwrap()
        .unwrap();
    assert_eq!(fire.roll(&mut state, &[1]).unwrap(), 0);
    assert!(fire.finished());
    assert!(state.production.exhausted.contains(&(1, "a".into())));
    let mut fire = FireWindow::bombardment(&state, h, 0, &BTreeMap::from([(1, "b".into())]))
        .unwrap()
        .unwrap();
    assert_eq!(fire.roll(&mut state, &[10]).unwrap(), 2);
    assert_eq!(fire.pending(), 0);
    assert!(fire.finished());
}

#[test]
fn barrage_is_simultaneous_and_validates_dice() {
    let h = Hex { q: 0, r: 0 };
    let mut state = TacticalState::new(BTreeMap::from([(0, 3), (1, 3)]));
    for (id, owner, kind) in [
        (1, 0, Kind::Destroyer),
        (2, 0, Kind::Fighter),
        (3, 1, Kind::Destroyer),
        (4, 1, Kind::Fighter),
    ] {
        state
            .units
            .insert(id, unit(id, owner, kind, Location::Space(h)));
    }
    for owner in 0..2 {
        state.production.profiles.insert(
            (owner, Kind::Destroyer),
            profile(
                Some(Ability {
                    hits_on: 9,
                    dice: 2,
                }),
                None,
                false,
            ),
        );
    }
    let mut battle = Battle::space(&state, h, 0).unwrap().unwrap();
    assert!(battle.barrage_pending());
    assert!(battle.roll([&[1, 1], &[1, 1]], [0, 0]).is_err());
    assert!(battle.roll_barrage([&[10, 1], &[0, 1]]).is_err());
    assert!(battle.barrage_pending());
    assert_eq!(battle.roll_barrage([&[10, 1], &[10, 1]]).unwrap(), [1, 1]);
    assert!(!battle.side(0).unwrap().contains_key(&2));
    assert!(!battle.side(1).unwrap().contains_key(&4));
    assert!(battle.roll_barrage([&[10, 1], &[10, 1]]).is_err());
    battle.decline_retreat(1).unwrap();
    battle.decline_retreat(0).unwrap();
    battle.roll([&[1], &[1]], [0, 0]).unwrap();
}

#[test]
fn waylay_assigns_barrage_hits_to_any_ship_and_only_before_the_roll() {
    let h = Hex { q: 0, r: 0 };
    let mut state = TacticalState::new(BTreeMap::from([(0, 3), (1, 3)]));
    for (id, owner, kind) in [
        (1, 0, Kind::Destroyer),
        (2, 1, Kind::Cruiser),
        (3, 1, Kind::Fighter),
    ] {
        state
            .units
            .insert(id, unit(id, owner, kind, Location::Space(h)));
    }
    state.production.profiles.insert(
        (0, Kind::Destroyer),
        profile(
            Some(Ability {
                hits_on: 9,
                dice: 2,
            }),
            None,
            false,
        ),
    );
    let mut battle = Battle::space(&state, h, 0).unwrap().unwrap();
    assert!(battle.card_effect(1, "Waylay").is_err());
    battle.card_effect(0, "Waylay").unwrap();
    assert!(battle.card_effect(0, "Waylay").is_err());
    assert_eq!(battle.roll_barrage([&[10, 10], &[]]).unwrap(), [2, 0]);
    assert_eq!(battle.pending(1), Some(2));
    assert!(battle.side(1).unwrap().contains_key(&3));
    battle.assign_hit(1, 2, false).unwrap();
    battle.assign_hit(1, 3, false).unwrap();
    assert_eq!(battle.pending(1), Some(0));
    assert!(battle.card_effect(0, "Waylay").is_err());
}

#[test]
fn deep_cannon_uses_tech_and_assigns_sustain() {
    let board =
        Board::from_json(r#"{"tiles":[{"q":0,"r":0,"id":"01"},{"q":1,"r":0,"id":"02"}]}"#).unwrap();
    let h = Hex { q: 0, r: 0 };
    let next = Hex { q: 1, r: 0 };
    let mut state = TacticalState::new(BTreeMap::from([(0, 3), (1, 3)]));
    let mut ship = unit(1, 0, Kind::Dreadnought, Location::Space(h));
    ship.sustain = true;
    state.units.insert(1, ship);
    state.units.insert(
        2,
        unit(2, 0, Kind::Infantry, Location::Cargo { carrier: 1 }),
    );
    state.units.insert(
        3,
        unit(
            3,
            1,
            Kind::Pds,
            Location::Planet {
                system: next,
                planet: "planet".into(),
            },
        ),
    );
    state.production.profiles.insert(
        (1, Kind::Pds),
        profile(
            None,
            Some(Ability {
                hits_on: 6,
                dice: 1,
            }),
            true,
        ),
    );
    state.technology.owned.insert(0, ["amd".into()].into());
    state.technology.owned.insert(1, ["ps".into()].into());
    let mut fire = FireWindow::offense(&state, &board, h, 0, 2).unwrap();
    assert_eq!(fire.participants(), Some((1, Some(0))));
    assert_eq!(fire.dice_count(&state), 2);
    assert!(fire.roll(&mut state, &[6, 0]).is_err());
    assert_eq!(fire.roll(&mut state, &[6, 7]).unwrap(), 1);
    assert_eq!(fire.pending(), 1);
    assert!(fire.assign(&mut state, 3, false).is_err());
    fire.assign(&mut state, 1, true).unwrap();
    assert!(state.units[&1].damaged);
    assert!(fire.finished());
    state
        .production
        .profiles
        .get_mut(&(1, Kind::Pds))
        .unwrap()
        .deep_space_cannon = false;
    assert!(FireWindow::offense(&state, &board, h, 0, 2).is_none());
}

#[test]
fn defense_only_targets_invading_ground_forces_on_that_planet() {
    let h = Hex { q: 0, r: 0 };
    let mut state = TacticalState::new(BTreeMap::from([(0, 3), (1, 3)]));
    for (id, owner, kind, planet) in [
        (1, 0, Kind::Infantry, "a"),
        (2, 0, Kind::Infantry, "b"),
        (3, 1, Kind::Pds, "a"),
    ] {
        state.units.insert(
            id,
            unit(
                id,
                owner,
                kind,
                Location::Planet {
                    system: h,
                    planet: planet.into(),
                },
            ),
        );
    }
    state.production.profiles.insert(
        (1, Kind::Pds),
        profile(
            None,
            Some(Ability {
                hits_on: 6,
                dice: 1,
            }),
            false,
        ),
    );
    let mut disruptors = state.clone();
    disruptors
        .technology
        .owned
        .entry(0)
        .or_default()
        .insert("l4".into());
    assert!(FireWindow::defense(&disruptors, h, "a", 0).is_none());
    let mut fire = FireWindow::defense(&state, h, "a", 0).unwrap();
    assert_eq!(fire.targets(&state), vec![1]);
    fire.roll(&mut state, &[10]).unwrap();
    fire.assign(&mut state, 1, false).unwrap();
    assert!(fire.finished());
    assert!(state.units.contains_key(&2));
    assert!(FireWindow::defense(&state, h, "a", 0).is_none());
}

#[test]
fn bombardment_respects_shields_and_limits_plasma_to_one_roll() {
    let h = Hex { q: 0, r: 0 };
    let mut state = TacticalState::new(BTreeMap::from([(0, 3), (1, 3)]));
    state
        .units
        .insert(1, unit(1, 0, Kind::Dreadnought, Location::Space(h)));
    state
        .units
        .insert(2, unit(2, 0, Kind::Dreadnought, Location::Space(h)));
    for (id, kind, planet) in [
        (3, Kind::Infantry, "a"),
        (4, Kind::Infantry, "b"),
        (5, Kind::Pds, "b"),
    ] {
        state.units.insert(
            id,
            unit(
                id,
                1,
                kind,
                Location::Planet {
                    system: h,
                    planet: planet.into(),
                },
            ),
        );
    }
    state.production.profiles.insert(
        (0, Kind::Dreadnought),
        Profile {
            bombardment: Some(Ability {
                hits_on: 5,
                dice: 1,
            }),
            ..Profile::default()
        },
    );
    state.production.profiles.insert(
        (1, Kind::Pds),
        Profile {
            planetary_shield: true,
            ..Profile::default()
        },
    );
    state.technology.owned.insert(0, ["ps".into()].into());
    assert_eq!(FireWindow::bombard_targets(&state, h, 0), vec!["a"]);
    assert!(FireWindow::bombardment(&state, h, 0, &BTreeMap::from([(1, "b".into())])).is_err());
    state
        .units
        .insert(6, unit(6, 0, Kind::WarSun, Location::Space(h)));
    state.production.profiles.insert(
        (0, Kind::WarSun),
        Profile {
            disables_planetary_shield: true,
            ..Profile::default()
        },
    );
    assert_eq!(FireWindow::bombard_targets(&state, h, 0), vec!["a", "b"]);
    let mut fire = FireWindow::bombardment(
        &state,
        h,
        0,
        &BTreeMap::from([(1, "a".into()), (2, "b".into())]),
    )
    .unwrap()
    .unwrap();
    assert_eq!(fire.dice_count(&state), 2);
    fire.roll(&mut state, &[10, 1]).unwrap();
    fire.assign(&mut state, 3, false).unwrap();
    assert_eq!(fire.dice_count(&state), 1);
    fire.roll(&mut state, &[10]).unwrap();
    fire.assign(&mut state, 4, false).unwrap();
    assert!(fire.finished());
    assert!(state.units.contains_key(&5));
    state
        .units
        .insert(7, unit(7, 1, Kind::Fighter, Location::Space(h)));
    assert!(FireWindow::bombard_ships(&state, h, 0).is_empty());
}

#[test]
fn conventions_prevents_bombardment_on_cultural_planets() {
    use ti4_core::tactical::PlanetInfo;
    let h = Hex { q: 0, r: 0 };
    let mut state = TacticalState::new(BTreeMap::new());
    state
        .units
        .insert(1, unit(1, 0, Kind::Dreadnought, Location::Space(h)));
    for (id, planet, trait_name) in [(2, "a", "CULTURAL"), (3, "b", "INDUSTRIAL")] {
        state.units.insert(
            id,
            unit(
                id,
                1,
                Kind::Infantry,
                Location::Planet {
                    system: h,
                    planet: planet.into(),
                },
            ),
        );
        state.planet_info.insert(
            (h, planet.into()),
            PlanetInfo {
                trait_name: Some(trait_name.into()),
                ..Default::default()
            },
        );
    }
    state.production.profiles.insert(
        (0, Kind::Dreadnought),
        Profile {
            bombardment: Some(Ability {
                hits_on: 5,
                dice: 1,
            }),
            ..Default::default()
        },
    );
    assert_eq!(FireWindow::bombard_targets(&state, h, 0), vec!["a", "b"]);
    state.conventions_of_war = true;
    assert_eq!(FireWindow::bombard_targets(&state, h, 0), vec!["b"]);
    assert!(FireWindow::bombardment(&state, h, 0, &BTreeMap::from([(1, "a".into())])).is_err());
}

#[test]
fn maneuvering_jets_cancels_one_hit_per_cannon_roll() {
    let board = Board::from_json(r#"{"tiles":[{"q":0,"r":0,"id":"01"}]}"#).unwrap();
    let h = Hex { q: 0, r: 0 };
    let mut state = TacticalState::new(BTreeMap::from([(0, 3), (1, 3)]));
    state
        .units
        .insert(1, unit(1, 0, Kind::Carrier, Location::Space(h)));
    state
        .units
        .insert(3, unit(3, 0, Kind::Fighter, Location::Space(h)));
    state.units.insert(
        2,
        unit(
            2,
            1,
            Kind::Pds,
            Location::Planet {
                system: h,
                planet: "a".into(),
            },
        ),
    );
    state.production.profiles.insert(
        (1, Kind::Pds),
        profile(
            None,
            Some(Ability {
                hits_on: 6,
                dice: 2,
            }),
            false,
        ),
    );
    let mut fire = FireWindow::offense(&state, &board, h, 0, 2).unwrap();
    fire.roll(&mut state, &[10, 10]).unwrap();
    assert_eq!(fire.space_cannon_target(), Some(0));
    assert!(fire.cancel_space_cannon_hit(&state, 1).is_err());
    fire.cancel_space_cannon_hit(&state, 0).unwrap();
    assert_eq!(fire.pending(), 1);
    assert!(fire.cancel_space_cannon_hit(&state, 0).is_err());
}
