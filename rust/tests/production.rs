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
fn production_pays_once_and_cancel_restores_cards_and_units() {
    let (board, mut state, h) = setup();
    let activation = state.activate(&board, 0, h).unwrap();
    let order = Order {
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
        units: BTreeMap::from([(Kind::Infantry, 5)]),
        planet: Some("jord".into()),
        pay_planets: BTreeSet::from(["jord".into()]),
        trade_goods: 0,
    };
    assert!(state.produce(0, h, &order).is_err());
    assert_eq!(state.units.len(), 1);
    assert!(state.production.exhausted.is_empty());
}
