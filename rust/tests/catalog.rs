use std::path::PathBuf;
use ti4_core::{
    board::Board,
    catalog::{load_tactical, migrate_combat_profiles},
    tactical::Kind,
};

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

#[test]
fn old_profiles_are_migrated_with_owned_upgrades() {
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
    assert!(state.production.profiles[&(0, Kind::Destroyer)]
        .barrage
        .is_some());
    state
        .technology
        .owned
        .entry(0)
        .or_default()
        .insert("pds2".into());
    for profile in state.production.profiles.values_mut() {
        profile.barrage = None;
        profile.bombardment = None;
        profile.space_cannon = None;
        profile.deep_space_cannon = false;
        profile.planetary_shield = false;
        profile.disables_planetary_shield = false;
    }
    state.units.clear();
    migrate_combat_profiles(&mut state, &board, &resources).unwrap();
    let pds = &state.production.profiles[&(0, Kind::Pds)];
    assert_eq!(pds.space_cannon.unwrap().hits_on, 5);
    assert!(pds.deep_space_cannon);
    assert!(pds.planetary_shield);
    assert!(state.units.is_empty());
}
