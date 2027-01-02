//! Status-phase secret objectives. Event objectives require a matching event.
use crate::{
    board::Board,
    objectives::{adjacent, system},
    tactical::{Kind, Location, Seat, TacticalState},
};
use std::collections::{BTreeMap, BTreeSet};

pub fn requirement(
    alias: &str,
    state: &TacticalState,
    board: &Board,
    seat: Seat,
    player_count: usize,
) -> Option<usize> {
    let units: Vec<_> = state.units.values().filter(|u| u.owner == seat).collect();
    let ships: Vec<_> = units.iter().copied().filter(|u| u.kind.is_ship()).collect();
    let planets: Vec<_> = state
        .planet_owners
        .iter()
        .filter(|(_, &o)| o == seat)
        .map(|(k, _)| k)
        .collect();
    let ship_systems: BTreeSet<_> = ships.iter().filter_map(|u| system(state, u)).collect();
    let count_kind = |kind| units.iter().filter(|u| u.kind == kind).count();
    let trait_count = |name| {
        planets
            .iter()
            .filter(|p| {
                state
                    .planet_info
                    .get(*p)
                    .and_then(|i| i.trait_name.as_deref())
                    == Some(name)
            })
            .count()
    };
    let mecatol = board.tiles().find(|t| t.id == "18").map(|t| t.position);
    let other_homes: Vec<_> = board
        .tiles()
        .filter(|t| {
            t.faction.is_some()
                && !state
                    .technology
                    .factions
                    .get(&seat)
                    .is_some_and(|f| t.faction.as_ref() == Some(f))
        })
        .map(|t| t.position)
        .collect();
    let ok = match alias {
        "ans" => {
            state
                .technology
                .owned
                .get(&seat)
                .into_iter()
                .flatten()
                .filter_map(|id| state.technology.catalog.cards.get(id))
                .filter(|t| t.faction.is_some() && !matches!(t.alias.as_str(), "vax" | "vay"))
                .count()
                >= 2
        }
        "btgk" => ["ALPHA", "BETA"].iter().all(|w| {
            ship_systems.iter().any(|h| {
                state
                    .terrain
                    .get(h)
                    .is_some_and(|t| t.wormholes.contains(*w))
            })
        }),
        "ctr" => ship_systems.len() >= 6,
        "csl" => state.units.values().any(|u| {
            u.owner != seat
                && u.kind == Kind::SpaceDock
                && system(state, u).is_some_and(|h| ship_systems.contains(&h))
        }),
        "eap" => count_kind(Kind::Pds) >= 4,
        "faa" => trait_count("CULTURAL") >= 4,
        "fsn" => true,
        "fwm" => count_kind(Kind::SpaceDock) >= 3,
        "gamf" => count_kind(Kind::Dreadnought) >= 5,
        "lsc" => {
            ship_systems
                .iter()
                .filter(|h| {
                    state.terrain.iter().any(|(n, t)| {
                        state.geometrically_adjacent(**h, *n) && {
                            t.asteroid || t.supernova || t.nebula || t.gravity_rift
                        }
                    })
                })
                .count()
                >= 3
        }
        "mlp" => ["PROPULSION", "BIOTIC", "WARFARE", "CYBERNETIC"]
            .iter()
            .any(|color| {
                state
                    .technology
                    .owned
                    .get(&seat)
                    .into_iter()
                    .flatten()
                    .filter_map(|id| state.technology.catalog.cards.get(id))
                    .filter(|t| !t.is_upgrade() && t.types.iter().any(|c| c == color))
                    .count()
                    >= 4
            }),
        "mrm" => trait_count("HAZARDOUS") >= 4,
        "mp" => trait_count("INDUSTRIAL") >= 4,
        "ose" => mecatol.is_some_and(|h| {
            planets.iter().any(|(p, _)| *p == h)
                && ships.iter().filter(|u| system(state, u) == Some(h)).count() >= 3
        }),
        "te" => ship_systems.iter().any(|h| {
            other_homes
                .iter()
                .any(|p| state.geometrically_adjacent(*h, *p))
        }),
        "dfat" => board.tiles().any(|t| {
            t.id.starts_with("82") && units.iter().any(|u| system(state, u) == Some(t.position))
        }),
        "eh" | "hrm" => {
            let values = if alias == "eh" {
                &state.production.influence
            } else {
                &state.production.resources
            };
            planets
                .iter()
                .map(|p| u32::from(*values.get(*p).unwrap_or(&0)))
                .sum::<u32>()
                .saturating_add(if state.technology.has(seat, "iihq") {
                    if alias == "eh" {
                        3
                    } else {
                        2
                    }
                } else {
                    0
                })
                >= 12
        }
        "fc" => {
            let occupied: BTreeSet<_> = units
                .iter()
                .filter_map(|u| system(state, u))
                .chain(planets.iter().map(|(h, _)| *h))
                .collect();
            let neighbors: BTreeSet<_> = state
                .planet_owners
                .iter()
                .filter(|(_, &o)| o != seat)
                .filter(|((h, _), _)| occupied.iter().any(|p| adjacent(state, *p, *h)))
                .map(|(_, &o)| o)
                .chain(
                    state
                        .units
                        .values()
                        .filter(|u| {
                            u.owner != seat
                                && system(state, u).is_some_and(|h| {
                                    occupied.iter().any(|p| adjacent(state, *p, h))
                                })
                        })
                        .map(|u| u.owner),
                )
                .collect();
            neighbors.len() + 1 >= player_count
        }
        "mtm" => {
            units
                .iter()
                .filter(|u| u.kind == Kind::Mech)
                .filter_map(|u| match &u.location {
                    Location::Planet { system, planet } => Some((*system, planet.clone())),
                    _ => None,
                })
                .collect::<BTreeSet<_>>()
                .len()
                >= 4
        }
        "otf" => units
            .iter()
            .filter(|u| state.is_ground_force(u))
            .filter_map(|u| match &u.location {
                Location::Planet { system, planet } => Some((*system, planet.clone())),
                _ => None,
            })
            .fold(BTreeMap::<_, usize>::new(), |mut counts, p| {
                *counts.entry(p).or_default() += 1;
                counts
            })
            .iter()
            .any(|((h, p), &n)| {
                n >= 9
                    && !units.iter().any(|u| {
                        u.kind == Kind::SpaceDock
                            && u.location
                                == (Location::Planet {
                                    system: *h,
                                    planet: p.clone(),
                                })
                    })
            }),
        "pem" => state
            .planets
            .keys()
            .any(|h| state.production_capacity(seat, *h) >= 8),
        "sai" => {
            state.technology.has(seat, "iihq")
                || planets
                    .iter()
                    .any(|p| state.planet_info.get(*p).is_some_and(|i| i.legendary))
        }
        "syc" => planets.iter().any(|(h, _)| {
            state
                .planet_owners
                .iter()
                .any(|((p, _), &o)| p == h && o != seat)
        }),
        _ => false,
    };
    ok.then_some(if alias == "fsn" { 5 } else { 0 })
}
