//! Technology research and unit upgrades. Strategic actions handle resource
//! payment separately; this module validates prerequisites and applies research.
use crate::{
    hex::Hex,
    production::Profile,
    tactical::{Abilities, Kind, Location, Seat, TacticalState},
};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

type Planet = (Hex, String);

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Technology {
    pub alias: String,
    #[serde(default)]
    pub name: String,
    pub types: Vec<String>,
    pub requirements: Option<String>,
    pub faction: Option<String>,
    #[serde(rename = "baseUpgrade")]
    pub base_upgrade: Option<String>,
    pub source: String,
}

impl Technology {
    pub fn is_upgrade(&self) -> bool {
        self.types.iter().any(|t| t == "UNITUPGRADE")
    }

    fn shares_color(&self, other: &Self) -> bool {
        self.types
            .iter()
            .filter_map(|t| color(t))
            .any(|c| other.types.iter().filter_map(|t| color(t)).any(|d| c == d))
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Upgrade {
    pub technology: String,
    pub faction: Option<String>,
    pub kind: Kind,
    pub profile: Profile,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Catalog {
    pub cards: BTreeMap<String, Technology>,
    pub upgrades: Vec<Upgrade>,
}

impl Catalog {
    pub fn new(cards: Vec<Technology>, upgrades: Vec<Upgrade>) -> Self {
        let cards = cards
            .into_iter()
            .filter(|t| {
                matches!(t.source.as_str(), "base" | "pok" | "codex1" | "codex4")
                    && !matches!(t.alias.as_str(), "md_base" | "md_c1" | "x89")
            })
            .map(|t| (t.alias.clone(), t))
            .collect();
        Self { cards, upgrades }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Research {
    pub catalog: Arc<Catalog>,
    pub factions: BTreeMap<Seat, String>,
    pub owned: BTreeMap<Seat, BTreeSet<String>>,
    pub exhausted: BTreeSet<(Seat, String)>,
    #[serde(with = "crate::serde_pairs")]
    pub specialties: BTreeMap<Planet, Vec<String>>,
    /// The technology currently copied by each Valefar token (0 = X, 1 = Y).
    #[serde(default, with = "crate::serde_pairs")]
    pub assimilators: BTreeMap<(Seat, u8), String>,
    /// Printed profiles retained while a faction upgrade is copied.
    #[serde(default, with = "crate::serde_pairs")]
    pub assimilator_base: BTreeMap<(Seat, Kind), Profile>,
}

fn color(name: &str) -> Option<char> {
    match name {
        "PROPULSION" => Some('B'),
        "BIOTIC" => Some('G'),
        "WARFARE" => Some('R'),
        "CYBERNETIC" => Some('Y'),
        _ => None,
    }
}

pub(crate) fn faction_matches(player: &str, faction: Option<&str>) -> bool {
    faction.is_none()
        || faction == Some(player)
        || (faction == Some("keleres") && matches!(player, "keleresm" | "keleresx" | "keleresa"))
}

// A planet can have multiple specialties. Match the selected planets together
// so the order of selection cannot prevent a valid combination.
fn cover_specialties(options: &[Vec<char>], needed: &[char]) -> Option<Vec<char>> {
    let Some((first, rest)) = options.split_first() else {
        return Some(needed.to_vec());
    };
    for color in first {
        if let Some(index) = needed.iter().position(|n| n == color) {
            let mut remaining = needed.to_vec();
            remaining.remove(index);
            if let Some(result) = cover_specialties(rest, &remaining) {
                return Some(result);
            }
        }
    }
    None
}

impl Research {
    pub fn has(&self, seat: Seat, alias: &str) -> bool {
        self.owned.get(&seat).is_some_and(|s| s.contains(alias))
    }

    pub fn available(&self, seat: Seat, alias: &str) -> bool {
        self.factions.get(&seat).is_some_and(|f| f != "nekro") && self.can_gain(seat, alias)
    }

    pub fn can_gain(&self, seat: Seat, alias: &str) -> bool {
        let Some(faction) = self.factions.get(&seat) else {
            return false;
        };
        let Some(card) = self.catalog.cards.get(alias) else {
            return false;
        };
        if self.has(seat, alias) || !faction_matches(faction, card.faction.as_deref()) {
            return false;
        }
        !self.catalog.cards.values().any(|t| {
            t.faction.as_deref() == Some(faction.as_str())
                && t.base_upgrade.as_deref() == Some(alias)
        })
    }

    pub fn movement(&self, seat: Seat) -> Abilities {
        let faction = self.factions.get(&seat).map(String::as_str);
        Abilities {
            antimass: self.has(seat, "amd"),
            light_wave: self.has(seat, "lwd"),
            gravity_drive: self.has(seat, "gd"),
            slipstream: faction == Some("ghost"),
            quantum_entanglement: faction == Some("ghost"),
            ignore_nebula: faction == Some("empyrean"),
            pass_supernova: faction == Some("muaat"),
            enter_supernova: self.has(seat, "mr"),
            ..Abilities::default()
        }
    }
}

impl crate::game::Game {
    /// Resolve technologies triggered immediately after a system is activated.
    pub(crate) fn activation_technologies(
        &self,
        state: &mut TacticalState,
        active: Seat,
        target: Hex,
    ) -> Result<(bool, bool), &'static str> {
        let owners: BTreeSet<_> = state
            .units
            .values()
            .filter_map(|u| {
                (u.owner != active && u.kind.is_ship() && u.location == Location::Space(target))
                    .then_some(u.owner)
            })
            .collect();
        let mut triggered = false;
        let mut fleet_check = false;
        let structures: Vec<_> = state
            .units
            .values()
            .filter_map(|u| {
                if !matches!(u.kind, Kind::Pds | Kind::SpaceDock)
                    || !state.technology.has(u.owner, "md")
                {
                    return None;
                }
                match &u.location {
                    Location::Planet { system, .. } if *system == target => {
                        Some((u.owner, u.location.clone()))
                    }
                    Location::Space(system) if *system == target => {
                        Some((u.owner, u.location.clone()))
                    }
                    _ => None,
                }
            })
            .collect();
        for (owner, location) in structures {
            Self::place_unit(state, owner, Kind::Infantry, location)?;
            triggered = true;
        }
        for owner in owners {
            if state.technology.has(owner, "ers") {
                state.production.gain_trade_goods(owner, 4);
                triggered = true;
            }
            if state.technology.has(owner, "ng") {
                let fleet = state.production.fleet_supply.entry(active).or_default();
                if *fleet > 0 {
                    *fleet -= 1;
                    triggered = true;
                    fleet_check = true;
                }
            }
        }
        Ok((triggered, fleet_check))
    }
}

impl TacticalState {
    /// Generic non-unit technologies that Divert Funding can return.
    pub fn divert_funding_returns(&self, seat: Seat) -> Vec<String> {
        self.technology
            .owned
            .get(&seat)
            .into_iter()
            .flatten()
            .filter(|alias| {
                self.technology
                    .catalog
                    .cards
                    .get(*alias)
                    .is_some_and(|card| card.faction.is_none() && !card.is_upgrade())
            })
            .cloned()
            .collect()
    }

    pub(crate) fn return_generic_technology(
        &mut self,
        seat: Seat,
        alias: &str,
    ) -> Result<(), &'static str> {
        if !self.divert_funding_returns(seat).iter().any(|t| t == alias) {
            return Err("Choose an owned generic non-unit technology");
        }
        self.technology.owned.get_mut(&seat).unwrap().remove(alias);
        self.technology.exhausted.remove(&(seat, alias.into()));
        self.technology
            .assimilators
            .retain(|(owner, _), technology| *owner != seat || technology != alias);
        if alias == "st" {
            self.production.sarween.remove(&seat);
        }
        Ok(())
    }

    pub fn technologies_for_specialty(&self, seat: Seat, planet: &(Hex, String)) -> Vec<String> {
        let Some(specialties) = self.technology.specialties.get(planet) else {
            return Vec::new();
        };
        let colors: BTreeSet<_> = specialties.iter().filter_map(|s| color(s)).collect();
        self.technology
            .catalog
            .cards
            .values()
            .filter(|card| {
                !card.is_upgrade()
                    && card
                        .types
                        .iter()
                        .filter_map(|t| color(t))
                        .any(|c| colors.contains(&c))
                    && self.technology.can_gain(seat, &card.alias)
            })
            .map(|card| card.alias.clone())
            .collect()
    }

    /// Technologies eligible for a single replacement by Genetic Memory.
    pub fn technology_swap_targets(&self, seat: Seat, from: &str) -> Vec<String> {
        let Some(old) = self.technology.catalog.cards.get(from) else {
            return Vec::new();
        };
        if !self.technology.has(seat, from) || old.is_upgrade() || from == "iihq" {
            return Vec::new();
        }
        self.technology
            .catalog
            .cards
            .values()
            .filter(|card| {
                !card.is_upgrade()
                    && card.faction.is_none()
                    && old.shares_color(card)
                    && self.technology.can_gain(seat, &card.alias)
            })
            .map(|card| card.alias.clone())
            .collect()
    }

    /// Apply all replacements together. A returned technology cannot be taken again.
    pub(crate) fn replace_technologies(
        &mut self,
        seat: Seat,
        swaps: &[(String, String)],
    ) -> Result<(), &'static str> {
        let mut returned = BTreeSet::new();
        let mut gained = BTreeSet::new();
        for (from, to) in swaps {
            if !returned.insert(from.clone())
                || !gained.insert(to.clone())
                || !self.technology_swap_targets(seat, from).contains(to)
            {
                return Err("Invalid technology replacement");
            }
        }
        let mut next = self.clone();
        for from in returned {
            next.technology.owned.entry(seat).or_default().remove(&from);
            next.technology.exhausted.remove(&(seat, from.clone()));
            if from == "st" {
                next.production.sarween.remove(&seat);
            }
        }
        for (_, to) in swaps {
            next.gain_technology(seat, to)?;
        }
        *self = next;
        Ok(())
    }

    /// Find a legal research payment for a computer player, preferring fewer
    /// specialty planets. Each candidate is validated by the normal research path.
    pub fn find_research_plan(&self, seat: Seat) -> Option<(String, Vec<String>, bool)> {
        self.find_research_plan_matching(seat, None, |_| true)
    }

    pub fn find_research_plan_matching(
        &self,
        seat: Seat,
        only: Option<&str>,
        accepts: impl Fn(&Self) -> bool,
    ) -> Option<(String, Vec<String>, bool)> {
        fn combinations(
            planets: &[String],
            start: usize,
            count: usize,
            selected: &mut Vec<String>,
            test: &mut impl FnMut(&[String]) -> bool,
        ) -> bool {
            if selected.len() == count {
                return test(selected);
            }
            for i in start..planets.len() {
                selected.push(planets[i].clone());
                if combinations(planets, i + 1, count, selected, test) {
                    return true;
                }
                selected.pop();
            }
            false
        }
        let planets: Vec<_> = self
            .planet_owners
            .iter()
            .filter_map(|(key, &owner)| {
                (owner == seat
                    && self.technology.specialties.contains_key(key)
                    && (self.technology.has(seat, "pa")
                        || !self.production.exhausted.contains(&(seat, key.1.clone()))))
                .then(|| key.1.clone())
            })
            .collect();
        let mut cards: Vec<_> = self
            .technology
            .catalog
            .cards
            .values()
            .filter(|c| {
                only.is_none_or(|alias| c.alias == alias)
                    && self.technology.available(seat, &c.alias)
            })
            .collect();
        cards.sort_by_key(|c| (c.requirements.as_deref().unwrap_or("").len(), &c.alias));
        for card in cards {
            let max = card
                .requirements
                .as_deref()
                .unwrap_or("")
                .len()
                .min(planets.len());
            for count in 0..=max {
                let mut selected = Vec::new();
                let mut aida_used = false;
                let found = combinations(&planets, 0, count, &mut selected, &mut |chosen| {
                    for aida in [false, true] {
                        let mut next = self.clone();
                        if next.research(seat, &card.alias, chosen, aida).is_ok() && accepts(&next)
                        {
                            aida_used = aida;
                            return true;
                        }
                    }
                    false
                });
                if found {
                    return Some((card.alias.clone(), selected, aida_used));
                }
            }
        }
        None
    }

    fn apply_upgrade_profile(&mut self, seat: Seat, kind: Kind, p: Profile) {
        for unit in self
            .units
            .values_mut()
            .filter(|u| u.owner == seat && u.kind == kind)
        {
            unit.move_value = p.move_value;
            unit.capacity = p.capacity;
            unit.capacity_used = p.capacity_used;
            unit.combat_hits_on = p.combat_hits_on;
            unit.combat_dice = p.combat_dice;
            unit.sustain = p.sustain;
        }
        self.production.profiles.insert((seat, kind), p);
    }

    fn copied_upgrade(&self, seat: Seat, kind: Kind) -> Option<Upgrade> {
        self.technology
            .assimilators
            .iter()
            .filter(|((owner, _), _)| *owner == seat)
            .find_map(|(_, alias)| {
                self.technology
                    .catalog
                    .upgrades
                    .iter()
                    .find(|u| &u.technology == alias && u.kind == kind)
                    .cloned()
            })
    }

    fn restore_upgrade_profile(&mut self, seat: Seat, kind: Kind) {
        let faction = self
            .technology
            .factions
            .get(&seat)
            .map(String::as_str)
            .unwrap_or("");
        let profile = self
            .copied_upgrade(seat, kind)
            .map(|u| u.profile)
            .or_else(|| {
                self.technology
                    .catalog
                    .upgrades
                    .iter()
                    .filter(|u| {
                        u.kind == kind
                            && self.technology.has(seat, &u.technology)
                            && faction_matches(faction, u.faction.as_deref())
                    })
                    .max_by_key(|u| u.faction.is_some())
                    .map(|u| u.profile.clone())
            })
            .or_else(|| self.technology.assimilator_base.get(&(seat, kind)).cloned());
        if let Some(profile) = profile {
            self.apply_upgrade_profile(seat, kind, profile);
        }
    }

    /// Gain another player's technology through a Nekro faction ability.
    /// Faction technologies use a Valefar token, which can replace an earlier copy.
    pub fn gain_from_player(
        &mut self,
        seat: Seat,
        source: Seat,
        alias: &str,
        token: Option<u8>,
    ) -> Result<(), &'static str> {
        if alias == "iihq" {
            return Err("I.I.H.Q. Modernization cannot receive an assimilator token");
        }
        if seat == source
            || self.technology.factions.get(&seat).map(String::as_str) != Some("nekro")
            || !self.technology.has(source, alias)
            || self.technology.has(seat, alias)
        {
            return Err("Technology cannot be gained from this player");
        }
        let card = self
            .technology
            .catalog
            .cards
            .get(alias)
            .ok_or("Unknown technology")?;
        if card.faction.is_none() {
            if token.is_some() {
                return Err("A generic technology does not use a Valefar token");
            }
            return self.gain_technology(seat, alias);
        }
        let token = token.filter(|t| *t < 2).ok_or("Choose a Valefar token")?;
        let upgrade = if card.is_upgrade() {
            self.technology
                .catalog
                .upgrades
                .iter()
                .find(|u| u.technology == alias)
                .cloned()
                .ok_or("Unit upgrade profile is missing")?
                .into()
        } else {
            None
        };
        let upgrade: Option<Upgrade> = upgrade;
        if let Some(ref u) = upgrade {
            if let Some((&(_, existing_token), _)) =
                self.technology
                    .assimilators
                    .iter()
                    .find(|((owner, _), id)| {
                        *owner == seat
                            && self
                                .technology
                                .catalog
                                .upgrades
                                .iter()
                                .any(|p| &p.technology == *id && p.kind == u.kind)
                    })
            {
                if existing_token != token {
                    return Err("Use the token copying the previous unit upgrade");
                }
            }
        }
        if let Some(old) = self.technology.assimilators.remove(&(seat, token)) {
            self.technology.owned.entry(seat).or_default().remove(&old);
            let old_kind = self
                .technology
                .catalog
                .upgrades
                .iter()
                .find(|u| u.technology == old)
                .map(|u| u.kind);
            if let Some(kind) = old_kind {
                self.restore_upgrade_profile(seat, kind);
            }
            if matches!(old.as_str(), "ws" | "pws2")
                && !self.technology.has(seat, "ws")
                && !self.technology.has(seat, "pws2")
            {
                self.production.war_sun.remove(&seat);
                self.units
                    .retain(|_, u| u.owner != seat || u.kind != Kind::WarSun);
            }
            if old == "st" {
                self.production.sarween.remove(&seat);
            }
        }
        if let Some(ref u) = upgrade {
            if let Some(base) = self.production.profiles.get(&(seat, u.kind)).cloned() {
                self.technology
                    .assimilator_base
                    .entry((seat, u.kind))
                    .or_insert(base);
            }
        }
        self.technology
            .assimilators
            .insert((seat, token), alias.into());
        self.technology
            .owned
            .entry(seat)
            .or_default()
            .insert(alias.into());
        if matches!(alias, "ws" | "pws2") {
            self.production.war_sun.insert(seat);
        }
        if alias == "st" {
            self.production.sarween.insert(seat);
        }
        if let Some(u) = upgrade {
            self.apply_upgrade_profile(seat, u.kind, u.profile);
        }
        Ok(())
    }

    /// Research a card using selected specialty planets and optionally AI
    /// Development Algorithm. All choices are validated before state changes.
    pub fn research(
        &mut self,
        seat: Seat,
        alias: &str,
        planets: &[String],
        use_aida: bool,
    ) -> Result<(), &'static str> {
        self.research_with_ignore(seat, alias, planets, use_aida, false)
    }

    pub(crate) fn research_with_ignore(
        &mut self,
        seat: Seat,
        alias: &str,
        planets: &[String],
        use_aida: bool,
        ignore_one: bool,
    ) -> Result<(), &'static str> {
        if !self.technology.available(seat, alias) {
            return Err("Technology unavailable");
        }
        let tech = &self.technology.catalog.cards[alias];
        let mut needed: Vec<char> = tech.requirements.as_deref().unwrap_or("").chars().collect();
        if needed.iter().any(|c| !matches!(c, 'B' | 'G' | 'R' | 'Y')) {
            return Err("Unsupported prerequisite");
        }
        if self.publicized_schematics
            && matches!(alias, "ws" | "pws2")
            && self
                .technology
                .owned
                .values()
                .any(|owned| owned.contains("ws") || owned.contains("pws2"))
        {
            needed.clear();
        }
        if let Some(owned) = self.technology.owned.get(&seat) {
            for card in owned
                .iter()
                .filter_map(|id| self.technology.catalog.cards.get(id))
            {
                if !card.is_upgrade() {
                    for c in card.types.iter().filter_map(|t| color(t)) {
                        if let Some(i) = needed.iter().position(|&n| n == c) {
                            needed.remove(i);
                        }
                    }
                }
            }
        }
        let mut seen = BTreeSet::new();
        let mut exhaust = Vec::new();
        let mut options = Vec::new();
        for planet in planets {
            if !seen.insert(planet.clone()) {
                return Err("Duplicate specialty planet");
            }
            let key = self
                .planet_owners
                .iter()
                .find_map(|(key, &owner)| (owner == seat && &key.1 == planet).then_some(key))
                .ok_or("Planet is not controlled")?;
            let specialties = self
                .technology
                .specialties
                .get(key)
                .ok_or("No technology specialty")?;
            let psycho = self.technology.has(seat, "pa");
            if !psycho && self.production.exhausted.contains(&(seat, planet.clone())) {
                return Err("Specialty planet exhausted");
            }
            options.push(specialties.iter().filter_map(|s| color(s)).collect());
            if !psycho {
                exhaust.push(planet.clone());
            }
        }
        needed = cover_specialties(&options, &needed)
            .ok_or("Specialty does not satisfy a prerequisite")?;
        if self.technology.factions.get(&seat).map(String::as_str) == Some("jolnar")
            && !tech.is_upgrade()
            && !needed.is_empty()
        {
            needed.pop();
        }
        if use_aida {
            if !tech.is_upgrade()
                || !self.technology.has(seat, "aida")
                || self.technology.exhausted.contains(&(seat, "aida".into()))
                || needed.is_empty()
            {
                return Err("AI Development Algorithm unavailable");
            }
            needed.pop();
        }
        if ignore_one {
            needed.pop().ok_or("No prerequisite remains to ignore")?;
        }
        if !needed.is_empty() {
            return Err("Prerequisites not met");
        }

        self.gain_technology(seat, alias)?;
        for planet in exhaust {
            self.production.exhausted.insert((seat, planet));
        }
        if use_aida {
            self.technology.exhausted.insert((seat, "aida".into()));
        }
        Ok(())
    }

    /// Gain a technology without researching it or satisfying prerequisites.
    pub fn gain_technology(&mut self, seat: Seat, alias: &str) -> Result<(), &'static str> {
        if !self.technology.can_gain(seat, alias) {
            return Err("Technology unavailable");
        }
        let upgrade = self.technology.catalog.cards[alias].is_upgrade();
        let faction = self.technology.factions[&seat].as_str();
        let profile = if upgrade {
            self.technology
                .catalog
                .upgrades
                .iter()
                .filter(|u| u.technology == alias && faction_matches(faction, u.faction.as_deref()))
                .max_by_key(|u| u.faction.is_some())
                .cloned()
        } else {
            None
        };
        if upgrade && profile.is_none() {
            return Err("Unit upgrade profile is missing");
        }
        self.technology
            .owned
            .entry(seat)
            .or_default()
            .insert(alias.into());
        match alias {
            "ws" | "pws2" => {
                self.production.war_sun.insert(seat);
            }
            "st" => {
                self.production.sarween.insert(seat);
            }
            _ => {}
        }
        if let Some(upgrade) = profile {
            let p = self
                .copied_upgrade(seat, upgrade.kind)
                .map_or(upgrade.profile, |u| u.profile);
            self.apply_upgrade_profile(seat, upgrade.kind, p);
        }
        Ok(())
    }
}
