use std::path::PathBuf;
use ti4_core::{board::Board, catalog::load_tactical};

#[test]
fn load_existing_starting_fleets() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .to_path_buf();
    let resources = root.join("assets/source/asyncti4/src/main/resources");
    // Downloaded assets are optional in a fresh checkout.
    if !resources.exists() {
        return;
    }
    for map in ["three_player.json", "four_player.json"] {
        let board =
            Board::from_json(&std::fs::read_to_string(root.join("maps").join(map)).unwrap())
                .unwrap();
        let state = load_tactical(&board, &resources).unwrap();
        assert!(!state.units.is_empty());
        assert!(!state.terrain.is_empty());
    }
}
