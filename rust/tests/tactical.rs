use std::collections::BTreeMap;
use ti4_core::{
    board::Board,
    hex::Hex,
    tactical::{Abilities, Kind, Location, TacticalState, Terrain, Unit},
};

fn hex(q: i32) -> Hex {
    Hex { q, r: 0 }
}
fn board() -> Board {
    Board::from_json(
        r#"{"tiles":[{"q":0,"r":0,"id":"01"},{"q":1,"r":0,"id":"02"},{"q":2,"r":0,"id":"03"}]}"#,
    )
    .unwrap()
}

#[test]
fn nexus_sovereignty_only_suppresses_alpha_and_beta_during_movement() {
    let board = Board::from_json(
        r#"{"tiles":[{"q":0,"r":0,"id":"82"},{"q":3,"r":0,"id":"26"},{"q":6,"r":0,"id":"38"}]}"#,
    )
    .unwrap();
    let mut state = TacticalState::new(BTreeMap::new());
    state
        .units
        .insert(1, unit(1, Kind::Cruiser, Location::Space(hex(0))));
    for (h, holes) in [
        (hex(0), vec!["ALPHA", "BETA", "GAMMA"]),
        (hex(3), vec!["ALPHA"]),
        (hex(6), vec!["GAMMA"]),
    ] {
        state.terrain.insert(
            h,
            Terrain {
                wormholes: holes.into_iter().map(String::from).collect(),
                ..Terrain::default()
            },
        );
    }
    assert!(state
        .route(&board, 1, hex(3), &Abilities::default(), false)
        .is_some());
    state.nexus_sovereignty = true;
    assert!(state
        .route(&board, 1, hex(3), &Abilities::default(), false)
        .is_none());
    state.technology.factions.insert(0, "creuss".into());
    assert!(state
        .route(&board, 1, hex(3), &Abilities::default(), false)
        .is_some());
    state.technology.factions.remove(&0);
    assert!(state
        .route(&board, 1, hex(6), &Abilities::default(), false)
        .is_some());
    state.nexus_sovereignty = false;
    assert!(state
        .route(&board, 1, hex(3), &Abilities::default(), false)
        .is_some());
}
fn unit(id: u64, kind: Kind, location: Location) -> Unit {
    Unit {
        id,
        owner: 0,
        kind,
        location,
        move_value: 2,
        capacity: 2,
        capacity_used: 1,
        damaged: false,
        combat_hits_on: 7,
        combat_dice: 1,
        sustain: false,
    }
}

#[test]
fn activation_moves_cargo_and_cancel_restores_state() {
    let board = board();
    let mut state = TacticalState::new(BTreeMap::from([(0, 3)]));
    state
        .units
        .insert(1, unit(1, Kind::Carrier, Location::Space(hex(0))));
    state.units.insert(
        2,
        unit(
            2,
            Kind::Infantry,
            Location::Planet {
                system: hex(0),
                planet: "jord".into(),
            },
        ),
    );
    let mut activation = state.activate(&board, 0, hex(2)).unwrap();
    assert!(state.activate(&board, 0, hex(1)).is_err());
    assert_eq!(
        state
            .move_ship(
                &board,
                &mut activation,
                1,
                &[2],
                &Abilities::default(),
                false
            )
            .unwrap(),
        vec![hex(0), hex(1), hex(2)]
    );
    assert_eq!(state.units[&2].location, Location::Cargo { carrier: 1 });
    activation.cancel(&mut state);
    assert_eq!(state.units[&1].location, Location::Space(hex(0)));
    assert_eq!(state.reserves[&0], 3);
    assert!(state.tokens.is_empty());
}

#[test]
fn blocked_route_and_invalid_cargo_do_not_move_ship() {
    let board = board();
    let mut state = TacticalState::new(BTreeMap::from([(0, 1)]));
    state
        .units
        .insert(1, unit(1, Kind::Carrier, Location::Space(hex(0))));
    state.terrain.insert(
        hex(1),
        Terrain {
            asteroid: true,
            ..Default::default()
        },
    );
    assert!(state
        .route(&board, 1, hex(2), &Abilities::default(), false)
        .is_none());
    let abilities = Abilities {
        antimass: true,
        ..Default::default()
    };
    let mut activation = state.activate(&board, 0, hex(2)).unwrap();
    assert!(state
        .move_ship(&board, &mut activation, 1, &[99], &abilities, false)
        .is_err());
    assert_eq!(state.units[&1].location, Location::Space(hex(0)));
    assert!(state
        .move_ship(&board, &mut activation, 1, &[], &abilities, false)
        .is_ok());
    activation.finish(&mut state);
}

#[test]
fn travel_ban_blocks_only_wormhole_movement() {
    let board = board();
    let mut state = TacticalState::new(BTreeMap::new());
    let mut ship = unit(1, Kind::Carrier, Location::Space(hex(0)));
    ship.move_value = 1;
    state.units.insert(1, ship);
    for h in [hex(0), hex(2)] {
        state.terrain.insert(
            h,
            Terrain {
                wormholes: ["ALPHA".into()].into(),
                ..Default::default()
            },
        );
    }
    assert_eq!(
        state
            .route(&board, 1, hex(2), &Abilities::default(), false)
            .unwrap(),
        vec![hex(0), hex(2)]
    );
    state.enforced_travel_ban = true;
    assert!(state
        .route(&board, 1, hex(2), &Abilities::default(), false)
        .is_none());
    assert!(state
        .route(&board, 1, hex(1), &Abilities::default(), false)
        .is_some());
    for h in [hex(0), hex(2)] {
        state.terrain.get_mut(&h).unwrap().wormholes = ["DELTA".into()].into();
    }
    assert!(state
        .route(&board, 1, hex(2), &Abilities::default(), false)
        .is_some());
}

#[test]
fn wormhole_reconstruction_connects_alpha_and_beta_even_with_travel_ban() {
    let board = board();
    let mut state = TacticalState::new(BTreeMap::new());
    let mut ship = unit(1, Kind::Carrier, Location::Space(hex(0)));
    ship.move_value = 1;
    state.units.insert(1, ship);
    for (h, hole) in [(hex(0), "ALPHA"), (hex(2), "BETA")] {
        state.terrain.insert(
            h,
            Terrain {
                wormholes: [hole.into()].into(),
                ..Default::default()
            },
        );
    }
    let abilities = Abilities::default();
    assert!(state.route(&board, 1, hex(2), &abilities, false).is_none());
    state.wormhole_reconstruction = true;
    assert_eq!(
        state.route(&board, 1, hex(2), &abilities, false).unwrap(),
        vec![hex(0), hex(2)]
    );
    state.enforced_travel_ban = true;
    assert!(state.route(&board, 1, hex(2), &abilities, false).is_some());
    state.wormhole_reconstruction = false;
    assert!(state.route(&board, 1, hex(2), &abilities, false).is_none());
}

#[test]
fn faction_movement_distinguishes_wormholes_nebulae_and_supernovas() {
    let board = board();
    let mut state = TacticalState::new(BTreeMap::new());
    let mut ship = unit(1, Kind::Carrier, Location::Space(hex(0)));
    ship.move_value = 1;
    state.units.insert(1, ship);
    for (h, hole) in [(hex(0), "ALPHA"), (hex(2), "BETA")] {
        state.terrain.insert(
            h,
            Terrain {
                wormholes: [hole.into()].into(),
                ..Default::default()
            },
        );
    }
    state.enforced_travel_ban = true;
    state.technology.factions.insert(0, "ghost".into());
    let ghost = state.technology.movement(0);
    assert_eq!(
        state.route(&board, 1, hex(2), &ghost, false),
        Some(vec![hex(0), hex(2)])
    );
    state.terrain.remove(&hex(0));
    state.terrain.remove(&hex(2));
    state.terrain.insert(
        hex(1),
        Terrain {
            supernova: true,
            ..Default::default()
        },
    );
    state.units.get_mut(&1).unwrap().move_value = 2;
    state.technology.factions.insert(0, "muaat".into());
    let muaat = state.technology.movement(0);
    assert!(state.route(&board, 1, hex(2), &muaat, false).is_some());
    assert!(state.route(&board, 1, hex(1), &muaat, false).is_none());
    state.technology.factions.insert(0, "nekro".into());
    state
        .technology
        .owned
        .entry(0)
        .or_default()
        .insert("mr".into());
    let magmus = state.technology.movement(0);
    assert!(state.route(&board, 1, hex(1), &magmus, false).is_some());
    assert!(state.route(&board, 1, hex(2), &magmus, false).is_none());
    state.terrain.insert(
        hex(1),
        Terrain {
            nebula: true,
            ..Default::default()
        },
    );
    state.technology.factions.insert(0, "empyrean".into());
    assert!(state
        .route(&board, 1, hex(2), &state.technology.movement(0), false)
        .is_some());
    assert!(state
        .route(&board, 1, hex(2), &Abilities::default(), false)
        .is_none());
}

#[test]
fn l1z1x_assimilates_enemy_structures_when_claiming_a_planet() {
    let board = board();
    let mut state = TacticalState::new(BTreeMap::from([(0, 2)]));
    state.technology.factions.insert(0, "l1z1x".into());
    let planet = (hex(1), "planet".to_owned());
    state.planets.insert(hex(1), [planet.1.clone()].into());
    state.planet_owners.insert(planet.clone(), 1);
    let location = Location::Planet {
        system: hex(1),
        planet: planet.1.clone(),
    };
    state
        .units
        .insert(1, unit(1, Kind::Infantry, location.clone()));
    for (id, kind) in [(2, Kind::Pds), (3, Kind::SpaceDock)] {
        let mut structure = unit(id, kind, location.clone());
        structure.owner = 1;
        state.units.insert(id, structure);
        state
            .production
            .profiles
            .insert((0, kind), Default::default());
    }
    let activation = state.activate(&board, 0, hex(1)).unwrap();
    state.claim(&activation, &planet.1).unwrap();
    assert_eq!(state.planet_owners[&planet], 0);
    for kind in [Kind::Pds, Kind::SpaceDock] {
        assert_eq!(
            state
                .units
                .values()
                .filter(|u| u.owner == 0 && u.kind == kind && u.location == location)
                .count(),
            1
        );
        assert!(!state.units.values().any(|u| u.owner == 1 && u.kind == kind));
    }
    activation.cancel(&mut state);
    assert_eq!(state.planet_owners[&planet], 1);
    assert_eq!(state.units[&2].owner, 1);
}

#[test]
fn shared_research_allows_movement_through_nebulae() {
    let board = board();
    let mut state = TacticalState::new(BTreeMap::new());
    state
        .units
        .insert(1, unit(1, Kind::Carrier, Location::Space(hex(0))));
    state.terrain.insert(
        hex(1),
        Terrain {
            nebula: true,
            ..Default::default()
        },
    );
    assert!(state
        .route(&board, 1, hex(2), &Abilities::default(), false)
        .is_none());
    state.shared_research = true;
    assert_eq!(
        state
            .route(&board, 1, hex(2), &Abilities::default(), false)
            .unwrap(),
        vec![hex(0), hex(1), hex(2)]
    );
    state.units.get_mut(&1).unwrap().location = Location::Space(hex(1));
    state.units.get_mut(&1).unwrap().move_value = 1;
    assert!(state
        .route(&board, 1, hex(2), &Abilities::default(), false)
        .is_some());
}

#[test]
fn pickup_along_route_respects_command_tokens() {
    let board = board();
    let mut state = TacticalState::new(BTreeMap::from([(0, 2)]));
    state
        .units
        .insert(1, unit(1, Kind::Carrier, Location::Space(hex(0))));
    state
        .units
        .insert(2, unit(2, Kind::Fighter, Location::Space(hex(1))));
    state.tokens.entry(hex(1)).or_default().insert(0);
    let mut activation = state.activate(&board, 0, hex(2)).unwrap();
    assert!(state
        .move_ship(
            &board,
            &mut activation,
            1,
            &[2],
            &Abilities::default(),
            false
        )
        .is_err());
    state.tokens.remove(&hex(1));
    assert!(state
        .move_ship(
            &board,
            &mut activation,
            1,
            &[2],
            &Abilities::default(),
            false
        )
        .is_ok());
}

#[test]
fn landing_claims_only_after_defenders_are_removed() {
    let board = board();
    let mut state = TacticalState::new(BTreeMap::from([(0, 1)]));
    state
        .planets
        .entry(hex(2))
        .or_default()
        .insert("planet".into());
    state
        .units
        .insert(1, unit(1, Kind::Carrier, Location::Space(hex(0))));
    state.units.insert(
        2,
        unit(
            2,
            Kind::Infantry,
            Location::Planet {
                system: hex(0),
                planet: "home".into(),
            },
        ),
    );
    let mut defender = unit(
        3,
        Kind::Infantry,
        Location::Planet {
            system: hex(2),
            planet: "planet".into(),
        },
    );
    defender.owner = 1;
    state.units.insert(3, defender);
    let mut activation = state.activate(&board, 0, hex(2)).unwrap();
    state
        .move_ship(
            &board,
            &mut activation,
            1,
            &[2],
            &Abilities::default(),
            false,
        )
        .unwrap();
    assert!(state.land(&activation, "missing", &[2]).is_err());
    state.land(&activation, "planet", &[2]).unwrap();
    assert!(state.claim(&activation, "planet").is_err());
    state.units.remove(&3);
    state.claim(&activation, "planet").unwrap();
    assert_eq!(state.planet_owners[&(hex(2), "planet".into())], 0);
    activation.cancel(&mut state);
    assert!(state.planet_owners.is_empty());
}
