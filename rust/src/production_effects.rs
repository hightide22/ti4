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
    /// Assign a fire hit and resolve effects for any units it destroys.
    pub fn assign_fire_hit(
        &mut self,
        state: &mut TacticalState,
        window: &mut FireWindow,
        id: UnitId,
        sustain: bool,
    ) -> Result<(), &'static str> {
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
