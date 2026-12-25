use std::collections::{BTreeMap, BTreeSet};
use ti4_core::combat::{Battle, Combatant, Outcome};

#[test]
fn simultaneous_hits_allow_sustain_then_destruction() {
    let unit = Combatant {
        hits_on: 5,
        dice: 1,
        sustain: true,
        damaged: false,
    };
    let mut battle = Battle::new([
        BTreeMap::from([(1, unit.clone())]),
        BTreeMap::from([(2, unit)]),
    ])
    .unwrap();
    battle.roll([&[10], &[10]], [0, 0]).unwrap();
    assert_eq!(battle.pending(0), Some(1));
    assert_eq!(battle.pending(1), Some(1));
    battle.assign_hit(0, 1, true).unwrap();
    battle.assign_hit(1, 2, true).unwrap();
    battle.roll([&[10], &[10]], [0, 0]).unwrap();
    assert!(battle.assign_hit(0, 1, true).is_err());
    battle.assign_hit(0, 1, false).unwrap();
    battle.assign_hit(1, 2, false).unwrap();
    assert_eq!(battle.outcome(), Outcome::MutualDestruction);
}

#[test]
fn invalid_roll_does_not_advance_battle() {
    let unit = Combatant {
        hits_on: 8,
        dice: 1,
        sustain: false,
        damaged: false,
    };
    let mut battle = Battle::new([
        BTreeMap::from([(1, unit.clone())]),
        BTreeMap::from([(2, unit)]),
    ])
    .unwrap();
    assert!(battle.roll([&[10], &[0]], [0, 0]).is_err());
    assert_eq!(battle.round(), 0);
    assert_eq!(battle.pending(0), Some(0));
}

#[test]
fn fire_team_rerolls_selected_ground_dice_before_hits_are_assigned() {
    let unit = Combatant {
        hits_on: 8,
        dice: 2,
        sustain: false,
        damaged: false,
    };
    let mut battle = Battle::new([
        BTreeMap::from([(1, unit.clone())]),
        BTreeMap::from([(2, unit)]),
    ])
    .unwrap();
    battle.roll([&[6, 8], &[2, 3]], [1, 0]).unwrap();
    assert_eq!(battle.pending(1), Some(1));
    assert_eq!(battle.fire_team_dice(0).unwrap()[0].threshold, 7);
    let selected = BTreeSet::from([0, 1]);
    assert!(battle.reroll_fire_team(0, &selected, &[10, 0]).is_err());
    battle.reroll_fire_team(0, &selected, &[9, 1]).unwrap();
    assert_eq!(battle.pending(1), Some(1));
    assert!(battle.fire_team_dice(0).is_none());
    assert!(battle.fire_team_dice(1).is_some());
    battle.assign_hit(1, 2, false).unwrap();
    assert!(battle.fire_team_dice(1).is_none());
}
