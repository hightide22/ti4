//! Commander unlocks and abilities shared by the rules and the viewer.
use crate::{
    board::Board,
    combat::Battle,
    game::Game,
    hex::Hex,
    promissory::Kind as NoteKind,
    tactical::{Activation, Kind, Location, Seat, TacticalState},
    turns::Phase,
};
use std::collections::BTreeSet;

impl Game {
    pub fn open_experimental_battlestation(
        &mut self,
        state: &TacticalState,
        board: &Board,
        activation: &mut Activation,
    ) -> bool {
        if !activation.check_experimental() {
            return false;
        }
        let system = activation.target();
        let mut adjacent = state.adjacent(board, system);
        adjacent.push(system);
        let mut opened = false;
        for seat in self.turns.response_order() {
            if seat == activation.owner()
                || !self.can_play_actions(seat)
                || !self.players[seat]
                    .actions
                    .iter()
                    .any(|c| c.name == "Experimental Battlestation")
            {
                continue;
            }
            let docks: Vec<_> = state.units.values().filter(|u| {
                u.owner == seat && u.kind == Kind::SpaceDock
                    && matches!(&u.location, Location::Planet { system: h, .. } if adjacent.contains(h))
            }).map(|u| u.id).collect();
            if !docks.is_empty() {
                self.resolutions.push_back(
                    crate::resolution::ResolutionChoice::ExperimentalBattlestation {
                        seat,
                        system,
                        docks,
                    },
                );
                opened = true;
            }
        }
        opened
    }

    pub fn space_cannon_offense(
        &mut self,
        state: &TacticalState,
        board: &Board,
        system: Hex,
        active: Seat,
    ) -> Option<crate::fire::FireWindow> {
        let stations: Vec<_> = self
            .experimental_battlestations
            .drain(..)
            .filter(|(h, _, _)| *h == system)
            .map(|(_, seat, id)| (seat, id))
            .collect();
        crate::fire::FireWindow::offense_with_stations(
            state,
            board,
            system,
            active,
            self.players.len(),
            &stations,
        )
    }

    /// Offer Acamar after ships move into a system without planets.
    pub fn open_empyrean_agent(
        &mut self,
        state: &TacticalState,
        activation: &mut Activation,
    ) -> bool {
        if !activation.check_movement_agent()
            || state
                .planets
                .get(&activation.target())
                .is_some_and(|p| !p.is_empty())
        {
            return false;
        }
        let target = self.turns.active();
        let Some(seat) = self.players.iter().enumerate().find_map(|(seat, p)| {
            (p.faction == "empyrean"
                && !self.exhausted_agents.contains(&seat)
                && self.can_use_faction_ability(seat))
            .then_some(seat)
        }) else {
            return false;
        };
        if self.reinforcements(state, target) == 0 {
            return false;
        }
        self.resolutions
            .push_back(crate::resolution::ResolutionChoice::EmpyreanAgent { seat, target });
        true
    }

    /// Resolve effects triggered by the outcome before the battle is applied.
    pub fn record_combat_end(&mut self, state: &TacticalState, board: &Board, battle: &Battle) {
        self.record_combat_secrets(state, board, battle);
        let crate::combat::Outcome::Winner(side) = battle.outcome() else {
            return;
        };
        if !battle.is_space() {
            if let Some(winner) = battle.owner(side) {
                if state.technology.has(winner, "dxa") {
                    let location = battle
                        .side(side)
                        .into_iter()
                        .flat_map(|s| s.keys())
                        .find_map(|id| match &state.units.get(id)?.location {
                            Location::Planet { system, planet } => Some((*system, planet.clone())),
                            _ => None,
                        });
                    if let Some((system, planet)) = location {
                        self.resolutions
                            .push_back(crate::resolution::ResolutionChoice::Dacxive {
                                seat: winner,
                                system,
                                planet,
                            });
                    }
                }
            }
            return;
        }
        let (Some(winner), Some(opponent)) = (battle.owner(side), battle.owner(1 - side)) else {
            return;
        };
        if self.can_use_commander(state, winner, "mentak")
            && self
                .notes
                .iter()
                .any(|n| n.holder == opponent && !n.in_play && n.kind.available())
        {
            self.resolutions
                .push_back(crate::resolution::ResolutionChoice::MentakCommander {
                    seat: winner,
                    opponent,
                });
        }
    }

    /// Open Brother Milor after a unit is destroyed in combat.
    pub fn collect_yin_agent(&mut self, state: &mut TacticalState, battle: &mut Battle) {
        if self.pending_resolution().is_some() || battle.yin_agent().is_some() {
            return;
        }
        for (side, hits) in self.courageous_results.drain(..) {
            battle.start_courageous_targets(side, hits);
        }
        while let Some((side, _)) = battle.courageous_offer() {
            if battle
                .owner(side)
                .is_some_and(|seat| self.courageous_card(seat))
            {
                break;
            }
            let _ = battle.close_courageous(0);
        }
        let owner = self.players.iter().position(|p| p.faction == "yin");
        while let Some((side, id, barrage, by_opponent)) = battle.next_destroyed_unit() {
            let Some(unit) = state.units.get(&id).cloned() else {
                continue;
            };
            self.record_destroyed_unit(state, &unit);
            if battle.is_space() && !barrage && unit.kind.is_ship() {
                if let Some(seat) = battle.owner(side) {
                    if self.courageous_card(seat) {
                        battle.offer_courageous(side, unit.combat_hits_on);
                    }
                }
            }
            if by_opponent {
                if let Some(shooter) = battle.owner(1 - side) {
                    if matches!(unit.kind, Kind::Flagship | Kind::WarSun) {
                        self.open_combat_destruction_secret(shooter, "dtgs");
                    }
                    if barrage
                        && unit.kind == Kind::Fighter
                        && !battle.side(side).is_some_and(|units| {
                            units.keys().any(|id| {
                                state.units.get(id).is_some_and(|u| u.kind == Kind::Fighter)
                            })
                        })
                    {
                        self.open_combat_destruction_secret(shooter, "fwp");
                    }
                }
            }
            let Some(owner) = owner.filter(|s| !self.exhausted_agents.contains(s)) else {
                continue;
            };
            let (kind, location) = match &unit.location {
                Location::Space(h) if unit.kind.is_ship() => (Kind::Fighter, Location::Space(*h)),
                Location::Planet { system, planet }
                    if matches!(unit.kind, Kind::Infantry | Kind::Mech) =>
                {
                    (
                        Kind::Infantry,
                        Location::Planet {
                            system: *system,
                            planet: planet.clone(),
                        },
                    )
                }
                _ => continue,
            };
            battle.offer_yin_agent((owner, side, kind, location));
            break;
        }
    }

    pub fn courageous_card(&self, seat: Seat) -> bool {
        self.can_play_actions(seat)
            && self
                .players
                .get(seat)
                .is_some_and(|p| p.actions.iter().any(|c| c.name == "Courageous to the End"))
    }

    pub fn resolve_courageous(
        &mut self,
        state: &mut TacticalState,
        battle: &mut Battle,
        play: bool,
    ) -> Result<(), &'static str> {
        let (side, threshold) = battle.courageous_offer().ok_or("No Courageous offer")?;
        if !play {
            return battle.close_courageous(0);
        }
        let seat = battle.owner(side).ok_or("No combat participant")?;
        if !self.courageous_card(seat) {
            return Err("Courageous to the End unavailable");
        }
        let alias = self.players[seat]
            .actions
            .iter()
            .find(|c| c.name == "Courageous to the End")
            .unwrap()
            .alias
            .clone();
        self.discard_played_action(seat, &alias)?;
        battle.close_courageous(0)?;
        self.resolve_reaction(
            state,
            seat,
            crate::resolution::ReactionEffect::Courageous { side, threshold },
        )
    }

    pub fn resolve_yin_agent(
        &mut self,
        state: &mut TacticalState,
        battle: &mut Battle,
        count: u8,
    ) -> Result<(), &'static str> {
        let (owner, side, kind, location) = battle
            .yin_agent()
            .cloned()
            .ok_or("Brother Milor unavailable")?;
        if count > self.yin_agent_capacity(state, battle) {
            return Err("Insufficient reinforcements");
        }
        if count == 0 {
            battle.close_yin_agent();
            return Ok(());
        }
        if self.exhausted_agents.contains(&owner) {
            return Err("Brother Milor is exhausted");
        }
        let seat = battle.owner(side).ok_or("No combat participant")?;
        let mut next = state.clone();
        let mut next_battle = battle.clone();
        next_battle.materialize_casualties(&mut next);
        let mut added = Vec::new();
        for _ in 0..count {
            Self::place_unit(&mut next, seat, kind, location.clone())?;
            added.push(
                *next
                    .units
                    .keys()
                    .next_back()
                    .ok_or("Missing reinforcement")?,
            );
        }
        next_battle.sync_space_reinforcements(&next, side, &added)?;
        next_battle.close_yin_agent();
        self.exhausted_agents.insert(owner);
        *state = next;
        *battle = next_battle;
        Ok(())
    }

    pub fn yin_agent_capacity(&self, state: &TacticalState, battle: &Battle) -> u8 {
        let Some((_, side, kind, _)) = battle.yin_agent() else {
            return 0;
        };
        let Some(seat) = battle.owner(*side) else {
            return 0;
        };
        if !state.production.profiles.contains_key(&(seat, *kind)) {
            return 0;
        }
        // Fighter and infantry tokens have no plastic supply limit.
        let Some(limit) = crate::production::limit(*kind) else {
            return 2;
        };
        let used = state
            .units
            .values()
            .filter(|u| u.owner == seat && u.kind == *kind && !battle.destroyed_participant(u.id))
            .count();
        limit.saturating_sub(used).min(2) as u8
    }

    pub fn muaat_agent_systems(&self, state: &TacticalState, seat: Seat) -> Vec<crate::hex::Hex> {
        state
            .units
            .values()
            .filter_map(|u| match u.location {
                Location::Space(h)
                    if u.owner == seat && matches!(u.kind, Kind::WarSun | Kind::Flagship) =>
                {
                    Some(h)
                }
                _ => None,
            })
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect()
    }

    pub fn can_use_muaat_agent(&self, state: &TacticalState, seat: Seat) -> bool {
        self.players.get(seat).is_some_and(|p| p.faction == "muaat")
            && self.turns.active() == seat
            && self.can_act(state)
            && state.active.is_none()
            && !self.exhausted_agents.contains(&seat)
            && (0..self.players.len()).any(|s| !self.muaat_agent_systems(state, s).is_empty())
    }

    /// Xander can authorize one instance of spending another player's commodities.
    pub fn xander_owner(&self, beneficiary: Seat, amount: u16) -> Option<Seat> {
        if amount == 0 || self.players.get(beneficiary)?.commodities < u8::try_from(amount).ok()? {
            return None;
        }
        self.players.iter().enumerate().find_map(|(seat, player)| {
            (player.faction.starts_with("keleres") && !self.exhausted_agents.contains(&seat))
                .then_some(seat)
        })
    }

    pub(crate) fn spend_xander(
        &mut self,
        beneficiary: Seat,
        amount: u16,
    ) -> Result<(), &'static str> {
        if amount == 0 {
            return Ok(());
        }
        let owner = self
            .xander_owner(beneficiary, amount)
            .ok_or("Xander cannot authorize these commodities")?;
        self.players[beneficiary].commodities -= amount as u8;
        self.exhausted_agents.insert(owner);
        Ok(())
    }

    pub fn can_use_titans_hero(&self, state: &TacticalState, seat: Seat) -> bool {
        self.players
            .get(seat)
            .is_some_and(|p| p.faction == "titans")
            && self.turns.active() == seat
            && self.can_act(state)
            && state.active.is_none()
            && self.hero_unlocked(seat)
            && state.titans_hero_planet.is_none()
            && state.planets.values().any(|p| p.contains("elysium"))
    }
    pub fn arborec_hero_systems(
        &self,
        state: &TacticalState,
        seat: Seat,
    ) -> std::collections::BTreeSet<crate::hex::Hex> {
        state
            .units
            .values()
            .filter(|u| {
                u.owner == seat
                    && matches!(
                        u.kind,
                        crate::tactical::Kind::Infantry | crate::tactical::Kind::Mech
                    )
            })
            .filter_map(|u| match &u.location {
                Location::Space(h) | Location::Planet { system: h, .. } => Some(*h),
                Location::Cargo { carrier } => {
                    state.units.get(carrier).and_then(|c| match c.location {
                        Location::Space(h) => Some(h),
                        _ => None,
                    })
                }
            })
            .collect()
    }

    pub fn can_use_arborec_hero(&self, state: &TacticalState, seat: Seat) -> bool {
        self.players
            .get(seat)
            .is_some_and(|p| p.faction == "arborec")
            && self.turns.active() == seat
            && self.can_act(state)
            && state.active.is_none()
            && self.hero_unlocked(seat)
    }

    /// A commander may produce without using a unit's PRODUCTION ability.
    pub(crate) fn produce_special(
        &mut self,
        state: &mut TacticalState,
        seat: Seat,
        system: crate::hex::Hex,
        order: &crate::production::Order,
    ) -> Result<(), &'static str> {
        if order.hacan_hero {
            return Err("Free production is unavailable");
        }
        state.effects.special_production = true;
        let result = self.produce_order(state, seat, system, order);
        state.effects.special_production = false;
        let units = result?;
        self.resolve_prophecy_production(state, seat, order)?;
        if !units.is_empty() {
            self.queue_production_technologies(state, seat, system, false);
        }
        if self.players[seat].faction == "muaat"
            && units
                .iter()
                .any(|id| state.units[id].kind == crate::tactical::Kind::WarSun)
        {
            self.unlocked_commanders.insert(seat);
        }
        self.refresh_commanders(state);
        Ok(())
    }

    pub(crate) fn queue_arborec_commander(
        &mut self,
        state: &TacticalState,
        actor: Seat,
        system: crate::hex::Hex,
    ) {
        for seat in self.turns.response_order() {
            if seat == actor || !self.can_use_commander(state, seat, "arborec") {
                continue;
            }
            let has_producer = state.units.values().any(|u| {
                u.owner == seat
                    && matches!(&u.location, Location::Planet { system: h, .. } if *h == system)
                    && state
                        .production
                        .profiles
                        .get(&(seat, u.kind))
                        .and_then(|p| p.production)
                        .is_some()
            });
            if has_producer {
                self.resolutions
                    .push_back(crate::resolution::ResolutionChoice::ArborecCommander {
                        seat,
                        system,
                    });
            }
        }
    }

    pub(crate) fn queue_keleres_component(
        &mut self,
        seat: Seat,
        played_card: bool,
        state: &TacticalState,
    ) {
        let own = self
            .players
            .get(seat)
            .is_some_and(|p| p.faction.starts_with("keleres"));
        let unlocked = own && self.unlocked_commanders.contains(&seat)
            || self.notes.iter().any(|n| {
                n.kind == NoteKind::Alliance
                    && n.in_play
                    && n.holder == seat
                    && self
                        .players
                        .get(n.owner)
                        .is_some_and(|p| p.faction.starts_with("keleres"))
                    && self.unlocked_commanders.contains(&n.owner)
            });
        if unlocked {
            self.resolutions
                .push_back(crate::resolution::ResolutionChoice::KeleresAdditionalAction { seat });
        } else if own
            && played_card
            && state
                .production
                .trade_goods
                .get(&seat)
                .copied()
                .unwrap_or(0)
                > 0
        {
            self.resolutions
                .push_back(crate::resolution::ResolutionChoice::KeleresUnlock { seat });
        }
    }

    pub fn can_use_keleres_harka_hero(&self, state: &TacticalState, seat: Seat) -> bool {
        self.players
            .get(seat)
            .is_some_and(|p| p.faction == "keleresm")
            && self.turns.active() == seat
            && self.can_act(state)
            && state.active.is_none()
            && self.hero_unlocked(seat)
    }

    pub fn can_use_naalu_hero(&self, state: &TacticalState, seat: Seat) -> bool {
        self.players.get(seat).is_some_and(|p| p.faction == "naalu")
            && self.turns.active() == seat
            && self.can_act(state)
            && state.active.is_none()
            && self.hero_unlocked(seat)
            && self
                .notes
                .iter()
                .any(|n| n.holder != seat && !n.in_play && n.kind.available())
    }

    pub fn can_use_winnu_hero(&self, state: &TacticalState, seat: Seat) -> bool {
        self.players.get(seat).is_some_and(|p| p.faction == "winnu")
            && self.turns.active() == seat
            && self.can_act(state)
            && state.active.is_none()
            && self.hero_unlocked(seat)
    }

    pub fn can_use_yssaril_hero(&self, state: &TacticalState, seat: Seat) -> bool {
        self.players
            .get(seat)
            .is_some_and(|p| p.faction == "yssaril")
            && self.turns.active() == seat
            && self.can_act(state)
            && state.active.is_none()
            && self.hero_unlocked(seat)
            && self
                .players
                .iter()
                .enumerate()
                .any(|(i, p)| i != seat && !p.actions.is_empty())
    }

    pub fn can_use_nekro_hero(&self, state: &TacticalState, seat: Seat) -> bool {
        self.players.get(seat).is_some_and(|p| p.faction == "nekro")
            && self.turns.active() == seat
            && self.can_act(state)
            && state.active.is_none()
            && self.hero_unlocked(seat)
            && !self.nekro_hero_planets(state, seat).is_empty()
    }

    pub fn nekro_hero_planets(
        &self,
        state: &TacticalState,
        seat: Seat,
    ) -> Vec<(crate::hex::Hex, String)> {
        state
            .technology
            .specialties
            .iter()
            .filter_map(|(key, specialties)| {
                (!specialties.is_empty()
                    && state.has_units_in(seat, key.0)
                    && state.planet_info.contains_key(key))
                .then(|| key.clone())
            })
            .collect()
    }

    pub fn can_use_jolnar_hero(&self, state: &TacticalState, seat: Seat) -> bool {
        self.players
            .get(seat)
            .is_some_and(|p| p.faction == "jolnar")
            && self.turns.active() == seat
            && self.can_act(state)
            && state.active.is_none()
            && self.hero_unlocked(seat)
    }

    pub fn sardakk_agent_planets(
        &self,
        state: &TacticalState,
        seat: Seat,
        system: crate::hex::Hex,
    ) -> Vec<(crate::hex::Hex, String)> {
        state
            .planet_owners
            .iter()
            .filter_map(|(key, &owner)| {
                (owner == seat
                    && key.0 == system
                    && !state.planet_info.get(key).is_some_and(|p| p.blocked))
                .then(|| key.clone())
            })
            .collect()
    }

    pub(crate) fn queue_sardakk_agent(
        &mut self,
        state: &TacticalState,
        target: Seat,
        system: crate::hex::Hex,
    ) {
        if self.sardakk_agent_planets(state, target, system).is_empty() {
            return;
        }
        if let Some(seat) = self.players.iter().enumerate().find_map(|(seat, p)| {
            (p.faction == "sardakk" && !self.exhausted_agents.contains(&seat)).then_some(seat)
        }) {
            self.resolutions
                .push_back(crate::resolution::ResolutionChoice::SardakkAgent {
                    seat,
                    target,
                    system,
                });
        }
    }

    /// Harrugh Gefhara can be used during any of Hacan's production windows.
    pub fn can_use_hacan_hero(&self, seat: Seat) -> bool {
        self.players.get(seat).is_some_and(|p| p.faction == "hacan") && self.hero_unlocked(seat)
    }

    pub fn hero_unlocked(&self, seat: Seat) -> bool {
        self.players
            .get(seat)
            .is_some_and(|p| p.scored_public.len() + p.scored_secrets.len() >= 3)
            && !self.purged_heroes.contains(&seat)
    }

    pub fn can_use_sol_hero(&self, state: &TacticalState, seat: Seat) -> bool {
        self.players.get(seat).is_some_and(|p| p.faction == "sol")
            && self.turns.active() == seat
            && self.can_act(state)
            && state.active.is_none()
            && self.hero_unlocked(seat)
            && state.tokens.values().any(|tokens| tokens.contains(&seat))
    }

    pub fn can_use_nomad_hero(&self, state: &TacticalState, seat: Seat) -> bool {
        self.players.get(seat).is_some_and(|p| p.faction == "nomad")
            && self.turns.active() == seat
            && self.can_act(state)
            && state.active.is_none()
            && self.hero_unlocked(seat)
            && !state.nomad_hero_active.contains(&seat)
    }

    pub fn can_use_letnev_hero(&self, state: &TacticalState, seat: Seat) -> bool {
        self.players
            .get(seat)
            .is_some_and(|p| p.faction == "letnev")
            && self.turns.active() == seat
            && self.can_act(state)
            && state.active.is_none()
            && self.hero_unlocked(seat)
            && !state.letnev_hero_active.contains(&seat)
    }

    pub fn can_use_empyrean_hero(&self, state: &TacticalState, seat: Seat) -> bool {
        self.players
            .get(seat)
            .is_some_and(|p| p.faction == "empyrean")
            && self.turns.active() == seat
            && self.can_act(state)
            && state.active.is_none()
            && self.hero_unlocked(seat)
    }

    pub fn saar_hero_units(
        &self,
        state: &TacticalState,
        seat: Seat,
        system: crate::hex::Hex,
    ) -> Vec<u64> {
        use crate::tactical::Kind;
        state.units.values().filter(|u| {
            if u.owner == seat || !matches!(u.kind, Kind::Infantry | Kind::Fighter) { return false; }
            let location = match u.location {
                Location::Cargo { carrier } => state.units.get(&carrier).map(|c| &c.location),
                _ => Some(&u.location),
            };
            matches!(location, Some(Location::Space(h) | Location::Planet { system: h, .. }) if *h == system)
        }).map(|u| u.id).collect()
    }

    pub fn saar_hero_targets(
        &self,
        state: &TacticalState,
        board: &Board,
        seat: Seat,
    ) -> Vec<crate::hex::Hex> {
        let mut targets = std::collections::BTreeSet::new();
        for unit in state
            .units
            .values()
            .filter(|u| u.owner == seat && u.kind == crate::tactical::Kind::SpaceDock)
        {
            let system = match unit.location {
                Location::Space(h) | Location::Planet { system: h, .. } => h,
                _ => continue,
            };
            targets.extend(
                state
                    .adjacent(board, system)
                    .into_iter()
                    .filter(|&h| !self.saar_hero_units(state, seat, h).is_empty()),
            );
        }
        targets.into_iter().collect()
    }

    pub fn can_use_saar_hero(&self, state: &TacticalState, board: &Board, seat: Seat) -> bool {
        self.players.get(seat).is_some_and(|p| p.faction == "saar")
            && self.turns.active() == seat
            && self.can_act(state)
            && state.active.is_none()
            && self.hero_unlocked(seat)
            && !self.saar_hero_targets(state, board, seat).is_empty()
    }

    /// Political Data Nexus is active after three scored objectives.
    /// Status scoring is simultaneous, so refresh it after that scoring step.
    pub(crate) fn refresh_heroes(&self, state: &mut TacticalState) {
        for (seat, player) in self.players.iter().enumerate() {
            if player.faction == "xxcha"
                && player.scored_public.len() + player.scored_secrets.len() >= 3
            {
                state.production.combined_planet_values.insert(seat);
            }
        }
    }

    /// Ggrocuto Rinn can ready any exhausted planet as a component action.
    pub fn can_use_xxcha_agent(&self, state: &TacticalState, seat: Seat) -> bool {
        self.players.get(seat).is_some_and(|p| p.faction == "xxcha")
            && self.turns.active() == seat
            && self.can_act(state)
            && state.active.is_none()
            && !self.exhausted_agents.contains(&seat)
            && !self.xxcha_agent_planets(state).is_empty()
    }

    pub fn xxcha_agent_planets(&self, state: &TacticalState) -> Vec<(crate::hex::Hex, String)> {
        state
            .planet_owners
            .iter()
            .filter_map(|(key, &owner)| {
                state
                    .production
                    .exhausted
                    .contains(&(owner, key.1.clone()))
                    .then(|| key.clone())
            })
            .collect()
    }

    pub fn xxcha_agent_infantry(
        &self,
        state: &TacticalState,
        board: &Board,
        seat: Seat,
        planet: &(crate::hex::Hex, String),
    ) -> Vec<u64> {
        let adjacent = state.adjacent(board, planet.0);
        if !state
            .planet_owners
            .iter()
            .any(|((h, _), &owner)| owner == seat && (*h == planet.0 || adjacent.contains(h)))
        {
            return Vec::new();
        }
        state
            .units
            .values()
            .filter(|u| {
                u.kind == crate::tactical::Kind::Infantry
                    && u.location
                        == Location::Planet {
                            system: planet.0,
                            planet: planet.1.clone(),
                        }
            })
            .map(|u| u.id)
            .collect()
    }

    pub fn use_xxcha_agent(
        &mut self,
        state: &mut TacticalState,
        board: &Board,
        seat: Seat,
        planet: (crate::hex::Hex, String),
        infantry: Option<u64>,
    ) -> Result<(), &'static str> {
        if !self.can_use_xxcha_agent(state, seat)
            || !self.xxcha_agent_planets(state).contains(&planet)
        {
            return Err("Choose an exhausted planet for Ggrocuto Rinn");
        }
        if infantry.is_some_and(|id| {
            !self
                .xxcha_agent_infantry(state, board, seat, &planet)
                .contains(&id)
        }) {
            return Err("Infantry cannot be removed from this planet");
        }
        self.turns
            .complete_action(state.technology.has(seat, "fl"))?;
        let owner = state.planet_owners[&planet];
        state.production.exhausted.remove(&(owner, planet.1));
        if let Some(id) = infantry {
            state.units.remove(&id);
        }
        self.exhausted_agents.insert(seat);
        self.queue_keleres_component(seat, false, state);
        Ok(())
    }

    pub fn pending_foresight(&self) -> Option<(Seat, crate::hex::Hex)> {
        self.pending_foresight
    }

    pub fn foresight_destinations(
        &self,
        state: &TacticalState,
        board: &Board,
        seat: Seat,
        origin: crate::hex::Hex,
    ) -> Vec<crate::hex::Hex> {
        let abilities = state.technology.movement(seat);
        state
            .adjacent(board, origin)
            .into_iter()
            .filter(|h| {
                let terrain = state.terrain.get(h);
                !terrain.is_some_and(|t| {
                    (t.supernova && !abilities.enter_supernova && !abilities.pass_supernova)
                        || (t.asteroid && !abilities.antimass)
                }) && !state.units.values().any(|u| {
                    u.owner != seat && u.kind.is_ship() && u.location == Location::Space(*h)
                })
            })
            .collect()
    }

    /// Open Foresight after ships enter the active system, before space cannon and combat.
    pub fn open_foresight(
        &mut self,
        state: &TacticalState,
        board: &Board,
        activation: &mut Activation,
    ) -> bool {
        if !activation.check_foresight() {
            return false;
        }
        let origin = activation.target();
        let active = self.turns.active();
        let Some(seat) = self.players.iter().position(|p| p.faction == "naalu") else {
            return false;
        };
        if seat == active
            || !self.can_use_faction_ability(seat)
            || !self.can_spend_strategy_token(state, seat)
            || !state.units.values().any(|u| {
                u.owner == seat && u.kind.is_ship() && u.location == Location::Space(origin)
            })
            || self
                .foresight_destinations(state, board, seat, origin)
                .is_empty()
        {
            return false;
        }
        self.pending_foresight = Some((seat, origin));
        true
    }

    pub fn resolve_foresight(
        &mut self,
        state: &mut TacticalState,
        board: &Board,
        seat: Seat,
        destination: Option<crate::hex::Hex>,
    ) -> Result<(), &'static str> {
        let (owner, origin) = self.pending_foresight.ok_or("No Foresight window")?;
        if owner != seat {
            return Err("This Foresight belongs to another player");
        }
        if let Some(destination) = destination {
            if !self.can_spend_strategy_token(state, seat)
                || !self
                    .foresight_destinations(state, board, seat, origin)
                    .contains(&destination)
            {
                return Err("Invalid Foresight destination");
            }
            self.spend_strategy_token(state, seat)?;
            state.tokens.entry(destination).or_default().insert(seat);
            for unit in state.units.values_mut().filter(|u| {
                u.owner == seat && u.kind.is_ship() && u.location == Location::Space(origin)
            }) {
                unit.location = Location::Space(destination);
            }
        }
        self.pending_foresight = None;
        Ok(())
    }
    pub(crate) fn queue_reclamation(&mut self, state: &TacticalState, seat: Seat) {
        if self.players[seat].faction != "winnu" || !self.can_use_faction_ability(seat) {
            return;
        }
        for kind in [crate::tactical::Kind::Pds, crate::tactical::Kind::SpaceDock] {
            let count = state
                .units
                .values()
                .filter(|u| u.owner == seat && u.kind == kind)
                .count();
            if crate::production::limit(kind).is_none_or(|limit| count < limit) {
                self.resolutions
                    .push_back(crate::resolution::ResolutionChoice::Reclamation { seat, kind });
            }
        }
    }
    /// Carth of Golden Sands can be exhausted once per round during the action phase.
    pub fn can_use_hacan_agent(&self, state: &TacticalState, seat: Seat) -> bool {
        self.players.get(seat).is_some_and(|p| p.faction == "hacan")
            && self.can_use_between_actions_agent(state, seat)
    }

    fn can_use_between_actions_agent(&self, state: &TacticalState, seat: Seat) -> bool {
        self.turns.phase() == &Phase::Action
            && !self.exhausted_agents.contains(&seat)
            && self.winner.is_none()
            && self.pending_trade_agreement().is_none()
            && self.pending_research_agreement().is_none()
            && self.pending_turn_note().is_none()
            && self.pending_peace_accords().is_none()
            && self.pending_resolution().is_none()
            && self.pending_pillage().is_none()
            && self.strategy.is_none()
            && self.custodians.is_none()
            && self.exploration.pending.is_empty()
            && self.exploration.trait_choices.is_empty()
            && !self.has_pending_discards()
            && self.action_secret_window().is_none()
            && self.pending_foresight().is_none()
            && state.active.is_none()
    }

    /// Ilyxum can let a player exchange a card or command token for trade goods.
    pub fn can_use_nekro_agent(&self, state: &TacticalState, seat: Seat) -> bool {
        self.players.get(seat).is_some_and(|p| p.faction == "nekro")
            && self.can_use_between_actions_agent(state, seat)
    }

    pub fn use_nekro_agent(
        &mut self,
        state: &TacticalState,
        owner: Seat,
        target: Seat,
    ) -> Result<(), &'static str> {
        if !self.can_use_nekro_agent(state, owner) || target >= self.players.len() {
            return Err("Nekro agent unavailable");
        }
        self.exhausted_agents.insert(owner);
        self.resolutions
            .push_back(crate::resolution::ResolutionChoice::NekroAgent { seat: target });
        Ok(())
    }

    pub fn can_use_arborec_agent(&self, state: &TacticalState, seat: Seat) -> bool {
        self.players
            .get(seat)
            .is_some_and(|p| p.faction == "arborec")
            && self.turns.active() == seat
            && self.can_act(state)
            && state.active.is_none()
            && !self.exhausted_agents.contains(&seat)
            && !self.arborec_agent_ships(state).is_empty()
    }

    pub fn arborec_agent_ships(&self, state: &TacticalState) -> Vec<u64> {
        state
            .units
            .values()
            .filter(|u| {
                u.kind.is_ship()
                    && u.kind != crate::tactical::Kind::Fighter
                    && matches!(u.location, Location::Space(_))
            })
            .map(|u| u.id)
            .collect()
    }

    pub fn arborec_replacements(
        &self,
        state: &TacticalState,
        ship: u64,
    ) -> Vec<crate::tactical::Kind> {
        use crate::tactical::Kind;
        let Some(unit) = state.units.get(&ship) else {
            return Vec::new();
        };
        if !self.arborec_agent_ships(state).contains(&ship) {
            return Vec::new();
        }
        let Some(profile) = state.production.profiles.get(&(unit.owner, unit.kind)) else {
            return Vec::new();
        };
        [
            Kind::Fighter,
            Kind::Destroyer,
            Kind::Cruiser,
            Kind::Carrier,
            Kind::Dreadnought,
            Kind::Flagship,
            Kind::WarSun,
        ]
        .into_iter()
        .filter(|&kind| {
            (kind != Kind::WarSun || state.production.war_sun.contains(&unit.owner))
                && crate::production::limit(kind).is_none_or(|limit| {
                    state
                        .units
                        .values()
                        .filter(|u| u.owner == unit.owner && u.kind == kind)
                        .count()
                        < limit
                })
                && state
                    .production
                    .profiles
                    .get(&(unit.owner, kind))
                    .is_some_and(|p| p.cost_halves <= profile.cost_halves.saturating_add(4))
        })
        .collect()
    }

    pub fn use_arborec_agent(
        &mut self,
        state: &TacticalState,
        seat: Seat,
        ship: u64,
    ) -> Result<(), &'static str> {
        if !self.can_use_arborec_agent(state, seat)
            || !self.arborec_agent_ships(state).contains(&ship)
        {
            return Err("Arborec agent unavailable");
        }
        let owner = state.units[&ship].owner;
        self.turns
            .complete_action(state.technology.has(seat, "fl"))?;
        self.exhausted_agents.insert(seat);
        self.resolutions
            .push_back(crate::resolution::ResolutionChoice::ArborecAgent { seat: owner, ship });
        Ok(())
    }

    /// Gain two commodities, or replenish another player's commodities.
    pub fn use_hacan_agent(
        &mut self,
        state: &TacticalState,
        seat: Seat,
        target: Option<Seat>,
    ) -> Result<(), &'static str> {
        if !self.can_use_hacan_agent(state, seat) {
            return Err("Hacan agent unavailable");
        }
        if target.is_some_and(|other| other == seat || other >= self.players.len()) {
            return Err("Choose another player");
        }
        self.exhausted_agents.insert(seat);
        if let Some(other) = target {
            self.players[other].commodities = self.players[other].commodity_limit;
            self.queue_trade_agreement(other);
        } else {
            let player = &mut self.players[seat];
            player.commodities = player
                .commodities
                .saturating_add(2)
                .min(player.commodity_limit);
        }
        Ok(())
    }

    pub fn naaz_agent_planets(
        &self,
        state: &TacticalState,
        target: Seat,
    ) -> Vec<(crate::hex::Hex, String)> {
        state
            .planet_owners
            .iter()
            .filter_map(|(key, &owner)| {
                (owner == target
                    && state.planet_info.get(key).is_some_and(|p| {
                        !p.blocked && p.trait_name.as_ref().is_some_and(|t| !t.is_empty())
                    }))
                .then(|| key.clone())
            })
            .collect()
    }

    pub(crate) fn queue_naaz_agent(&mut self, state: &TacticalState, target: Seat) {
        let Some(seat) = self.players.iter().position(|p| p.faction == "naaz") else {
            return;
        };
        if !self.exhausted_agents.contains(&seat)
            && !self.naaz_agent_planets(state, target).is_empty()
        {
            self.resolutions
                .push_back(crate::resolution::ResolutionChoice::NaazAgent { seat, target });
        }
    }

    /// A commander stays unlocked after its condition has been met.
    pub fn commander_unlocked(&self, state: &TacticalState, seat: Seat) -> bool {
        let Some(player) = self.players.get(seat) else {
            return false;
        };
        let condition = match player.faction.as_str() {
            "arborec" => state.units.values().filter(|u| {
                u.owner == seat && matches!(u.kind, crate::tactical::Kind::Infantry | crate::tactical::Kind::Mech)
                    && matches!(&u.location, Location::Planet { system, planet } if state.planet_owners.get(&(*system, planet.clone())) == Some(&seat))
            }).count() >= 12,
            "hacan" => {
                state
                    .production
                    .trade_goods
                    .get(&seat)
                    .copied()
                    .unwrap_or(0)
                    >= 10
            }
            "xxcha" => {
                state
                    .planet_owners
                    .iter()
                    .filter(|(_, &owner)| owner == seat)
                    .map(|(key, _)| {
                        u32::from(state.production.influence.get(key).copied().unwrap_or(0))
                    })
                    .sum::<u32>()
                    >= 12
            }
            "winnu" => state
                .planet_owners
                .iter()
                .any(|((_, planet), &owner)| planet == "mr" && owner == seat),
            "muaat" => false,
            "mentak" => state.units.values().filter(|u| u.owner == seat && u.kind == Kind::Cruiser).count() >= 4,
            "keleresm" | "keleresx" | "keleresa" => false,
            "nekro" => state
                .technology
                .owned
                .get(&seat)
                .is_some_and(|techs| techs.len() >= 3),
            "sol" => {
                state
                    .planet_owners
                    .iter()
                    .filter(|(_, &owner)| owner == seat)
                    .map(|(key, _)| {
                        u32::from(state.production.resources.get(key).copied().unwrap_or(0))
                    })
                    .sum::<u32>()
                    >= 12
            }
            "l1z1x" => {
                state
                    .units
                    .values()
                    .filter(|u| u.owner == seat && u.kind == crate::tactical::Kind::Dreadnought)
                    .count()
                    >= 4
            }
            "titans" => {
                state
                    .units
                    .values()
                    .filter(|u| {
                        u.owner == seat
                            && matches!(
                                u.kind,
                                crate::tactical::Kind::Pds | crate::tactical::Kind::SpaceDock
                            )
                    })
                    .count()
                    >= 5
            }
            _ => return false,
        };
        self.unlocked_commanders.contains(&seat) || condition
    }

    /// Alliance grants access to the original owner's unlocked commander.
    pub fn can_use_commander(&self, state: &TacticalState, seat: Seat, faction: &str) -> bool {
        let own = self.players.get(seat).is_some_and(|p| p.faction == faction)
            && self.commander_unlocked(state, seat);
        own || self.notes.iter().any(|n| {
            n.kind == NoteKind::Alliance
                && n.in_play
                && n.holder == seat
                && self
                    .players
                    .get(n.owner)
                    .is_some_and(|p| p.faction == faction)
                && self.commander_unlocked(state, n.owner)
        })
    }

    pub(crate) fn refresh_commanders(&mut self, state: &TacticalState) {
        for seat in 0..self.players.len() {
            if self.commander_unlocked(state, seat) {
                self.unlocked_commanders.insert(seat);
            }
        }
    }

    fn has_unlocked_commander(&self, seat: Seat, faction: &str) -> bool {
        let unlocked = |owner: Seat| {
            self.players
                .get(owner)
                .is_some_and(|p| p.faction == faction)
                && self.unlocked_commanders.contains(&owner)
        };
        unlocked(seat)
            || self.notes.iter().any(|n| {
                n.kind == NoteKind::Alliance && n.in_play && n.holder == seat && unlocked(n.owner)
            })
    }

    pub(crate) fn queue_commander_trade_good(&mut self, seat: Seat, faction: &str) {
        if self.has_unlocked_commander(seat, faction) {
            self.resolutions
                .push_back(crate::resolution::ResolutionChoice::CommanderTradeGood {
                    seat,
                    faction: faction.into(),
                });
        }
    }

    pub(crate) fn record_technology_gain(&mut self, state: &TacticalState, seat: Seat) {
        self.refresh_commanders(state);
        if self.has_unlocked_commander(seat, "nekro") {
            self.resolutions
                .push_back(crate::resolution::ResolutionChoice::CommanderActionCard { seat });
        }
    }

    pub(crate) fn spend_strategy_token(
        &mut self,
        state: &TacticalState,
        seat: Seat,
    ) -> Result<(), &'static str> {
        let requested = self.scepter_requested.remove(&seat);
        if (requested || self.players[seat].strategic == 0)
            && self.relic_ready(seat, "emelpar")
            && self.reinforcements(state, seat) > 0
        {
            return self.exhaust_relic(seat, "emelpar");
        }
        let tokens = &mut self.players[seat].strategic;
        *tokens = tokens.checked_sub(1).ok_or("No strategy token")?;
        self.queue_commander_trade_good(seat, "muaat");
        Ok(())
    }

    pub(crate) fn record_production(
        &mut self,
        state: &TacticalState,
        seat: Seat,
        system: Hex,
        units: &[u64],
        single_dock: bool,
    ) {
        if self.players[seat].faction == "muaat"
            && units.iter().any(|id| {
                state
                    .units
                    .get(id)
                    .is_some_and(|u| u.kind == crate::tactical::Kind::WarSun)
            })
        {
            self.unlocked_commanders.insert(seat);
        }
        self.refresh_commanders(state);
        if !units.is_empty() {
            self.queue_commander_trade_good(seat, "titans");
            self.queue_production_technologies(state, seat, system, true);
            self.queue_agency_supply(state, seat, system, single_dock);
        }
    }

    pub fn resolve_sol_reinforcement(
        &self,
        state: &mut TacticalState,
        battle: &mut Battle,
        place: bool,
    ) -> Result<(), &'static str> {
        let (side, system, planet) = battle
            .sol_reinforcement()
            .cloned()
            .ok_or("No Sol reinforcement window")?;
        let seat = battle.owner(side).ok_or("No combat participant")?;
        let mut next = state.clone();
        let mut next_battle = battle.clone();
        let id = if place {
            if next.planet_owners.get(&(system, planet.clone())) != Some(&seat) {
                return Err("Planet is no longer controlled");
            }
            Self::place_unit(
                &mut next,
                seat,
                crate::tactical::Kind::Infantry,
                Location::Planet { system, planet },
            )?;
            next.units.keys().next_back().copied()
        } else {
            None
        };
        next_battle.resolve_sol_reinforcement(&next, id.and_then(|id| next.units.get(&id)))?;
        *state = next;
        *battle = next_battle;
        Ok(())
    }

    /// Available ships for Overwing Zeta, with an optional ship to return from the board.
    pub fn kuuasi_options(
        &self,
        state: &TacticalState,
        battle: &Battle,
    ) -> Vec<(Kind, Option<u64>)> {
        let Some(side) = battle.kuuasi_pending() else {
            return Vec::new();
        };
        let Some(seat) = battle.owner(side) else {
            return Vec::new();
        };
        let mut choices = Vec::new();
        for (kind, max) in [
            (Kind::Flagship, 1),
            (Kind::Cruiser, 2),
            (Kind::Destroyer, 2),
        ] {
            if !state.production.profiles.contains_key(&(seat, kind)) {
                continue;
            }
            let used = state
                .units
                .values()
                .filter(|u| {
                    u.owner == seat && u.kind == kind && !battle.destroyed_participant(u.id)
                })
                .count();
            let stock = crate::production::limit(kind)
                .unwrap_or(0)
                .saturating_sub(used);
            choices.extend((0..stock.min(max)).map(|_| (kind, None)));
            choices.extend(state.units.values().filter_map(|u| {
                let Location::Space(h) = u.location else {
                    return None;
                };
                (u.owner == seat
                    && u.kind == kind
                    && !battle.destroyed_participant(u.id)
                    && Some(h) != battle.system()
                    && !state.tokens.get(&h).is_some_and(|t| t.contains(&seat)))
                .then_some((kind, Some(u.id)))
            }));
        }
        choices
    }

    fn stage_kuuasi(
        &self,
        state: &TacticalState,
        battle: &Battle,
        choices: &[usize],
    ) -> Result<(TacticalState, Battle, Seat, Vec<u64>, usize), &'static str> {
        let side = battle.kuuasi_pending().ok_or("Overwing Zeta unavailable")?;
        let seat = battle.owner(side).ok_or("No combat participant")?;
        let system = battle.system().ok_or("No combat system")?;
        let options = self.kuuasi_options(state, battle);
        let unique: BTreeSet<_> = choices.iter().copied().collect();
        if unique.len() != choices.len() || choices.is_empty() {
            return Err("Choose distinct ships");
        }
        let mut next = state.clone();
        let mut next_battle = battle.clone();
        next_battle.materialize_casualties(&mut next);
        let mut added = Vec::new();
        let mut flagship = 0;
        let mut escorts = 0;
        for index in unique {
            let (kind, source) = *options.get(index).ok_or("Invalid ship choice")?;
            if kind == Kind::Flagship {
                flagship += 1;
            } else {
                escorts += 1;
            }
            if flagship > 1 || escorts > 2 {
                return Err("Choose at most a flagship and two escorts");
            }
            let used = next
                .units
                .values()
                .filter(|u| u.owner == seat && u.kind == kind)
                .count();
            let stock = crate::production::limit(kind)
                .unwrap_or(0)
                .saturating_sub(used);
            if let Some(id) = source {
                if stock > 0 {
                    return Err("Use ships from reinforcements first");
                }
                next.return_ships(seat, &[id])?;
            } else if stock == 0 {
                return Err("Ship unavailable");
            }
            Self::place_unit(&mut next, seat, kind, Location::Space(system))?;
            added.push(*next.units.keys().next_back().ok_or("Missing ship")?);
        }
        next_battle.sync_space_reinforcements(&next, side, &added)?;
        let candidates: Vec<_> = next_battle
            .side(side)
            .unwrap()
            .keys()
            .copied()
            .filter(|id| next.units.get(id).is_some_and(|u| u.kind != Kind::Fighter))
            .collect();
        let excess = candidates
            .len()
            .saturating_sub(usize::from(next.fleet_limit(seat)));
        Ok((next, next_battle, seat, candidates, excess))
    }

    /// Preview the ships that may need to be returned for the fleet limit.
    pub fn kuuasi_fleet_choices(
        &self,
        state: &TacticalState,
        battle: &Battle,
        choices: &[usize],
    ) -> Result<(Vec<u64>, usize), &'static str> {
        let (_, _, _, ships, excess) = self.stage_kuuasi(state, battle, choices)?;
        Ok((ships, excess))
    }

    pub fn resolve_kuuasi(
        &mut self,
        state: &mut TacticalState,
        battle: &mut Battle,
        choices: &[usize],
        returned: &[u64],
    ) -> Result<(), &'static str> {
        let side = battle.kuuasi_pending().ok_or("Overwing Zeta unavailable")?;
        let seat = battle.owner(side).ok_or("No combat participant")?;
        if choices.is_empty() {
            if !returned.is_empty() {
                return Err("No ships to return");
            }
            return battle.close_kuuasi();
        }
        if self.players[seat].faction != "keleresa" || !self.hero_unlocked(seat) {
            return Err("Overwing Zeta unavailable");
        }
        let (mut next, mut next_battle, _, candidates, excess) =
            self.stage_kuuasi(state, battle, choices)?;
        if returned.len() != excess || returned.iter().any(|id| !candidates.contains(id)) {
            return Err("Return the required number of fleet ships");
        }
        next_battle.close_kuuasi()?;
        if !returned.is_empty() {
            next.return_ships(seat, returned)?;
            next_battle.sync_space_reinforcements(&next, side, &[])?;
        }
        next_battle.consume_kuuasi();
        self.purged_heroes.insert(seat);
        self.refresh_commanders(&next);
        *state = next;
        *battle = next_battle;
        Ok(())
    }

    /// Unlock Winnu when combat begins at Mecatol Rex and apply its combat bonus.
    pub fn prepare_battle(&mut self, state: &TacticalState, board: &Board, battle: &mut Battle) {
        self.combat_secret_scored.clear();
        self.combat_secret_pending.clear();
        self.nekro_singularity_used.clear();
        self.refresh_commanders(state);
        let Some(system) = battle.system() else {
            return;
        };
        if !battle.is_space() {
            for side in 0..2 {
                let Some(seat) = battle.owner(side) else {
                    continue;
                };
                if !self.can_use_commander(state, seat, "sol")
                    || !state
                        .production
                        .profiles
                        .contains_key(&(seat, crate::tactical::Kind::Infantry))
                    || crate::production::limit(crate::tactical::Kind::Infantry).is_some_and(
                        |limit| {
                            state
                                .units
                                .values()
                                .filter(|u| {
                                    u.owner == seat && u.kind == crate::tactical::Kind::Infantry
                                })
                                .count()
                                >= limit
                        },
                    )
                {
                    continue;
                }
                let planet = battle
                    .side(side)
                    .into_iter()
                    .flat_map(|s| s.keys())
                    .find_map(|id| match &state.units.get(id)?.location {
                        Location::Planet { system: h, planet }
                            if *h == system
                                && state.planet_owners.get(&(*h, planet.clone()))
                                    == Some(&seat) =>
                        {
                            Some(planet.clone())
                        }
                        _ => None,
                    });
                if let Some(planet) = planet {
                    battle.offer_sol_reinforcement(side, system, planet);
                }
            }
        }
        self.return_antivirus_in_system(state, system);
        self.open_antivirus_window(battle);
        let mecatol = state.planets.get(&system).is_some_and(|p| p.contains("mr"));
        let eligible_system = mecatol
            || board.get(system).and_then(|t| t.faction.as_deref()) == Some("winnu")
            || state
                .planet_info
                .iter()
                .any(|((h, _), info)| *h == system && info.legendary);
        for side in 0..2 {
            let Some(seat) = battle.owner(side) else {
                continue;
            };
            if !self.can_use_faction_ability(seat) {
                battle.disable_ambush(side);
                if side == 0 {
                    battle.disable_harrow();
                }
            }
            if self.players[seat].faction == "yin" && self.can_use_faction_ability(seat) {
                battle.enable_devotion(side);
            }
            if battle.is_space()
                && self.players[seat].faction == "keleresa"
                && self.hero_unlocked(seat)
            {
                battle.enable_kuuasi(side);
            }
            if self.players[seat].faction == "winnu" {
                if mecatol {
                    self.unlocked_commanders.insert(seat);
                }
            }
            if eligible_system && self.can_use_commander(state, seat, "winnu") {
                battle.set_winnu_commander_bonus(side);
            }
        }
        for side in 0..2 {
            let Some(seat) = battle.owner(side) else {
                continue;
            };
            if !self.can_play_actions(seat)
                || !self.players[seat]
                    .actions
                    .iter()
                    .any(|c| c.name == "Reveal Prototype")
            {
                continue;
            }
            let kinds: Vec<_> = battle
                .side(side)
                .into_iter()
                .flat_map(|units| units.keys())
                .filter_map(|id| state.units.get(id).map(|u| u.kind))
                .collect::<std::collections::BTreeSet<_>>()
                .into_iter()
                .collect();
            let eligible = if self.players[seat].faction == "nekro" {
                self.prototype_payment(state, seat).is_some()
            } else {
                !self.prototype_options(state, seat, &kinds).is_empty()
            };
            if eligible {
                self.resolutions
                    .push_back(crate::resolution::ResolutionChoice::RevealPrototype {
                        seat,
                        kinds,
                    });
            }
        }
    }

    /// Offer Technological Singularity after an opposing unit is destroyed in combat.
    pub fn collect_technological_singularity(
        &mut self,
        state: &TacticalState,
        battle: &mut Battle,
    ) {
        if self.pending_resolution().is_some() || battle.devotion_target().is_some() {
            return;
        }
        let destroyed = battle.take_destroyed_sides();
        for side in 0..2 {
            let (Some(seat), Some(opponent)) = (battle.owner(side), battle.owner(1 - side)) else {
                continue;
            };
            if !destroyed.contains(&(1 - side))
                || self.players[seat].faction != "nekro"
                || !self.can_use_faction_ability(seat)
                || self.nekro_singularity_used.contains(&seat)
                || self.antivirus_blocks(seat, opponent)
            {
                continue;
            }
            let options = self.technology_gains(state, seat, &[opponent]);
            if !options.is_empty() {
                self.resolutions
                    .push_back(crate::resolution::ResolutionChoice::GainTechnology {
                        seat,
                        options,
                        combat: true,
                    });
            }
        }
    }
}
