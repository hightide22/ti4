//! Read the same local component data used by the Python game.
use crate::{
    board::Board,
    production::{Ability, Production, Profile as BuildProfile},
    tactical::{Kind, Location, PlanetInfo, TacticalState, Terrain, Unit},
    technology::{Catalog as TechCatalog, Technology, Upgrade},
};
use serde::Deserialize;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct System {
    id: String,
    #[serde(default)]
    planets: Vec<String>,
    #[serde(default)]
    wormholes: Vec<String>,
    #[serde(default)]
    is_asteroid_field: bool,
    #[serde(default)]
    is_supernova: bool,
    #[serde(default)]
    is_nebula: bool,
    #[serde(default)]
    is_gravity_rift: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Planet {
    id: String,
    name: String,
    resources: u16,
    influence: u16,
    tech_specialties: Option<Vec<String>>,
    planet_type: Option<String>,
    legendary_ability_name: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Faction {
    alias: String,
    starting_fleet: String,
    #[serde(default)]
    units: Vec<String>,
    #[serde(default)]
    starting_tech: Vec<String>,
    commodities: u8,
}

pub fn load_faction_setup(resources: &Path) -> Result<Vec<crate::board::FactionSetup>, String> {
    let mut result = Vec::new();
    for file in ["base.json", "pok.json", "keleres.json"] {
        let entries: Vec<crate::board::FactionSetup> =
            read(&resources.join("data/factions").join(file))?;
        result.extend(entries);
    }
    result.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(result)
}

/// Load the player order and commodity limits used by the game controller.
pub fn load_players(board: &Board, resources: &Path) -> Result<Vec<(String, u8)>, String> {
    let mut factions = BTreeMap::new();
    for file in ["base.json", "pok.json", "keleres.json"] {
        let entries: Vec<Faction> = read(&resources.join("data/factions").join(file))?;
        for faction in entries {
            factions.insert(faction.alias, faction.commodities);
        }
    }
    let homes = board.homes();
    homes
        .into_iter()
        .map(|tile| {
            let alias = tile.faction.as_ref().unwrap();
            factions
                .get(alias)
                .map(|&limit| (alias.clone(), limit))
                .ok_or_else(|| format!("Unknown faction: {alias}"))
        })
        .collect()
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Profile {
    id: String,
    base_type: String,
    required_tech_id: Option<String>,
    faction: Option<String>,
    #[serde(default)]
    move_value: u8,
    #[serde(default)]
    capacity_value: u8,
    capacity_used: Option<u8>,
    combat_hits_on: Option<u8>,
    combat_die_count: Option<u8>,
    #[serde(default)]
    sustain_damage: bool,
    cost: Option<f64>,
    production_value: Option<serde_json::Value>,
    afb_hits_on: Option<u8>,
    afb_die_count: Option<u8>,
    bombard_hits_on: Option<u8>,
    bombard_die_count: Option<u8>,
    space_cannon_hits_on: Option<u8>,
    space_cannon_die_count: Option<u8>,
    #[serde(default)]
    deep_space_cannon: bool,
    #[serde(default)]
    planetary_shield: bool,
    #[serde(default)]
    disables_planetary_shield: bool,
    can_be_direct_hit: Option<bool>,
}

fn build_profile(p: &Profile, kind: Kind) -> BuildProfile {
    let fallback = match kind {
        Kind::Pds => 2,
        Kind::SpaceDock => 4,
        Kind::Flagship => 8,
        Kind::WarSun => 12,
        _ => 0,
    };
    let production = p.production_value.as_ref().and_then(|v| {
        if let Some(n) = v.as_u64() {
            return u16::try_from(n).ok().map(Production::Fixed);
        }
        let s = v.as_str()?;
        if let Some(n) = s.strip_prefix('+') {
            n.parse().ok().map(Production::PlanetPlus)
        } else {
            s.parse().ok().map(Production::Fixed)
        }
    });
    BuildProfile {
        cost_halves: (p.cost.unwrap_or(f64::from(fallback)) * 2.0).round() as u16,
        move_value: p.move_value,
        capacity: p.capacity_value,
        capacity_used: p.capacity_used.unwrap_or(1),
        combat_hits_on: p.combat_hits_on.unwrap_or(0),
        combat_dice: p.combat_die_count.unwrap_or(1),
        sustain: p.sustain_damage,
        production,
        barrage: p.afb_hits_on.map(|hits_on| Ability {
            hits_on,
            dice: p.afb_die_count.unwrap_or(1),
        }),
        bombardment: p.bombard_hits_on.map(|hits_on| Ability {
            hits_on,
            dice: p.bombard_die_count.unwrap_or(1),
        }),
        space_cannon: p.space_cannon_hits_on.map(|hits_on| Ability {
            hits_on,
            dice: p.space_cannon_die_count.unwrap_or(1),
        }),
        deep_space_cannon: p.deep_space_cannon,
        planetary_shield: p.planetary_shield,
        disables_planetary_shield: p.disables_planetary_shield,
        direct_hit_immune: p.can_be_direct_hit == Some(false),
    }
}

fn read<T: serde::de::DeserializeOwned>(path: &Path) -> Result<T, String> {
    let data = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    serde_json::from_str(&data).map_err(|e| format!("{}: {e}", path.display()))
}

fn kind(code: &str) -> Option<Kind> {
    Some(match code {
        "cv" => Kind::Carrier,
        "ca" | "cr" => Kind::Cruiser,
        "dd" => Kind::Destroyer,
        "dn" => Kind::Dreadnought,
        "ff" => Kind::Fighter,
        "fs" => Kind::Flagship,
        "ws" => Kind::WarSun,
        "inf" => Kind::Infantry,
        "mech" => Kind::Mech,
        "pds" => Kind::Pds,
        "sd" => Kind::SpaceDock,
        _ => return None,
    })
}

fn base_name(kind: Kind) -> &'static str {
    match kind {
        Kind::Carrier => "carrier",
        Kind::Cruiser => "cruiser",
        Kind::Destroyer => "destroyer",
        Kind::Dreadnought => "dreadnought",
        Kind::Fighter => "fighter",
        Kind::Flagship => "flagship",
        Kind::WarSun => "warsun",
        Kind::Infantry => "infantry",
        Kind::Mech => "mech",
        Kind::Pds => "pds",
        Kind::SpaceDock => "spacedock",
    }
}

fn kind_from_name(name: &str) -> Option<Kind> {
    [
        Kind::Carrier,
        Kind::Cruiser,
        Kind::Destroyer,
        Kind::Dreadnought,
        Kind::Fighter,
        Kind::Flagship,
        Kind::WarSun,
        Kind::Infantry,
        Kind::Mech,
        Kind::Pds,
        Kind::SpaceDock,
    ]
    .into_iter()
    .find(|&k| base_name(k) == name)
}

/// Restore static planet metadata omitted by older versions of the catalog reader.
pub fn migrate_planet_metadata(
    state: &mut TacticalState,
    board: &Board,
    resources: &Path,
) -> Result<(), String> {
    let fresh = load_tactical(board, resources)?;
    for (key, info) in &mut state.planet_info {
        if let Some(original) = fresh.planet_info.get(key) {
            if info.trait_name.is_none() {
                info.trait_name = original.trait_name.clone();
            }
            info.legendary |= original.legendary;
        }
    }
    for (key, specialties) in fresh.technology.specialties {
        state
            .technology
            .specialties
            .entry(key)
            .or_insert(specialties);
    }
    Ok(())
}

/// Populate combat abilities in saves created before these fields were stored.
pub fn migrate_combat_profiles(
    state: &mut TacticalState,
    board: &Board,
    resources: &Path,
) -> Result<(), String> {
    if state
        .production
        .profiles
        .iter()
        .any(|((_, kind), p)| *kind == Kind::Pds && p.space_cannon.is_some() && p.planetary_shield)
        && state.combat_cards_version >= 1
    {
        return Ok(());
    }
    let fresh = load_tactical(board, resources)?;
    for (&(seat, kind), profile) in &mut state.production.profiles {
        let faction = state
            .technology
            .factions
            .get(&seat)
            .map(String::as_str)
            .unwrap_or("");
        let upgrade = fresh
            .technology
            .catalog
            .upgrades
            .iter()
            .filter(|u| {
                u.kind == kind
                    && state
                        .technology
                        .owned
                        .get(&seat)
                        .is_some_and(|owned| owned.contains(&u.technology))
                    && crate::technology::faction_matches(faction, u.faction.as_deref())
            })
            .max_by_key(|u| u.faction.is_some());
        if let Some(source) = upgrade
            .map(|u| &u.profile)
            .or_else(|| fresh.production.profiles.get(&(seat, kind)))
        {
            profile.barrage = source.barrage;
            profile.bombardment = source.bombardment;
            profile.space_cannon = source.space_cannon;
            profile.deep_space_cannon = source.deep_space_cannon;
            profile.planetary_shield = source.planetary_shield;
            profile.disables_planetary_shield = source.disables_planetary_shield;
            profile.direct_hit_immune = source.direct_hit_immune;
        }
    }
    state.technology.catalog = fresh.technology.catalog;
    state.combat_cards_version = 1;
    Ok(())
}

/// Seats are ordered by map coordinates. Unit IDs are deterministic for replay.
pub fn load_tactical(board: &Board, resources: &Path) -> Result<TacticalState, String> {
    let homes = board.homes();
    let mut state = TacticalState::new((0..homes.len()).map(|s| (s, 3)).collect());
    state.home_systems = board
        .tiles()
        .filter(|t| board.is_home_system(t.position))
        .map(|t| t.position)
        .collect();
    let mut systems = BTreeMap::new();
    for tile in board.tiles() {
        if !tile.hyperlanes.is_empty() {
            continue;
        }
        for neighbor in board.neighbors(tile.position) {
            if !tile.position.neighbors().contains(&neighbor.position) {
                state.hyperlane_links.insert((
                    tile.position.min(neighbor.position),
                    tile.position.max(neighbor.position),
                ));
            }
        }
        if !tile.id.chars().all(|c| c.is_ascii_alphanumeric()) {
            return Err("Invalid system ID".into());
        }
        let system: System = read(&resources.join("systems").join(format!("{}.json", tile.id)))?;
        let planets = if system.id == "82a" {
            vec!["mallice".to_owned()]
        } else {
            system.planets.clone()
        };
        if planets.is_empty() {
            state.frontier.insert(tile.position);
        }
        for id in &planets {
            if id.contains("..")
                || !id
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.'))
            {
                return Err("Invalid planet ID".into());
            }
            let planet: Planet = read(&resources.join("planets").join(format!("{id}.json")))?;
            state.planet_info.insert(
                (tile.position, id.clone()),
                PlanetInfo {
                    trait_name: planet.planet_type,
                    legendary: planet.legendary_ability_name.is_some(),
                    attachments: 0,
                    blocked: false,
                    ..Default::default()
                },
            );
            state
                .production
                .resources
                .insert((tile.position, id.clone()), planet.resources);
            state
                .production
                .influence
                .insert((tile.position, id.clone()), planet.influence);
            if let Some(specialties) = planet.tech_specialties {
                state
                    .technology
                    .specialties
                    .insert((tile.position, id.clone()), specialties);
            }
        }
        state
            .planets
            .insert(tile.position, planets.into_iter().collect());
        state.terrain.insert(
            tile.position,
            Terrain {
                asteroid: system.is_asteroid_field,
                supernova: system.is_supernova,
                nebula: system.is_nebula,
                gravity_rift: system.is_gravity_rift,
                wormholes: system
                    .wormholes
                    .iter()
                    .map(|s| s.to_uppercase())
                    .collect::<BTreeSet<_>>(),
            },
        );
        systems.insert(tile.position, system);
    }
    if !board.starting_fleets() {
        return Ok(state);
    }
    let mut factions = BTreeMap::new();
    for file in ["base.json", "pok.json", "keleres.json"] {
        let entries: Vec<Faction> = read(&resources.join("data/factions").join(file))?;
        for faction in entries {
            factions.insert(faction.alias.clone(), faction);
        }
    }
    let mut profiles = BTreeMap::new();
    for file in ["baseUnits.json", "pok.json", "keleres.json"] {
        let entries: Vec<Profile> = read(&resources.join("data/units").join(file))?;
        for profile in entries {
            profiles.insert(profile.id.clone(), profile);
        }
    }
    let technologies: Vec<Technology> = read(&resources.join("data/technologies/pok.json"))?;
    let upgrades = profiles
        .values()
        .filter_map(|p| {
            Some(Upgrade {
                technology: p.required_tech_id.clone()?,
                faction: p.faction.clone(),
                kind: kind_from_name(&p.base_type)?,
                profile: build_profile(p, kind_from_name(&p.base_type)?),
            })
        })
        .collect();
    state.technology.catalog = std::sync::Arc::new(TechCatalog::new(technologies, upgrades));
    let mut next_id = 1;
    for (seat, tile) in homes.into_iter().enumerate() {
        let alias = tile.faction.as_ref().unwrap();
        let faction = factions
            .get(alias)
            .ok_or_else(|| format!("Unknown faction: {alias}"))?;
        state.technology.factions.insert(seat, alias.clone());
        state
            .technology
            .owned
            .insert(seat, faction.starting_tech.iter().cloned().collect());
        state.production.fleet_supply.insert(seat, 3);
        state
            .production
            .trade_goods
            .insert(seat, u16::from(alias.starts_with("keleres")));
        if alias == "muaat" || faction.starting_tech.iter().any(|t| t == "ws") {
            state.production.war_sun.insert(seat);
        }
        if faction.starting_tech.iter().any(|t| t == "st") {
            state.production.sarween.insert(seat);
        }
        for kind in [
            Kind::Carrier,
            Kind::Cruiser,
            Kind::Destroyer,
            Kind::Dreadnought,
            Kind::Fighter,
            Kind::Flagship,
            Kind::WarSun,
            Kind::Infantry,
            Kind::Mech,
            Kind::Pds,
            Kind::SpaceDock,
        ] {
            if let Some(profile) = faction
                .units
                .iter()
                .filter_map(|id| profiles.get(id))
                .find(|p| p.base_type == base_name(kind))
                .or_else(|| profiles.get(base_name(kind)))
            {
                state
                    .production
                    .profiles
                    .insert((seat, kind), build_profile(profile, kind));
            }
        }
        let home = if alias == "ghost" {
            systems
                .iter()
                .find(|(_, s)| s.id == "51")
                .map(|(h, _)| *h)
                .ok_or("Missing Creuss home")?
        } else {
            tile.position
        };
        let system = &systems[&home];
        state.home_owners.insert(home, seat);
        for planet in &system.planets {
            state.planet_owners.insert((home, planet.clone()), seat);
        }
        let mut planets = Vec::new();
        for id in &system.planets {
            if id.contains("..")
                || !id
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.'))
            {
                return Err("Invalid planet ID".into());
            }
            planets.push(read::<Planet>(
                &resources.join("planets").join(format!("{id}.json")),
            )?);
        }
        let mut infantry_index = 0;
        for item in faction.starting_fleet.split(',') {
            let mut parts = item.split_whitespace();
            let first = parts.next().ok_or("Empty starting fleet entry")?;
            let (count, code) = match first.parse::<usize>() {
                Ok(n) => (n, parts.next().ok_or("Missing unit code")?),
                Err(_) => (1, first),
            };
            let kind = kind(code).ok_or_else(|| format!("Unknown unit code: {code}"))?;
            let prefix = parts.next().unwrap_or("").to_lowercase();
            let prefix = match prefix.as_str() {
                "at" => "archon tau",
                "ar" => "archon ren",
                p => p,
            };
            let profile = faction
                .units
                .iter()
                .filter_map(|id| profiles.get(id))
                .find(|p| p.base_type == base_name(kind))
                .or_else(|| profiles.get(base_name(kind)))
                .ok_or_else(|| format!("Missing profile for {}", base_name(kind)))?;
            for _ in 0..count {
                let location = if kind.is_ship() || (alias == "saar" && kind == Kind::SpaceDock) {
                    Location::Space(home)
                } else {
                    let planet =
                        if prefix.is_empty() && kind == Kind::Infantry && !planets.is_empty() {
                            let p = &planets[infantry_index % planets.len()];
                            infantry_index += 1;
                            p
                        } else {
                            let matches: Vec<_> = planets
                                .iter()
                                .filter(|p| {
                                    p.id.to_lowercase().starts_with(prefix)
                                        || p.name.to_lowercase().starts_with(prefix)
                                })
                                .collect();
                            if prefix.is_empty() || matches.len() != 1 {
                                return Err(format!("Ambiguous planet: {prefix}"));
                            }
                            matches[0]
                        };
                    Location::Planet {
                        system: home,
                        planet: planet.id.clone(),
                    }
                };
                state.units.insert(
                    next_id,
                    Unit {
                        id: next_id,
                        owner: seat,
                        kind,
                        location,
                        move_value: profile.move_value,
                        capacity: profile.capacity_value,
                        capacity_used: profile.capacity_used.unwrap_or(1),
                        damaged: false,
                        combat_hits_on: profile.combat_hits_on.unwrap_or(0),
                        combat_dice: profile.combat_die_count.unwrap_or(1),
                        sustain: profile.sustain_damage,
                    },
                );
                next_id += 1;
            }
        }
    }
    Ok(state)
}
