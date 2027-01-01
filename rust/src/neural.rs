//! Optional inference for the Python planner's version-one preference network.
use crate::{
    game::Game,
    tactical::{Seat, TacticalState},
};
use serde::{Deserialize, Serialize};
use std::{fs, path::Path};

pub const FEATURES: [&str; 14] = [
    "round_progress",
    "owned_planets",
    "planet_economy",
    "controls_mecatol",
    "mecatol_points",
    "planet_lead",
    "economy_lead",
    "fleet_strength",
    "tactical_reserve",
    "fleet_reserve",
    "strategic_reserve",
    "is_sol",
    "is_jolnar",
    "is_letnev",
];
pub const TRAITS: [&str; 7] = [
    "command",
    "economy",
    "expansion",
    "fleet",
    "ground",
    "technology",
    "upgrades",
];
const WEIGHTS: usize = 8 * 15 + 7 * 9;

impl Game {
    pub fn neural_mecatol_status_points(&self, seat: Seat) -> u32 {
        self.neural_mecatol_status.get(&seat).copied().unwrap_or(0)
    }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct NeuralPolicy {
    input_features: Vec<String>,
    traits: Vec<String>,
    hidden_size: usize,
    weights: Vec<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    faction_scope: Option<String>,
}

impl NeuralPolicy {
    pub fn from_weights(weights: Vec<f64>) -> Result<Self, String> {
        let policy = Self {
            input_features: FEATURES.map(str::to_owned).to_vec(),
            traits: TRAITS.map(str::to_owned).to_vec(),
            hidden_size: 8,
            weights,
            faction_scope: None,
        };
        policy.validate()?;
        Ok(policy)
    }

    pub fn weights(&self) -> &[f64] {
        &self.weights
    }

    pub fn with_faction_scope(mut self, faction: &str) -> Result<Self, String> {
        self.faction_scope = Some(faction.to_owned());
        self.validate()?;
        Ok(self)
    }

    pub fn load(path: &Path) -> Result<Self, String> {
        let data = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let value: serde_json::Value = serde_json::from_str(&data).map_err(|e| e.to_string())?;
        let policy: Self = serde_json::from_value(value.get("policy").unwrap_or(&value).clone())
            .map_err(|e| e.to_string())?;
        policy.validate()?;
        Ok(policy)
    }

    fn validate(&self) -> Result<(), String> {
        if self.input_features.iter().map(String::as_str).ne(FEATURES)
            || self.traits.iter().map(String::as_str).ne(TRAITS)
            || self.hidden_size != 8
            || self
                .faction_scope
                .as_deref()
                .is_some_and(|f| !matches!(f, "sol" | "jolnar" | "letnev"))
            || self.weights.len() != WEIGHTS
            || self.weights.iter().any(|v| !v.is_finite() || v.abs() > 4.0)
        {
            return Err("Incompatible neural policy architecture or weights".into());
        }
        Ok(())
    }

    pub fn predict(&self, features: [f64; 14]) -> [f64; 7] {
        let mut cursor = 0;
        let hidden: [f64; 8] = std::array::from_fn(|_| {
            let mut value = self.weights[cursor];
            cursor += 1;
            for input in features {
                value += input.clamp(-1.0, 1.0) * self.weights[cursor];
                cursor += 1;
            }
            value.tanh()
        });
        std::array::from_fn(|_| {
            let mut value = self.weights[cursor];
            cursor += 1;
            for input in hidden {
                value += input * self.weights[cursor];
                cursor += 1;
            }
            value.tanh()
        })
    }

    pub fn preferences(&self, game: &Game, state: &TacticalState, seat: Seat) -> [f64; 7] {
        if !game.players.get(seat).is_some_and(|p| {
            matches!(p.faction.as_str(), "sol" | "jolnar" | "letnev")
                && self
                    .faction_scope
                    .as_ref()
                    .is_none_or(|scope| scope == &p.faction)
        }) {
            return [0.0; 7];
        }
        self.predict(features(game, state, seat)).map(|v| v * 0.16)
    }
}

pub fn features(game: &Game, state: &TacticalState, seat: Seat) -> [f64; 14] {
    let summary = |s| {
        let mut count = 0u32;
        let mut economy = 0u32;
        for (key, &owner) in &state.planet_owners {
            if owner == s {
                count += 1;
                economy += u32::from(*state.production.resources.get(key).unwrap_or(&0))
                    + u32::from(*state.production.influence.get(key).unwrap_or(&0));
            }
        }
        (count as f64, economy as f64)
    };
    let (planets, economy) = summary(seat);
    // Compute leads against opponents, including negative leads.
    let opponents: Vec<_> = (0..game.players.len())
        .filter(|&s| s != seat)
        .map(summary)
        .collect();
    let max_planets = opponents
        .iter()
        .map(|v| v.0)
        .reduce(f64::max)
        .unwrap_or(planets);
    let max_economy = opponents
        .iter()
        .map(|v| v.1)
        .reduce(f64::max)
        .unwrap_or(economy);
    let center = state
        .planet_owners
        .iter()
        .any(|((_, p), &s)| p == "mr" && s == seat);
    let fleet = state
        .units
        .values()
        .filter(|u| u.owner == seat && u.kind.is_ship())
        .count();
    let faction = game.players[seat].faction.as_str();
    [
        f64::from(game.turns.round().saturating_sub(1)) / 19.0,
        planets / 10.0,
        economy / 80.0,
        u8::from(center) as f64,
        f64::from(game.neural_mecatol_status_points(seat)) / 20.0,
        (planets - max_planets) / 8.0,
        (economy - max_economy) / 80.0,
        fleet as f64 / 30.0,
        f64::from(*state.reserves.get(&seat).unwrap_or(&0)) / 6.0,
        f64::from(*state.production.fleet_supply.get(&seat).unwrap_or(&0)) / 6.0,
        f64::from(game.players[seat].strategic) / 6.0,
        u8::from(faction == "sol") as f64,
        u8::from(faction == "jolnar") as f64,
        u8::from(faction == "letnev") as f64,
    ]
    .map(|v| v.clamp(-1.0, 1.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn python_weight_layout_and_validation() {
        let mut weights = vec![0.0; WEIGHTS];
        weights[0] = 0.5;
        weights[120] = 0.25;
        weights[121] = 2.0;
        let mut policy = NeuralPolicy {
            input_features: FEATURES.map(str::to_owned).to_vec(),
            traits: TRAITS.map(str::to_owned).to_vec(),
            hidden_size: 8,
            weights,
            faction_scope: None,
        };
        assert!(policy.validate().is_ok());
        let output = policy.predict([0.0; 14]);
        assert!((output[0] - (0.25 + 2.0 * 0.5f64.tanh()).tanh()).abs() < 1e-12);
        assert_eq!(output[1], 0.0);
        policy.weights[0] = f64::NAN;
        assert!(policy.validate().is_err());
    }
}
