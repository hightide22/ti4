use ti4_core::{
    board::{Board, MapError},
    hex::Hex,
};

#[test]
fn existing_map_loads_and_preserves_ids() {
    let board = Board::from_json(include_str!("../../maps/three_player.json")).unwrap();
    assert_eq!(board.get(Hex { q: -3, r: 3 }).unwrap().id, "01");
    assert!(board.neighbors(Hex { q: 0, r: 0 }).count() <= 6);
}

#[test]
fn rejects_duplicate_coordinates() {
    let json = r#"{"tiles":[{"q":0,"r":0,"id":"01"},{"q":0,"r":0,"id":"02"}]}"#;
    assert!(matches!(
        Board::from_json(json),
        Err(MapError::DuplicatePosition(_))
    ));
}

#[test]
fn rejects_empty_maps() {
    assert!(matches!(
        Board::from_json(r#"{"tiles":[]}"#),
        Err(MapError::Empty)
    ));
}
