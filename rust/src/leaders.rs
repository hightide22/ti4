//! Commander unlocks and abilities shared by the rules and the viewer.
use crate::{
    game::Game,
    tactical::{Seat, TacticalState},
};

impl Game {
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
