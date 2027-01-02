use ti4_core::{
    board::Board,
    catalog::{load_faction_setup, load_players, load_tactical},
    game::{Decks, Game},
    hex::Hex,
    turns::{Phase, TurnOrder},
};

#[test]
fn lanes_connect_only_printed_sides_and_can_chain() {
    let board = Board::from_json(
        r#"{"tiles":[
        {"q":0,"r":0,"id":"a"},
        {"q":1,"r":0,"id":"lane","hyperlanes":[[3,0],[2,5]]},
        {"q":2,"r":0,"id":"lane2","hyperlanes":[[3,0]]},
        {"q":3,"r":0,"id":"b"},
        {"q":1,"r":1,"id":"c"}
    ]}"#,
    )
    .unwrap();
    let a = Hex { q: 0, r: 0 };
    let b = Hex { q: 3, r: 0 };
    let c = Hex { q: 1, r: 1 };
    assert!(board.neighbors(a).any(|t| t.position == b));
    assert!(board.neighbors(b).any(|t| t.position == a));
    assert!(!board.neighbors(a).any(|t| t.position == c));
    assert!(board.neighbors(c).all(|t| t.hyperlanes.is_empty()));
    assert!(
        Board::from_json(r#"{"tiles":[{"q":0,"r":0,"id":"x","hyperlanes":[[0,6]]}]}"#).is_err()
    );
    assert!(
        Board::from_json(r#"{"tiles":[{"q":0,"r":0,"id":"x","faction":"sol","seat":1}]}"#).is_err()
    );
}

#[test]
fn standard_maps_load_and_draft_for_every_seat() {
    let root = ti4_core::paths::project_root();
    let resources = root.join("assets/source/asyncti4/src/main/resources");
    let factions = load_faction_setup(&resources).unwrap();
    let decks = Decks::load(&resources).unwrap();
    for count in 5..=8 {
        let json = std::fs::read_to_string(root.join(format!("maps/{count}_player.json"))).unwrap();
        let board = Board::from_json(&json).unwrap();
        let players = load_players(&board, &resources).unwrap();
        assert_eq!(players.len(), count);
        for (seat, home) in board.homes().iter().enumerate() {
            assert_eq!(home.seat, Some(seat));
            assert_eq!(home.faction.as_ref().unwrap(), &players[seat].0);
        }
        for home in board.tiles().filter(|t| t.faction.is_some()) {
            let faction = factions
                .iter()
                .find(|f| Some(&f.alias) == home.faction.as_ref())
                .unwrap();
            assert_eq!(home.id, faction.home);
        }
        for tile in board.tiles().filter(|t| t.hyperlanes.is_empty()) {
            for neighbor in board.neighbors(tile.position) {
                assert!(board
                    .neighbors(neighbor.position)
                    .any(|t| t.position == tile.position));
            }
        }
        let state = load_tactical(&board, &resources).unwrap();
        assert!(state
            .hyperlane_links
            .iter()
            .all(|(a, b)| state.geometrically_adjacent(*a, *b)));
        let mut turns = TurnOrder::new(count, 0).unwrap();
        for card in 1..=count as u8 {
            turns.pick_for(card, turns.active()).unwrap();
        }
        assert_eq!(turns.phase(), &Phase::Action);
        let game = Game::new(players, 0, decks.clone(), 42).unwrap();
        assert_eq!(game.players.len(), count);
    }
}
