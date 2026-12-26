mod common;
use std::path::PathBuf;
use ti4_core::{
    board::Board,
    catalog::{load_players, load_tactical},
    game::{Card, Decks, Game},
    hex::Hex,
    tactical::{Abilities, Kind, Location},
};

fn card(alias: &str, name: &str) -> Card {
    Card {
        alias: alias.into(),
        name: name.into(),
        text: String::new(),
        points: 0,
        phase: String::new(),
        source: "base".into(),
    }
}

#[test]
fn plagiarize_requires_a_neighbor_and_pays_influence_without_prerequisites() {
    use std::collections::BTreeSet;
    use ti4_core::game::{Component, Payment};
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .to_path_buf();
    let resources = root.join("assets/source/asyncti4/src/main/resources");
    if !resources.exists() {
        return;
    }
    let map =
        Board::from_json(&std::fs::read_to_string(root.join("maps/three_player.json")).unwrap())
            .unwrap();
    let mut state = load_tactical(&map, &resources).unwrap();
    let mut game = Game::new(
        load_players(&map, &resources).unwrap(),
        0,
        Decks::load(&resources).unwrap(),
        42,
    )
    .unwrap();
    common::finish_starting_secrets(&mut game);
    for card in [1, 2, 3, 4, 5, 6] {
        game.pick(card).unwrap();
    }
    let board = Board::from_json(
        r#"{"tiles":[{"q":0,"r":0,"id":"01"},{"q":1,"r":0,"id":"02"},{"q":2,"r":0,"id":"03"}]}"#,
    )
    .unwrap();
    let h = |q| Hex { q, r: 0 };
    let mut ship = state
        .units
        .values()
        .find(|u| u.kind == Kind::Cruiser)
        .unwrap()
        .clone();
    ship.id = 1;
    ship.owner = 0;
    ship.location = Location::Space(h(0));
    let mut enemy = ship.clone();
    enemy.id = 2;
    enemy.owner = 1;
    enemy.location = Location::Space(h(2));
    state.units.clear();
    state.planet_owners.clear();
    state.terrain.clear();
    state.units.insert(1, ship);
    state.units.insert(2, enemy);
    state.technology.owned.entry(0).or_default().remove("gd");
    state
        .technology
        .owned
        .entry(1)
        .or_default()
        .insert("gd".into());
    state.production.trade_goods.insert(0, 5);
    game.players[0].actions = vec![card("plagiarize", "Plagiarize")];
    let choice = || Component::Plagiarize {
        card: "plagiarize".into(),
        technology: "gd".into(),
        payment: Payment {
            planets: BTreeSet::new(),
            goods: 5,
            xander: 0,
        },
    };
    assert!(game.component(&mut state, &board, choice()).is_err());
    state.units.get_mut(&2).unwrap().location = Location::Space(h(1));
    game.component(&mut state, &board, choice()).unwrap();
    assert!(state.technology.has(0, "gd"));
    assert_eq!(state.production.trade_goods[&0], 0);
    assert!(game.players[0].actions.is_empty());
}

#[test]
fn salvage_converts_the_defeated_players_commodities_to_trade_goods() {
    use ti4_core::combat::{Battle, Outcome};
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
    let mut state = load_tactical(&board, &resources).unwrap();
    let mut game = Game::new(
        load_players(&board, &resources).unwrap(),
        0,
        Decks::load(&resources).unwrap(),
        42,
    )
    .unwrap();
    let mut ship = state
        .units
        .values()
        .find(|u| u.kind == Kind::Cruiser)
        .unwrap()
        .clone();
    let h = Hex { q: 0, r: 0 };
    ship.id = 1;
    ship.owner = 0;
    ship.location = Location::Space(h);
    ship.combat_dice = 1;
    let mut enemy = ship.clone();
    enemy.id = 2;
    enemy.owner = 1;
    state.units.clear();
    state.units.insert(1, ship);
    state.units.insert(2, enemy);
    game.players[0].actions = vec![card("salvage", "Salvage")];
    game.players[1].commodities = 3;
    let goods = state.production.trade_goods.get(&0).copied().unwrap_or(0);
    let mut battle = Battle::space(&state, h, 0).unwrap().unwrap();
    assert!(game
        .combat_card(&mut state, &mut battle, 0, "salvage")
        .is_err());
    battle.decline_retreat(1).unwrap();
    battle.decline_retreat(0).unwrap();
    battle.roll([&[10], &[1]], [0, 0]).unwrap();
    battle.assign_hit(1, 2, false).unwrap();
    assert_eq!(battle.outcome(), Outcome::Winner(0));
    battle.finish_space_round(&mut state, &board).unwrap();
    game.combat_card(&mut state, &mut battle, 0, "salvage")
        .unwrap();
    assert_eq!(state.production.trade_goods[&0], goods + 3);
    assert_eq!(game.players[1].commodities, 0);
    assert!(game.players[0].actions.is_empty());
    assert!(battle.salvage_opponent(0).is_none());
    state.terrain.entry(h).or_default().gravity_rift = true;
    game.players[1].points = 5;
    game.players[0].secrets = ["btv", "sar"]
        .into_iter()
        .map(|alias| {
            let mut c = card(alias, alias);
            c.phase = "Action".into();
            c.points = 1;
            c
        })
        .collect();
    game.record_combat_secrets(&state, &board, &battle);
    let (owner, choices) = game.action_secret_window().unwrap();
    assert_eq!(owner, 0);
    assert_eq!(choices.len(), 2);
    game.score_action_secret(&mut state, &board, 0, "btv")
        .unwrap();
    assert!(game
        .score_action_secret(&mut state, &board, 0, "sar")
        .is_err());
}

#[test]
fn activation_cards_change_routes_and_close_after_movement() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .to_path_buf();
    let resources = root.join("assets/source/asyncti4/src/main/resources");
    if !resources.exists() {
        return;
    }
    let starting =
        Board::from_json(&std::fs::read_to_string(root.join("maps/three_player.json")).unwrap())
            .unwrap();
    let mut state = load_tactical(&starting, &resources).unwrap();
    let mut game = Game::new(
        load_players(&starting, &resources).unwrap(),
        0,
        Decks::load(&resources).unwrap(),
        42,
    )
    .unwrap();
    common::finish_starting_secrets(&mut game);
    for card in [1, 2, 3, 4, 5, 6] {
        game.pick(card).unwrap();
    }
    let board = Board::from_json(
        r#"{"tiles":[{"q":0,"r":0,"id":"01"},{"q":1,"r":0,"id":"02"},{"q":2,"r":0,"id":"03"}]}"#,
    )
    .unwrap();
    let h = |q| Hex { q, r: 0 };
    let mut ship = state
        .units
        .values()
        .find(|u| u.kind == Kind::Cruiser)
        .unwrap()
        .clone();
    ship.id = 1;
    ship.owner = 0;
    ship.location = Location::Space(h(0));
    ship.move_value = 1;
    let mut enemy = ship.clone();
    enemy.id = 2;
    enemy.owner = 1;
    enemy.location = Location::Space(h(1));
    state.units.clear();
    let mut target_cruiser = ship.clone();
    target_cruiser.id = 3;
    target_cruiser.location = Location::Space(h(2));
    state.units.insert(1, ship);
    state.units.insert(2, enemy);
    state.units.insert(3, target_cruiser);
    state.tokens.clear();
    state.terrain.clear();
    game.players[0].actions = [
        ("fs1", "Flank Speed"),
        ("silence_space", "In The Silence Of Space"),
        ("upgrade", "Upgrade"),
    ]
    .into_iter()
    .map(|(alias, name)| Card {
        alias: alias.into(),
        name: name.into(),
        text: String::new(),
        points: 0,
        phase: String::new(),
        source: "base".into(),
    })
    .collect();
    let mut activation = game.activate(&mut state, &board, h(2)).unwrap();
    let abilities = Abilities::default();
    assert!(state.route(&board, 1, h(2), &abilities, false).is_none());
    game.play_activation_card(&mut state, &activation, "fs1", None)
        .unwrap();
    assert!(state.route(&board, 1, h(2), &abilities, false).is_none());
    assert!(game
        .play_activation_card(&mut state, &activation, "silence_space", Some(h(1)))
        .is_err());
    game.play_activation_card(&mut state, &activation, "silence_space", Some(h(0)))
        .unwrap();
    assert_eq!(game.upgrade_cruisers(&state, &activation), vec![3]);
    assert!(game
        .play_upgrade_card(&mut state, &activation, "upgrade", 1)
        .is_err());
    game.play_upgrade_card(&mut state, &activation, "upgrade", 3)
        .unwrap();
    assert!(!state.units.contains_key(&3));
    assert!(state.units.values().any(|u| u.owner == 0
        && u.kind == Kind::Dreadnought
        && u.location == Location::Space(h(2))));
    assert!(state.route(&board, 1, h(2), &abilities, false).is_some());
    state
        .move_ship(&board, &mut activation, 1, &[], &abilities, false)
        .unwrap();
    assert!(game.activation_cards(&state, &activation).is_empty());
    assert!(game.players[0].actions.is_empty());
    activation.finish(&mut state);
    assert!(state.route(&board, 1, h(0), &abilities, false).is_none());
}

#[test]
fn nav_suite_ignores_anomalies_only_during_the_active_movement() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .to_path_buf();
    let resources = root.join("assets/source/asyncti4/src/main/resources");
    if !resources.exists() {
        return;
    }
    let starting =
        Board::from_json(&std::fs::read_to_string(root.join("maps/three_player.json")).unwrap())
            .unwrap();
    let mut state = load_tactical(&starting, &resources).unwrap();
    let mut game = Game::new(
        load_players(&starting, &resources).unwrap(),
        0,
        Decks::load(&resources).unwrap(),
        42,
    )
    .unwrap();
    common::finish_starting_secrets(&mut game);
    for card in [1, 2, 3, 4, 5, 6] {
        game.pick(card).unwrap();
    }
    let board = Board::from_json(
        r#"{"tiles":[{"q":0,"r":0,"id":"01"},{"q":1,"r":0,"id":"02"},{"q":2,"r":0,"id":"03"}]}"#,
    )
    .unwrap();
    let h = |q| Hex { q, r: 0 };
    let mut ship = state
        .units
        .values()
        .find(|u| u.kind == Kind::Cruiser)
        .unwrap()
        .clone();
    ship.id = 1;
    ship.owner = 0;
    ship.location = Location::Space(h(0));
    ship.move_value = 1;
    state.units.clear();
    state.units.insert(1, ship);
    state.tokens.clear();
    state.terrain.clear();
    state.terrain.entry(h(1)).or_default().asteroid = true;
    state.terrain.entry(h(1)).or_default().gravity_rift = true;
    state.terrain.entry(h(2)).or_default().supernova = true;
    game.players[0].actions = vec![card("nav_suite", "Nav Suite")];
    let mut activation = game.activate(&mut state, &board, h(2)).unwrap();
    let abilities = Abilities::default();
    assert!(state.route(&board, 1, h(2), &abilities, false).is_none());
    game.play_activation_card(&mut state, &activation, "nav_suite", None)
        .unwrap();
    assert!(state.route(&board, 1, h(2), &abilities, false).is_none());
    state.units.get_mut(&1).unwrap().move_value = 2;
    let result = game
        .move_tactical_ship(
            &mut state,
            &board,
            &mut activation,
            1,
            &[],
            &abilities,
            false,
        )
        .unwrap();
    assert!(!result.removed);
    assert!(state.units.contains_key(&1));
    activation.finish(&mut state);
    assert!(state.route(&board, 1, h(0), &abilities, false).is_none());
}

#[test]
fn lost_star_chart_connects_alpha_and_beta_during_the_tactical_action() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .to_path_buf();
    let resources = root.join("assets/source/asyncti4/src/main/resources");
    if !resources.exists() {
        return;
    }
    let starting =
        Board::from_json(&std::fs::read_to_string(root.join("maps/three_player.json")).unwrap())
            .unwrap();
    let mut state = load_tactical(&starting, &resources).unwrap();
    let mut game = Game::new(
        load_players(&starting, &resources).unwrap(),
        0,
        Decks::load(&resources).unwrap(),
        42,
    )
    .unwrap();
    common::finish_starting_secrets(&mut game);
    for card in [1, 2, 3, 4, 5, 6] {
        game.pick(card).unwrap();
    }
    let board = Board::from_json(r#"{"tiles":[{"q":0,"r":0,"id":"01"},{"q":1,"r":0,"id":"02"},{"q":2,"r":0,"id":"03"},{"q":3,"r":0,"id":"04"}]}"#).unwrap();
    let h = |q| Hex { q, r: 0 };
    let mut ship = state
        .units
        .values()
        .find(|u| u.kind == Kind::Cruiser)
        .unwrap()
        .clone();
    ship.id = 1;
    ship.owner = 0;
    ship.location = Location::Space(h(0));
    ship.move_value = 1;
    let mut enemy = ship.clone();
    enemy.id = 2;
    enemy.owner = 1;
    enemy.location = Location::Space(h(3));
    state.units.clear();
    state.units.insert(1, ship);
    state.units.insert(2, enemy);
    state.tokens.clear();
    state.terrain.clear();
    state.planet_owners.clear();
    state
        .terrain
        .entry(h(0))
        .or_default()
        .wormholes
        .insert("ALPHA".into());
    state
        .terrain
        .entry(h(3))
        .or_default()
        .wormholes
        .insert("BETA".into());
    state.enforced_travel_ban = true;
    game.players[0].actions = vec![card("lost_star", "Lost Star Chart")];
    let activation = game.activate(&mut state, &board, h(3)).unwrap();
    assert!(!game.are_neighbors(&state, &board, 0, 1));
    assert!(state
        .route(&board, 1, h(3), &Abilities::default(), false)
        .is_none());
    game.play_activation_card(&mut state, &activation, "lost_star", None)
        .unwrap();
    assert!(game.are_neighbors(&state, &board, 0, 1));
    assert!(state
        .route(&board, 1, h(3), &Abilities::default(), false)
        .is_some());
    activation.finish(&mut state);
    assert!(!game.are_neighbors(&state, &board, 0, 1));
    assert!(state
        .route(&board, 1, h(3), &Abilities::default(), false)
        .is_none());
}

#[test]
fn invasion_cards_modify_bombardment_and_defense_only_for_this_action() {
    use ti4_core::fire::FireWindow;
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
    let mut state = load_tactical(&board, &resources).unwrap();
    let mut game = Game::new(
        load_players(&board, &resources).unwrap(),
        0,
        Decks::load(&resources).unwrap(),
        42,
    )
    .unwrap();
    common::finish_starting_secrets(&mut game);
    for c in [1, 2, 3, 4, 5, 6] {
        game.pick(c).unwrap();
    }
    let h = Hex { q: 0, r: 0 };
    let mut cruiser = state
        .units
        .values()
        .find(|u| u.kind == Kind::Cruiser)
        .unwrap()
        .clone();
    cruiser.id = 1;
    cruiser.owner = 0;
    cruiser.location = Location::Space(h);
    let mut pds = cruiser.clone();
    pds.id = 2;
    pds.owner = 1;
    pds.kind = Kind::Pds;
    pds.location = Location::Planet {
        system: h,
        planet: "a".into(),
    };
    let mut ground = pds.clone();
    ground.id = 3;
    ground.kind = Kind::Infantry;
    state.units.clear();
    state.units.insert(1, cruiser);
    state.units.insert(2, pds);
    state.units.insert(3, ground);
    state.tokens.clear();
    state.terrain.clear();
    state
        .planets
        .insert(h, ["a".to_owned()].into_iter().collect());
    state.planet_owners.clear();
    state.planet_owners.insert((h, "a".into()), 1);
    state
        .production
        .profiles
        .get_mut(&(0, Kind::Cruiser))
        .unwrap()
        .bombardment = None;
    state
        .production
        .profiles
        .get_mut(&(1, Kind::Pds))
        .unwrap()
        .planetary_shield = true;
    game.players[0].actions = vec![card("blitz", "Blitz"), card("disable", "Disable")];
    game.players[1].actions = vec![card("bunker", "Bunker")];
    let mut activation = game.activate(&mut state, &board, h).unwrap();
    activation.begin_resolution();
    activation.begin_invasion_cards();
    assert!(FireWindow::bombard_targets(&state, h, 0).is_empty());
    game.play_invasion_card(&mut state, &activation, 1, "bunker")
        .unwrap();
    game.play_invasion_card(&mut state, &activation, 0, "blitz")
        .unwrap();
    game.play_invasion_card(&mut state, &activation, 0, "disable")
        .unwrap();
    activation.end_invasion_cards();
    assert!(game.invasion_cards(&state, &activation, 0).is_empty());
    assert_eq!(FireWindow::bombard_targets(&state, h, 0), vec!["a"]);
    let mut fire = FireWindow::bombardment(&state, h, 0, &[(1, "a".into())].into())
        .unwrap()
        .unwrap();
    assert_eq!(fire.roll(&mut state, &[9]).unwrap(), 0);
    assert!(FireWindow::defense(&state, h, "a", 0).is_none());
    activation.finish(&mut state);
    assert!(FireWindow::bombard_targets(&state, h, 0).is_empty());
}

#[test]
fn war_machine_is_consumed_only_after_valid_production() {
    use ti4_core::production::Order;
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
    let mut state = load_tactical(&board, &resources).unwrap();
    let mut game = Game::new(
        load_players(&board, &resources).unwrap(),
        0,
        Decks::load(&resources).unwrap(),
        42,
    )
    .unwrap();
    common::finish_starting_secrets(&mut game);
    for c in [1, 2, 3, 4, 5, 6] {
        game.pick(c).unwrap();
    }
    let (&(home, ref planet), _) = state
        .planet_owners
        .iter()
        .find(|((h, _), owner)| **owner == 0 && state.production_capacity(0, *h) > 0)
        .unwrap();
    let planet = planet.clone();
    game.players[0].actions = vec![card("war_machine1", "War Machine")];
    let activation = game.activate(&mut state, &board, home).unwrap();
    assert!(game
        .produce_tactical(
            &mut state,
            &activation,
            &Order::default(),
            Some("war_machine1")
        )
        .is_err());
    assert!(game.war_machine_card(0).is_some());
    let order = Order {
        hacan_hero: false,
        ground_placements: Vec::new(),
        units: [(Kind::Infantry, 2)].into(),
        planet: Some(planet),
        ..Default::default()
    };
    assert_eq!(
        game.produce_tactical(&mut state, &activation, &order, Some("war_machine1"))
            .unwrap()
            .len(),
        2
    );
    assert!(game.war_machine_card(0).is_none());
    game.finish_tactical(&mut state, activation).unwrap();
}
