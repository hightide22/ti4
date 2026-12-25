//! Commander unlocks and abilities shared by the rules and the viewer.
use crate::{
    game::Game,
    tactical::{Seat, TacticalState},
    turns::Phase,
};

impl Game {
    /// Carth of Golden Sands can be exhausted once per round during the action phase.
    pub fn can_use_hacan_agent(&self, state: &TacticalState, seat: Seat) -> bool {
        self.players.get(seat).is_some_and(|p| p.faction == "hacan")
            && self.turns.phase() == &Phase::Action
            && !self.exhausted_agents.contains(&seat)
            && self.winner.is_none()
            && self.strategy.is_none()
            && self.custodians.is_none()
            && self.exploration.pending.is_empty()
            && !self.has_pending_discards()
            && self.action_secret_window().is_none()
            && state.active.is_none()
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
        } else {
            let player = &mut self.players[seat];
            player.commodities = player
                .commodities
                .saturating_add(2)
                .min(player.commodity_limit);
        }
        Ok(())
    }

    /// A commander stays unlocked after its condition has been met.
    pub fn commander_unlocked(&self, state: &TacticalState, seat: Seat) -> bool {
        let Some(player) = self.players.get(seat) else {
            return false;
        };
        let condition = match player.faction.as_str() {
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
            _ => return false,
        };
        self.unlocked_commanders.contains(&seat) || condition
    }

    pub(crate) fn refresh_commanders(&mut self, state: &TacticalState) {
        for seat in 0..self.players.len() {
            if self.commander_unlocked(state, seat) {
                self.unlocked_commanders.insert(seat);
            }
        }
    }
}
