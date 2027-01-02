//! Deterministic combat previews. These never consume the game RNG.
use crate::tactical::{Kind, TacticalState, Unit};

#[derive(Clone)]
struct Ship {
    kind: Kind,
    hits_on: u8,
    dice: u8,
    hp: u8,
    sustain: bool,
    shielding: bool,
    barrage: Option<crate::production::Ability>,
}

fn profile(state: &TacticalState, unit: &Unit) -> Ship {
    let sustain = state.can_sustain(unit);
    Ship {
        kind: unit.kind,
        hits_on: unit.combat_hits_on,
        dice: unit.combat_dice,
        hp: 1 + u8::from(sustain),
        sustain,
        shielding: state.technology.has(unit.owner, "nes"),
        barrage: state
            .production
            .profiles
            .get(&(unit.owner, unit.kind))
            .and_then(|p| p.barrage),
    }
}

fn roll(rng: &mut u64, threshold: u8, dice: u8) -> usize {
    if !(1..=10).contains(&threshold) {
        return 0;
    }
    (0..dice)
        .filter(|_| {
            *rng ^= *rng << 13;
            *rng ^= *rng >> 7;
            *rng ^= *rng << 17;
            (*rng % 10 + 1) >= u64::from(threshold)
        })
        .count()
}

fn loss_value(kind: Kind) -> u8 {
    match kind {
        Kind::Fighter | Kind::Infantry => 0,
        Kind::Destroyer | Kind::Mech => 1,
        Kind::Cruiser | Kind::Carrier => 2,
        Kind::Dreadnought => 3,
        _ => 4,
    }
}

fn take_hits(fleet: &mut Vec<Ship>, mut hits: usize) {
    while hits > 0 && !fleet.is_empty() {
        let index = (0..fleet.len())
            .min_by_key(|&i| (fleet[i].hp < 2, loss_value(fleet[i].kind), i))
            .unwrap();
        let unit = &mut fleet[index];
        hits = hits.saturating_sub(if unit.hp == 2 && unit.sustain && unit.shielding {
            2
        } else {
            1
        });
        unit.hp -= 1;
        if unit.hp == 0 {
            fleet.remove(index);
        }
    }
}

fn barrage(firing: &[Ship], targets: &[Ship], rng: &mut u64) -> usize {
    if !targets.iter().any(|u| u.kind == Kind::Fighter) {
        return 0;
    }
    firing
        .iter()
        .filter_map(|u| u.barrage)
        .map(|a| roll(rng, a.hits_on, a.dice))
        .sum()
}

fn remove_fighters(fleet: &mut Vec<Ship>, hits: usize) {
    for _ in 0..hits {
        if let Some(i) = fleet.iter().position(|u| u.kind == Kind::Fighter) {
            fleet.remove(i);
        }
    }
}

/// Approximate simultaneous combat, sustain and anti-fighter barrage over 96 trials.
/// Timing abilities, action cards and optional retreats are outside this preview.
pub(super) fn estimate(
    state: &TacticalState,
    attackers: &[&Unit],
    defenders: &[&Unit],
    space: bool,
) -> f64 {
    if attackers.is_empty() {
        return 0.0;
    }
    if defenders.is_empty() {
        return 1.0;
    }
    let a: Vec<_> = attackers.iter().map(|u| profile(state, u)).collect();
    let d: Vec<_> = defenders.iter().map(|u| profile(state, u)).collect();
    let mut rng = 0x7144_91ab_63d2_0571;
    let mut wins = 0;
    for _ in 0..96 {
        let (mut a, mut d) = (a.clone(), d.clone());
        if space {
            let ah = barrage(&a, &d, &mut rng);
            let dh = barrage(&d, &a, &mut rng);
            remove_fighters(&mut a, dh);
            remove_fighters(&mut d, ah);
        }
        for _ in 0..12 {
            if a.is_empty() || d.is_empty() {
                break;
            }
            let ah: usize = a.iter().map(|u| roll(&mut rng, u.hits_on, u.dice)).sum();
            let dh: usize = d.iter().map(|u| roll(&mut rng, u.hits_on, u.dice)).sum();
            take_hits(&mut a, dh);
            take_hits(&mut d, ah);
        }
        wins += usize::from(!a.is_empty() && d.is_empty());
    }
    wins as f64 / 96.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{hex::Hex, tactical::Location};

    fn unit(id: u64, threshold: u8) -> Unit {
        Unit {
            id,
            owner: id as usize,
            kind: Kind::Cruiser,
            location: Location::Space(Hex { q: 0, r: 0 }),
            move_value: 1,
            capacity: 0,
            capacity_used: 1,
            damaged: false,
            combat_hits_on: threshold,
            combat_dice: 1,
            sustain: false,
        }
    }

    #[test]
    fn previews_are_repeatable_and_respect_combat_values() {
        let state = TacticalState::new(Default::default());
        let strong = unit(0, 1);
        let weak = unit(1, 10);
        let odds = estimate(&state, &[&strong], &[&weak], true);
        assert!(odds > 0.85);
        assert_eq!(odds, estimate(&state, &[&strong], &[&weak], true));
        assert!(estimate(&state, &[&weak], &[&strong], true) < 0.15);
        assert_eq!(estimate(&state, &[], &[&strong], true), 0.0);
        assert_eq!(estimate(&state, &[&strong], &[], true), 1.0);
    }
}
