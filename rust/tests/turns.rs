use ti4_core::turns::{Phase, TurnOrder};

#[test]
fn draft_rotates_from_speaker_and_uses_initiative() {
    let mut turns = TurnOrder::new(3, 1).unwrap();
    for card in [8, 2, 4, 7, 1, 3] {
        turns.pick(card).unwrap();
    }
    assert_eq!(turns.phase(), &Phase::Action);
    assert_eq!(turns.active(), 2);
    assert_eq!(turns.cards(2).unwrap(), &[2, 1]);
    assert!(turns.end_turn().is_err());
    turns.use_strategy(1, false).unwrap();
    turns.end_turn().unwrap();
    assert_eq!(turns.active(), 0);
}

#[test]
fn status_requires_all_players_to_pass() {
    let mut turns = TurnOrder::new(5, 0).unwrap();
    for card in 1..=5 {
        turns.pick(card).unwrap();
    }
    for _ in 0..5 {
        let card = turns.cards(turns.active()).unwrap()[0];
        turns.use_strategy(card, false).unwrap();
        turns.end_turn().unwrap();
    }
    for _ in 0..5 {
        turns.end_turn().unwrap();
    }
    assert_eq!(turns.phase(), &Phase::Status);
    turns.begin_next_draft(2).unwrap();
    assert_eq!(turns.round(), 2);
    assert_eq!(turns.active(), 2);
}
