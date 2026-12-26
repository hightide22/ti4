//! Game lifecycle and resumable strategy-card resolution. UI and AI submit
//! the same choices. A rejected choice leaves both game and board unchanged.
use crate::{
    agenda,
    board::Board,
    exploration,
    hex::Hex,
    objectives::{self, Cost},
    production::Order,
    secrets,
    tactical::{Activation, Kind, Location, Seat, TacticalState, Unit, UnitId},
    turns::{Phase, TurnOrder},
};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
};

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Card {
    pub alias: String,
    pub name: String,
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub points: u8,
    #[serde(default)]
    pub phase: String,
    pub source: String,
}

impl Card {
    /// Action cards whose printed timing is a component action.
    pub fn is_component_action(&self) -> bool {
        matches!(
            self.name.as_str(),
            "War Effort"
                | "Focused Research"
                | "Divert Funding"
                | "Impersonation"
                | "Scuttle"
                | "Lucky Shot"
                | "Plague"
                | "Spy"
                | "Repeal Law"
                | "Archaeological Expedition"
                | "Exploration Probe"
                | "Seize Artifact"
                | "Refit Troops"
                | "Fighter Conscription"
                | "Plagiarize"
                | "Frontline Deployment"
                | "Rise of a Messiah"
                | "Industrial Initiative"
                | "Mining Initiative"
                | "Economic Initiative"
                | "Forward Supply Base"
                | "Unexpected Action"
                | "Ghost Ship"
                | "Cripple Defenses"
                | "Ancient Burial Sites"
                | "Insubordination"
                | "Uprising"
                | "Unstable Planet"
                | "Tactical Bombardment"
                | "Reactor Meltdown"
                | "Signal Jamming"
        )
    }
}

#[derive(Debug, Clone, Default)]
pub struct Decks {
    pub agendas: Vec<agenda::Card>,
    pub actions: Vec<Card>,
    pub secrets: Vec<Card>,
    pub public: Vec<Card>,
    pub exploration: exploration::Decks,
    pub relics: Vec<Card>,
}

impl Decks {
    pub fn load(resources: &Path) -> Result<Self, String> {
        fn cards(root: &Path, file: &str, sources: &[&str]) -> Result<Vec<Card>, String> {
            let path = root.join("data").join(file);
            let data = fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
            let cards: Vec<Card> =
                serde_json::from_str(&data).map_err(|e| format!("{}: {e}", path.display()))?;
            Ok(cards
                .into_iter()
                .filter(|c| sources.contains(&c.source.as_str()))
                .collect())
        }
        Ok(Self {
            agendas: agenda::load(resources)?,
            exploration: exploration::Decks::load(resources)?,
            relics: {
                let mut relics = cards(resources, "relics/pok.json", &["pok"])?;
                relics.extend(cards(resources, "relics/codexii.json", &["codex2"])?);
                relics
            },
            actions: cards(
                resources,
                "action_cards/action_cards.json",
                &["base", "pok", "codex1"],
            )?
            .into_iter()
            .filter(|c| ACTION_DECK.contains(&c.alias.as_str()))
            .collect(),
            secrets: cards(
                resources,
                "secret_objectives/secret_objectives.json",
                &["base", "pok"],
            )?,
            public: cards(
                resources,
                "public_objectives/public_objectives.json",
                &["base", "pok"],
            )?,
        })
    }
}

// Cards with supported timing windows, including the Python reference deck.
const ACTION_DECK: &[&str] = &[
    "fs1",
    "fs2",
    "fs3",
    "fs4",
    "mb1",
    "mb2",
    "mb3",
    "mb4",
    "f_prototype",
    "sh1",
    "sh2",
    "sh3",
    "sh4",
    "emergency",
    "s_retreat1",
    "s_retreat2",
    "s_retreat3",
    "s_retreat4",
    "bunker",
    "courageous",
    "dh1",
    "dh2",
    "dh3",
    "dh4",
    "disable",
    "experimental",
    "fire_team",
    "silence_space",
    "intercept",
    "mjets1",
    "mjets2",
    "mjets3",
    "mjets4",
    "salvage",
    "upgrade",
    "war_effort",
    "rally",
    "harness",
    "counterstroke",
    "counterstroke2",
    "decoy",
    "disgrace",
    "coup",
    "reflective",
    "scramble",
    "reverse_engineer",
    "reveal_prototype",
    "confusing",
    "confounding",
    "deadly_plot",
    "parley",
    "ghost_squad",
    "fsb",
    "nav_suite",
    "assassin",
    "hack",
    "lost_star",
    "summit",
    "insider",
    "veto",
    "veto3",
    "veto4",
    "dp1",
    "dp2",
    "dp3",
    "dp4",
    "blitz",
    "solar_flare",
    "war_machine1",
    "war_machine2",
    "war_machine3",
    "war_machine4",
    "refit",
    "plagiarize",
    "master_plan",
    "f_conscription",
    "f_deployment",
    "messiah",
    "industrial_initiative",
    "mining_initiative",
    "economic_initiative",
    "fsb",
    "unexpected",
    "ghost_ship",
    "cripple",
    "abs",
    "insub",
    "uprising",
    "unstable",
    "tactical",
    "meltdown",
    "f_researched",
    "divert_funding",
    "stability",
    "investments",
    "impersonation",
    "scuttle",
    "lucky",
    "plague",
    "spy",
    "repeal",
    "arch_expedition",
    "probe",
    "seize",
    "jamming",
    "waylay",
    "rout",
    "rout2",
    "bribery",
    "bribery2",
    "bribery3",
    "bribery4",
    "distinguished",
    "distinguished2",
    "infiltrate",
    "infiltrate2",
    "reparations",
    "const_rider",
    "diplo_rider",
    "imp_rider",
    "lead_rider",
    "politic_rider",
    "tech_rider",
    "trade_rider",
    "war_rider",
    "sanction",
    "sabo1",
    "sabo2",
    "sabo3",
    "sabo4",
];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Player {
    pub faction: String,
    pub commodities: u8,
    pub commodity_limit: u8,
    pub strategic: u8,
    pub points: u8,
    pub actions: Vec<Card>,
    pub secrets: Vec<Card>,
    pub scored_secrets: Vec<Card>,
    pub relics: Vec<Card>,
    pub scored_public: BTreeSet<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Payment {
    pub planets: BTreeSet<String>,
    pub goods: u16,
    /// Commodities spent as trade goods using Xander Alexin Victori III.
    #[serde(default)]
    pub xander: u16,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KeleresLanding {
    pub seat: Seat,
    pub system: Hex,
    pub planet: String,
    pub units: Vec<UnitId>,
    pub cost: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InvasionLanding {
    pub seat: Seat,
    pub system: Hex,
    pub planet: String,
    pub units: Vec<UnitId>,
    #[serde(default)]
    pub canceled: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ScorePayment {
    pub resources: Payment,
    pub influence: Payment,
    pub goods: u16,
    #[serde(default)]
    pub xander: u16,
    pub tactical: u8,
    pub strategic: u8,
    #[serde(default)]
    pub discard: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TradeOffer {
    pub partner: Seat,
    #[serde(default)]
    pub initiator: Option<Seat>,
    pub give_goods: u16,
    pub give_commodities: u8,
    pub take_goods: u16,
    pub take_commodities: u8,
    pub give_cards: BTreeSet<usize>,
    pub take_cards: BTreeSet<usize>,
    #[serde(default)]
    pub give_notes: BTreeSet<usize>,
    #[serde(default)]
    pub take_notes: BTreeSet<usize>,
    #[serde(default)]
    pub give_fragments: BTreeSet<usize>,
    #[serde(default)]
    pub take_fragments: BTreeSet<usize>,
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct Allocation {
    pub tactical: u8,
    pub fleet: u8,
    pub strategic: u8,
}

impl Allocation {
    pub(crate) fn total(self) -> u16 {
        u16::from(self.tactical) + u16::from(self.fleet) + u16::from(self.strategic)
    }
}

#[derive(Debug, Clone)]
pub struct ResearchOrder {
    pub technology: String,
    pub specialties: Vec<String>,
    pub aida: bool,
    pub tears: Option<crate::relics::ProphetsTearsUse>,
    pub payment: Payment,
}

#[derive(Debug, Clone)]
pub enum Choice {
    Leadership {
        extra: u8,
        payment: Payment,
        allocation: Allocation,
    },
    Diplomacy {
        system: Option<Hex>,
        ready: Vec<String>,
    },
    Politics {
        speaker: Option<Seat>,
    },
    Construction {
        placements: Vec<(Kind, Hex, String)>,
    },
    Trade {
        free: Vec<Seat>,
    },
    Warfare {
        remove: Option<Hex>,
        allocation: Allocation,
    },
    WarfareProduction {
        system: Hex,
        order: Order,
    },
    Technology {
        research: Vec<ResearchOrder>,
    },
    Propagation {
        allocation: Allocation,
    },
    Imperial {
        public: Option<String>,
        payment: ScorePayment,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum Component {
    RelicAction {
        alias: String,
    },
    TitansHero,
    ArborecHero,
    MuaatAgent,
    L1z1xHero {
        destination: Hex,
        moves: Vec<crate::relocation::ShipMove>,
    },
    ArgentHero {
        moves: Vec<crate::relocation::ShipMove>,
    },
    KeleresHarkaHero,
    NaaluHero,
    WinnuHero {
        card: u8,
        invited: Vec<Seat>,
    },
    YssarilHero,
    NekroHero {
        system: Hex,
        planet: String,
        technology: Option<String>,
    },
    JolNarHero {
        replacements: Vec<(String, String)>,
    },
    SolHero,
    NomadHero,
    LetnevHero,
    EmpyreanHero,
    SaarHero {
        system: Hex,
    },
    AncientBurialSites {
        card: String,
        target: Seat,
    },
    Insubordination {
        card: String,
        target: Seat,
    },
    Uprising {
        card: String,
        system: Hex,
        planet: String,
    },
    UnstablePlanet {
        card: String,
        system: Hex,
        planet: String,
        infantry: Vec<UnitId>,
    },
    TacticalBombardment {
        card: String,
        system: Hex,
    },
    ReactorMeltdown {
        card: String,
        dock: UnitId,
    },
    FrontlineDeployment {
        card: String,
        system: Hex,
        planet: String,
    },
    RiseOfAMessiah {
        card: String,
    },
    IndustrialInitiative {
        card: String,
    },
    MiningInitiative {
        card: String,
        system: Hex,
        planet: String,
    },
    EconomicInitiative {
        card: String,
    },
    ForwardSupplyBase {
        card: String,
        recipient: Seat,
    },
    UnexpectedAction {
        card: String,
        system: Hex,
    },
    GhostShip {
        card: String,
        system: Hex,
    },
    CrippleDefenses {
        card: String,
        system: Hex,
        planet: String,
    },
    WarEffort {
        card: String,
        system: Hex,
    },
    Refit {
        card: String,
        infantry: Vec<u64>,
    },
    FighterConscription {
        card: String,
    },
    Plagiarize {
        card: String,
        technology: String,
        payment: Payment,
    },
    FocusedResearch {
        card: String,
        technology: String,
        specialties: Vec<String>,
        aida: bool,
        xander: u16,
    },
    DivertFunding {
        card: String,
        returned: String,
        technology: String,
        specialties: Vec<String>,
        aida: bool,
    },
    Impersonation {
        card: String,
        payment: Payment,
    },
    Scuttle {
        card: String,
        ships: Vec<UnitId>,
    },
    LuckyShot {
        card: String,
        ship: UnitId,
    },
    Plague {
        card: String,
        system: Hex,
        planet: String,
    },
    Spy {
        card: String,
        target: Seat,
    },
    RepealLaw {
        card: String,
        law: String,
    },
    ArchaeologicalExpedition {
        card: String,
        trait_name: String,
    },
    ExplorationProbe {
        card: String,
        system: Hex,
    },
    SeizeArtifact {
        card: String,
        target: Seat,
        fragment: usize,
    },
    SignalJamming {
        card: String,
        system: Hex,
        target: Seat,
    },
    OrbitalDrop {
        system: Hex,
        planet: String,
    },
    StarForge {
        system: Hex,
        kind: Kind,
    },
    StallTactics {
        card: String,
        deploy: Option<(Hex, String)>,
    },
    Fabrication {
        fragments: Vec<usize>,
        allocation: Allocation,
    },
}

impl Component {
    pub fn action_card(&self) -> Option<&str> {
        match self {
            Component::AncientBurialSites { card, .. }
            | Component::Insubordination { card, .. }
            | Component::Uprising { card, .. }
            | Component::UnstablePlanet { card, .. }
            | Component::TacticalBombardment { card, .. }
            | Component::ReactorMeltdown { card, .. }
            | Component::FrontlineDeployment { card, .. }
            | Component::RiseOfAMessiah { card }
            | Component::IndustrialInitiative { card }
            | Component::MiningInitiative { card, .. }
            | Component::EconomicInitiative { card }
            | Component::ForwardSupplyBase { card, .. }
            | Component::UnexpectedAction { card, .. }
            | Component::GhostShip { card, .. }
            | Component::CrippleDefenses { card, .. }
            | Component::WarEffort { card, .. }
            | Component::Refit { card, .. }
            | Component::Plagiarize { card, .. }
            | Component::FocusedResearch { card, .. }
            | Component::DivertFunding { card, .. }
            | Component::Impersonation { card, .. }
            | Component::Scuttle { card, .. }
            | Component::LuckyShot { card, .. }
            | Component::Plague { card, .. }
            | Component::Spy { card, .. }
            | Component::RepealLaw { card, .. }
            | Component::ArchaeologicalExpedition { card, .. }
            | Component::ExplorationProbe { card, .. }
            | Component::SeizeArtifact { card, .. }
            | Component::SignalJamming { card, .. }
            | Component::FighterConscription { card } => Some(card.as_str()),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Strategy {
    pub card: u8,
    pub owner: Seat,
    pub actor: Seat,
    pub primary: bool,
    remaining: Vec<Seat>,
    free_trade: BTreeSet<Seat>,
    #[serde(default)]
    pub crisis: Option<u8>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Game {
    pub turns: TurnOrder,
    pub players: Vec<Player>,
    pub strategy: Option<Strategy>,
    pub speaker: Seat,
    pub public: Vec<Card>,
    pub winner: Option<Seat>,
    pub exploration: exploration::Decks,
    pub custodians: Option<(Seat, Hex, String)>,
    pub custodians_removed: bool,
    #[serde(default)]
    pub keleres_landing: Option<KeleresLanding>,
    #[serde(default)]
    pub invasion_landing: Option<InvasionLanding>,
    #[serde(default)]
    pub(crate) parley_blocked: BTreeSet<(Hex, String)>,
    #[serde(default)]
    pub(crate) agency_supply_used: BTreeSet<Seat>,
    #[serde(default)]
    pub(crate) unlocked_commanders: BTreeSet<Seat>,
    #[serde(default)]
    pub(crate) exhausted_agents: BTreeSet<Seat>,
    #[serde(default)]
    pub(crate) purged_heroes: BTreeSet<Seat>,
    #[serde(default)]
    pub(crate) nekro_singularity_used: BTreeSet<Seat>,
    #[serde(default)]
    pub(crate) pending_antivirus: Option<usize>,
    #[serde(default)]
    pub(crate) pending_foresight: Option<(Seat, Hex)>,
    #[serde(default)]
    pub notes: Vec<crate::promissory::Note>,
    #[serde(default)]
    pub(crate) pending_trade_agreements: Vec<usize>,
    #[serde(default)]
    pub(crate) pending_political_secrets: Vec<usize>,
    #[serde(default)]
    pub(crate) pending_research_agreements: Vec<(usize, String)>,
    #[serde(default)]
    pub(crate) pending_cybernetic: Vec<usize>,
    #[serde(default)]
    pub(crate) pending_turn_notes: Vec<usize>,
    #[serde(default)]
    pending_peace_accords: Option<Seat>,
    #[serde(default)]
    pub(crate) pending_pillage: Vec<(Seat, Seat)>,
    #[serde(default)]
    custodians_units: Vec<UnitId>,
    #[serde(default)]
    custodians_landing: Option<(Seat, Hex, String)>,
    #[serde(default)]
    pub agenda: agenda::State,
    #[serde(default)]
    pub resolutions: crate::resolution::ResolutionQueue,
    #[serde(default)]
    pub(crate) minister_peace_decision: Option<bool>,
    #[serde(default)]
    pub(crate) experimental_battlestations: Vec<(Hex, Seat, UnitId)>,
    #[serde(default)]
    pub(crate) courageous_results: Vec<(usize, u8)>,
    #[serde(default)]
    pub(crate) exhausted_relics: BTreeSet<(Seat, String)>,
    #[serde(default)]
    pub(crate) scepter_requested: BTreeSet<Seat>,
    #[serde(default)]
    pub(crate) prophets_tears_use: BTreeMap<Seat, crate::relics::ProphetsTearsUse>,
    #[serde(default)]
    pub(crate) emphidia_status_offered: bool,
    pub(crate) traded_with: BTreeSet<Seat>,
    #[serde(default)]
    action_secret_windows: Vec<(Seat, Vec<String>)>,
    #[serde(default)]
    tactical_notes_at_start: BTreeSet<(Seat, Seat)>,
    #[serde(default)]
    pub(crate) combat_secret_scored: BTreeSet<Seat>,
    #[serde(default)]
    pub(crate) combat_secret_pending: BTreeSet<(Seat, String)>,
    public_deck: Vec<Card>,
    #[serde(default)]
    public_reserve: Vec<Card>,
    #[serde(default)]
    public_reserve_initialized: bool,
    action_deck: Vec<Card>,
    pub(crate) action_discard: Vec<Card>,
    relic_deck: Vec<Card>,
    secret_deck: Vec<Card>,
    #[serde(default)]
    starting_secrets: BTreeMap<Seat, Vec<Card>>,
    #[serde(default)]
    starting_technology: BTreeMap<Seat, (Vec<String>, u8)>,
    #[serde(default)]
    keleres_starting_technology: Option<(Seat, u8)>,
    #[serde(default)]
    secret_discards: Vec<Seat>,
    #[serde(default)]
    action_card_discards: Vec<Seat>,
    #[serde(default)]
    mitosis: Vec<Seat>,
    pub(crate) status_pending: Option<BTreeMap<Seat, u8>>,
    #[serde(default)]
    strategy_trade_goods: BTreeMap<u8, u16>,
    #[serde(default)]
    pub(crate) blocked_draft_cards: BTreeSet<u8>,
    scored_status: BTreeSet<Seat>,
    scored_secret_status: BTreeSet<Seat>,
    pub(crate) rng: u64,
}

impl Game {
    /// Move decisions from saves written before the shared resolution queue.
    pub(crate) fn migrate_resolution_queue(&mut self) {
        let legacy = std::mem::take(&mut self.agenda.legacy_directives);
        if !legacy.is_empty() {
            self.resolutions.prepend_legacy(legacy);
        }
    }

    /// Populate the agenda deck when loading a save from before agendas existed.
    pub fn migrate_agendas(&mut self, resources: &Path) -> Result<(), String> {
        let factions: Vec<_> = self.players.iter().map(|p| p.faction.clone()).collect();
        crate::promissory::add_missing_notes(&mut self.notes, &factions);
        if !self.public_reserve_initialized {
            let path = resources.join("data/public_objectives/public_objectives.json");
            let data = fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
            let cards: Vec<Card> = serde_json::from_str(&data).map_err(|e| e.to_string())?;
            self.public_reserve = cards
                .into_iter()
                .filter(|c| {
                    matches!(c.source.as_str(), "base" | "pok")
                        && !self
                            .public
                            .iter()
                            .chain(&self.public_deck)
                            .any(|used| used.alias == c.alias)
                })
                .collect();
            Self::shuffle(&mut self.rng, &mut self.public_reserve);
            self.public_reserve_initialized = true;
        }
        let known: BTreeSet<_> = self
            .agenda
            .deck
            .iter()
            .chain(&self.agenda.discard)
            .map(|c| c.alias.clone())
            .chain(self.agenda.laws.iter().map(|l| l.card.alias.clone()))
            .chain(self.agenda.session.iter().map(|s| s.card.alias.clone()))
            .collect();
        let missing: Vec<_> = agenda::load(resources)?
            .into_iter()
            .filter(|c| !known.contains(&c.alias))
            .collect();
        if !missing.is_empty() {
            self.agenda.deck.extend(missing);
            Self::shuffle(&mut self.rng, &mut self.agenda.deck);
        }
        Ok(())
    }

    pub fn new(
        players: Vec<(String, u8)>,
        speaker: Seat,
        decks: Decks,
        seed: u64,
    ) -> Result<Self, &'static str> {
        let turns = TurnOrder::new(players.len(), speaker)?;
        let factions: Vec<_> = players.iter().map(|(f, _)| f.clone()).collect();
        let notes = crate::promissory::starting_notes(&factions);
        let mut starting_technology = BTreeMap::new();
        for (seat, faction) in factions.iter().enumerate() {
            let (options, count): (&[&str], u8) = match faction.as_str() {
                "argent" => (&["nm", "st", "ps"], 2),
                "winnu" => (&["amd", "det", "nm", "pa", "st", "sdn", "ps", "aida"], 1),
                _ => (&[], 0),
            };
            if count > 0 {
                starting_technology
                    .insert(seat, (options.iter().map(|s| (*s).into()).collect(), count));
            }
        }
        let keleres_starting_technology = factions
            .iter()
            .position(|f| f.starts_with("keleres"))
            .map(|s| (s, 2));
        let mut game = Self {
            turns,
            players: players
                .into_iter()
                .map(|(faction, commodity_limit)| Player {
                    commodities: if faction.starts_with("keleres") {
                        commodity_limit
                    } else {
                        0
                    },
                    faction,
                    commodity_limit,
                    strategic: 2,
                    points: 0,
                    actions: Vec::new(),
                    secrets: Vec::new(),
                    scored_secrets: Vec::new(),
                    relics: Vec::new(),
                    scored_public: BTreeSet::new(),
                })
                .collect(),
            strategy: None,
            speaker,
            public: Vec::new(),
            winner: None,
            exploration: decks.exploration,
            custodians: None,
            custodians_removed: false,
            keleres_landing: None,
            invasion_landing: None,
            parley_blocked: BTreeSet::new(),
            agency_supply_used: BTreeSet::new(),
            unlocked_commanders: BTreeSet::new(),
            exhausted_agents: BTreeSet::new(),
            purged_heroes: BTreeSet::new(),
            nekro_singularity_used: BTreeSet::new(),
            pending_antivirus: None,
            pending_foresight: None,
            notes,
            pending_trade_agreements: Vec::new(),
            pending_political_secrets: Vec::new(),
            pending_research_agreements: Vec::new(),
            pending_cybernetic: Vec::new(),
            pending_turn_notes: Vec::new(),
            pending_peace_accords: None,
            pending_pillage: Vec::new(),
            custodians_units: Vec::new(),
            custodians_landing: None,
            agenda: agenda::State::new(decks.agendas),
            resolutions: Default::default(),
            minister_peace_decision: None,
            experimental_battlestations: Vec::new(),
            courageous_results: Vec::new(),
            exhausted_relics: BTreeSet::new(),
            scepter_requested: BTreeSet::new(),
            prophets_tears_use: BTreeMap::new(),
            emphidia_status_offered: false,
            traded_with: BTreeSet::new(),
            action_secret_windows: Vec::new(),
            tactical_notes_at_start: BTreeSet::new(),
            combat_secret_scored: BTreeSet::new(),
            combat_secret_pending: BTreeSet::new(),
            public_deck: decks.public,
            public_reserve: Vec::new(),
            public_reserve_initialized: true,
            action_deck: decks.actions,
            action_discard: Vec::new(),
            relic_deck: decks.relics,
            secret_deck: decks.secrets,
            starting_secrets: BTreeMap::new(),
            starting_technology,
            keleres_starting_technology,
            secret_discards: Vec::new(),
            action_card_discards: Vec::new(),
            mitosis: Vec::new(),
            status_pending: None,
            strategy_trade_goods: BTreeMap::new(),
            blocked_draft_cards: BTreeSet::new(),
            scored_status: BTreeSet::new(),
            scored_secret_status: BTreeSet::new(),
            rng: seed.max(1),
        };
        Self::shuffle(&mut game.rng, &mut game.action_deck);
        Self::shuffle(&mut game.rng, &mut game.secret_deck);
        Self::shuffle(&mut game.rng, &mut game.relic_deck);
        Self::shuffle(&mut game.rng, &mut game.agenda.deck);
        for deck in game.exploration.decks.values_mut() {
            Self::shuffle(&mut game.rng, deck);
        }
        // Stage I and II objectives are shuffled separately.
        let (mut first, mut second): (Vec<_>, Vec<_>) =
            game.public_deck.drain(..).partition(|c| c.points == 1);
        Self::shuffle(&mut game.rng, &mut first);
        Self::shuffle(&mut game.rng, &mut second);
        let mut unused = first.split_off(first.len().min(5));
        unused.extend(second.split_off(second.len().min(5)));
        game.public_reserve = unused;
        game.public_deck = first;
        game.public_deck.extend(second);
        for _ in 0..2 {
            if !game.public_deck.is_empty() {
                game.public.push(game.public_deck.remove(0));
            }
        }
        for seat in 0..game.players.len() {
            let mut choices = Vec::new();
            for _ in 0..2 {
                if let Some(card) = game.secret_deck.pop() {
                    choices.push(card);
                }
            }
            if choices.len() == 2 {
                game.starting_secrets.insert(seat, choices);
            } else {
                game.players[seat].secrets.extend(choices);
            }
        }
        Ok(game)
    }

    /// The next private starting-objective choice, in seat order.
    pub fn starting_secret_choice(&self) -> Option<(Seat, &[Card])> {
        self.starting_secrets
            .iter()
            .next()
            .map(|(&seat, cards)| (seat, cards.as_slice()))
    }

    /// Resolve other factions' starting choices before the Council chooses its technologies.
    pub fn starting_technology_choice(&self, state: &TacticalState) -> Option<(Seat, Vec<String>)> {
        if let Some((&seat, (options, _))) = self.starting_technology.iter().next() {
            return Some((seat, options.clone()));
        }
        let (seat, _) = self.keleres_starting_technology?;
        let mut options = BTreeSet::new();
        for (&other, owned) in &state.technology.owned {
            if other != seat {
                for alias in owned {
                    if state
                        .technology
                        .catalog
                        .cards
                        .get(alias)
                        .is_some_and(|t| t.faction.is_none())
                        && state.technology.can_gain(seat, alias)
                    {
                        options.insert(alias.clone());
                    }
                }
            }
        }
        Some((seat, options.into_iter().collect()))
    }

    pub fn choose_starting_technology(
        &mut self,
        state: &mut TacticalState,
        seat: Seat,
        alias: Option<&str>,
    ) -> Result<(), &'static str> {
        let (current, options) = self
            .starting_technology_choice(state)
            .ok_or("No starting technology choice")?;
        if current != seat {
            return Err("It is not this player's choice");
        }
        let Some(alias) = alias else {
            if options.is_empty()
                && self
                    .keleres_starting_technology
                    .is_some_and(|(s, _)| s == seat)
                && self.starting_technology.is_empty()
            {
                self.keleres_starting_technology = None;
                return Ok(());
            }
            return Err("Choose an offered technology");
        };
        if !options.iter().any(|t| t == alias) {
            return Err("Choose an offered technology");
        }
        state.gain_technology(seat, alias)?;
        if let Some((options, remaining)) = self.starting_technology.get_mut(&seat) {
            options.retain(|t| t != alias);
            *remaining -= 1;
            if *remaining == 0 {
                self.starting_technology.remove(&seat);
            }
        } else if let Some((_, remaining)) = self.keleres_starting_technology.as_mut() {
            *remaining -= 1;
            if *remaining == 0 {
                self.keleres_starting_technology = None;
            }
        }
        Ok(())
    }

    pub fn choose_starting_secret(&mut self, seat: Seat, alias: &str) -> Result<(), &'static str> {
        let (current, cards) = self
            .starting_secret_choice()
            .ok_or("No starting objective choice")?;
        if seat != current {
            return Err("It is not this player's choice");
        }
        let index = cards
            .iter()
            .position(|c| c.alias == alias)
            .ok_or("Choose one of the offered objectives")?;
        let mut cards = self.starting_secrets.remove(&seat).unwrap();
        self.players[seat].secrets.push(cards.remove(index));
        self.secret_deck.extend(cards);
        Self::shuffle(&mut self.rng, &mut self.secret_deck);
        Ok(())
    }

    pub(crate) fn reveal_bonus_public(&mut self, stage: u8) {
        if let Some(index) = self.public_reserve.iter().position(|c| c.points == stage) {
            self.public.push(self.public_reserve.remove(index));
        }
    }

    pub(crate) fn shuffle<T>(rng: &mut u64, deck: &mut [T]) {
        for i in (1..deck.len()).rev() {
            *rng ^= *rng << 13;
            *rng ^= *rng >> 7;
            *rng ^= *rng << 17;
            deck.swap(i, (*rng % (i as u64 + 1)) as usize);
        }
    }

    /// Roll from the same persisted random state as the card decks.
    pub fn roll_d10(&mut self) -> u8 {
        Self::random_d10(&mut self.rng)
    }

    pub fn random_d10(rng: &mut u64) -> u8 {
        loop {
            *rng ^= *rng << 13;
            *rng ^= *rng >> 7;
            *rng ^= *rng << 17;
            if *rng < u64::MAX - u64::MAX % 10 {
                return (*rng % 10 + 1) as u8;
            }
        }
    }

    pub(crate) fn draw_secret(&mut self, seat: Seat) {
        if let Some(card) = self.secret_deck.pop() {
            self.players[seat].secrets.push(card);
            if self.players[seat].secrets.len() + self.players[seat].scored_secrets.len()
                > self.secret_limit(seat)
                && !self.secret_discards.contains(&seat)
            {
                self.secret_discards.push(seat);
            }
        }
    }

    pub fn pending_secret_discard(&self) -> Option<Seat> {
        self.secret_discards.first().copied()
    }

    pub fn discard_secret(&mut self, seat: Seat, alias: &str) -> Result<(), &'static str> {
        if self.pending_secret_discard() != Some(seat) {
            return Err("No secret objective discard for this player");
        }
        let player = &mut self.players[seat];
        let index = player
            .secrets
            .iter()
            .position(|c| c.alias == alias)
            .ok_or("Choose an unscored secret objective")?;
        self.secret_deck.push(player.secrets.remove(index));
        Self::shuffle(&mut self.rng, &mut self.secret_deck);
        let limit = 3 + usize::from(player.relics.iter().any(|c| c.alias == "obsidian"));
        if player.secrets.len() + player.scored_secrets.len() <= limit {
            self.secret_discards.remove(0);
        }
        Ok(())
    }

    pub(crate) fn draw_actions(&mut self, seat: Seat, count: usize) {
        let scheming = count > 0 && self.players[seat].faction == "yssaril";
        let mut drawn = 0;
        for _ in 0..count + usize::from(scheming) {
            if self.action_deck.is_empty() {
                self.action_deck.append(&mut self.action_discard);
                Self::shuffle(&mut self.rng, &mut self.action_deck);
            }
            if let Some(card) = self.action_deck.pop() {
                self.players[seat].actions.push(card);
                drawn += 1;
            }
        }
        if scheming && drawn > 0 {
            self.action_card_discards.push(seat);
        }
        self.queue_action_limit(seat);
    }

    pub(crate) fn discard_played_action(
        &mut self,
        seat: Seat,
        alias: &str,
    ) -> Result<(), &'static str> {
        let index = self
            .players
            .get(seat)
            .and_then(|p| p.actions.iter().position(|c| c.alias == alias))
            .ok_or("Action card unavailable")?;
        let card = self.players[seat].actions.remove(index);
        self.discard_card(seat, card);
        Ok(())
    }

    pub(crate) fn discard_card(&mut self, seat: Seat, card: Card) {
        if card.is_component_action() {
            let responders: Vec<_> = (1..self.players.len())
                .map(|offset| (seat + offset) % self.players.len())
                .filter(|&s| {
                    self.can_play_actions(s)
                        && self.players[s]
                            .actions
                            .iter()
                            .any(|c| c.name == "Reverse Engineer")
                })
                .collect();
            for responder in responders {
                self.resolutions
                    .push_back(crate::resolution::ResolutionChoice::ReverseEngineer {
                        seat: responder,
                        discarder: seat,
                        alias: card.alias.clone(),
                        name: card.name.clone(),
                    });
            }
        }
        self.action_discard.push(card);
    }

    pub(crate) fn recover_discarded_action(
        &mut self,
        seat: Seat,
        alias: &str,
    ) -> Result<(), &'static str> {
        let index = self
            .action_discard
            .iter()
            .rposition(|c| c.alias == alias)
            .ok_or("Action card is no longer in the discard pile")?;
        let card = self.action_discard.remove(index);
        self.players[seat].actions.push(card);
        self.queue_action_limit(seat);
        Ok(())
    }

    pub fn can_reverse_action(&self, seat: Seat, alias: &str) -> bool {
        self.can_play_actions(seat)
            && self.players[seat]
                .actions
                .iter()
                .any(|c| c.name == "Reverse Engineer")
            && self
                .action_discard
                .iter()
                .any(|c| c.alias == alias && c.is_component_action())
    }

    pub fn action_hand_limit(&self, seat: Seat) -> usize {
        if self.players[seat].faction == "yssaril" {
            usize::MAX
        } else if self.agenda.has_law("sanctions") {
            3
        } else {
            7
        }
    }

    pub(crate) fn queue_action_limit(&mut self, seat: Seat) {
        let excess = self.players[seat]
            .actions
            .len()
            .saturating_sub(self.action_hand_limit(seat));
        let queued = self
            .action_card_discards
            .iter()
            .filter(|&&s| s == seat)
            .count();
        self.action_card_discards
            .extend(std::iter::repeat_n(seat, excess.saturating_sub(queued)));
    }

    pub fn pending_action_discard(&self) -> Option<Seat> {
        self.action_card_discards.first().copied()
    }

    pub fn has_pending_discards(&self) -> bool {
        !self.secret_discards.is_empty() || !self.action_card_discards.is_empty()
    }

    pub fn pending_mitosis(&self) -> Option<Seat> {
        self.mitosis.first().copied()
    }

    /// Place the Arborec infantry, or substitute a mech using their deploy ability.
    pub fn resolve_mitosis(
        &mut self,
        state: &mut TacticalState,
        seat: Seat,
        system: Hex,
        planet: &str,
        kind: Kind,
    ) -> Result<(), &'static str> {
        if self.pending_mitosis() != Some(seat)
            || !self.action_secret_windows.is_empty()
            || !matches!(kind, Kind::Infantry | Kind::Mech)
            || (kind == Kind::Mech && state.articles_of_war)
            || state.planet_owners.get(&(system, planet.to_owned())) != Some(&seat)
        {
            return Err("Choose a controlled planet and an available unit for Mitosis");
        }
        Self::place_unit(
            state,
            seat,
            kind,
            Location::Planet {
                system,
                planet: planet.into(),
            },
        )?;
        self.mitosis.remove(0);
        Ok(())
    }

    pub fn discard_action_card(&mut self, seat: Seat, index: usize) -> Result<(), &'static str> {
        if self.pending_action_discard() != Some(seat) || index >= self.players[seat].actions.len()
        {
            return Err("Choose an action card to discard");
        }
        let card = self.players[seat].actions.remove(index);
        self.action_card_discards.remove(0);
        self.discard_card(seat, card);
        Ok(())
    }

    pub(crate) fn discard_random_action(&mut self, seat: Seat) {
        let mut indices: Vec<_> = (0..self.players[seat].actions.len()).collect();
        Self::shuffle(&mut self.rng, &mut indices);
        if let Some(&index) = indices.first() {
            let card = self.players[seat].actions.remove(index);
            self.discard_card(seat, card);
        }
    }

    pub fn pick(&mut self, card: u8) -> Result<(), &'static str> {
        let recipient = self
            .draft_recipients()
            .into_iter()
            .next()
            .ok_or("Draft is not active")?;
        self.pick_for(card, recipient)
    }

    pub fn draft_recipients(&self) -> Vec<Seat> {
        if !matches!(self.turns.phase(), Phase::Draft { .. }) {
            return Vec::new();
        }
        let active = self.turns.active();
        if self.agenda.has_law("checks") {
            let others: Vec<_> = (0..self.players.len())
                .filter(|&seat| {
                    seat != active
                        && self
                            .turns
                            .cards(seat)
                            .is_some_and(|c| c.len() < self.turns.draft_limit())
                })
                .collect();
            if !others.is_empty() {
                return others;
            }
        }
        vec![active]
    }

    pub fn strategy_trade_goods(&self, card: u8) -> u16 {
        self.strategy_trade_goods.get(&card).copied().unwrap_or(0)
    }

    pub(crate) fn place_strategy_trade_goods(&mut self, card: u8, amount: u16) {
        let goods = self.strategy_trade_goods.entry(card).or_default();
        *goods = goods.saturating_add(amount);
    }

    pub fn pick_for(&mut self, card: u8, recipient: Seat) -> Result<(), &'static str> {
        if self.pending_resolution().is_some() {
            return Err("Resolve agenda directives first");
        }
        if self.starting_secret_choice().is_some() {
            return Err("Choose starting secret objectives first");
        }
        if !self.starting_technology.is_empty() || self.keleres_starting_technology.is_some() {
            return Err("Choose starting technologies first");
        }
        if !self.draft_recipients().contains(&recipient) {
            return Err("Choose an eligible strategy card recipient");
        }
        if !self.strategy_available(card) {
            return Err("Strategy card is unavailable");
        }
        let chooser = self.turns.active();
        let alternatives = (1..=8).any(|other| other != card && self.strategy_available(other));
        if alternatives {
            let responders: Vec<_> = (0..self.players.len())
                .map(|offset| (self.speaker + offset) % self.players.len())
                .filter(|&s| {
                    s != chooser
                        && self.can_play_actions(s)
                        && self.players[s]
                            .actions
                            .iter()
                            .any(|c| c.name == "Public Disgrace")
                })
                .collect();
            if let Some((&seat, remaining)) = responders.split_first() {
                self.resolutions
                    .push_back(crate::resolution::ResolutionChoice::PublicDisgrace {
                        seat,
                        chooser,
                        card,
                        recipient,
                        remaining: remaining.to_vec(),
                    });
                return Ok(());
            }
        }
        self.commit_strategy_pick(card, recipient)
    }

    pub fn strategy_available(&self, card: u8) -> bool {
        (1..=8).contains(&card)
            && !self.blocked_draft_cards.contains(&card)
            && !(0..self.players.len())
                .any(|s| self.turns.cards(s).is_some_and(|c| c.contains(&card)))
    }

    pub(crate) fn commit_strategy_pick(
        &mut self,
        card: u8,
        recipient: Seat,
    ) -> Result<(), &'static str> {
        self.turns.pick_for(card, recipient)?;
        self.blocked_draft_cards.clear();
        if let Some(amount) = self.strategy_trade_goods.remove(&card).filter(|&n| n > 0) {
            self.resolutions
                .push_back(crate::resolution::ResolutionChoice::StrategyTradeGoods {
                    seat: recipient,
                    amount,
                });
        }
        if self.turns.phase() == &Phase::Action {
            if let Some(seat) =
                (0..self.players.len()).find(|&s| self.agenda.owned_by("arbiter", s))
            {
                self.resolutions
                    .push_back(crate::resolution::ResolutionChoice::ImperialArbiter { seat });
            } else {
                self.finish_strategy_phase();
            }
        }
        Ok(())
    }

    pub(crate) fn finish_strategy_phase(&mut self) {
        for card in 1..=8 {
            if !(0..self.players.len()).any(|seat| {
                self.turns
                    .cards(seat)
                    .is_some_and(|cards| cards.contains(&card))
            }) {
                self.place_strategy_trade_goods(card, 1);
            }
        }
        if let Some(seat) = self.players.iter().position(|p| p.faction == "naalu") {
            self.turns.prioritize(seat);
        }
        self.queue_start_turn_notes();
    }

    pub fn can_act(&self, state: &TacticalState) -> bool {
        self.winner.is_none()
            && self.starting_technology_choice(state).is_none()
            && self.pending_trade_agreement().is_none()
            && self.pending_research_agreement().is_none()
            && self.pending_turn_note().is_none()
            && self.pending_peace_accords.is_none()
            && self.pending_resolution().is_none()
            && self.pending_foresight.is_none()
            && self.pending_pillage().is_none()
            && state.fleet_violation().is_none()
            && !self.has_pending_discards()
            && self.action_secret_windows.is_empty()
            && self.strategy.is_none()
            && self.exploration.pending.is_empty()
            && self.exploration.trait_choices.is_empty()
            && self.custodians.is_none()
            && self.keleres_landing.is_none()
            && self.invasion_landing.is_none()
            && self.status_pending.is_none()
            && self
                .turns
                .can_act(state.technology.has(self.turns.active(), "fl"))
    }

    pub fn pending_peace_accords(&self) -> Option<Seat> {
        self.pending_peace_accords
    }

    /// A planet is adjacent to its own system as well as adjacent systems.
    pub fn peace_accords_targets(
        &self,
        state: &TacticalState,
        board: &Board,
        seat: Seat,
    ) -> Vec<(Hex, String)> {
        let mut reachable = BTreeSet::new();
        for (&(system, _), &owner) in &state.planet_owners {
            if owner == seat {
                reachable.insert(system);
                reachable.extend(state.adjacent(board, system));
            }
        }
        state
            .planet_info
            .keys()
            .filter(|(system, planet)| {
                reachable.contains(system)
                    && board.get(*system).is_some_and(|tile| tile.id != "18")
                    && state.planet_owners.get(&(*system, planet.clone())) != Some(&seat)
                    && !state.units.values().any(|unit| {
                        matches!(&unit.location, Location::Planet { system: h, planet: p }
                            if h == system && p == planet)
                    })
            })
            .cloned()
            .collect()
    }

    pub fn resolve_peace_accords(
        &mut self,
        state: &mut TacticalState,
        board: &Board,
        seat: Seat,
        target: Option<(Hex, String)>,
    ) -> Result<(), &'static str> {
        if self.pending_peace_accords != Some(seat) {
            return Err("Peace Accords is not pending for this player");
        }
        if let Some((system, planet)) = target {
            if !self
                .peace_accords_targets(state, board, seat)
                .contains(&(system, planet.clone()))
            {
                return Err("Invalid Peace Accords planet");
            }
            let previous = state.planet_owners.insert((system, planet.clone()), seat);
            self.record_planet_control(state, seat, &planet, previous);
            if self.agenda.owned_by("minister_exploration", seat) {
                state.production.gain_trade_goods(seat, 1);
            }
            if previous.is_none() {
                if let Some(traits) = state
                    .planet_info
                    .get(&(system, planet.clone()))
                    .and_then(|info| info.trait_name.as_deref())
                {
                    self.exploration
                        .explore_planet(seat, system, planet, traits, &mut self.rng);
                }
            }
            self.refresh_commanders(state);
            self.collect_pillage(state);
        }
        self.pending_peace_accords = None;
        Ok(())
    }

    /// Psychoarchaeology can be used between effects during the action phase.
    pub fn psychoarchaeology_planets(
        &self,
        state: &TacticalState,
        seat: Seat,
    ) -> Vec<(Hex, String)> {
        if self.turns.phase() != &Phase::Action
            || !state.technology.has(seat, "pa")
            || state.active.is_some()
            || self.pending_resolution().is_some()
            || self.strategy.is_some()
            || self.pending_pillage().is_some()
            || self.pending_trade_agreement().is_some()
            || self.pending_research_agreement().is_some()
            || self.pending_turn_note().is_some()
            || self.pending_foresight.is_some()
            || self.has_pending_discards()
            || !self.exploration.pending.is_empty()
            || !self.exploration.trait_choices.is_empty()
            || !self.action_secret_windows.is_empty()
            || self.custodians.is_some()
            || self.pending_peace_accords.is_some()
        {
            return Vec::new();
        }
        state
            .planet_owners
            .iter()
            .filter_map(|(key, &owner)| {
                (owner == seat
                    && state.technology.specialties.contains_key(key)
                    && !state.production.exhausted.contains(&(seat, key.1.clone())))
                .then(|| key.clone())
            })
            .collect()
    }

    pub fn use_psychoarchaeology(
        &mut self,
        state: &mut TacticalState,
        seat: Seat,
        planet: (Hex, String),
    ) -> Result<(), &'static str> {
        if !self
            .psychoarchaeology_planets(state, seat)
            .contains(&planet)
        {
            return Err("Choose a ready specialty planet you control");
        }
        state.production.exhausted.insert((seat, planet.1));
        state.production.gain_trade_goods(seat, 1);
        self.collect_pillage(state);
        Ok(())
    }

    pub fn can_play_actions(&self, seat: Seat) -> bool {
        seat < self.players.len()
            && !self.agenda.owned_by("censure", seat)
            && !self.political_secret_blocks(seat)
    }

    /// Passive faction abilities remain available while Political Secret is in play.
    pub fn can_use_faction_ability(&self, seat: Seat) -> bool {
        seat < self.players.len() && !self.political_secret_blocks(seat)
    }

    /// Influence required by an opposing Council Keleres flagship in this system.
    pub fn activation_cost(&self, state: &TacticalState, target: Hex) -> u16 {
        let seat = self.turns.active();
        if state.units.values().any(|u| {
            u.owner != seat
                && u.kind == Kind::Flagship
                && self
                    .players
                    .get(u.owner)
                    .is_some_and(|p| p.faction.starts_with("keleres"))
                && u.location == Location::Space(target)
        }) {
            2
        } else {
            0
        }
    }

    pub fn activate_with_payment(
        &mut self,
        state: &mut TacticalState,
        board: &Board,
        target: Hex,
        payment: &Payment,
    ) -> Result<Activation, &'static str> {
        let cost = self.activation_cost(state, target);
        let mut next_game = self.clone();
        let mut next_state = state.clone();
        if cost > 0 {
            let seat = next_game.turns.active();
            next_game.pay(&mut next_state, seat, payment, cost, true)?;
        }
        let mut activation = next_game.activate_inner(&mut next_state, board, target)?;
        if cost > 0 {
            activation.lock_cancel();
        }
        *self = next_game;
        *state = next_state;
        Ok(activation)
    }

    pub fn activate(
        &mut self,
        state: &mut TacticalState,
        board: &Board,
        target: Hex,
    ) -> Result<Activation, &'static str> {
        if self.activation_cost(state, target) > 0 {
            return Err("Spend 2 influence to activate this system");
        }
        self.activate_inner(state, board, target)
    }

    fn activate_inner(
        &mut self,
        state: &mut TacticalState,
        board: &Board,
        target: Hex,
    ) -> Result<Activation, &'static str> {
        if !self.can_act(state) {
            return Err("Tactical action unavailable");
        }
        let seat = self.turns.active();
        let mut activation = state.activate(board, seat, target)?;
        self.tactical_notes_at_start = self
            .notes
            .iter()
            .filter(|n| n.in_play && n.holder != n.owner)
            .map(|n| (n.holder, n.owner))
            .collect();
        let peace_owner =
            (0..self.players.len()).find(|&owner| self.agenda.owned_by("minister_peace", owner));
        if let Some(owner) = peace_owner {
            let foreign_units = state.units.values().any(|unit| {
                unit.owner != seat
                    && matches!(unit.location, Location::Space(h) | Location::Planet { system: h, .. } if h == target)
            });
            if foreign_units {
                activation.lock_cancel();
                self.resolutions
                    .push_back(crate::resolution::ResolutionChoice::MinisterPeace { seat: owner });
                return Ok(activation);
            }
        }
        self.complete_activation_setup(state, activation)
    }

    /// Resume activation after the Minister of Peace has made a decision.
    /// An accepted interruption immediately ends the active player's turn.
    pub fn resume_minister_peace(
        &mut self,
        state: &mut TacticalState,
        activation: Activation,
    ) -> Result<Option<Activation>, &'static str> {
        let play = self
            .minister_peace_decision
            .take()
            .ok_or("No peace decision")?;
        if play {
            let seat = activation.owner();
            activation.finish(state);
            self.turns
                .complete_action(state.technology.has(seat, "fl"))?;
            self.finish_end_turn(state)?;
            Ok(None)
        } else {
            self.complete_activation_setup(state, activation).map(Some)
        }
    }

    pub fn minister_peace_decided(&self) -> bool {
        self.minister_peace_decision.is_some()
    }

    pub(crate) fn peace_interrupt_pending(&self) -> bool {
        self.minister_peace_decided()
            || matches!(
                self.pending_resolution(),
                Some(crate::resolution::ResolutionChoice::MinisterPeace { .. })
            )
    }

    fn complete_activation_setup(
        &mut self,
        state: &mut TacticalState,
        mut activation: Activation,
    ) -> Result<Activation, &'static str> {
        let seat = activation.owner();
        let target = activation.target();
        let ignore_shield = self.can_use_commander(state, seat, "l1z1x");
        self.parley_blocked.clear();
        state.effects.ignore_planetary_shield = ignore_shield.then_some(seat);
        let (triggered, fleet_check) = match self.activation_technologies(state, seat, target) {
            Ok(result) => result,
            Err(e) => {
                activation.cancel(state);
                return Err(e);
            }
        };
        if triggered {
            self.collect_pillage(state);
            activation.lock_cancel();
        }
        if fleet_check {
            activation.require_fleet_check();
        }
        self.queue_arborec_commander(state, seat, target);
        if state.technology.has(seat, "sdn")
            && !self.scanlink_planets(state, seat, target).is_empty()
        {
            self.resolutions
                .push_back(crate::resolution::ResolutionChoice::Scanlink {
                    seat,
                    system: target,
                });
        }
        if let Some(tokens) = state.tokens.get(&target) {
            for &owner in tokens {
                if owner != seat
                    && self.can_play_actions(owner)
                    && self.players[owner]
                        .actions
                        .iter()
                        .any(|c| c.name == "Counterstroke")
                {
                    self.resolutions.push_back(
                        crate::resolution::ResolutionChoice::Counterstroke {
                            seat: owner,
                            system: target,
                        },
                    );
                }
            }
        }
        for owner in 0..self.players.len() {
            if owner != seat
                && self.can_play_actions(owner)
                && self.players[owner]
                    .actions
                    .iter()
                    .any(|c| c.name == "Decoy Operation")
                && state.units.values().any(|u| {
                    u.owner == owner
                        && matches!(u.kind, Kind::Pds | Kind::SpaceDock)
                        && matches!(u.location, Location::Planet { system, .. } if system == target)
                })
                && !self.decoy_planets(state, owner, target).is_empty()
            {
                self.resolutions
                    .push_back(crate::resolution::ResolutionChoice::DecoyOperation {
                        seat: owner,
                        system: target,
                    });
            }
        }
        if self.pending_resolution().is_some() {
            activation.lock_cancel();
        }
        self.agency_supply_used.clear();
        Ok(activation)
    }

    pub fn silence_origins(&self, state: &TacticalState, seat: Seat) -> Vec<Hex> {
        state
            .units
            .values()
            .filter_map(|u| match u.location {
                Location::Space(h) if u.owner == seat && u.kind.is_ship() => Some(h),
                _ => None,
            })
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect()
    }

    pub fn upgrade_cruisers(&self, state: &TacticalState, activation: &Activation) -> Vec<u64> {
        let seat = self.turns.active();
        if !activation.can_play_activation_card()
            || !state.active_at(seat, activation.target())
            || !state
                .production
                .profiles
                .contains_key(&(seat, Kind::Dreadnought))
            || state
                .units
                .values()
                .filter(|u| u.owner == seat && u.kind == Kind::Dreadnought)
                .count()
                >= crate::production::limit(Kind::Dreadnought).unwrap_or(usize::MAX)
        {
            return Vec::new();
        }
        state
            .units
            .values()
            .filter(|u| {
                u.owner == seat
                    && u.kind == Kind::Cruiser
                    && u.location == Location::Space(activation.target())
            })
            .map(|u| u.id)
            .collect()
    }

    /// Cards available immediately after activating a system, before ships move.
    pub fn activation_cards(&self, state: &TacticalState, activation: &Activation) -> Vec<Card> {
        let seat = self.turns.active();
        let target = activation.target();
        if self.peace_interrupt_pending()
            || !self.can_play_actions(seat)
            || !activation.can_play_activation_card()
            || !state.active_at(seat, target)
        {
            return Vec::new();
        }
        let terrain = state.terrain.get(&target).cloned().unwrap_or_default();
        let anomaly =
            terrain.asteroid || terrain.supernova || terrain.nebula || terrain.gravity_rift;
        let enemy_ships = state
            .units
            .values()
            .any(|u| u.owner != seat && u.kind.is_ship() && u.location == Location::Space(target));
        self.players[seat]
            .actions
            .iter()
            .filter(|c| {
                let name = c.name.to_ascii_lowercase();
                !state.effects.played.contains(&name)
                    && match name.as_str() {
                        "flank speed" | "solar flare" | "nav suite" | "lost star chart" => true,
                        "in the silence of space" => !self.silence_origins(state, seat).is_empty(),
                        "upgrade" => !self.upgrade_cruisers(state, activation).is_empty(),
                        "rally" => enemy_ships && self.reinforcements(state, seat) > 0,
                        "harness energy" => {
                            anomaly
                                && self.players[seat].commodities
                                    < self.players[seat].commodity_limit
                        }
                        _ => false,
                    }
            })
            .cloned()
            .collect()
    }

    pub fn play_activation_card(
        &mut self,
        state: &mut TacticalState,
        activation: &Activation,
        alias: &str,
        origin: Option<Hex>,
    ) -> Result<(), &'static str> {
        let card = self
            .activation_cards(state, activation)
            .into_iter()
            .find(|c| c.alias == alias)
            .ok_or("Card unavailable after activation")?;
        let seat = self.turns.active();
        let name = card.name.to_ascii_lowercase();
        if name == "in the silence of space"
            && !origin.is_some_and(|h| self.silence_origins(state, seat).contains(&h))
        {
            return Err("Choose a system containing your ships");
        }
        match name.as_str() {
            "flank speed" => state.effects.flank_speed = true,
            "nav suite" => state.effects.ignore_anomalies = true,
            "lost star chart" => state.effects.lost_star_chart = true,
            "solar flare" => state.effects.solar_flare = true,
            "in the silence of space" => state.effects.silence_origin = origin,
            "rally" => {
                let cap = if self.agenda.has_law("regulations") {
                    4u16.saturating_sub(*state.production.fleet_supply.get(&seat).unwrap_or(&0))
                } else {
                    2
                };
                let count = self.reinforcements(state, seat).min(2).min(cap);
                *state.production.fleet_supply.entry(seat).or_default() += count;
            }
            "harness energy" => {
                self.players[seat].commodities = self.players[seat].commodity_limit;
                self.queue_trade_agreement(seat);
            }
            _ => return Err("Unsupported activation card"),
        }
        state.effects.played.insert(name);
        let index = self.players[seat]
            .actions
            .iter()
            .position(|c| c.alias == alias)
            .unwrap();
        let card = self.players[seat].actions.remove(index);
        self.discard_card(seat, card);
        Ok(())
    }

    pub fn play_upgrade_card(
        &mut self,
        state: &mut TacticalState,
        activation: &Activation,
        alias: &str,
        cruiser: u64,
    ) -> Result<(), &'static str> {
        let seat = self.turns.active();
        if !self
            .activation_cards(state, activation)
            .iter()
            .any(|c| c.alias == alias && c.name.eq_ignore_ascii_case("Upgrade"))
            || !self.upgrade_cruisers(state, activation).contains(&cruiser)
        {
            return Err("Choose an eligible cruiser and Upgrade card");
        }
        let mut next = state.clone();
        Self::place_unit(
            &mut next,
            seat,
            Kind::Dreadnought,
            Location::Space(activation.target()),
        )?;
        let dreadnought = *next.units.keys().next_back().unwrap();
        next.units.remove(&cruiser);
        for unit in next.units.values_mut() {
            if unit.location == (Location::Cargo { carrier: cruiser }) {
                unit.location = Location::Cargo {
                    carrier: dreadnought,
                };
            }
        }
        next.effects.played.insert("upgrade".into());
        let index = self.players[seat]
            .actions
            .iter()
            .position(|c| c.alias == alias)
            .unwrap();
        let card = self.players[seat].actions.remove(index);
        self.discard_card(seat, card);
        *state = next;
        Ok(())
    }

    pub fn invasion_cards(
        &self,
        state: &TacticalState,
        activation: &Activation,
        seat: Seat,
    ) -> Vec<Card> {
        let active = self.turns.active();
        let target = activation.target();
        if !activation.invasion_cards_open()
            || !self.can_play_actions(seat)
            || !state.active_at(active, target)
            || seat >= self.players.len()
            || state.units.values().any(|u| {
                u.owner != active && u.kind.is_ship() && u.location == Location::Space(target)
            })
        {
            return Vec::new();
        }
        let blitz = seat == active
            && state.units.values().any(|u| {
                u.owner == active
                    && u.kind.is_ship()
                    && u.kind != Kind::Fighter
                    && u.location == Location::Space(target)
                    && state
                        .production
                        .profiles
                        .get(&(active, u.kind))
                        .is_some_and(|p| p.bombardment.is_none())
            });
        let bunker = state
            .planet_owners
            .iter()
            .any(|((h, _), &owner)| *h == target && owner == seat);
        let disable = state.units.values().any(|u| {
            u.owner != seat
                && u.kind == Kind::Pds
                && matches!(u.location, Location::Planet { system, .. } if system == target)
        });
        self.players[seat]
            .actions
            .iter()
            .filter(|c| {
                let key = format!("{seat}:{}", c.name);
                !state.effects.played.contains(&key)
                    && match c.name.as_str() {
                        "Blitz" => blitz,
                        "Bunker" => bunker,
                        "Disable" => disable,
                        _ => false,
                    }
            })
            .cloned()
            .collect()
    }

    pub fn play_invasion_card(
        &mut self,
        state: &mut TacticalState,
        activation: &Activation,
        seat: Seat,
        alias: &str,
    ) -> Result<(), &'static str> {
        let card = self
            .invasion_cards(state, activation, seat)
            .into_iter()
            .find(|c| c.alias == alias)
            .ok_or("Card unavailable at start of invasion")?;
        match card.name.as_str() {
            "Blitz" => state.effects.blitz = true,
            "Bunker" => {
                state.effects.bunker.insert(seat);
            }
            "Disable" => {
                state
                    .effects
                    .disabled_pds
                    .extend((0..self.players.len()).filter(|s| *s != seat));
            }
            _ => return Err("Unsupported invasion card"),
        }
        state.effects.played.insert(format!("{seat}:{}", card.name));
        let index = self.players[seat]
            .actions
            .iter()
            .position(|c| c.alias == alias)
            .unwrap();
        let card = self.players[seat].actions.remove(index);
        self.discard_card(seat, card);
        Ok(())
    }

    pub fn war_machine_card(&self, seat: Seat) -> Option<&str> {
        if !self.can_play_actions(seat) {
            return None;
        }
        self.players
            .get(seat)?
            .actions
            .iter()
            .find(|c| c.name == "War Machine")
            .map(|c| c.alias.as_str())
    }

    /// Resolve War Machine with the order so failed orders leave the card in hand.
    pub fn produce_tactical(
        &mut self,
        state: &mut TacticalState,
        activation: &Activation,
        order: &Order,
        war_machine: Option<&str>,
    ) -> Result<Vec<u64>, &'static str> {
        if self.peace_interrupt_pending() {
            return Err("Resolve Minister of Peace first");
        }
        let seat = self.turns.active();
        if !state.active_at(seat, activation.target()) {
            return Err("No active tactical action");
        }
        let card_index = if let Some(alias) = war_machine {
            if !self.can_play_actions(seat) {
                return Err("Political Censure prevents playing action cards");
            }
            Some(
                self.players[seat]
                    .actions
                    .iter()
                    .position(|c| c.alias == alias && c.name == "War Machine")
                    .ok_or("War Machine not in hand")?,
            )
        } else {
            None
        };
        let mut next = state.clone();
        next.effects.war_machine = card_index.is_some();
        let units = self.produce_order(&mut next, seat, activation.target(), order)?;
        self.resolve_prophecy_production(&mut next, seat, order)?;
        self.record_production(&next, seat, activation.target(), &units, false);
        self.refresh_commanders(state);
        if let Some(index) = card_index {
            let card = self.players[seat].actions.remove(index);
            self.discard_card(seat, card);
        }
        *state = next;
        self.refresh_commanders(state);
        Ok(units)
    }

    pub(crate) fn queue_industry(&mut self, state: &TacticalState, seat: Seat, system: Hex) {
        if self.agenda.owned_by("minister_industry", seat)
            && state.production_capacity(seat, system) > 0
        {
            self.resolutions
                .push_back(crate::resolution::ResolutionChoice::MinisterIndustry { seat, system });
        }
    }

    pub(crate) fn produce_industry(
        &mut self,
        state: &mut TacticalState,
        seat: Seat,
        system: Hex,
        order: &Order,
    ) -> Result<(), &'static str> {
        let producers: Vec<_> = state
            .units
            .values()
            .filter(|u| u.owner == seat)
            .filter(|u| {
                state
                    .production
                    .profiles
                    .get(&(seat, u.kind))
                    .is_some_and(|p| p.production.is_some())
            })
            .filter(|u| match &u.location {
                Location::Space(h) => *h == system,
                Location::Planet { system: h, planet } => {
                    *h == system && state.planet_owners.get(&(*h, planet.clone())) == Some(&seat)
                }
                _ => false,
            })
            .collect();
        let custodia = state.custodia_mecatol(seat) == Some(system);
        if producers.is_empty() && !custodia {
            return Err("No production unit in this system");
        }
        for kind in [Kind::Infantry, Kind::Mech] {
            for destination in order.ground_destinations(kind) {
                let valid = (custodia && destination.as_deref() == Some("mr"))
                    || producers.iter().any(|u| {
                        if seat < self.players.len()
                            && self.players[seat].faction == "arborec"
                            && kind == Kind::Infantry
                            && u.kind == Kind::SpaceDock
                        {
                            return false;
                        }
                        match (&u.location, &destination) {
                            (Location::Space(_), _) => true,
                            (Location::Planet { planet, .. }, Some(p)) => planet == p,
                            _ => false,
                        }
                    });
                if !valid {
                    return Err("Choose a planet containing a production unit");
                }
            }
        }
        let previous = state.active;
        state.active = Some((seat, system));
        state.effects.production_window = true;
        let result = self.produce_order(state, seat, system, order);
        state.effects.production_window = false;
        state.active = previous;
        let units = result?;
        self.resolve_prophecy_production(state, seat, order)?;
        self.record_production(state, seat, system, &units, false);
        self.queue_production_technologies(state, seat, system, false);
        self.refresh_commanders(state);
        Ok(())
    }

    /// Apply leader effects only after the complete production order succeeds.
    pub(crate) fn produce_order(
        &mut self,
        state: &mut TacticalState,
        seat: Seat,
        system: Hex,
        order: &Order,
    ) -> Result<Vec<u64>, &'static str> {
        if order.hacan_hero && !self.can_use_hacan_hero(seat) {
            return Err("Hacan hero is not available");
        }
        if order.xander > 0 && (order.hacan_hero || self.xander_owner(seat, order.xander).is_none())
        {
            return Err("Xander cannot authorize this production payment");
        }
        let mut next = state.clone();
        let mut authorized = order.clone();
        authorized.trade_goods = authorized
            .trade_goods
            .checked_add(order.xander)
            .ok_or("Payment too large")?;
        authorized.xander = 0;
        *next.production.trade_goods.entry(seat).or_default() += order.xander;
        next.effects.hacan_hero = order.hacan_hero;
        let units = next.produce(seat, system, &authorized)?;
        next.effects.hacan_hero = false;
        self.spend_xander(seat, order.xander)?;
        *state = next;
        if order.hacan_hero {
            self.purged_heroes.insert(seat);
        }
        Ok(units)
    }

    /// Claim a planet and open effects that depend on its previous structures.
    pub fn claim_planet(
        &mut self,
        state: &mut TacticalState,
        activation: &Activation,
        planet: &str,
    ) -> Result<(), &'static str> {
        let seat = activation.owner();
        let system = activation.target();
        let previous = state.planet_owners.get(&(system, planet.into())).copied();
        let changed = previous != Some(seat);
        let structures: Vec<_> = state.units.values().filter(|u| {
            u.owner != seat && matches!(u.kind, Kind::Pds | Kind::SpaceDock)
                && matches!(&u.location, Location::Planet { system: h, planet: p } if *h == system && p == planet)
        }).map(|u| u.kind).collect();
        state.claim(activation, planet)?;
        let assimilated = state
            .technology
            .factions
            .get(&seat)
            .is_some_and(|f| f == "l1z1x");
        if changed
            && !assimilated
            && !structures.is_empty()
            && self.can_play_actions(seat)
            && self.players[seat]
                .actions
                .iter()
                .any(|c| c.name == "Infiltrate")
        {
            self.resolutions
                .push_back(crate::resolution::ResolutionChoice::Infiltrate {
                    seat,
                    system,
                    planet: planet.into(),
                    structures,
                });
        }
        self.record_planet_control(state, seat, planet, previous);
        Ok(())
    }

    /// Planet cards enter the new controller's play area exhausted.
    pub(crate) fn record_planet_control(
        &mut self,
        state: &mut TacticalState,
        seat: Seat,
        planet: &str,
        previous: Option<Seat>,
    ) {
        if previous == Some(seat) {
            return;
        }
        if let Some(previous) = previous {
            let qualifying = state.planet_info.iter().any(|((system, p), info)| {
                p == planet && (info.legendary || state.home_owners.get(system) == Some(&previous))
            });
            if qualifying {
                self.transfer_shard(previous, seat);
            }
            if state
                .planet_owners
                .keys()
                .any(|(system, p)| p == planet && state.home_systems.contains(system))
            {
                self.open_action_secrets(&[(previous, "bam")]);
            }
            state
                .production
                .exhausted
                .remove(&(previous, planet.into()));
            if self.can_play_actions(previous)
                && self.players[previous]
                    .actions
                    .iter()
                    .any(|c| c.name == "Reparations")
            {
                self.resolutions
                    .push_back(crate::resolution::ResolutionChoice::Reparations {
                        seat: previous,
                        conqueror: seat,
                    });
            }
        }
        state.production.exhausted.insert((seat, planet.into()));
    }

    /// Commit ground forces, requesting the custodians payment before landing
    /// when Mecatol Rex is still protected. False means payment is pending.
    pub fn land(
        &mut self,
        state: &mut TacticalState,
        activation: &Activation,
        planet: &str,
        units: &[UnitId],
    ) -> Result<bool, &'static str> {
        if self.peace_interrupt_pending() {
            return Err("Resolve Minister of Peace first");
        }
        let seat = self.turns.active();
        if self
            .parley_blocked
            .contains(&(activation.target(), planet.into()))
        {
            return Err("Parley returned the committed forces from this planet");
        }
        let cost = if state.articles_of_war {
            0
        } else {
            state
                .units
                .values()
                .filter(|u| {
                    u.owner != seat
                        && u.kind == Kind::Mech
                        && self
                            .players
                            .get(u.owner)
                            .is_some_and(|p| p.faction.starts_with("keleres"))
                        && matches!(&u.location, Location::Planet { system, planet: p }
                    if *system == activation.target() && p == planet)
                })
                .count()
        };
        if cost > 0 {
            if units.is_empty() || self.keleres_landing.is_some() || self.custodians.is_some() {
                return Err("Choose ground forces for landing");
            }
            let mut trial = state.clone();
            trial.land_at(seat, activation.target(), planet, units, true)?;
            self.keleres_landing = Some(KeleresLanding {
                seat,
                system: activation.target(),
                planet: planet.into(),
                units: units.to_vec(),
                cost,
            });
            return Ok(false);
        }
        if planet == "mr" && !self.custodians_removed {
            if units.is_empty() || self.custodians.is_some() {
                return Err("Choose ground forces for Mecatol Rex");
            }
            let mut trial = state.clone();
            trial.land_at(seat, activation.target(), planet, units, true)?;
            self.custodians = Some((seat, activation.target(), planet.into()));
            self.custodians_units = units.to_vec();
            return Ok(false);
        }
        self.commit_landing_or_queue(
            state,
            seat,
            activation.target(),
            planet,
            units,
            self.custodians_removed,
        )
    }

    fn commit_landing_or_queue(
        &mut self,
        state: &mut TacticalState,
        seat: Seat,
        system: Hex,
        planet: &str,
        units: &[UnitId],
        custodians_removed: bool,
    ) -> Result<bool, &'static str> {
        if units.is_empty() || self.invasion_landing.is_some() {
            return Err("Choose ground forces for landing");
        }
        let mut trial = state.clone();
        trial.land_at(seat, system, planet, units, custodians_removed)?;
        let defender = state
            .planet_owners
            .get(&(system, planet.into()))
            .copied()
            .filter(|&owner| owner != seat && self.can_play_actions(owner));
        if let Some(owner) = defender {
            let parley = self.players[owner]
                .actions
                .iter()
                .any(|c| c.name == "Parley");
            let ghost = self.players[owner]
                .actions
                .iter()
                .any(|c| c.name == "Ghost Squad")
                && !self
                    .ghost_squad_units(state, owner, system, None)
                    .is_empty()
                && self.decoy_planets(state, owner, system).len() > 1;
            if parley || ghost {
                self.invasion_landing = Some(InvasionLanding {
                    seat,
                    system,
                    planet: planet.into(),
                    units: units.to_vec(),
                    canceled: false,
                });
                if parley {
                    self.resolutions
                        .push_back(crate::resolution::ResolutionChoice::Parley { seat: owner });
                }
                if ghost {
                    self.resolutions
                        .push_back(crate::resolution::ResolutionChoice::GhostSquad {
                            seat: owner,
                            system,
                        });
                }
                return Ok(false);
            }
        }
        *state = trial;
        Ok(true)
    }

    /// Complete a landing after all cards triggered by commitment have resolved.
    pub fn resume_invasion_landing(
        &mut self,
        state: &mut TacticalState,
    ) -> Result<Option<(Seat, Hex, String)>, &'static str> {
        if self.pending_resolution().is_some() {
            return Ok(None);
        }
        let Some(landing) = self.invasion_landing.clone() else {
            return Ok(None);
        };
        if !landing.canceled {
            state.land_at(
                landing.seat,
                landing.system,
                &landing.planet,
                &landing.units,
                self.custodians_removed,
            )?;
        }
        self.invasion_landing = None;
        Ok((!landing.canceled).then_some((landing.seat, landing.system, landing.planet)))
    }

    /// The viewer resolves space cannon and ground combat after a paid landing.
    pub fn take_custodians_landing(&mut self) -> Option<(Seat, Hex, String)> {
        self.custodians_landing.take()
    }

    pub fn validate_influence_payments(
        &self,
        state: &TacticalState,
        seat: Seat,
        payments: &[Payment],
    ) -> Result<(), &'static str> {
        let mut game = self.clone();
        let mut next = state.clone();
        for payment in payments {
            game.pay(&mut next, seat, payment, 1, true)?;
        }
        Ok(())
    }

    pub fn resolve_keleres_landing(
        &mut self,
        state: &mut TacticalState,
        payments: Option<&[Payment]>,
    ) -> Result<(), &'static str> {
        let landing = self
            .keleres_landing
            .clone()
            .ok_or("No Keleres landing payment")?;
        let Some(payments) = payments else {
            self.keleres_landing = None;
            return Ok(());
        };
        if payments.len() != landing.cost {
            return Err("Make one influence payment per Keleres mech");
        }
        let mut game = self.clone();
        let mut next = state.clone();
        for payment in payments {
            game.pay(&mut next, landing.seat, payment, 1, true)?;
        }
        if landing.planet == "mr" && !game.custodians_removed {
            game.custodians = Some((landing.seat, landing.system, landing.planet));
            game.custodians_units = landing.units;
        } else {
            let landed = game.commit_landing_or_queue(
                &mut next,
                landing.seat,
                landing.system,
                &landing.planet,
                &landing.units,
                game.custodians_removed,
            )?;
            if landed {
                game.custodians_landing = Some((landing.seat, landing.system, landing.planet));
            }
        }
        game.keleres_landing = None;
        *self = game;
        *state = next;
        Ok(())
    }

    pub fn finish_tactical(
        &mut self,
        state: &mut TacticalState,
        mut activation: Activation,
    ) -> Result<(), &'static str> {
        if self.peace_interrupt_pending() {
            return Err("Resolve Minister of Peace first");
        }
        if state.fleet_violation().is_some() {
            return Err("Return excess ships before finishing the tactical action");
        }
        if self.pending_foresight.is_some()
            || self.keleres_landing.is_some()
            || self.invasion_landing.is_some()
            || self.pending_resolution().is_some()
            || self.pending_trade_agreement().is_some()
            || self.pending_research_agreement().is_some()
            || self.pending_pillage().is_some()
        {
            return Err("Resolve pending promissory notes first");
        }
        self.turns
            .complete_action(state.technology.has(self.turns.active(), "fl"))?;
        self.open_empyrean_agent(state, &mut activation);
        let activation_target = activation.target();
        let new_planets = activation.newly_controlled(state);
        let gained_planets = activation.gained_control(state);
        let seat = self.turns.active();
        self.return_play_area_notes(seat, &activation);
        self.return_ceasefire(&activation);
        activation.finish(state);
        if gained_planets.iter().any(|(_, planet)| planet == "mr") {
            self.queue_reclamation(state, seat);
        }
        if self.players[seat].faction == "saar" {
            for _ in &gained_planets {
                state.production.gain_trade_goods(seat, 1);
            }
        }
        for (system, planet) in new_planets {
            if self.agenda.owned_by("minister_exploration", seat) {
                state.production.gain_trade_goods(seat, 1);
            }
            let Some(info) = state.planet_info.get(&(system, planet.clone())) else {
                continue;
            };
            if let Some(traits) = &info.trait_name {
                self.exploration
                    .explore_planet(seat, system, planet, traits, &mut self.rng);
            }
        }
        // Dark Energy Tap explores a frontier token when a ship is in the
        // activated system at the end of the tactical action.
        let target = activation_target;
        if state.technology.has(seat, "det")
            && state.frontier.contains(&target)
            && state.units.values().any(|u| {
                u.owner == seat && u.kind.is_ship() && u.location == Location::Space(target)
            })
        {
            state.frontier.remove(&target);
            self.exploration
                .draw(seat, target, None, "FRONTIER", &mut self.rng);
        }
        self.refresh_commanders(state);
        self.collect_pillage(state);
        self.queue_sardakk_agent(state, seat, activation_target);
        if self.relic_ready(seat, "emphidia") && !self.emphidia_planets(state, seat).is_empty() {
            self.resolutions
                .push_back(crate::resolution::ResolutionChoice::RelicExplore { seat });
        }
        Ok(())
    }

    pub fn start_strategy(&mut self, state: &TacticalState, card: u8) -> Result<(), &'static str> {
        if !self.can_act(state) {
            return Err("Strategic action unavailable");
        }
        let owner = self.turns.active();
        let mut turns = self.turns.clone();
        turns.use_strategy(card, state.technology.has(owner, "fl"))?;
        let responders: Vec<_> = (1..self.players.len())
            .map(|offset| (owner + offset) % self.players.len())
            .filter(|&s| {
                self.can_play_actions(s)
                    && self.players[s]
                        .actions
                        .iter()
                        .any(|c| c.name == "Coup d'Etat")
            })
            .collect();
        if let Some((&seat, remaining)) = responders.split_first() {
            self.resolutions
                .push_back(crate::resolution::ResolutionChoice::Coup {
                    seat,
                    actor: owner,
                    card,
                    remaining: remaining.to_vec(),
                });
            return Ok(());
        }
        self.commit_strategy_start(state, card)
    }

    pub(crate) fn commit_strategy_start(
        &mut self,
        state: &TacticalState,
        card: u8,
    ) -> Result<(), &'static str> {
        let owner = self.turns.active();
        self.turns
            .use_strategy(card, state.technology.has(owner, "fl"))?;
        self.agency_supply_used.clear();
        let n = self.players.len();
        self.strategy = Some(Strategy {
            card,
            owner,
            actor: owner,
            primary: true,
            remaining: (1..n).map(|offset| (owner + offset) % n).collect(),
            free_trade: BTreeSet::new(),
            crisis: None,
        });
        Ok(())
    }

    pub(crate) fn start_crisis(&mut self, card: u8, number: u8) -> Result<(), &'static str> {
        if !(1..=8).contains(&card) || self.strategy.is_some() {
            return Err("Invalid crisis strategy");
        }
        let n = self.players.len();
        self.strategy = Some(Strategy {
            card,
            owner: self.speaker,
            actor: self.speaker,
            primary: false,
            remaining: (1..n).map(|offset| (self.speaker + offset) % n).collect(),
            free_trade: BTreeSet::new(),
            crisis: Some(number),
        });
        Ok(())
    }

    /// Place a token from reinforcements, taking one from a pool if necessary.
    fn place_crisis_token(
        &mut self,
        state: &mut TacticalState,
        seat: Seat,
        system: Hex,
    ) -> Result<(), &'static str> {
        if state.tokens.get(&system).is_some_and(|t| t.contains(&seat)) {
            return Ok(());
        }
        if self.reinforcements(state, seat) == 0 {
            if state.reserves.get(&seat).copied().unwrap_or(0) > 0 {
                *state.reserves.get_mut(&seat).unwrap() -= 1;
            } else if self.players[seat].strategic > 0 {
                self.players[seat].strategic -= 1;
            } else if state
                .production
                .fleet_supply
                .get(&seat)
                .copied()
                .unwrap_or(0)
                > 0
            {
                *state.production.fleet_supply.get_mut(&seat).unwrap() -= 1;
            } else {
                return Err("No command token available");
            }
        }
        state.tokens.entry(system).or_default().insert(seat);
        Ok(())
    }

    pub(crate) fn place_unit(
        state: &mut TacticalState,
        seat: Seat,
        kind: Kind,
        location: Location,
    ) -> Result<(), &'static str> {
        if let Location::Planet { system, planet } = &location {
            if state
                .planet_info
                .get(&(*system, planet.clone()))
                .is_some_and(|p| p.blocked)
            {
                return Err("Planet is blocked");
            }
            if kind == Kind::Pds
                && !state.unlimited_pds
                && state
                    .units
                    .values()
                    .filter(|u| u.owner == seat && u.kind == Kind::Pds && u.location == location)
                    .count()
                    >= 2
            {
                return Err("A planet can contain at most two PDS");
            }
        }
        if crate::production::limit(kind).is_some_and(|max| {
            state
                .units
                .values()
                .filter(|u| u.owner == seat && u.kind == kind)
                .count()
                >= max
        }) {
            return Err("Plastic supply exceeded");
        }
        let p = state
            .production
            .profiles
            .get(&(seat, kind))
            .ok_or("Missing unit profile")?
            .clone();
        let id = state
            .units
            .keys()
            .next_back()
            .copied()
            .unwrap_or(0)
            .checked_add(1)
            .ok_or("Unit IDs exhausted")?;
        state.units.insert(
            id,
            Unit {
                id,
                owner: seat,
                kind,
                location,
                move_value: p.move_value,
                capacity: p.capacity,
                capacity_used: p.capacity_used,
                combat_hits_on: p.combat_hits_on,
                combat_dice: p.combat_dice,
                sustain: p.sustain,
                damaged: false,
            },
        );
        Ok(())
    }

    pub fn expedition_traits(&self, state: &TacticalState, seat: Seat) -> BTreeSet<String> {
        state
            .planet_owners
            .iter()
            .filter(|(_, &owner)| owner == seat)
            .filter_map(|(key, _)| state.planet_info.get(key)?.trait_name.as_deref())
            .flat_map(|traits| traits.split(',').map(str::trim))
            .filter(|t| matches!(*t, "CULTURAL" | "HAZARDOUS" | "INDUSTRIAL"))
            .map(str::to_owned)
            .collect()
    }

    pub fn probe_targets(&self, state: &TacticalState, board: &Board, seat: Seat) -> BTreeSet<Hex> {
        let mut reachable = BTreeSet::new();
        for unit in state
            .units
            .values()
            .filter(|u| u.owner == seat && u.kind.is_ship())
        {
            if let Location::Space(h) = unit.location {
                reachable.insert(h);
                reachable.extend(state.adjacent(board, h));
            }
        }
        state.frontier.intersection(&reachable).copied().collect()
    }

    pub fn plagiarize_targets(
        &self,
        state: &TacticalState,
        board: &Board,
        seat: Seat,
    ) -> Vec<String> {
        let mut targets = BTreeSet::new();
        for other in 0..self.players.len() {
            if !self.are_neighbors(state, board, seat, other) {
                continue;
            }
            if let Some(owned) = state.technology.owned.get(&other) {
                for alias in owned {
                    if state
                        .technology
                        .catalog
                        .cards
                        .get(alias)
                        .is_some_and(|c| c.faction.is_none())
                        && state.technology.can_gain(seat, alias)
                    {
                        targets.insert(alias.clone());
                    }
                }
            }
        }
        targets.into_iter().collect()
    }

    pub fn signal_jamming_systems(
        &self,
        state: &TacticalState,
        board: &Board,
        seat: Seat,
    ) -> Vec<Hex> {
        let mut systems = BTreeSet::new();
        for unit in state
            .units
            .values()
            .filter(|u| u.owner == seat && u.kind.is_ship())
        {
            if let Location::Space(h) = unit.location {
                systems.insert(h);
                systems.extend(state.adjacent(board, h));
            }
        }
        systems
            .into_iter()
            .filter(|h| !board.is_home_system(*h))
            .collect()
    }

    /// Resolve an action-phase component ability as a single transaction.
    pub fn component(
        &mut self,
        state: &mut TacticalState,
        board: &Board,
        choice: Component,
    ) -> Result<(), &'static str> {
        let actor = self.turns.active();
        if choice.action_card().is_some() {
            let responders: Vec<_> = self
                .turns
                .response_order()
                .into_iter()
                .filter(|&seat| {
                    seat != actor
                        && self.can_play_actions(seat)
                        && self.players[seat]
                            .actions
                            .iter()
                            .any(|c| c.name == "Sabotage")
                })
                .collect();
            if let Some((&first, rest)) = responders.split_first() {
                // Validate targets and costs before opening the cancellation window.
                let mut preview = self.clone();
                let mut preview_state = state.clone();
                preview.component_inner(&mut preview_state, board, choice.clone())?;
                self.resolutions
                    .push_back(crate::resolution::ResolutionChoice::Sabotage {
                        seat: first,
                        actor,
                        remaining: rest.to_vec(),
                        component: Box::new(choice),
                    });
                return Ok(());
            }
        }
        self.component_inner(state, board, choice)
    }

    pub(crate) fn component_inner(
        &mut self,
        state: &mut TacticalState,
        board: &Board,
        choice: Component,
    ) -> Result<(), &'static str> {
        if !self.can_act(state) || state.active.is_some() {
            return Err("Component action unavailable");
        }
        let mut game = self.clone();
        let mut next = state.clone();
        game.agency_supply_used.clear();
        game.refresh_commanders(&next);
        let seat = game.turns.active();
        let card = choice.action_card().map(str::to_owned);
        if let Some(alias) = &card {
            if !game.can_play_actions(seat) {
                return Err("Political Censure prevents playing action cards");
            }
            let expected = match &choice {
                Component::AncientBurialSites { .. } => "Ancient Burial Sites",
                Component::Insubordination { .. } => "Insubordination",
                Component::Uprising { .. } => "Uprising",
                Component::UnstablePlanet { .. } => "Unstable Planet",
                Component::TacticalBombardment { .. } => "Tactical Bombardment",
                Component::ReactorMeltdown { .. } => "Reactor Meltdown",
                Component::FrontlineDeployment { .. } => "Frontline Deployment",
                Component::RiseOfAMessiah { .. } => "Rise of a Messiah",
                Component::IndustrialInitiative { .. } => "Industrial Initiative",
                Component::MiningInitiative { .. } => "Mining Initiative",
                Component::EconomicInitiative { .. } => "Economic Initiative",
                Component::ForwardSupplyBase { .. } => "Forward Supply Base",
                Component::UnexpectedAction { .. } => "Unexpected Action",
                Component::GhostShip { .. } => "Ghost Ship",
                Component::CrippleDefenses { .. } => "Cripple Defenses",
                Component::WarEffort { .. } => "War Effort",
                Component::Refit { .. } => "Refit Troops",
                Component::Plagiarize { .. } => "Plagiarize",
                Component::FocusedResearch { .. } => "Focused Research",
                Component::DivertFunding { .. } => "Divert Funding",
                Component::Impersonation { .. } => "Impersonation",
                Component::Scuttle { .. } => "Scuttle",
                Component::LuckyShot { .. } => "Lucky Shot",
                Component::Plague { .. } => "Plague",
                Component::Spy { .. } => "Spy",
                Component::RepealLaw { .. } => "Repeal Law",
                Component::ArchaeologicalExpedition { .. } => "Archaeological Expedition",
                Component::ExplorationProbe { .. } => "Exploration Probe",
                Component::SeizeArtifact { .. } => "Seize Artifact",
                Component::SignalJamming { .. } => "Signal Jamming",
                _ => "Fighter Conscription",
            };
            if !game.players[seat]
                .actions
                .iter()
                .any(|c| &c.alias == alias && c.name == expected)
            {
                return Err("Action card unavailable");
            }
        }
        match choice {
            Component::RelicAction { alias } => {
                game.start_relic_action(&mut next, board, seat, &alias)?;
            }
            Component::TitansHero => {
                if !game.can_use_titans_hero(&next, seat) {
                    return Err("Ul the Progenitor unavailable");
                }
                let key = next
                    .planets
                    .iter()
                    .find_map(|(&h, planets)| {
                        planets
                            .contains("elysium")
                            .then(|| (h, "elysium".to_owned()))
                    })
                    .ok_or("Elysium is not on the board")?;
                *next
                    .production
                    .resources
                    .get_mut(&key)
                    .ok_or("Missing Elysium resources")? += 3;
                *next
                    .production
                    .influence
                    .get_mut(&key)
                    .ok_or("Missing Elysium influence")? += 3;
                next.production.exhausted.retain(|(_, p)| p != "elysium");
                let info = next.planet_info.entry(key.clone()).or_default();
                info.attachments = info.attachments.saturating_add(1);
                next.titans_hero_planet = Some(key);
                game.purged_heroes.insert(seat);
            }
            Component::L1z1xHero { destination, moves } => {
                if !game.can_use_relocation_hero(&next, seat, "l1z1x") {
                    return Err("The Helmsman unavailable");
                }
                game.relocate_hero_ships(&mut next, board, seat, Some(destination), &moves)?;
                game.purged_heroes.insert(seat);
            }
            Component::ArgentHero { moves } => {
                if !game.can_use_relocation_hero(&next, seat, "argent") {
                    return Err("Helix Protocol unavailable");
                }
                game.relocate_hero_ships(&mut next, board, seat, None, &moves)?;
                game.purged_heroes.insert(seat);
            }
            Component::ArborecHero => {
                if !game.can_use_arborec_hero(&next, seat) {
                    return Err("Ultrasonic Emitter unavailable");
                }
                for system in game.arborec_hero_systems(&next, seat) {
                    game.resolutions
                        .push_back(crate::resolution::ResolutionChoice::ArborecHero {
                            seat,
                            system,
                        });
                }
                game.purged_heroes.insert(seat);
            }
            Component::MuaatAgent => {
                if !game.can_use_muaat_agent(&next, seat) {
                    return Err("Umbat unavailable");
                }
                game.exhausted_agents.insert(seat);
                game.resolutions
                    .push_back(crate::resolution::ResolutionChoice::MuaatTarget { seat });
            }
            Component::KeleresHarkaHero => {
                if !game.can_use_keleres_harka_hero(&next, seat) {
                    return Err("Erwan's Covenant unavailable");
                }
                let mut revealed = Vec::new();
                let mut gained = Vec::new();
                let mut recycled = false;
                while gained.len() < 3 {
                    if game.action_deck.is_empty() && !recycled {
                        game.action_deck.append(&mut game.action_discard);
                        Self::shuffle(&mut game.rng, &mut game.action_deck);
                        recycled = true;
                    }
                    let Some(card) = game.action_deck.pop() else {
                        break;
                    };
                    if card.is_component_action() {
                        gained.push(card);
                    } else {
                        revealed.push(card);
                    }
                }
                game.action_deck.extend(revealed);
                Self::shuffle(&mut game.rng, &mut game.action_deck);
                game.players[seat].actions.extend(gained);
                game.queue_action_limit(seat);
                game.purged_heroes.insert(seat);
            }
            Component::NaaluHero => {
                if !game.can_use_naalu_hero(&next, seat) {
                    return Err("The Oracle unavailable");
                }
                let n = game.players.len();
                for other in (1..n).map(|offset| (seat + offset) % n) {
                    if game
                        .notes
                        .iter()
                        .any(|n| n.holder == other && !n.in_play && n.kind.available())
                    {
                        game.resolutions.push_back(
                            crate::resolution::ResolutionChoice::NaaluNote {
                                seat: other,
                                hero: seat,
                            },
                        );
                    }
                }
                game.purged_heroes.insert(seat);
            }
            Component::WinnuHero { card, invited } => {
                if !game.can_use_winnu_hero(&next, seat) || !(1..=8).contains(&card) {
                    return Err("Reclamation unavailable");
                }
                let n = game.players.len();
                let selected: BTreeSet<_> = invited.iter().copied().collect();
                if selected.len() != invited.len() || selected.iter().any(|&s| s >= n || s == seat)
                {
                    return Err("Choose distinct other players");
                }
                game.strategy = Some(Strategy {
                    card,
                    owner: seat,
                    actor: seat,
                    primary: true,
                    remaining: (1..n)
                        .map(|offset| (seat + offset) % n)
                        .filter(|s| selected.contains(s))
                        .collect(),
                    free_trade: BTreeSet::new(),
                    crisis: None,
                });
                game.purged_heroes.insert(seat);
            }
            Component::SignalJamming { system, target, .. } => {
                if target == seat
                    || target >= game.players.len()
                    || !game
                        .signal_jamming_systems(&next, board, seat)
                        .contains(&system)
                    || next
                        .tokens
                        .get(&system)
                        .is_some_and(|tokens| tokens.contains(&target))
                {
                    return Err(
                        "Choose an eligible system and another player without a token there",
                    );
                }
                game.place_retreat_token(&mut next, target, system)?;
            }
            Component::AncientBurialSites { target, .. } => {
                if target >= game.players.len() {
                    return Err("Choose a player");
                }
                for (key, &owner) in &next.planet_owners {
                    if owner == target
                        && next
                            .planet_info
                            .get(key)
                            .and_then(|p| p.trait_name.as_deref())
                            .is_some_and(|t| t.split(',').any(|v| v.trim() == "CULTURAL"))
                    {
                        next.production.exhausted.insert((target, key.1.clone()));
                    }
                }
            }
            Component::Insubordination { target, .. } => {
                if target == seat
                    || target >= game.players.len()
                    || next.reserves.get(&target).copied().unwrap_or(0) == 0
                {
                    return Err("Choose another player with a tactic token");
                }
                *next.reserves.get_mut(&target).unwrap() -= 1;
            }
            Component::Uprising { system, planet, .. } => {
                let key = (system, planet.clone());
                let owner = *next
                    .planet_owners
                    .get(&key)
                    .ok_or("Choose a controlled planet")?;
                if owner == seat
                    || board.is_home_system(system)
                    || next.production.exhausted.contains(&(owner, planet.clone()))
                {
                    return Err("Choose a ready non-home planet controlled by another player");
                }
                let resources = *next
                    .production
                    .resources
                    .get(&key)
                    .ok_or("Missing resources")?;
                next.production.exhausted.insert((owner, planet));
                next.production.gain_trade_goods(seat, resources);
            }
            Component::UnstablePlanet {
                system,
                planet,
                infantry,
                ..
            } => {
                if !next
                    .planets
                    .get(&system)
                    .is_some_and(|p| p.contains(&planet))
                    || !next
                        .planet_info
                        .get(&(system, planet.clone()))
                        .and_then(|p| p.trait_name.as_deref())
                        .is_some_and(|t| t.split(',').any(|v| v.trim() == "HAZARDOUS"))
                {
                    return Err("Choose a hazardous planet");
                }
                let owner = *next
                    .planet_owners
                    .get(&(system, planet.clone()))
                    .ok_or("Planet is not controlled")?;
                if infantry.len() > 3
                    || infantry.iter().collect::<BTreeSet<_>>().len() != infantry.len()
                    || infantry.iter().any(|id| {
                        !next.units.get(id).is_some_and(|u| {
                            u.kind == Kind::Infantry
                                && u.location
                                    == (Location::Planet {
                                        system,
                                        planet: planet.clone(),
                                    })
                        })
                    })
                {
                    return Err("Choose up to three infantry on that planet");
                }
                next.production.exhausted.insert((owner, planet));
                for id in infantry {
                    next.units.remove(&id);
                }
            }
            Component::TacticalBombardment { system, .. } => {
                if !next.units.values().any(|u| {
                    u.owner == seat
                        && u.location == Location::Space(system)
                        && next
                            .production
                            .profiles
                            .get(&(seat, u.kind))
                            .is_some_and(|p| p.bombardment.is_some())
                }) {
                    return Err("Choose a system with your bombardment units");
                }
                for ((h, p), &owner) in &next.planet_owners {
                    if *h == system && owner != seat {
                        next.production.exhausted.insert((owner, p.clone()));
                    }
                }
            }
            Component::ReactorMeltdown { dock, .. } => {
                let unit = next
                    .units
                    .get(&dock)
                    .filter(|u| u.kind == Kind::SpaceDock)
                    .ok_or("Choose a space dock")?;
                let system = objectives::system(&next, unit).ok_or("Space dock has no system")?;
                if board.is_home_system(system) {
                    return Err("Choose a space dock in a non-home system");
                }
                next.units.remove(&dock);
            }
            Component::FrontlineDeployment { system, planet, .. } => {
                if next.planet_owners.get(&(system, planet.clone())) != Some(&seat) {
                    return Err("Choose a planet you control");
                }
                for _ in 0..3 {
                    Self::place_unit(
                        &mut next,
                        seat,
                        Kind::Infantry,
                        Location::Planet {
                            system,
                            planet: planet.clone(),
                        },
                    )?;
                }
            }
            Component::RiseOfAMessiah { .. } => {
                let planets: Vec<_> = next
                    .planet_owners
                    .iter()
                    .filter(|(k, &owner)| {
                        owner == seat && !next.planet_info.get(*k).is_some_and(|p| p.blocked)
                    })
                    .map(|((h, p), _)| (*h, p.clone()))
                    .collect();
                for (system, planet) in planets {
                    Self::place_unit(
                        &mut next,
                        seat,
                        Kind::Infantry,
                        Location::Planet { system, planet },
                    )?;
                }
            }
            Component::IndustrialInitiative { .. } | Component::EconomicInitiative { .. } => {
                let industrial = matches!(choice, Component::IndustrialInitiative { .. });
                let trait_name = if industrial { "INDUSTRIAL" } else { "CULTURAL" };
                let planets: Vec<_> = next
                    .planet_owners
                    .iter()
                    .filter(|(k, &owner)| {
                        owner == seat
                            && next
                                .planet_info
                                .get(*k)
                                .and_then(|p| p.trait_name.as_deref())
                                .is_some_and(|t| t.split(',').any(|v| v.trim() == trait_name))
                    })
                    .map(|(k, _)| k.1.clone())
                    .collect();
                if industrial {
                    next.production.gain_trade_goods(seat, planets.len() as u16);
                } else {
                    for planet in planets {
                        next.production.exhausted.remove(&(seat, planet));
                    }
                }
            }
            Component::MiningInitiative { system, planet, .. } => {
                let key = (system, planet);
                if next.planet_owners.get(&key) != Some(&seat) {
                    return Err("Choose a planet you control");
                }
                let value = *next
                    .production
                    .resources
                    .get(&key)
                    .ok_or("Missing resources")?;
                next.production.gain_trade_goods(seat, value);
            }
            Component::ForwardSupplyBase { recipient, .. } => {
                if recipient == seat || recipient >= game.players.len() {
                    return Err("Choose another player");
                }
                next.production.gain_trade_goods(seat, 3);
                next.production.gain_trade_goods(recipient, 1);
            }
            Component::UnexpectedAction { system, .. } => {
                if !next.tokens.get(&system).is_some_and(|s| s.contains(&seat)) {
                    return Err("Choose one of your command tokens");
                }
                next.tokens.get_mut(&system).unwrap().remove(&seat);
            }
            Component::GhostShip { system, .. } => {
                if board.get(system).is_none()
                    || board.is_home_system(system)
                    || !next
                        .terrain
                        .get(&system)
                        .is_some_and(|t| !t.wormholes.is_empty())
                    || next.units.values().any(|u| {
                        u.owner != seat && u.kind.is_ship() && u.location == Location::Space(system)
                    })
                {
                    return Err("Choose a non-home wormhole system without enemy ships");
                }
                Self::place_unit(&mut next, seat, Kind::Destroyer, Location::Space(system))?;
            }
            Component::CrippleDefenses { system, planet, .. } => {
                if !next
                    .planets
                    .get(&system)
                    .is_some_and(|p| p.contains(&planet))
                {
                    return Err("Choose a planet");
                }
                next.units.retain(|_, u| {
                    !(u.kind == Kind::Pds
                        && u.location
                            == (Location::Planet {
                                system,
                                planet: planet.clone(),
                            }))
                });
            }
            Component::WarEffort { system, .. } => {
                if !next.units.values().any(|u| {
                    u.owner == seat && u.kind.is_ship() && u.location == Location::Space(system)
                }) {
                    return Err("Choose a system with your ships");
                }
                Self::place_unit(&mut next, seat, Kind::Cruiser, Location::Space(system))?;
            }
            Component::Refit { infantry, .. } => {
                if infantry.is_empty()
                    || infantry.len() > 2
                    || infantry.iter().collect::<BTreeSet<_>>().len() != infantry.len()
                {
                    return Err("Choose one or two infantry");
                }
                for id in infantry {
                    let unit = next
                        .units
                        .get(&id)
                        .filter(|u| u.owner == seat && u.kind == Kind::Infantry)
                        .ok_or("Invalid infantry")?
                        .clone();
                    next.units.remove(&id);
                    Self::place_unit(&mut next, seat, Kind::Mech, unit.location)?;
                }
            }
            Component::Plagiarize {
                technology,
                payment,
                ..
            } => {
                if !game
                    .plagiarize_targets(&next, board, seat)
                    .contains(&technology)
                {
                    return Err("Choose a non-faction technology owned by a neighbor");
                }
                game.pay(&mut next, seat, &payment, 5, true)?;
                next.gain_technology(seat, &technology)?;
                game.record_technology_gain(&next, seat);
            }
            Component::DivertFunding {
                returned,
                technology,
                specialties,
                aida,
                ..
            } => {
                if returned == technology {
                    return Err("Research a different technology");
                }
                next.return_generic_technology(seat, &returned)?;
                game.research_technology(&mut next, seat, &technology, &specialties, aida)?;
            }
            Component::FocusedResearch {
                technology,
                specialties,
                aida,
                xander,
                ..
            } => {
                if xander > 4 {
                    return Err("Focused Research costs four trade goods");
                }
                let payment = Payment {
                    goods: 4 - xander,
                    xander,
                    ..Default::default()
                };
                game.pay(&mut next, seat, &payment, 4, false)?;
                game.research_technology(&mut next, seat, &technology, &specialties, aida)?;
            }
            Component::Impersonation { payment, .. } => {
                game.pay(&mut next, seat, &payment, 3, true)?;
                game.draw_secret(seat);
            }
            Component::Scuttle { ships, .. } => {
                if !(1..=2).contains(&ships.len())
                    || ships.iter().collect::<BTreeSet<_>>().len() != ships.len()
                {
                    return Err("Choose one or two distinct non-fighter ships");
                }
                let mut cost = 0u32;
                for id in &ships {
                    let unit = next.units.get(id).ok_or("Unknown ship")?;
                    if unit.owner != seat
                        || !unit.kind.is_ship()
                        || unit.kind == Kind::Fighter
                        || !matches!(unit.location, Location::Space(_))
                    {
                        return Err("Choose non-fighter ships you control");
                    }
                    cost += u32::from(
                        next.production
                            .profiles
                            .get(&(seat, unit.kind))
                            .ok_or("Missing ship profile")?
                            .cost_halves,
                    );
                }
                next.return_ships(seat, &ships)?;
                next.production
                    .gain_trade_goods(seat, cost.div_ceil(2) as u16);
            }
            Component::LuckyShot { ship, .. } => {
                let unit = next.units.get(&ship).ok_or("Unknown ship")?;
                let Location::Space(system) = unit.location else {
                    return Err("Choose a ship in space");
                };
                if !matches!(
                    unit.kind,
                    Kind::Dreadnought | Kind::Cruiser | Kind::Destroyer
                ) || !next
                    .planet_owners
                    .iter()
                    .any(|((h, _), &owner)| *h == system && owner == seat)
                {
                    return Err(
                        "Choose a dreadnought, cruiser or destroyer in a system with your planet",
                    );
                }
                next.units.remove(&ship);
                next.units
                    .retain(|_, u| u.location != (Location::Cargo { carrier: ship }));
            }
            Component::Plague { system, planet, .. } => {
                if !next
                    .planet_owners
                    .get(&(system, planet.clone()))
                    .is_some_and(|&owner| owner != seat)
                {
                    return Err("Choose a planet controlled by another player");
                }
                let infantry: Vec<_> = next
                    .units
                    .values()
                    .filter(|u| {
                        u.kind == Kind::Infantry
                            && u.location
                                == (Location::Planet {
                                    system,
                                    planet: planet.clone(),
                                })
                    })
                    .map(|u| u.id)
                    .collect();
                let hits = infantry.iter().filter(|_| game.roll_d10() >= 6).count();
                for id in infantry.into_iter().take(hits) {
                    next.units.remove(&id);
                }
            }
            Component::Spy { target, .. } => {
                if target == seat
                    || game
                        .players
                        .get(target)
                        .is_none_or(|p| p.actions.is_empty())
                {
                    return Err("Choose another player with an action card");
                }
                let mut indices: Vec<_> = (0..game.players[target].actions.len()).collect();
                Self::shuffle(&mut game.rng, &mut indices);
                let card = game.players[target].actions.remove(indices[0]);
                game.players[seat].actions.push(card);
                game.queue_action_limit(seat);
            }
            Component::RepealLaw { law, .. } => game.repeal_law(&mut next, &law)?,
            Component::ArchaeologicalExpedition { trait_name, .. } => {
                if !game.expedition_traits(&next, seat).contains(&trait_name) {
                    return Err("Choose an exploration deck matching a planet you control");
                }
                let mut discarded = Vec::new();
                for _ in 0..3 {
                    let deck = game
                        .exploration
                        .decks
                        .entry(trait_name.clone())
                        .or_default();
                    if deck.is_empty() {
                        deck.append(
                            game.exploration
                                .discards
                                .entry(trait_name.clone())
                                .or_default(),
                        );
                        Self::shuffle(&mut game.rng, deck);
                    }
                    let Some(card) = deck.pop() else {
                        break;
                    };
                    if card.resolution == "Fragment" {
                        game.exploration
                            .fragments
                            .entry(seat)
                            .or_default()
                            .push(card);
                    } else {
                        discarded.push(card);
                    }
                }
                game.exploration
                    .discards
                    .entry(trait_name)
                    .or_default()
                    .extend(discarded);
            }
            Component::ExplorationProbe { system, .. } => {
                if !game.probe_targets(&next, board, seat).contains(&system) {
                    return Err("Choose a reachable frontier token");
                }
                next.frontier.remove(&system);
                game.exploration
                    .draw(seat, system, None, "FRONTIER", &mut game.rng);
            }
            Component::SeizeArtifact {
                target, fragment, ..
            } => {
                if !game.are_neighbors(&next, board, seat, target) {
                    return Err("Choose a neighbor with a relic fragment");
                }
                let fragments = game
                    .exploration
                    .fragments
                    .get_mut(&target)
                    .ok_or("No relic fragments")?;
                if fragment >= fragments.len() {
                    return Err("Choose a relic fragment");
                }
                let card = fragments.remove(fragment);
                game.exploration
                    .fragments
                    .entry(seat)
                    .or_default()
                    .push(card);
            }
            Component::FighterConscription { .. } => {
                let systems: BTreeSet<_> = next
                    .units
                    .values()
                    .filter(|u| {
                        u.owner == seat
                            && (u.kind == Kind::SpaceDock || (u.kind.is_ship() && u.capacity > 0))
                    })
                    .filter_map(|u| match u.location {
                        Location::Space(h) | Location::Planet { system: h, .. } => Some(h),
                        _ => None,
                    })
                    .filter(|h| {
                        !next.units.values().any(|u| {
                            u.owner != seat && u.kind.is_ship() && u.location == Location::Space(*h)
                        })
                    })
                    .collect();
                if systems.is_empty() {
                    return Err("No eligible systems");
                }
                for h in systems {
                    Self::place_unit(&mut next, seat, Kind::Fighter, Location::Space(h))?;
                }
            }
            Component::YssarilHero => {
                if !game.can_use_yssaril_hero(&next, seat) {
                    return Err("Guild of Spies unavailable");
                }
                for (other, player) in game.players.iter().enumerate() {
                    if other != seat && !player.actions.is_empty() {
                        game.resolutions.push_back(
                            crate::resolution::ResolutionChoice::YssarilShow {
                                seat: other,
                                hero: seat,
                            },
                        );
                    }
                }
                game.purged_heroes.insert(seat);
            }
            Component::NekroHero {
                system,
                planet,
                technology,
            } => {
                if !game.can_use_nekro_hero(&next, seat)
                    || !game
                        .nekro_hero_planets(&next, seat)
                        .contains(&(system, planet.clone()))
                {
                    return Err("Choose an eligible technology specialty planet");
                }
                let options = next.technologies_for_specialty(seat, &(system, planet.clone()));
                if technology.as_ref().is_some_and(|t| !options.contains(t))
                    || (technology.is_none() && !options.is_empty())
                {
                    return Err("Choose a matching technology");
                }
                let key = (system, planet.clone());
                let value = next
                    .production
                    .resources
                    .get(&key)
                    .copied()
                    .unwrap_or(0)
                    .saturating_add(next.production.influence.get(&key).copied().unwrap_or(0));
                next.units.retain(|_, unit| {
                    !(unit.owner != seat
                        && matches!(&unit.location,
                    Location::Planet { system: h, planet: p } if *h == system && p == &planet))
                });
                next.production.gain_trade_goods(seat, value);
                if let Some(alias) = technology {
                    next.gain_technology(seat, &alias)?;
                }
                game.purged_heroes.insert(seat);
            }
            Component::JolNarHero { replacements } => {
                if !game.can_use_jolnar_hero(&next, seat) {
                    return Err("Genetic Memory unavailable");
                }
                next.replace_technologies(seat, &replacements)?;
                game.purged_heroes.insert(seat);
            }
            Component::SolHero => {
                if !game.can_use_sol_hero(&next, seat) {
                    return Err("Federation Hero unavailable");
                }
                for tokens in next.tokens.values_mut() {
                    tokens.remove(&seat);
                }
                next.tokens.retain(|_, tokens| !tokens.is_empty());
                game.purged_heroes.insert(seat);
            }
            Component::NomadHero => {
                if !game.can_use_nomad_hero(&next, seat) {
                    return Err("Sole Survivor unavailable");
                }
                next.nomad_hero_active.insert(seat);
            }
            Component::LetnevHero => {
                if !game.can_use_letnev_hero(&next, seat) {
                    return Err("Void Revenant unavailable");
                }
                next.letnev_hero_active.insert(seat);
            }
            Component::EmpyreanHero => {
                if !game.can_use_empyrean_hero(&next, seat) {
                    return Err("One with the Void unavailable");
                }
                for tile in board.tiles() {
                    if next
                        .planets
                        .get(&tile.position)
                        .is_none_or(|p| p.is_empty())
                    {
                        next.frontier.insert(tile.position);
                    }
                }
                let occupied: BTreeSet<_> = next
                    .units
                    .values()
                    .filter(|u| u.owner == seat && u.kind.is_ship())
                    .filter_map(|u| match u.location {
                        Location::Space(h) => Some(h),
                        _ => None,
                    })
                    .collect();
                let explored: Vec<_> = next.frontier.intersection(&occupied).copied().collect();
                for system in explored {
                    next.frontier.remove(&system);
                    game.exploration
                        .draw(seat, system, None, "FRONTIER", &mut game.rng);
                }
                game.purged_heroes.insert(seat);
            }
            Component::SaarHero { system } => {
                if !game.can_use_saar_hero(&next, board, seat)
                    || !game.saar_hero_targets(&next, board, seat).contains(&system)
                {
                    return Err("Captain of the First Fleet unavailable");
                }
                for id in game.saar_hero_units(&next, seat, system) {
                    next.units.remove(&id);
                }
                game.purged_heroes.insert(seat);
            }
            Component::OrbitalDrop { system, planet } => {
                if !game.can_use_faction_ability(seat)
                    || game.players[seat].faction != "sol"
                    || !game.can_spend_strategy_token(&next, seat)
                    || next.planet_owners.get(&(system, planet.clone())) != Some(&seat)
                    || next
                        .planet_info
                        .get(&(system, planet.clone()))
                        .is_some_and(|p| p.blocked)
                {
                    return Err("Orbital Drop unavailable");
                }
                game.spend_strategy_token(&next, seat)?;
                for _ in 0..2 {
                    Self::place_unit(
                        &mut next,
                        seat,
                        Kind::Infantry,
                        Location::Planet {
                            system,
                            planet: planet.clone(),
                        },
                    )?;
                }
            }
            Component::StarForge { system, kind } => {
                if !game.can_use_faction_ability(seat)
                    || game.players[seat].faction != "muaat"
                    || !matches!(kind, Kind::Destroyer | Kind::Fighter)
                    || !game.can_spend_strategy_token(&next, seat)
                    || !next.units.values().any(|u| {
                        u.owner == seat
                            && u.kind == Kind::WarSun
                            && u.location == Location::Space(system)
                    })
                {
                    return Err("Star Forge unavailable");
                }
                game.spend_strategy_token(&next, seat)?;
                for _ in 0..if kind == Kind::Fighter { 2 } else { 1 } {
                    Self::place_unit(&mut next, seat, kind, Location::Space(system))?;
                }
            }
            Component::StallTactics { card, deploy } => {
                if !game.can_use_faction_ability(seat) || game.players[seat].faction != "yssaril" {
                    return Err("Stall Tactics unavailable");
                }
                let index = game.players[seat]
                    .actions
                    .iter()
                    .position(|c| c.alias == card)
                    .ok_or("Choose an action card to discard")?;
                let card = game.players[seat].actions.remove(index);
                game.discard_card(seat, card);
                if let Some((system, planet)) = deploy {
                    if next.planet_owners.get(&(system, planet.clone())) != Some(&seat) {
                        return Err("Choose a controlled planet for the mech");
                    }
                    Self::place_unit(
                        &mut next,
                        seat,
                        Kind::Mech,
                        Location::Planet { system, planet },
                    )?;
                }
            }
            Component::Fabrication {
                mut fragments,
                allocation,
            } => {
                if !game.can_use_faction_ability(seat)
                    || game.players[seat].faction != "naaz"
                    || !(1..=2).contains(&fragments.len())
                    || fragments.iter().collect::<BTreeSet<_>>().len() != fragments.len()
                {
                    return Err("Choose one or two relic fragments for Fabrication");
                }
                let owned = game
                    .exploration
                    .fragments
                    .get(&seat)
                    .ok_or("No relic fragments")?;
                let mut types = BTreeSet::new();
                for &index in &fragments {
                    let fragment = owned.get(index).ok_or("Unknown relic fragment")?;
                    if !fragment.id.starts_with("urf") {
                        types.insert(fragment.trait_name.as_str());
                    }
                }
                let relic = fragments.len() == 2;
                if relic && (types.len() > 1 || game.relic_deck.is_empty()) {
                    return Err("Choose matching fragments and an available relic");
                }
                if !relic && (allocation.total() != 1 || game.reinforcements(&next, seat) == 0) {
                    return Err("Choose a command pool with a token available");
                }
                fragments.sort_unstable_by(|a, b| b.cmp(a));
                let owned = game.exploration.fragments.get_mut(&seat).unwrap();
                for index in fragments {
                    owned.remove(index);
                }
                if relic {
                    game.draw_relic(seat);
                } else {
                    game.allocate(&mut next, seat, allocation)?;
                }
            }
        }
        let played_card = card.is_some();
        if let Some(alias) = card {
            let index = game.players[seat]
                .actions
                .iter()
                .position(|c| c.alias == alias)
                .unwrap();
            let card = game.players[seat].actions.remove(index);
            game.discard_card(seat, card);
        }
        game.turns
            .complete_action(next.technology.has(seat, "fl"))?;
        game.refresh_commanders(&next);
        game.queue_keleres_component(seat, played_card, &next);
        game.collect_pillage(&mut next);
        *self = game;
        *state = next;
        Ok(())
    }

    pub fn prototype_payment(&self, state: &TacticalState, seat: Seat) -> Option<Payment> {
        let mut planets: Vec<_> = state
            .payment_planets(seat)
            .into_iter()
            .filter(|p| !state.production.exhausted.contains(&(seat, p.clone())))
            .map(|p| {
                let value = state.payment_planet_value(seat, &p, false).unwrap_or(0);
                (p, value)
            })
            .collect();
        planets.sort_by_key(|(p, v)| (std::cmp::Reverse(*v), p.clone()));
        let mut payment = Payment::default();
        let mut value = 0u32;
        for (planet, amount) in planets {
            if value >= 4 {
                break;
            }
            if amount > 0 {
                payment.planets.insert(planet);
                value += u32::from(amount);
            }
        }
        let rate = state.trade_good_value(seat).max(1);
        let goods = state
            .production
            .trade_goods
            .get(&seat)
            .copied()
            .unwrap_or(0);
        payment.goods = goods.min((4u32.saturating_sub(value).div_ceil(rate)) as u16);
        value += u32::from(payment.goods) * rate;
        if value < 4 {
            payment.xander = (1..=(4 - value) as u16)
                .filter(|&n| self.xander_owner(seat, n).is_some())
                .max()
                .unwrap_or(0);
        }
        (value + u32::from(payment.xander) >= 4).then_some(payment)
    }

    pub fn prototype_options(
        &self,
        state: &TacticalState,
        seat: Seat,
        kinds: &[Kind],
    ) -> Vec<String> {
        state
            .technology
            .catalog
            .upgrades
            .iter()
            .filter(|u| kinds.contains(&u.kind) && state.technology.available(seat, &u.technology))
            .filter(|u| {
                state
                    .find_research_plan_matching(seat, Some(&u.technology), |next| {
                        self.prototype_payment(next, seat).is_some()
                    })
                    .is_some()
            })
            .map(|u| u.technology.clone())
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect()
    }

    pub fn prototype_plan(
        &self,
        state: &TacticalState,
        seat: Seat,
        kinds: &[Kind],
    ) -> Option<(String, Vec<String>, bool, Payment)> {
        let (alias, specialties, aida) = self
            .prototype_options(state, seat, kinds)
            .iter()
            .find_map(|alias| {
                state.find_research_plan_matching(seat, Some(alias), |next| {
                    self.prototype_payment(next, seat).is_some()
                })
            })?;
        let mut next = state.clone();
        next.research(seat, &alias, &specialties, aida).ok()?;
        Some((
            alias,
            specialties,
            aida,
            self.prototype_payment(&next, seat)?,
        ))
    }

    pub fn scramble_card(&self, shooter: Seat) -> Option<(Seat, &str)> {
        (1..self.players.len())
            .map(|offset| (shooter + offset) % self.players.len())
            .filter(|&seat| self.can_play_actions(seat))
            .find_map(|seat| {
                self.players[seat]
                    .actions
                    .iter()
                    .find(|c| c.name == "Scramble Frequency")
                    .map(|c| (seat, c.alias.as_str()))
            })
    }

    pub fn barrage_scramble_sides(&self, battle: &crate::combat::Battle) -> Vec<usize> {
        (0..2)
            .filter(|&side| {
                battle.barrage_dice(side) > 0
                    && battle
                        .owner(side)
                        .and_then(|seat| self.scramble_card(seat))
                        .is_some()
            })
            .collect()
    }

    pub fn roll_barrage(
        &self,
        battle: &mut crate::combat::Battle,
        dice: [&[u8]; 2],
    ) -> Result<[u32; 2], &'static str> {
        if self.barrage_scramble_sides(battle).is_empty() {
            battle.roll_barrage(dice)
        } else {
            battle.hold_barrage_scramble(dice)?;
            Ok([0, 0])
        }
    }

    pub fn play_scramble_barrage(
        &mut self,
        battle: &mut crate::combat::Battle,
        side: usize,
        dice: &[u8],
    ) -> Result<[u32; 2], &'static str> {
        if !battle.has_barrage_scramble() || !self.barrage_scramble_sides(battle).contains(&side) {
            return Err("No barrage roll to scramble");
        }
        let shooter = battle.owner(side).ok_or("No barrage shooter")?;
        let (seat, alias) = self
            .scramble_card(shooter)
            .ok_or("Scramble Frequency unavailable")?;
        let alias = alias.to_owned();
        let hits = battle.close_barrage_scramble(Some((side, dice)))?;
        self.discard_played_action(seat, &alias)?;
        Ok(hits)
    }

    pub fn roll_fire(
        &self,
        state: &mut TacticalState,
        window: &mut crate::fire::FireWindow,
        dice: &[u8],
    ) -> Result<u32, &'static str> {
        let hold = window
            .participants()
            .and_then(|(shooter, _)| self.scramble_card(shooter))
            .is_some();
        window.roll_with_scramble(state, dice, hold)
    }

    pub fn play_scramble_fire(
        &mut self,
        state: &mut TacticalState,
        window: &mut crate::fire::FireWindow,
        dice: &[u8],
    ) -> Result<u32, &'static str> {
        let shooter = window
            .scramble_shooter()
            .ok_or("No fire roll to scramble")?;
        let (seat, alias) = self
            .scramble_card(shooter)
            .ok_or("Scramble Frequency unavailable")?;
        let alias = alias.to_owned();
        let hits = window.reroll_scramble(state, dice)?;
        self.discard_played_action(seat, &alias)?;
        Ok(hits)
    }

    pub fn maneuvering_jets_card(&self, window: &crate::fire::FireWindow) -> Option<(Seat, &str)> {
        let seat = window.space_cannon_target()?;
        if !self.can_play_actions(seat) {
            return None;
        }
        let card = self
            .players
            .get(seat)?
            .actions
            .iter()
            .find(|c| c.name == "Maneuvering Jets")?;
        Some((seat, card.alias.as_str()))
    }

    pub fn play_maneuvering_jets(
        &mut self,
        state: &TacticalState,
        window: &mut crate::fire::FireWindow,
        alias: &str,
    ) -> Result<(), &'static str> {
        let seat = window
            .space_cannon_target()
            .ok_or("No Space Cannon hit to cancel")?;
        if !self.can_play_actions(seat) {
            return Err("Political Censure prevents playing action cards");
        }
        let index = self.players[seat]
            .actions
            .iter()
            .position(|c| c.alias == alias && c.name == "Maneuvering Jets")
            .ok_or("Maneuvering Jets not in hand")?;
        window.cancel_space_cannon_hit(state, seat)?;
        let card = self.players[seat].actions.remove(index);
        self.discard_card(seat, card);
        Ok(())
    }

    pub fn play_rout(
        &mut self,
        state: &TacticalState,
        board: &Board,
        battle: &mut crate::combat::Battle,
        side: usize,
        alias: &str,
    ) -> Result<bool, &'static str> {
        let seat = battle.owner(side).ok_or("No combat participant")?;
        if !self.can_play_actions(seat) {
            return Err("Political Censure prevents playing action cards");
        }
        let index = self.players[seat]
            .actions
            .iter()
            .position(|c| c.alias == alias && c.name == "Rout")
            .ok_or("Rout not in hand")?;
        let forced = battle.play_rout(state, board, side)?;
        let card = self.players[seat].actions.remove(index);
        self.discard_card(seat, card);
        Ok(forced)
    }

    pub fn play_skilled_retreat(
        &mut self,
        state: &TacticalState,
        board: &Board,
        battle: &mut crate::combat::Battle,
        side: usize,
        alias: &str,
        destination: Hex,
    ) -> Result<(), &'static str> {
        let seat = battle.owner(side).ok_or("No combat participant")?;
        if !self.can_play_actions(seat) {
            return Err("Political Censure prevents playing action cards");
        }
        let index = self.players[seat]
            .actions
            .iter()
            .position(|c| c.alias == alias && c.name == "Skilled Retreat")
            .ok_or("Skilled Retreat not in hand")?;
        battle.begin_skilled_retreat(state, board, side, destination)?;
        let card = self.players[seat].actions.remove(index);
        self.discard_card(seat, card);
        Ok(())
    }

    pub fn play_fire_team(
        &mut self,
        battle: &mut crate::combat::Battle,
        side: usize,
        alias: &str,
        selected: &BTreeSet<usize>,
    ) -> Result<(), &'static str> {
        let seat = battle.owner(side).ok_or("No combat participant")?;
        if !self.can_play_actions(seat) {
            return Err("Political Censure prevents playing action cards");
        }
        let index = self.players[seat]
            .actions
            .iter()
            .position(|c| c.alias == alias && c.name == "Fire Team")
            .ok_or("Fire Team not in hand")?;
        battle.validate_fire_team(side, selected)?;
        let rolls: Vec<_> = selected.iter().map(|_| self.roll_d10()).collect();
        battle.reroll_fire_team(side, selected, &rolls)?;
        let card = self.players[seat].actions.remove(index);
        self.discard_card(seat, card);
        Ok(())
    }

    /// Available targets and replacement units at the start of ground combat.
    pub fn indoctrination_options(
        &self,
        state: &TacticalState,
        battle: &crate::combat::Battle,
    ) -> Option<(usize, Vec<UnitId>, Vec<Kind>)> {
        if !battle.indoctrination_open() {
            return None;
        }
        let side = (0..2).find(|&s| {
            battle
                .owner(s)
                .is_some_and(|p| self.players[p].faction == "yin")
        })?;
        let seat = battle.owner(side)?;
        let targets: Vec<_> = battle
            .side(1 - side)?
            .keys()
            .copied()
            .filter(|id| {
                state
                    .units
                    .get(id)
                    .is_some_and(|u| u.kind == Kind::Infantry)
            })
            .collect();
        let influence: u32 = state
            .payment_planets(seat)
            .iter()
            .filter(|p| !state.production.exhausted.contains(&(seat, (*p).clone())))
            .map(|p| u32::from(state.payment_planet_value(seat, p, true).unwrap_or(0)))
            .sum::<u32>()
            + u32::from(*state.production.trade_goods.get(&seat).unwrap_or(&0))
            + if self.xander_owner(seat, 1).is_some() {
                u32::from(self.players[seat].commodities)
            } else {
                0
            };
        let kinds: Vec<_> = [(Kind::Infantry, 2), (Kind::Mech, 3)]
            .into_iter()
            .filter(|&(kind, cost)| {
                influence >= cost
                    && !(kind == Kind::Mech && state.articles_of_war)
                    && state.production.profiles.contains_key(&(seat, kind))
                    && !crate::production::limit(kind).is_some_and(|max| {
                        state
                            .units
                            .values()
                            .filter(|u| u.owner == seat && u.kind == kind)
                            .count()
                            >= max
                    })
            })
            .map(|(kind, _)| kind)
            .collect();
        (!targets.is_empty() && !kinds.is_empty()).then_some((side, targets, kinds))
    }

    pub fn resolve_indoctrination(
        &mut self,
        state: &mut TacticalState,
        battle: &mut crate::combat::Battle,
        choice: Option<(UnitId, Kind, Payment)>,
    ) -> Result<(), &'static str> {
        let (side, targets, kinds) = self
            .indoctrination_options(state, battle)
            .ok_or("Indoctrination unavailable")?;
        let Some((target, kind, payment)) = choice else {
            battle.close_indoctrination();
            return Ok(());
        };
        if !targets.contains(&target) || !kinds.contains(&kind) {
            return Err("Invalid Indoctrination choice");
        }
        let seat = battle.owner(side).ok_or("No combat participant")?;
        let mut next = state.clone();
        let mut game = self.clone();
        game.pay(
            &mut next,
            seat,
            &payment,
            if kind == Kind::Mech { 3 } else { 2 },
            true,
        )?;
        let location = next
            .units
            .get(&target)
            .ok_or("Unknown unit")?
            .location
            .clone();
        Self::place_unit(&mut next, seat, kind, location)?;
        let id = *next.units.keys().next_back().unwrap();
        let mut next_battle = battle.clone();
        next.units.remove(&target);
        next_battle.replace_indoctrinated(&next, side, target, &next.units[&id])?;
        *self = game;
        *state = next;
        *battle = next_battle;
        Ok(())
    }

    pub fn can_use_munitions(
        &self,
        state: &TacticalState,
        battle: &crate::combat::Battle,
        side: usize,
    ) -> bool {
        battle.owner(side).is_some_and(|seat| {
            let goods = state
                .production
                .trade_goods
                .get(&seat)
                .copied()
                .unwrap_or(0);
            let missing = 2u16.saturating_sub(goods);
            self.players[seat].faction == "letnev"
                && (missing == 0 || self.xander_owner(seat, missing).is_some())
                && battle.can_use_munitions(side)
        })
    }

    pub fn use_munitions(
        &mut self,
        state: &mut TacticalState,
        battle: &mut crate::combat::Battle,
        side: usize,
    ) -> Result<(), &'static str> {
        if !self.can_use_munitions(state, battle, side) {
            return Err("Munitions Reserves unavailable");
        }
        let seat = battle.owner(side).unwrap();
        let goods = state
            .production
            .trade_goods
            .get(&seat)
            .copied()
            .unwrap_or(0)
            .min(2);
        let commodities = 2 - goods;
        battle.enable_munitions(side)?;
        *state.production.trade_goods.entry(seat).or_default() -= goods;
        self.spend_xander(seat, commodities)?;
        Ok(())
    }

    pub fn combat_card(
        &mut self,
        state: &mut TacticalState,
        battle: &mut crate::combat::Battle,
        side: usize,
        alias: &str,
    ) -> Result<(), &'static str> {
        let seat = battle
            .owner(side)
            .or_else(|| {
                battle
                    .side(side)
                    .and_then(|s| s.keys().next())
                    .and_then(|id| state.units.get(id))
                    .map(|u| u.owner)
            })
            .ok_or("No combat participant")?;
        if !self.can_play_actions(seat) {
            return Err("Political Censure prevents playing action cards");
        }
        let index = self.players[seat]
            .actions
            .iter()
            .position(|c| c.alias == alias)
            .ok_or("Card not in hand")?;
        let name = self.players[seat].actions[index].name.clone();
        if name == "Salvage" {
            let opponent = battle.mark_salvage(side)?;
            let amount = self.players[opponent].commodities;
            state.production.gain_trade_goods(seat, u16::from(amount));
            self.players[opponent].commodities = 0;
        } else {
            battle.card_effect(side, &name)?;
        }
        let card = self.players[seat].actions.remove(index);
        self.discard_card(seat, card);
        self.collect_pillage(state);
        Ok(())
    }

    fn next_actor(&mut self) {
        if self.winner.is_some() {
            self.strategy = None;
            return;
        }
        let Some(s) = self.strategy.as_mut() else {
            return;
        };
        if s.remaining.is_empty() {
            let crisis = s.crisis.is_some();
            self.strategy = None;
            if crisis {
                self.resolutions
                    .push_back(crate::resolution::ResolutionChoice::CrisisComplete {
                        seat: self.speaker,
                    });
            }
        } else {
            s.actor = s.remaining.remove(0);
            s.primary = false;
        }
    }

    pub fn decline(&mut self) -> Result<(), &'static str> {
        if self.has_pending_discards()
            || self.pending_resolution().is_some()
            || self.pending_peace_accords.is_some()
            || self.pending_pillage().is_some()
            || self.pending_trade_agreement().is_some()
            || self.pending_research_agreement().is_some()
        {
            return Err("Resolve card discards first");
        }
        if self.strategy.as_ref().is_none_or(|s| s.primary) {
            return Err("No secondary offer");
        }
        self.next_actor();
        Ok(())
    }

    pub fn reinforcements(&self, state: &TacticalState, seat: Seat) -> u16 {
        let on_board = state.tokens.values().filter(|s| s.contains(&seat)).count() as u16;
        let tactical = u16::from(*state.reserves.get(&seat).unwrap_or(&0));
        let fleet = *state.production.fleet_supply.get(&seat).unwrap_or(&0);
        16u16.saturating_sub(on_board + tactical + fleet + u16::from(self.players[seat].strategic))
    }

    /// Place a command token after a successful retreat.
    pub fn place_retreat_token(
        &mut self,
        state: &mut TacticalState,
        seat: Seat,
        destination: Hex,
    ) -> Result<(), &'static str> {
        if self.players.get(seat).is_none() {
            return Err("Unknown player");
        }
        if state
            .tokens
            .get(&destination)
            .is_some_and(|s| s.contains(&seat))
        {
            return Ok(());
        }
        if self.reinforcements(state, seat) == 0 {
            if self.players[seat].strategic > 0 {
                self.players[seat].strategic -= 1;
            } else if state.reserves.get(&seat).copied().unwrap_or(0) > 0 {
                *state.reserves.get_mut(&seat).unwrap() -= 1;
            } else if state
                .production
                .fleet_supply
                .get(&seat)
                .copied()
                .unwrap_or(0)
                > 0
            {
                *state.production.fleet_supply.get_mut(&seat).unwrap() -= 1;
            } else {
                return Err("No command token available");
            }
        }
        state.tokens.entry(destination).or_default().insert(seat);
        Ok(())
    }

    pub(crate) fn allocate(
        &mut self,
        state: &mut TacticalState,
        seat: Seat,
        allocation: Allocation,
    ) -> Result<(), &'static str> {
        if self.agenda.has_law("regulations")
            && state
                .production
                .fleet_supply
                .get(&seat)
                .copied()
                .unwrap_or(0)
                + u16::from(allocation.fleet)
                > 4
        {
            return Err("Fleet Regulations limits the fleet pool to four tokens");
        }
        *state.reserves.entry(seat).or_default() += allocation.tactical;
        *state.production.fleet_supply.entry(seat).or_default() += u16::from(allocation.fleet);
        self.players[seat].strategic += allocation.strategic;
        Ok(())
    }

    pub(crate) fn pay(
        &mut self,
        state: &mut TacticalState,
        seat: Seat,
        payment: &Payment,
        cost: u16,
        influence: bool,
    ) -> Result<(), &'static str> {
        if payment.goods > *state.production.trade_goods.get(&seat).unwrap_or(&0) {
            return Err("Not enough trade goods");
        }
        if payment.xander > 0 && self.xander_owner(seat, payment.xander).is_none() {
            return Err("Xander cannot authorize these commodities");
        }
        let mut value =
            u32::from(payment.goods) * state.trade_good_value(seat) + u32::from(payment.xander);
        for planet in &payment.planets {
            if state.production.exhausted.contains(&(seat, planet.clone())) {
                return Err("Planet exhausted");
            }
            value += u32::from(
                state
                    .payment_planet_value(seat, planet, influence)
                    .ok_or("Planet not controlled")?,
            );
        }
        if value < u32::from(cost) {
            return Err("Insufficient payment");
        }
        *state.production.trade_goods.entry(seat).or_default() -= payment.goods;
        self.spend_xander(seat, payment.xander)?;
        for p in &payment.planets {
            state.production.exhausted.insert((seat, p.clone()));
        }
        Ok(())
    }

    /// Resolve one primary or secondary. All changes are committed atomically.
    pub fn resolve(
        &mut self,
        state: &mut TacticalState,
        choice: Choice,
        board: &Board,
    ) -> Result<(), &'static str> {
        if state.fleet_violation().is_some() {
            return Err("Return excess fleet ships first");
        }
        if self.has_pending_discards()
            || self.pending_resolution().is_some()
            || self.pending_peace_accords.is_some()
            || self.pending_trade_agreement().is_some()
            || self.pending_research_agreement().is_some()
            || self.pending_pillage().is_some()
        {
            return Err("Resolve card discards first");
        }
        let mut next_game = self.clone();
        let mut next_state = state.clone();
        next_game.refresh_commanders(&next_state);
        next_game.resolve_inner(&mut next_state, choice, board)?;
        next_game.refresh_commanders(&next_state);
        next_game.collect_pillage(&mut next_state);
        *self = next_game;
        *state = next_state;
        Ok(())
    }

    fn resolve_inner(
        &mut self,
        state: &mut TacticalState,
        choice: Choice,
        board: &Board,
    ) -> Result<(), &'static str> {
        let s = self.strategy.clone().ok_or("No strategy is resolving")?;
        let seat = s.actor;
        let free = s.crisis.is_some()
            || s.card == 1
            || (s.card == 5
                && (self.players[seat].faction == "hacan" || s.free_trade.contains(&seat)));
        // Construction and Warfare spend their token at placement/production.
        if !s.primary && !free && !matches!(s.card, 4 | 6) {
            if !self.can_spend_strategy_token(state, seat) {
                return Err("No strategy token");
            }
            self.spend_strategy_token(state, seat)?;
        }
        match (s.card, choice) {
            (
                1,
                Choice::Leadership {
                    extra,
                    payment,
                    allocation,
                },
            ) => {
                let base = if s.primary {
                    self.reinforcements(state, seat).min(3)
                } else {
                    0
                };
                if base + u16::from(extra) > self.reinforcements(state, seat)
                    || allocation.total() != base + u16::from(extra)
                {
                    return Err("Invalid token allocation");
                }
                self.pay(state, seat, &payment, u16::from(extra) * 3, true)?;
                self.allocate(state, seat, allocation)?;
            }
            (2, Choice::Diplomacy { system, ready }) => {
                if ready.len() > 2 || ready.iter().collect::<BTreeSet<_>>().len() != ready.len() {
                    return Err("Choose up to two different planets");
                }
                if s.primary && system.is_some() {
                    let h = system.ok_or("Choose a system")?;
                    if board.get(h).is_none_or(|t| t.id == "18")
                        || !state
                            .planet_owners
                            .iter()
                            .any(|((p, _), &o)| *p == h && o == seat)
                    {
                        return Err("Invalid diplomacy system");
                    }
                    for other in 0..self.players.len() {
                        if other != seat
                            && !state.tokens.get(&h).is_some_and(|t| t.contains(&other))
                            && self.reinforcements(state, other) > 0
                        {
                            state.tokens.entry(h).or_default().insert(other);
                        }
                    }
                } else if !s.primary && system.is_some() {
                    return Err("Secondary cannot select a system");
                }
                for planet in ready {
                    if !state
                        .planet_owners
                        .iter()
                        .any(|((_, p), &o)| o == seat && p == &planet)
                    {
                        return Err("Planet not controlled");
                    }
                    state.production.exhausted.remove(&(seat, planet));
                }
                if self.players[seat].faction == "xxcha"
                    && self.can_use_faction_ability(seat)
                    && !self.peace_accords_targets(state, board, seat).is_empty()
                {
                    self.pending_peace_accords = Some(seat);
                }
            }
            (3, Choice::Politics { speaker }) => {
                if s.primary {
                    let next = speaker.ok_or("Choose the next Speaker")?;
                    if next >= self.players.len() || next == self.speaker {
                        return Err("Invalid Speaker");
                    }
                    self.speaker = next;
                } else if speaker.is_some() {
                    return Err("Secondary cannot choose Speaker");
                }
                self.draw_actions(seat, 2);
            }
            (4, Choice::Construction { placements }) => {
                if placements.len() > if s.primary { 2 } else { 1 } {
                    return Err("Invalid number of structures");
                }
                if placements.len() == 2 && placements[1].0 != Kind::Pds {
                    return Err("Second structure must be a PDS");
                }
                if !s.primary && s.crisis.is_none() && !self.can_spend_strategy_token(state, seat) {
                    return Err("No strategy token");
                }
                let mut placed_dock = None;
                for (kind, h, planet) in placements {
                    if !matches!(kind, Kind::Pds | Kind::SpaceDock)
                        || state.planet_owners.get(&(h, planet.clone())) != Some(&seat)
                        || state
                            .planet_info
                            .get(&(h, planet.clone()))
                            .is_some_and(|p| p.blocked)
                    {
                        return Err("Invalid structure location");
                    }
                    let limit = if kind == Kind::Pds { 6 } else { 3 };
                    if state
                        .units
                        .values()
                        .filter(|u| u.owner == seat && u.kind == kind)
                        .count()
                        >= limit
                    {
                        return Err("Structure supply exceeded");
                    }
                    let p = state
                        .production
                        .profiles
                        .get(&(seat, kind))
                        .ok_or("Missing structure profile")?;
                    let location =
                        if kind == Kind::SpaceDock && self.players[seat].faction == "saar" {
                            Location::Space(h)
                        } else {
                            Location::Planet {
                                system: h,
                                planet: planet.clone(),
                            }
                        };
                    let existing = state
                        .units
                        .values()
                        .filter(|u| u.owner == seat && u.kind == kind && u.location == location)
                        .count();
                    if (kind == Kind::Pds && !state.unlimited_pds && existing >= 2)
                        || (kind == Kind::SpaceDock && existing >= 1)
                    {
                        return Err("Structure already present");
                    }
                    let id = state
                        .units
                        .keys()
                        .next_back()
                        .copied()
                        .unwrap_or(0)
                        .checked_add(1)
                        .ok_or("Unit IDs exhausted")?;
                    state.units.insert(
                        id,
                        Unit {
                            id,
                            owner: seat,
                            kind,
                            location,
                            move_value: p.move_value,
                            capacity: p.capacity,
                            capacity_used: p.capacity_used,
                            combat_hits_on: p.combat_hits_on,
                            combat_dice: p.combat_dice,
                            sustain: p.sustain,
                            damaged: false,
                        },
                    );
                    if kind == Kind::SpaceDock {
                        placed_dock = Some(h);
                    }
                    if !s.primary {
                        if s.crisis.is_some() {
                            self.place_crisis_token(state, seat, h)?;
                        } else {
                            self.spend_strategy_token(state, seat)?;
                            state.tokens.entry(h).or_default().insert(seat);
                        }
                    }
                }
                if let Some(system) = placed_dock {
                    self.queue_industry(state, seat, system);
                }
            }
            (5, Choice::Trade { free: selected }) => {
                if s.primary {
                    if selected
                        .iter()
                        .any(|&p| p >= self.players.len() || p == seat)
                    {
                        return Err("Invalid trade recipient");
                    }
                    self.strategy.as_mut().unwrap().free_trade = selected.into_iter().collect();
                    state.production.gain_trade_goods(seat, 3);
                } else if !selected.is_empty() {
                    return Err("Only primary selects trade recipients");
                }
                self.players[seat].commodities = self.players[seat].commodity_limit;
                self.queue_trade_agreement(seat);
                if self.agenda.owned_by("minister_commerce", seat) {
                    let neighbors = (0..self.players.len())
                        .filter(|&other| self.are_neighbors(state, board, seat, other))
                        .count();
                    state.production.gain_trade_goods(seat, neighbors as u16);
                }
            }
            (6, Choice::Warfare { remove, allocation }) if s.primary => {
                if remove.is_none()
                    && !state.tokens.values().any(|t| t.contains(&seat))
                    && allocation.total() == 0
                {
                    self.next_actor();
                    return Ok(());
                }
                let h = remove.ok_or("Choose a command token")?;
                if !state.tokens.get(&h).is_some_and(|t| t.contains(&seat))
                    || allocation.total() != 1
                {
                    return Err("Invalid command token");
                }
                state.tokens.get_mut(&h).unwrap().remove(&seat);
                self.allocate(state, seat, allocation)?;
            }
            (6, Choice::WarfareProduction { system, order }) if !s.primary => {
                if s.crisis.is_none() && !self.can_spend_strategy_token(state, seat) {
                    return Err("No strategy token");
                }
                if self.players[seat].faction == "arborec" {
                    let count: u16 = order.units.values().map(|&n| u16::from(n)).sum();
                    let mut dock_capacity = 0u16;
                    for unit in state
                        .units
                        .values()
                        .filter(|u| u.owner == seat && u.kind == Kind::SpaceDock)
                    {
                        if let Location::Planet {
                            system: h,
                            ref planet,
                        } = unit.location
                        {
                            if h == system {
                                if let Some(production) = state
                                    .production
                                    .profiles
                                    .get(&(seat, Kind::SpaceDock))
                                    .and_then(|p| p.production)
                                {
                                    let value = match production {
                                        crate::production::Production::Fixed(n) => n,
                                        crate::production::Production::PlanetPlus(n) => state
                                            .production
                                            .resources
                                            .get(&(h, planet.clone()))
                                            .copied()
                                            .unwrap_or(0)
                                            .saturating_add(n),
                                    };
                                    dock_capacity = dock_capacity.saturating_add(value);
                                }
                            }
                        }
                    }
                    if order.units.get(&Kind::Infantry).copied().unwrap_or(0) > 0
                        || count > dock_capacity
                    {
                        return Err("Warfare secondary uses only space dock production");
                    }
                }
                let home = board.tiles().any(|t| {
                    t.position == system
                        && t.faction.as_deref() == Some(&self.players[seat].faction)
                });
                if !home || !state.units.values().any(|u| {
                    u.owner == seat
                        && u.kind == Kind::SpaceDock
                        && matches!(u.location, Location::Planet { system: h, .. } if h == system)
                }) {
                    return Err("No home dock");
                }
                if state.active.is_some() {
                    return Err("Another activation is active");
                }
                state.active = Some((seat, system));
                let units = self.produce_order(state, seat, system, &order)?;
                self.resolve_prophecy_production(state, seat, &order)?;
                state.active = None;
                self.record_production(state, seat, system, &units, true);
                if s.crisis.is_none() {
                    self.spend_strategy_token(state, seat)?;
                }
            }
            (7, Choice::Technology { research }) => {
                let max = if s.primary || self.players[seat].faction == "jolnar" {
                    2
                } else {
                    1
                };
                if research.len() > max || self.players[seat].faction == "nekro" {
                    return Err("Invalid research count");
                }
                for (i, r) in research.into_iter().enumerate() {
                    let cost = if self.agenda.owned_by("minister_sciences", seat) {
                        0
                    } else if !s.primary && i == 0 && self.players[seat].faction != "jolnar" {
                        4
                    } else if i == 1 {
                        6
                    } else {
                        0
                    };
                    self.pay(state, seat, &r.payment, cost, false)?;
                    if let Some(choice) = r.tears {
                        self.request_prophets_tears(seat, Some(choice))?;
                    }
                    self.research_technology(state, seat, &r.technology, &r.specialties, r.aida)?;
                }
            }
            (7, Choice::Propagation { allocation }) if self.players[seat].faction == "nekro" => {
                let n = allocation.total();
                let limit = if s.primary { 6 } else { 3 };
                if n == 0 || n > limit || n % 3 != 0 || n > self.reinforcements(state, seat) {
                    return Err("Invalid Propagation allocation");
                }
                self.allocate(state, seat, allocation)?;
            }
            (8, Choice::Imperial { public, payment }) if s.primary => {
                if let Some(alias) = public {
                    self.score_public_inner(state, board, seat, &alias, &payment)?;
                } else if !payment.resources.planets.is_empty()
                    || !payment.influence.planets.is_empty()
                    || !payment.discard.is_empty()
                    || payment.resources.goods != 0
                    || payment.resources.xander != 0
                    || payment.influence.goods != 0
                    || payment.influence.xander != 0
                    || payment.goods != 0
                    || payment.xander != 0
                    || payment.tactical != 0
                    || payment.strategic != 0
                {
                    return Err("No objective selected");
                }
                if board.tiles().any(|t| {
                    t.id == "18"
                        && state
                            .planet_owners
                            .iter()
                            .any(|((h, _), &o)| *h == t.position && o == seat)
                }) {
                    self.players[seat].points += 1;
                    for owner in 0..self.players.len() {
                        if owner != seat
                            && state.technology.has(owner, "iihq")
                            && !state
                                .production
                                .exhausted
                                .contains(&(owner, "custodia_ability".into()))
                        {
                            self.resolutions.push_back(
                                crate::resolution::ResolutionChoice::CustodiaVigilia {
                                    seat: owner,
                                },
                            );
                        }
                    }
                    if self.players[seat].points >= 10 {
                        self.winner = Some(seat);
                    }
                } else {
                    self.draw_secret(seat);
                }
            }
            (
                8,
                Choice::Imperial {
                    public: None,
                    payment,
                },
            ) if !s.primary => {
                if !payment.resources.planets.is_empty()
                    || !payment.influence.planets.is_empty()
                    || !payment.discard.is_empty()
                    || payment.resources.goods != 0
                    || payment.resources.xander != 0
                    || payment.influence.goods != 0
                    || payment.influence.xander != 0
                    || payment.goods != 0
                    || payment.xander != 0
                    || payment.tactical != 0
                    || payment.strategic != 0
                {
                    return Err("No objective selected");
                }
                self.draw_secret(seat);
            }
            _ => return Err("Choice does not match the strategy card"),
        }
        self.next_actor();
        Ok(())
    }

    pub(crate) fn open_action_secrets(&mut self, events: &[(Seat, &str)]) {
        let mut by_seat = BTreeMap::<Seat, Vec<String>>::new();
        for &(seat, alias) in events {
            if self
                .action_secret_windows
                .iter()
                .any(|(s, aliases)| *s == seat && aliases.iter().any(|a| a == alias))
            {
                continue;
            }
            if self.players.get(seat).is_some_and(|p| {
                p.secrets.iter().any(|c| {
                    c.alias == alias
                        && (c.phase.eq_ignore_ascii_case("action")
                            || c.phase.eq_ignore_ascii_case("agenda"))
                })
            }) {
                let aliases = by_seat.entry(seat).or_default();
                if !aliases.iter().any(|a| a == alias) {
                    aliases.push(alias.into());
                }
            }
            let public_alias = format!("leak:{alias}");
            if self
                .players
                .get(seat)
                .is_some_and(|p| !p.scored_public.contains(&public_alias))
                && self
                    .public
                    .iter()
                    .any(|c| c.alias == public_alias && c.phase.eq_ignore_ascii_case("action"))
            {
                let aliases = by_seat.entry(seat).or_default();
                if !aliases.contains(&public_alias) {
                    aliases.push(public_alias);
                }
            }
        }
        self.action_secret_windows.extend(by_seat);
    }

    pub(crate) fn open_combat_destruction_secret(&mut self, seat: Seat, alias: &str) {
        if self.combat_secret_scored.contains(&seat)
            || !self.players[seat]
                .secrets
                .iter()
                .any(|c| c.alias == alias && c.phase.eq_ignore_ascii_case("action"))
        {
            return;
        }
        self.open_action_secrets(&[(seat, alias)]);
        self.combat_secret_pending.insert((seat, alias.into()));
    }

    pub fn record_combat_secrets(
        &mut self,
        state: &TacticalState,
        board: &Board,
        battle: &crate::combat::Battle,
    ) {
        use crate::combat::Outcome;
        if battle.outcome() == Outcome::Ongoing {
            return;
        }
        let Some(system) = battle.system() else {
            return;
        };
        let mut events = Vec::new();
        if battle.is_space() {
            for side in 0..2 {
                if let (Some(owner), Some(units)) = (battle.owner(side), battle.side(side)) {
                    let ships = units
                        .keys()
                        .filter(|id| {
                            state
                                .units
                                .get(id)
                                .is_some_and(|u| u.kind.is_ship() && u.kind != Kind::Fighter)
                        })
                        .count();
                    if ships >= 3 {
                        events.push((owner, "dyp"));
                    }
                }
            }
        }
        if let Outcome::Winner(side) = battle.outcome() {
            if let (Some(winner), Some(loser)) = (battle.owner(side), battle.owner(1 - side)) {
                if state.active.is_some_and(|(actor, _)| actor == winner)
                    && self.tactical_notes_at_start.contains(&(winner, loser))
                {
                    events.push((winner, "baf"));
                }
                if self
                    .players
                    .iter()
                    .all(|p| p.points <= self.players[loser].points)
                {
                    events.push((winner, "sar"));
                }
                let terrain = state.terrain.get(&system).cloned().unwrap_or_default();
                if terrain.asteroid || terrain.supernova || terrain.nebula || terrain.gravity_rift {
                    events.push((winner, "btv"));
                }
                if board.get(system).is_some_and(|t| {
                    t.faction
                        .as_ref()
                        .is_some_and(|f| f != &self.players[winner].faction)
                }) {
                    events.push((winner, "dts"));
                }
                if battle.is_space()
                    && battle.side(side).is_some_and(|units| {
                        units.keys().any(|id| {
                            state
                                .units
                                .get(id)
                                .is_some_and(|u| u.kind == Kind::Flagship)
                        })
                    })
                {
                    events.push((winner, "uf"));
                }
            }
        }
        events.retain(|(seat, _)| !self.combat_secret_scored.contains(seat));
        self.open_action_secrets(&events);
    }

    pub fn action_secret_window(&self) -> Option<(Seat, &[String])> {
        self.action_secret_windows
            .first()
            .map(|(seat, aliases)| (*seat, aliases.as_slice()))
    }

    pub fn decline_action_secret(&mut self) -> Result<(), &'static str> {
        if self.has_pending_discards() {
            return Err("Resolve card discards first");
        }
        if self.action_secret_windows.is_empty() {
            return Err("No action objective window");
        }
        let (seat, aliases) = self.action_secret_windows.remove(0);
        for alias in aliases {
            self.combat_secret_pending.remove(&(seat, alias));
        }
        Ok(())
    }

    pub fn score_action_secret(
        &mut self,
        state: &mut TacticalState,
        board: &Board,
        seat: Seat,
        alias: &str,
    ) -> Result<(), &'static str> {
        if self.has_pending_discards() {
            return Err("Resolve card discards first");
        }
        let (owner, aliases) = self
            .action_secret_window()
            .ok_or("No action objective window")?;
        if owner != seat || !aliases.iter().any(|a| a == alias) {
            return Err("Objective is not eligible");
        }
        let combat_secret = self
            .combat_secret_pending
            .contains(&(seat, alias.to_owned()));
        if alias.starts_with("leak:") {
            if !self.can_score_public_home(state, board, seat)
                || self.players[seat].scored_public.contains(alias)
            {
                return Err("Public objective cannot be scored");
            }
            let points = self
                .public
                .iter()
                .find(|c| c.alias == alias && c.phase.eq_ignore_ascii_case("action"))
                .ok_or("Public objective unavailable")?
                .points;
            self.players[seat].scored_public.insert(alias.into());
            self.players[seat].points = self.players[seat].points.saturating_add(points);
        } else {
            let player = &mut self.players[seat];
            let index = player
                .secrets
                .iter()
                .position(|c| {
                    c.alias == alias
                        && (c.phase.eq_ignore_ascii_case("action")
                            || c.phase.eq_ignore_ascii_case("agenda"))
                })
                .ok_or("Secret objective unavailable")?;
            let card = player.secrets.remove(index);
            player.points = player.points.saturating_add(card.points);
            player.scored_secrets.push(card);
        }
        if matches!(alias, "dp" | "dtd") && self.action_secret_windows[0].1.len() > 1 {
            self.action_secret_windows[0].1.retain(|a| a != alias);
        } else {
            self.action_secret_windows.remove(0);
        }
        if combat_secret {
            self.combat_secret_scored.insert(seat);
            let pending = std::mem::take(&mut self.combat_secret_pending);
            self.action_secret_windows.retain_mut(|(s, aliases)| {
                aliases.retain(|a| !pending.contains(&(*s, a.clone())));
                !aliases.is_empty()
            });
        }
        if self.players[seat].points >= 10 {
            self.winner = Some(seat);
            self.action_secret_windows.clear();
        }
        self.refresh_heroes(state);
        Ok(())
    }

    pub fn end_turn(&mut self, state: &mut TacticalState) -> Result<(), &'static str> {
        if state.fleet_violation().is_some()
            || self.pending_peace_accords.is_some()
            || self.pending_resolution().is_some()
            || self.pending_pillage().is_some()
            || self.pending_turn_note().is_some()
            || !self.exploration.trait_choices.is_empty()
            || self.pending_trade_agreement().is_some()
            || self.pending_research_agreement().is_some()
            || self.has_pending_discards()
            || self.strategy.is_some()
            || !self.action_secret_windows.is_empty()
            || state.active.is_some()
            || self.winner.is_some()
            || !self.exploration.pending.is_empty()
            || self.custodians.is_some()
            || self.keleres_landing.is_some()
        {
            return Err("Finish the current action first");
        }
        let seat = self.turns.active();
        if self.turns.actions_taken() > 0
            && self.can_play_actions(seat)
            && self.players[seat]
                .actions
                .iter()
                .any(|c| c.name == "Master Plan")
        {
            self.resolutions
                .push_back(crate::resolution::ResolutionChoice::MasterPlan { seat });
            return Ok(());
        }
        self.end_turn_after_master_plan(state)
    }

    pub(crate) fn end_turn_after_master_plan(
        &mut self,
        state: &mut TacticalState,
    ) -> Result<(), &'static str> {
        let seat = self.turns.active();
        if self.turns.actions_taken() > 0
            && self.agenda.owned_by("minister_war", seat)
            && state.tokens.values().any(|tokens| tokens.contains(&seat))
        {
            self.resolutions
                .push_back(crate::resolution::ResolutionChoice::MinisterWar { seat });
            return Ok(());
        }
        self.finish_end_turn(state)
    }

    pub(crate) fn finish_end_turn(
        &mut self,
        state: &mut TacticalState,
    ) -> Result<(), &'static str> {
        let seat = self.turns.active();
        self.turns.end_turn()?;
        self.after_end_turn(state, seat)
    }

    pub(crate) fn after_end_turn(
        &mut self,
        state: &mut TacticalState,
        seat: Seat,
    ) -> Result<(), &'static str> {
        self.agency_supply_used.clear();
        if state.technology.has(seat, "bs")
            && !state.technology.exhausted.contains(&(seat, "bs".into()))
        {
            let (planets, technologies) = self.bio_stims_targets(state, seat);
            if !planets.is_empty() || !technologies.is_empty() {
                self.resolutions
                    .push_back(crate::resolution::ResolutionChoice::BioStims { seat });
            }
        }
        self.restore_laws(state);
        if self.turns.phase() == &Phase::Action {
            self.queue_start_turn_notes();
        }
        if self.turns.phase() == &Phase::Status {
            self.open_action_secrets(&[(seat, "pe")]);
            self.mitosis = (0..self.players.len())
                .filter(|&s| {
                    self.players[s].faction == "arborec"
                        && state.planet_owners.iter().any(|(key, &owner)| {
                            owner == s && !state.planet_info.get(key).is_some_and(|p| p.blocked)
                        })
                })
                .collect();
        }
        self.traded_with.clear();
        self.queue_naaz_agent(state, seat);
        Ok(())
    }

    pub fn custodians_cost(&self, seat: Seat) -> u16 {
        if self.players[seat].faction == "winnu" {
            0
        } else {
            6
        }
    }

    pub fn resolve_custodians(
        &mut self,
        state: &mut TacticalState,
        payment: Option<&Payment>,
    ) -> Result<(), &'static str> {
        let (seat, system, planet) = self.custodians.clone().ok_or("No custodians token")?;
        if let Some(payment) = payment {
            let mut next = state.clone();
            let cost = self.custodians_cost(seat);
            if cost == 0
                && (payment.goods != 0 || payment.xander != 0 || !payment.planets.is_empty())
            {
                return Err("Blood Ties requires no payment");
            }
            self.pay(&mut next, seat, payment, cost, true)?;
            if self.custodians_units.is_empty() {
                // Pending choices in older saves were recorded after control changed.
                next.planet_owners.insert((system, planet), seat);
                if self.agenda.owned_by("minister_exploration", seat) {
                    next.production.gain_trade_goods(seat, 1);
                }
            } else {
                let units = self.custodians_units.clone();
                if self.commit_landing_or_queue(&mut next, seat, system, &planet, &units, true)? {
                    self.custodians_landing = Some((seat, system, planet));
                }
            }
            self.refresh_commanders(state);
            *state = next;
            self.collect_pillage(state);
            self.custodians_removed = true;
            self.players[seat].points = self.players[seat].points.saturating_add(1);
            if self.players[seat].points >= 10 {
                self.winner = Some(seat);
            }
        }
        self.custodians = None;
        self.custodians_units.clear();
        Ok(())
    }

    pub fn resolve_exploration(
        &mut self,
        state: &mut TacticalState,
        choice: Option<&str>,
    ) -> Result<(), &'static str> {
        if self.has_pending_discards()
            || self.pending_pillage().is_some()
            || self.pending_trade_agreement().is_some()
            || self.pending_research_agreement().is_some()
            || !self.exploration.trait_choices.is_empty()
        {
            return Err("Resolve card discards first");
        }
        let mut game = self.clone();
        let mut next = state.clone();
        let offer = game
            .exploration
            .pending
            .pop_front()
            .ok_or("No exploration pending")?;
        let seat = offer.seat;
        if choice == Some("produce") {
            return Err("Use the freelancers production choice");
        }
        let (draw_action, command) =
            exploration::apply(&offer, choice, &mut next, &mut game.players[seat])?;
        if choice == Some("replenish_commodities") {
            game.queue_trade_agreement(seat);
        }
        if draw_action > 0 {
            game.draw_actions(seat, usize::from(draw_action));
        }
        if matches!(offer.card.id.as_str(), "dv1" | "dv2") {
            game.draw_secret(seat);
        }
        if offer.card.id == "dw" {
            game.draw_relic(seat);
        }
        if command {
            let count = if matches!(offer.card.id.as_str(), "kel1" | "kel2") {
                2
            } else {
                1
            };
            let gain = game.reinforcements(&next, seat).min(count);
            *next.reserves.entry(seat).or_default() += gain as u8;
        }
        game.finish_exploration(&mut next, offer);
        game.refresh_commanders(&next);
        game.collect_pillage(&mut next);
        *self = game;
        *state = next;
        Ok(())
    }

    pub fn resolve_freelancers(
        &mut self,
        state: &mut TacticalState,
        kind: Kind,
        planet: Option<String>,
        payment: &Payment,
        influence: bool,
    ) -> Result<(), &'static str> {
        if self.has_pending_discards() {
            return Err("Resolve card discards first");
        }
        let mut game = self.clone();
        let mut next = state.clone();
        let offer = game
            .exploration
            .pending
            .front()
            .ok_or("No exploration pending")?
            .clone();
        if !offer.card.id.starts_with("frln") || matches!(kind, Kind::Pds | Kind::SpaceDock) {
            return Err("Invalid freelancers production");
        }
        let seat = offer.seat;
        let system = offer.system;
        if kind == Kind::WarSun && !next.production.war_sun.contains(&seat) {
            return Err("War Sun technology required");
        }
        if crate::production::limit(kind).is_some_and(|max| {
            next.units
                .values()
                .filter(|u| u.owner == seat && u.kind == kind)
                .count()
                >= max
        }) {
            return Err("Plastic supply exceeded");
        }
        if kind.is_ship()
            && next.units.values().any(|u| {
                u.owner != seat && u.kind.is_ship() && u.location == Location::Space(offer.system)
            })
        {
            return Err("Enemy ships block production");
        }
        if kind.is_ship() && kind != Kind::Fighter {
            let fleet = next
                .units
                .values()
                .filter(|u| {
                    u.owner == seat
                        && u.kind.is_ship()
                        && u.kind != Kind::Fighter
                        && u.location == Location::Space(offer.system)
                })
                .count();
            if fleet >= usize::from(next.fleet_limit(seat)) {
                return Err("Fleet supply exceeded");
            }
        }
        let location = if matches!(kind, Kind::Infantry | Kind::Mech) {
            let planet = planet.ok_or("Choose a ground destination")?;
            if next.planet_owners.get(&(offer.system, planet.clone())) != Some(&seat)
                || next
                    .planet_info
                    .get(&(offer.system, planet.clone()))
                    .is_some_and(|p| p.blocked)
            {
                return Err("Invalid ground destination");
            }
            Location::Planet {
                system: offer.system,
                planet,
            }
        } else {
            Location::Space(offer.system)
        };
        let profile = next
            .production
            .profiles
            .get(&(seat, kind))
            .ok_or("Missing unit profile")?
            .clone();
        game.pay(
            &mut next,
            seat,
            payment,
            (profile.cost_halves + 1) / 2,
            influence,
        )?;
        let id = next
            .units
            .keys()
            .next_back()
            .copied()
            .unwrap_or(0)
            .checked_add(1)
            .ok_or("Unit IDs exhausted")?;
        next.units.insert(
            id,
            Unit {
                id,
                owner: seat,
                kind,
                location,
                move_value: profile.move_value,
                capacity: profile.capacity,
                capacity_used: profile.capacity_used,
                combat_hits_on: profile.combat_hits_on,
                combat_dice: profile.combat_dice,
                sustain: profile.sustain,
                damaged: false,
            },
        );
        game.exploration.pending.pop_front();
        game.finish_exploration(&mut next, offer);
        game.queue_production_technologies(&next, seat, system, false);
        game.refresh_commanders(&next);
        *self = game;
        *state = next;
        Ok(())
    }

    fn finish_exploration(&mut self, state: &mut TacticalState, offer: exploration::Offer) {
        if state.technology.has(offer.seat, "pfa") {
            if let Some(planet) = &offer.planet {
                if state.planet_owners.get(&(offer.system, planet.clone())) == Some(&offer.seat) {
                    state
                        .production
                        .exhausted
                        .remove(&(offer.seat, planet.clone()));
                }
            }
        }
        self.exploration.finish(offer);
    }

    pub(crate) fn draw_relic(&mut self, seat: Seat) {
        if let Some(card) = self.relic_deck.pop() {
            let alias = card.alias.clone();
            if card.alias == "shard" {
                self.players[seat].points = self.players[seat].points.saturating_add(1);
            }
            if card.alias == "dynamiscore" {
                self.players[seat].commodity_limit =
                    self.players[seat].commodity_limit.saturating_add(2);
            }
            self.players[seat].relics.push(card);
            if alias == "obsidian" {
                self.draw_secret(seat);
            }
            if self.players[seat].points >= 10 {
                self.winner = Some(seat);
            }
        }
    }

    pub fn relic_available(&self) -> bool {
        !self.relic_deck.is_empty()
    }

    /// Purge three matching fragments, with unknown fragments acting as wilds.
    pub fn purge_fragments(
        &mut self,
        state: &TacticalState,
        indices: &[usize],
    ) -> Result<(), &'static str> {
        if !self.can_act(state)
            || indices.len() != 3
            || indices.iter().collect::<BTreeSet<_>>().len() != 3
        {
            return Err("Choose three fragments during your action");
        }
        let seat = self.turns.active();
        let fragments = self
            .exploration
            .fragments
            .get(&seat)
            .ok_or("No fragments")?;
        let mut types = BTreeSet::new();
        for &index in indices {
            let card = fragments.get(index).ok_or("Unknown fragment")?;
            if !card.id.starts_with("urf") {
                types.insert(card.trait_name.as_str());
            }
        }
        if types.len() > 1 || self.relic_deck.is_empty() {
            return Err("Fragments do not match or relic deck is empty");
        }
        self.turns
            .complete_action(state.technology.has(seat, "fl"))?;
        let mut indices = indices.to_vec();
        indices.sort_unstable_by(|a, b| b.cmp(a));
        let fragments = self.exploration.fragments.get_mut(&seat).unwrap();
        for index in indices {
            fragments.remove(index);
        }
        self.draw_relic(seat);
        self.queue_keleres_component(seat, false, state);
        Ok(())
    }

    fn can_score_public_home(&self, state: &TacticalState, board: &Board, seat: Seat) -> bool {
        if self.players[seat].faction == "nekro" {
            return true;
        }
        let mut homes: Vec<_> = board.tiles().filter(|t| t.faction.is_some()).collect();
        homes.sort_by_key(|t| t.position);
        let Some(home) = homes.get(seat) else {
            return false;
        };
        let home_hex = if home.faction.as_deref() == Some("ghost") {
            board
                .tiles()
                .find(|t| t.id == "51")
                .map(|t| t.position)
                .unwrap_or(home.position)
        } else {
            home.position
        };
        state.planets.get(&home_hex).is_some_and(|planets| {
            !planets.is_empty()
                && planets
                    .iter()
                    .all(|p| state.planet_owners.get(&(home_hex, p.clone())) == Some(&seat))
        })
    }

    pub fn public_objective_cost(
        &self,
        alias: &str,
        state: &TacticalState,
        board: &Board,
        seat: Seat,
    ) -> Option<(Cost, usize)> {
        let card = self.public.iter().find(|c| c.alias == alias)?;
        if let Some(secret) = alias.strip_prefix("leak:") {
            if !card.phase.eq_ignore_ascii_case("status") {
                return None;
            }
            Some((
                Cost::default(),
                secrets::requirement(secret, state, board, seat, self.players.len())?,
            ))
        } else {
            Some((objectives::requirement(alias, state, board, seat)?, 0))
        }
    }

    fn score_public_inner(
        &mut self,
        state: &mut TacticalState,
        board: &Board,
        seat: Seat,
        alias: &str,
        payment: &ScorePayment,
    ) -> Result<(), &'static str> {
        let card = self
            .public
            .iter()
            .find(|c| c.alias == alias)
            .ok_or("Objective not revealed")?;
        let points = card.points;
        if self.players[seat].scored_public.contains(alias) {
            return Err("Objective already scored");
        }
        if !self.can_score_public_home(state, board, seat) {
            return Err("Control all home planets to score a public objective");
        }
        let (cost, discard_count) = self
            .public_objective_cost(alias, state, board, seat)
            .ok_or("Objective requirement or timing not met")?;
        if payment.discard.len() != discard_count
            || payment.discard.iter().collect::<BTreeSet<_>>().len() != discard_count
            || payment
                .discard
                .iter()
                .any(|id| !self.players[seat].actions.iter().any(|c| &c.alias == id))
        {
            return Err("Invalid action card discard");
        }
        self.pay_score(state, seat, cost, payment)?;
        if discard_count > 0 {
            let mut retained = Vec::new();
            let mut discarded = Vec::new();
            for action in std::mem::take(&mut self.players[seat].actions) {
                if payment.discard.contains(&action.alias) {
                    discarded.push(action);
                } else {
                    retained.push(action);
                }
            }
            self.players[seat].actions = retained;
            for action in discarded {
                self.discard_card(seat, action);
            }
        }
        self.players[seat].scored_public.insert(alias.into());
        self.players[seat].points = self.players[seat].points.saturating_add(points);
        if self.players[seat].points >= 10 {
            self.winner = Some(seat);
        }
        Ok(())
    }

    fn pay_score(
        &mut self,
        state: &mut TacticalState,
        seat: Seat,
        cost: Cost,
        payment: &ScorePayment,
    ) -> Result<(), &'static str> {
        if !payment
            .resources
            .planets
            .is_disjoint(&payment.influence.planets)
        {
            return Err("A planet cannot pay twice");
        }
        if (cost.resources == 0
            && (!payment.resources.planets.is_empty()
                || payment.resources.goods != 0
                || payment.resources.xander != 0))
            || (cost.influence == 0
                && (!payment.influence.planets.is_empty()
                    || payment.influence.goods != 0
                    || payment.influence.xander != 0))
            || u32::from(payment.goods) + u32::from(payment.xander) != u32::from(cost.goods)
            || u16::from(payment.tactical) + u16::from(payment.strategic)
                != u16::from(cost.commands)
        {
            return Err("Invalid objective payment");
        }
        if payment.tactical > *state.reserves.get(&seat).unwrap_or(&0)
            || payment.strategic > self.players[seat].strategic
        {
            return Err("Not enough command tokens");
        }
        self.pay(state, seat, &payment.resources, cost.resources, false)?;
        self.pay(state, seat, &payment.influence, cost.influence, true)?;
        if payment.goods > *state.production.trade_goods.get(&seat).unwrap_or(&0) {
            return Err("Not enough trade goods");
        }
        *state.production.trade_goods.entry(seat).or_default() -= payment.goods;
        self.spend_xander(seat, payment.xander)?;
        *state.reserves.entry(seat).or_default() -= payment.tactical;
        for _ in 0..payment.strategic {
            self.spend_strategy_token(state, seat)?;
        }
        Ok(())
    }

    /// Score at most one public objective during the status phase.
    pub fn score_public(
        &mut self,
        state: &mut TacticalState,
        board: &Board,
        seat: Seat,
        alias: &str,
        payment: &ScorePayment,
    ) -> Result<(), &'static str> {
        if self.pending_mitosis().is_some()
            || self.has_pending_discards()
            || !self.action_secret_windows.is_empty()
            || self.turns.phase() != &Phase::Status
            || self.status_pending.is_some()
            || self.winner.is_some()
            || self.scored_status.contains(&seat)
        {
            return Err("Status scoring unavailable");
        }
        let mut game = self.clone();
        let mut next = state.clone();
        game.refresh_commanders(&next);
        game.score_public_inner(&mut next, board, seat, alias, payment)?;
        game.scored_status.insert(seat);
        game.refresh_commanders(&next);
        *self = game;
        *state = next;
        Ok(())
    }

    /// Return the number of action cards to discard for a status secret.
    pub fn secret_status_cost(
        &self,
        state: &TacticalState,
        board: &Board,
        seat: Seat,
        alias: &str,
    ) -> Option<usize> {
        match alias {
            "dhw" => self
                .exploration
                .fragments
                .get(&seat)
                .is_some_and(|f| f.len() >= 2)
                .then_some(0),
            "sb" => self
                .notes
                .iter()
                .any(|n| n.holder == seat && n.owner != seat && n.in_play)
                .then_some(0),
            _ => secrets::requirement(alias, state, board, seat, self.players.len()),
        }
    }

    pub fn score_secret(
        &mut self,
        state: &TacticalState,
        board: &Board,
        seat: Seat,
        alias: &str,
        discard: &[String],
    ) -> Result<(), &'static str> {
        let fragments: Vec<_> = if alias == "dhw" {
            vec![0, 1]
        } else {
            Vec::new()
        };
        self.score_secret_with_fragments(state, board, seat, alias, discard, &fragments)
    }

    pub fn score_secret_with_fragments(
        &mut self,
        state: &TacticalState,
        board: &Board,
        seat: Seat,
        alias: &str,
        discard: &[String],
        fragments: &[usize],
    ) -> Result<(), &'static str> {
        if self.pending_mitosis().is_some()
            || self.has_pending_discards()
            || !self.action_secret_windows.is_empty()
            || self.turns.phase() != &Phase::Status
            || self.status_pending.is_some()
            || self.winner.is_some()
            || self.scored_secret_status.contains(&seat)
        {
            return Err("Secret scoring unavailable");
        }
        let player = self.players.get(seat).ok_or("Unknown player")?;
        let index = player
            .secrets
            .iter()
            .position(|c| c.alias == alias && c.phase == "Status")
            .ok_or("Secret objective unavailable")?;
        let cost = self
            .secret_status_cost(state, board, seat, alias)
            .ok_or("Secret objective requirement not met")?;
        let fragment_count = if alias == "dhw" { 2 } else { 0 };
        if fragments.len() != fragment_count
            || fragments.iter().collect::<BTreeSet<_>>().len() != fragment_count
            || fragments.iter().any(|&i| {
                !self
                    .exploration
                    .fragments
                    .get(&seat)
                    .is_some_and(|f| i < f.len())
            })
        {
            return Err("Choose the required relic fragments");
        }
        if discard.len() != cost
            || discard.iter().collect::<BTreeSet<_>>().len() != cost
            || discard
                .iter()
                .any(|id| !player.actions.iter().any(|c| &c.alias == id))
        {
            return Err("Invalid action card discard");
        }
        let player = &mut self.players[seat];
        let card = player.secrets.remove(index);
        player.points = player.points.saturating_add(card.points);
        player.scored_secrets.push(card);
        let mut retained = Vec::new();
        let mut discarded = Vec::new();
        for action in std::mem::take(&mut player.actions) {
            if discard.contains(&action.alias) {
                discarded.push(action);
            } else {
                retained.push(action);
            }
        }
        player.actions = retained;
        self.scored_secret_status.insert(seat);
        if player.points >= 10 {
            self.winner = Some(seat);
        }
        for action in discarded {
            self.discard_card(seat, action);
        }
        if !fragments.is_empty() {
            let mut indices = fragments.to_vec();
            indices.sort_unstable_by(|a, b| b.cmp(a));
            let held = self.exploration.fragments.get_mut(&seat).unwrap();
            for index in indices {
                held.remove(index);
            }
        }
        Ok(())
    }

    /// Start command allocation after status scoring has finished.
    pub fn finish_status(&mut self, state: &mut TacticalState) -> Result<(), &'static str> {
        if self.pending_resolution().is_some()
            || self.pending_mitosis().is_some()
            || self.has_pending_discards()
            || !self.action_secret_windows.is_empty()
            || self.turns.phase() != &Phase::Status
            || self.status_pending.is_some()
            || self.winner.is_some()
        {
            return Err("Status is not available");
        }
        state.tokens.clear();
        self.emphidia_status_offered = false;
        self.refresh_commanders(state);
        self.refresh_heroes(state);
        self.exhausted_agents.clear();
        self.exhausted_relics.clear();
        self.scepter_requested.clear();
        self.prophets_tears_use.clear();
        self.purged_heroes
            .extend(state.nomad_hero_active.iter().copied());
        state.nomad_hero_active.clear();
        self.purged_heroes
            .extend(state.letnev_hero_active.iter().copied());
        state.letnev_hero_active.clear();
        state.production.exhausted.clear();
        state.technology.exhausted.clear();
        for unit in state.units.values_mut() {
            unit.damaged = false;
        }
        for seat in 0..self.players.len() {
            let count = if state.technology.has(seat, "nm") {
                2
            } else {
                1
            };
            self.draw_actions(seat, count);
            if self.agenda.owned_by("minister_policy", seat) {
                self.draw_actions(seat, 1);
            }
        }
        let mut pending = BTreeMap::new();
        for seat in 0..self.players.len() {
            let gain = (if state.technology.has(seat, "hm") {
                3
            } else {
                2
            }) + u16::from(self.players[seat].faction == "sol");
            pending.insert(seat, self.reinforcements(state, seat).min(gain) as u8);
        }
        self.pending_cybernetic = self
            .notes
            .iter()
            .enumerate()
            .filter_map(|(index, note)| {
                (note.kind == crate::promissory::Kind::CyberneticEnhancements
                    && note.holder != note.owner
                    && !note.in_play
                    && self.reinforcements(state, note.holder) > u16::from(pending[&note.holder]))
                .then_some(index)
            })
            .collect();
        self.status_pending = Some(pending);
        for seat in 0..self.players.len() {
            if self.can_play_actions(seat)
                && self.players[seat]
                    .actions
                    .iter()
                    .any(|c| c.alias == "stability")
            {
                self.resolutions
                    .push_back(crate::resolution::ResolutionChoice::PoliticalStability { seat });
            }
        }
        Ok(())
    }

    pub fn pending_allocation(&self) -> Option<(Seat, u8)> {
        self.status_pending
            .as_ref()?
            .iter()
            .find(|(_, n)| **n > 0)
            .map(|(&s, &n)| (s, n))
    }

    pub fn status_started(&self) -> bool {
        self.status_pending.is_some()
    }

    pub fn allocate_status(
        &mut self,
        state: &mut TacticalState,
        seat: Seat,
        allocation: Allocation,
    ) -> Result<(), &'static str> {
        if self.pending_resolution().is_some()
            || state.fleet_violation().is_some()
            || self.has_pending_discards()
            || self.pending_cybernetic_enhancements().is_some()
        {
            return Err("Resolve card discards first");
        }
        let pending = self.status_pending.as_ref().ok_or("No status allocation")?;
        if pending.get(&seat).copied().map(u16::from) != Some(allocation.total())
            || allocation.total() == 0
        {
            return Err("Invalid allocation");
        }
        self.allocate(state, seat, allocation)?;
        self.status_pending.as_mut().unwrap().insert(seat, 0);
        Ok(())
    }

    pub fn next_round(
        &mut self,
        board: &Board,
        state: &mut TacticalState,
    ) -> Result<(), &'static str> {
        if self.pending_resolution().is_some()
            || self.has_pending_discards()
            || self.pending_cybernetic_enhancements().is_some()
            || self.status_pending.is_none()
            || self.pending_allocation().is_some()
        {
            return Err("Allocate command tokens first");
        }
        if !self.emphidia_status_offered {
            self.emphidia_status_offered = true;
            if let Some(seat) = (0..self.players.len())
                .find(|&s| self.has_relic(s, "emphidia") && self.controls_emphidia_tomb(state, s))
            {
                self.resolutions
                    .push_back(crate::resolution::ResolutionChoice::RelicEmphidiaPoint { seat });
                return Ok(());
            }
        }
        if self.winner.is_some() {
            return Ok(());
        }
        if self.custodians_removed
            && (!self.agenda.deck.is_empty() || !self.agenda.discard.is_empty())
        {
            self.turns.begin_agenda()?;
            self.status_pending = None;
            let maws: Vec<_> = (0..self.players.len())
                .map(|i| (self.speaker + i) % self.players.len())
                .filter(|&s| {
                    self.has_relic(s, "mawofworlds")
                        && state
                            .technology
                            .catalog
                            .cards
                            .keys()
                            .any(|a| state.technology.can_gain(s, a))
                })
                .collect();
            if let Some((&seat, remaining)) = maws.split_first() {
                self.resolutions
                    .push_back(crate::resolution::ResolutionChoice::RelicMaw {
                        seat,
                        remaining: remaining.to_vec(),
                    });
            } else {
                self.open_agenda(board, state, 1)?;
            }
            return Ok(());
        }
        self.begin_draft(state)
    }

    pub(crate) fn open_agenda(
        &mut self,
        board: &Board,
        state: &TacticalState,
        number: u8,
    ) -> Result<(), &'static str> {
        let limit = self.agenda.deck.len() + self.agenda.discard.len();
        let mut skipped = Vec::new();
        let mut cover = None;
        for _ in 0..limit {
            if self.agenda.deck.is_empty() {
                self.agenda.deck.append(&mut self.agenda.discard);
                Self::shuffle(&mut self.rng, &mut self.agenda.deck);
            }
            let Some(card) = self.agenda.deck.last() else {
                break;
            };
            if card.alias == "covert" && cover.is_none() {
                cover = self.agenda.deck.pop();
                continue;
            }
            if (self.agenda.laws.is_empty()
                && matches!(
                    card.alias.as_str(),
                    "constitution" | "abolishment" | "miscount"
                ))
                || (card.alias == "redistribution"
                    && !state
                        .planet_owners
                        .keys()
                        .any(|(h, p)| p != "mr" && !board.is_home_system(*h)))
                || (card.alias == "classified"
                    && self.players.iter().all(|p| p.scored_secrets.is_empty()))
            {
                skipped.push(self.agenda.deck.pop().unwrap());
            } else {
                self.agenda.discard.append(&mut skipped);
                self.agenda
                    .open(board, self.speaker, self.players.len(), number)?;
                self.agenda.session.as_mut().unwrap().cover = cover;
                if let Some(seat) = self.players.iter().position(|p| p.faction == "nekro") {
                    if !self.nekro_can_vote(seat) {
                        self.agenda
                            .session
                            .as_mut()
                            .unwrap()
                            .order
                            .retain(|&s| s != seat);
                    }
                }
                if let Some(seat) = self.players.iter().position(|p| p.faction == "argent") {
                    if let Some(session) = self.agenda.session.as_mut() {
                        if let Some(index) = session.order.iter().position(|&s| s == seat) {
                            session.order.remove(index);
                            session.order.insert(0, seat);
                        }
                    }
                }
                self.queue_political_secrets();
                if self.agenda.laws.len() >= 3 {
                    let events: Vec<_> = (0..self.players.len()).map(|seat| (seat, "dp")).collect();
                    self.open_action_secrets(&events);
                }
                return Ok(());
            }
        }
        self.agenda.discard.append(&mut skipped);
        if let Some(cover) = cover {
            self.agenda.discard.push(cover);
        }
        Err("No eligible agenda available")
    }

    pub(crate) fn discard_actions(&mut self, seat: Seat) {
        for card in std::mem::take(&mut self.players[seat].actions) {
            self.discard_card(seat, card);
        }
    }

    pub(crate) fn begin_draft(&mut self, state: &mut TacticalState) -> Result<(), &'static str> {
        self.turns.begin_next_draft(self.speaker)?;
        for seat in 0..self.players.len() {
            if self.players[seat].faction.starts_with("keleres") {
                self.players[seat].commodities = self.players[seat].commodity_limit;
                state.production.gain_trade_goods(seat, 1);
                self.queue_trade_agreement(seat);
            }
        }
        self.status_pending = None;
        self.scored_status.clear();
        self.scored_secret_status.clear();
        // Start-of-strategy effects resolve in speaker order before any picks.
        for offset in 0..self.players.len() {
            let seat = (self.speaker + offset) % self.players.len();
            if self.can_play_actions(seat)
                && self.players[seat]
                    .actions
                    .iter()
                    .any(|c| c.alias == "summit")
            {
                self.resolutions
                    .push_back(crate::resolution::ResolutionChoice::Summit { seat });
            }
            if self.can_play_actions(seat)
                && self.players[seat]
                    .actions
                    .iter()
                    .any(|c| c.alias == "investments")
            {
                self.resolutions
                    .push_back(crate::resolution::ResolutionChoice::Investments { seat });
            }
        }
        if !self.public_deck.is_empty() {
            self.public.push(self.public_deck.remove(0));
        }
        self.collect_pillage(state);
        if self.turns.phase() == &Phase::Action {
            self.finish_strategy_phase();
        }
        Ok(())
    }
}
