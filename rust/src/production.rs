//! Base tactical production. Orders are validated in full before payment or
//! unit placement. Faction and technology effects can extend the quote step.
use crate::{
    hex::Hex,
    tactical::{Kind, Location, Seat, TacticalState, Unit},
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub enum Production {
    Fixed(u16),
    PlanetPlus(u16),
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub struct Ability {
    pub hits_on: u8,
    pub dice: u8,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Profile {
    pub cost_halves: u16,
    pub move_value: u8,
    pub capacity: u8,
    pub capacity_used: u8,
    pub combat_hits_on: u8,
    pub combat_dice: u8,
    pub sustain: bool,
    pub production: Option<Production>,
    #[serde(default)]
    pub barrage: Option<Ability>,
    #[serde(default)]
    pub bombardment: Option<Ability>,
    #[serde(default)]
    pub space_cannon: Option<Ability>,
    #[serde(default)]
    pub deep_space_cannon: bool,
    #[serde(default)]
    pub planetary_shield: bool,
    #[serde(default)]
    pub disables_planetary_shield: bool,
    #[serde(default)]
    pub direct_hit_immune: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Economy {
    #[serde(with = "crate::serde_pairs")]
    pub profiles: BTreeMap<(Seat, Kind), Profile>,
    #[serde(with = "crate::serde_pairs")]
    pub resources: BTreeMap<(Hex, String), u16>,
    #[serde(with = "crate::serde_pairs")]
    pub influence: BTreeMap<(Hex, String), u16>,
    pub exhausted: BTreeSet<(Seat, String)>,
    pub trade_goods: BTreeMap<Seat, u16>,
    #[serde(default)]
    pub trade_good_events: Vec<Seat>,
    pub fleet_supply: BTreeMap<Seat, u16>,
    pub war_sun: BTreeSet<Seat>,
    pub sarween: BTreeSet<Seat>,
    #[serde(default)]
    pub combined_planet_values: BTreeSet<Seat>,
}

impl Economy {
    /// Spend a planet's value for one purpose. Political Data Nexus combines
    /// its printed values without changing production capacity or other traits.
    pub fn planet_value(&self, seat: Seat, planet: &(Hex, String), influence: bool) -> Option<u16> {
        if self.combined_planet_values.contains(&seat) {
            Some(
                self.resources
                    .get(planet)?
                    .saturating_add(*self.influence.get(planet)?),
            )
        } else if influence {
            self.influence.get(planet).copied()
        } else {
            self.resources.get(planet).copied()
        }
    }

    /// Record each gain separately for abilities that react to trade goods.
    pub fn gain_trade_goods(&mut self, seat: Seat, amount: u16) {
        if amount > 0 {
            *self.trade_goods.entry(seat).or_default() += amount;
            self.trade_good_events.push(seat);
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Order {
    pub units: BTreeMap<Kind, u16>,
    pub planet: Option<String>,
    pub pay_planets: BTreeSet<String>,
    pub trade_goods: u16,
    /// Commodities authorized by Xander for this production payment.
    #[serde(default)]
    pub xander: u16,
    #[serde(default)]
    pub hacan_hero: bool,
    /// Optional destinations for individual ground forces during special production.
    #[serde(default)]
    pub ground_placements: Vec<(Kind, Option<String>, u16)>,
}

impl Order {
    pub(crate) fn ground_destinations(&self, kind: Kind) -> Vec<Option<String>> {
        if self.ground_placements.is_empty() {
            return vec![
                self.planet.clone();
                usize::from(self.units.get(&kind).copied().unwrap_or(0))
            ];
        }
        self.ground_placements
            .iter()
            .filter(|(k, _, _)| *k == kind)
            .flat_map(|(_, p, n)| std::iter::repeat_n(p.clone(), usize::from(*n)))
            .collect()
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Quote {
    pub capacity: u16,
    pub count: u16,
    pub cost: u16,
    pub payment: u16,
}

pub(crate) fn limit(kind: Kind) -> Option<usize> {
    Some(match kind {
        Kind::Carrier => 4,
        Kind::Cruiser | Kind::Destroyer => 8,
        Kind::Dreadnought => 5,
        Kind::Flagship => 1,
        Kind::WarSun => 2,
        Kind::Mech => 4,
        Kind::Pds => 6,
        Kind::SpaceDock => 3,
        Kind::Fighter | Kind::Infantry => return None,
    })
}

impl TacticalState {
    /// Custodia Vigilia is a card in the Keleres play area, outside the map.
    pub const CUSTODIA: &'static str = "custodia";

    pub fn payment_planets(&self, seat: Seat) -> Vec<String> {
        let mut planets: Vec<_> = self
            .planet_owners
            .iter()
            .filter(|(_, &owner)| owner == seat)
            .map(|(key, _)| key.1.clone())
            .collect();
        if self.technology.has(seat, "iihq") {
            planets.push(Self::CUSTODIA.into());
        }
        planets
    }

    pub fn payment_planet_value(&self, seat: Seat, planet: &str, influence: bool) -> Option<u16> {
        if planet == Self::CUSTODIA && self.technology.has(seat, "iihq") {
            return Some(if self.production.combined_planet_values.contains(&seat) {
                5
            } else if influence {
                3
            } else {
                2
            });
        }
        self.planet_owners
            .iter()
            .find_map(|(key, &owner)| (owner == seat && key.1 == planet).then_some(key))
            .and_then(|key| self.production.planet_value(seat, key, influence))
    }

    /// The legendary ability grants production and space cannon to Mecatol Rex.
    pub fn custodia_mecatol(&self, seat: Seat) -> Option<Hex> {
        if !self.technology.has(seat, "iihq") {
            return None;
        }
        self.planet_owners
            .iter()
            .find_map(|((system, planet), &owner)| {
                (owner == seat && planet == "mr").then_some(*system)
            })
    }

    /// Resource or influence value of each trade good when spending it.
    pub fn trade_good_value(&self, owner: Seat) -> u32 {
        if self.technology.has(owner, "mc") {
            2
        } else {
            1
        }
    }

    /// Number of hits canceled by a use of SUSTAIN DAMAGE.
    pub fn sustain_hits(&self, owner: Seat) -> u32 {
        if self.technology.has(owner, "nes") {
            2
        } else {
            1
        }
    }
    /// The number of non-fighter ships permitted in each system.
    pub fn fleet_limit(&self, owner: Seat) -> u16 {
        if self.letnev_hero_active.contains(&owner) {
            return u16::MAX;
        }
        let tokens = self
            .production
            .fleet_supply
            .get(&owner)
            .copied()
            .unwrap_or(0);
        let armada = self
            .technology
            .factions
            .get(&owner)
            .is_some_and(|f| f == "letnev");
        tokens.saturating_add(if armada { 2 } else { 0 })
    }

    /// Find the first system that needs ships returned to reinforcements.
    pub fn fleet_violation(&self) -> Option<(Seat, Hex, Vec<u64>)> {
        let mut fleets: BTreeMap<(Seat, Hex), Vec<u64>> = BTreeMap::new();
        for unit in self.units.values().filter(|u| {
            u.kind.is_ship()
                && u.kind != Kind::Fighter
                && self.production.fleet_supply.contains_key(&u.owner)
        }) {
            if let Location::Space(system) = unit.location {
                fleets
                    .entry((unit.owner, system))
                    .or_default()
                    .push(unit.id);
            }
        }
        fleets.into_iter().find_map(|((owner, system), ships)| {
            (ships.len() > usize::from(self.fleet_limit(owner))).then_some((owner, system, ships))
        })
    }

    /// Return one chosen ship to reinforcements and preserve cargo where capacity permits.
    pub fn return_fleet_ship(
        &mut self,
        owner: Seat,
        system: Hex,
        ship: u64,
    ) -> Result<(), &'static str> {
        let ships: Vec<_> = self
            .units
            .values()
            .filter(|u| {
                u.owner == owner
                    && u.kind.is_ship()
                    && u.kind != Kind::Fighter
                    && u.location == Location::Space(system)
            })
            .map(|u| u.id)
            .collect();
        if ships.len() <= usize::from(self.fleet_limit(owner)) || !ships.contains(&ship) {
            return Err("Choose a ship in a system exceeding the fleet limit");
        }
        self.return_ships(owner, &[ship])
    }

    /// Return ships together, relocating cargo to remaining capacity in each system.
    pub(crate) fn return_ships(&mut self, owner: Seat, ships: &[u64]) -> Result<(), &'static str> {
        let selected: BTreeSet<_> = ships.iter().copied().collect();
        if selected.len() != ships.len()
            || selected.is_empty()
            || selected.iter().any(|id| {
                !self.units.get(id).is_some_and(|u| {
                    u.owner == owner
                        && u.kind.is_ship()
                        && u.kind != Kind::Fighter
                        && matches!(u.location, Location::Space(_))
                })
            })
        {
            return Err("Choose distinct non-fighter ships you control");
        }
        let systems: BTreeSet<_> = selected
            .iter()
            .filter_map(|id| match self.units[id].location {
                Location::Space(h) => Some(h),
                _ => None,
            })
            .collect();
        for system in systems {
            let removed: BTreeSet<_> = selected
                .iter()
                .copied()
                .filter(|id| self.units[id].location == Location::Space(system))
                .collect();
            let cargo: Vec<_> = self
                .units
                .values()
                .filter_map(|u| match u.location {
                    Location::Cargo { carrier } if removed.contains(&carrier) => {
                        Some((u.id, u.capacity_used))
                    }
                    _ => None,
                })
                .collect();
            for id in &removed {
                self.units.remove(id);
            }
            let ships: Vec<_> = self
                .units
                .values()
                .filter(|u| {
                    u.owner == owner
                        && u.kind.is_ship()
                        && u.location == Location::Space(system)
                        && u.capacity > 0
                })
                .map(|u| u.id)
                .collect();
            let mut free: Vec<_> = ships
                .into_iter()
                .filter_map(|id| {
                    let capacity = u16::from(self.units[&id].capacity);
                    let used: u16 = self
                        .units
                        .values()
                        .filter(|u| u.location == (Location::Cargo { carrier: id }))
                        .map(|u| u16::from(u.capacity_used))
                        .sum();
                    (capacity > 0).then_some((id, capacity.saturating_sub(used)))
                })
                .collect();
            for (id, used) in cargo {
                if let Some((carrier, capacity)) =
                    free.iter_mut().find(|(_, n)| *n >= u16::from(used))
                {
                    *capacity -= u16::from(used);
                    self.units.get_mut(&id).unwrap().location =
                        Location::Cargo { carrier: *carrier };
                } else {
                    self.units.remove(&id);
                }
            }
            let capacity: u16 = free.iter().map(|(_, n)| *n).sum();
            let fighters: Vec<_> = self
                .units
                .values()
                .filter(|u| {
                    u.owner == owner
                        && u.kind == Kind::Fighter
                        && u.location == Location::Space(system)
                })
                .map(|u| (u.id, u.capacity_used))
                .collect();
            let mut used = 0u16;
            for (id, amount) in fighters {
                if used + u16::from(amount) > capacity {
                    self.units.remove(&id);
                } else {
                    used += u16::from(amount);
                }
            }
        }
        Ok(())
    }

    pub fn production_capacity(&self, owner: Seat, target: Hex) -> u16 {
        let mut base: u16 = self
            .units
            .values()
            .filter(|u| u.owner == owner)
            .filter_map(|u| {
                let profile = self.production.profiles.get(&(owner, u.kind))?;
                let production = profile.production?;
                if u.kind == Kind::SpaceDock && u.location == Location::Space(target) {
                    return match production {
                        Production::Fixed(n) => Some(n),
                        _ => None,
                    };
                }
                let Location::Planet { system, ref planet } = u.location else {
                    return None;
                };
                if system != target
                    || self.planet_owners.get(&(system, planet.clone())) != Some(&owner)
                {
                    return None;
                }
                match production {
                    Production::Fixed(n) => Some(n),
                    Production::PlanetPlus(n) => self
                        .production
                        .resources
                        .get(&(system, planet.clone()))
                        .map(|r| r + n),
                }
            })
            .sum();
        if self.custodia_mecatol(owner) == Some(target) {
            base = base.saturating_add(3);
        }
        if self.technology.has(owner, "mr")
            && self.terrain.get(&target).is_some_and(|t| t.supernova)
            && self.has_units_in(owner, target)
        {
            base = base.saturating_add(5);
        }
        if base > 0 && self.active_at(owner, target) && self.effects.war_machine {
            base.saturating_add(4)
        } else {
            base
        }
    }

    pub fn quote_production(
        &self,
        owner: Seat,
        target: Hex,
        order: &Order,
    ) -> Result<Quote, &'static str> {
        if order.hacan_hero && !self.effects.hacan_hero {
            return Err("Hacan hero is not available for this production");
        }
        if order.hacan_hero
            && (order.trade_goods != 0 || order.xander != 0 || !order.pay_planets.is_empty())
        {
            return Err("Free production does not require payment");
        }
        if !self.effects.special_production && !self.active_at(owner, target) {
            return Err("System is not active for this player");
        }
        let capacity = if self.effects.special_production {
            u16::MAX
        } else {
            self.production_capacity(owner, target)
        };
        if capacity == 0 {
            return Err("No production site");
        }
        let count: u32 = order.units.values().map(|&n| u32::from(n)).sum();
        if count == 0 || count > u32::from(capacity) {
            return Err("Invalid production count");
        }
        let blocked = self
            .units
            .values()
            .any(|u| u.owner != owner && u.kind.is_ship() && u.location == Location::Space(target));
        let mut halves = 0u32;
        for (&kind, &quantity) in &order.units {
            if quantity == 0 {
                continue;
            }
            if matches!(kind, Kind::Pds | Kind::SpaceDock) {
                return Err("Structures require construction");
            }
            if kind == Kind::WarSun && !self.production.war_sun.contains(&owner) {
                return Err("War Sun technology required");
            }
            if blocked && kind.is_ship() {
                return Err("Enemy ships block ship production");
            }
            let profile = self
                .production
                .profiles
                .get(&(owner, kind))
                .ok_or("Missing unit profile")?;
            if matches!(kind, Kind::Fighter | Kind::Infantry) && profile.cost_halves == 1 {
                let purchases = if self.regulated_conscription {
                    u32::from(quantity)
                } else {
                    (u32::from(quantity) + 1) / 2
                };
                halves += purchases * 2;
            } else {
                halves += u32::from(profile.cost_halves) * u32::from(quantity);
            }
            if let Some(max) = limit(kind) {
                let deployed = self
                    .units
                    .values()
                    .filter(|u| u.owner == owner && u.kind == kind)
                    .count();
                if deployed + usize::from(quantity) > max {
                    return Err("Plastic supply exceeded");
                }
            }
        }
        if !order.ground_placements.is_empty() {
            if !(self.effects.special_production || self.effects.production_window)
                || order
                    .ground_placements
                    .iter()
                    .any(|(k, _, _)| !matches!(k, Kind::Infantry | Kind::Mech))
            {
                return Err("Invalid ground placements");
            }
            for kind in [Kind::Infantry, Kind::Mech] {
                if order.ground_destinations(kind).len()
                    != usize::from(order.units.get(&kind).copied().unwrap_or(0))
                {
                    return Err("Ground placement count does not match production");
                }
            }
        }
        if self.effects.special_production || self.effects.production_window {
            for kind in [Kind::Infantry, Kind::Mech] {
                for planet in order.ground_destinations(kind).into_iter().flatten() {
                    if self.planet_owners.get(&(target, planet.clone())) != Some(&owner)
                        || self
                            .planet_info
                            .get(&(target, planet))
                            .is_some_and(|p| p.blocked)
                    {
                        return Err("Invalid ground destination");
                    }
                }
            }
        } else if [Kind::Infantry, Kind::Mech]
            .iter()
            .any(|k| order.units.get(k).copied().unwrap_or(0) > 0)
        {
            if let Some(planet) = &order.planet {
                if self.planet_owners.get(&(target, planet.clone())) != Some(&owner) {
                    return Err("Planet is not controlled");
                }
                if self
                    .planet_info
                    .get(&(target, planet.clone()))
                    .is_some_and(|p| p.blocked)
                {
                    return Err("Planet is blocked");
                }
            } else if !self.effects.special_production {
                return Err("Choose a planet for infantry");
            }
        }
        if self
            .technology
            .factions
            .get(&owner)
            .is_some_and(|f| f == "arborec")
            && !self.effects.special_production
            && !self.effects.production_window
        {
            let infantry = u16::from(order.units.get(&Kind::Infantry).copied().unwrap_or(0));
            if infantry > 0 {
                let mut ground_capacity = 0u16;
                let mut producer_on_planet = false;
                let mut dock_on_planet = false;
                for unit in self.units.values().filter(|u| u.owner == owner) {
                    let Location::Planet { system, ref planet } = unit.location else {
                        continue;
                    };
                    if system != target
                        || self.planet_owners.get(&(system, planet.clone())) != Some(&owner)
                    {
                        continue;
                    }
                    if unit.kind == Kind::SpaceDock && order.planet.as_ref() == Some(planet) {
                        dock_on_planet = true;
                    }
                    if matches!(unit.kind, Kind::Infantry | Kind::Mech) {
                        if let Some(production) = self
                            .production
                            .profiles
                            .get(&(owner, unit.kind))
                            .and_then(|p| p.production)
                        {
                            let value = match production {
                                Production::Fixed(n) => n,
                                Production::PlanetPlus(n) => self
                                    .production
                                    .resources
                                    .get(&(system, planet.clone()))
                                    .copied()
                                    .unwrap_or(0)
                                    .saturating_add(n),
                            };
                            ground_capacity = ground_capacity.saturating_add(value);
                            producer_on_planet |= order.planet.as_ref() == Some(planet);
                        }
                    }
                }
                if infantry > ground_capacity
                    || (!producer_on_planet && !(dock_on_planet && count > u32::from(infantry)))
                {
                    return Err("Arborec space docks cannot produce infantry");
                }
            }
        }
        if order.units.get(&Kind::Infantry).copied().unwrap_or(0) > 0 {
            let mut areas = BTreeSet::new();
            for unit in self
                .units
                .values()
                .filter(|u| u.owner == owner && u.kind == Kind::Infantry)
            {
                match &unit.location {
                    Location::Planet { system, planet } => {
                        areas.insert((*system, Some(planet.clone())));
                    }
                    Location::Space(system) => {
                        areas.insert((*system, None));
                    }
                    Location::Cargo { carrier } => {
                        if let Some(Unit {
                            location: Location::Space(system),
                            ..
                        }) = self.units.get(carrier)
                        {
                            areas.insert((*system, None));
                        }
                    }
                }
            }
            for planet in order.ground_destinations(Kind::Infantry) {
                areas.insert((target, planet));
            }
            if areas.len() > 12 {
                return Err("Infantry anchors exceeded");
            }
        }
        if order.units.get(&Kind::Fighter).copied().unwrap_or(0) > 0 {
            let mut areas = BTreeSet::from([target]);
            for unit in self
                .units
                .values()
                .filter(|u| u.owner == owner && u.kind == Kind::Fighter)
            {
                match &unit.location {
                    Location::Space(system) => {
                        areas.insert(*system);
                    }
                    Location::Cargo { carrier } => {
                        if let Some(Unit {
                            location: Location::Space(system),
                            ..
                        }) = self.units.get(carrier)
                        {
                            areas.insert(*system);
                        }
                    }
                    _ => {}
                }
            }
            if areas.len() > 10 {
                return Err("Fighter anchors exceeded");
            }
        }
        let cost = if order.hacan_hero {
            0
        } else {
            ((halves + 1) / 2)
                .saturating_sub(u32::from(
                    !self.effects.special_production && self.production.sarween.contains(&owner),
                ))
                .saturating_sub(u32::from(
                    !self.effects.special_production && self.effects.war_machine,
                ))
        };
        if order.trade_goods
            > self
                .production
                .trade_goods
                .get(&owner)
                .copied()
                .unwrap_or(0)
        {
            return Err("Not enough trade goods");
        }
        let mut payment = u32::from(order.trade_goods) * self.trade_good_value(owner);
        for planet in &order.pay_planets {
            if self.production.exhausted.contains(&(owner, planet.clone())) {
                return Err("Planet already exhausted");
            }
            let value = self
                .payment_planet_value(owner, planet, false)
                .ok_or("Cannot spend this planet")?;
            payment += u32::from(value);
        }
        if payment < cost || cost > u32::from(u16::MAX) || payment > u32::from(u16::MAX) {
            return Err("Insufficient payment");
        }
        let fleet = self
            .units
            .values()
            .filter(|u| {
                u.owner == owner
                    && u.kind.is_ship()
                    && u.kind != Kind::Fighter
                    && u.location == Location::Space(target)
            })
            .count();
        let added: usize = order
            .units
            .iter()
            .filter(|(k, _)| k.is_ship() && **k != Kind::Fighter)
            .map(|(_, n)| usize::from(*n))
            .sum();
        if fleet + added > usize::from(self.fleet_limit(owner)) {
            return Err("Fleet supply exceeded");
        }
        let mut space: u32 = self
            .units
            .values()
            .filter(|u| {
                u.owner == owner && u.kind.is_ship() && u.location == Location::Space(target)
            })
            .map(|u| u32::from(u.capacity))
            .sum();
        let mut cargo: u32 = self
            .units
            .values()
            .filter(|u| u.owner == owner)
            .filter_map(|u| match u.location {
                Location::Space(h)
                    if h == target
                        && (u.kind == Kind::Fighter
                            || matches!(u.kind, Kind::Infantry | Kind::Mech)) =>
                {
                    Some(u32::from(u.capacity_used))
                }
                Location::Cargo { carrier }
                    if self
                        .units
                        .get(&carrier)
                        .is_some_and(|c| c.location == Location::Space(target)) =>
                {
                    Some(u32::from(u.capacity_used))
                }
                _ => None,
            })
            .sum();
        for (&kind, &n) in &order.units {
            if n == 0 {
                continue;
            }
            let p = self
                .production
                .profiles
                .get(&(owner, kind))
                .ok_or("Missing unit profile")?;
            if kind == Kind::Fighter {
                cargo += u32::from(n) * u32::from(p.capacity_used);
            } else if (self.effects.special_production || self.effects.production_window)
                && matches!(kind, Kind::Infantry | Kind::Mech)
            {
                cargo += order
                    .ground_destinations(kind)
                    .iter()
                    .filter(|p| p.is_none())
                    .count() as u32
                    * u32::from(p.capacity_used);
            } else if kind.is_ship() {
                space += u32::from(n) * u32::from(p.capacity);
            }
        }
        if cargo > space {
            return Err("Transport capacity exceeded");
        }
        Ok(Quote {
            capacity,
            count: count as u16,
            cost: cost as u16,
            payment: payment as u16,
        })
    }

    pub fn produce(
        &mut self,
        owner: Seat,
        target: Hex,
        order: &Order,
    ) -> Result<Vec<u64>, &'static str> {
        if order.xander != 0 {
            return Err("Xander payment requires game authorization");
        }
        self.quote_production(owner, target, order)?;
        let last = self.units.keys().next_back().copied().unwrap_or(0);
        let total: u64 = order.units.values().map(|&n| u64::from(n)).sum();
        last.checked_add(total).ok_or("Unit ID exhausted")?;
        let mut next = last + 1;
        let mut created = Vec::new();
        for (&kind, &count) in &order.units {
            if count == 0 {
                continue;
            }
            let p = &self.production.profiles[&(owner, kind)];
            let destinations = if matches!(kind, Kind::Infantry | Kind::Mech) {
                order.ground_destinations(kind)
            } else {
                Vec::new()
            };
            for index in 0..count {
                let location = if matches!(kind, Kind::Infantry | Kind::Mech)
                    && (self.effects.special_production || self.effects.production_window)
                    && destinations[usize::from(index)].is_none()
                {
                    Location::Space(target)
                } else if kind == Kind::Infantry || kind == Kind::Mech {
                    Location::Planet {
                        system: target,
                        planet: destinations[usize::from(index)]
                            .clone()
                            .ok_or("Choose a planet for ground forces")?,
                    }
                } else {
                    Location::Space(target)
                };
                self.units.insert(
                    next,
                    Unit {
                        id: next,
                        owner,
                        kind,
                        location,
                        move_value: p.move_value,
                        capacity: p.capacity,
                        capacity_used: p.capacity_used,
                        combat_hits_on: p.combat_hits_on,
                        combat_dice: p.combat_dice,
                        sustain: p.sustain,
                        damaged: false,
                    },
                );
                created.push(next);
                next = next.saturating_add(1);
            }
        }
        self.production
            .trade_goods
            .entry(owner)
            .and_modify(|g| *g -= order.trade_goods)
            .or_insert(0);
        for planet in &order.pay_planets {
            self.production.exhausted.insert((owner, planet.clone()));
        }
        Ok(created)
    }
}
