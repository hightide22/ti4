//! Public objective requirements. Spending is validated by the game controller
//! so a planet or token cannot pay for two requirements.
use crate::{
    board::Board,
    hex::Hex,
    tactical::{Kind, Location, Seat, TacticalState, Unit},
};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Cost {
    pub resources: u16,
    pub influence: u16,
    pub goods: u16,
    pub commands: u8,
}

pub(crate) fn system(state: &TacticalState, unit: &Unit) -> Option<Hex> {
    match &unit.location {
        Location::Space(h) | Location::Planet { system: h, .. } => Some(*h),
        Location::Cargo { carrier } => state.units.get(carrier).and_then(|u| match u.location {
            Location::Space(h) | Location::Planet { system: h, .. } => Some(h),
            _ => None,
        }),
    }
}

pub(crate) fn adjacent(state: &TacticalState, a: Hex, b: Hex) -> bool {
    a == b
        || a.neighbors().contains(&b)
        || match (state.terrain.get(&a), state.terrain.get(&b)) {
            (Some(x), Some(y)) => {
                x.wormholes.iter().any(|w| y.wormholes.contains(w))
                    || (x.wormholes.contains("ALPHA") && y.wormholes.contains("BETA"))
                    || (x.wormholes.contains("BETA") && y.wormholes.contains("ALPHA"))
            }
            _ => false,
        }
}

/// Return the cost when the board requirement is satisfied. Unknown
/// objectives are unavailable until their rules are implemented.
pub fn requirement(alias: &str, state: &TacticalState, board: &Board, seat: Seat) -> Option<Cost> {
    let mut homes: Vec<_> = board.tiles().filter(|t| t.faction.is_some()).collect();
    homes.sort_by_key(|t| t.position);
    let home = homes.get(seat)?.position;
    let ghost_home = homes
        .iter()
        .position(|t| t.faction.as_deref() == Some("ghost"))
        .and_then(|_| board.tiles().find(|t| t.id == "51").map(|t| t.position));
    let home = if homes[seat].faction.as_deref() == Some("ghost") {
        ghost_home.unwrap_or(home)
    } else {
        home
    };
    let home_systems: BTreeSet<_> = homes.iter().map(|t| t.position).chain(ghost_home).collect();
    let planets: Vec<_> = state
        .planet_owners
        .iter()
        .filter(|(_, &s)| s == seat)
        .map(|(k, _)| k)
        .collect();
    let units: Vec<_> = state.units.values().filter(|u| u.owner == seat).collect();
    let ships: Vec<_> = units.iter().copied().filter(|u| u.kind.is_ship()).collect();
    let occupied: BTreeSet<_> = units.iter().filter_map(|u| system(state, u)).collect();
    let structures: Vec<_> = units
        .iter()
        .copied()
        .filter(|u| matches!(u.kind, Kind::Pds | Kind::SpaceDock))
        .collect();
    let outside = planets
        .iter()
        .filter(|(h, _)| !home_systems.contains(h))
        .count();
    let specialties = planets
        .iter()
        .filter(|k| state.technology.specialties.contains_key(*k))
        .count();
    let attachments = planets
        .iter()
        .filter(|k| state.planet_info.get(*k).is_some_and(|p| p.attachments > 0))
        .count();
    let mut traits = BTreeMap::<&str, usize>::new();
    for key in &planets {
        if let Some(name) = state
            .planet_info
            .get(*key)
            .and_then(|p| p.trait_name.as_deref())
        {
            *traits.entry(name).or_default() += 1;
        }
    }
    let mut colors = BTreeMap::<&str, usize>::new();
    let mut upgrades = BTreeSet::new();
    if let Some(owned) = state.technology.owned.get(&seat) {
        for card in owned
            .iter()
            .filter_map(|id| state.technology.catalog.cards.get(id))
        {
            if card.is_upgrade() {
                // A copied faction upgrade and its generic counterpart upgrade the same unit.
                if let Some(upgrade) = state
                    .technology
                    .catalog
                    .upgrades
                    .iter()
                    .find(|u| u.technology == card.alias)
                {
                    upgrades.insert(upgrade.kind);
                }
            } else {
                for color in &card.types {
                    *colors.entry(color).or_default() += 1;
                }
            }
        }
    }
    let color_count = |n| {
        ["PROPULSION", "BIOTIC", "WARFARE", "CYBERNETIC"]
            .iter()
            .filter(|c| colors.get(**c).copied().unwrap_or(0) >= n)
            .count()
    };
    let mecatol = board.tiles().find(|t| t.id == "18").map(|t| t.position);
    let special = |h: Hex| {
        Some(h) == mecatol
            || state
                .terrain
                .get(&h)
                .is_some_and(|t| t.asteroid || t.supernova || t.nebula || t.gravity_rift)
            || state
                .planet_info
                .iter()
                .any(|((p, _), info)| *p == h && info.legendary)
    };
    let edge = |h: Hex| h.neighbors().iter().any(|n| board.get(*n).is_none()) && h != home;
    let fleet_max = ships
        .iter()
        .filter(|u| u.kind != Kind::Fighter)
        .filter_map(|u| system(state, u))
        .fold(BTreeMap::<Hex, usize>::new(), |mut m, h| {
            *m.entry(h).or_default() += 1;
            m
        })
        .values()
        .copied()
        .max()
        .unwrap_or(0);
    let structure_planets: BTreeSet<_> = structures
        .iter()
        .filter_map(|u| match &u.location {
            Location::Planet { system, planet } if *system != home => {
                Some((*system, planet.clone()))
            }
            _ => None,
        })
        .collect();
    let ok = match alias {
        "corner" => traits.values().any(|&n| n >= 4),
        "unify_colonies" => traits.values().any(|&n| n >= 6),
        "develop" => upgrades.len() >= 2,
        "revolutionize" => upgrades.len() >= 3,
        "diversify" => color_count(2) >= 2,
        "master_science" => color_count(2) >= 4,
        "expand_borders" => outside >= 6,
        "subdue" => outside >= 11,
        "research_outposts" => specialties >= 3,
        "brain_trust" => specialties >= 5,
        "intimidate" => mecatol.is_some_and(|m| {
            ships
                .iter()
                .filter_map(|u| system(state, u))
                .filter(|h| *h != m && h.neighbors().contains(&m))
                .collect::<BTreeSet<_>>()
                .len()
                >= 2
        }),
        "build_defenses" => structures.len() >= 4,
        "massive_cities" => structures.len() >= 7,
        "lost_outposts" => attachments >= 2,
        "ancient_monuments" => attachments >= 3,
        "engineer_marvel" => ships
            .iter()
            .any(|u| matches!(u.kind, Kind::Flagship | Kind::WarSun)),
        "deep_space" | "vast_territories" => {
            occupied
                .iter()
                .filter(|h| state.planets.get(h).is_none_or(|p| p.is_empty()))
                .count()
                >= if alias == "deep_space" { 3 } else { 5 }
        }
        "infrastructure" | "protect_border" => {
            structure_planets.len() >= if alias == "infrastructure" { 3 } else { 5 }
        }
        "make_history" | "become_legend" => {
            occupied.iter().filter(|&&h| special(h)).count()
                >= if alias == "make_history" { 2 } else { 4 }
        }
        "outer_rim" | "control_borderlands" => {
            occupied.iter().filter(|&&h| edge(h)).count()
                >= if alias == "outer_rim" { 3 } else { 5 }
        }
        "raise_fleet" => fleet_max >= 5,
        "command_armada" => fleet_max >= 8,
        "conquer" => planets
            .iter()
            .any(|(h, _)| *h != home && home_systems.contains(h)),
        "supremacy" => ships
            .iter()
            .filter(|u| matches!(u.kind, Kind::Flagship | Kind::WarSun))
            .filter_map(|u| system(state, u))
            .any(|h| Some(h) == mecatol || (h != home && home_systems.contains(&h))),
        "push_boundaries" | "distant_lands" => {
            if alias == "distant_lands" {
                homes
                    .iter()
                    .filter(|t| {
                        t.position != home
                            && planets.iter().any(|(h, _)| adjacent(state, *h, t.position))
                    })
                    .count()
                    >= 2
            } else {
                let neighbors: BTreeSet<_> = state
                    .planet_owners
                    .iter()
                    .filter(|(_, &s)| s != seat)
                    .filter(|((h, _), _)| occupied.iter().any(|&o| adjacent(state, o, *h)))
                    .map(|(_, &s)| s)
                    .chain(
                        state
                            .units
                            .values()
                            .filter(|u| u.owner != seat)
                            .filter(|u| {
                                system(state, u).is_some_and(|h| {
                                    occupied.iter().any(|&o| adjacent(state, o, h))
                                })
                            })
                            .map(|u| u.owner),
                    )
                    .collect();
                neighbors
                    .iter()
                    .filter(|&&other| {
                        state
                            .planet_owners
                            .values()
                            .filter(|&&s| s == other)
                            .count()
                            < planets.len()
                    })
                    .count()
                    >= 2
            }
        }
        _ => false,
    };
    let cost = match alias {
        "monument" => Cost {
            resources: 8,
            ..Cost::default()
        },
        "golden_age" => Cost {
            resources: 16,
            ..Cost::default()
        },
        "sway_council" => Cost {
            influence: 8,
            ..Cost::default()
        },
        "manipulate_law" => Cost {
            influence: 16,
            ..Cost::default()
        },
        "trade_routes" => Cost {
            goods: 5,
            ..Cost::default()
        },
        "centralize_trade" => Cost {
            goods: 10,
            ..Cost::default()
        },
        "lead" => Cost {
            commands: 3,
            ..Cost::default()
        },
        "galvanize" => Cost {
            commands: 6,
            ..Cost::default()
        },
        "amass_wealth" => Cost {
            resources: 3,
            influence: 3,
            goods: 3,
            commands: 0,
        },
        "vast_reserves" => Cost {
            resources: 6,
            influence: 6,
            goods: 6,
            commands: 0,
        },
        _ if ok => Cost::default(),
        _ => return None,
    };
    Some(cost)
}
