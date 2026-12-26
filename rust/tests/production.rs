use std::collections::{BTreeMap, BTreeSet};
use ti4_core::{
    board::Board,
    hex::Hex,
    production::{Order, Production, Profile},
    tactical::{Kind, Location, TacticalState, Unit},
};

fn setup() -> (Board, TacticalState, Hex) {
    let board = Board::from_json(r#"{"tiles":[{"q":0,"r":0,"id":"01"}]}"#).unwrap();
    let h = Hex { q: 0, r: 0 };
    let mut state = TacticalState::new(BTreeMap::from([(0, 3)]));
    state.planets.insert(h, BTreeSet::from(["jord".into()]));
    state.planet_owners.insert((h, "jord".into()), 0);
    state.production.resources.insert((h, "jord".into()), 2);
    state.production.fleet_supply.insert(0, 3);
    let profile = Profile {
        cost_halves: 8,
        move_value: 0,
        capacity: 0,
        capacity_used: 1,
        combat_hits_on: 0,
        combat_dice: 0,
        sustain: false,
        production: Some(Production::PlanetPlus(2)),
        ..Profile::default()
    };
    state
        .production
        .profiles
        .insert((0, Kind::SpaceDock), profile.clone());
    state.production.profiles.insert(
        (0, Kind::Infantry),
        Profile {
            cost_halves: 1,
            production: None,
            ..profile
        },
    );
    state.units.insert(
        1,
        Unit {
            id: 1,
            owner: 0,
            kind: Kind::SpaceDock,
            location: Location::Planet {
                system: h,
                planet: "jord".into(),
            },
            move_value: 0,
            capacity: 0,
            capacity_used: 1,
            combat_hits_on: 0,
            combat_dice: 0,
            sustain: false,
            damaged: false,
        },
    );
    (board, state, h)
}

#[test]
fn mirror_computing_doubles_trade_goods_for_production() {
    let (board, mut state, h) = setup();
    let _activation = state.activate(&board, 0, h).unwrap();
    state.production.trade_goods.insert(0, 1);
    let order = Order {
        units: [(Kind::Infantry, 4)].into(),
        planet: Some("jord".into()),
        trade_goods: 1,
        ..Default::default()
    };
    assert!(state.quote_production(0, h, &order).is_err());
    state
        .technology
        .owned
        .entry(0)
        .or_default()
        .insert("mc".into());
    let quote = state.quote_production(0, h, &order).unwrap();
    assert_eq!((quote.cost, quote.payment), (2, 2));
    state.produce(0, h, &order).unwrap();
    assert_eq!(state.production.trade_goods[&0], 0);
}

#[test]
fn production_pays_once_and_cancel_restores_cards_and_units() {
    let (board, mut state, h) = setup();
    let activation = state.activate(&board, 0, h).unwrap();
    let order = Order {
        xander: 0,
        hacan_hero: false,
        ground_placements: Vec::new(),
        units: BTreeMap::from([(Kind::Infantry, 4)]),
        planet: Some("jord".into()),
        pay_planets: BTreeSet::from(["jord".into()]),
        trade_goods: 0,
    };
    let quote = state.quote_production(0, h, &order).unwrap();
    assert_eq!((quote.capacity, quote.cost, quote.payment), (4, 2, 2));
    assert_eq!(state.produce(0, h, &order).unwrap().len(), 4);
    assert!(state.production.exhausted.contains(&(0, "jord".into())));
    activation.cancel(&mut state);
    assert_eq!(state.units.len(), 1);
    assert!(state.production.exhausted.is_empty());
}

#[test]
fn invalid_order_does_not_spend_resources() {
    let (board, mut state, h) = setup();
    let _activation = state.activate(&board, 0, h).unwrap();
    let order = Order {
        xander: 0,
        hacan_hero: false,
        ground_placements: Vec::new(),
        units: BTreeMap::from([(Kind::Infantry, 5)]),
        planet: Some("jord".into()),
        pay_planets: BTreeSet::from(["jord".into()]),
        trade_goods: 0,
    };
    assert!(state.produce(0, h, &order).is_err());
    assert_eq!(state.units.len(), 1);
    assert!(state.production.exhausted.is_empty());
}

#[test]
fn magmus_reactor_produces_in_a_supernova_with_friendly_units() {
    let (board, mut state, h) = setup();
    state.units.get_mut(&1).unwrap().kind = Kind::Carrier;
    state.units.get_mut(&1).unwrap().location = Location::Space(h);
    state.terrain.insert(
        h,
        ti4_core::tactical::Terrain {
            supernova: true,
            ..Default::default()
        },
    );
    state.production.profiles.insert(
        (0, Kind::Fighter),
        Profile {
            cost_halves: 1,
            ..Default::default()
        },
    );
    state.production.trade_goods.insert(0, 2);
    assert_eq!(state.production_capacity(0, h), 0);
    state
        .technology
        .owned
        .entry(0)
        .or_default()
        .insert("mr".into());
    assert_eq!(state.production_capacity(0, h), 5);
    let _activation = state.activate(&board, 0, h).unwrap();
    let order = Order {
        xander: 0,
        hacan_hero: false,
        ground_placements: Vec::new(),
        units: [(Kind::Fighter, 4)].into(),
        trade_goods: 2,
        ..Default::default()
    };
    assert_eq!(state.produce(0, h, &order).unwrap().len(), 4);
}

#[test]
fn paired_costs_round_each_unit_type_and_conscription_changes_the_rate() {
    let (board, mut state, h) = setup();
    let mut fighter = state.production.profiles[&(0, Kind::Infantry)].clone();
    fighter.capacity_used = 0;
    state
        .production
        .profiles
        .insert((0, Kind::Fighter), fighter);
    let _activation = state.activate(&board, 0, h).unwrap();
    let order = Order {
        xander: 0,
        hacan_hero: false,
        ground_placements: Vec::new(),
        units: BTreeMap::from([(Kind::Infantry, 1), (Kind::Fighter, 1)]),
        planet: Some("jord".into()),
        pay_planets: ["jord".into()].into(),
        trade_goods: 0,
    };
    assert_eq!(state.quote_production(0, h, &order).unwrap().cost, 2);
    let order = Order {
        xander: 0,
        hacan_hero: false,
        ground_placements: Vec::new(),
        units: BTreeMap::from([(Kind::Infantry, 2)]),
        ..order
    };
    assert_eq!(state.quote_production(0, h, &order).unwrap().cost, 1);
    state.regulated_conscription = true;
    assert_eq!(state.quote_production(0, h, &order).unwrap().cost, 2);
}

#[test]
fn arborec_infantry_requires_ground_production() {
    let (board, mut state, h) = setup();
    state.technology.factions.insert(0, "arborec".into());
    let _activation = state.activate(&board, 0, h).unwrap();
    let order = Order {
        xander: 0,
        hacan_hero: false,
        ground_placements: Vec::new(),
        units: BTreeMap::from([(Kind::Infantry, 1)]),
        planet: Some("jord".into()),
        pay_planets: ["jord".into()].into(),
        trade_goods: 0,
    };
    assert!(state.quote_production(0, h, &order).is_err());
    state
        .production
        .profiles
        .get_mut(&(0, Kind::Infantry))
        .unwrap()
        .production = Some(Production::Fixed(1));
    let mut letani = state.units[&1].clone();
    letani.id = 2;
    letani.kind = Kind::Infantry;
    state.units.insert(2, letani);
    assert!(state.quote_production(0, h, &order).is_ok());
    let too_many = Order {
        xander: 0,
        hacan_hero: false,
        ground_placements: Vec::new(),
        units: BTreeMap::from([(Kind::Infantry, 2)]),
        ..order
    };
    assert!(state.quote_production(0, h, &too_many).is_err());
}

#[test]
fn armada_and_fleet_reinforcements_respect_system_limits() {
    let (_, mut state, h) = setup();
    state.production.fleet_supply.insert(0, 0);
    state.technology.factions.insert(0, "letnev".into());
    assert_eq!(state.fleet_limit(0), 2);
    let template = state.units[&1].clone();
    for id in 2..=4 {
        let mut ship = template.clone();
        ship.id = id;
        ship.kind = Kind::Cruiser;
        ship.location = Location::Space(h);
        state.units.insert(id, ship);
    }
    let (seat, system, ships) = state.fleet_violation().unwrap();
    assert_eq!((seat, system, ships.len()), (0, h, 3));
    assert!(state.return_fleet_ship(0, h, 1).is_err());
    state.return_fleet_ship(0, h, 3).unwrap();
    assert!(state.fleet_violation().is_none());
    state.technology.factions.insert(0, "sol".into());
    assert_eq!(state.fleet_limit(0), 0);
    assert!(state.fleet_violation().is_some());
}
