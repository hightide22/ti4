//! Relic ownership, exhaustion and effects.
use crate::board::Board;
use crate::{
    game::Game,
    hex::Hex,
    resolution::ResolutionChoice,
    tactical::{Location, Seat, TacticalState},
};

impl Game {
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
        ["dynamiscore", "codex", "nanoforge", "stellarconverter"]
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
