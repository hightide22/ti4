//! Tactical movement state, independent of rendering. Special faction effects
//! are supplied by the rules layer when constructing movement capabilities.
use crate::{board::Board, hex::Hex};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

pub type Seat = usize;
pub type UnitId = u64;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Kind {
    Carrier,
    Cruiser,
    Destroyer,
    Dreadnought,
    Fighter,
    Flagship,
    WarSun,
    Infantry,
    Mech,
    Pds,
    SpaceDock,
}

impl Kind {
    pub fn is_ship(self) -> bool {
        matches!(
            self,
            Self::Carrier
                | Self::Cruiser
                | Self::Destroyer
                | Self::Dreadnought
                | Self::Fighter
                | Self::Flagship
                | Self::WarSun
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Location {
    Space(Hex),
    Planet { system: Hex, planet: String },
    Cargo { carrier: UnitId },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Unit {
    pub id: UnitId,
    pub owner: Seat,
    pub kind: Kind,
    pub location: Location,
    pub move_value: u8,
    pub capacity: u8,
    pub capacity_used: u8,
    pub damaged: bool,
    pub combat_hits_on: u8,
    pub combat_dice: u8,
    pub sustain: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Terrain {
    pub asteroid: bool,
    pub supernova: bool,
    pub nebula: bool,
    pub gravity_rift: bool,
    pub wormholes: BTreeSet<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PlanetInfo {
    pub trait_name: Option<String>,
    pub legendary: bool,
    pub attachments: u8,
    pub blocked: bool,
    #[serde(default)]
    pub blocked_by_exploration: bool,
    #[serde(default)]
    pub tomb_of_emphidia: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Abilities {
    pub antimass: bool,
    pub light_wave: bool,
    pub gravity_drive: bool,
    pub pass_supernova: bool,
    pub ignore_nebula: bool,
    pub exit_activated: bool,
    pub slipstream: bool,
    pub quantum_entanglement: bool,
    pub enter_supernova: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct TacticalEffects {
    pub dominus_orb: bool,
    pub played: BTreeSet<String>,
    pub flank_speed: bool,
    pub ignore_anomalies: bool,
    pub lost_star_chart: bool,
    pub silence_origin: Option<Hex>,
    pub solar_flare: bool,
    pub war_machine: bool,
    pub hacan_hero: bool,
    pub special_production: bool,
    #[serde(default)]
    pub production_window: bool,
    pub blitz: bool,
    pub bunker: BTreeSet<Seat>,
    pub disabled_pds: BTreeSet<Seat>,
    pub ignore_planetary_shield: Option<Seat>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TacticalState {
    pub units: BTreeMap<UnitId, Unit>,
    #[serde(with = "crate::serde_pairs")]
    pub tokens: BTreeMap<Hex, BTreeSet<Seat>>,
    pub reserves: BTreeMap<Seat, u8>,
    #[serde(with = "crate::serde_pairs")]
    pub terrain: BTreeMap<Hex, Terrain>,
    pub frontier: BTreeSet<Hex>,
    /// System pairs connected by printed hyperlanes.
    #[serde(default)]
    pub hyperlane_links: BTreeSet<(Hex, Hex)>,
    #[serde(default)]
    pub home_systems: BTreeSet<Hex>,
    #[serde(default, with = "crate::serde_pairs")]
    pub home_owners: BTreeMap<Hex, Seat>,
    #[serde(with = "crate::serde_pairs")]
    pub planets: BTreeMap<Hex, BTreeSet<String>>,
    #[serde(with = "crate::serde_pairs")]
    pub planet_info: BTreeMap<(Hex, String), PlanetInfo>,
    #[serde(with = "crate::serde_pairs")]
    pub planet_owners: BTreeMap<(Hex, String), Seat>,
    pub production: crate::production::Economy,
    pub technology: crate::technology::Research,
    #[serde(default)]
    pub conventions_of_war: bool,
    #[serde(default)]
    pub enforced_travel_ban: bool,
    #[serde(default)]
    pub wormhole_reconstruction: bool,
    #[serde(default)]
    pub nexus_sovereignty: bool,
    #[serde(default)]
    pub shared_research: bool,
    #[serde(default)]
    pub regulated_conscription: bool,
    #[serde(default)]
    pub articles_of_war: bool,
    #[serde(default)]
    pub unlimited_pds: bool,
    #[serde(default)]
    pub publicized_schematics: bool,
    #[serde(default)]
    pub prophecy_owner: Option<Seat>,
    #[serde(default)]
    pub nomad_hero_active: BTreeSet<Seat>,
    #[serde(default)]
    pub letnev_hero_active: BTreeSet<Seat>,
    #[serde(default)]
    pub titans_hero_planet: Option<(Hex, String)>,
    pub(crate) active: Option<(Seat, Hex)>,
    #[serde(default)]
    pub(crate) effects: TacticalEffects,
    #[serde(default)]
    pub(crate) combat_cards_version: u8,
}

#[derive(Debug)]
pub struct Activation {
    owner: Seat,
    target: Hex,
    before: TacticalState,
    moved: BTreeSet<UnitId>,
    resolving: bool,
    invasion_cards_open: bool,
    ceasefire: Option<usize>,
    foresight_checked: bool,
    movement_agent_checked: bool,
    experimental_checked: bool,
    irreversible: bool,
    fleet_check: bool,
}

impl TacticalState {
    /// Hel-Titans are ground forces as well as structures. They cannot be transported.
    pub fn is_ground_force(&self, unit: &Unit) -> bool {
        matches!(unit.kind, Kind::Infantry | Kind::Mech)
            || (unit.kind == Kind::Pds
                && self
                    .technology
                    .factions
                    .get(&unit.owner)
                    .is_some_and(|f| f == "titans"))
    }

    pub fn can_sustain(&self, unit: &Unit) -> bool {
        unit.sustain && !unit.damaged && !(self.publicized_schematics && unit.kind == Kind::WarSun)
    }

    /// Whether a player's units occupy a system, including transported units.
    pub fn has_units_in(&self, seat: Seat, system: Hex) -> bool {
        self.units.values().any(|unit| {
            if unit.owner != seat {
                return false;
            }
            let location = match unit.location {
                Location::Cargo { carrier } => self.units.get(&carrier).map(|u| &u.location),
                _ => Some(&unit.location),
            };
            matches!(location, Some(Location::Space(h) | Location::Planet { system: h, .. }) if *h == system)
        })
    }

    pub fn new(reserves: BTreeMap<Seat, u8>) -> Self {
        Self {
            units: BTreeMap::new(),
            tokens: BTreeMap::new(),
            reserves,
            terrain: BTreeMap::new(),
            frontier: BTreeSet::new(),
            hyperlane_links: BTreeSet::new(),
            home_systems: BTreeSet::new(),
            home_owners: BTreeMap::new(),
            planets: BTreeMap::new(),
            planet_info: BTreeMap::new(),
            planet_owners: BTreeMap::new(),
            production: Default::default(),
            technology: Default::default(),
            conventions_of_war: false,
            enforced_travel_ban: false,
            wormhole_reconstruction: false,
            nexus_sovereignty: false,
            shared_research: false,
            regulated_conscription: false,
            articles_of_war: false,
            unlimited_pds: false,
            publicized_schematics: false,
            prophecy_owner: None,
            nomad_hero_active: BTreeSet::new(),
            letnev_hero_active: BTreeSet::new(),
            titans_hero_planet: None,
            active: None,
            effects: TacticalEffects::default(),
            combat_cards_version: 1,
        }
    }

    pub fn geometrically_adjacent(&self, a: Hex, b: Hex) -> bool {
        a.neighbors().contains(&b) || self.hyperlane_links.contains(&(a.min(b), a.max(b)))
    }

    pub(crate) fn active_at(&self, owner: Seat, target: Hex) -> bool {
        self.active == Some((owner, target))
    }

    pub fn activate(
        &mut self,
        board: &Board,
        owner: Seat,
        target: Hex,
    ) -> Result<Activation, &'static str> {
        if self.active.is_some() {
            return Err("Finish the current activation first");
        }
        if board.get(target).is_none_or(|t| !t.hyperlanes.is_empty()) {
            return Err("Unknown system");
        }
        if self.tokens.get(&target).is_some_and(|s| s.contains(&owner)) {
            return Err("System already activated");
        }
        if self.reserves.get(&owner).copied().unwrap_or(0) == 0 {
            return Err("No tactical tokens");
        }
        let before = self.clone();
        *self.reserves.get_mut(&owner).unwrap() -= 1;
        self.tokens.entry(target).or_default().insert(owner);
        self.active = Some((owner, target));
        Ok(Activation {
            owner,
            target,
            before,
            moved: BTreeSet::new(),
            resolving: false,
            invasion_cards_open: false,
            ceasefire: None,
            foresight_checked: false,
            movement_agent_checked: false,
            experimental_checked: false,
            irreversible: false,
            fleet_check: false,
        })
    }

    fn terrain_at(&self, hex: Hex) -> Terrain {
        self.terrain.get(&hex).cloned().unwrap_or_default()
    }

    /// Land selected ground forces on one planet. Control is resolved separately
    /// if opposing ground forces are present.
    pub fn land(
        &mut self,
        activation: &Activation,
        planet: &str,
        units: &[UnitId],
    ) -> Result<(), &'static str> {
        self.land_at(activation.owner, activation.target, planet, units, false)
    }

    pub(crate) fn land_at(
        &mut self,
        owner: Seat,
        target: Hex,
        planet: &str,
        units: &[UnitId],
        custodians_removed: bool,
    ) -> Result<(), &'static str> {
        if self.active != Some((owner, target)) {
            return Err("Activation is not current");
        }
        if planet == "mr" && !custodians_removed {
            return Err("Resolve custodians before landing");
        }
        if !self
            .planets
            .get(&target)
            .is_some_and(|p| p.contains(planet))
        {
            return Err("Unknown planet");
        }
        if self
            .planet_info
            .get(&(target, planet.into()))
            .is_some_and(|p| p.blocked)
        {
            return Err("Planet is blocked");
        }
        let mut unique = BTreeSet::new();
        for id in units {
            let unit = self.units.get(id).ok_or("Unknown unit")?;
            if !unique.insert(*id)
                || unit.owner != owner
                || !matches!(unit.kind, Kind::Infantry | Kind::Mech)
            {
                return Err("Invalid landing unit");
            }
            let Location::Cargo { carrier } = unit.location else {
                return Err("Unit is not transported");
            };
            if !self
                .units
                .get(&carrier)
                .is_some_and(|c| c.location == Location::Space(target))
            {
                return Err("Carrier is not in the active system");
            }
        }
        for id in units {
            self.units.get_mut(id).unwrap().location = Location::Planet {
                system: target,
                planet: planet.into(),
            };
        }
        Ok(())
    }

    /// Claim a planet only after all hostile ground forces have been removed.
    pub fn claim(&mut self, activation: &Activation, planet: &str) -> Result<(), &'static str> {
        if self.active != Some((activation.owner, activation.target)) {
            return Err("Activation is not current");
        }
        if !self
            .planets
            .get(&activation.target)
            .is_some_and(|p| p.contains(planet))
        {
            return Err("Unknown planet");
        }
        if self
            .planet_info
            .get(&(activation.target, planet.into()))
            .is_some_and(|p| p.blocked)
        {
            return Err("Planet is blocked");
        }
        let mut friendly = false;
        for u in self.units.values() {
            if matches!(&u.location, Location::Planet { system, planet: p } if *system == activation.target && p == planet)
                && self.is_ground_force(u)
            {
                if u.owner != activation.owner {
                    return Err("Hostile ground forces remain");
                }
                friendly = true;
            }
        }
        if !friendly {
            return Err("No ground forces on planet");
        }
        let key = (activation.target, planet.to_owned());
        let assimilate = self
            .technology
            .factions
            .get(&activation.owner)
            .is_some_and(|f| f == "l1z1x")
            && self.planet_owners.get(&key) != Some(&activation.owner);
        let structures: Vec<_> = self.units.values().filter(|u| {
            u.owner != activation.owner && matches!(u.kind, Kind::Pds | Kind::SpaceDock)
                && matches!(&u.location, Location::Planet { system, planet: p } if *system == activation.target && p == planet)
        }).map(|u| (u.id, u.kind)).collect();
        // Assimilate replaces each structure for which the L1Z1X have plastic.
        if assimilate && !structures.is_empty() {
            let mut next = self.clone();
            for (id, kind) in structures {
                next.units.remove(&id);
                if !crate::production::limit(kind).is_some_and(|max| {
                    next.units
                        .values()
                        .filter(|u| u.owner == activation.owner && u.kind == kind)
                        .count()
                        >= max
                }) {
                    crate::game::Game::place_unit(
                        &mut next,
                        activation.owner,
                        kind,
                        Location::Planet {
                            system: activation.target,
                            planet: planet.into(),
                        },
                    )?;
                }
            }
            *self = next;
        } else {
            for (id, _) in structures {
                self.units.remove(&id);
            }
        }
        self.planet_owners
            .insert((activation.target, planet.into()), activation.owner);
        Ok(())
    }

    pub(crate) fn adjacent(&self, board: &Board, hex: Hex) -> Vec<Hex> {
        let mut result: Vec<_> = board.neighbors(hex).map(|t| t.position).collect();
        let holes = self.terrain_at(hex).wormholes;
        if !holes.is_empty() {
            for tile in board.tiles() {
                if tile.position != hex
                    && !result.contains(&tile.position)
                    && self.wormholes_connected(&holes, &self.terrain_at(tile.position).wormholes)
                {
                    result.push(tile.position);
                }
            }
        }
        result
    }

    pub(crate) fn wormholes_connected(
        &self,
        first: &BTreeSet<String>,
        second: &BTreeSet<String>,
    ) -> bool {
        !first.is_disjoint(second)
            || ((self.wormhole_reconstruction || self.effects.lost_star_chart)
                && (first.contains("ALPHA") || first.contains("BETA"))
                && (second.contains("ALPHA") || second.contains("BETA")))
    }

    pub(crate) fn movement_adjacent(
        &self,
        board: &Board,
        hex: Hex,
        owner: Seat,
        quantum_entanglement: bool,
    ) -> Vec<Hex> {
        let mut result = self.base_movement_adjacent(board, hex, owner);
        let holes = self.movement_wormholes(board, hex, owner);
        if quantum_entanglement && (holes.contains("ALPHA") || holes.contains("BETA")) {
            for tile in board.tiles() {
                let other = self.movement_wormholes(board, tile.position, owner);
                if tile.position != hex
                    && !result.contains(&tile.position)
                    && (other.contains("ALPHA") || other.contains("BETA"))
                {
                    result.push(tile.position);
                }
            }
        }
        result
    }

    fn base_movement_adjacent(&self, board: &Board, hex: Hex, owner: Seat) -> Vec<Hex> {
        let mut result: Vec<_> = board.neighbors(hex).map(|t| t.position).collect();
        let holes = self.movement_wormholes(board, hex, owner);
        for tile in board.tiles() {
            if tile.position == hex || result.contains(&tile.position) {
                continue;
            }
            let other = self.movement_wormholes(board, tile.position, owner);
            let travel_ban = self.enforced_travel_ban
                && !self.wormhole_reconstruction
                && !self.effects.lost_star_chart;
            let connected = if travel_ban {
                holes
                    .intersection(&other)
                    .any(|w| w != "ALPHA" && w != "BETA")
            } else {
                self.wormholes_connected(&holes, &other)
            };
            if connected {
                result.push(tile.position);
            }
        }
        result
    }

    fn movement_wormholes(&self, board: &Board, hex: Hex, owner: Seat) -> BTreeSet<String> {
        let mut holes = self.terrain_at(hex).wormholes;
        if self.nexus_sovereignty
            && !self
                .technology
                .factions
                .get(&owner)
                .is_some_and(|f| f == "creuss")
            && board
                .get(hex)
                .is_some_and(|t| matches!(t.id.as_str(), "82" | "82a" | "82b"))
        {
            holes.remove("ALPHA");
            holes.remove("BETA");
        }
        holes
    }

    /// Returns a shortest legal route, including both endpoints. Rift bonus is
    /// at most one; Gravity Drive is an optional additional movement point.
    pub fn route(
        &self,
        board: &Board,
        id: UnitId,
        target: Hex,
        abilities: &Abilities,
        use_gravity_drive: bool,
    ) -> Option<Vec<Hex>> {
        let unit = self.units.get(&id)?;
        let Location::Space(origin) = unit.location else {
            return None;
        };
        if !unit.kind.is_ship()
            || unit.move_value == 0
            || origin == target
            || board.get(origin).is_none_or(|t| !t.hyperlanes.is_empty())
            || board.get(target).is_none_or(|t| !t.hyperlanes.is_empty())
            || (!abilities.exit_activated
                && !(self.effects.dominus_orb && self.active.is_some_and(|(s, _)| s == unit.owner))
                && !(unit.kind == Kind::Flagship && self.nomad_hero_active.contains(&unit.owner))
                && self
                    .tokens
                    .get(&origin)
                    .is_some_and(|s| s.contains(&unit.owner)))
            || (use_gravity_drive && !abilities.gravity_drive)
        {
            return None;
        }
        let start_terrain = self.terrain_at(origin);
        let active_effects = self.active.is_some_and(|(owner, _)| owner == unit.owner);
        let ignore_anomalies = active_effects && self.effects.ignore_anomalies;
        let base = if start_terrain.nebula && !abilities.ignore_nebula && !ignore_anomalies {
            1
        } else {
            unit.move_value as usize
        };
        let start_holes = self.movement_wormholes(board, origin, unit.owner);
        let slipstream = abilities.slipstream
            && (board.get(origin).is_some_and(|t| t.id == "51")
                || start_holes.contains("ALPHA")
                || start_holes.contains("BETA"));
        let budget = base
            + usize::from(use_gravity_drive)
            + usize::from(slipstream)
            + usize::from(active_effects && self.effects.flank_speed);
        let start_rift = start_terrain.gravity_rift && !ignore_anomalies;
        let mut queue = VecDeque::from([(vec![origin], start_rift)]);
        let mut seen = BTreeSet::from([(origin, start_rift)]);
        while let Some((path, rift)) = queue.pop_front() {
            if path.len() - 1 >= budget + usize::from(rift) {
                continue;
            }
            let current = *path.last()?;
            for next in
                self.movement_adjacent(board, current, unit.owner, abilities.quantum_entanglement)
            {
                let terrain = self.terrain_at(next);
                if !ignore_anomalies
                    && ((terrain.supernova
                        && if next == target {
                            !abilities.enter_supernova
                        } else {
                            !abilities.pass_supernova
                        })
                        || (terrain.asteroid && !abilities.antimass))
                {
                    continue;
                }
                let mut next_path = path.clone();
                next_path.push(next);
                if next == target {
                    return Some(next_path);
                }
                let enemy = self.units.values().any(|u| {
                    u.owner != unit.owner && u.kind.is_ship() && u.location == Location::Space(next)
                });
                if (enemy
                    && !abilities.light_wave
                    && !(active_effects && self.effects.silence_origin == Some(origin)))
                    || (terrain.nebula
                        && !abilities.ignore_nebula
                        && !self.shared_research
                        && !ignore_anomalies)
                {
                    continue;
                }
                let next_rift = rift || (terrain.gravity_rift && !ignore_anomalies);
                if seen.insert((next, next_rift)) {
                    queue.push_back((next_path, next_rift));
                }
            }
        }
        None
    }

    /// Move a ship with explicitly assigned cargo. Validate the whole request
    /// before mutating state; existing cargo travels with its carrier.
    pub fn move_ship(
        &mut self,
        board: &Board,
        activation: &mut Activation,
        ship: UnitId,
        passengers: &[UnitId],
        abilities: &Abilities,
        gravity_drive: bool,
    ) -> Result<Vec<Hex>, &'static str> {
        if self.active != Some((activation.owner, activation.target)) {
            return Err("Activation is not current");
        }
        if activation.movement_blocked() {
            return Err("Ceasefire prevents movement into the active system");
        }
        let unit = self.units.get(&ship).ok_or("Unknown ship")?;
        if unit.owner != activation.owner || activation.moved.contains(&ship) {
            return Err("Ship unavailable");
        }
        let Location::Space(_) = unit.location else {
            return Err("Ship is not in space");
        };
        let capacity = u16::from(unit.capacity);
        let path = self
            .route(board, ship, activation.target, abilities, gravity_drive)
            .ok_or("No legal route")?;
        let mut used: u16 = self
            .units
            .values()
            .filter(|u| u.location == Location::Cargo { carrier: ship })
            .map(|u| u16::from(u.capacity_used))
            .sum();
        let mut unique = BTreeSet::new();
        for &id in passengers {
            let cargo = self.units.get(&id).ok_or("Unknown passenger")?;
            if id == ship
                || !unique.insert(id)
                || cargo.owner != activation.owner
                || activation.moved.contains(&id)
                || !matches!(cargo.kind, Kind::Fighter | Kind::Infantry | Kind::Mech)
            {
                return Err("Invalid passenger");
            }
            let pickup = match &cargo.location {
                Location::Space(p) | Location::Planet { system: p, .. } => Some(*p),
                Location::Cargo { carrier } if *carrier == ship => None,
                Location::Cargo { .. } => return Err("Passenger is on another carrier"),
            };
            if let Some(position) = pickup {
                if !path.contains(&position) {
                    return Err("Passenger is not on the route");
                }
                if position != activation.target
                    && !self.effects.dominus_orb
                    && !(unit.kind == Kind::Flagship
                        && self.nomad_hero_active.contains(&unit.owner))
                    && self
                        .tokens
                        .get(&position)
                        .is_some_and(|s| s.contains(&activation.owner))
                {
                    return Err("Cannot pick up units from an activated system");
                }
            }
            if cargo.location != (Location::Cargo { carrier: ship }) {
                used += u16::from(cargo.capacity_used);
            }
        }
        if used > capacity {
            return Err("Capacity exceeded");
        }
        self.units.get_mut(&ship).unwrap().location = Location::Space(activation.target);
        activation.moved.insert(ship);
        for &id in passengers {
            let passenger = self.units.get_mut(&id).unwrap();
            passenger.location = if passenger.kind == Kind::Fighter {
                Location::Space(activation.target)
            } else {
                Location::Cargo { carrier: ship }
            };
            activation.moved.insert(id);
        }
        Ok(path)
    }
}

impl Activation {
    pub(crate) fn require_fleet_check(&mut self) {
        self.fleet_check = true;
    }

    pub(crate) fn ensure_activation_fleet(
        &mut self,
        state: &TacticalState,
    ) -> Result<(), &'static str> {
        if self.fleet_check && state.fleet_violation().is_some() {
            return Err("Return excess ships before continuing");
        }
        self.fleet_check = false;
        Ok(())
    }
    pub(crate) fn lock_cancel(&mut self) {
        self.irreversible = true;
    }

    pub fn can_cancel(&self) -> bool {
        !self.irreversible
    }

    pub(crate) fn forget_moved(&mut self, id: UnitId) {
        self.moved.remove(&id);
    }
    pub(crate) fn check_foresight(&mut self) -> bool {
        if self.foresight_checked {
            return false;
        }
        self.foresight_checked = true;
        self.moved.iter().any(|id| {
            self.before.units.get(id).is_some_and(|u| {
                u.owner == self.owner
                    && u.kind.is_ship()
                    && matches!(u.location, Location::Space(h) if h != self.target)
            })
        })
    }
    pub(crate) fn check_movement_agent(&mut self) -> bool {
        if self.movement_agent_checked {
            return false;
        }
        self.movement_agent_checked = true;
        self.moved.iter().any(|id| {
            self.before.units.get(id).is_some_and(|u| {
                u.owner == self.owner
                    && u.kind.is_ship()
                    && matches!(u.location, Location::Space(h) if h != self.target)
            })
        })
    }
    pub(crate) fn check_experimental(&mut self) -> bool {
        if self.experimental_checked {
            return false;
        }
        self.experimental_checked = true;
        self.moved.iter().any(|id| {
            self.before.units.get(id).is_some_and(|u| {
                u.owner == self.owner
                    && u.kind.is_ship()
                    && matches!(u.location, Location::Space(h) if h != self.target)
            })
        })
    }
    pub fn movement_blocked(&self) -> bool {
        self.ceasefire.is_some()
    }
    pub(crate) fn block_movement(&mut self, index: usize) {
        self.ceasefire = Some(index);
    }
    pub(crate) fn ceasefire_note(&self) -> Option<usize> {
        self.ceasefire
    }
    pub(crate) fn had_units(&self, seat: Seat) -> bool {
        self.before.has_units_in(seat, self.target)
    }
    pub(crate) fn invasion_cards_open(&self) -> bool {
        self.invasion_cards_open
    }
    pub fn begin_invasion_cards(&mut self) {
        self.invasion_cards_open = true;
    }
    pub fn end_invasion_cards(&mut self) {
        self.invasion_cards_open = false;
    }
    pub(crate) fn can_play_activation_card(&self) -> bool {
        self.moved.is_empty() && !self.resolving
    }
    pub fn begin_resolution(&mut self) {
        self.resolving = true;
    }
    pub fn target(&self) -> Hex {
        self.target
    }
    pub fn owner(&self) -> Seat {
        self.owner
    }
    pub fn newly_controlled(&self, state: &TacticalState) -> Vec<(Hex, String)> {
        state
            .planet_owners
            .iter()
            .filter(|(key, &owner)| {
                owner == self.owner
                    && key.0 == self.target
                    && !self.before.planet_owners.contains_key(*key)
            })
            .map(|(key, _)| key.clone())
            .collect()
    }
    /// Planets gained from either neutral space or another player.
    pub fn gained_control(&self, state: &TacticalState) -> Vec<(Hex, String)> {
        state
            .planet_owners
            .iter()
            .filter(|(key, &owner)| {
                owner == self.owner
                    && key.0 == self.target
                    && self.before.planet_owners.get(*key) != Some(&owner)
            })
            .map(|(key, _)| key.clone())
            .collect()
    }
    pub fn cancel(self, state: &mut TacticalState) {
        *state = self.before;
    }
    pub fn finish(self, state: &mut TacticalState) {
        state.active = None;
        state.effects = TacticalEffects::default();
    }
}
