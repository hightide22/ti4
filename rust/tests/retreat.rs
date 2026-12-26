use std::collections::BTreeMap;
use ti4_core::{
    board::Board,
    combat::{Battle, Outcome},
    hex::Hex,
    tactical::{Kind, Location, TacticalState, Unit},
};

#[test]
fn nexus_sovereignty_applies_to_retreats_except_for_creuss() {
    use ti4_core::tactical::Terrain;
    let board =
        Board::from_json(r#"{"tiles":[{"q":0,"r":0,"id":"82"},{"q":3,"r":0,"id":"26"}]}"#).unwrap();
    let nexus = Hex { q: 0, r: 0 };
    let destination = Hex { q: 3, r: 0 };
    let mut state = TacticalState::new(BTreeMap::new());
    for h in [nexus, destination] {
        state.terrain.insert(
            h,
            Terrain {
                wormholes: ["ALPHA".into()].into(),
                ..Default::default()
            },
        );
    }
    state
        .units
        .insert(1, ship(1, 0, Kind::Cruiser, Location::Space(nexus), 0));
    state
        .units
        .insert(2, ship(2, 1, Kind::Cruiser, Location::Space(nexus), 0));
    state
        .planet_owners
        .insert((destination, "planet".into()), 1);
    let battle = Battle::space(&state, nexus, 0).unwrap().unwrap();
    assert!(battle
        .retreat_destinations(&state, &board, 1)
        .contains(&destination));
    state.nexus_sovereignty = true;
    assert!(!battle
        .retreat_destinations(&state, &board, 1)
        .contains(&destination));
    state.technology.factions.insert(1, "creuss".into());
    assert!(battle
        .retreat_destinations(&state, &board, 1)
        .contains(&destination));
}

fn ship(id: u64, owner: usize, kind: Kind, location: Location, capacity: u8) -> Unit {
    Unit {
        id,
        owner,
        kind,
        location,
        move_value: 1,
        capacity,
        capacity_used: 1,
        damaged: false,
        combat_hits_on: 8,
        combat_dice: 1,
        sustain: false,
    }
}

fn setup() -> (Board, TacticalState, Hex, Hex) {
    let board = Board::from_json(
        r#"{"tiles":[{"q":0,"r":0,"id":"01"},{"q":1,"r":0,"id":"02"},{"q":-1,"r":0,"id":"03"}]}"#,
    )
    .unwrap();
    let h = Hex { q: 0, r: 0 };
    let dest = Hex { q: 1, r: 0 };
    let mut state = TacticalState::new(BTreeMap::from([(0, 3), (1, 3)]));
    state
        .units
        .insert(1, ship(1, 0, Kind::Cruiser, Location::Space(h), 0));
    state
        .units
        .insert(2, ship(2, 1, Kind::Carrier, Location::Space(h), 2));
    state.units.insert(
        3,
        ship(3, 1, Kind::Infantry, Location::Cargo { carrier: 2 }, 0),
    );
    state.planet_owners.insert((dest, "planet".into()), 1);
    (board, state, h, dest)
}

#[test]
fn defender_announces_before_roll_and_relocates_after_hits() {
    let (board, mut state, h, dest) = setup();
    let mut battle = Battle::space(&state, h, 0).unwrap().unwrap();
    assert_eq!(battle.retreat_stage(), Some(1));
    assert!(battle.roll([&[1], &[1]], [0, 0]).is_err());
    assert!(battle.decline_retreat(0).is_err());
    assert!(battle
        .announce_retreat(&state, &board, 1, Hex { q: -1, r: 0 })
        .is_err());
    battle.announce_retreat(&state, &board, 1, dest).unwrap();
    battle.roll([&[1], &[1]], [0, 0]).unwrap();
    assert_eq!(state.units[&2].location, Location::Space(h));
    assert_eq!(
        battle.finish_space_round(&mut state, &board).unwrap(),
        Some((1, dest))
    );
    assert_eq!(battle.outcome(), Outcome::Winner(0));
    battle.apply(&mut state).unwrap();
    assert_eq!(state.units[&2].location, Location::Space(dest));
    assert_eq!(state.units[&3].location, Location::Cargo { carrier: 2 });
}

#[test]
fn reflective_shielding_requires_a_ship_to_sustain_and_produces_two_hits() {
    let (_, mut state, h, _) = setup();
    state.units.get_mut(&2).unwrap().sustain = true;
    state
        .units
        .insert(4, ship(4, 0, Kind::Cruiser, Location::Space(h), 0));
    let mut battle = Battle::space(&state, h, 0).unwrap().unwrap();
    battle.decline_retreat(1).unwrap();
    battle.decline_retreat(0).unwrap();
    assert!(battle.card_effect(1, "Reflective Shielding").is_err());
    battle.roll([&[10, 1], &[1]], [0, 0]).unwrap();
    battle.assign_hit(1, 2, true).unwrap();
    assert!(battle.card_effect(0, "Reflective Shielding").is_err());
    battle.card_effect(1, "Reflective Shielding").unwrap();
    assert_eq!(battle.pending(0), Some(2));
    assert!(battle.card_effect(1, "Reflective Shielding").is_err());
    battle.card_effect(0, "Direct Hit").unwrap();
    assert!(!battle.side(1).unwrap().contains_key(&2));
}

#[test]
fn skilled_retreat_can_enter_an_empty_system_and_ends_in_a_draw() {
    let (board, mut state, h, _) = setup();
    let empty = Hex { q: -1, r: 0 };
    let mut battle = Battle::space(&state, h, 0).unwrap().unwrap();
    assert!(!battle
        .retreat_destinations(&state, &board, 1)
        .contains(&empty));
    assert!(battle
        .skilled_retreat_destinations(&state, &board, 1)
        .contains(&empty));
    assert!(battle.begin_skilled_retreat(&state, &board, 1, h).is_err());
    battle
        .begin_skilled_retreat(&state, &board, 1, empty)
        .unwrap();
    assert!(battle.roll([&[1], &[1]], [0, 0]).is_err());
    assert_eq!(
        battle.finish_space_round(&mut state, &board).unwrap(),
        Some((1, empty))
    );
    assert_eq!(battle.outcome(), Outcome::RetreatDraw);
    battle.apply(&mut state).unwrap();
    assert_eq!(state.units[&1].location, Location::Space(h));
    assert_eq!(state.units[&2].location, Location::Space(empty));
    assert_eq!(state.units[&3].location, Location::Cargo { carrier: 2 });
}

#[test]
fn skilled_retreat_cannot_enter_hostile_ships_or_nebula() {
    let (board, mut state, h, dest) = setup();
    let other = Hex { q: -1, r: 0 };
    state.terrain.entry(other).or_default().nebula = true;
    state
        .units
        .insert(4, ship(4, 0, Kind::Cruiser, Location::Space(dest), 0));
    let battle = Battle::space(&state, h, 0).unwrap().unwrap();
    assert!(battle
        .skilled_retreat_destinations(&state, &board, 1)
        .is_empty());
}

#[test]
fn faction_combat_modifiers_apply_to_every_space_and_ground_round() {
    let (_, mut state, h, _) = setup();
    state.technology.factions.insert(0, "sardakk".into());
    state.technology.factions.insert(1, "jolnar".into());
    let mut battle = Battle::space(&state, h, 0).unwrap().unwrap();
    battle.decline_retreat(1).unwrap();
    battle.decline_retreat(0).unwrap();
    battle.roll([&[7], &[8]], [0, 0]).unwrap();
    assert_eq!(battle.pending(1), Some(1));
    assert_eq!(battle.pending(0), Some(0));

    state.units.remove(&3);
    for id in [1, 2] {
        let unit = state.units.get_mut(&id).unwrap();
        unit.kind = Kind::Infantry;
        unit.location = Location::Planet {
            system: h,
            planet: "test".into(),
        };
    }
    let mut ground = Battle::ground(&state, h, "test", 0).unwrap().unwrap();
    ground.roll([&[7], &[8]], [0, 0]).unwrap();
    assert_eq!(ground.pending(1), Some(1));
    assert_eq!(ground.pending(0), Some(0));
    assert_eq!(ground.fire_team_dice(0).unwrap()[0].threshold, 7);
}

#[test]
fn flagship_combat_abilities_modify_only_eligible_units() {
    let (_, mut state, h, _) = setup();
    state.units.remove(&3);
    state.technology.factions.insert(0, "sardakk".into());
    state.technology.factions.insert(1, "mentak".into());
    state.units.get_mut(&1).unwrap().kind = Kind::Flagship;
    state.units.get_mut(&2).unwrap().kind = Kind::Flagship;
    state.units.get_mut(&1).unwrap().sustain = true;
    state.units.get_mut(&2).unwrap().sustain = true;
    state
        .units
        .insert(4, ship(4, 0, Kind::Cruiser, Location::Space(h), 0));
    let mut battle = Battle::space(&state, h, 0).unwrap().unwrap();
    battle.decline_retreat(1).unwrap();
    battle.decline_retreat(0).unwrap();
    battle.roll([&[1, 6], &[10]], [0, 0]).unwrap();
    assert_eq!(battle.pending(1), Some(1));
    assert!(battle.assign_hit(0, 1, true).is_err());
    battle.assign_hit(0, 1, false).unwrap();
    battle.assign_hit(1, 2, true).unwrap();
    battle.close_sustain_reaction();

    state.technology.factions.insert(0, "jolnar".into());
    state.technology.factions.insert(1, "sol".into());
    state
        .units
        .insert(5, ship(5, 1, Kind::Cruiser, Location::Space(h), 0));
    let mut jolnar = Battle::space(&state, h, 0).unwrap().unwrap();
    jolnar.decline_retreat(1).unwrap();
    jolnar.decline_retreat(0).unwrap();
    jolnar.roll([&[9, 1], &[1, 1]], [0, 0]).unwrap();
    assert_eq!(jolnar.pending(1), Some(3));
}

#[test]
fn retreat_does_not_happen_if_opponent_is_destroyed() {
    let (board, mut state, h, dest) = setup();
    let mut battle = Battle::space(&state, h, 0).unwrap().unwrap();
    battle.announce_retreat(&state, &board, 1, dest).unwrap();
    battle.roll([&[1], &[10]], [0, 0]).unwrap();
    battle.assign_hit(0, 1, false).unwrap();
    assert_eq!(battle.finish_space_round(&mut state, &board).unwrap(), None);
    battle.apply(&mut state).unwrap();
    assert_eq!(state.units[&2].location, Location::Space(h));
}

#[test]
fn no_retreat_into_enemy_ships_and_declining_starts_next_round() {
    let (board, mut state, h, dest) = setup();
    state
        .units
        .insert(4, ship(4, 0, Kind::Cruiser, Location::Space(dest), 0));
    let mut battle = Battle::space(&state, h, 0).unwrap().unwrap();
    assert!(battle.retreat_destinations(&state, &board, 1).is_empty());
    battle.decline_retreat(1).unwrap();
    battle.decline_retreat(0).unwrap();
    battle.roll([&[1], &[1]], [0, 0]).unwrap();
    battle.finish_space_round(&mut state, &board).unwrap();
    assert_eq!(battle.retreat_stage(), Some(1));
}

#[test]
fn retreat_enforces_fleet_and_transport_capacity() {
    let (board, mut state, h, dest) = setup();
    state.units.get_mut(&2).unwrap().capacity = 1;
    state
        .units
        .insert(4, ship(4, 1, Kind::Fighter, Location::Space(h), 0));
    state
        .units
        .insert(5, ship(5, 1, Kind::Cruiser, Location::Space(dest), 0));
    state.production.fleet_supply.insert(1, 1);
    state.production.profiles.insert(
        (1, Kind::Carrier),
        ti4_core::production::Profile {
            cost_halves: 6,
            ..Default::default()
        },
    );
    state.production.profiles.insert(
        (1, Kind::Cruiser),
        ti4_core::production::Profile {
            cost_halves: 4,
            ..Default::default()
        },
    );
    let mut battle = Battle::space(&state, h, 0).unwrap().unwrap();
    battle.announce_retreat(&state, &board, 1, dest).unwrap();
    battle.roll([&[1], &[1, 1]], [0, 0]).unwrap();
    assert_eq!(
        battle.finish_space_round(&mut state, &board).unwrap(),
        Some((1, dest))
    );
    battle.apply(&mut state).unwrap();
    assert!(!state.units.contains_key(&4));
    assert!(!state.units.contains_key(&5));
    assert_eq!(state.units[&2].location, Location::Space(dest));
    assert_eq!(state.units[&3].location, Location::Cargo { carrier: 2 });
}

#[test]
fn intercept_cancels_only_the_opponents_announced_retreat() {
    let (board, state, h, dest) = setup();
    let mut battle = Battle::space(&state, h, 0).unwrap().unwrap();
    battle.announce_retreat(&state, &board, 1, dest).unwrap();
    assert!(battle.card_effect(1, "Intercept").is_err());
    battle.card_effect(0, "Intercept").unwrap();
    assert_eq!(battle.announced_retreat(), None);
    assert!(battle.card_effect(0, "Intercept").is_err());
}

#[test]
fn direct_hit_resolves_immediately_after_sustain_unless_immune() {
    let (_, mut state, h, _) = setup();
    state.units.get_mut(&2).unwrap().sustain = true;
    let mut battle = Battle::space(&state, h, 0).unwrap().unwrap();
    battle.decline_retreat(1).unwrap();
    battle.decline_retreat(0).unwrap();
    battle.roll([&[10], &[1]], [0, 0]).unwrap();
    battle.assign_hit(1, 2, true).unwrap();
    assert_eq!(battle.sustain_reaction(), Some((1, 2)));
    assert!(!battle.round_needs_finish());
    assert!(battle.card_effect(1, "Direct Hit").is_err());
    battle.card_effect(0, "Direct Hit").unwrap();
    assert_eq!(battle.outcome(), Outcome::Winner(0));

    state.production.profiles.insert(
        (1, Kind::Carrier),
        ti4_core::production::Profile {
            direct_hit_immune: true,
            ..Default::default()
        },
    );
    let mut immune = Battle::space(&state, h, 0).unwrap().unwrap();
    immune.decline_retreat(1).unwrap();
    immune.decline_retreat(0).unwrap();
    immune.roll([&[10], &[1]], [0, 0]).unwrap();
    immune.assign_hit(1, 2, true).unwrap();
    assert_eq!(immune.sustain_reaction(), Some((1, 2)));
    assert!(immune.clone().card_effect(0, "Direct Hit").is_err());
    assert!(immune.card_effect(0, "Direct Hit").is_err());
}
