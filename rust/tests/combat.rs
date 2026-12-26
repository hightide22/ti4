use std::collections::{BTreeMap, BTreeSet};
use ti4_core::combat::{Battle, Combatant, Outcome};

#[test]
fn barrage_scramble_keeps_casualties_pending_until_the_reroll() {
    use ti4_core::{
        hex::Hex,
        production::{Ability, Profile},
        tactical::{Kind, Location, TacticalState, Unit},
    };
    let h = Hex { q: 0, r: 0 };
    let mut state = TacticalState::new(BTreeMap::new());
    for (id, owner, kind) in [(1, 0, Kind::Destroyer), (2, 1, Kind::Fighter)] {
        state.units.insert(
            id,
            Unit {
                id,
                owner,
                kind,
                location: Location::Space(h),
                move_value: 1,
                capacity: 0,
                capacity_used: 1,
                damaged: false,
                combat_hits_on: 8,
                combat_dice: 1,
                sustain: false,
            },
        );
    }
    state.production.profiles.insert(
        (0, Kind::Destroyer),
        Profile {
            barrage: Some(Ability {
                hits_on: 9,
                dice: 2,
            }),
            ..Profile::default()
        },
    );
    let mut battle = Battle::space(&state, h, 0).unwrap().unwrap();
    battle.hold_barrage_scramble([&[10, 10], &[]]).unwrap();
    assert!(battle.side(1).unwrap().contains_key(&2));
    assert!(battle.roll_barrage([&[1, 1], &[]]).is_err());
    assert!(battle.close_barrage_scramble(Some((0, &[1]))).is_err());
    assert_eq!(
        battle.close_barrage_scramble(Some((0, &[1, 1]))).unwrap(),
        [0, 0]
    );
    assert!(battle.side(1).unwrap().contains_key(&2));
    assert!(!battle.has_barrage_scramble());
}

#[test]
fn rout_requires_the_attacker_to_announce_a_legal_retreat() {
    use ti4_core::{
        board::Board,
        hex::Hex,
        tactical::{Kind, Location, TacticalState, Unit},
    };
    let board =
        Board::from_json(r#"{"tiles":[{"q":0,"r":0,"id":"01"},{"q":1,"r":0,"id":"02"}]}"#).unwrap();
    let origin = Hex { q: 0, r: 0 };
    let destination = Hex { q: 1, r: 0 };
    let mut state = TacticalState::new(BTreeMap::new());
    for (id, owner) in [(1, 0), (2, 1)] {
        state.units.insert(
            id,
            Unit {
                id,
                owner,
                kind: Kind::Cruiser,
                location: Location::Space(origin),
                move_value: 1,
                capacity: 0,
                capacity_used: 1,
                combat_hits_on: 7,
                combat_dice: 1,
                sustain: false,
                damaged: false,
            },
        );
    }
    let mut no_destination = Battle::space(&state, origin, 0).unwrap().unwrap();
    assert!(!no_destination.play_rout(&state, &board, 1).unwrap());
    assert_eq!(no_destination.retreat_stage(), Some(1));
    state.planet_owners.insert((destination, "home".into()), 0);
    let mut battle = Battle::space(&state, origin, 0).unwrap().unwrap();
    assert!(battle.play_rout(&state, &board, 0).is_err());
    assert!(battle.play_rout(&state, &board, 1).unwrap());
    assert!(battle.retreat_is_forced());
    assert_eq!(battle.retreat_stage(), Some(0));
    assert!(battle.decline_retreat(0).is_err());
    assert!(battle.announce_retreat(&state, &board, 0, origin).is_err());
    battle
        .announce_retreat(&state, &board, 0, destination)
        .unwrap();
    assert_eq!(battle.announced_retreat(), Some((0, destination)));
    assert!(!battle.retreat_is_forced());
}

#[test]
fn valkyrie_adds_a_hit_after_ground_rolls_and_rerolls() {
    use ti4_core::{
        hex::Hex,
        tactical::{Kind, Location, TacticalState, Unit},
    };
    let h = Hex { q: 0, r: 0 };
    let mut state = TacticalState::new(BTreeMap::new());
    state
        .technology
        .owned
        .insert(0, ["vpw".into(), "x89c4".into()].into());
    for (id, owner) in [(1, 0), (2, 0), (3, 1), (4, 1), (5, 1)] {
        state.units.insert(
            id,
            Unit {
                id,
                owner,
                kind: Kind::Infantry,
                location: Location::Planet {
                    system: h,
                    planet: "a".into(),
                },
                move_value: 0,
                capacity: 0,
                capacity_used: 1,
                damaged: false,
                combat_hits_on: 8,
                combat_dice: 1,
                sustain: false,
            },
        );
    }
    let mut battle = Battle::ground(&state, h, "a", 0).unwrap().unwrap();
    battle.roll([&[10, 1], &[10, 1, 1]], [0, 0]).unwrap();
    assert_eq!(battle.pending(1), Some(3));
    battle.reroll_fire_team(1, &[0].into(), &[1]).unwrap();
    assert_eq!(battle.pending(1), Some(2));
    assert_eq!(battle.pending(0), Some(0));
}

#[test]
fn assault_cannon_resolves_in_order_and_rechecks_fleet_size() {
    use ti4_core::{
        hex::Hex,
        tactical::{Kind, Location, TacticalState, Unit},
    };
    let h = Hex { q: 0, r: 0 };
    let mut state = TacticalState::new(BTreeMap::new());
    for seat in 0..2 {
        state.technology.owned.insert(seat, ["asc".into()].into());
        for (offset, kind) in [
            Kind::Cruiser,
            Kind::Dreadnought,
            Kind::Carrier,
            Kind::Fighter,
        ]
        .into_iter()
        .enumerate()
        {
            let id = (seat * 10 + offset + 1) as u64;
            state.units.insert(
                id,
                Unit {
                    id,
                    owner: seat,
                    kind,
                    location: Location::Space(h),
                    move_value: 1,
                    capacity: 0,
                    capacity_used: 0,
                    damaged: false,
                    combat_hits_on: 8,
                    combat_dice: 1,
                    sustain: kind == Kind::Dreadnought,
                },
            );
        }
    }
    let mut battle = Battle::space(&state, h, 0).unwrap().unwrap();
    assert_eq!(battle.assault_side(), Some(0));
    assert!(!battle.assault_targets().contains(&14));
    assert!(battle.roll([&[1; 4], &[1; 4]], [0, 0]).is_err());
    assert!(battle.resolve_assault(14).is_err());
    battle.resolve_assault(12).unwrap();
    assert!(battle.side(1).unwrap().get(&12).is_none());
    assert_eq!(battle.assault_side(), None);
    assert!(battle.retreat_stage().is_some());
    assert!(battle.take_destroyed_sides().contains(&1));

    state.units.remove(&14);
    state.units.remove(&13);
    let mut battle = Battle::space(&state, h, 0).unwrap().unwrap();
    battle.resolve_assault(12).unwrap();
    assert_eq!(battle.assault_side(), None);
}

#[test]
fn assault_cannon_allows_active_mentak_to_ambush_before_defender_acts() {
    use ti4_core::{
        hex::Hex,
        tactical::{Kind, Location, TacticalState, Unit},
    };
    let h = Hex { q: 0, r: 0 };
    let mut state = TacticalState::new(BTreeMap::new());
    state.technology.factions.insert(0, "mentak".into());
    state.technology.owned.insert(1, ["asc".into()].into());
    for seat in 0..2 {
        for offset in 0..3 {
            let id = (seat * 10 + offset + 1) as u64;
            state.units.insert(
                id,
                Unit {
                    id,
                    owner: seat,
                    kind: Kind::Cruiser,
                    location: Location::Space(h),
                    move_value: 1,
                    capacity: 0,
                    capacity_used: 0,
                    damaged: false,
                    combat_hits_on: 7,
                    combat_dice: 1,
                    sustain: false,
                },
            );
        }
    }
    let mut battle = Battle::space(&state, h, 0).unwrap().unwrap();
    assert_eq!(battle.ambush_side(), Some(0));
    assert_eq!(battle.assault_side(), None);
    battle.roll_ambush(&[1], &[10]).unwrap();
    battle.assign_hit(1, 11, false).unwrap();
    assert_eq!(battle.assault_side(), None);
}

#[test]
fn x89_omega_omega_doubles_ground_combat_hits() {
    use ti4_core::{
        hex::Hex,
        tactical::{Kind, Location, TacticalState, Unit},
    };
    let h = Hex { q: 0, r: 0 };
    let mut state = TacticalState::new(BTreeMap::new());
    state
        .technology
        .owned
        .entry(0)
        .or_default()
        .insert("x89c4".into());
    for (id, owner) in [(1, 0), (2, 1), (3, 1)] {
        state.units.insert(
            id,
            Unit {
                id,
                owner,
                kind: Kind::Infantry,
                location: Location::Planet {
                    system: h,
                    planet: "a".into(),
                },
                move_value: 0,
                capacity: 0,
                capacity_used: 1,
                damaged: false,
                combat_hits_on: 8,
                combat_dice: 1,
                sustain: false,
            },
        );
    }
    let mut battle = Battle::ground(&state, h, "a", 0).unwrap().unwrap();
    battle.roll([&[10], &[1, 1]], [0, 0]).unwrap();
    assert_eq!(battle.pending(1), Some(2));
}

#[test]
fn harrow_can_bombard_after_the_last_attacking_ground_force_is_destroyed() {
    use ti4_core::{
        hex::Hex,
        production::{Ability, Profile},
        tactical::{Kind, Location, TacticalState, Unit},
    };
    let h = Hex { q: 0, r: 0 };
    let mut state = TacticalState::new(BTreeMap::new());
    state.technology.factions.insert(0, "l1z1x".into());
    state.technology.owned.insert(0, ["ps".into()].into());
    for (id, owner, kind, location) in [
        (
            1,
            0,
            Kind::Infantry,
            Location::Planet {
                system: h,
                planet: "test".into(),
            },
        ),
        (
            2,
            1,
            Kind::Infantry,
            Location::Planet {
                system: h,
                planet: "test".into(),
            },
        ),
        (3, 0, Kind::Dreadnought, Location::Space(h)),
    ] {
        state.units.insert(
            id,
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
            ..Profile::default()
        },
    );
    let mut omega_state = state.clone();
    omega_state
        .technology
        .owned
        .entry(0)
        .or_default()
        .insert("x89c4".into());
    omega_state.planet_owners.insert((h, "test".into()), 1);
    let mut omega = Battle::ground(&omega_state, h, "test", 0).unwrap().unwrap();
    omega.roll([&[1], &[10]], [0, 0]).unwrap();
    omega.assign_hit(0, 1, false).unwrap();
    assert_eq!(
        omega.roll_harrow(&mut omega_state, &[3], &[10, 1]).unwrap(),
        2
    );
    assert!(omega_state
        .production
        .exhausted
        .contains(&(1, "test".into())));
    let mut b = Battle::ground(&state, h, "test", 0).unwrap().unwrap();
    b.roll([&[1], &[10]], [0, 0]).unwrap();
    b.assign_hit(0, 1, false).unwrap();
    assert!(b.harrow_ready());
    assert_eq!(b.outcome(), Outcome::Ongoing);
    assert!(b.roll([&[], &[10]], [0, 0]).is_err());
    assert_eq!(b.harrow_dice(&[3]), 2);
    assert!(b.roll_harrow(&mut state, &[3], &[10]).is_err());
    b.roll_harrow(&mut state, &[3], &[10, 1]).unwrap();
    b.assign_hit(1, 2, false).unwrap();
    assert_eq!(b.outcome(), Outcome::MutualDestruction);
    b.apply(&mut state).unwrap();
    assert!(state.units.contains_key(&3));
    assert!(!state.units.contains_key(&1) && !state.units.contains_key(&2));
}

#[test]
fn ambush_resolves_before_barrage_and_destroyed_ships_do_not_barrage() {
    use ti4_core::{
        hex::Hex,
        production::{Ability, Profile},
        tactical::{Kind, Location, TacticalState, Unit},
    };
    let h = Hex { q: 0, r: 0 };
    let mut state = TacticalState::new(BTreeMap::new());
    state.technology.factions.insert(0, "mentak".into());
    for (id, owner, kind) in [
        (1, 0, Kind::Cruiser),
        (2, 0, Kind::Destroyer),
        (3, 0, Kind::Cruiser),
        (4, 1, Kind::Destroyer),
        (5, 1, Kind::Fighter),
    ] {
        state.units.insert(
            id,
            Unit {
                id,
                owner,
                kind,
                location: Location::Space(h),
                move_value: 1,
                capacity: 0,
                capacity_used: 1,
                damaged: false,
                combat_hits_on: 8,
                combat_dice: 1,
                sustain: false,
            },
        );
    }
    state.production.profiles.insert(
        (1, Kind::Destroyer),
        Profile {
            barrage: Some(Ability {
                hits_on: 9,
                dice: 2,
            }),
            ..Profile::default()
        },
    );
    let mut b = Battle::space(&state, h, 0).unwrap().unwrap();
    assert_eq!(b.ambush_side(), Some(0));
    assert!(!b.barrage_pending());
    assert!(b.roll_ambush(&[1, 1], &[10, 10]).is_err());
    assert!(b.roll_ambush(&[1, 2, 3], &[10, 10, 10]).is_err());
    assert_eq!(b.roll_ambush(&[1, 2], &[10, 1]).unwrap(), 1);
    assert_eq!(b.pending(1), Some(1));
    assert!(!b.barrage_pending());
    b.assign_hit(1, 4, false).unwrap();
    assert!(!b.barrage_pending());
    assert_eq!(b.retreat_stage(), Some(1));
}

#[test]
fn prophecy_bonus_applies_to_fighters_in_every_combat_round() {
    use ti4_core::{
        hex::Hex,
        tactical::{Kind, Location, TacticalState, Unit},
    };
    let h = Hex { q: 0, r: 0 };
    let mut state = TacticalState::new(BTreeMap::new());
    for (id, owner, kind) in [(1, 0, Kind::Fighter), (2, 1, Kind::Fighter)] {
        state.units.insert(
            id,
            Unit {
                id,
                owner,
                kind,
                location: Location::Space(h),
                move_value: 1,
                capacity: 0,
                capacity_used: 1,
                damaged: false,
                combat_hits_on: 9,
                combat_dice: 1,
                sustain: false,
            },
        );
    }
    state.prophecy_owner = Some(0);
    let mut battle = Battle::space(&state, h, 0).unwrap().unwrap();
    assert_eq!(battle.hit_threshold(0, 1), Some(8));
    assert_eq!(battle.hit_threshold(1, 2), Some(9));
    battle.decline_retreat(1).unwrap();
    battle.decline_retreat(0).unwrap();
    battle.roll([&[1], &[1]], [0, 0]).unwrap();
    assert_eq!(battle.hit_threshold(0, 1), Some(8));
}

#[test]
fn schematics_removes_war_sun_sustain_in_space_combat() {
    use ti4_core::{
        hex::Hex,
        tactical::{Kind, Location, TacticalState, Unit},
    };
    let h = Hex { q: 0, r: 0 };
    let mut state = TacticalState::new(BTreeMap::new());
    for (id, owner, kind) in [(1, 0, Kind::WarSun), (2, 1, Kind::Cruiser)] {
        state.units.insert(
            id,
            Unit {
                id,
                owner,
                kind,
                location: Location::Space(h),
                move_value: 1,
                capacity: 0,
                capacity_used: 1,
                damaged: false,
                combat_hits_on: 6,
                combat_dice: 1,
                sustain: kind == Kind::WarSun,
            },
        );
    }
    state.publicized_schematics = true;
    let mut battle = Battle::space(&state, h, 0).unwrap().unwrap();
    battle.decline_retreat(1).unwrap();
    battle.decline_retreat(0).unwrap();
    battle.roll([&[1], &[10]], [0, 0]).unwrap();
    assert!(battle.assign_hit(0, 1, true).is_err());
    battle.assign_hit(0, 1, false).unwrap();
    state.publicized_schematics = false;
    let mut battle = Battle::space(&state, h, 0).unwrap().unwrap();
    battle.decline_retreat(1).unwrap();
    battle.decline_retreat(0).unwrap();
    battle.roll([&[1], &[10]], [0, 0]).unwrap();
    battle.assign_hit(0, 1, true).unwrap();
}

#[test]
fn ground_mechs_modify_combat_until_destroyed_and_articles_disable_them() {
    use ti4_core::{
        hex::Hex,
        tactical::{Kind, Location, TacticalState, Unit},
    };
    let h = Hex { q: 0, r: 0 };
    let mut state = TacticalState::new(BTreeMap::new());
    state.technology.factions.insert(0, "jolnar".into());
    state.technology.factions.insert(1, "mentak".into());
    for (id, owner, kind) in [
        (1, 0, Kind::Infantry),
        (2, 0, Kind::Mech),
        (3, 1, Kind::Mech),
    ] {
        state.units.insert(
            id,
            Unit {
                id,
                owner,
                kind,
                location: Location::Planet {
                    system: h,
                    planet: "test".into(),
                },
                move_value: 0,
                capacity: 0,
                capacity_used: 1,
                damaged: false,
                combat_hits_on: 6,
                combat_dice: 1,
                sustain: kind == Kind::Mech,
            },
        );
    }
    let mut battle = Battle::ground(&state, h, "test", 0).unwrap().unwrap();
    assert_eq!(battle.hit_threshold(0, 1), Some(6));
    battle.roll([&[1, 1], &[10]], [0, 0]).unwrap();
    assert!(battle.assign_hit(0, 2, true).is_err());
    battle.assign_hit(0, 2, false).unwrap();
    assert_eq!(battle.hit_threshold(0, 1), Some(7));
    state.articles_of_war = true;
    let mut battle = Battle::ground(&state, h, "test", 0).unwrap().unwrap();
    assert_eq!(battle.hit_threshold(0, 1), Some(7));
    battle.roll([&[1, 1], &[10]], [0, 0]).unwrap();
    battle.assign_hit(0, 2, true).unwrap();
}

#[test]
fn simultaneous_hits_allow_sustain_then_destruction() {
    let unit = Combatant {
        hits_on: 5,
        dice: 1,
        sustain: true,
        damaged: false,
    };
    let mut battle = Battle::new([
        BTreeMap::from([(1, unit.clone())]),
        BTreeMap::from([(2, unit)]),
    ])
    .unwrap();
    battle.roll([&[10], &[10]], [0, 0]).unwrap();
    assert_eq!(battle.pending(0), Some(1));
    assert_eq!(battle.pending(1), Some(1));
    battle.assign_hit(0, 1, true).unwrap();
    battle.assign_hit(1, 2, true).unwrap();
    battle.roll([&[10], &[10]], [0, 0]).unwrap();
    assert!(battle.assign_hit(0, 1, true).is_err());
    battle.assign_hit(0, 1, false).unwrap();
    battle.assign_hit(1, 2, false).unwrap();
    assert_eq!(battle.outcome(), Outcome::MutualDestruction);
}

#[test]
fn invalid_roll_does_not_advance_battle() {
    let unit = Combatant {
        hits_on: 8,
        dice: 1,
        sustain: false,
        damaged: false,
    };
    let mut battle = Battle::new([
        BTreeMap::from([(1, unit.clone())]),
        BTreeMap::from([(2, unit)]),
    ])
    .unwrap();
    assert!(battle.roll([&[10], &[0]], [0, 0]).is_err());
    assert_eq!(battle.round(), 0);
    assert_eq!(battle.pending(0), Some(0));
}

#[test]
fn fire_team_rerolls_selected_ground_dice_before_hits_are_assigned() {
    let unit = Combatant {
        hits_on: 8,
        dice: 2,
        sustain: false,
        damaged: false,
    };
    let mut battle = Battle::new([
        BTreeMap::from([(1, unit.clone())]),
        BTreeMap::from([(2, unit)]),
    ])
    .unwrap();
    battle.roll([&[6, 8], &[2, 3]], [1, 0]).unwrap();
    assert_eq!(battle.pending(1), Some(1));
    assert_eq!(battle.fire_team_dice(0).unwrap()[0].threshold, 7);
    let selected = BTreeSet::from([0, 1]);
    assert!(battle.reroll_fire_team(0, &selected, &[10, 0]).is_err());
    battle.reroll_fire_team(0, &selected, &[9, 1]).unwrap();
    assert_eq!(battle.pending(1), Some(1));
    assert!(battle.fire_team_dice(0).is_none());
    assert!(battle.fire_team_dice(1).is_some());
    battle.assign_hit(1, 2, false).unwrap();
    assert!(battle.fire_team_dice(1).is_none());
}
