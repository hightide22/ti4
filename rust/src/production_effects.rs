//! Technology effects triggered by production.
use crate::{
    fire::FireWindow,
    game::Game,
    hex::Hex,
    resolution::ResolutionChoice,
    tactical::{Kind, Location, Seat, TacticalState, Unit, UnitId},
};
use std::collections::BTreeSet;

impl Game {
    pub const CUSTODIA_SOURCE: UnitId = UnitId::MAX;
    /// A single unit's production value and placement area.
    pub fn agency_source(
        &self,
        state: &TacticalState,
        seat: Seat,
        id: UnitId,
    ) -> Option<(Hex, Option<String>, u16)> {
        use crate::production::Production;
        if id == Self::CUSTODIA_SOURCE {
            return state
                .custodia_mecatol(seat)
                .map(|h| (h, Some("mr".into()), 3));
        }
        let unit = state.units.get(&id)?;
        if unit.owner != seat {
            return None;
        }
        let production = state
            .production
            .profiles
            .get(&(seat, unit.kind))?
            .production?;
        let (system, planet) = match &unit.location {
            Location::Space(h) if unit.kind == Kind::SpaceDock => (*h, None),
            Location::Planet { system, planet }
                if state.planet_owners.get(&(*system, planet.clone())) == Some(&seat) =>
            {
                (*system, Some(planet.clone()))
            }
            _ => return None,
        };
        if unit.kind == Kind::SpaceDock
            && state.units.values().any(|u| {
                u.owner != seat && u.kind.is_ship() && u.location == Location::Space(system)
            })
        {
            return None;
        }
        let value = match production {
            Production::Fixed(n) => n,
            Production::PlanetPlus(n) => {
                let key = (system, planet.clone()?);
                state.production.resources.get(&key)?.saturating_add(n)
            }
        };
        (value > 0).then_some((system, planet, value))
    }

    pub(crate) fn queue_agency_supply(
        &mut self,
        state: &TacticalState,
        seat: Seat,
        system: Hex,
        single_dock: bool,
    ) {
        if !state.technology.has(seat, "asn") || self.agency_supply_used.contains(&seat) {
            return;
        }
        let mut original: Vec<_> = state
            .units
            .values()
            .filter_map(|u| {
                self.agency_source(state, seat, u.id)
                    .filter(|(h, _, _)| *h == system && (!single_dock || u.kind == Kind::SpaceDock))
                    .map(|_| u.id)
            })
            .collect();
        if single_dock {
            original.truncate(1);
        }
        if !single_dock && state.custodia_mecatol(seat) == Some(system) {
            original.push(Self::CUSTODIA_SOURCE);
        }
        let sources: Vec<_> = state
            .units
            .keys()
            .copied()
            .chain(state.custodia_mecatol(seat).map(|_| Self::CUSTODIA_SOURCE))
            .filter(|id| !original.contains(id) && self.agency_source(state, seat, *id).is_some())
            .collect();
        if !original.is_empty() && !sources.is_empty() {
            self.resolutions
                .push_back(ResolutionChoice::AgencySupply { seat, sources });
        }
    }

    pub(crate) fn produce_agency_supply(
        &mut self,
        state: &mut TacticalState,
        seat: Seat,
        source: UnitId,
        order: &crate::production::Order,
    ) -> Result<(), &'static str> {
        let (system, planet, capacity) = self
            .agency_source(state, seat, source)
            .ok_or("Production unit unavailable")?;
        let count: u32 = order.units.values().map(|&n| u32::from(n)).sum();
        if count == 0 || count > u32::from(capacity) {
            return Err("Invalid production count for this unit");
        }
        if let Some(planet) = planet {
            for kind in [Kind::Infantry, Kind::Mech] {
                if order
                    .ground_destinations(kind)
                    .iter()
                    .any(|p| p.as_ref() != Some(&planet))
                {
                    return Err("Ground forces must be placed on the production planet");
                }
            }
        }
        self.agency_supply_used.insert(seat);
        self.produce_industry(state, seat, system, order)
    }

    /// Assign a fire hit and resolve effects for any units it destroys.
    pub fn assign_fire_hit(
        &mut self,
        state: &mut TacticalState,
        window: &mut FireWindow,
        id: UnitId,
        sustain: bool,
    ) -> Result<(), &'static str> {
        let mut secret_events = Vec::new();
        if !sustain {
            if let (Some((shooter, _)), Some(unit)) = (window.participants(), state.units.get(&id))
            {
                if shooter != unit.owner {
                    if matches!(unit.kind, Kind::Flagship | Kind::WarSun) {
                        secret_events.push((shooter, "dtgs"));
                    }
                    if window.is_offense()
                        && unit.kind.is_ship()
                        && unit.kind != Kind::Fighter
                        && state
                            .units
                            .values()
                            .filter(|u| {
                                u.owner == unit.owner
                                    && u.location == unit.location
                                    && u.kind.is_ship()
                                    && u.kind != Kind::Fighter
                            })
                            .count()
                            == 1
                    {
                        secret_events.push((shooter, "ttfd"));
                    }
                    if window.is_bombardment()
                        && state.is_ground_force(unit)
                        && state
                            .units
                            .values()
                            .filter(|u| {
                                u.owner == unit.owner
                                    && u.location == unit.location
                                    && state.is_ground_force(u)
                            })
                            .count()
                            == 1
                    {
                        secret_events.push((shooter, "mew"));
                    }
                }
            }
        }
        let destroyed: Vec<_> = if sustain {
            Vec::new()
        } else {
            state
                .units
                .values()
                .filter(|u| u.id == id || u.location == (Location::Cargo { carrier: id }))
                .cloned()
                .collect()
        };
        window.assign(state, id, sustain)?;
        for unit in destroyed {
            self.record_destroyed_unit(state, &unit);
        }
        for event in secret_events {
            self.open_action_secrets(&[event]);
        }
        Ok(())
    }

    /// Resolve technology effects that trigger when a unit is destroyed.
    pub fn record_destroyed_unit(&mut self, state: &mut TacticalState, unit: &Unit) {
        if unit.kind == Kind::Mech && state.technology.has(unit.owner, "sar") {
            state.production.gain_trade_goods(unit.owner, 1);
            self.collect_pillage(state);
        }
    }

    /// Legal destinations and, when plastic is exhausted, a mech to return.
    pub fn self_assembly_targets(
        &self,
        state: &TacticalState,
        seat: Seat,
        system: Hex,
    ) -> Vec<(String, Option<UnitId>)> {
        if !state.technology.has(seat, "sar")
            || state.technology.exhausted.contains(&(seat, "sar".into()))
            || !state.production.profiles.contains_key(&(seat, Kind::Mech))
        {
            return Vec::new();
        }
        let mechs: Vec<_> = state
            .units
            .values()
            .filter(|u| u.owner == seat && u.kind == Kind::Mech)
            .collect();
        let sources: Vec<_> = if mechs.len() < 4 {
            vec![None]
        } else {
            mechs
                .into_iter()
                .filter_map(|u| {
                    let h = match &u.location {
                        Location::Planet { system, .. } | Location::Space(system) => *system,
                        Location::Cargo { carrier } => match state.units.get(carrier)?.location {
                            Location::Space(h) => h,
                            _ => return None,
                        },
                    };
                    (!state
                        .tokens
                        .get(&h)
                        .is_some_and(|tokens| tokens.contains(&seat)))
                    .then_some(Some(u.id))
                })
                .collect()
        };
        let mut targets = Vec::new();
        for ((h, planet), &owner) in &state.planet_owners {
            if *h == system
                && owner == seat
                && !state
                    .planet_info
                    .get(&(*h, planet.clone()))
                    .is_some_and(|p| p.blocked)
            {
                for source in &sources {
                    targets.push((planet.clone(), *source));
                }
            }
        }
        targets
    }

    /// Locations where Yin Spinner can place an infantry.
    pub fn yin_spinner_targets(&self, state: &TacticalState, seat: Seat) -> Vec<Location> {
        if !state.technology.has(seat, "yso")
            || !state
                .production
                .profiles
                .contains_key(&(seat, Kind::Infantry))
        {
            return Vec::new();
        }
        let mut targets: Vec<_> = state
            .planet_owners
            .iter()
            .filter_map(|((h, p), &owner)| {
                (owner == seat
                    && !state
                        .planet_info
                        .get(&(*h, p.clone()))
                        .is_some_and(|i| i.blocked))
                .then(|| Location::Planet {
                    system: *h,
                    planet: p.clone(),
                })
            })
            .collect();
        let systems: BTreeSet<_> = state
            .units
            .values()
            .filter_map(|u| {
                if u.owner == seat && u.kind.is_ship() {
                    if let Location::Space(h) = u.location {
                        return Some(h);
                    }
                }
                None
            })
            .collect();
        for system in systems {
            let mut trial = state.clone();
            if Self::place_unit(&mut trial, seat, Kind::Infantry, Location::Space(system)).is_ok()
                && trial.capacity_violation(seat).is_none()
            {
                targets.push(Location::Space(system));
            }
        }
        targets
    }

    pub(crate) fn queue_production_technologies(
        &mut self,
        state: &TacticalState,
        seat: Seat,
        system: Hex,
        used_production: bool,
    ) {
        if used_production && !self.self_assembly_targets(state, seat, system).is_empty() {
            self.resolutions
                .push_back(ResolutionChoice::SelfAssembly { seat, system });
        }
        if !self.yin_spinner_targets(state, seat).is_empty() {
            self.resolutions
                .push_back(ResolutionChoice::YinSpinner { seat, remaining: 2 });
        }
    }
}
