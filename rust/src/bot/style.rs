//! Faction tendencies shared with the Python planner's profile format.
use crate::{
    game::Game,
    neural::{NeuralPolicy, TRAITS},
    tactical::{Seat, TacticalState},
};
use serde::Deserialize;
use std::{collections::BTreeMap, fs, path::Path};

#[derive(Debug, Clone)]
pub(super) struct Profiles(BTreeMap<String, [f64; 7]>);

impl Default for Profiles {
    fn default() -> Self {
        Self::from_project()
    }
}

#[derive(Deserialize)]
#[serde(untagged)]
enum File {
    Wrapped {
        profiles: BTreeMap<String, BTreeMap<String, f64>>,
    },
    Plain(BTreeMap<String, BTreeMap<String, f64>>),
}

impl Profiles {
    fn defaults() -> Self {
        Self(
            [
                ("sol".into(), [1.01, 1.00, 1.03, 1.00, 1.02, 0.99, 1.00]),
                ("jolnar".into(), [1.00, 1.01, 1.00, 1.00, 1.00, 1.01, 1.04]),
                ("letnev".into(), [1.01, 1.01, 1.00, 1.02, 0.99, 1.00, 1.01]),
            ]
            .into(),
        )
    }

    fn load(path: &Path) -> Result<Self, String> {
        let data = fs::read_to_string(path).map_err(|e| e.to_string())?;
        let file: File = serde_json::from_str(&data).map_err(|e| e.to_string())?;
        let entries = match file {
            File::Wrapped { profiles } => profiles,
            File::Plain(p) => p,
        };
        let mut result = Self::defaults();
        for (faction, values) in entries {
            let mut profile = [1.0; 7];
            for (i, trait_name) in TRAITS.iter().enumerate() {
                if let Some(&value) = values.get(*trait_name) {
                    if !(0.8..=1.2).contains(&value) {
                        return Err(format!("{faction}.{trait_name} is outside [0.8, 1.2]"));
                    }
                    profile[i] = (value * 10000.0).round() / 10000.0;
                }
            }
            result.0.insert(faction, profile);
        }
        Ok(result)
    }

    pub(super) fn from_project() -> Self {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .join("data/ai_faction_profiles.json");
        if path.exists() {
            match Self::load(&path) {
                Ok(profiles) => return profiles,
                Err(error) => eprintln!("Faction profiles unavailable: {error}"),
            }
        }
        Self::defaults()
    }

    pub(super) fn biases(
        &self,
        game: &Game,
        state: &TacticalState,
        seat: Seat,
        policy: Option<&NeuralPolicy>,
    ) -> [f64; 7] {
        let profile = self
            .0
            .get(&game.players[seat].faction)
            .copied()
            .unwrap_or([1.0; 7]);
        let neural = policy.map_or([0.0; 7], |p| p.preferences(game, state, seat));
        std::array::from_fn(|i| profile[i] - 1.0 + neural[i])
    }
}

/// Value research using the current fleet and economy. Prerequisites and
/// payment are still checked by the strategy resolver.
pub(super) fn technology_value(
    state: &TacticalState,
    seat: Seat,
    alias: &str,
    bias: [f64; 7],
) -> f64 {
    use crate::tactical::{Kind, Location};
    let count = |kind| {
        state
            .units
            .values()
            .filter(|u| u.owner == seat && u.kind == kind)
            .count() as f64
    };
    let Some(card) = state.technology.catalog.cards.get(alias) else {
        return 0.0;
    };
    if card.is_upgrade() {
        let upgrade = state
            .technology
            .catalog
            .upgrades
            .iter()
            .find(|u| u.technology == alias);
        return upgrade.map_or(1.0, |u| {
            let current = state.production.profiles.get(&(seat, u.kind));
            let movement = current.map_or(0, |p| p.move_value);
            let capacity = current.map_or(0, |p| p.capacity);
            let hits = current.map_or(10, |p| p.combat_hits_on);
            let gain = f64::from(u.profile.move_value.saturating_sub(movement)) * 4.0
                + f64::from(u.profile.capacity.saturating_sub(capacity)) * 1.5
                + f64::from(hits.saturating_sub(u.profile.combat_hits_on)) * 1.7;
            (2.0 + count(u.kind) * gain
                + if u.kind == Kind::Carrier {
                    count(Kind::Infantry).min(8.0)
                } else {
                    0.0
                })
                * (1.0 + bias[6])
        });
    }
    let producers = state
        .units
        .values()
        .filter(|u| {
            u.owner == seat
                && state
                    .production
                    .profiles
                    .get(&(seat, u.kind))
                    .is_some_and(|p| p.production.is_some())
        })
        .count() as f64;
    let slow_transports = state
        .units
        .values()
        .filter(|u| {
            u.owner == seat
                && u.capacity > 0
                && u.move_value < 2
                && matches!(u.location, Location::Space(_))
        })
        .count() as f64;
    let value = match alias {
        "gd" => 9.0 + (7.0 * slow_transports).min(20.0),
        "st" => 6.0 + (5.0 * producers).min(19.0),
        "nm" => 12.0,
        "aida" => {
            9.0 + (3.0 * (count(Kind::Carrier) + count(Kind::Destroyer) + count(Kind::Dreadnought)))
                .min(12.0)
        }
        "lwd" => {
            8.0 + (state
                .units
                .values()
                .filter(|u| u.owner != seat && u.kind.is_ship())
                .count() as f64
                / 2.0)
                .min(13.0)
        }
        "sar" => 5.0 + 3.0 * count(Kind::Mech),
        "da" | "nes" => {
            3.0 + 5.0 * (count(Kind::Dreadnought) + count(Kind::Flagship) + count(Kind::WarSun))
        }
        "hm" | "pm" => 14.0,
        "fl" | "td" => 5.0 + count(Kind::Infantry).min(10.0),
        _ => 3.0,
    };
    value * (1.0 + bias[5])
}
