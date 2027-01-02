//! Bounded production search for tactical actions and Warfare.
use super::{payment, BTreeSet, Hex, Kind, Location, Seat, TacticalState};
use crate::production::{limit, Order};

const KINDS: [Kind; 9] = [
    Kind::Carrier,
    Kind::Infantry,
    Kind::Mech,
    Kind::Fighter,
    Kind::Destroyer,
    Kind::Cruiser,
    Kind::Dreadnought,
    Kind::Flagship,
    Kind::WarSun,
];
const WIDTH: usize = 16;
const DEPTH: usize = 8;

/// Search complete purchases so a carrier and its escorts can be valued together.
/// The rules engine validates the selected order before it is submitted.
pub(super) fn plan(
    state: &TacticalState,
    seat: Seat,
    site: Hex,
    planet: &str,
    warfare: bool,
    bias: [f64; 7],
) -> Option<(Order, f64)> {
    let capacity = usize::from(state.production_capacity(seat, site)).min(DEPTH);
    if capacity == 0 {
        return None;
    }
    let profiles: Vec<_> = KINDS
        .iter()
        .map(|k| state.production.profiles.get(&(seat, *k)))
        .collect();
    let deployed: Vec<_> = KINDS
        .iter()
        .map(|k| {
            state
                .units
                .values()
                .filter(|u| u.owner == seat && u.kind == *k)
                .count()
        })
        .collect();
    let local: Vec<_> = KINDS
        .iter()
        .map(|k| {
            state
                .units
                .values()
                .filter(|u| {
                    if u.owner != seat || u.kind != *k {
                        return false;
                    }
                    match &u.location {
                        Location::Space(h) | Location::Planet { system: h, .. } => *h == site,
                        Location::Cargo { carrier } => state
                            .units
                            .get(carrier)
                            .is_some_and(|c| c.location == Location::Space(site)),
                    }
                })
                .count()
        })
        .collect();
    let threat = state.units.values().filter(|u| u.owner != seat && u.kind.is_ship())
        .filter(|u| matches!(u.location, Location::Space(h) if h == site || state.geometrically_adjacent(site, h)))
        .count();
    let fleet = state
        .units
        .values()
        .filter(|u| {
            u.owner == seat
                && u.kind.is_ship()
                && u.kind != Kind::Fighter
                && u.location == Location::Space(site)
        })
        .count();
    let budget: u32 = state
        .payment_planets(seat)
        .iter()
        .filter(|p| !state.production.exhausted.contains(&(seat, (*p).clone())))
        .filter_map(|p| state.payment_planet_value(seat, p, false))
        .map(u32::from)
        .sum::<u32>()
        + u32::from(*state.production.trade_goods.get(&seat).unwrap_or(&0))
            * state.trade_good_value(seat);
    let discount =
        u32::from(state.production.sarween.contains(&seat)) + u32::from(state.effects.war_machine);
    let arborec_warfare = warfare
        && state
            .technology
            .factions
            .get(&seat)
            .is_some_and(|f| f == "arborec");
    let power: Vec<f64> = profiles
        .iter()
        .map(|p| {
            p.map_or(0.0, |p| {
                f64::from(11u8.saturating_sub(p.combat_hits_on)) / 10.0 * f64::from(p.combat_dice)
                    + if p.sustain { 0.65 } else { 0.0 }
            })
        })
        .collect();
    let cost = |counts: &[u8; 9]| -> u32 {
        let halves: u32 = counts
            .iter()
            .enumerate()
            .map(|(i, &n)| {
                let Some(p) = profiles[i] else {
                    return 0;
                };
                if matches!(KINDS[i], Kind::Fighter | Kind::Infantry) && p.cost_halves == 1 {
                    if state.regulated_conscription {
                        u32::from(n) * 2
                    } else {
                        u32::from(n).div_ceil(2) * 2
                    }
                } else {
                    u32::from(n) * u32::from(p.cost_halves)
                }
            })
            .sum();
        halves.div_ceil(2).saturating_sub(discount)
    };
    let score = |counts: &[u8; 9]| -> f64 {
        let total = |i: usize| (local[i] + usize::from(counts[i])) as f64;
        let troops = total(1) + total(2);
        let lift: f64 = (0..KINDS.len())
            .map(|i| total(i) * profiles[i].map_or(0.0, |p| f64::from(p.capacity)))
            .sum();
        let transports = total(0) + total(6) * 0.25 + total(7) * 0.25;
        let garrison = 2.0 * troops.min(3.0);
        let invasion = 3.8 * (troops - 2.0).max(0.0).min(lift).min(5.0);
        let expedition = 2.2 * transports.min((troops - 2.0).max(0.0) / 2.0).min(2.0);
        let military: f64 = (0..KINDS.len())
            .filter(|&i| KINDS[i].is_ship())
            .map(|i| total(i) * power[i])
            .sum();
        let goal = 2.2 + threat as f64 * 0.8;
        let defense = 3.0 * military.min(goal) + 0.5 * (military - goal).max(0.0);
        let screen = 1.2
            * total(3)
                .min((lift - (troops - 2.0).max(0.0).min(5.0)).max(0.0))
                .min(3.0);
        garrison * (1.0 + bias[4])
            + (invasion + expedition) * (1.0 + bias[2])
            + (defense + screen) * (1.0 + bias[3])
            - f64::from(cost(counts)) * 0.85 * (1.0 - bias[1])
    };
    let mut best_score = score(&[0; 9]);
    let mut best = None;
    let mut beam = vec![[0u8; 9]];
    let mut seen = BTreeSet::from([[0u8; 9]]);
    for _ in 0..capacity {
        let mut next = Vec::new();
        for counts in beam {
            for i in 0..KINDS.len() {
                if profiles[i].is_none()
                    || (KINDS[i] == Kind::WarSun && !state.production.war_sun.contains(&seat))
                    || (KINDS[i] == Kind::Infantry && arborec_warfare)
                    || limit(KINDS[i]).is_some_and(|n| deployed[i] + usize::from(counts[i]) >= n)
                {
                    continue;
                }
                let mut candidate = counts;
                candidate[i] += 1;
                if !seen.insert(candidate) || cost(&candidate) > budget {
                    continue;
                }
                let added_fleet: usize = (0..KINDS.len())
                    .filter(|&j| KINDS[j].is_ship() && KINDS[j] != Kind::Fighter)
                    .map(|j| usize::from(candidate[j]))
                    .sum();
                if fleet + added_fleet > usize::from(state.fleet_limit(seat)) {
                    continue;
                }
                let value = score(&candidate);
                next.push((value, candidate));
                if value <= best_score + 1e-9 {
                    continue;
                }
                let price = cost(&candidate).min(u32::from(u16::MAX)) as u16;
                let pay = payment(state, seat, price, false, &BTreeSet::new());
                let goods_value = state.trade_good_value(seat).max(1);
                let order = Order {
                    units: KINDS
                        .iter()
                        .copied()
                        .zip(candidate)
                        .filter(|(_, n)| *n > 0)
                        .map(|(k, n)| (k, u16::from(n)))
                        .collect(),
                    planet: Some(planet.to_owned()),
                    pay_planets: pay.planets,
                    trade_goods: u32::from(pay.goods).div_ceil(goods_value) as u16,
                    ..Order::default()
                };
                if state.quote_production(seat, site, &order).is_ok() {
                    best_score = value;
                    best = Some(order);
                }
            }
        }
        next.sort_by(|a, b| b.0.total_cmp(&a.0).then_with(|| b.1.cmp(&a.1)));
        next.truncate(WIDTH);
        beam = next.into_iter().map(|(_, counts)| counts).collect();
        if beam.is_empty() {
            break;
        }
    }
    best.map(|order| (order, best_score - score(&[0; 9])))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{board::Board, catalog};
    use std::path::PathBuf;

    #[test]
    fn builds_a_valid_fleet_when_resources_are_available() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .to_owned();
        let resources = root.join("assets/source/asyncti4/src/main/resources");
        if !resources.exists() {
            return;
        }
        let board = Board::from_json(
            &std::fs::read_to_string(root.join("maps/three_player.json")).unwrap(),
        )
        .unwrap();
        let mut state = catalog::load_tactical(&board, &resources).unwrap();
        let (site, planet) = state
            .units
            .values()
            .find_map(|u| match &u.location {
                Location::Planet { system, planet }
                    if u.owner == 0 && u.kind == Kind::SpaceDock =>
                {
                    Some((*system, planet.clone()))
                }
                _ => None,
            })
            .unwrap();
        state.active = Some((0, site));
        state.production.trade_goods.insert(0, 10);
        let (order, _) = plan(&state, 0, site, &planet, false, [0.0; 7]).unwrap();
        assert!(order.units.keys().any(|k| k.is_ship()));
        assert!(state.quote_production(0, site, &order).is_ok());
    }
}
