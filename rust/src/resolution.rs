//! Resumable game decisions shared by agendas, leaders and other effects.
use crate::{
    board::Board,
    game::Game,
    hex::Hex,
    tactical::{Kind, Location, Seat, TacticalState},
};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub enum TokenPool {
    Tactical,
    Fleet,
    Strategic,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ReactionEffect {
    Courageous {
        side: usize,
        threshold: u8,
    },
    ExperimentalBattlestation {
        seat: Seat,
        system: Hex,
        dock: u64,
    },
    RevealPrototype {
        seat: Seat,
        kinds: Vec<Kind>,
    },
    ReverseEngineer {
        seat: Seat,
        alias: String,
    },
    DeadlyPlot {
        seat: Seat,
        remaining: Vec<Seat>,
    },
    Parley,
    GhostSquad {
        seat: Seat,
        system: Hex,
    },
    LegalText {
        seat: Seat,
        elected: Seat,
        confusing: bool,
        remaining: Vec<Seat>,
    },
    PublicDisgrace {
        chooser: Seat,
        card: u8,
        recipient: Seat,
    },
    Coup {
        actor: Seat,
        card: u8,
        remaining: Vec<Seat>,
    },
    DecoyOperation {
        seat: Seat,
        system: Hex,
    },
    Counterstroke {
        seat: Seat,
        system: Hex,
    },
    PoliticalStability {
        seat: Seat,
    },
    Investments {
        placements: Vec<(u8, u8)>,
    },
    DiplomaticPressure {
        recipient: Seat,
        giver: Seat,
    },
    AgendaVotes {
        seat: Seat,
        votes: u16,
        goods: u16,
        name: String,
    },
    Infiltrate {
        seat: Seat,
        system: Hex,
        planet: String,
        structures: Vec<Kind>,
    },
    Reparations {
        seat: Seat,
        conqueror: Seat,
    },
}

impl ReactionEffect {
    pub fn name(&self) -> &str {
        match self {
            Self::Courageous { .. } => "Courageous to the End",
            Self::ExperimentalBattlestation { .. } => "Experimental Battlestation",
            Self::RevealPrototype { .. } => "Reveal Prototype",
            Self::ReverseEngineer { .. } => "Reverse Engineer",
            Self::DeadlyPlot { .. } => "Deadly Plot",
            Self::Parley => "Parley",
            Self::GhostSquad { .. } => "Ghost Squad",
            Self::LegalText {
                confusing: true, ..
            } => "Confusing Legal Text",
            Self::LegalText {
                confusing: false, ..
            } => "Confounding Legal Text",
            Self::PublicDisgrace { .. } => "Public Disgrace",
            Self::Coup { .. } => "Coup d'Etat",
            Self::DecoyOperation { .. } => "Decoy Operation",
            Self::Counterstroke { .. } => "Counterstroke",
            Self::PoliticalStability { .. } => "Political Stability",
            Self::Investments { .. } => "Manipulate Investments",
            Self::DiplomaticPressure { .. } => "Diplomatic Pressure",
            Self::AgendaVotes { name, .. } => name,
            Self::Infiltrate { .. } => "Infiltrate",
            Self::Reparations { .. } => "Reparations",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ResolutionChoice {
    RelicPrototypeTarget {
        seat: Seat,
    },
    RelicPrototypePlace {
        seat: Seat,
    },
    RelicExplore {
        seat: Seat,
    },
    RelicEmphidiaPoint {
        seat: Seat,
    },
    RelicMaw {
        seat: Seat,
        remaining: Vec<Seat>,
    },
    RelicPlanet {
        seat: Seat,
        alias: String,
    },
    RelicCodex {
        seat: Seat,
        remaining: u8,
    },
    ExperimentalBattlestation {
        seat: Seat,
        system: Hex,
        docks: Vec<u64>,
    },
    MasterPlan {
        seat: Seat,
    },
    MasterPlanSabotage {
        seat: Seat,
        actor: Seat,
        remaining: Vec<Seat>,
    },
    MinisterPeace {
        seat: Seat,
    },
    CrisisComplete {
        seat: Seat,
    },
    RevealPrototype {
        seat: Seat,
        kinds: Vec<Kind>,
    },
    PrototypeResearch {
        seat: Seat,
        kinds: Vec<Kind>,
        options: Vec<String>,
    },
    ReverseEngineer {
        seat: Seat,
        discarder: Seat,
        alias: String,
        name: String,
    },
    DeadlyPlot {
        seat: Seat,
        remaining: Vec<Seat>,
    },
    Parley {
        seat: Seat,
    },
    GhostSquad {
        seat: Seat,
        system: Hex,
    },
    GhostSquadPlanet {
        seat: Seat,
        system: Hex,
    },
    GhostSquadUnit {
        seat: Seat,
        system: Hex,
        planet: String,
    },
    LegalText {
        seat: Seat,
        elected: Seat,
        remaining: Vec<Seat>,
    },
    LegalTextPlayer {
        seat: Seat,
    },
    PublicDisgrace {
        seat: Seat,
        chooser: Seat,
        card: u8,
        recipient: Seat,
        remaining: Vec<Seat>,
    },
    Coup {
        seat: Seat,
        actor: Seat,
        card: u8,
        remaining: Vec<Seat>,
    },
    DecoyOperation {
        seat: Seat,
        system: Hex,
    },
    DecoyPlanet {
        seat: Seat,
        system: Hex,
    },
    DecoyUnit {
        seat: Seat,
        system: Hex,
        planet: String,
        remaining: u8,
    },
    Counterstroke {
        seat: Seat,
        system: Hex,
    },
    Reparations {
        seat: Seat,
        conqueror: Seat,
    },
    ReparationsExhaust {
        seat: Seat,
        conqueror: Seat,
    },
    Infiltrate {
        seat: Seat,
        system: Hex,
        planet: String,
        structures: Vec<Kind>,
    },
    AgendaVoteCard {
        seat: Seat,
        kind: crate::agenda::VoteCardKind,
    },
    ImperialArbiter {
        seat: Seat,
    },
    MinisterWar {
        seat: Seat,
    },
    MinisterIndustry {
        seat: Seat,
        system: Hex,
    },
    AgencySupply {
        seat: Seat,
        sources: Vec<u64>,
    },
    AgencyProduction {
        seat: Seat,
        system: Hex,
        source: u64,
    },
    CustodiaVigilia {
        seat: Seat,
    },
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
    Summit {
        seat: Seat,
    },
    PoliticalStability {
        seat: Seat,
    },
    Investments {
        seat: Seat,
    },
    StrategyTradeGoods {
        seat: Seat,
        amount: u16,
    },
    GiveNote {
        seat: Seat,
        recipient: Seat,
    },
    ReactionSabotage {
        seat: Seat,
        actor: Seat,
        remaining: Vec<Seat>,
        effect: ReactionEffect,
    },
    InsiderInformation {
        seat: Seat,
        cards: Vec<crate::agenda::Card>,
    },
    FreeResearch {
        seat: Seat,
        remaining: u8,
    },
    WormholeCleanup {
        seat: Seat,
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
    ArborecCommander {
        seat: Seat,
        system: Hex,
    },
    ArborecHero {
        seat: Seat,
        system: Hex,
    },
    RemoveExcessCargo {
        seat: Seat,
        system: Hex,
    },
    NaazAgent {
        seat: Seat,
        target: Seat,
    },
    SardakkAgent {
        seat: Seat,
        target: Seat,
        system: Hex,
    },
    EmpyreanAgent {
        seat: Seat,
        target: Seat,
    },
    SardakkInfantry {
        seat: Seat,
        system: Hex,
    },
    YssarilShow {
        seat: Seat,
        hero: Seat,
    },
    YssarilChoice {
        seat: Seat,
        player: Seat,
        card: String,
    },
    Sabotage {
        seat: Seat,
        actor: Seat,
        remaining: Vec<Seat>,
        component: Box<crate::game::Component>,
    },
    KeleresLawOrder {
        seat: Seat,
    },
    KeleresUnlock {
        seat: Seat,
    },
    KeleresAdditionalAction {
        seat: Seat,
    },
    MentakAgent {
        seat: Seat,
        victim: Seat,
    },
    MentakCommander {
        seat: Seat,
        opponent: Seat,
    },
    MentakNote {
        seat: Seat,
        recipient: Seat,
    },
    Dacxive {
        seat: Seat,
        system: Hex,
        planet: String,
    },
    Scanlink {
        seat: Seat,
        system: Hex,
    },
    BioStims {
        seat: Seat,
    },
    SelfAssembly {
        seat: Seat,
        system: Hex,
    },
    YinSpinner {
        seat: Seat,
        remaining: u8,
    },
    MuaatTarget {
        seat: Seat,
    },
    MuaatSystem {
        seat: Seat,
    },
    MuaatProduction {
        seat: Seat,
        system: Hex,
    },
    NaaluNote {
        seat: Seat,
        hero: Seat,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct TechnologyGain {
    pub source: Seat,
    pub alias: String,
    pub token: Option<u8>,
}

impl ResolutionChoice {
    pub fn seat(&self) -> Seat {
        match *self {
            Self::RelicPrototypeTarget { seat }
            | Self::RelicPrototypePlace { seat }
            | Self::RelicExplore { seat }
            | Self::RelicEmphidiaPoint { seat }
            | Self::RelicMaw { seat, .. }
            | Self::RelicPlanet { seat, .. }
            | Self::RelicCodex { seat, .. }
            | Self::ExperimentalBattlestation { seat, .. }
            | Self::MasterPlan { seat }
            | Self::MasterPlanSabotage { seat, .. }
            | Self::MinisterPeace { seat }
            | Self::CrisisComplete { seat }
            | Self::RevealPrototype { seat, .. }
            | Self::PrototypeResearch { seat, .. }
            | Self::ReverseEngineer { seat, .. }
            | Self::DeadlyPlot { seat, .. }
            | Self::Parley { seat }
            | Self::GhostSquad { seat, .. }
            | Self::GhostSquadPlanet { seat, .. }
            | Self::GhostSquadUnit { seat, .. }
            | Self::LegalText { seat, .. }
            | Self::LegalTextPlayer { seat }
            | Self::PublicDisgrace { seat, .. }
            | Self::Coup { seat, .. }
            | Self::DecoyOperation { seat, .. }
            | Self::DecoyPlanet { seat, .. }
            | Self::DecoyUnit { seat, .. }
            | Self::Counterstroke { seat, .. }
            | Self::Reparations { seat, .. }
            | Self::ReparationsExhaust { seat, .. }
            | Self::Infiltrate { seat, .. }
            | Self::AgendaVoteCard { seat, .. }
            | Self::ImperialArbiter { seat }
            | Self::MinisterWar { seat }
            | Self::MinisterIndustry { seat, .. }
            | Self::AgencySupply { seat, .. }
            | Self::AgencyProduction { seat, .. }
            | Self::CustodiaVigilia { seat }
            | Self::RemoveTokens { seat, .. }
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
            | Self::Summit { seat }
            | Self::PoliticalStability { seat }
            | Self::Investments { seat }
            | Self::StrategyTradeGoods { seat, .. }
            | Self::GiveNote { seat, .. }
            | Self::ReactionSabotage { seat, .. }
            | Self::InsiderInformation { seat, .. }
            | Self::FreeResearch { seat, .. }
            | Self::WormholeCleanup { seat }
            | Self::DestroyInSystem { seat, .. }
            | Self::RedistributionChoose { seat, .. }
            | Self::RedistributionPlace { seat, .. }
            | Self::RiderUnit { seat, .. }
            | Self::RiderDiplomacy { seat }
            | Self::RiderCommands { seat, .. }
            | Self::NekroAgent { seat }
            | Self::ArborecAgent { seat, .. }
            | Self::ArborecCommander { seat, .. }
            | Self::ArborecHero { seat, .. }
            | Self::RemoveExcessCargo { seat, .. }
            | Self::NaazAgent { seat, .. }
            | Self::SardakkAgent { seat, .. }
            | Self::EmpyreanAgent { seat, .. }
            | Self::SardakkInfantry { seat, .. }
            | Self::YssarilShow { seat, .. }
            | Self::YssarilChoice { seat, .. }
            | Self::Sabotage { seat, .. }
            | Self::KeleresLawOrder { seat }
            | Self::KeleresUnlock { seat }
            | Self::KeleresAdditionalAction { seat }
            | Self::MentakAgent { seat, .. }
            | Self::MentakCommander { seat, .. }
            | Self::MentakNote { seat, .. }
            | Self::Dacxive { seat, .. }
            | Self::Scanlink { seat, .. }
            | Self::BioStims { seat }
            | Self::SelfAssembly { seat, .. }
            | Self::YinSpinner { seat, .. }
            | Self::MuaatTarget { seat }
            | Self::MuaatSystem { seat }
            | Self::MuaatProduction { seat, .. }
            | Self::NaaluNote { seat, .. }
            | Self::GainTechnology { seat, .. } => seat,
        }
    }
}

pub enum ResolutionDecision {
    RelicStructure(Hex, String, Kind, crate::game::Payment),
    Prototype {
        alias: Option<String>,
        specialties: Vec<String>,
        aida: bool,
        payment: crate::game::Payment,
    },
    VoteCard(Option<(String, u16)>),
    StrategySwap {
        own: u8,
        other: Seat,
        theirs: u8,
    },
    Produce(crate::production::Order),
    Token(TokenPool),
    DiscardAction(usize),
    ShowAction(usize),
    Note(usize),
    LawPayment(Option<bool>),
    Sabotage(Option<String>),
    StrategyGoods(Vec<(u8, u8)>),
    ReplaceShip(Kind),
    Planet(Hex, String),
    Unit(u64),
    Technology(TechnologyGain),
    Grant(String),
    SelfAssembly(Hex, String, Option<u64>),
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

/// Ordered decisions that must be resolved before the game can continue.
/// The queue is independent of the phase or card that created the decisions.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ResolutionQueue(VecDeque<ResolutionChoice>);

impl ResolutionQueue {
    pub fn front(&self) -> Option<&ResolutionChoice> {
        self.0.front()
    }
    pub fn front_mut(&mut self) -> Option<&mut ResolutionChoice> {
        self.0.front_mut()
    }
    pub fn push_back(&mut self, choice: ResolutionChoice) {
        self.0.push_back(choice);
    }
    pub fn push_front(&mut self, choice: ResolutionChoice) {
        self.0.push_front(choice);
    }
    pub fn pop_front(&mut self) -> Option<ResolutionChoice> {
        self.0.pop_front()
    }
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
    pub fn iter(&self) -> impl Iterator<Item = &ResolutionChoice> {
        self.0.iter()
    }
    pub(crate) fn prepend_legacy(&mut self, mut legacy: VecDeque<ResolutionChoice>) {
        legacy.append(&mut self.0);
        self.0 = legacy;
    }
}

impl Game {
    pub fn ghost_squad_units(
        &self,
        state: &TacticalState,
        seat: Seat,
        system: Hex,
        destination: Option<&str>,
    ) -> Vec<u64> {
        state
            .units
            .values()
            .filter(|u| {
                u.owner == seat
                    && matches!(u.kind, Kind::Infantry | Kind::Mech)
                    && matches!(&u.location, Location::Planet { system: h, planet }
                    if *h == system && destination != Some(planet.as_str())
                    && state.planet_owners.get(&(*h, planet.clone())) == Some(&seat))
            })
            .map(|u| u.id)
            .collect()
    }
    pub fn decoy_planets(&self, state: &TacticalState, seat: Seat, system: Hex) -> Vec<String> {
        state
            .planet_owners
            .iter()
            .filter_map(|((h, planet), &owner)| {
                (owner == seat && *h == system).then(|| planet.clone())
            })
            .collect()
    }

    pub fn decoy_units(
        &self,
        state: &TacticalState,
        seat: Seat,
        system: Hex,
        planet: &str,
    ) -> Vec<u64> {
        let destination = Location::Planet {
            system,
            planet: planet.into(),
        };
        let pds_count = state
            .units
            .values()
            .filter(|u| u.owner == seat && u.kind == Kind::Pds && u.location == destination)
            .count();
        state
            .units
            .values()
            .filter(|u| {
                u.owner == seat
                    && state.is_ground_force(u)
                    && (u.kind != Kind::Pds || pds_count < 2)
                    && u.location != destination
                    && matches!(u.location, Location::Planet { .. } | Location::Cargo { .. })
            })
            .map(|u| u.id)
            .collect()
    }
    fn apply_reaction(
        &mut self,
        state: &mut TacticalState,
        effect: ReactionEffect,
    ) -> Result<(), &'static str> {
        match effect {
            ReactionEffect::Courageous { side, threshold } => {
                let hits = (0..2).filter(|_| self.roll_d10() >= threshold).count() as u8;
                self.courageous_results.push((side, hits));
                Ok(())
            }
            ReactionEffect::ExperimentalBattlestation { seat, system, dock } => {
                self.experimental_battlestations.push((system, seat, dock));
                Ok(())
            }
            ReactionEffect::DeadlyPlot { seat, .. } => {
                for ((_, planet), &owner) in &state.planet_owners {
                    if owner == seat {
                        state.production.exhausted.insert((seat, planet.clone()));
                    }
                }
                self.agenda
                    .session
                    .as_mut()
                    .ok_or("No agenda")?
                    .deadly_plot_played = true;
                Ok(())
            }
            ReactionEffect::Parley => {
                let landing = self
                    .invasion_landing
                    .as_mut()
                    .ok_or("No committed ground forces")?;
                landing.canceled = true;
                self.parley_blocked
                    .insert((landing.system, landing.planet.clone()));
                Ok(())
            }
            ReactionEffect::GhostSquad { seat, system } => {
                self.resolutions
                    .push_front(ResolutionChoice::GhostSquadPlanet { seat, system });
                Ok(())
            }
            ReactionEffect::LegalText {
                seat, confusing, ..
            } => {
                if confusing {
                    self.resolutions
                        .push_front(ResolutionChoice::LegalTextPlayer { seat });
                } else {
                    let pending = self
                        .agenda
                        .session
                        .as_mut()
                        .and_then(|s| s.pending_agenda_outcome.as_mut())
                        .ok_or("No pending election")?;
                    pending.0 = format!("player:{seat}");
                    self.queue_legal_text(seat, false);
                }
                Ok(())
            }
            ReactionEffect::RevealPrototype { seat, kinds } => {
                let options = self.prototype_options(state, seat, &kinds);
                self.resolutions
                    .push_front(ResolutionChoice::PrototypeResearch {
                        seat,
                        kinds,
                        options,
                    });
                Ok(())
            }
            ReactionEffect::ReverseEngineer { seat, alias } => {
                self.recover_discarded_action(seat, &alias)
            }
            ReactionEffect::PublicDisgrace { chooser, card, .. } => {
                if self.turns.active() != chooser {
                    return Err("Strategy chooser changed");
                }
                self.blocked_draft_cards.insert(card);
                Ok(())
            }
            ReactionEffect::Coup { actor, .. } => {
                if self.turns.active() != actor {
                    return Err("Strategic action actor changed");
                }
                self.turns.end_canceled_action()?;
                self.after_end_turn(state, actor)
            }
            ReactionEffect::DecoyOperation { seat, system } => {
                if !self.decoy_planets(state, seat, system).is_empty() {
                    self.resolutions
                        .push_front(ResolutionChoice::DecoyPlanet { seat, system });
                }
                Ok(())
            }
            ReactionEffect::Counterstroke { seat, system } => {
                let tokens = state
                    .tokens
                    .get_mut(&system)
                    .ok_or("Command token is no longer on the board")?;
                if !tokens.remove(&seat) {
                    return Err("Command token is no longer on the board");
                }
                *state.reserves.entry(seat).or_default() += 1;
                Ok(())
            }
            ReactionEffect::PoliticalStability { seat } => self.turns.retain_strategy_cards(seat),
            ReactionEffect::Investments { placements } => {
                for (card, amount) in placements {
                    self.place_strategy_trade_goods(card, u16::from(amount));
                }
                Ok(())
            }
            ReactionEffect::DiplomaticPressure { recipient, giver } => {
                self.resolutions.push_front(ResolutionChoice::GiveNote {
                    seat: giver,
                    recipient,
                });
                Ok(())
            }
            ReactionEffect::AgendaVotes {
                seat, votes, goods, ..
            } => {
                let available = state
                    .production
                    .trade_goods
                    .get(&seat)
                    .copied()
                    .unwrap_or(0);
                if available < goods {
                    return Err("Insufficient trade goods");
                }
                let vote = self
                    .agenda
                    .session
                    .as_mut()
                    .and_then(|s| s.votes.iter_mut().find(|v| v.seat == seat && v.votes > 0))
                    .ok_or("No vote to increase")?;
                vote.votes += u32::from(votes);
                *state.production.trade_goods.entry(seat).or_default() -= goods;
                Ok(())
            }
            ReactionEffect::Infiltrate {
                seat,
                system,
                planet,
                structures,
            } => {
                if state.planet_owners.get(&(system, planet.clone())) != Some(&seat) {
                    return Err("Infiltrate planet is no longer controlled");
                }
                let location = Location::Planet { system, planet };
                for kind in structures {
                    let supply = crate::production::limit(kind).is_none_or(|max| {
                        state
                            .units
                            .values()
                            .filter(|u| u.owner == seat && u.kind == kind)
                            .count()
                            < max
                    });
                    let pds_limit = kind == Kind::Pds
                        && !state.unlimited_pds
                        && state
                            .units
                            .values()
                            .filter(|u| u.owner == seat && u.kind == kind && u.location == location)
                            .count()
                            >= 2;
                    if supply && !pds_limit {
                        Self::place_unit(state, seat, kind, location.clone())?;
                    }
                }
                Ok(())
            }
            ReactionEffect::Reparations { seat, conqueror } => {
                if !self.directive_ready_targets(state, seat).is_empty() {
                    self.resolutions
                        .push_front(ResolutionChoice::ReadyPlanet { seat, remaining: 1 });
                }
                if !self.directive_exhaust_targets(state, conqueror).is_empty() {
                    self.resolutions
                        .push_front(ResolutionChoice::ReparationsExhaust { seat, conqueror });
                }
                Ok(())
            }
        }
    }

    /// Open cancellation opportunities after a reaction card has been played.
    pub(crate) fn resolve_reaction(
        &mut self,
        state: &mut TacticalState,
        actor: Seat,
        effect: ReactionEffect,
    ) -> Result<(), &'static str> {
        let responders: Vec<_> = (0..self.players.len())
            .map(|offset| (self.speaker + offset) % self.players.len())
            .filter(|&seat| {
                seat != actor
                    && self.can_play_actions(seat)
                    && self.players[seat]
                        .actions
                        .iter()
                        .any(|c| c.name == "Sabotage")
            })
            .collect();
        if let Some((&seat, remaining)) = responders.split_first() {
            self.resolutions
                .push_front(ResolutionChoice::ReactionSabotage {
                    seat,
                    actor,
                    remaining: remaining.to_vec(),
                    effect,
                });
            Ok(())
        } else {
            self.apply_reaction(state, effect)
        }
    }

    /// Exhausted specialties and other technologies that Bio-Stims can ready.
    pub fn bio_stims_targets(
        &self,
        state: &TacticalState,
        seat: Seat,
    ) -> (Vec<(Hex, String)>, Vec<String>) {
        let planets = state
            .planet_owners
            .iter()
            .filter_map(|(key, &owner)| {
                (owner == seat
                    && state.technology.specialties.contains_key(key)
                    && state.production.exhausted.contains(&(seat, key.1.clone())))
                .then(|| key.clone())
            })
            .collect();
        let techs = state
            .technology
            .exhausted
            .iter()
            .filter_map(|(owner, alias)| {
                (*owner == seat && alias != "bs" && state.technology.has(seat, alias))
                    .then(|| alias.clone())
            })
            .collect();
        (planets, techs)
    }

    /// Planets with your units before movement in the activated system.
    pub fn scanlink_planets(&self, state: &TacticalState, seat: Seat, system: Hex) -> Vec<String> {
        let mut planets = std::collections::BTreeSet::new();
        for unit in state.units.values().filter(|u| u.owner == seat) {
            if let Location::Planet { system: h, planet } = &unit.location {
                if *h == system
                    && state
                        .planet_info
                        .get(&(*h, planet.clone()))
                        .and_then(|p| p.trait_name.as_ref())
                        .is_some()
                {
                    planets.insert(planet.clone());
                }
            }
        }
        planets.into_iter().collect()
    }

    pub fn pending_resolution(&self) -> Option<&ResolutionChoice> {
        self.resolutions.front()
    }

    /// Compatibility entry point for callers using the former agenda terminology.
    pub fn pending_directive(&self) -> Option<&ResolutionChoice> {
        self.pending_resolution()
    }

    pub fn resolve_directive(
        &mut self,
        state: &mut TacticalState,
        board: &Board,
        seat: Seat,
        decision: ResolutionDecision,
    ) -> Result<(), &'static str> {
        self.resolve_choice(state, board, seat, decision)
    }

    pub fn resolve_choice(
        &mut self,
        state: &mut TacticalState,
        board: &Board,
        seat: Seat,
        decision: ResolutionDecision,
    ) -> Result<(), &'static str> {
        let choice = self
            .pending_resolution()
            .ok_or("No directive pending")?
            .clone();
        if choice.seat() != seat {
            return Err("It is not this player's directive");
        }
        let mut game = self.clone();
        let mut next = state.clone();
        let arborec_action = matches!(&choice, ResolutionChoice::ArborecAgent { .. });
        match (choice, decision) {
            (ResolutionChoice::RelicPrototypeTarget { .. }, ResolutionDecision::Player(target)) => {
                if target >= game.players.len() {
                    return Err("Choose a player");
                }
                game.resolutions.pop_front();
                game.resolutions
                    .push_front(ResolutionChoice::RelicPrototypePlace { seat: target });
            }
            (
                ResolutionChoice::RelicPrototypePlace { .. },
                ResolutionDecision::RelicStructure(system, planet, kind, payment),
            ) => {
                if !game
                    .prototype_targets(&next, seat)
                    .contains(&(system, planet.clone(), kind))
                {
                    return Err("Choose a legal structure placement");
                }
                game.pay(&mut next, seat, &payment, 3, false)?;
                Self::place_unit(&mut next, seat, kind, Location::Planet { system, planet })?;
                game.resolutions.pop_front();
            }
            (
                ResolutionChoice::RelicPrototypePlace { .. },
                ResolutionDecision::Place(false) | ResolutionDecision::Decline,
            ) => {
                next.production.gain_trade_goods(seat, 1);
                game.resolutions.pop_front();
            }
            (ResolutionChoice::RelicExplore { .. }, ResolutionDecision::Planet(system, planet)) => {
                game.explore_emphidia(&next, seat, system, planet)?;
                game.resolutions.pop_front();
            }
            (ResolutionChoice::RelicExplore { .. }, ResolutionDecision::Decline) => {
                game.resolutions.pop_front();
            }
            (
                ResolutionChoice::RelicEmphidiaPoint { .. },
                decision @ (ResolutionDecision::Place(_) | ResolutionDecision::Decline),
            ) => {
                if matches!(decision, ResolutionDecision::Place(true)) {
                    if !game.controls_emphidia_tomb(&next, seat) {
                        return Err("Tomb of Emphidia is not controlled");
                    }
                    game.purge_relic(seat, "emphidia")?;
                    game.players[seat].points = game.players[seat].points.saturating_add(1);
                    if game.players[seat].points >= 10 {
                        game.winner = Some(seat);
                    }
                }
                game.resolutions.pop_front();
            }
            (
                ResolutionChoice::RelicMaw { remaining, .. },
                decision @ (ResolutionDecision::Grant(_) | ResolutionDecision::Decline),
            ) => {
                if let ResolutionDecision::Grant(alias) = decision {
                    if !game.has_relic(seat, "mawofworlds")
                        || !next.technology.can_gain(seat, &alias)
                    {
                        return Err("Choose an available technology");
                    }
                    next.gain_technology(seat, &alias)?;
                    for ((_, planet), &owner) in &next.planet_owners {
                        if owner == seat {
                            next.production.exhausted.insert((seat, planet.clone()));
                        }
                    }
                    game.purge_relic(seat, "mawofworlds")?;
                    game.record_technology_gain(&next, seat);
                }
                game.resolutions.pop_front();
                if let Some((&next_seat, rest)) = remaining.split_first() {
                    game.resolutions.push_front(ResolutionChoice::RelicMaw {
                        seat: next_seat,
                        remaining: rest.to_vec(),
                    });
                } else {
                    game.open_agenda(board, &next, 1)?;
                }
            }
            (
                ResolutionChoice::RelicPlanet { alias, .. },
                ResolutionDecision::Planet(system, planet),
            ) => {
                game.resolve_relic_planet(&mut next, board, seat, &alias, system, planet)?;
                game.resolutions.pop_front();
            }
            (ResolutionChoice::RelicCodex { remaining, .. }, ResolutionDecision::Grant(alias)) => {
                game.recover_codex_card(seat, &alias)?;
                game.resolutions.pop_front();
                if remaining > 1 && !game.codex_cards().is_empty() {
                    game.resolutions.push_front(ResolutionChoice::RelicCodex {
                        seat,
                        remaining: remaining - 1,
                    });
                } else {
                    game.queue_action_limit(seat);
                }
            }
            (ResolutionChoice::RelicCodex { .. }, ResolutionDecision::Decline) => {
                game.resolutions.pop_front();
                game.queue_action_limit(seat);
            }
            (
                ResolutionChoice::ExperimentalBattlestation { system, docks, .. },
                ResolutionDecision::Unit(dock),
            ) => {
                if !game.can_play_actions(seat)
                    || !docks.contains(&dock)
                    || !next
                        .units
                        .get(&dock)
                        .is_some_and(|u| u.owner == seat && u.kind == Kind::SpaceDock)
                {
                    return Err("Choose an eligible space dock");
                }
                let alias = game.players[seat]
                    .actions
                    .iter()
                    .find(|c| c.name == "Experimental Battlestation")
                    .ok_or("Experimental Battlestation unavailable")?
                    .alias
                    .clone();
                game.discard_played_action(seat, &alias)?;
                game.resolutions.pop_front();
                game.resolve_reaction(
                    &mut next,
                    seat,
                    ReactionEffect::ExperimentalBattlestation { seat, system, dock },
                )?;
            }
            (ResolutionChoice::ExperimentalBattlestation { .. }, ResolutionDecision::Decline) => {
                game.resolutions.pop_front();
            }
            (ResolutionChoice::MasterPlan { .. }, ResolutionDecision::Place(play)) => {
                if play {
                    if !game.can_play_actions(seat) || game.turns.active() != seat {
                        return Err("Master Plan unavailable");
                    }
                    let index = game.players[seat]
                        .actions
                        .iter()
                        .position(|c| c.name == "Master Plan")
                        .ok_or("Master Plan unavailable")?;
                    let card = game.players[seat].actions.remove(index);
                    game.discard_card(seat, card);
                    game.resolutions.pop_front();
                    let responders: Vec<_> = game
                        .turns
                        .response_order()
                        .into_iter()
                        .filter(|&s| {
                            s != seat
                                && game.can_play_actions(s)
                                && game.players[s].actions.iter().any(|c| c.name == "Sabotage")
                        })
                        .collect();
                    if let Some((&first, rest)) = responders.split_first() {
                        game.resolutions
                            .push_front(ResolutionChoice::MasterPlanSabotage {
                                seat: first,
                                actor: seat,
                                remaining: rest.to_vec(),
                            });
                    } else {
                        game.turns.grant_additional_action()?;
                    }
                } else {
                    game.resolutions.pop_front();
                    game.end_turn_after_master_plan(&mut next)?;
                }
            }
            (
                ResolutionChoice::MasterPlanSabotage {
                    actor,
                    mut remaining,
                    ..
                },
                ResolutionDecision::Sabotage(card),
            ) => {
                if let Some(alias) = card {
                    if !game.can_play_actions(seat) {
                        return Err("Sabotage unavailable");
                    }
                    let index = game.players[seat]
                        .actions
                        .iter()
                        .position(|c| c.alias == alias && c.name == "Sabotage")
                        .ok_or("Choose Sabotage")?;
                    let card = game.players[seat].actions.remove(index);
                    game.discard_card(seat, card);
                    game.resolutions.pop_front();
                } else {
                    game.resolutions.pop_front();
                    if remaining.is_empty() {
                        game.turns.grant_additional_action()?;
                    } else {
                        let next_seat = remaining.remove(0);
                        game.resolutions
                            .push_front(ResolutionChoice::MasterPlanSabotage {
                                seat: next_seat,
                                actor,
                                remaining,
                            });
                    }
                }
            }
            (ResolutionChoice::MinisterPeace { .. }, ResolutionDecision::Place(play)) => {
                if !game.agenda.owned_by("minister_peace", seat) {
                    return Err("Minister of Peace is unavailable");
                }
                if play {
                    game.repeal_law(&mut next, "minister_peace")?;
                }
                game.minister_peace_decision = Some(play);
                game.resolutions.pop_front();
            }
            (ResolutionChoice::CrisisComplete { .. }, ResolutionDecision::Place(true)) => {
                game.resolutions.pop_front();
            }
            (
                ResolutionChoice::DeadlyPlot { mut remaining, .. },
                ResolutionDecision::Place(play),
            ) => {
                if play {
                    if !game.can_play_actions(seat) {
                        return Err("Action cards are unavailable");
                    }
                    let alias = game.players[seat]
                        .actions
                        .iter()
                        .find(|c| c.name == "Deadly Plot")
                        .ok_or("Deadly Plot not in hand")?
                        .alias
                        .clone();
                    game.discard_played_action(seat, &alias)?;
                    game.resolutions.pop_front();
                    game.resolve_reaction(
                        &mut next,
                        seat,
                        ReactionEffect::DeadlyPlot { seat, remaining },
                    )?;
                } else {
                    game.resolutions.pop_front();
                    if !remaining.is_empty() {
                        let next_seat = remaining.remove(0);
                        game.resolutions.push_front(ResolutionChoice::DeadlyPlot {
                            seat: next_seat,
                            remaining,
                        });
                    }
                }
            }
            (ResolutionChoice::Parley { .. }, ResolutionDecision::Place(play)) => {
                if play {
                    if !game.can_play_actions(seat) {
                        return Err("Action cards are unavailable");
                    }
                    let alias = game.players[seat]
                        .actions
                        .iter()
                        .find(|c| c.name == "Parley")
                        .ok_or("Parley not in hand")?
                        .alias
                        .clone();
                    game.discard_played_action(seat, &alias)?;
                    game.resolutions.pop_front();
                    game.resolve_reaction(&mut next, seat, ReactionEffect::Parley)?;
                } else {
                    game.resolutions.pop_front();
                }
            }
            (ResolutionChoice::GhostSquad { system, .. }, ResolutionDecision::Place(play)) => {
                if play {
                    if !game.can_play_actions(seat) {
                        return Err("Action cards are unavailable");
                    }
                    let alias = game.players[seat]
                        .actions
                        .iter()
                        .find(|c| c.name == "Ghost Squad")
                        .ok_or("Ghost Squad not in hand")?
                        .alias
                        .clone();
                    game.discard_played_action(seat, &alias)?;
                    game.resolutions.pop_front();
                    game.resolve_reaction(
                        &mut next,
                        seat,
                        ReactionEffect::GhostSquad { seat, system },
                    )?;
                } else {
                    game.resolutions.pop_front();
                }
            }
            (
                ResolutionChoice::GhostSquadPlanet { system, .. },
                ResolutionDecision::Planet(h, planet),
            ) => {
                if h != system || !game.decoy_planets(&next, seat, system).contains(&planet) {
                    return Err("Choose a controlled planet in the active system");
                }
                game.resolutions.pop_front();
                game.resolutions
                    .push_front(ResolutionChoice::GhostSquadUnit {
                        seat,
                        system,
                        planet,
                    });
            }
            (
                ResolutionChoice::GhostSquadUnit { system, planet, .. },
                ResolutionDecision::Unit(id),
            ) => {
                if !game.decoy_planets(&next, seat, system).contains(&planet)
                    || !game
                        .ghost_squad_units(&next, seat, system, Some(&planet))
                        .contains(&id)
                {
                    return Err("Choose a ground force on another controlled planet");
                }
                next.units.get_mut(&id).ok_or("Unit unavailable")?.location = Location::Planet {
                    system,
                    planet: planet.clone(),
                };
            }
            (
                ResolutionChoice::GhostSquadPlanet { .. } | ResolutionChoice::GhostSquadUnit { .. },
                ResolutionDecision::Decline,
            ) => {
                game.resolutions.pop_front();
            }
            (
                ResolutionChoice::LegalText {
                    elected,
                    mut remaining,
                    ..
                },
                ResolutionDecision::Place(play),
            ) => {
                if play {
                    let confusing = seat == elected;
                    let name = if confusing {
                        "Confusing Legal Text"
                    } else {
                        "Confounding Legal Text"
                    };
                    if !game.can_play_actions(seat) {
                        return Err("Action cards are unavailable");
                    }
                    let alias = game.players[seat]
                        .actions
                        .iter()
                        .find(|c| c.name == name)
                        .ok_or("Legal Text not in hand")?
                        .alias
                        .clone();
                    game.discard_played_action(seat, &alias)?;
                    game.resolutions.pop_front();
                    game.resolve_reaction(
                        &mut next,
                        seat,
                        ReactionEffect::LegalText {
                            seat,
                            elected,
                            confusing,
                            remaining,
                        },
                    )?;
                } else {
                    game.resolutions.pop_front();
                    if !remaining.is_empty() {
                        let next_seat = remaining.remove(0);
                        game.resolutions.push_front(ResolutionChoice::LegalText {
                            seat: next_seat,
                            elected,
                            remaining,
                        });
                    }
                }
            }
            (ResolutionChoice::LegalTextPlayer { .. }, ResolutionDecision::Player(elected)) => {
                if elected >= game.players.len() {
                    return Err("Choose a player");
                }
                let pending = game
                    .agenda
                    .session
                    .as_mut()
                    .and_then(|s| s.pending_agenda_outcome.as_mut())
                    .ok_or("No pending election")?;
                pending.0 = format!("player:{elected}");
                game.resolutions.pop_front();
            }
            (ResolutionChoice::RevealPrototype { kinds, .. }, ResolutionDecision::Place(play)) => {
                if play {
                    let eligible = if game.players[seat].faction == "nekro" {
                        game.prototype_payment(&next, seat).is_some()
                    } else {
                        !game.prototype_options(&next, seat, &kinds).is_empty()
                    };
                    if !game.can_play_actions(seat) || !eligible {
                        return Err("Reveal Prototype unavailable");
                    }
                    let card = game.players[seat]
                        .actions
                        .iter()
                        .find(|c| c.name == "Reveal Prototype")
                        .ok_or("Reveal Prototype not in hand")?
                        .alias
                        .clone();
                    game.resolutions.pop_front();
                    game.discard_played_action(seat, &card)?;
                    game.resolve_reaction(
                        &mut next,
                        seat,
                        ReactionEffect::RevealPrototype { seat, kinds },
                    )?;
                } else {
                    game.resolutions.pop_front();
                }
            }
            (
                ResolutionChoice::PrototypeResearch { kinds, .. },
                ResolutionDecision::Prototype {
                    alias,
                    specialties,
                    aida,
                    payment,
                },
            ) => {
                let nekro = game.players[seat].faction == "nekro";
                if nekro {
                    if alias.is_some() || !specialties.is_empty() || aida {
                        return Err("Propagation replaces research");
                    }
                } else {
                    let tech = alias.as_deref().ok_or("Choose a unit upgrade")?;
                    if !next
                        .technology
                        .catalog
                        .upgrades
                        .iter()
                        .any(|u| u.technology == tech && kinds.contains(&u.kind))
                    {
                        return Err("Upgrade must match a participating unit");
                    }
                }
                game.pay(&mut next, seat, &payment, 4, false)?;
                game.resolutions.pop_front();
                if nekro {
                    if game.reinforcements(&next, seat) > 0 {
                        game.resolutions
                            .push_front(ResolutionChoice::RiderCommands { seat, count: 3 });
                    }
                } else {
                    game.research_technology(
                        &mut next,
                        seat,
                        alias.as_deref().unwrap(),
                        &specialties,
                        aida,
                    )?;
                }
            }
            (ResolutionChoice::PrototypeResearch { kinds, .. }, ResolutionDecision::Decline) => {
                let available = if game.players[seat].faction == "nekro" {
                    game.prototype_payment(&next, seat).is_some()
                } else {
                    !game.prototype_options(&next, seat, &kinds).is_empty()
                };
                if available {
                    return Err("Resolve Reveal Prototype");
                }
                game.resolutions.pop_front();
            }
            (ResolutionChoice::ReverseEngineer { alias, .. }, ResolutionDecision::Place(play)) => {
                if play && !game.can_reverse_action(seat, &alias) {
                    return Err("Reverse Engineer unavailable");
                }
                game.resolutions.pop_front();
                if play {
                    let card = game.players[seat]
                        .actions
                        .iter()
                        .find(|c| c.name == "Reverse Engineer")
                        .ok_or("Reverse Engineer not in hand")?
                        .alias
                        .clone();
                    game.discard_played_action(seat, &card)?;
                    game.resolve_reaction(
                        &mut next,
                        seat,
                        ReactionEffect::ReverseEngineer { seat, alias },
                    )?;
                }
            }
            (
                ResolutionChoice::Coup {
                    actor,
                    card,
                    mut remaining,
                    ..
                },
                ResolutionDecision::Place(play),
            ) => {
                if play {
                    if !game.can_play_actions(seat) {
                        return Err("Action cards are unavailable");
                    }
                    let alias = game.players[seat]
                        .actions
                        .iter()
                        .find(|c| c.name == "Coup d'Etat")
                        .ok_or("Coup d'Etat not in hand")?
                        .alias
                        .clone();
                    game.discard_played_action(seat, &alias)?;
                    game.resolutions.pop_front();
                    game.resolve_reaction(
                        &mut next,
                        seat,
                        ReactionEffect::Coup {
                            actor,
                            card,
                            remaining,
                        },
                    )?;
                } else {
                    game.resolutions.pop_front();
                    if remaining.is_empty() {
                        game.commit_strategy_start(&next, card)?;
                    } else {
                        let next_seat = remaining.remove(0);
                        game.resolutions.push_front(ResolutionChoice::Coup {
                            seat: next_seat,
                            actor,
                            card,
                            remaining,
                        });
                    }
                }
            }
            (
                ResolutionChoice::PublicDisgrace {
                    chooser,
                    card,
                    recipient,
                    mut remaining,
                    ..
                },
                ResolutionDecision::Place(play),
            ) => {
                if play {
                    if !game.can_play_actions(seat) {
                        return Err("Action cards are unavailable");
                    }
                    let alias = game.players[seat]
                        .actions
                        .iter()
                        .find(|c| c.name == "Public Disgrace")
                        .ok_or("Public Disgrace not in hand")?
                        .alias
                        .clone();
                    game.discard_played_action(seat, &alias)?;
                    game.resolutions.pop_front();
                    game.resolve_reaction(
                        &mut next,
                        seat,
                        ReactionEffect::PublicDisgrace {
                            chooser,
                            card,
                            recipient,
                        },
                    )?;
                } else {
                    game.resolutions.pop_front();
                    if remaining.is_empty() {
                        game.commit_strategy_pick(card, recipient)?;
                    } else {
                        let next_seat = remaining.remove(0);
                        game.resolutions
                            .push_front(ResolutionChoice::PublicDisgrace {
                                seat: next_seat,
                                chooser,
                                card,
                                recipient,
                                remaining,
                            });
                    }
                }
            }
            (ResolutionChoice::DecoyOperation { system, .. }, ResolutionDecision::Place(play)) => {
                if play {
                    if !game.can_play_actions(seat) {
                        return Err("Action cards are unavailable");
                    }
                    let alias = game.players[seat]
                        .actions
                        .iter()
                        .find(|c| c.name == "Decoy Operation")
                        .ok_or("Decoy Operation not in hand")?
                        .alias
                        .clone();
                    game.discard_played_action(seat, &alias)?;
                    game.resolutions.pop_front();
                    game.resolve_reaction(
                        &mut next,
                        seat,
                        ReactionEffect::DecoyOperation { seat, system },
                    )?;
                } else {
                    game.resolutions.pop_front();
                }
            }
            (
                ResolutionChoice::DecoyPlanet { system, .. },
                ResolutionDecision::Planet(h, planet),
            ) => {
                if h != system || !game.decoy_planets(&next, seat, system).contains(&planet) {
                    return Err("Choose a controlled planet in the active system");
                }
                game.resolutions.pop_front();
                game.resolutions.push_front(ResolutionChoice::DecoyUnit {
                    seat,
                    system,
                    planet,
                    remaining: 2,
                });
            }
            (
                ResolutionChoice::DecoyUnit {
                    system,
                    planet,
                    remaining,
                    ..
                },
                ResolutionDecision::Unit(id),
            ) => {
                if !game.decoy_planets(&next, seat, system).contains(&planet)
                    || !game.decoy_units(&next, seat, system, &planet).contains(&id)
                {
                    return Err("Choose one of your ground forces outside the destination");
                }
                let unit = next.units.get_mut(&id).ok_or("Unit unavailable")?;
                unit.location = Location::Planet {
                    system,
                    planet: planet.clone(),
                };
                game.resolutions.pop_front();
                if remaining > 1 {
                    game.resolutions.push_front(ResolutionChoice::DecoyUnit {
                        seat,
                        system,
                        planet,
                        remaining: remaining - 1,
                    });
                }
            }
            (
                ResolutionChoice::DecoyPlanet { .. } | ResolutionChoice::DecoyUnit { .. },
                ResolutionDecision::Decline,
            ) => {
                game.resolutions.pop_front();
            }
            (ResolutionChoice::Counterstroke { system, .. }, ResolutionDecision::Place(play)) => {
                if play {
                    if !game.can_play_actions(seat) {
                        return Err("Action cards are unavailable");
                    }
                    if !next
                        .tokens
                        .get(&system)
                        .is_some_and(|tokens| tokens.contains(&seat))
                    {
                        return Err("Command token is no longer on the board");
                    }
                    let alias = game.players[seat]
                        .actions
                        .iter()
                        .find(|c| c.name == "Counterstroke")
                        .ok_or("Counterstroke not in hand")?
                        .alias
                        .clone();
                    game.discard_played_action(seat, &alias)?;
                    game.resolutions.pop_front();
                    game.resolve_reaction(
                        &mut next,
                        seat,
                        ReactionEffect::Counterstroke { seat, system },
                    )?;
                } else {
                    game.resolutions.pop_front();
                }
            }
            (ResolutionChoice::Reparations { conqueror, .. }, ResolutionDecision::Place(play)) => {
                if play {
                    if !game.can_play_actions(seat) {
                        return Err("Action cards are unavailable");
                    }
                    let alias = game.players[seat]
                        .actions
                        .iter()
                        .find(|c| c.name == "Reparations")
                        .ok_or("Reparations not in hand")?
                        .alias
                        .clone();
                    game.discard_played_action(seat, &alias)?;
                    game.resolutions.pop_front();
                    game.resolve_reaction(
                        &mut next,
                        seat,
                        ReactionEffect::Reparations { seat, conqueror },
                    )?;
                } else {
                    game.resolutions.pop_front();
                }
            }
            (
                ResolutionChoice::ReparationsExhaust { conqueror, .. },
                ResolutionDecision::Planet(system, planet),
            ) => {
                if !game
                    .directive_exhaust_targets(&next, conqueror)
                    .contains(&(system, planet.clone()))
                {
                    return Err("Choose a ready planet controlled by the conquering player");
                }
                next.production.exhausted.insert((conqueror, planet));
                game.resolutions.pop_front();
            }
            (
                ResolutionChoice::Infiltrate {
                    system,
                    planet,
                    structures,
                    ..
                },
                ResolutionDecision::Place(play),
            ) => {
                if play {
                    if !game.can_play_actions(seat) {
                        return Err("Action cards are unavailable");
                    }
                    let alias = game.players[seat]
                        .actions
                        .iter()
                        .find(|c| c.name == "Infiltrate")
                        .ok_or("Infiltrate not in hand")?
                        .alias
                        .clone();
                    game.discard_played_action(seat, &alias)?;
                    game.resolutions.pop_front();
                    game.resolve_reaction(
                        &mut next,
                        seat,
                        ReactionEffect::Infiltrate {
                            seat,
                            system,
                            planet,
                            structures,
                        },
                    )?;
                } else {
                    game.resolutions.pop_front();
                }
            }
            (ResolutionChoice::AgendaVoteCard { kind, .. }, ResolutionDecision::VoteCard(card)) => {
                if let Some((alias, amount)) = card {
                    let voted = game
                        .agenda
                        .session
                        .as_ref()
                        .is_some_and(|s| s.votes.iter().any(|v| v.seat == seat && v.votes > 0));
                    let goods = if kind == crate::agenda::VoteCardKind::Bribery {
                        amount
                    } else {
                        0
                    };
                    if !voted
                        || game.agenda.single_vote()
                        || !game.can_play_actions(seat)
                        || !game.players[seat]
                            .actions
                            .iter()
                            .any(|c| c.alias == alias && c.name == kind.name())
                        || (kind == crate::agenda::VoteCardKind::Distinguished && amount != 5)
                        || (kind == crate::agenda::VoteCardKind::Bribery
                            && (amount == 0
                                || goods
                                    > next.production.trade_goods.get(&seat).copied().unwrap_or(0)))
                    {
                        return Err("Invalid additional votes");
                    }
                    game.discard_played_action(seat, &alias)?;
                    game.resolutions.pop_front();
                    game.resolve_reaction(
                        &mut next,
                        seat,
                        ReactionEffect::AgendaVotes {
                            seat,
                            votes: amount,
                            goods,
                            name: kind.name().into(),
                        },
                    )?;
                } else {
                    game.resolutions.pop_front();
                }
            }
            (
                ResolutionChoice::CustodiaVigilia { .. },
                ResolutionDecision::Allocation(allocation),
            ) => {
                let key = (seat, "custodia_ability".to_owned());
                if !next.technology.has(seat, "iihq")
                    || next.production.exhausted.contains(&key)
                    || allocation.total() != game.reinforcements(&next, seat).min(2)
                {
                    return Err("Allocate the available Custodia command tokens");
                }
                game.allocate(&mut next, seat, allocation)?;
                next.production.exhausted.insert(key);
                game.resolutions.pop_front();
            }
            (ResolutionChoice::CustodiaVigilia { .. }, ResolutionDecision::Decline) => {
                game.resolutions.pop_front();
            }
            (ResolutionChoice::AgencySupply { sources, .. }, ResolutionDecision::Unit(source)) => {
                if !sources.contains(&source)
                    || game.agency_supply_used.contains(&seat)
                    || !next.technology.has(seat, "asn")
                {
                    return Err("Agency Supply Network is unavailable");
                }
                let (system, _, _) = game
                    .agency_source(&next, seat, source)
                    .ok_or("Production unit unavailable")?;
                game.resolutions.pop_front();
                game.resolutions
                    .push_front(ResolutionChoice::AgencyProduction {
                        seat,
                        system,
                        source,
                    });
            }
            (
                ResolutionChoice::AgencyProduction { source, .. },
                ResolutionDecision::Produce(order),
            ) => {
                if game.agency_supply_used.contains(&seat) || !next.technology.has(seat, "asn") {
                    return Err("Agency Supply Network is unavailable");
                }
                game.produce_agency_supply(&mut next, seat, source, &order)?;
                game.resolutions.pop_front();
            }
            (
                ResolutionChoice::AgencySupply { .. } | ResolutionChoice::AgencyProduction { .. },
                ResolutionDecision::Decline,
            ) => {
                game.resolutions.pop_front();
            }
            (
                ResolutionChoice::MinisterIndustry { system, .. },
                ResolutionDecision::Produce(order),
            ) => {
                if !game.agenda.owned_by("minister_industry", seat) {
                    return Err("Minister of Industry is unavailable");
                }
                game.produce_industry(&mut next, seat, system, &order)?;
                game.resolutions.pop_front();
            }
            (ResolutionChoice::MinisterIndustry { .. }, ResolutionDecision::Decline) => {
                game.resolutions.pop_front();
            }
            (ResolutionChoice::MinisterWar { .. }, ResolutionDecision::System(system)) => {
                if !game.agenda.owned_by("minister_war", seat)
                    || game.turns.active() != seat
                    || !next
                        .tokens
                        .get(&system)
                        .is_some_and(|tokens| tokens.contains(&seat))
                {
                    return Err("Choose one of your command tokens");
                }
                next.tokens.get_mut(&system).unwrap().remove(&seat);
                game.repeal_law(&mut next, "minister_war")?;
                game.turns.grant_additional_action()?;
                game.resolutions.pop_front();
            }
            (ResolutionChoice::MinisterWar { .. }, ResolutionDecision::Decline) => {
                game.resolutions.pop_front();
                game.finish_end_turn(&mut next)?;
            }
            (
                ResolutionChoice::ImperialArbiter { .. },
                ResolutionDecision::StrategySwap { own, other, theirs },
            ) => {
                if !game.agenda.owned_by("arbiter", seat) {
                    return Err("Imperial Arbiter is unavailable");
                }
                game.turns.swap_strategy_cards(seat, own, other, theirs)?;
                game.repeal_law(&mut next, "arbiter")?;
                game.resolutions.pop_front();
                game.finish_strategy_phase();
            }
            (ResolutionChoice::ImperialArbiter { .. }, ResolutionDecision::Decline) => {
                game.resolutions.pop_front();
                game.finish_strategy_phase();
            }
            (ResolutionChoice::WormholeCleanup { .. }, ResolutionDecision::Place(true)) => {
                let destroyed: Vec<_> = next.units.values().filter(|u| {
                    matches!(u.location, Location::Space(h) if next.terrain.get(&h).is_some_and(|t| t.wormholes.contains("ALPHA") || t.wormholes.contains("BETA")))
                        && u.kind.is_ship()
                }).cloned().collect();
                let ships: std::collections::BTreeSet<_> = destroyed.iter().map(|u| u.id).collect();
                next.units.retain(|id, u| !ships.contains(id) && !matches!(u.location, Location::Cargo { carrier } if ships.contains(&carrier)));
                for unit in &destroyed {
                    game.record_destroyed_unit(&mut next, unit);
                }
                game.resolutions.pop_front();
            }
            (ResolutionChoice::InsiderInformation { .. }, ResolutionDecision::Place(true)) => {
                game.resolutions.pop_front();
            }
            (ResolutionChoice::GiveNote { recipient, .. }, ResolutionDecision::Note(index)) => {
                if !game
                    .notes
                    .get(index)
                    .is_some_and(|n| n.holder == seat && !n.in_play && n.kind.available())
                {
                    return Err("Choose a promissory note from your hand");
                }
                game.receive_note(index, recipient);
                game.resolutions.pop_front();
            }
            (
                ResolutionChoice::StrategyTradeGoods { amount, .. },
                ResolutionDecision::Place(true),
            ) => {
                next.production.gain_trade_goods(seat, amount);
                game.resolutions.pop_front();
                game.collect_pillage(&mut next);
            }
            (
                ResolutionChoice::Investments { .. },
                ResolutionDecision::StrategyGoods(placements),
            ) => {
                if placements.is_empty() {
                    game.resolutions.pop_front();
                } else {
                    if placements.len() > 8 {
                        return Err("Choose at most eight strategy cards");
                    }
                    let distinct: std::collections::BTreeSet<_> =
                        placements.iter().map(|(card, _)| *card).collect();
                    let total: u16 = placements
                        .iter()
                        .map(|(_, amount)| u16::from(*amount))
                        .sum();
                    if !game.can_play_actions(seat)
                        || distinct.len() < 3
                        || distinct.len() != placements.len()
                        || total != 5
                        || placements
                            .iter()
                            .any(|(card, amount)| !(1..=8).contains(card) || *amount == 0)
                    {
                        return Err(
                            "Place five trade goods on at least three different strategy cards",
                        );
                    }
                    game.discard_played_action(seat, "investments")?;
                    game.resolutions.pop_front();
                    game.resolve_reaction(
                        &mut next,
                        seat,
                        ReactionEffect::Investments { placements },
                    )?;
                }
            }
            (ResolutionChoice::PoliticalStability { .. }, ResolutionDecision::Place(play)) => {
                if play && !game.can_play_actions(seat) {
                    return Err("Action cards are unavailable");
                }
                if play {
                    game.discard_played_action(seat, "stability")?;
                }
                game.resolutions.pop_front();
                if play {
                    game.resolve_reaction(
                        &mut next,
                        seat,
                        ReactionEffect::PoliticalStability { seat },
                    )?;
                }
            }
            (
                ResolutionChoice::ReactionSabotage {
                    actor,
                    mut remaining,
                    effect,
                    ..
                },
                ResolutionDecision::Sabotage(card),
            ) => {
                if let Some(alias) = card {
                    if !game.can_play_actions(seat)
                        || !game.players[seat]
                            .actions
                            .iter()
                            .any(|c| c.alias == alias && c.name == "Sabotage")
                    {
                        return Err("Sabotage unavailable");
                    }
                    game.discard_played_action(seat, &alias)?;
                    game.resolutions.pop_front();
                    if let ReactionEffect::PublicDisgrace {
                        card, recipient, ..
                    } = effect
                    {
                        game.commit_strategy_pick(card, recipient)?;
                    } else if let ReactionEffect::Coup {
                        actor,
                        card,
                        mut remaining,
                    } = effect
                    {
                        if remaining.is_empty() {
                            game.commit_strategy_start(&next, card)?;
                        } else {
                            let next_seat = remaining.remove(0);
                            game.resolutions.push_front(ResolutionChoice::Coup {
                                seat: next_seat,
                                actor,
                                card,
                                remaining,
                            });
                        }
                    } else if let ReactionEffect::DeadlyPlot { mut remaining, .. } = effect {
                        if !remaining.is_empty() {
                            let next_seat = remaining.remove(0);
                            game.resolutions.push_front(ResolutionChoice::DeadlyPlot {
                                seat: next_seat,
                                remaining,
                            });
                        }
                    } else if let ReactionEffect::LegalText {
                        elected,
                        mut remaining,
                        ..
                    } = effect
                    {
                        if !remaining.is_empty() {
                            let next_seat = remaining.remove(0);
                            game.resolutions.push_front(ResolutionChoice::LegalText {
                                seat: next_seat,
                                elected,
                                remaining,
                            });
                        }
                    }
                } else {
                    game.resolutions.pop_front();
                    if remaining.is_empty() {
                        game.apply_reaction(&mut next, effect)?;
                    } else {
                        let next_seat = remaining.remove(0);
                        game.resolutions
                            .push_front(ResolutionChoice::ReactionSabotage {
                                seat: next_seat,
                                actor,
                                remaining,
                                effect,
                            });
                    }
                }
            }
            (ResolutionChoice::Summit { .. }, ResolutionDecision::Place(play)) => {
                if play {
                    if !game.can_play_actions(seat) {
                        return Err("Action cards are unavailable");
                    }
                    game.discard_played_action(seat, "summit")?;
                }
                game.resolutions.pop_front();
                if play {
                    let count = game.reinforcements(&next, seat).min(2) as u8;
                    if count > 0 {
                        game.resolutions
                            .push_front(ResolutionChoice::RiderCommands { seat, count });
                    }
                }
            }
            (
                ResolutionChoice::Sabotage {
                    actor,
                    mut remaining,
                    component,
                    ..
                },
                ResolutionDecision::Sabotage(card),
            ) => {
                if let Some(alias) = card {
                    if !game.can_play_actions(seat)
                        || !game.players[seat]
                            .actions
                            .iter()
                            .any(|c| c.alias == alias && c.name == "Sabotage")
                    {
                        return Err("Sabotage unavailable");
                    }
                    let original = component
                        .action_card()
                        .ok_or("No action card to cancel")?
                        .to_owned();
                    game.discard_played_action(seat, &alias)?;
                    game.discard_played_action(actor, &original)?;
                    game.resolutions.pop_front();
                } else {
                    game.resolutions.pop_front();
                    if remaining.is_empty() {
                        game.component_inner(&mut next, board, *component)?;
                    } else {
                        let next_seat = remaining.remove(0);
                        game.resolutions.push_front(ResolutionChoice::Sabotage {
                            seat: next_seat,
                            actor,
                            remaining,
                            component,
                        });
                    }
                }
            }
            (ResolutionChoice::KeleresLawOrder { .. }, ResolutionDecision::LawPayment(payment)) => {
                if let Some(trade_good) = payment {
                    if game.agenda.laws.is_empty() || game.agenda.blanked_laws.is_some() {
                        return Err("No laws to blank");
                    }
                    if trade_good {
                        let goods = next.production.trade_goods.entry(seat).or_default();
                        *goods = goods.checked_sub(1).ok_or("One trade good is required")?;
                    } else {
                        game.players[seat].commodities = game.players[seat]
                            .commodities
                            .checked_sub(1)
                            .ok_or("One commodity is required")?;
                    }
                    game.blank_laws(&mut next);
                }
                game.resolutions.pop_front();
            }
            (ResolutionChoice::KeleresUnlock { .. }, ResolutionDecision::Place(spend)) => {
                if spend {
                    let goods = next.production.trade_goods.entry(seat).or_default();
                    if *goods > 0 {
                        *goods -= 1;
                    } else {
                        game.spend_xander(seat, 1)?;
                    }
                    game.unlocked_commanders.insert(seat);
                }
                game.resolutions.pop_front();
            }
            (
                ResolutionChoice::MentakAgent { victim, .. },
                ResolutionDecision::Place(use_agent),
            ) => {
                if use_agent {
                    if game.players[seat].faction != "mentak"
                        || game.exhausted_agents.contains(&seat)
                    {
                        return Err("Suffi An unavailable");
                    }
                    game.exhausted_agents.insert(seat);
                    game.draw_actions(seat, 1);
                    game.draw_actions(victim, 1);
                }
                game.resolutions.pop_front();
            }
            (
                ResolutionChoice::MentakCommander { opponent, .. },
                ResolutionDecision::Place(use_commander),
            ) => {
                game.resolutions.pop_front();
                if use_commander
                    && game
                        .notes
                        .iter()
                        .any(|n| n.holder == opponent && !n.in_play && n.kind.available())
                {
                    game.resolutions.push_front(ResolutionChoice::MentakNote {
                        seat: opponent,
                        recipient: seat,
                    });
                }
            }
            (ResolutionChoice::MentakNote { recipient, .. }, ResolutionDecision::Note(index)) => {
                if !game
                    .notes
                    .get(index)
                    .is_some_and(|n| n.holder == seat && !n.in_play && n.kind.available())
                {
                    return Err("Choose a promissory note from your hand");
                }
                game.receive_note(index, recipient);
                game.resolutions.pop_front();
            }
            (
                ResolutionChoice::Dacxive { system, planet, .. },
                ResolutionDecision::Place(place),
            ) => {
                if place {
                    Self::place_unit(
                        &mut next,
                        seat,
                        crate::tactical::Kind::Infantry,
                        Location::Planet { system, planet },
                    )?;
                }
                game.resolutions.pop_front();
            }
            (ResolutionChoice::Scanlink { system, .. }, ResolutionDecision::Planet(h, planet)) => {
                if h != system || !game.scanlink_planets(&next, seat, system).contains(&planet) {
                    return Err("Choose a planet containing your units");
                }
                let traits = next.planet_info[&(system, planet.clone())]
                    .trait_name
                    .clone()
                    .ok_or("Planet has no exploration trait")?;
                game.resolutions.pop_front();
                game.exploration
                    .explore_planet(seat, system, planet, &traits, &mut game.rng);
            }
            (ResolutionChoice::Scanlink { .. }, ResolutionDecision::Decline) => {
                game.resolutions.pop_front();
            }
            (ResolutionChoice::BioStims { .. }, decision) => {
                if !next.technology.has(seat, "bs")
                    || next.technology.exhausted.contains(&(seat, "bs".into()))
                {
                    return Err("Bio-Stims is unavailable");
                }
                let (planets, techs) = game.bio_stims_targets(&next, seat);
                match decision {
                    ResolutionDecision::Planet(h, planet)
                        if planets.contains(&(h, planet.clone())) =>
                    {
                        next.production.exhausted.remove(&(seat, planet));
                        next.technology.exhausted.insert((seat, "bs".into()));
                    }
                    ResolutionDecision::Grant(alias) if techs.contains(&alias) => {
                        next.technology.exhausted.remove(&(seat, alias));
                        next.technology.exhausted.insert((seat, "bs".into()));
                    }
                    ResolutionDecision::Decline => (),
                    _ => return Err("Choose an exhausted specialty or another technology"),
                }
                game.resolutions.pop_front();
            }
            (ResolutionChoice::SelfAssembly { system, .. }, decision) => {
                match decision {
                    ResolutionDecision::SelfAssembly(h, planet, source)
                        if h == system
                            && game
                                .self_assembly_targets(&next, seat, system)
                                .contains(&(planet.clone(), source)) =>
                    {
                        if let Some(id) = source {
                            next.units.remove(&id).ok_or("Missing mech")?;
                        }
                        Self::place_unit(
                            &mut next,
                            seat,
                            Kind::Mech,
                            Location::Planet { system, planet },
                        )?;
                        next.technology.exhausted.insert((seat, "sar".into()));
                    }
                    ResolutionDecision::Decline => (),
                    _ => return Err("Choose a legal Self-Assembly destination"),
                }
                game.resolutions.pop_front();
            }
            (ResolutionChoice::YinSpinner { remaining, .. }, decision) => {
                let place = !matches!(&decision, ResolutionDecision::Decline);
                let location = match decision {
                    ResolutionDecision::Planet(system, planet) => {
                        Some(Location::Planet { system, planet })
                    }
                    ResolutionDecision::System(system) => Some(Location::Space(system)),
                    ResolutionDecision::Decline => None,
                    _ => return Err("Choose a Yin Spinner destination"),
                };
                if let Some(location) = location {
                    if !game.yin_spinner_targets(&next, seat).contains(&location) {
                        return Err("Invalid Yin Spinner destination");
                    }
                    Self::place_unit(&mut next, seat, Kind::Infantry, location)?;
                }
                game.resolutions.pop_front();
                if remaining > 1 && place && !game.yin_spinner_targets(&next, seat).is_empty() {
                    game.resolutions.push_front(ResolutionChoice::YinSpinner {
                        seat,
                        remaining: remaining - 1,
                    });
                }
            }
            (ResolutionChoice::MuaatTarget { .. }, ResolutionDecision::Player(target)) => {
                if target >= game.players.len()
                    || game.muaat_agent_systems(&next, target).is_empty()
                {
                    return Err("Choose a player with a war sun or flagship");
                }
                game.resolutions.pop_front();
                game.resolutions
                    .push_front(ResolutionChoice::MuaatSystem { seat: target });
            }
            (ResolutionChoice::MuaatSystem { .. }, ResolutionDecision::System(system)) => {
                if !game.muaat_agent_systems(&next, seat).contains(&system) {
                    return Err("Choose a system with your war sun or flagship");
                }
                game.resolutions.pop_front();
                game.resolutions
                    .push_front(ResolutionChoice::MuaatProduction { seat, system });
            }
            (
                ResolutionChoice::MuaatProduction { system, .. },
                ResolutionDecision::Produce(order),
            ) => {
                let count: u32 = order.units.values().map(|&n| u32::from(n)).sum();
                if count == 0
                    || count > 2
                    || order.units.iter().any(|(&kind, &n)| {
                        n > 0
                            && next
                                .production
                                .profiles
                                .get(&(seat, kind))
                                .is_none_or(|p| p.cost_halves > 8)
                    })
                {
                    return Err("Produce up to two units costing four or less each");
                }
                game.produce_special(&mut next, seat, system, &order)?;
                game.resolutions.pop_front();
            }
            (
                ResolutionChoice::MuaatTarget { .. }
                | ResolutionChoice::MuaatSystem { .. }
                | ResolutionChoice::MuaatProduction { .. },
                ResolutionDecision::Decline,
            ) => {
                game.resolutions.pop_front();
            }
            (
                ResolutionChoice::KeleresAdditionalAction { .. },
                ResolutionDecision::Place(use_ability),
            ) => {
                if use_ability {
                    if game.turns.active() != seat {
                        return Err("It is not your turn");
                    }
                    game.turns.grant_additional_action()?;
                }
                game.resolutions.pop_front();
            }
            (ResolutionChoice::NaaluNote { hero, .. }, ResolutionDecision::Note(index)) => {
                if !game
                    .notes
                    .get(index)
                    .is_some_and(|n| n.holder == seat && !n.in_play && n.kind.available())
                {
                    return Err("Choose a promissory note from your hand");
                }
                game.receive_note(index, hero);
                game.resolutions.pop_front();
            }
            (ResolutionChoice::YssarilShow { hero, .. }, ResolutionDecision::ShowAction(index)) => {
                let card = game.players[seat]
                    .actions
                    .get(index)
                    .ok_or("Choose an action card to show")?
                    .alias
                    .clone();
                game.resolutions.pop_front();
                game.resolutions.push_back(ResolutionChoice::YssarilChoice {
                    seat: hero,
                    player: seat,
                    card,
                });
            }
            (
                ResolutionChoice::YssarilChoice { player, card, .. },
                ResolutionDecision::Place(take),
            ) => {
                let index = game.players[player]
                    .actions
                    .iter()
                    .position(|c| c.alias == card)
                    .ok_or("Shown card is no longer available")?;
                if take {
                    let action = game.players[player].actions.remove(index);
                    game.players[seat].actions.push(action);
                    game.queue_action_limit(seat);
                } else {
                    let mut cards: Vec<_> = game.players[player]
                        .actions
                        .iter()
                        .map(|c| c.alias.clone())
                        .collect();
                    Game::shuffle(&mut game.rng, &mut cards);
                    for alias in cards.into_iter().take(3) {
                        game.discard_played_action(player, &alias)?;
                    }
                }
                game.resolutions.pop_front();
            }
            (
                ResolutionChoice::EmpyreanAgent { target, .. },
                ResolutionDecision::Place(use_agent),
            ) => {
                if use_agent {
                    if game.exhausted_agents.contains(&seat) || !game.can_use_faction_ability(seat)
                    {
                        return Err("Acamar unavailable");
                    }
                    game.exhausted_agents.insert(seat);
                }
                game.resolutions.pop_front();
                if use_agent && game.reinforcements(&next, target) > 0 {
                    game.resolutions
                        .push_front(ResolutionChoice::RiderCommands {
                            seat: target,
                            count: 1,
                        });
                }
            }
            (
                ResolutionChoice::SardakkAgent { target, system, .. },
                ResolutionDecision::Place(use_agent),
            ) => {
                if use_agent {
                    if game.sardakk_agent_planets(&next, target, system).is_empty() {
                        return Err("No eligible planet for Sardakk agent");
                    }
                    game.exhausted_agents.insert(seat);
                }
                game.resolutions.pop_front();
                if use_agent {
                    game.resolutions
                        .push_front(ResolutionChoice::SardakkInfantry {
                            seat: target,
                            system,
                        });
                }
            }
            (
                ResolutionChoice::SardakkInfantry { system, .. },
                ResolutionDecision::Planet(h, planet),
            ) => {
                if h != system
                    || !game
                        .sardakk_agent_planets(&next, seat, system)
                        .contains(&(h, planet.clone()))
                {
                    return Err("Choose a controlled planet in the active system");
                }
                for _ in 0..2 {
                    Self::place_unit(
                        &mut next,
                        seat,
                        Kind::Infantry,
                        Location::Planet {
                            system: h,
                            planet: planet.clone(),
                        },
                    )?;
                }
                game.resolutions.pop_front();
            }
            (ResolutionChoice::SardakkInfantry { .. }, ResolutionDecision::Decline) => {
                game.resolutions.pop_front();
            }
            (
                ResolutionChoice::NaazAgent { target, .. },
                ResolutionDecision::Planet(system, planet),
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
                game.resolutions.pop_front();
            }
            (ResolutionChoice::NaazAgent { .. }, ResolutionDecision::Decline) => {
                game.resolutions.pop_front();
            }
            (
                ResolutionChoice::ArborecAgent { ship, .. },
                ResolutionDecision::ReplaceShip(kind),
            ) => {
                if !game.arborec_replacements(&next, ship).contains(&kind) {
                    return Err("Invalid ship replacement");
                }
                let location = next.units[&ship].location.clone();
                Self::place_unit(&mut next, seat, kind, location)?;
                next.return_ships(seat, &[ship])?;
                game.resolutions.pop_front();
            }
            (ResolutionChoice::ArborecAgent { .. }, ResolutionDecision::Decline) => {
                game.resolutions.pop_front();
            }
            (
                ResolutionChoice::ArborecCommander { system, .. },
                ResolutionDecision::Produce(order),
            ) => {
                if order.units.values().map(|&n| u32::from(n)).sum::<u32>() != 1 {
                    return Err("Produce exactly one unit");
                }
                game.produce_special(&mut next, seat, system, &order)?;
                game.resolutions.pop_front();
            }
            (ResolutionChoice::ArborecCommander { .. }, ResolutionDecision::Decline) => {
                game.resolutions.pop_front();
            }
            (ResolutionChoice::ArborecHero { system, .. }, ResolutionDecision::Produce(order)) => {
                game.produce_special(&mut next, seat, system, &order)?;
                game.resolutions.pop_front();
            }
            (ResolutionChoice::ArborecHero { .. }, ResolutionDecision::Decline) => {
                game.resolutions.pop_front();
            }
            (ResolutionChoice::RemoveExcessCargo { system, .. }, ResolutionDecision::Unit(id)) => {
                let (h, candidates) = next
                    .capacity_violation(seat)
                    .ok_or("No capacity violation")?;
                if h != system || !candidates.contains(&id) {
                    return Err("Choose a unit using capacity in this system");
                }
                next.units.remove(&id);
                game.resolutions.pop_front();
                game.queue_capacity_check(&next, seat);
            }
            (ResolutionChoice::NekroAgent { .. }, ResolutionDecision::DiscardAction(index)) => {
                let alias = game.players[seat]
                    .actions
                    .get(index)
                    .ok_or("Choose an action card")?
                    .alias
                    .clone();
                game.discard_played_action(seat, &alias)?;
                next.production.gain_trade_goods(seat, 2);
                game.resolutions.pop_front();
            }
            (ResolutionChoice::NekroAgent { .. }, ResolutionDecision::Token(pool)) => {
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
                game.resolutions.pop_front();
            }
            (ResolutionChoice::NekroAgent { .. }, ResolutionDecision::Decline) => {
                game.resolutions.pop_front();
            }
            (
                ResolutionChoice::RiderCommands { count, .. },
                ResolutionDecision::Allocation(allocation),
            ) => {
                let expected = game.reinforcements(&next, seat).min(u16::from(count));
                if allocation.total() != expected {
                    return Err("Allocate the gained command tokens");
                }
                game.allocate(&mut next, seat, allocation)?;
                game.resolutions.pop_front();
            }
            (ResolutionChoice::RiderUnit { kind, .. }, decision) => {
                let location = match decision {
                    ResolutionDecision::Planet(system, planet) => {
                        Location::Planet { system, planet }
                    }
                    ResolutionDecision::System(system) => Location::Space(system),
                    ResolutionDecision::Decline => {
                        game.resolutions.pop_front();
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
                let system = match &location {
                    Location::Planet { system, .. } | Location::Space(system) => Some(*system),
                    _ => None,
                };
                Self::place_unit(&mut next, seat, kind, location)?;
                game.resolutions.pop_front();
                if kind == Kind::SpaceDock {
                    if let Some(system) = system {
                        game.queue_industry(&next, seat, system);
                    }
                }
            }
            (ResolutionChoice::RiderDiplomacy { .. }, ResolutionDecision::System(system)) => {
                if !game.rider_diplomacy_targets(&next, seat).contains(&system) {
                    return Err("Choose a system containing a planet you control");
                }
                for other in 0..game.players.len() {
                    if other != seat {
                        game.place_retreat_token(&mut next, other, system)?;
                    }
                }
                game.resolutions.pop_front();
            }
            (ResolutionChoice::RemoveTokens { remaining, .. }, ResolutionDecision::Token(pool)) => {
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
                    *game.resolutions.front_mut().unwrap() = ResolutionChoice::RemoveTokens {
                        seat,
                        remaining: remaining - 1,
                    };
                } else {
                    game.resolutions.pop_front();
                }
            }
            (ResolutionChoice::PlaceMech { .. }, ResolutionDecision::Planet(system, planet)) => {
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
                game.resolutions.pop_front();
            }
            (ResolutionChoice::DestroyShip { kind, .. }, ResolutionDecision::Unit(id)) => {
                if !game.directive_ship_targets(&next, seat, kind).contains(&id) {
                    return Err("Invalid ship for this directive");
                }
                next.return_ships(seat, &[id])?;
                game.resolutions.pop_front();
            }
            (ResolutionChoice::DestroyPds { planet, .. }, ResolutionDecision::Unit(id)) => {
                if !game
                    .directive_pds_targets(&next, seat, &planet)
                    .contains(&id)
                {
                    return Err("Invalid PDS for this directive");
                }
                next.units.remove(&id);
                game.resolutions.pop_front();
            }
            (
                ResolutionChoice::ReadyPlanet { remaining, .. },
                ResolutionDecision::Planet(system, planet),
            ) => {
                if next.planet_owners.get(&(system, planet.clone())) != Some(&seat)
                    || !next.production.exhausted.remove(&(seat, planet))
                {
                    return Err("Choose an exhausted planet you control");
                }
                if remaining > 1 {
                    *game.resolutions.front_mut().unwrap() = ResolutionChoice::ReadyPlanet {
                        seat,
                        remaining: remaining - 1,
                    };
                } else {
                    game.resolutions.pop_front();
                }
            }
            (
                ResolutionChoice::ExhaustPlanet { remaining, .. },
                ResolutionDecision::Planet(system, planet),
            ) => {
                if !game
                    .directive_exhaust_targets(&next, seat)
                    .contains(&(system, planet.clone()))
                {
                    return Err("Choose a ready planet you control");
                }
                next.production.exhausted.insert((seat, planet));
                if remaining > 1 && !game.directive_exhaust_targets(&next, seat).is_empty() {
                    *game.resolutions.front_mut().unwrap() = ResolutionChoice::ExhaustPlanet {
                        seat,
                        remaining: remaining - 1,
                    };
                } else {
                    game.resolutions.pop_front();
                }
            }
            (ResolutionChoice::DestroyNonFighter { .. }, ResolutionDecision::Unit(id)) => {
                if !game.directive_nonfighter_targets(&next, seat).contains(&id) {
                    return Err("Choose a non-fighter ship you control");
                }
                next.return_ships(seat, &[id])?;
                game.resolutions.pop_front();
            }
            (
                ResolutionChoice::GainTechnology {
                    options, combat, ..
                },
                ResolutionDecision::Technology(gain),
            ) => {
                if !options.contains(&gain) {
                    return Err("Invalid technology choice");
                }
                next.gain_from_player(seat, gain.source, &gain.alias, gain.token)?;
                game.record_technology_gain(&next, seat);
                if combat {
                    game.nekro_singularity_used.insert(seat);
                }
                game.resolutions.pop_front();
            }
            (ResolutionChoice::GainTechnology { .. }, ResolutionDecision::Decline) => {
                game.resolutions.pop_front();
            }
            (ResolutionChoice::ResearchGrant { options, .. }, ResolutionDecision::Grant(alias)) => {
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
                game.resolutions.pop_front();
            }
            (
                ResolutionChoice::FreeResearch { remaining, .. },
                ResolutionDecision::Research {
                    alias,
                    specialties,
                    aida,
                },
            ) => {
                game.resolutions.pop_front();
                game.research_technology(&mut next, seat, &alias, &specialties, aida)?;
                if remaining > 1 {
                    game.resolutions.push_front(ResolutionChoice::FreeResearch {
                        seat,
                        remaining: remaining - 1,
                    });
                }
            }
            (ResolutionChoice::FreeResearch { .. }, ResolutionDecision::Decline) => {
                game.resolutions.pop_front();
            }
            (
                ResolutionChoice::RedistributionChoose { system, planet, .. },
                ResolutionDecision::Player(recipient),
            ) => {
                if !game.redistribution_candidates().contains(&recipient)
                    || next.planet_owners.get(&(system, planet.clone())) != Some(&seat)
                {
                    return Err("Choose a player with the fewest victory points");
                }
                game.resolutions.pop_front();
                if game.can_place_redistribution(&next, recipient, system, &planet) {
                    game.resolutions
                        .push_front(ResolutionChoice::RedistributionPlace {
                            seat: recipient,
                            system,
                            planet,
                        });
                }
            }
            (
                ResolutionChoice::RedistributionPlace { system, planet, .. },
                ResolutionDecision::Place(place),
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
                    let previous = next.planet_owners.insert(key, seat);
                    if previous != Some(seat) {
                        game.record_planet_control(&mut next, seat, &planet, previous);
                        if game.players[seat].faction == "saar" {
                            next.production.gain_trade_goods(seat, 1);
                        }
                    }
                }
                game.resolutions.pop_front();
            }
            (
                ResolutionChoice::DestroyInSystem {
                    system, remaining, ..
                },
                ResolutionDecision::Unit(id),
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
                game.resolutions.pop_front();
                let remaining = usize::from(remaining - 1)
                    .min(game.directive_system_units(&next, seat, system).len())
                    as u8;
                if remaining > 0 {
                    game.resolutions
                        .push_front(ResolutionChoice::DestroyInSystem {
                            seat,
                            system,
                            remaining,
                        });
                }
            }
            (ResolutionChoice::CommanderTradeGood { .. }, ResolutionDecision::Place(gain)) => {
                if gain {
                    next.production.gain_trade_goods(seat, 1);
                }
                game.resolutions.pop_front();
            }
            (ResolutionChoice::CommanderActionCard { .. }, ResolutionDecision::Place(draw)) => {
                if draw {
                    game.draw_actions(seat, 1);
                }
                game.resolutions.pop_front();
            }
            (ResolutionChoice::Reclamation { kind, .. }, ResolutionDecision::Place(place)) => {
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
                game.resolutions.pop_front();
            }
            _ => return Err("Invalid directive choice"),
        }
        if game.resolutions.is_empty() {
            if game
                .agenda
                .session
                .as_ref()
                .is_some_and(|s| s.awaiting_vote_cards)
            {
                game.finish_agenda_votes(&mut next, board)?;
            }
            if game.resolutions.is_empty() && game.strategy.is_none() {
                let election = game
                    .agenda
                    .session
                    .as_mut()
                    .and_then(|s| s.pending_agenda_outcome.take());
                if let Some((outcome, award)) = election {
                    game.finish_pending_agenda(&mut next, board, &outcome, award)?;
                }
            }
            if game.resolutions.is_empty() {
                if let Some(number) = game.agenda.advance_after_resolution.take() {
                    game.finish_agenda(&mut next, board, number)?;
                }
            }
        }
        game.refresh_commanders(&next);
        if arborec_action {
            game.queue_keleres_component(game.turns.active(), false, &next);
        }
        game.collect_pillage(&mut next);
        *self = game;
        *state = next;
        Ok(())
    }
}
