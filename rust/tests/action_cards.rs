use std::path::PathBuf;
use ti4_core::{
    board::Board,
    catalog::{load_players, load_tactical},
    game::{Card, Decks, Game},
    hex::Hex,
    tactical::{Abilities, Kind, Location},
};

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
    state.units.insert(1, ship);
    state.units.insert(2, enemy);
    state.tokens.clear();
    state.terrain.clear();
    game.players[0].actions = [
        ("fs1", "Flank Speed"),
        ("silence_space", "In The Silence Of Space"),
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
    assert!(state.route(&board, 1, h(2), &abilities, false).is_some());
    state
        .move_ship(&board, &mut activation, 1, &[], &abilities, false)
        .unwrap();
    assert!(game.activation_cards(&state, &activation).is_empty());
    assert!(game.players[0].actions.is_empty());
    activation.finish(&mut state);
    assert!(state.route(&board, 1, h(0), &abilities, false).is_none());
}
