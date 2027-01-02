//! Candidate multi-ship expeditions. Movement is validated by the game engine.
use super::{combat_odds, BTreeSet, Board, Hex, Kind, Location, Seat, TacticalState};

pub(super) struct Plan {
    pub target: Hex,
    pub planet: Option<String>,
    pub moves: Vec<(u64, Vec<u64>)>,
    score: f64,
}

fn strength(state: &TacticalState, unit: &crate::tactical::Unit) -> i32 {
    i32::from(11u8.saturating_sub(unit.combat_hits_on)) * i32::from(unit.combat_dice)
        + if state.can_sustain(unit) { 4 } else { 0 }
}

pub(super) fn plans(state: &TacticalState, board: &Board, seat: Seat, bias: [f64; 7]) -> Vec<Plan> {
    let abilities = state.technology.movement(seat);
    let targets: BTreeSet<_> = state
        .planet_owners
        .iter()
        .filter_map(|((h, _), &o)| (o != seat).then_some(*h))
        .chain(state.planets.iter().filter_map(|(h, planets)| {
            planets
                .iter()
                .any(|p| !state.planet_owners.contains_key(&(*h, p.clone())))
                .then_some(*h)
        }))
        .chain(state.units.values().filter_map(|u| match u.location {
            Location::Space(h) if u.owner != seat && u.kind.is_ship() => Some(h),
            _ => None,
        }))
        .collect();
    let mut plans = Vec::new();
    for target in targets {
        let defense: i32 = state
            .units
            .values()
            .filter(|u| {
                u.owner != seat && u.kind.is_ship() && u.location == Location::Space(target)
            })
            .map(|u| strength(state, u))
            .sum();
        let present: Vec<_> = state
            .units
            .values()
            .filter(|u| {
                u.owner == seat && u.kind.is_ship() && u.location == Location::Space(target)
            })
            .collect();
        let fleet = present.iter().filter(|u| u.kind != Kind::Fighter).count();
        let available = usize::from(state.fleet_limit(seat))
            .saturating_sub(fleet)
            .min(5);
        let mut ships: Vec<_> = state
            .units
            .values()
            .filter(|u| {
                u.owner == seat
                    && u.kind.is_ship()
                    && u.kind != Kind::Fighter
                    && state
                        .route(board, u.id, target, &abilities, false)
                        .is_some()
            })
            .collect();
        ships.sort_by_key(|u| {
            (
                std::cmp::Reverse(strength(state, u) + i32::from(u.capacity) * 2),
                u.id,
            )
        });
        let mut power: i32 = present.iter().map(|u| strength(state, u)).sum();
        let mut moves = Vec::new();
        let mut picked = BTreeSet::new();
        let mut ground = 0;
        for ship in ships.into_iter().take(available) {
            let Some(path) = state.route(board, ship.id, target, &abilities, false) else {
                continue;
            };
            let occupied: u16 = state
                .units
                .values()
                .filter(|u| u.location == (Location::Cargo { carrier: ship.id }))
                .map(|u| u16::from(u.capacity_used))
                .sum();
            let mut free = u16::from(ship.capacity).saturating_sub(occupied);
            ground += state
                .units
                .values()
                .filter(|u| {
                    u.owner == seat
                        && matches!(u.kind, Kind::Infantry | Kind::Mech)
                        && u.location == (Location::Cargo { carrier: ship.id })
                })
                .map(|u| strength(state, u))
                .sum::<i32>();
            let mut cargo: Vec<_> = state.units.values().filter(|u| u.owner == seat
                && matches!(u.kind, Kind::Infantry | Kind::Mech) && !picked.contains(&u.id))
                .filter(|u| matches!(u.location, Location::Planet { system, .. }
                    if path.contains(&system) && !state.tokens.get(&system).is_some_and(|s| s.contains(&seat))))
                .collect();
            cargo.sort_by_key(|u| (std::cmp::Reverse(strength(state, u)), u.id));
            let mut pickup = Vec::new();
            for unit in cargo {
                let used = u16::from(unit.capacity_used);
                if used <= free {
                    free -= used;
                    picked.insert(unit.id);
                    pickup.push(unit.id);
                    ground += strength(state, unit);
                }
            }
            power += strength(state, ship);
            moves.push((ship.id, pickup));
            if moves.len() >= 2 && power * 2 >= defense * 3 && ground > 0 {
                break;
            }
        }
        let attackers: Vec<_> = present
            .iter()
            .copied()
            .chain(moves.iter().filter_map(|(id, _)| state.units.get(id)))
            .collect();
        let defenders: Vec<_> = state
            .units
            .values()
            .filter(|u| {
                u.owner != seat && u.kind.is_ship() && u.location == Location::Space(target)
            })
            .collect();
        let odds = combat_odds::estimate(state, &attackers, &defenders, true);
        if moves.len() < 2 || odds < 0.72 {
            continue;
        }
        let planet = state
            .planets
            .get(&target)
            .into_iter()
            .flatten()
            .filter(|p| {
                state.planet_owners.get(&(target, (*p).clone())) != Some(&seat)
                    && !state
                        .planet_info
                        .get(&(target, (*p).clone()))
                        .is_some_and(|i| i.blocked)
            })
            .filter_map(|p| {
                let defenders: i32 = state
                    .units
                    .values()
                    .filter(|u| {
                        u.owner != seat
                            && state.is_ground_force(u)
                            && u.location
                                == (Location::Planet {
                                    system: target,
                                    planet: p.clone(),
                                })
                    })
                    .map(|u| strength(state, u))
                    .sum();
                let ground_attackers: Vec<_> = state
                    .units
                    .values()
                    .filter(|u| {
                        u.owner == seat
                            && state.is_ground_force(u)
                            && moves.iter().any(|(id, pickup)| {
                                pickup.contains(&u.id)
                                    || u.location == (Location::Cargo { carrier: *id })
                            })
                    })
                    .collect();
                let ground_defenders: Vec<_> = state
                    .units
                    .values()
                    .filter(|u| {
                        u.owner != seat
                            && state.is_ground_force(u)
                            && u.location
                                == (Location::Planet {
                                    system: target,
                                    planet: p.clone(),
                                })
                    })
                    .collect();
                (combat_odds::estimate(state, &ground_attackers, &ground_defenders, false) >= 0.72)
                    .then(|| (p.clone(), defenders))
            })
            .min_by_key(|(_, defenders)| *defenders)
            .map(|(p, _)| p);
        if planet.is_none() && defense == 0 {
            continue;
        }
        let score = f64::from(power - defense) * (1.0 + bias[3])
            + odds * 10.0
            + if planet.is_some() {
                20.0 * (1.0 + bias[2])
            } else {
                0.0
            }
            - moves.len() as f64;
        plans.push(Plan {
            target,
            planet,
            moves,
            score,
        });
    }
    plans.sort_by(|a, b| {
        b.score
            .total_cmp(&a.score)
            .then_with(|| a.target.cmp(&b.target))
    });
    plans
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tactical::Unit;

    #[test]
    fn combines_ships_to_outnumber_a_defender() {
        let board =
            Board::from_json(r#"{"tiles":[{"q":0,"r":0,"id":"01"},{"q":1,"r":0,"id":"02"}]}"#)
                .unwrap();
        let origin = Hex { q: 0, r: 0 };
        let target = Hex { q: 1, r: 0 };
        let mut state = TacticalState::new([(0, 3), (1, 3)].into());
        state.production.fleet_supply.insert(0, 3);
        for (id, owner, position) in [(1, 0, origin), (2, 0, origin), (3, 1, target)] {
            state.units.insert(
                id,
                Unit {
                    id,
                    owner,
                    kind: Kind::Cruiser,
                    location: Location::Space(position),
                    move_value: 1,
                    capacity: 0,
                    capacity_used: 1,
                    combat_hits_on: 8,
                    combat_dice: 1,
                    sustain: false,
                    damaged: false,
                },
            );
        }
        let plans = plans(&state, &board, 0, [0.0; 7]);
        assert_eq!(plans.len(), 1);
        assert_eq!(plans[0].target, target);
        assert_eq!(plans[0].moves.len(), 2);
    }
}
