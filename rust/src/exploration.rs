//! Exploration cards are drawn only after a tactical action is committed.
//! Decks and pending choices belong to the game controller.
use crate::{
    game::Player,
    hex::Hex,
    tactical::{Kind, Location, Seat, TacticalState, Unit},
};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, VecDeque},
    fs,
    path::Path,
};

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Card {
    pub id: String,
    pub name: String,
    #[serde(rename = "type")]
    pub trait_name: String,
    pub resolution: String,
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Offer {
    pub seat: Seat,
    pub system: Hex,
    pub planet: Option<String>,
    pub card: Card,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TraitChoice {
    pub seat: Seat,
    pub system: Hex,
    pub planet: String,
    pub traits: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Decks {
    pub decks: BTreeMap<String, Vec<Card>>,
    pub discards: BTreeMap<String, Vec<Card>>,
    pub fragments: BTreeMap<Seat, Vec<Card>>,
    pub pending: VecDeque<Offer>,
    pub face_up: Vec<Offer>,
    #[serde(default)]
    pub trait_choices: VecDeque<TraitChoice>,
}

impl Decks {
    /// A planet with multiple traits lets its controller choose the deck.
    pub fn explore_planet(
        &mut self,
        seat: Seat,
        system: Hex,
        planet: String,
        traits: &str,
        rng: &mut u64,
    ) {
        let mut options: Vec<String> = Vec::new();
        for name in traits.split(',').map(str::trim) {
            let name = name.to_uppercase();
            if matches!(name.as_str(), "CULTURAL" | "HAZARDOUS" | "INDUSTRIAL")
                && !options.contains(&name)
            {
                options.push(name);
            }
        }
        match options.as_slice() {
            [] => (),
            [trait_name] => self.draw(seat, system, Some(planet), trait_name, rng),
            _ => self.trait_choices.push_back(TraitChoice {
                seat,
                system,
                planet,
                traits: options,
            }),
        }
    }

    pub fn load(resources: &Path) -> Result<Self, String> {
        let mut result = Self::default();
        for file in ["explores.json", "codex3.json"] {
            let path = resources.join("data/explores").join(file);
            let data = fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
            let cards: Vec<Card> =
                serde_json::from_str(&data).map_err(|e| format!("{}: {e}", path.display()))?;
            for card in cards {
                result
                    .decks
                    .entry(card.trait_name.to_uppercase())
                    .or_default()
                    .push(card);
            }
        }
        Ok(result)
    }

    pub fn draw(
        &mut self,
        seat: Seat,
        system: Hex,
        planet: Option<String>,
        trait_name: &str,
        rng: &mut u64,
    ) {
        let deck = self.decks.entry(trait_name.to_uppercase()).or_default();
        if deck.is_empty() {
            deck.append(self.discards.entry(trait_name.to_uppercase()).or_default());
            crate::game::Game::shuffle(rng, deck);
        }
        if let Some(card) = deck.pop() {
            self.pending.push_back(Offer {
                seat,
                system,
                planet,
                card,
            });
        }
    }

    pub fn finish(&mut self, offer: Offer) {
        match offer.card.resolution.as_str() {
            "Fragment" => self
                .fragments
                .entry(offer.seat)
                .or_default()
                .push(offer.card),
            "Attach" => {}
            _ if offer.card.id.starts_with("ed") => self.face_up.push(offer),
            _ if matches!(offer.card.id.as_str(), "gw" | "gamma" | "mirage") => {}
            _ if offer.card.id == "ion" => self.face_up.push(offer),
            _ => self
                .discards
                .entry(offer.card.trait_name.to_uppercase())
                .or_default()
                .push(offer.card),
        }
    }
}

impl crate::game::Game {
    pub fn choose_exploration_trait(
        &mut self,
        seat: Seat,
        trait_name: &str,
    ) -> Result<(), &'static str> {
        let choice = self
            .exploration
            .trait_choices
            .front()
            .ok_or("No exploration trait choice")?;
        if choice.seat != seat || !choice.traits.iter().any(|t| t == trait_name) {
            return Err("Invalid exploration trait");
        }
        let choice = self.exploration.trait_choices.pop_front().unwrap();
        self.exploration.draw(
            seat,
            choice.system,
            Some(choice.planet),
            trait_name,
            &mut self.rng,
        );
        Ok(())
    }
}

fn on_planet(state: &TacticalState, offer: &Offer, kind: Kind) -> Vec<u64> {
    state.units.values().filter(|u| u.owner == offer.seat && u.kind == kind &&
        matches!(&u.location, Location::Planet { system, planet } if *system == offer.system && Some(planet) == offer.planet.as_ref()))
        .map(|u| u.id).collect()
}

pub fn choices(offer: &Offer, state: &TacticalState, player: &Player) -> Vec<String> {
    let id = offer.card.id.as_str();
    let mut options = Vec::new();
    if id.starts_with("mo") {
        if offer.planet.is_some() {
            options.push("place_infantry".into());
        }
        options.push("decline".into());
    } else if id.starts_with("vfs") || id.starts_with("exp") || id.starts_with("cm") {
        if !on_planet(state, offer, Kind::Mech).is_empty() {
            options.push("use_mech".into());
        }
        if !on_planet(state, offer, Kind::Infantry).is_empty() {
            options.push("remove_infantry".into());
        }
        options.push("decline".into());
    } else if id.starts_with("aw") {
        options.extend(["gain_commodities".into(), "convert_commodities".into()]);
    } else if id.starts_with("fb") {
        options.push("gain_commodity".into());
        if player.commodities > 0 {
            options.push("draw_card_commodity".into());
        }
        if *state.production.trade_goods.get(&offer.seat).unwrap_or(&0) > 0 {
            options.push("draw_card_trade_good".into());
        }
    } else if id.starts_with("lf") {
        options.push("gain_commodity".into());
        let mechs = state
            .units
            .values()
            .filter(|u| u.owner == offer.seat && u.kind == Kind::Mech)
            .count();
        if mechs < 4 {
            if player.commodities > 0 {
                options.push("place_mech_commodity".into());
            }
            if *state.production.trade_goods.get(&offer.seat).unwrap_or(&0) > 0 {
                options.push("place_mech_trade_good".into());
            }
        }
    } else if id.starts_with("ms") {
        options.extend(["replenish_commodities".into(), "convert_commodities".into()]);
    } else if id.starts_with("frln") {
        options.extend(["produce".into(), "decline".into()]);
    } else if id == "ion" {
        options.extend(["alpha".into(), "beta".into()]);
    }
    options
}

/// Apply the board and currency portion of an exploration. The caller handles
/// card draws and command allocation after validating the selected option.
pub fn apply(
    offer: &Offer,
    choice: Option<&str>,
    state: &mut TacticalState,
    player: &mut Player,
) -> Result<(u8, bool), &'static str> {
    let options = choices(offer, state, player);
    if (!options.is_empty() && !choice.is_some_and(|c| options.iter().any(|o| o == c)))
        || (options.is_empty() && choice.is_some())
    {
        return Err("Invalid exploration choice");
    }
    let id = offer.card.id.as_str();
    let seat = offer.seat;
    let mut draw = 0;
    let mut command = false;
    let mut add_goods = 0u16;
    let mut convert = 0u8;
    match choice.unwrap_or("") {
        "decline" => {}
        "place_infantry" | "place_mech_commodity" | "place_mech_trade_good" => {
            let kind = if id.starts_with("mo") {
                Kind::Infantry
            } else {
                Kind::Mech
            };
            let planet = offer.planet.clone().ok_or("Planet required")?;
            if choice == Some("place_mech_commodity") {
                player.commodities -= 1;
            }
            if choice == Some("place_mech_trade_good") {
                *state.production.trade_goods.entry(seat).or_default() -= 1;
            }
            let p = state
                .production
                .profiles
                .get(&(seat, kind))
                .ok_or("Missing unit profile")?;
            let uid = state
                .units
                .keys()
                .next_back()
                .copied()
                .unwrap_or(0)
                .checked_add(1)
                .ok_or("Unit IDs exhausted")?;
            state.units.insert(
                uid,
                Unit {
                    id: uid,
                    owner: seat,
                    kind,
                    location: Location::Planet {
                        system: offer.system,
                        planet,
                    },
                    move_value: p.move_value,
                    capacity: p.capacity,
                    capacity_used: p.capacity_used,
                    combat_hits_on: p.combat_hits_on,
                    combat_dice: p.combat_dice,
                    sustain: p.sustain,
                    damaged: false,
                },
            );
        }
        "use_mech" | "remove_infantry" => {
            if choice == Some("remove_infantry") {
                let unit = *on_planet(state, offer, Kind::Infantry)
                    .first()
                    .ok_or("No infantry")?;
                state.units.remove(&unit);
            }
            if id.starts_with("vfs") {
                command = true;
            } else if id.starts_with("exp") {
                if let Some(p) = &offer.planet {
                    state.production.exhausted.remove(&(seat, p.clone()));
                }
            } else {
                add_goods += 1;
            }
        }
        "gain_commodities" => {
            player.commodities = player
                .commodities
                .saturating_add(2)
                .min(player.commodity_limit)
        }
        "convert_commodities" => {
            convert = if id.starts_with("aw") {
                2
            } else {
                player.commodities
            }
        }
        "replenish_commodities" => player.commodities = player.commodity_limit,
        "gain_commodity" => {
            player.commodities = player
                .commodities
                .saturating_add(1)
                .min(player.commodity_limit)
        }
        "draw_card_commodity" => {
            player.commodities -= 1;
            draw = 1;
        }
        "draw_card_trade_good" => {
            *state.production.trade_goods.entry(seat).or_default() -= 1;
            draw = 1;
        }
        "alpha" | "beta" => {
            state
                .terrain
                .entry(offer.system)
                .or_default()
                .wormholes
                .insert(choice.unwrap().to_uppercase());
        }
        _ => {}
    }
    if choice != Some("decline") {
        match id {
            "ds" | "pw" | "toe" | "ls" | "mw" | "rw" | "dmz" | "warfare" | "biotic"
            | "cybernetic" | "propulsion" => {
                let planet = offer.planet.clone().ok_or("Planet required")?;
                let key = (offer.system, planet.clone());
                let (mut resources, mut influence) = match id {
                    "ds" => (2, 1),
                    "pw" => (0, 2),
                    "toe" => (0, 1),
                    "ls" => (1, 2),
                    "mw" => (2, 0),
                    "rw" => (1, 0),
                    _ => (0, 0),
                };
                if let Some(color) = match id {
                    "warfare" => Some("WARFARE"),
                    "biotic" => Some("BIOTIC"),
                    "cybernetic" => Some("CYBERNETIC"),
                    "propulsion" => Some("PROPULSION"),
                    _ => None,
                } {
                    if state.technology.specialties.contains_key(&key) {
                        resources = 1;
                        influence = 1;
                    } else {
                        state
                            .technology
                            .specialties
                            .insert(key.clone(), vec![color.into()]);
                    }
                }
                *state.production.resources.entry(key.clone()).or_default() += resources;
                *state.production.influence.entry(key.clone()).or_default() += influence;
                let info = state.planet_info.entry(key).or_default();
                info.attachments = info.attachments.saturating_add(1);
                if id == "toe" {
                    info.tomb_of_emphidia = true;
                }
                if id == "dmz" {
                    info.blocked = true;
                    info.blocked_by_exploration = true;
                    state.units.retain(|_, u| !matches!(&u.location, Location::Planet { system, planet: p }
                        if *system == offer.system && p == &planet && matches!(u.kind, Kind::Pds | Kind::SpaceDock)));
                    for u in state.units.values_mut() {
                        if matches!(&u.location, Location::Planet { system, planet: p } if *system == offer.system && p == &planet)
                        {
                            u.location = Location::Space(offer.system);
                        }
                    }
                }
            }
            "gw" | "gamma" => {
                state
                    .terrain
                    .entry(offer.system)
                    .or_default()
                    .wormholes
                    .insert("GAMMA".into());
            }
            "mirage" => {
                let key = (offer.system, "mirage".to_owned());
                state
                    .planets
                    .entry(offer.system)
                    .or_default()
                    .insert(key.1.clone());
                state.planet_owners.insert(key.clone(), seat);
                state.production.exhausted.insert((seat, key.1.clone()));
                state.planet_info.insert(
                    key.clone(),
                    crate::tactical::PlanetInfo {
                        trait_name: Some("CULTURAL".into()),
                        legendary: true,
                        ..Default::default()
                    },
                );
                state.production.resources.insert(key.clone(), 1);
                state.production.influence.insert(key, 2);
            }
            "dv1" | "dv2" => return Ok((draw, command)), // Secret draw handled by the controller.
            "minent" => {
                command = true;
                add_goods += 1;
            }
            "ent" => {
                command = true;
                add_goods += 2;
            }
            "majent" => {
                command = true;
                add_goods += 3;
            }
            "kel1" | "kel2" => {
                command = true;
            }
            _ => {}
        }
        if id.starts_with("lc") {
            draw = 2;
        }
    }
    let converted = convert.min(player.commodities);
    player.commodities -= converted;
    state.production.gain_trade_goods(seat, add_goods);
    *state.production.trade_goods.entry(seat).or_default() += u16::from(converted);
    Ok((draw, command))
}
