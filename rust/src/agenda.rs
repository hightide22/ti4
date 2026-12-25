//! Agenda voting and the supported laws and directives. Voting exhausts
//! planets until the end of the second agenda.
use crate::{
    board::Board,
    game::Game,
    hex::Hex,
    tactical::{Kind, Location, Seat, TacticalState},
};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet, VecDeque},
    fs,
    path::Path,
};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Card {
    pub alias: String,
    pub name: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub target: String,
    pub text1: String,
    #[serde(default)]
    pub text2: String,
}

// Only cards whose effects are implemented are included in the current deck.
const SUPPORTED: &[&str] = &[
    "secret",
    "economic_equality",
    "incentive",
    "conventions",
    "travel_ban",
    "wormhole_recon",
    "disarmament",
    "core_mining",
    "demilitarized_zone",
    "shared_research",
    "conscription",
    "sanctions",
    "mutiny",
    "unconventional",
    "plowshares",
    "standardization",
    "minister_antiquities",
    "minister_policy",
    "minister_sciences",
    "minister_exploration",
    "senate_sanctuary",
    "terraforming_initiative",
    "representative_government",
    "rep_govt",
    "seed_empire",
    "minister_commerce",
    "regulations",
    "censure",
    "execution",
    "constitution",
    "abolishment",
    "cladenstine",
    "rearmament",
    "arms_reduction",
    "articles_war",
    "defense_act",
    "schematics",
    "prophecy",
    "checks",
    "revolution",
    "warrant",
    "grant_reallocation",
    "committee",
    "artifact",
    "redistribution",
    "classified",
];

// The expansion replaces or removes these base-game agendas during setup.
const POK_REMOVED_BASE: &[&str] = &[
    "core_mining",
    "demilitarized_zone",
    "holy_planet_of_ixth",
    "representative_government",
    "rt_biotic",
    "rt_cybernetic",
    "rt_propulsion",
    "rt_warfare",
    "senate_sanctuary",
    "shard_of_the_throne",
    "terraforming_initiative",
    "crown_of_emphidia",
    "crown_of_thalnos",
];

pub fn load(resources: &Path) -> Result<Vec<Card>, String> {
    let mut cards = Vec::new();
    for file in ["base.json", "pok.json"] {
        let path = resources.join("data/agendas").join(file);
        let data = fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let entries: Vec<Card> = serde_json::from_str(&data).map_err(|e| e.to_string())?;
        cards.extend(entries.into_iter().filter(|c| {
            SUPPORTED.contains(&c.alias.as_str())
                && (file != "base.json" || !POK_REMOVED_BASE.contains(&c.alias.as_str()))
        }));
    }
    Ok(cards)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Law {
    pub card: Card,
    pub target: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Vote {
    pub seat: Seat,
    pub outcome: Option<String>,
    pub votes: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RiderKind {
    Construction,
    Diplomacy,
    Imperial,
    Leadership,
    Politics,
    Technology,
    Trade,
    Warfare,
    Sanction,
}

impl RiderKind {
    pub fn from_alias(alias: &str) -> Option<Self> {
        Some(match alias {
            "const_rider" => Self::Construction,
            "diplo_rider" => Self::Diplomacy,
            "imp_rider" => Self::Imperial,
            "lead_rider" => Self::Leadership,
            "politic_rider" => Self::Politics,
            "tech_rider" => Self::Technology,
            "trade_rider" => Self::Trade,
            "war_rider" => Self::Warfare,
            "sanction" => Self::Sanction,
            _ => return None,
        })
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ActionRider {
    pub seat: Seat,
    pub kind: RiderKind,
    pub outcome: String,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub enum TokenPool {
    Tactical,
    Fleet,
    Strategic,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum DirectiveChoice {
    RemoveTokens {
        seat: Seat,
        remaining: u8,
    },
    PlaceMech {
        seat: Seat,
    },
    DestroyShip {
        seat: Seat,
        kind: Kind,
    },
    DestroyPds {
        seat: Seat,
        planet: Option<(Hex, String)>,
    },
    ReadyPlanet {
        seat: Seat,
        remaining: u8,
    },
    ExhaustPlanet {
        seat: Seat,
        remaining: usize,
    },
    DestroyNonFighter {
        seat: Seat,
    },
    GainTechnology {
        seat: Seat,
        options: Vec<TechnologyGain>,
        #[serde(default)]
        combat: bool,
    },
    Reclamation {
        seat: Seat,
        kind: Kind,
    },
    ResearchGrant {
        seat: Seat,
        options: Vec<String>,
    },
    CommanderTradeGood {
        seat: Seat,
        faction: String,
    },
    CommanderActionCard {
        seat: Seat,
    },
    FreeResearch {
        seat: Seat,
        remaining: u8,
    },
    DestroyInSystem {
        seat: Seat,
        system: Hex,
        remaining: u8,
    },
    RedistributionChoose {
        seat: Seat,
        system: Hex,
        planet: String,
    },
    RedistributionPlace {
        seat: Seat,
        system: Hex,
        planet: String,
    },
    RiderUnit {
        seat: Seat,
        kind: Kind,
    },
    RiderDiplomacy {
        seat: Seat,
    },
    RiderCommands {
        seat: Seat,
        count: u8,
    },
    NekroAgent {
        seat: Seat,
    },
    ArborecAgent {
        seat: Seat,
        ship: u64,
    },
    NaazAgent {
        seat: Seat,
        target: Seat,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct TechnologyGain {
    pub source: Seat,
    pub alias: String,
    pub token: Option<u8>,
}

impl DirectiveChoice {
    pub fn seat(&self) -> Seat {
        match *self {
            Self::RemoveTokens { seat, .. }
            | Self::PlaceMech { seat }
            | Self::DestroyShip { seat, .. }
            | Self::DestroyPds { seat, .. }
            | Self::ReadyPlanet { seat, .. }
            | Self::ExhaustPlanet { seat, .. }
            | Self::DestroyNonFighter { seat }
            | Self::Reclamation { seat, .. }
            | Self::ResearchGrant { seat, .. }
            | Self::CommanderTradeGood { seat, .. }
            | Self::CommanderActionCard { seat }
            | Self::FreeResearch { seat, .. }
            | Self::DestroyInSystem { seat, .. }
            | Self::RedistributionChoose { seat, .. }
            | Self::RedistributionPlace { seat, .. }
            | Self::RiderUnit { seat, .. }
            | Self::RiderDiplomacy { seat }
            | Self::RiderCommands { seat, .. }
            | Self::NekroAgent { seat }
            | Self::ArborecAgent { seat, .. }
            | Self::NaazAgent { seat, .. }
            | Self::GainTechnology { seat, .. } => seat,
        }
    }
}

pub enum DirectiveDecision {
    Token(TokenPool),
    DiscardAction(usize),
    ReplaceShip(Kind),
    Planet(Hex, String),
    Unit(u64),
    Technology(TechnologyGain),
    Grant(String),
    Decline,
    Place(bool),
    Player(Seat),
    System(Hex),
    Allocation(crate::game::Allocation),
    Research {
        alias: String,
        specialties: Vec<String>,
        aida: bool,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Session {
    pub card: Card,
    pub number: u8,
    pub order: Vec<Seat>,
    pub votes: Vec<Vote>,
    pub tied: Vec<String>,
    #[serde(default)]
    pub pending_outcome: Option<String>,
    #[serde(default)]
    pub prediction_decided: bool,
    #[serde(default)]
    pub prediction: Option<(Seat, String)>,
    #[serde(default)]
    pub quash_decided: bool,
    #[serde(default)]
    pub keleres_rider_decided: bool,
    #[serde(default)]
    pub keleres_rider: Option<(usize, String)>,
    #[serde(default)]
    pub committee_decided: bool,
    #[serde(default)]
    pub action_riders: Vec<ActionRider>,
    #[serde(default)]
    pub reveal_order: Vec<Seat>,
    #[serde(default)]
    pub rider_cursor: usize,
    #[serde(default)]
    pub rider_passed: BTreeSet<Seat>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct State {
    pub deck: Vec<Card>,
    pub discard: Vec<Card>,
    pub laws: Vec<Law>,
    pub session: Option<Session>,
    #[serde(default)]
    pub exhaust_cultural: BTreeSet<Seat>,
    #[serde(default)]
    pub cannot_vote: BTreeSet<Seat>,
    #[serde(default)]
    pub exhaust_homes: bool,
    #[serde(default)]
    pub directives: VecDeque<DirectiveChoice>,
    #[serde(default)]
    pub advance_after_directives: Option<u8>,
    #[serde(default)]
    pub exhaust_specialties: bool,
    #[serde(default)]
    pub ready_three: bool,
    #[serde(default)]
    pub ready_selection_pending: bool,
    #[serde(default)]
    pub exhaust_for_technology: bool,
    #[serde(default)]
    pub galactic_threat_used: bool,
    #[serde(default)]
    pub artifact_roll: Option<u8>,
    #[serde(default)]
    pub home_systems: BTreeSet<Hex>,
    #[serde(default)]
    pub retired_secrets: Vec<crate::game::Card>,
}

impl State {
    pub fn new(deck: Vec<Card>) -> Self {
        Self {
            deck,
            ..Self::default()
        }
    }

    pub(crate) fn open(
        &mut self,
        board: &Board,
        speaker: Seat,
        count: usize,
        number: u8,
    ) -> Result<(), &'static str> {
        let card = self.deck.pop().ok_or("No agenda available")?;
        let mut homes: Vec<_> = board.tiles().filter(|t| t.faction.is_some()).collect();
        homes.sort_by_key(|t| t.position);
        if homes.len() != count {
            return Err("Invalid agenda seating");
        }
        self.home_systems = board
            .tiles()
            .filter(|t| board.is_home_system(t.position))
            .map(|t| t.position)
            .collect();
        let mut order: Vec<_> = (0..count).collect();
        order.sort_by(|&a, &b| {
            let angle = |i: usize| {
                let (x, y) = homes[i].position.world();
                y.atan2(x)
            };
            angle(b).total_cmp(&angle(a))
        });
        let speaker_index = order
            .iter()
            .position(|&s| s == speaker)
            .ok_or("Invalid speaker")?;
        let mut reveal_order = order.clone();
        reveal_order.rotate_left(speaker_index);
        order.rotate_left((speaker_index + 1) % count);
        order.retain(|seat| !self.cannot_vote.contains(seat));
        self.session = Some(Session {
            card,
            number,
            order,
            votes: Vec::new(),
            tied: Vec::new(),
            pending_outcome: None,
            prediction_decided: false,
            prediction: None,
            quash_decided: false,
            keleres_rider_decided: false,
            keleres_rider: None,
            committee_decided: false,
            action_riders: Vec::new(),
            reveal_order,
            rider_cursor: 0,
            rider_passed: BTreeSet::new(),
        });
        Ok(())
    }

    pub fn owned_by(&self, alias: &str, seat: Seat) -> bool {
        self.laws
            .iter()
            .any(|l| l.card.alias == alias && l.target == format!("player:{seat}"))
    }

    pub fn has_law(&self, alias: &str) -> bool {
        self.laws.iter().any(|l| l.card.alias == alias)
    }

    pub fn single_vote(&self) -> bool {
        self.has_law("rep_govt") || self.has_law("representative_government")
    }

    pub fn current(&self, speaker: Seat) -> Option<Seat> {
        let s = self.session.as_ref()?;
        if !s.tied.is_empty() {
            Some(speaker)
        } else {
            s.order.get(s.votes.len()).copied()
        }
    }
}

impl Game {
    pub fn action_rider_cards(&self, seat: Seat) -> Vec<String> {
        if !self.can_play_actions(seat) {
            return Vec::new();
        }
        self.players[seat]
            .actions
            .iter()
            .filter(|c| {
                RiderKind::from_alias(&c.alias).is_some_and(|kind| {
                    !self.agenda.session.as_ref().is_some_and(|session| {
                        session.action_riders.iter().any(|rider| rider.kind == kind)
                    })
                })
            })
            .map(|c| c.alias.clone())
            .collect()
    }

    pub fn pending_action_rider(&self) -> Option<Seat> {
        if self.pending_quash().is_some()
            || self.pending_political_secret().is_some()
            || self.pending_galactic_threat().is_some()
            || self.pending_keleres_rider().is_some()
        {
            return None;
        }
        let session = self.agenda.session.as_ref()?;
        if !session.votes.is_empty() {
            return None;
        }
        let order: Vec<_> = if session.reveal_order.is_empty() {
            (0..self.players.len()).collect()
        } else {
            session.reveal_order.clone()
        };
        (0..order.len())
            .map(|i| order[(session.rider_cursor + i) % order.len()])
            .find(|s| !session.rider_passed.contains(s) && !self.action_rider_cards(*s).is_empty())
    }

    pub fn play_action_rider(
        &mut self,
        state: &TacticalState,
        seat: Seat,
        choice: Option<(&str, &str)>,
    ) -> Result<(), &'static str> {
        if self.pending_action_rider() != Some(seat) {
            return Err("Action rider unavailable");
        }
        let order = self.agenda.session.as_ref().unwrap().reveal_order.clone();
        let next_cursor = order
            .iter()
            .position(|&s| s == seat)
            .map_or(0, |i| (i + 1) % order.len());
        if let Some((alias, outcome)) = choice {
            let kind = RiderKind::from_alias(alias).ok_or("Unknown rider")?;
            if !self.action_rider_cards(seat).iter().any(|a| a == alias)
                || !self
                    .agenda_options(state)
                    .iter()
                    .any(|(id, _)| id == outcome)
            {
                return Err("Choose a rider and an eligible outcome");
            }
            self.discard_played_action(seat, alias)?;
            let session = self.agenda.session.as_mut().unwrap();
            session.action_riders.push(ActionRider {
                seat,
                kind,
                outcome: outcome.into(),
            });
            if kind != RiderKind::Sanction {
                session.order.retain(|&s| s != seat);
            }
            session.rider_passed.clear();
            session.rider_cursor = next_cursor;
            if session.order.is_empty() {
                let tied = self
                    .agenda_options(state)
                    .into_iter()
                    .map(|(id, _)| id)
                    .collect();
                self.agenda.session.as_mut().unwrap().tied = tied;
            }
        } else {
            let session = self.agenda.session.as_mut().unwrap();
            session.rider_passed.insert(seat);
            session.rider_cursor = next_cursor;
        }
        Ok(())
    }

    pub fn rider_unit_targets(
        &self,
        state: &TacticalState,
        seat: Seat,
        kind: Kind,
    ) -> Vec<Location> {
        if crate::production::limit(kind).is_some_and(|limit| {
            state
                .units
                .values()
                .filter(|u| u.owner == seat && u.kind == kind)
                .count()
                >= limit
        }) {
            return Vec::new();
        }
        if kind == Kind::Dreadnought {
            return state
                .units
                .values()
                .filter(|u| u.owner == seat && u.kind.is_ship())
                .filter_map(|u| match u.location {
                    Location::Space(h) => Some(h),
                    _ => None,
                })
                .collect::<BTreeSet<_>>()
                .into_iter()
                .map(Location::Space)
                .collect();
        }
        if kind != Kind::SpaceDock {
            return Vec::new();
        }
        state
            .planet_owners
            .iter()
            .filter(|(_, &owner)| owner == seat)
            .filter(|(key, _)| !state.planet_info.get(*key).is_some_and(|p| p.blocked))
            .filter_map(|((h, p), _)| {
                let location = if self.players[seat].faction == "saar" {
                    Location::Space(*h)
                } else {
                    Location::Planet {
                        system: *h,
                        planet: p.clone(),
                    }
                };
                (self.players[seat].faction == "saar"
                    || !state
                        .units
                        .values()
                        .any(|u| u.kind == kind && u.location == location))
                .then_some(location)
            })
            .collect::<Vec<_>>()
    }

    pub fn rider_diplomacy_targets(&self, state: &TacticalState, seat: Seat) -> Vec<Hex> {
        state
            .planet_owners
            .iter()
            .filter_map(|((h, _), &owner)| (owner == seat).then_some(*h))
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect()
    }

    fn queue_rider_commands(&mut self, state: &TacticalState, seat: Seat, count: u8) {
        let count = self.reinforcements(state, seat).min(u16::from(count)) as u8;
        if count > 0 {
            self.agenda
                .directives
                .push_back(DirectiveChoice::RiderCommands { seat, count });
        }
    }

    fn award_action_riders(&mut self, state: &mut TacticalState, session: &Session, outcome: &str) {
        for rider in session
            .action_riders
            .iter()
            .filter(|r| r.outcome == outcome)
        {
            let seat = rider.seat;
            match rider.kind {
                RiderKind::Imperial => {
                    self.players[seat].points = self.players[seat].points.saturating_add(1)
                }
                RiderKind::Trade => state.production.gain_trade_goods(seat, 5),
                RiderKind::Politics => {
                    self.draw_actions(seat, 3);
                    self.speaker = seat;
                }
                RiderKind::Leadership => self.queue_rider_commands(state, seat, 3),
                RiderKind::Technology => {
                    if self.players[seat].faction == "nekro" {
                        self.queue_rider_commands(state, seat, 3);
                    } else {
                        self.agenda
                            .directives
                            .push_back(DirectiveChoice::FreeResearch { seat, remaining: 1 });
                    }
                }
                RiderKind::Construction | RiderKind::Warfare => {
                    let kind = if rider.kind == RiderKind::Construction {
                        Kind::SpaceDock
                    } else {
                        Kind::Dreadnought
                    };
                    if !self.rider_unit_targets(state, seat, kind).is_empty() {
                        self.agenda
                            .directives
                            .push_back(DirectiveChoice::RiderUnit { seat, kind });
                    }
                }
                RiderKind::Diplomacy => {
                    if !self.rider_diplomacy_targets(state, seat).is_empty() {
                        self.agenda
                            .directives
                            .push_back(DirectiveChoice::RiderDiplomacy { seat });
                    }
                }
                RiderKind::Sanction => {
                    let voters: BTreeSet<_> = session
                        .votes
                        .iter()
                        .filter(|v| v.outcome.as_deref() == Some(outcome) && v.votes > 0)
                        .map(|v| v.seat)
                        .collect();
                    for voter in voters {
                        let fleet = state.production.fleet_supply.entry(voter).or_default();
                        *fleet = fleet.saturating_sub(1);
                    }
                }
            }
        }
    }

    pub fn redistribution_candidates(&self) -> Vec<Seat> {
        let Some(minimum) = self.players.iter().map(|p| p.points).min() else {
            return Vec::new();
        };
        self.players
            .iter()
            .enumerate()
            .filter_map(|(seat, p)| (p.points == minimum).then_some(seat))
            .collect()
    }

    fn can_place_redistribution(
        &self,
        state: &TacticalState,
        seat: Seat,
        system: Hex,
        planet: &str,
    ) -> bool {
        !state
            .planet_info
            .get(&(system, planet.into()))
            .is_some_and(|p| p.blocked)
            && state
                .units
                .values()
                .filter(|u| u.owner == seat && u.kind == Kind::Infantry)
                .count()
                < crate::production::limit(Kind::Infantry).unwrap_or(usize::MAX)
    }

    fn unit_system(state: &TacticalState, id: u64) -> Option<Hex> {
        match &state.units.get(&id)?.location {
            Location::Space(h) | Location::Planet { system: h, .. } => Some(*h),
            Location::Cargo { carrier } => match state.units.get(carrier)?.location {
                Location::Space(h) => Some(h),
                _ => None,
            },
        }
    }

    pub fn directive_system_units(
        &self,
        state: &TacticalState,
        seat: Seat,
        system: Hex,
    ) -> Vec<u64> {
        state
            .units
            .values()
            .filter(|u| u.owner == seat && Self::unit_system(state, u.id) == Some(system))
            .map(|u| u.id)
            .collect()
    }

    fn resolve_ixthian_artifact(
        &mut self,
        state: &mut TacticalState,
        board: &Board,
    ) -> Result<(), &'static str> {
        let roll = self.roll_d10();
        self.agenda.artifact_roll = Some(roll);
        if roll >= 6 {
            for seat in 0..self.players.len() {
                if self.players[seat].faction == "nekro" {
                    self.queue_rider_commands(state, seat, 3);
                    self.queue_rider_commands(state, seat, 3);
                } else {
                    self.agenda
                        .directives
                        .push_back(DirectiveChoice::FreeResearch { seat, remaining: 2 });
                }
            }
        } else {
            let mecatol = state
                .planets
                .iter()
                .find_map(|(&h, p)| p.contains("mr").then_some(h))
                .ok_or("Mecatol Rex unavailable")?;
            let removed: Vec<_> = state
                .units
                .keys()
                .copied()
                .filter(|&id| Self::unit_system(state, id) == Some(mecatol))
                .collect();
            for id in removed {
                state.units.remove(&id);
            }
            for system in state.adjacent(board, mecatol) {
                for seat in 0..self.players.len() {
                    let count = self
                        .directive_system_units(state, seat, system)
                        .len()
                        .min(3) as u8;
                    if count > 0 {
                        self.agenda
                            .directives
                            .push_back(DirectiveChoice::DestroyInSystem {
                                seat,
                                system,
                                remaining: count,
                            });
                    }
                }
            }
        }
        Ok(())
    }

    /// Committee Formation is resolved after reveal effects and before voting.
    pub fn pending_committee(&self) -> Option<Seat> {
        let session = self.agenda.session.as_ref()?;
        if session.committee_decided
            || session.card.target != "Elect Player"
            || !session.votes.is_empty()
            || !session.tied.is_empty()
            || self.pending_quash().is_some()
            || self.pending_political_secret().is_some()
            || self.pending_galactic_threat().is_some()
            || self.pending_keleres_rider().is_some()
            || self.pending_action_rider().is_some()
        {
            return None;
        }
        self.agenda
            .laws
            .iter()
            .find(|law| law.card.alias == "committee")?
            .target
            .strip_prefix("player:")?
            .parse()
            .ok()
    }

    pub fn resolve_committee(
        &mut self,
        state: &mut TacticalState,
        board: &Board,
        owner: Seat,
        elected: Option<Seat>,
    ) -> Result<(), &'static str> {
        if self.pending_committee() != Some(owner) {
            return Err("Committee Formation unavailable");
        }
        if elected.is_some_and(|seat| seat >= self.players.len()) {
            return Err("Choose an eligible player");
        }
        if let Some(seat) = elected {
            let mut game = self.clone();
            let mut next = state.clone();
            game.repeal_law(&mut next, "committee")?;
            game.resolve_agenda(&mut next, board, &format!("player:{seat}"), None)?;
            game.refresh_commanders(&next);
            game.collect_pillage(&mut next);
            *self = game;
            *state = next;
        } else {
            self.agenda.session.as_mut().unwrap().committee_decided = true;
        }
        Ok(())
    }

    /// The holder may predict an outcome after reveal and before voting.
    pub fn pending_keleres_rider(&self) -> Option<(usize, Seat)> {
        if self.pending_quash().is_some()
            || self.pending_galactic_threat().is_some()
            || self.pending_political_secret().is_some()
        {
            return None;
        }
        let session = self.agenda.session.as_ref()?;
        if session.keleres_rider_decided || !session.votes.is_empty() || !session.tied.is_empty() {
            return None;
        }
        self.notes.iter().enumerate().find_map(|(i, n)| {
            (n.kind == crate::promissory::Kind::KeleresRider && n.holder != n.owner && !n.in_play)
                .then_some((i, n.holder))
        })
    }

    pub fn predict_keleres_rider(
        &mut self,
        state: &TacticalState,
        seat: Seat,
        outcome: Option<&str>,
    ) -> Result<(), &'static str> {
        let (index, holder) = self
            .pending_keleres_rider()
            .ok_or("Keleres Rider unavailable")?;
        if holder != seat {
            return Err("This rider belongs to another player");
        }
        if let Some(outcome) = outcome {
            if !self
                .agenda_options(state)
                .iter()
                .any(|(id, _)| id == outcome)
            {
                return Err("Invalid prediction");
            }
        }
        let session = self.agenda.session.as_mut().ok_or("No agenda")?;
        session.keleres_rider_decided = true;
        if let Some(outcome) = outcome {
            session.keleres_rider = Some((index, outcome.into()));
            session.order.retain(|&s| s != seat);
            if session.order.is_empty() {
                let tied: Vec<_> = self
                    .agenda_options(state)
                    .into_iter()
                    .map(|(id, _)| id)
                    .collect();
                self.agenda.session.as_mut().unwrap().tied = tied;
            }
        }
        Ok(())
    }

    /// Quash is offered when an agenda is revealed and replaces that reveal.
    pub fn pending_quash(&self) -> Option<Seat> {
        let session = self.agenda.session.as_ref()?;
        if session.quash_decided || !session.votes.is_empty() || session.prediction_decided {
            return None;
        }
        self.players.iter().enumerate().find_map(|(seat, p)| {
            (p.faction == "xxcha" && p.strategic > 0 && self.can_use_faction_ability(seat))
                .then_some(seat)
        })
    }

    pub fn resolve_quash(
        &mut self,
        board: &Board,
        state: &TacticalState,
        seat: Seat,
        play: bool,
    ) -> Result<(), &'static str> {
        if self.pending_quash() != Some(seat) {
            return Err("Quash unavailable");
        }
        if !play {
            self.agenda.session.as_mut().unwrap().quash_decided = true;
            return Ok(());
        }
        let mut next = self.clone();
        let old = next.agenda.session.take().ok_or("No agenda")?;
        next.spend_strategy_token(seat)?;
        next.open_agenda(board, state, old.number)?;
        next.agenda.discard.push(old.card);
        *self = next;
        Ok(())
    }

    pub(crate) fn nekro_can_vote(&self, seat: Seat) -> bool {
        self.notes.iter().any(|n| {
            n.kind == crate::promissory::Kind::Alliance
                && n.in_play
                && n.holder == seat
                && self
                    .players
                    .get(n.owner)
                    .is_some_and(|p| p.faction == "xxcha")
        })
    }

    /// Galactic Threat is offered after each reveal until a prediction is made.
    pub fn pending_galactic_threat(&self) -> Option<Seat> {
        if self.pending_quash().is_some() {
            return None;
        }
        let session = self.agenda.session.as_ref()?;
        if self.agenda.galactic_threat_used
            || session.prediction_decided
            || !session.votes.is_empty()
            || !session.tied.is_empty()
        {
            return None;
        }
        self.players.iter().position(|p| p.faction == "nekro")
    }

    pub fn predict_galactic_threat(
        &mut self,
        state: &TacticalState,
        seat: Seat,
        outcome: Option<&str>,
    ) -> Result<(), &'static str> {
        if self.pending_galactic_threat() != Some(seat) {
            return Err("Galactic Threat unavailable");
        }
        if let Some(outcome) = outcome {
            if !self
                .agenda_options(state)
                .iter()
                .any(|(id, _)| id == outcome)
            {
                return Err("Invalid prediction");
            }
            self.agenda.galactic_threat_used = true;
        }
        let session = self.agenda.session.as_mut().ok_or("No agenda")?;
        session.prediction_decided = true;
        session.prediction = outcome.map(|o| (seat, o.into()));
        Ok(())
    }

    /// List technologies a Nekro player can gain from the specified voters or opponent.
    pub fn technology_gains(
        &self,
        state: &TacticalState,
        seat: Seat,
        sources: &[Seat],
    ) -> Vec<TechnologyGain> {
        let mut options = Vec::new();
        for &source in sources {
            for alias in state.technology.owned.get(&source).into_iter().flatten() {
                if state.technology.has(seat, alias) {
                    continue;
                }
                let faction = state
                    .technology
                    .catalog
                    .cards
                    .get(alias)
                    .is_some_and(|c| c.faction.is_some());
                let tokens: Vec<_> = if faction {
                    vec![Some(0), Some(1)]
                } else {
                    vec![None]
                };
                for token in tokens {
                    if state
                        .clone()
                        .gain_from_player(seat, source, alias, token)
                        .is_ok()
                    {
                        options.push(TechnologyGain {
                            source,
                            alias: alias.clone(),
                            token,
                        });
                    }
                }
            }
        }
        options
    }

    pub(crate) fn queue_nekro_gain(&mut self, state: &TacticalState, seat: Seat, sources: &[Seat]) {
        let options = self.technology_gains(state, seat, sources);
        if !options.is_empty() {
            self.agenda
                .directives
                .push_back(DirectiveChoice::GainTechnology {
                    seat,
                    options,
                    combat: false,
                });
        }
    }

    pub fn directive_exhaust_targets(
        &self,
        state: &TacticalState,
        seat: Seat,
    ) -> Vec<(Hex, String)> {
        state
            .planet_owners
            .iter()
            .filter_map(|(key, &owner)| {
                (owner == seat && !state.production.exhausted.contains(&(seat, key.1.clone())))
                    .then(|| key.clone())
            })
            .collect()
    }

    pub fn directive_nonfighter_targets(&self, state: &TacticalState, seat: Seat) -> Vec<u64> {
        state
            .units
            .values()
            .filter(|u| {
                u.owner == seat
                    && u.kind.is_ship()
                    && u.kind != Kind::Fighter
                    && matches!(u.location, Location::Space(_))
            })
            .map(|u| u.id)
            .collect()
    }

    pub(crate) fn queue_revolution_research(&mut self, state: &TacticalState, seat: Seat) {
        if !self.agenda.has_law("revolution") {
            return;
        }
        let pending = self
            .agenda
            .directives
            .iter()
            .filter(|d| matches!(d, DirectiveChoice::DestroyNonFighter { seat: s } if *s == seat))
            .count();
        if self.directive_nonfighter_targets(state, seat).len() > pending {
            self.agenda
                .directives
                .push_back(DirectiveChoice::DestroyNonFighter { seat });
        }
    }

    fn queue_revolution_exhaustion(&mut self, state: &TacticalState) {
        if !self.agenda.exhaust_for_technology {
            return;
        }
        self.agenda.exhaust_for_technology = false;
        for seat in 0..self.players.len() {
            let count = state
                .technology
                .owned
                .get(&seat)
                .map_or(0, |t| t.len())
                .min(self.directive_exhaust_targets(state, seat).len());
            if count > 0 {
                self.agenda
                    .directives
                    .push_back(DirectiveChoice::ExhaustPlanet {
                        seat,
                        remaining: count,
                    });
            }
        }
    }

    pub fn directive_ready_targets(&self, state: &TacticalState, seat: Seat) -> Vec<(Hex, String)> {
        state
            .planet_owners
            .iter()
            .filter_map(|(key, &owner)| {
                (owner == seat && state.production.exhausted.contains(&(seat, key.1.clone())))
                    .then(|| key.clone())
            })
            .collect()
    }

    pub(crate) fn resolve_prophecy_production(
        &mut self,
        state: &mut TacticalState,
        seat: Seat,
        order: &crate::production::Order,
    ) -> Result<(), &'static str> {
        if state.prophecy_owner == Some(seat)
            && order.units.get(&Kind::Fighter).copied().unwrap_or(0) < 2
        {
            self.repeal_law(state, "prophecy")?;
        }
        Ok(())
    }

    pub fn pending_directive(&self) -> Option<&DirectiveChoice> {
        self.agenda.directives.front()
    }

    pub fn directive_pds_targets(
        &self,
        state: &TacticalState,
        seat: Seat,
        planet: &Option<(Hex, String)>,
    ) -> Vec<u64> {
        state
            .units
            .values()
            .filter(|u| {
                u.owner == seat
                    && u.kind == Kind::Pds
                    && match &u.location {
                        Location::Planet { system, planet: p } => planet
                            .as_ref()
                            .is_none_or(|(h, name)| h == system && name == p),
                        _ => false,
                    }
            })
            .map(|u| u.id)
            .collect()
    }

    pub fn directive_ship_targets(
        &self,
        state: &TacticalState,
        seat: Seat,
        kind: Kind,
    ) -> Vec<u64> {
        state
            .units
            .values()
            .filter(|u| {
                u.owner == seat && u.kind == kind && matches!(u.location, Location::Space(_))
            })
            .map(|u| u.id)
            .collect()
    }

    pub fn directive_mech_targets(
        &self,
        state: &TacticalState,
        board: &Board,
        seat: Seat,
    ) -> Vec<(Hex, String)> {
        if state
            .units
            .values()
            .filter(|u| u.owner == seat && u.kind == Kind::Mech)
            .count()
            >= 4
        {
            return Vec::new();
        }
        let Some(player) = self.players.get(seat) else {
            return Vec::new();
        };
        let home = if player.faction == "ghost" {
            board.tiles().find(|t| t.id == "51").map(|t| t.position)
        } else {
            board
                .tiles()
                .find(|t| t.faction.as_deref() == Some(player.faction.as_str()))
                .map(|t| t.position)
        };
        state
            .planet_owners
            .iter()
            .filter_map(|(key, &owner)| {
                (owner == seat
                    && Some(key.0) == home
                    && !state.planet_info.get(key).is_some_and(|p| p.blocked))
                .then(|| key.clone())
            })
            .collect()
    }

    pub fn resolve_directive(
        &mut self,
        state: &mut TacticalState,
        board: &Board,
        seat: Seat,
        decision: DirectiveDecision,
    ) -> Result<(), &'static str> {
        let choice = self
            .pending_directive()
            .ok_or("No directive pending")?
            .clone();
        if choice.seat() != seat {
            return Err("It is not this player's directive");
        }
        let mut game = self.clone();
        let mut next = state.clone();
        match (choice, decision) {
            (
                DirectiveChoice::NaazAgent { target, .. },
                DirectiveDecision::Planet(system, planet),
            ) => {
                if !game
                    .naaz_agent_planets(&next, target)
                    .contains(&(system, planet.clone()))
                {
                    return Err("Choose a planet controlled by the target player");
                }
                let traits = next.planet_info[&(system, planet.clone())]
                    .trait_name
                    .clone()
                    .ok_or("Planet has no trait")?;
                game.exhausted_agents.insert(seat);
                game.exploration
                    .explore_planet(target, system, planet, &traits, &mut game.rng);
                game.agenda.directives.pop_front();
            }
            (DirectiveChoice::NaazAgent { .. }, DirectiveDecision::Decline) => {
                game.agenda.directives.pop_front();
            }
            (DirectiveChoice::ArborecAgent { ship, .. }, DirectiveDecision::ReplaceShip(kind)) => {
                if !game.arborec_replacements(&next, ship).contains(&kind) {
                    return Err("Invalid ship replacement");
                }
                let location = next.units[&ship].location.clone();
                Self::place_unit(&mut next, seat, kind, location)?;
                next.return_ships(seat, &[ship])?;
                game.agenda.directives.pop_front();
            }
            (DirectiveChoice::ArborecAgent { .. }, DirectiveDecision::Decline) => {
                game.agenda.directives.pop_front();
            }
            (DirectiveChoice::NekroAgent { .. }, DirectiveDecision::DiscardAction(index)) => {
                let alias = game.players[seat]
                    .actions
                    .get(index)
                    .ok_or("Choose an action card")?
                    .alias
                    .clone();
                game.discard_played_action(seat, &alias)?;
                next.production.gain_trade_goods(seat, 2);
                game.agenda.directives.pop_front();
            }
            (DirectiveChoice::NekroAgent { .. }, DirectiveDecision::Token(pool)) => {
                match pool {
                    TokenPool::Tactical => {
                        let count = next.reserves.entry(seat).or_default();
                        *count = count.checked_sub(1).ok_or("Token pool is empty")?;
                    }
                    TokenPool::Fleet => {
                        let count = next.production.fleet_supply.entry(seat).or_default();
                        *count = count.checked_sub(1).ok_or("Token pool is empty")?;
                    }
                    TokenPool::Strategic => {
                        let count = &mut game.players[seat].strategic;
                        *count = count.checked_sub(1).ok_or("Token pool is empty")?;
                    }
                }
                next.production.gain_trade_goods(seat, 2);
                game.agenda.directives.pop_front();
            }
            (DirectiveChoice::NekroAgent { .. }, DirectiveDecision::Decline) => {
                game.agenda.directives.pop_front();
            }
            (
                DirectiveChoice::RiderCommands { count, .. },
                DirectiveDecision::Allocation(allocation),
            ) => {
                let expected = game.reinforcements(&next, seat).min(u16::from(count));
                if allocation.total() != expected {
                    return Err("Allocate the gained command tokens");
                }
                game.allocate(&mut next, seat, allocation)?;
                game.agenda.directives.pop_front();
            }
            (DirectiveChoice::RiderUnit { kind, .. }, decision) => {
                let location = match decision {
                    DirectiveDecision::Planet(system, planet) => {
                        Location::Planet { system, planet }
                    }
                    DirectiveDecision::System(system) => Location::Space(system),
                    DirectiveDecision::Decline => {
                        game.agenda.directives.pop_front();
                        *self = game;
                        *state = next;
                        return Ok(());
                    }
                    _ => return Err("Choose a location for the rider"),
                };
                if !game
                    .rider_unit_targets(&next, seat, kind)
                    .contains(&location)
                {
                    return Err("Invalid rider placement");
                }
                Self::place_unit(&mut next, seat, kind, location)?;
                game.agenda.directives.pop_front();
            }
            (DirectiveChoice::RiderDiplomacy { .. }, DirectiveDecision::System(system)) => {
                if !game.rider_diplomacy_targets(&next, seat).contains(&system) {
                    return Err("Choose a system containing a planet you control");
                }
                for other in 0..game.players.len() {
                    if other != seat {
                        game.place_retreat_token(&mut next, other, system)?;
                    }
                }
                game.agenda.directives.pop_front();
            }
            (DirectiveChoice::RemoveTokens { remaining, .. }, DirectiveDecision::Token(pool)) => {
                match pool {
                    TokenPool::Tactical => {
                        let n = next.reserves.entry(seat).or_default();
                        *n = n.checked_sub(1).ok_or("Token pool is empty")?;
                    }
                    TokenPool::Strategic => {
                        let n = &mut game.players[seat].strategic;
                        *n = n.checked_sub(1).ok_or("Token pool is empty")?;
                    }
                    TokenPool::Fleet => {
                        let n = next.production.fleet_supply.entry(seat).or_default();
                        *n = n.checked_sub(1).ok_or("Token pool is empty")?;
                    }
                }
                if remaining > 1 {
                    *game.agenda.directives.front_mut().unwrap() = DirectiveChoice::RemoveTokens {
                        seat,
                        remaining: remaining - 1,
                    };
                } else {
                    game.agenda.directives.pop_front();
                }
            }
            (DirectiveChoice::PlaceMech { .. }, DirectiveDecision::Planet(system, planet)) => {
                if !game
                    .directive_mech_targets(&next, board, seat)
                    .contains(&(system, planet.clone()))
                {
                    return Err("Invalid mech destination");
                }
                Self::place_unit(
                    &mut next,
                    seat,
                    Kind::Mech,
                    Location::Planet { system, planet },
                )?;
                game.agenda.directives.pop_front();
            }
            (DirectiveChoice::DestroyShip { kind, .. }, DirectiveDecision::Unit(id)) => {
                if !game.directive_ship_targets(&next, seat, kind).contains(&id) {
                    return Err("Invalid ship for this directive");
                }
                next.return_ships(seat, &[id])?;
                game.agenda.directives.pop_front();
            }
            (DirectiveChoice::DestroyPds { planet, .. }, DirectiveDecision::Unit(id)) => {
                if !game
                    .directive_pds_targets(&next, seat, &planet)
                    .contains(&id)
                {
                    return Err("Invalid PDS for this directive");
                }
                next.units.remove(&id);
                game.agenda.directives.pop_front();
            }
            (
                DirectiveChoice::ReadyPlanet { remaining, .. },
                DirectiveDecision::Planet(system, planet),
            ) => {
                if next.planet_owners.get(&(system, planet.clone())) != Some(&seat)
                    || !next.production.exhausted.remove(&(seat, planet))
                {
                    return Err("Choose an exhausted planet you control");
                }
                if remaining > 1 {
                    *game.agenda.directives.front_mut().unwrap() = DirectiveChoice::ReadyPlanet {
                        seat,
                        remaining: remaining - 1,
                    };
                } else {
                    game.agenda.directives.pop_front();
                }
            }
            (
                DirectiveChoice::ExhaustPlanet { remaining, .. },
                DirectiveDecision::Planet(system, planet),
            ) => {
                if !game
                    .directive_exhaust_targets(&next, seat)
                    .contains(&(system, planet.clone()))
                {
                    return Err("Choose a ready planet you control");
                }
                next.production.exhausted.insert((seat, planet));
                if remaining > 1 && !game.directive_exhaust_targets(&next, seat).is_empty() {
                    *game.agenda.directives.front_mut().unwrap() = DirectiveChoice::ExhaustPlanet {
                        seat,
                        remaining: remaining - 1,
                    };
                } else {
                    game.agenda.directives.pop_front();
                }
            }
            (DirectiveChoice::DestroyNonFighter { .. }, DirectiveDecision::Unit(id)) => {
                if !game.directive_nonfighter_targets(&next, seat).contains(&id) {
                    return Err("Choose a non-fighter ship you control");
                }
                next.return_ships(seat, &[id])?;
                game.agenda.directives.pop_front();
            }
            (
                DirectiveChoice::GainTechnology {
                    options, combat, ..
                },
                DirectiveDecision::Technology(gain),
            ) => {
                if !options.contains(&gain) {
                    return Err("Invalid technology choice");
                }
                next.gain_from_player(seat, gain.source, &gain.alias, gain.token)?;
                game.record_technology_gain(&next, seat);
                if combat {
                    game.nekro_singularity_used.insert(seat);
                }
                game.agenda.directives.pop_front();
            }
            (DirectiveChoice::GainTechnology { .. }, DirectiveDecision::Decline) => {
                game.agenda.directives.pop_front();
            }
            (DirectiveChoice::ResearchGrant { options, .. }, DirectiveDecision::Grant(alias)) => {
                if !options.contains(&alias) {
                    return Err("Choose an available technology");
                }
                let cost = next
                    .technology
                    .catalog
                    .cards
                    .get(&alias)
                    .ok_or("Technology unavailable")?
                    .requirements
                    .as_deref()
                    .unwrap_or("")
                    .chars()
                    .count() as u16;
                next.gain_technology(seat, &alias)?;
                game.record_technology_gain(&next, seat);
                let fleet = next.production.fleet_supply.entry(seat).or_default();
                *fleet = fleet.saturating_sub(cost);
                game.agenda.directives.pop_front();
            }
            (
                DirectiveChoice::FreeResearch { remaining, .. },
                DirectiveDecision::Research {
                    alias,
                    specialties,
                    aida,
                },
            ) => {
                next.research(seat, &alias, &specialties, aida)?;
                game.record_technology_gain(&next, seat);
                game.agenda.directives.pop_front();
                if remaining > 1 {
                    game.agenda
                        .directives
                        .push_front(DirectiveChoice::FreeResearch {
                            seat,
                            remaining: remaining - 1,
                        });
                }
            }
            (DirectiveChoice::FreeResearch { .. }, DirectiveDecision::Decline) => {
                game.agenda.directives.pop_front();
            }
            (
                DirectiveChoice::RedistributionChoose { system, planet, .. },
                DirectiveDecision::Player(recipient),
            ) => {
                if !game.redistribution_candidates().contains(&recipient)
                    || next.planet_owners.get(&(system, planet.clone())) != Some(&seat)
                {
                    return Err("Choose a player with the fewest victory points");
                }
                game.agenda.directives.pop_front();
                if game.can_place_redistribution(&next, recipient, system, &planet) {
                    game.agenda
                        .directives
                        .push_front(DirectiveChoice::RedistributionPlace {
                            seat: recipient,
                            system,
                            planet,
                        });
                }
            }
            (
                DirectiveChoice::RedistributionPlace { system, planet, .. },
                DirectiveDecision::Place(place),
            ) => {
                if place {
                    if !game.can_place_redistribution(&next, seat, system, &planet) {
                        return Err("Infantry cannot be placed on this planet");
                    }
                    Self::place_unit(
                        &mut next,
                        seat,
                        Kind::Infantry,
                        Location::Planet {
                            system,
                            planet: planet.clone(),
                        },
                    )?;
                    let key = (system, planet.clone());
                    if next.planet_owners.insert(key, seat) != Some(seat) {
                        next.production.exhausted.insert((seat, planet));
                        if game.players[seat].faction == "saar" {
                            next.production.gain_trade_goods(seat, 1);
                        }
                    }
                }
                game.agenda.directives.pop_front();
            }
            (
                DirectiveChoice::DestroyInSystem {
                    system, remaining, ..
                },
                DirectiveDecision::Unit(id),
            ) => {
                if !game
                    .directive_system_units(&next, seat, system)
                    .contains(&id)
                {
                    return Err("Choose one of your units in this system");
                }
                let unit = &next.units[&id];
                if unit.kind.is_ship()
                    && unit.kind != Kind::Fighter
                    && matches!(unit.location, Location::Space(_))
                {
                    next.return_ships(seat, &[id])?;
                } else {
                    next.units.remove(&id);
                }
                game.agenda.directives.pop_front();
                let remaining = usize::from(remaining - 1)
                    .min(game.directive_system_units(&next, seat, system).len())
                    as u8;
                if remaining > 0 {
                    game.agenda
                        .directives
                        .push_front(DirectiveChoice::DestroyInSystem {
                            seat,
                            system,
                            remaining,
                        });
                }
            }
            (DirectiveChoice::CommanderTradeGood { .. }, DirectiveDecision::Place(gain)) => {
                if gain {
                    next.production.gain_trade_goods(seat, 1);
                }
                game.agenda.directives.pop_front();
            }
            (DirectiveChoice::CommanderActionCard { .. }, DirectiveDecision::Place(draw)) => {
                if draw {
                    game.draw_actions(seat, 1);
                }
                game.agenda.directives.pop_front();
            }
            (DirectiveChoice::Reclamation { kind, .. }, DirectiveDecision::Place(place)) => {
                if place {
                    let system = next
                        .planets
                        .iter()
                        .find_map(|(&h, planets)| planets.contains("mr").then_some(h))
                        .ok_or("Mecatol Rex unavailable")?;
                    if next.planet_owners.get(&(system, "mr".into())) != Some(&seat) {
                        return Err("Mecatol Rex is not controlled");
                    }
                    Self::place_unit(
                        &mut next,
                        seat,
                        kind,
                        Location::Planet {
                            system,
                            planet: "mr".into(),
                        },
                    )?;
                }
                game.agenda.directives.pop_front();
            }
            _ => return Err("Invalid directive choice"),
        }
        if game.agenda.directives.is_empty() {
            if let Some(number) = game.agenda.advance_after_directives.take() {
                game.finish_agenda(&mut next, board, number)?;
            }
        }
        game.refresh_commanders(&next);
        game.collect_pillage(&mut next);
        *self = game;
        *state = next;
        Ok(())
    }
    /// Discard a law and remove its ongoing effects. One-time effects remain.
    pub(crate) fn repeal_law(
        &mut self,
        state: &mut TacticalState,
        alias: &str,
    ) -> Result<(), &'static str> {
        let index = self
            .agenda
            .laws
            .iter()
            .position(|law| law.card.alias == alias)
            .ok_or("Law is not in play")?;
        let law = self.agenda.laws.remove(index);
        match alias {
            "classified" => {
                if let Some(secret) = law.target.strip_prefix("secret:") {
                    let public_alias = format!("leak:{secret}");
                    if let Some(index) = self.public.iter().position(|c| c.alias == public_alias) {
                        self.agenda.retired_secrets.push(self.public.remove(index));
                    }
                }
            }
            "censure" => {
                if let Some(seat) = law
                    .target
                    .strip_prefix("player:")
                    .and_then(|s| s.parse::<usize>().ok())
                {
                    if let Some(player) = self.players.get_mut(seat) {
                        player.points = player.points.saturating_sub(1);
                    }
                }
            }
            "conventions" => state.conventions_of_war = false,
            "travel_ban" => state.enforced_travel_ban = false,
            "wormhole_recon" => state.wormhole_reconstruction = false,
            "shared_research" => state.shared_research = false,
            "articles_war" => state.articles_of_war = false,
            "schematics" => state.publicized_schematics = false,
            "prophecy" => state.prophecy_owner = None,
            "defense_act" => {
                state.unlimited_pds = false;
                let mut counts = BTreeMap::<(Seat, Hex, String), usize>::new();
                for u in state.units.values().filter(|u| u.kind == Kind::Pds) {
                    if let Location::Planet { system, planet } = &u.location {
                        *counts
                            .entry((u.owner, *system, planet.clone()))
                            .or_default() += 1;
                    }
                }
                for ((seat, system, planet), count) in counts {
                    for _ in 2..count {
                        self.agenda
                            .directives
                            .push_back(DirectiveChoice::DestroyPds {
                                seat,
                                planet: Some((system, planet.clone())),
                            });
                    }
                }
            }
            "conscription" => state.regulated_conscription = false,
            "core_mining"
            | "demilitarized_zone"
            | "senate_sanctuary"
            | "terraforming_initiative" => {
                let planet = law
                    .target
                    .strip_prefix("planet:")
                    .ok_or("Missing elected planet")?;
                let key = state
                    .planets
                    .iter()
                    .find_map(|(&h, planets)| {
                        planets.contains(planet).then(|| (h, planet.to_owned()))
                    })
                    .ok_or("Planet unavailable")?;
                if let Some(info) = state.planet_info.get_mut(&key) {
                    info.attachments = info.attachments.saturating_sub(1);
                    if alias == "demilitarized_zone" {
                        info.blocked = info.blocked_by_exploration;
                    }
                }
                let (resources, influence) = match alias {
                    "core_mining" => (2, 0),
                    "senate_sanctuary" => (0, 2),
                    "terraforming_initiative" => (1, 1),
                    _ => (0, 0),
                };
                if let Some(n) = state.production.resources.get_mut(&key) {
                    *n = n.saturating_sub(resources);
                }
                if let Some(n) = state.production.influence.get_mut(&key) {
                    *n = n.saturating_sub(influence);
                }
            }
            _ => {}
        }
        self.agenda.discard.push(law.card);
        Ok(())
    }

    pub fn agenda_options(&self, state: &TacticalState) -> Vec<(String, String)> {
        let Some(s) = &self.agenda.session else {
            return Vec::new();
        };
        if s.pending_outcome.is_some() {
            return self
                .players
                .iter()
                .enumerate()
                .filter_map(|(i, p)| {
                    let id = format!("player:{i}");
                    s.tied.contains(&id).then(|| (id, p.faction.clone()))
                })
                .collect();
        }
        match s.card.target.as_str() {
            "For/Against" => vec![
                ("for".into(), "For".into()),
                ("against".into(), "Against".into()),
            ],
            "Elect Player" => self
                .players
                .iter()
                .enumerate()
                .map(|(i, p)| (format!("player:{i}"), p.faction.clone()))
                .collect(),
            _ if s.card.alias == "abolishment" => self
                .agenda
                .laws
                .iter()
                .map(|law| (format!("law:{}", law.card.alias), law.card.name.clone()))
                .collect(),
            _ if s.card.alias == "classified" => self
                .players
                .iter()
                .flat_map(|p| p.scored_secrets.iter())
                .map(|c| (format!("secret:{}", c.alias), c.name.clone()))
                .collect(),
            _ if s.card.alias == "redistribution" => state
                .planet_owners
                .keys()
                .filter(|(system, planet)| {
                    planet != "mr" && !self.agenda.home_systems.contains(system)
                })
                .map(|(_, planet)| (format!("planet:{planet}"), planet.clone()))
                .collect(),
            "Elect Planet" => state
                .planets
                .values()
                .flatten()
                .map(|p| (format!("planet:{p}"), p.clone()))
                .collect(),
            _ => Vec::new(),
        }
    }

    /// Cast all selected planets for one outcome, or abstain with None.
    pub fn cast_vote(
        &mut self,
        state: &mut TacticalState,
        board: &Board,
        seat: Seat,
        outcome: Option<&str>,
        planets: &BTreeSet<String>,
    ) -> Result<(), &'static str> {
        self.cast_vote_with_goods(state, board, seat, outcome, planets, 0)
    }

    /// Hacan's unlocked commander can spend trade goods for additional votes.
    pub fn cast_vote_with_goods(
        &mut self,
        state: &mut TacticalState,
        board: &Board,
        seat: Seat,
        outcome: Option<&str>,
        planets: &BTreeSet<String>,
        goods: u16,
    ) -> Result<(), &'static str> {
        if self.has_pending_discards()
            || self.pending_political_secret().is_some()
            || self.pending_pillage().is_some()
        {
            return Err("Resolve card discards first");
        }
        let mut game = self.clone();
        let mut next = state.clone();
        game.refresh_commanders(&next);
        game.cast_vote_inner(&mut next, board, seat, outcome, planets, goods)?;
        game.refresh_commanders(&next);
        game.collect_pillage(&mut next);
        *self = game;
        *state = next;
        Ok(())
    }

    fn cast_vote_inner(
        &mut self,
        state: &mut TacticalState,
        board: &Board,
        seat: Seat,
        outcome: Option<&str>,
        planets: &BTreeSet<String>,
        goods: u16,
    ) -> Result<(), &'static str> {
        if self.pending_quash().is_some() {
            return Err("Resolve Quash first");
        }
        if self.pending_galactic_threat().is_some() {
            return Err("Resolve Galactic Threat first");
        }
        if self.pending_keleres_rider().is_some() {
            return Err("Resolve Keleres Rider first");
        }
        if self.pending_committee().is_some() {
            return Err("Resolve Committee Formation first");
        }
        if self.pending_action_rider().is_some() {
            return Err("Resolve action card riders first");
        }
        if self.players.get(seat).is_some_and(|p| p.faction == "nekro")
            && !self.nekro_can_vote(seat)
        {
            return Err("Nekro cannot vote on agendas");
        }
        if self.political_secret_blocks(seat)
            && !self.can_use_commander(state, seat, "xxcha")
            && outcome.is_some()
        {
            return Err("Political Secret prevents voting");
        }
        if self.agenda.current(self.speaker) != Some(seat)
            || self
                .agenda
                .session
                .as_ref()
                .is_some_and(|s| !s.tied.is_empty())
        {
            return Err("It is not this player's vote");
        }
        let votes = if let Some(outcome) = outcome {
            if !self
                .agenda_options(state)
                .iter()
                .any(|(id, _)| id == outcome)
            {
                return Err("Invalid agenda outcome");
            }
            let single_vote = self.agenda.single_vote();
            if single_vote && (!planets.is_empty() || goods > 0) {
                return Err("Additional votes are prohibited under Representative Government");
            }
            let hacan = self.can_use_commander(state, seat, "hacan");
            let xxcha = self.can_use_commander(state, seat, "xxcha");
            if goods > 0
                && (!hacan
                    || state
                        .production
                        .trade_goods
                        .get(&seat)
                        .copied()
                        .unwrap_or(0)
                        < goods)
            {
                return Err("Trade goods cannot be spent for these votes");
            }
            let mut votes = u32::from(single_vote);
            for planet in planets {
                if state.production.exhausted.contains(&(seat, planet.clone())) {
                    return Err("Planet exhausted");
                }
                let key = state
                    .planet_owners
                    .iter()
                    .find_map(|(k, &o)| (o == seat && &k.1 == planet).then_some(k))
                    .ok_or("Planet not controlled")?;
                votes += u32::from(
                    state
                        .production
                        .planet_value(seat, key, true)
                        .ok_or("Missing influence")?,
                );
                votes += u32::from(xxcha);
            }
            votes += u32::from(goods) * 2;
            if votes == 0 {
                return Err("Select planets with influence or abstain");
            }
            if !single_vote
                && self.players[seat].faction == "argent"
                && self.can_use_faction_ability(seat)
            {
                votes += self.players.len() as u32;
            }
            for planet in planets {
                state.production.exhausted.insert((seat, planet.clone()));
            }
            if goods > 0 {
                *state.production.trade_goods.entry(seat).or_default() -= goods;
            }
            votes
        } else {
            if !planets.is_empty() || goods > 0 {
                return Err("Abstaining cannot exhaust planets");
            }
            0
        };
        let session = self.agenda.session.as_mut().ok_or("No agenda")?;
        session.votes.push(Vote {
            seat,
            outcome: outcome.map(str::to_owned),
            votes,
        });
        if session.votes.len() == session.order.len() {
            let mut tally: BTreeMap<String, u32> = self
                .agenda_options(state)
                .into_iter()
                .map(|(k, _)| (k, 0))
                .collect();
            for vote in &self.agenda.session.as_ref().unwrap().votes {
                if let Some(id) = &vote.outcome {
                    *tally.get_mut(id).ok_or("Invalid vote")? += vote.votes;
                }
            }
            let max = tally.values().copied().max().ok_or("No outcomes")?;
            let tied: Vec<_> = tally
                .into_iter()
                .filter(|(_, v)| *v == max)
                .map(|(k, _)| k)
                .collect();
            if tied.len() == 1 {
                self.resolve_agenda(state, board, &tied[0], None)?;
            } else {
                self.agenda.session.as_mut().unwrap().tied = tied;
            }
        }
        Ok(())
    }

    pub fn break_agenda_tie(
        &mut self,
        state: &mut TacticalState,
        board: &Board,
        seat: Seat,
        outcome: &str,
    ) -> Result<(), &'static str> {
        if self.has_pending_discards()
            || self.pending_political_secret().is_some()
            || self.pending_pillage().is_some()
            || self.pending_action_rider().is_some()
            || seat != self.speaker
            || !self
                .agenda
                .session
                .as_ref()
                .is_some_and(|s| s.tied.contains(&outcome.to_owned()))
        {
            return Err("Invalid tie decision");
        }
        let mut game = self.clone();
        let mut next = state.clone();
        let pending = game
            .agenda
            .session
            .as_ref()
            .and_then(|s| s.pending_outcome.clone());
        if let Some(original) = pending {
            let elected = outcome
                .strip_prefix("player:")
                .and_then(|s| s.parse().ok())
                .ok_or("Invalid player")?;
            game.resolve_agenda(&mut next, board, &original, Some(elected))?;
        } else {
            game.resolve_agenda(&mut next, board, outcome, None)?;
        }
        game.refresh_commanders(&next);
        game.collect_pillage(&mut next);
        *self = game;
        *state = next;
        Ok(())
    }

    fn resolve_agenda(
        &mut self,
        state: &mut TacticalState,
        board: &Board,
        outcome: &str,
        award: Option<Seat>,
    ) -> Result<(), &'static str> {
        let mut session = self.agenda.session.take().ok_or("No agenda")?;
        let alias = session.card.alias.as_str();
        let sanctions = alias == "sanctions";
        let elected = outcome
            .strip_prefix("player:")
            .and_then(|s| s.parse::<usize>().ok());
        let for_voters: Vec<_> = session
            .votes
            .iter()
            .filter(|v| v.outcome.as_deref() == Some("for"))
            .map(|v| v.seat)
            .collect();
        match alias {
            "classified" => {
                let secret = outcome
                    .strip_prefix("secret:")
                    .ok_or("Missing elected secret objective")?;
                let (owner, index) = self
                    .players
                    .iter()
                    .enumerate()
                    .find_map(|(seat, p)| {
                        p.scored_secrets
                            .iter()
                            .position(|c| c.alias == secret)
                            .map(|i| (seat, i))
                    })
                    .ok_or("Scored secret objective unavailable")?;
                let mut card = self.players[owner].scored_secrets.remove(index);
                card.alias = format!("leak:{secret}");
                self.players[owner].scored_public.insert(card.alias.clone());
                self.public.push(card);
            }
            "redistribution" => {
                let planet = outcome
                    .strip_prefix("planet:")
                    .ok_or("Missing elected planet")?;
                let (system, owner) = state
                    .planet_owners
                    .iter()
                    .find_map(|((h, p), &owner)| (p == planet).then_some((*h, owner)))
                    .ok_or("Elected planet is not controlled")?;
                if planet == "mr" || board.is_home_system(system) {
                    return Err("Choose a non-home planet other than Mecatol Rex");
                }
                state.units.retain(|_, u| {
                    !matches!(&u.location,
                    Location::Planet { system: h, planet: p } if *h == system && p == planet)
                });
                if !state
                    .planet_info
                    .get(&(system, planet.into()))
                    .is_some_and(|p| p.blocked)
                {
                    self.agenda
                        .directives
                        .push_back(DirectiveChoice::RedistributionChoose {
                            seat: owner,
                            system,
                            planet: planet.into(),
                        });
                }
            }
            "artifact" => {
                if outcome == "for" {
                    self.resolve_ixthian_artifact(state, board)?;
                }
            }
            "revolution" => {
                if outcome == "against" {
                    self.agenda.exhaust_for_technology = true;
                }
            }
            "checks" => {
                if outcome == "against" {
                    self.agenda.ready_three = true;
                }
            }
            "prophecy" => state.prophecy_owner = Some(elected.ok_or("Missing elected player")?),
            "schematics" => {
                if outcome == "for" {
                    state.publicized_schematics = true;
                } else {
                    for seat in 0..self.players.len() {
                        if state.technology.has(seat, "ws") || state.technology.has(seat, "pws2") {
                            self.discard_actions(seat);
                        }
                    }
                }
            }
            "defense_act" => {
                if outcome == "for" {
                    state.unlimited_pds = true;
                } else {
                    for seat in 0..self.players.len() {
                        if !self.directive_pds_targets(state, seat, &None).is_empty() {
                            self.agenda
                                .directives
                                .push_back(DirectiveChoice::DestroyPds { seat, planet: None });
                        }
                    }
                }
            }
            "articles_war" => {
                if outcome == "for" {
                    state.articles_of_war = true;
                } else {
                    for seat in for_voters {
                        state.production.gain_trade_goods(seat, 3);
                    }
                }
            }
            "arms_reduction" => {
                if outcome == "for" {
                    for seat in 0..self.players.len() {
                        for (kind, limit) in [(Kind::Dreadnought, 2), (Kind::Cruiser, 4)] {
                            let count = self.directive_ship_targets(state, seat, kind).len();
                            for _ in 0..count.saturating_sub(limit) {
                                self.agenda
                                    .directives
                                    .push_back(DirectiveChoice::DestroyShip { seat, kind });
                            }
                        }
                    }
                } else {
                    self.agenda.exhaust_specialties = true;
                }
            }
            "cladenstine" => {
                for seat in 0..self.players.len() {
                    if outcome == "for" {
                        let available = u16::from(*state.reserves.get(&seat).unwrap_or(&0))
                            + *state.production.fleet_supply.get(&seat).unwrap_or(&0)
                            + u16::from(self.players[seat].strategic);
                        if available > 0 {
                            self.agenda
                                .directives
                                .push_back(DirectiveChoice::RemoveTokens {
                                    seat,
                                    remaining: available.min(2) as u8,
                                });
                        }
                    } else {
                        let fleet = state.production.fleet_supply.entry(seat).or_default();
                        *fleet = fleet.saturating_sub(1);
                    }
                }
            }
            "rearmament" => {
                for seat in 0..self.players.len() {
                    if outcome == "for" {
                        if !self.directive_mech_targets(state, board, seat).is_empty() {
                            self.agenda
                                .directives
                                .push_back(DirectiveChoice::PlaceMech { seat });
                        }
                    } else {
                        let mechs: Vec<_> = state
                            .units
                            .values()
                            .filter(|u| u.owner == seat && u.kind == Kind::Mech)
                            .map(|u| (u.id, u.location.clone()))
                            .collect();
                        for (id, location) in mechs {
                            state.units.remove(&id);
                            Self::place_unit(state, seat, Kind::Infantry, location)?;
                        }
                    }
                }
            }
            "execution" => {
                let seat = elected.ok_or("Missing elected player")?;
                self.discard_actions(seat);
                if seat == self.speaker {
                    let mut homes: Vec<_> = board.tiles().filter(|t| t.faction.is_some()).collect();
                    homes.sort_by_key(|t| t.position);
                    let mut order: Vec<_> = (0..homes.len()).collect();
                    order.sort_by(|&a, &b| {
                        let angle = |i: usize| {
                            let (x, y) = homes[i].position.world();
                            y.atan2(x)
                        };
                        angle(b).total_cmp(&angle(a))
                    });
                    let index = order
                        .iter()
                        .position(|&s| s == seat)
                        .ok_or("Invalid speaker")?;
                    self.speaker = order[(index + 1) % order.len()];
                }
                if !self.can_use_commander(state, seat, "xxcha") {
                    self.agenda.cannot_vote.insert(seat);
                }
            }
            "constitution" => {
                if outcome == "for" {
                    while let Some(alias) = self.agenda.laws.first().map(|l| l.card.alias.clone()) {
                        self.repeal_law(state, &alias)?;
                    }
                    self.agenda.exhaust_homes = true;
                }
            }
            "abolishment" => {
                let alias = outcome.strip_prefix("law:").ok_or("Missing elected law")?;
                self.repeal_law(state, alias)?;
            }
            "censure" => {
                let seat = elected.ok_or("Missing elected player")?;
                self.players[seat].points = self.players[seat].points.saturating_add(1);
            }
            "sanctions" => {
                if outcome == "against" {
                    for seat in 0..self.players.len() {
                        self.discard_random_action(seat);
                    }
                }
            }
            "regulations" => {
                for seat in 0..self.players.len() {
                    let fleet = state.production.fleet_supply.entry(seat).or_default();
                    if outcome == "for" {
                        *fleet = (*fleet).min(4);
                    } else if self.reinforcements(state, seat) > 0 {
                        *state.production.fleet_supply.entry(seat).or_default() += 1;
                    }
                }
            }
            "incentive" => self.reveal_bonus_public(if outcome == "for" { 1 } else { 2 }),
            "disarmament" | "core_mining" | "demilitarized_zone" => {
                let planet = outcome
                    .strip_prefix("planet:")
                    .ok_or("Missing elected planet")?;
                let system = state
                    .planets
                    .iter()
                    .find_map(|(&h, planets)| planets.contains(planet).then_some(h))
                    .ok_or("Planet unavailable")?;
                let key = (system, planet.to_owned());
                let on_planet = |u: &crate::tactical::Unit| {
                    matches!(&u.location,
                    Location::Planet { system: h, planet: p } if *h == system && p == planet)
                };
                if alias == "disarmament" {
                    let destroyed: Vec<_> = state
                        .units
                        .values()
                        .filter(|u| on_planet(u) && matches!(u.kind, Kind::Infantry | Kind::Mech))
                        .map(|u| u.id)
                        .collect();
                    let count = destroyed.len() as u16;
                    for id in destroyed {
                        state.units.remove(&id);
                    }
                    if let Some(&owner) = state.planet_owners.get(&key) {
                        state.production.gain_trade_goods(owner, count);
                    }
                } else {
                    let info = state.planet_info.entry(key.clone()).or_default();
                    info.attachments = info.attachments.saturating_add(1);
                    if alias == "demilitarized_zone" {
                        info.blocked_by_exploration |= info.blocked;
                        info.blocked = true;
                        state.units.retain(|_, u| !on_planet(u));
                    } else {
                        *state.production.resources.entry(key).or_default() += 2;
                        if let Some(id) = state
                            .units
                            .values()
                            .find(|u| on_planet(u) && u.kind == Kind::Infantry)
                            .map(|u| u.id)
                        {
                            state.units.remove(&id);
                        }
                    }
                }
            }
            "conscription" => state.regulated_conscription = outcome == "for",
            "shared_research" => {
                if outcome == "for" {
                    state.shared_research = true;
                } else {
                    let mut homes: Vec<_> = board.tiles().filter(|t| t.faction.is_some()).collect();
                    homes.sort_by_key(|t| t.position);
                    for (seat, home) in homes.into_iter().enumerate() {
                        if self.reinforcements(state, seat) > 0
                            && !state
                                .tokens
                                .get(&home.position)
                                .is_some_and(|s| s.contains(&seat))
                        {
                            state.tokens.entry(home.position).or_default().insert(seat);
                        }
                    }
                }
            }
            "conventions" => {
                if outcome == "for" {
                    state.conventions_of_war = true;
                } else {
                    for vote in &session.votes {
                        if vote.outcome.as_deref() == Some("against") {
                            self.discard_actions(vote.seat);
                        }
                    }
                }
            }
            "travel_ban" => {
                if outcome == "for" {
                    state.enforced_travel_ban = true;
                } else {
                    let wormhole_systems: Vec<_> = state
                        .terrain
                        .iter()
                        .filter(|(_, terrain)| !terrain.wormholes.is_empty())
                        .map(|(&hex, _)| hex)
                        .collect();
                    let destroyed: Vec<_> = state
                        .units
                        .values()
                        .filter(|u| {
                            if u.kind != Kind::Pds {
                                return false;
                            }
                            let Location::Planet { system, .. } = &u.location else {
                                return false;
                            };
                            wormhole_systems.iter().any(|&wormhole| {
                                *system == wormhole
                                    || board.neighbors(wormhole).any(|t| t.position == *system)
                            })
                        })
                        .map(|u| u.id)
                        .collect();
                    for id in destroyed {
                        state.units.remove(&id);
                    }
                }
            }
            "wormhole_recon" => {
                if outcome == "for" {
                    state.wormhole_reconstruction = true;
                } else {
                    let placements: BTreeSet<_> = state
                        .units
                        .values()
                        .filter_map(|u| {
                            let Location::Space(hex) = u.location else {
                                return None;
                            };
                            (u.kind.is_ship()
                                && state
                                    .terrain
                                    .get(&hex)
                                    .is_some_and(|t| !t.wormholes.is_empty()))
                            .then_some((u.owner, hex))
                        })
                        .collect();
                    for (seat, hex) in placements {
                        self.place_retreat_token(state, seat, hex)?;
                    }
                }
            }
            "economic_equality" => {
                for seat in 0..self.players.len() {
                    state.production.trade_goods.insert(seat, 0);
                    if outcome == "for" {
                        state.production.gain_trade_goods(seat, 5);
                    }
                }
            }
            "mutiny" => {
                for seat in for_voters {
                    if outcome == "for" {
                        self.players[seat].points = self.players[seat].points.saturating_add(1);
                    } else {
                        self.players[seat].points = self.players[seat].points.saturating_sub(1);
                    }
                }
            }
            "unconventional" => {
                for seat in for_voters {
                    if outcome == "for" {
                        self.draw_actions(seat, 2);
                    } else {
                        self.discard_actions(seat);
                    }
                }
            }
            "representative_government" | "rep_govt" => {
                if outcome == "against" {
                    self.agenda.exhaust_cultural.extend(
                        session
                            .votes
                            .iter()
                            .filter(|v| v.outcome.as_deref() == Some("against"))
                            .map(|v| v.seat),
                    );
                }
            }
            "seed_empire" => {
                let points = if outcome == "for" {
                    self.players.iter().map(|p| p.points).max()
                } else {
                    self.players.iter().map(|p| p.points).min()
                }
                .ok_or("No players")?;
                let tied: Vec<_> = self
                    .players
                    .iter()
                    .enumerate()
                    .filter(|(_, p)| p.points == points)
                    .map(|(i, _)| i)
                    .collect();
                let seat = if let Some(seat) = award {
                    if !tied.contains(&seat) {
                        return Err("Invalid elected player");
                    }
                    seat
                } else if tied.len() == 1 {
                    tied[0]
                } else {
                    session.tied = tied.iter().map(|s| format!("player:{s}")).collect();
                    session.pending_outcome = Some(outcome.into());
                    self.agenda.session = Some(session);
                    return Ok(());
                };
                self.players[seat].points = self.players[seat].points.saturating_add(1);
            }
            "secret" => self.draw_secret(elected.ok_or("Missing elected player")?),
            "warrant" => {
                let seat = elected.ok_or("Missing elected player")?;
                self.draw_secret(seat);
                self.draw_secret(seat);
            }
            "grant_reallocation" => {
                let seat = elected.ok_or("Missing elected player")?;
                let options: Vec<_> = state
                    .technology
                    .catalog
                    .cards
                    .keys()
                    .filter(|alias| state.technology.can_gain(seat, alias))
                    .cloned()
                    .collect();
                if !options.is_empty() {
                    self.agenda
                        .directives
                        .push_back(DirectiveChoice::ResearchGrant { seat, options });
                }
            }
            "minister_antiquities" => self.draw_relic(elected.ok_or("Missing elected player")?),
            "plowshares" => {
                if outcome == "for" {
                    let mut groups: BTreeMap<(Seat, Hex, String), Vec<u64>> = BTreeMap::new();
                    for u in state.units.values().filter(|u| u.kind == Kind::Infantry) {
                        if let Location::Planet { system, ref planet } = u.location {
                            groups
                                .entry((u.owner, system, planet.clone()))
                                .or_default()
                                .push(u.id);
                        }
                    }
                    for ((seat, _, _), units) in groups {
                        let n = (units.len() + 1) / 2;
                        for id in units.into_iter().take(n) {
                            state.units.remove(&id);
                        }
                        state.production.gain_trade_goods(seat, n as u16);
                    }
                } else {
                    let planets: Vec<_> = state
                        .planet_owners
                        .iter()
                        .map(|((h, p), &s)| (*h, p.clone(), s))
                        .collect();
                    for (system, planet, seat) in planets {
                        Self::place_unit(
                            state,
                            seat,
                            Kind::Infantry,
                            Location::Planet { system, planet },
                        )?;
                    }
                }
            }
            "standardization" => {
                let seat = elected.ok_or("Missing elected player")?;
                let tactical = state.reserves.entry(seat).or_default();
                *tactical = (*tactical).min(3);
                let fleet = state.production.fleet_supply.entry(seat).or_default();
                *fleet = (*fleet).min(3);
                self.players[seat].strategic = self.players[seat].strategic.min(2);
                let mut free = self.reinforcements(state, seat);
                let t = (3 - state.reserves[&seat]).min(free as u8);
                *state.reserves.entry(seat).or_default() += t;
                free -= u16::from(t);
                let f = (3 - state.production.fleet_supply[&seat]).min(free);
                *state.production.fleet_supply.entry(seat).or_default() += f;
                free -= f;
                self.players[seat].strategic += (2 - self.players[seat].strategic).min(free as u8);
            }
            "minister_policy"
            | "minister_sciences"
            | "minister_exploration"
            | "minister_commerce"
            | "committee" => {
                elected.ok_or("Missing elected player")?;
            }
            "senate_sanctuary" | "terraforming_initiative" => {
                let planet = outcome
                    .strip_prefix("planet:")
                    .ok_or("Missing elected planet")?;
                let key = state
                    .planets
                    .iter()
                    .find_map(|(&h, planets)| {
                        planets.contains(planet).then(|| (h, planet.to_owned()))
                    })
                    .ok_or("Planet unavailable")?;
                *state
                    .production
                    .influence
                    .get_mut(&key)
                    .ok_or("Missing influence")? += if alias == "senate_sanctuary" { 2 } else { 1 };
                if alias == "terraforming_initiative" {
                    *state
                        .production
                        .resources
                        .get_mut(&key)
                        .ok_or("Missing resources")? += 1;
                }
                if let Some(info) = state.planet_info.get_mut(&key) {
                    info.attachments = info.attachments.saturating_add(1);
                }
            }
            _ => return Err("Unsupported agenda"),
        }
        self.award_action_riders(state, &session, outcome);
        if let Some((index, predicted)) = &session.keleres_rider {
            let note = self.notes.get(*index).ok_or("Missing Keleres Rider")?;
            let holder = note.holder;
            let owner = note.owner;
            if predicted == outcome {
                self.draw_actions(holder, 1);
                state.production.gain_trade_goods(holder, 2);
            }
            self.notes[*index].holder = owner;
        }
        if let Some((nekro, predicted)) = &session.prediction {
            if predicted == outcome {
                let voters: Vec<_> = session
                    .votes
                    .iter()
                    .filter(|v| {
                        v.votes > 0 && v.outcome.as_deref() == Some(outcome) && v.seat != *nekro
                    })
                    .map(|v| v.seat)
                    .collect();
                self.queue_nekro_gain(state, *nekro, &voters);
            }
        }
        if session.card.kind == "Law" && (session.card.target != "For/Against" || outcome == "for")
        {
            self.agenda.laws.push(Law {
                card: session.card,
                target: outcome.into(),
            });
            if sanctions {
                for seat in 0..self.players.len() {
                    self.queue_action_limit(seat);
                }
            }
        } else {
            self.agenda.discard.push(session.card);
        }
        self.return_political_secrets();
        if let Some(seat) = self.players.iter().position(|p| p.points >= 10) {
            self.winner = Some(seat);
            return Ok(());
        }
        if !self.agenda.directives.is_empty() {
            self.agenda.advance_after_directives = Some(session.number);
            return Ok(());
        }
        self.finish_agenda(state, board, session.number)
    }

    fn finish_agenda(
        &mut self,
        state: &mut TacticalState,
        board: &Board,
        number: u8,
    ) -> Result<(), &'static str> {
        if number == 1 {
            self.open_agenda(board, state, 2)?;
        } else {
            self.agenda.galactic_threat_used = false;
            if self.agenda.ready_three {
                self.agenda.ready_three = false;
                self.agenda.ready_selection_pending = true;
                for seat in 0..self.players.len() {
                    let exhausted: Vec<_> = state
                        .planet_owners
                        .iter()
                        .filter(|(_, &owner)| owner == seat)
                        .filter(|(key, _)| {
                            state.production.exhausted.contains(&(seat, key.1.clone()))
                        })
                        .map(|(key, _)| key.1.clone())
                        .collect();
                    if exhausted.len() <= 3 {
                        for planet in exhausted {
                            state.production.exhausted.remove(&(seat, planet));
                        }
                    } else {
                        self.agenda
                            .directives
                            .push_back(DirectiveChoice::ReadyPlanet { seat, remaining: 3 });
                    }
                }
                if !self.agenda.directives.is_empty() {
                    self.agenda.advance_after_directives = Some(number);
                    return Ok(());
                }
            }
            if self.agenda.ready_selection_pending {
                self.agenda.ready_selection_pending = false;
            } else {
                state.production.exhausted.clear();
            }
            for (key, &seat) in &state.planet_owners {
                if self.agenda.exhaust_homes
                    && board.get(key.0).and_then(|t| t.faction.as_deref())
                        == Some(self.players[seat].faction.as_str())
                {
                    state.production.exhausted.insert((seat, key.1.clone()));
                }
                if self.agenda.exhaust_specialties
                    && state
                        .technology
                        .specialties
                        .get(key)
                        .is_some_and(|s| !s.is_empty())
                {
                    state.production.exhausted.insert((seat, key.1.clone()));
                }
                if self.agenda.exhaust_cultural.contains(&seat)
                    && state
                        .planet_info
                        .get(key)
                        .and_then(|p| p.trait_name.as_deref())
                        .is_some_and(|t| t.split(',').any(|v| v.trim() == "CULTURAL"))
                {
                    state.production.exhausted.insert((seat, key.1.clone()));
                }
            }
            self.agenda.exhaust_cultural.clear();
            self.agenda.cannot_vote.clear();
            self.agenda.exhaust_homes = false;
            self.agenda.exhaust_specialties = false;
            self.begin_draft()?;
            self.queue_revolution_exhaustion(state);
        }
        Ok(())
    }
}
