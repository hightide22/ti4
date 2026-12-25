//! Direct ship movement granted by faction abilities.
use crate::{
    board::Board,
    game::Game,
    hex::Hex,
    tactical::{Kind, Location, Seat, TacticalState, UnitId},
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShipMove {
    pub ship: UnitId,
    pub destination: Hex,
    #[serde(default)]
    pub passengers: Vec<UnitId>,
}

impl TacticalState {
    /// Units in space that must be removed to satisfy transport capacity.
    pub fn capacity_violation(&self, seat: Seat) -> Option<(Hex, Vec<UnitId>)> {
        let mut systems = BTreeSet::new();
        for u in self.units.values().filter(|u| u.owner == seat) {
            if let Location::Space(h) = u.location {
                systems.insert(h);
            }
        }
        for system in systems {
            let mut capacity = 0u32;
            let mut used = 0u32;
            let mut candidates = Vec::new();
            for u in self.units.values().filter(|u| u.owner == seat) {
                match u.location {
                    Location::Space(h)
                        if h == system && u.kind.is_ship() && u.kind != Kind::Fighter =>
                    {
                        capacity += u32::from(u.capacity);
                    }
                    Location::Space(h)
                        if h == system
                            && matches!(u.kind, Kind::Fighter | Kind::Infantry | Kind::Mech) =>
                    {
                        used += u32::from(u.capacity_used);
                        if u.capacity_used > 0 {
                            candidates.push(u.id);
                        }
                    }
                    Location::Cargo { carrier }
                        if self
                            .units
                            .get(&carrier)
                            .is_some_and(|c| c.location == Location::Space(system)) =>
                    {
                        used += u32::from(u.capacity_used);
                        if u.capacity_used > 0 {
                            candidates.push(u.id);
                        }
                    }
                    _ => {}
                }
            }
            if used > capacity {
                return Some((system, candidates));
            }
        }
        None
    }
}

impl Game {
    pub fn can_relocate_to(
        &self,
        state: &TacticalState,
        board: &Board,
        seat: Seat,
        h: Hex,
        require_token: bool,
    ) -> bool {
        let terrain = state.terrain.get(&h).cloned().unwrap_or_default();
        let abilities = state.technology.movement(seat);
        board.get(h).is_some()
            && !state
                .units
                .values()
                .any(|u| u.owner != seat && u.kind.is_ship() && u.location == Location::Space(h))
            && (!terrain.supernova || abilities.enter_supernova)
            && (!terrain.asteroid || abilities.antimass)
            && (!require_token || state.tokens.get(&h).is_some_and(|s| s.contains(&seat)))
    }

    pub fn can_use_relocation_hero(
        &self,
        state: &TacticalState,
        seat: Seat,
        faction: &str,
    ) -> bool {
        self.players.get(seat).is_some_and(|p| p.faction == faction)
            && self.turns.active() == seat
            && self.can_act(state)
            && state.active.is_none()
            && self.hero_unlocked(seat)
    }

    /// Validate the entire simultaneous movement before rolling for gravity rifts.
    /// A destination is restricted to one system for The Helmsman.
    pub(crate) fn relocate_hero_ships(
        &mut self,
        state: &mut TacticalState,
        board: &Board,
        seat: Seat,
        helmsman: Option<Hex>,
        moves: &[ShipMove],
    ) -> Result<(), &'static str> {
        let valid_destination =
            |h: Hex| self.can_relocate_to(state, board, seat, h, helmsman.is_none());
        if helmsman.is_some_and(|h| !valid_destination(h)) {
            return Err("Invalid Helmsman destination");
        }
        let mut selected = BTreeSet::new();
        let mut plans = Vec::new();
        for m in moves {
            if !valid_destination(m.destination) || helmsman.is_some_and(|h| h != m.destination) {
                return Err("Invalid destination");
            }
            let ship = state.units.get(&m.ship).ok_or("Unknown ship")?;
            let Location::Space(origin) = ship.location else {
                return Err("Ship is not in space");
            };
            if ship.owner != seat
                || !ship.kind.is_ship()
                || origin == m.destination
                || (helmsman.is_some() && !matches!(ship.kind, Kind::Flagship | Kind::Dreadnought))
                || !selected.insert(m.ship)
            {
                return Err("Invalid or duplicate ship");
            }
            let mut used: u32 = state
                .units
                .values()
                .filter(|u| u.location == Location::Cargo { carrier: m.ship })
                .map(|u| u32::from(u.capacity_used))
                .sum();
            for id in &m.passengers {
                let u = state.units.get(id).ok_or("Unknown passenger")?;
                let at_origin = matches!(&u.location, Location::Space(h) | Location::Planet { system: h, .. } if *h == origin);
                if u.owner != seat
                    || !matches!(u.kind, Kind::Fighter | Kind::Infantry | Kind::Mech)
                    || !at_origin
                    || !selected.insert(*id)
                {
                    return Err("Invalid or duplicate passenger");
                }
                used += u32::from(u.capacity_used);
            }
            if used > u32::from(ship.capacity) {
                return Err("Ship capacity exceeded");
            }
            plans.push((m.clone(), origin));
        }
        // Roll only for ships moving independently. Transported units follow their ship.
        for (m, origin) in plans {
            let rift = state.terrain.get(&origin).is_some_and(|t| t.gravity_rift);
            let removed = rift && self.roll_d10() <= 3;
            if removed {
                state.units.remove(&m.ship);
                state
                    .units
                    .retain(|_, u| u.location != (Location::Cargo { carrier: m.ship }));
                for id in m.passengers {
                    state.units.remove(&id);
                }
            } else {
                state.units.get_mut(&m.ship).unwrap().location = Location::Space(m.destination);
                for id in m.passengers {
                    let u = state.units.get_mut(&id).unwrap();
                    u.location = if u.kind == Kind::Fighter {
                        Location::Space(m.destination)
                    } else {
                        Location::Cargo { carrier: m.ship }
                    };
                }
            }
        }
        self.queue_capacity_check(state, seat);
        Ok(())
    }

    pub(crate) fn queue_capacity_check(&mut self, state: &TacticalState, seat: Seat) {
        if let Some((system, _)) = state.capacity_violation(seat) {
            self.resolutions
                .push_back(crate::resolution::ResolutionChoice::RemoveExcessCargo { seat, system });
        }
    }
}
