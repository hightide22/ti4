//! Relic ownership, exhaustion and effects.
use crate::board::Board;
use crate::{
    game::Game,
    hex::Hex,
    resolution::ResolutionChoice,
    tactical::{Location, Seat, TacticalState},
};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ProphetsTearsUse {
    IgnorePrerequisite,
    DrawAction,
}

impl Game {
    pub fn play_thalnos(
        &mut self,
        battle: &mut crate::combat::Battle,
        side: usize,
        selected: &std::collections::BTreeSet<usize>,
    ) -> Result<(), &'static str> {
        let seat = battle.owner(side).ok_or("No combat participant")?;
        if !self.has_relic(seat, "thalnos") {
            return Err("Crown of Thalnos unavailable");
        }
        battle.validate_thalnos(side, selected)?;
        let rolls: Vec<_> = selected.iter().map(|_| self.roll_d10()).collect();
        battle.reroll_thalnos(side, selected, &rolls)?;
        Ok(())
    }

    pub fn can_use_dominus_orb(
        &self,
        state: &TacticalState,
        activation: &crate::tactical::Activation,
    ) -> bool {
        let seat = activation.owner();
        self.turns.active() == seat
            && state.active_at(seat, activation.target())
            && activation.can_play_activation_card()
            && !state.effects.dominus_orb
            && self.relic_ready(seat, "dominusorb")
    }

    pub fn use_dominus_orb(
        &mut self,
        state: &mut TacticalState,
        activation: &mut crate::tactical::Activation,
    ) -> Result<(), &'static str> {
        if !self.can_use_dominus_orb(state, activation) {
            return Err("Dominus Orb unavailable before movement");
        }
        self.purge_relic(activation.owner(), "dominusorb")?;
        state.effects.dominus_orb = true;
        activation.lock_cancel();
        Ok(())
    }

    pub fn emphidia_planets(&self, state: &TacticalState, seat: Seat) -> Vec<(Hex, String)> {
        state
            .planet_owners
            .iter()
            .filter_map(|(key, &owner)| {
                (owner == seat
                    && state
                        .planet_info
                        .get(key)
                        .is_some_and(|i| !i.blocked && i.trait_name.is_some()))
                .then(|| key.clone())
            })
            .collect()
    }

    pub fn controls_emphidia_tomb(&self, state: &TacticalState, seat: Seat) -> bool {
        state.planet_owners.iter().any(|(key, &owner)| {
            owner == seat
                && state
                    .planet_info
                    .get(key)
                    .is_some_and(|i| i.tomb_of_emphidia)
        })
    }

    pub(crate) fn explore_emphidia(
        &mut self,
        state: &TacticalState,
        seat: Seat,
        system: Hex,
        planet: String,
    ) -> Result<(), &'static str> {
        if !self
            .emphidia_planets(state, seat)
            .contains(&(system, planet.clone()))
        {
            return Err("Choose a controlled planet with a trait");
        }
        let traits = state.planet_info[&(system, planet.clone())]
            .trait_name
            .as_ref()
            .unwrap();
        self.exhaust_relic(seat, "emphidia")?;
        self.exploration
            .explore_planet(seat, system, planet, traits, &mut self.rng);
        Ok(())
    }

    pub fn prophets_tears_use(&self, seat: Seat) -> Option<ProphetsTearsUse> {
        self.prophets_tears_use.get(&seat).copied()
    }

    pub fn request_prophets_tears(
        &mut self,
        seat: Seat,
        choice: Option<ProphetsTearsUse>,
    ) -> Result<(), &'static str> {
        if !self.relic_ready(seat, "prophetstears") {
            return Err("Prophet's Tears unavailable");
        }
        if let Some(choice) = choice {
            self.prophets_tears_use.insert(seat, choice);
        } else {
            self.prophets_tears_use.remove(&seat);
        }
        Ok(())
    }

    pub fn can_spend_strategy_token(&self, state: &TacticalState, seat: Seat) -> bool {
        self.players.get(seat).is_some_and(|p| p.strategic > 0)
            || (self.relic_ready(seat, "emelpar") && self.reinforcements(state, seat) > 0)
    }

    pub fn scepter_requested(&self, seat: Seat) -> bool {
        self.scepter_requested.contains(&seat)
    }

    pub fn request_scepter(&mut self, seat: Seat, use_scepter: bool) -> Result<(), &'static str> {
        if !self.relic_ready(seat, "emelpar") {
            return Err("Scepter of Emelpar unavailable");
        }
        if use_scepter {
            self.scepter_requested.insert(seat);
        } else {
            self.scepter_requested.remove(&seat);
        }
        Ok(())
    }

    pub fn relic_planets(
        &self,
        state: &TacticalState,
        board: &Board,
        seat: Seat,
        alias: &str,
    ) -> Vec<(Hex, String)> {
        state
            .planet_info
            .iter()
            .filter_map(|((system, planet), info)| {
                if info.blocked
                    || info.legendary
                    || state.home_owners.contains_key(system)
                    || state.home_systems.contains(system)
                    || planet == "mr"
                {
                    return None;
                }
                let eligible = match alias {
                    "nanoforge" => {
                        state.planet_owners.get(&(*system, planet.clone())) == Some(&seat)
                    }
                    "stellarconverter" => state.units.values().any(|u| {
                        u.owner == seat
                            && state
                                .production
                                .profiles
                                .get(&(seat, u.kind))
                                .is_some_and(|p| p.bombardment.is_some())
                            && super::objectives::system(state, u)
                                .is_some_and(|h| state.adjacent(board, *system).contains(&h))
                    }),
                    _ => false,
                };
                eligible.then(|| (*system, planet.clone()))
            })
            .collect()
    }

    pub fn relic_actions(&self, state: &TacticalState, board: &Board, seat: Seat) -> Vec<String> {
        [
            "dynamiscore",
            "codex",
            "nanoforge",
            "stellarconverter",
            "titanprototype",
        ]
        .into_iter()
        .filter(|alias| self.relic_ready(seat, alias))
        .filter(|alias| match *alias {
            "codex" => !self.action_discard.is_empty(),
            "nanoforge" | "stellarconverter" => {
                !self.relic_planets(state, board, seat, alias).is_empty()
            }
            _ => true,
        })
        .map(str::to_owned)
        .collect()
    }

    pub(crate) fn start_relic_action(
        &mut self,
        state: &mut TacticalState,
        board: &Board,
        seat: Seat,
        alias: &str,
    ) -> Result<(), &'static str> {
        // Targets are checked again when the player chooses one.
        if !self
            .relic_actions(state, board, seat)
            .iter()
            .any(|a| a == alias)
        {
            return Err("Relic unavailable");
        }
        match alias {
            "titanprototype" => {
                self.exhaust_relic(seat, alias)?;
                self.resolutions
                    .push_back(ResolutionChoice::RelicPrototypeTarget { seat });
            }
            "dynamiscore" => {
                state
                    .production
                    .gain_trade_goods(seat, u16::from(self.players[seat].commodity_limit));
                self.purge_relic(seat, alias)?;
            }
            "codex" if !self.action_discard.is_empty() => {
                self.purge_relic(seat, alias)?;
                self.resolutions
                    .push_back(ResolutionChoice::RelicCodex { seat, remaining: 3 });
            }
            "nanoforge" | "stellarconverter" => {
                self.resolutions.push_back(ResolutionChoice::RelicPlanet {
                    seat,
                    alias: alias.into(),
                });
            }
            _ => return Err("Relic action unavailable"),
        }
        Ok(())
    }

    pub fn prototype_targets(
        &self,
        state: &TacticalState,
        seat: Seat,
    ) -> Vec<(Hex, String, crate::tactical::Kind)> {
        use crate::tactical::{Kind, Location};
        let mut targets = Vec::new();
        for ((system, planet), &owner) in &state.planet_owners {
            if owner != seat {
                continue;
            }
            for kind in [Kind::Pds, Kind::SpaceDock] {
                if crate::production::limit(kind).is_some_and(|max| {
                    state
                        .units
                        .values()
                        .filter(|u| u.owner == seat && u.kind == kind)
                        .count()
                        >= max
                }) {
                    continue;
                }
                let loc = Location::Planet {
                    system: *system,
                    planet: planet.clone(),
                };
                let count = state
                    .units
                    .values()
                    .filter(|u| u.owner == seat && u.kind == kind && u.location == loc)
                    .count();
                if (kind == Kind::Pds && !state.unlimited_pds && count >= 2)
                    || (kind == Kind::SpaceDock && count > 0)
                {
                    continue;
                }
                targets.push((*system, planet.clone(), kind));
            }
        }
        targets
    }

    pub(crate) fn resolve_relic_planet(
        &mut self,
        state: &mut TacticalState,
        board: &Board,
        seat: Seat,
        alias: &str,
        system: Hex,
        planet: String,
    ) -> Result<(), &'static str> {
        if !self.relic_ready(seat, alias)
            || !self
                .relic_planets(state, board, seat, alias)
                .contains(&(system, planet.clone()))
        {
            return Err("Choose an eligible planet");
        }
        let key = (system, planet.clone());
        match alias {
            "nanoforge" => {
                *state.production.resources.entry(key.clone()).or_default() += 2;
                *state.production.influence.entry(key.clone()).or_default() += 2;
                let info = state.planet_info.entry(key).or_default();
                info.legendary = true;
                info.attachments = info.attachments.saturating_add(1);
            }
            "stellarconverter" => {
                let destroyed: Vec<_> = state
                    .units
                    .values()
                    .filter(|u| {
                        u.location
                            == (Location::Planet {
                                system,
                                planet: planet.clone(),
                            })
                    })
                    .cloned()
                    .collect();
                for unit in destroyed {
                    state.units.remove(&unit.id);
                    self.record_destroyed_unit(state, &unit);
                }
                state.planet_owners.remove(&key);
                state.production.resources.remove(&key);
                state.production.influence.remove(&key);
                state.technology.specialties.remove(&key);
                state.planet_info.insert(
                    key,
                    crate::tactical::PlanetInfo {
                        blocked: true,
                        ..Default::default()
                    },
                );
            }
            _ => return Err("Unknown relic"),
        }
        self.purge_relic(seat, alias)
    }

    pub(crate) fn recover_codex_card(
        &mut self,
        seat: Seat,
        alias: &str,
    ) -> Result<(), &'static str> {
        let index = self
            .action_discard
            .iter()
            .position(|c| c.alias == alias)
            .ok_or("Action card unavailable")?;
        let card = self.action_discard.remove(index);
        self.players[seat].actions.push(card);
        Ok(())
    }

    pub fn codex_cards(&self) -> &[crate::game::Card] {
        &self.action_discard
    }

    pub fn has_relic(&self, seat: Seat, alias: &str) -> bool {
        self.players
            .get(seat)
            .is_some_and(|p| p.relics.iter().any(|c| c.alias == alias))
    }

    pub fn relic_ready(&self, seat: Seat, alias: &str) -> bool {
        self.has_relic(seat, alias) && !self.exhausted_relics.contains(&(seat, alias.into()))
    }

    pub(crate) fn exhaust_relic(&mut self, seat: Seat, alias: &str) -> Result<(), &'static str> {
        if !self.relic_ready(seat, alias) {
            return Err("Relic is unavailable or exhausted");
        }
        self.exhausted_relics.insert((seat, alias.into()));
        Ok(())
    }

    pub(crate) fn purge_relic(&mut self, seat: Seat, alias: &str) -> Result<(), &'static str> {
        let index = self
            .players
            .get(seat)
            .and_then(|p| p.relics.iter().position(|c| c.alias == alias))
            .ok_or("Relic unavailable")?;
        self.players[seat].relics.remove(index);
        self.exhausted_relics.remove(&(seat, alias.into()));
        Ok(())
    }

    pub(crate) fn secret_limit(&self, seat: Seat) -> usize {
        3 + usize::from(self.has_relic(seat, "obsidian"))
    }

    pub(crate) fn transfer_shard(&mut self, from: Seat, to: Seat) {
        if from == to {
            return;
        }
        let Some(index) = self.players[from]
            .relics
            .iter()
            .position(|c| c.alias == "shard")
        else {
            return;
        };
        let card = self.players[from].relics.remove(index);
        self.players[from].points = self.players[from].points.saturating_sub(1);
        self.players[to].relics.push(card);
        self.players[to].points = self.players[to].points.saturating_add(1);
        if self.players[to].points >= 10 {
            self.winner = Some(to);
        }
    }
}
