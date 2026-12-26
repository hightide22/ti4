//! Keyboard and mouse forms for the game controller. The map remains visible
//! behind the form while tactical actions use the normal map controls.
use macroquad::prelude::*;
use ti4_core::{
    board::Board,
    game::{Allocation, Choice, Component, Game, Payment, ResearchOrder, ScorePayment, TradeOffer},
    hex::Hex,
    tactical::{Kind, Seat, TacticalState},
    turns::Phase,
};

#[derive(Clone)]
enum Mode {
    Idle,
    PublicSecrets,
    StartingTechnology,
    StartingSecret,
    DiscardSecret,
    DiscardAction,
    Mitosis,
    Fleet,
    Draft,
    DraftRecipient(u8),
    Winner,
    Explore,
    ExploreTrait,
    Custodians,
    KeleresLanding,
    ActivationPayment(Hex),
    HacanAgent(Seat),
    ArborecAgent(Seat),
    NekroAgent(Seat),
    XxchaAgent(Seat),
    TradeAgreement,
    ResearchAgreement,
    CyberneticEnhancements,
    TurnNote,
    PeaceAccords,
    Directive,
    GalacticThreat,
    KeleresRider,
    Odlynn,
    ActionRider(Option<String>),
    Committee,
    Quash,
    Foresight,
    Pillage,
    PoliticalSecret,
    Antivirus,
    Terraform(usize),
    Freelancers,
    Fragments,
    Psychoarchaeology,
    Components,
    Component(String),
    TradePartners,
    AgendaTradeActors,
    AgendaTradePartners(Seat),
    Trade,
    Strategies,
    Strategy,
    Status(Seat),
    Agenda,
    Score(Seat, String),
    SecretScore(Seat, String),
    Allocate(Seat, u8),
}

#[derive(Default)]
struct Form {
    private_agenda: bool,
    investments: [u8; 8],
    odlynn_votes: u8,
    relocations: Vec<ti4_core::relocation::ShipMove>,
    relocation_ship: Option<u64>,
    winnu_card: Option<u8>,
    system: Option<Hex>,
    ready: Vec<String>,
    speaker: Option<Seat>,
    placements: Vec<(Kind, Hex, String)>,
    free: Vec<Seat>,
    allocation: Allocation,
    extra: u8,
    payment: Payment,
    landing_payments: Vec<Payment>,
    score: ScorePayment,
    public: Option<String>,
    tech: Option<String>,
    specialties: Vec<String>,
    aida: bool,
    tears: Option<ti4_core::relics::ProphetsTearsUse>,
    research: Vec<ResearchOrder>,
    production: ti4_core::production::Order,
    discard: Vec<String>,
    unit: Option<Kind>,
    influence: bool,
    fragments: Vec<usize>,
    units: Vec<u64>,
    trade: TradeOffer,
    agent_target: Option<Seat>,
    swap_from: Option<String>,
    technology_swaps: Vec<(String, String)>,
}

#[derive(Clone)]
enum Op {
    PrototypeTarget(Hex, String, Kind),
    RelicStructure,
    Tears(ti4_core::relics::ProphetsTearsUse),
    Scepter(Seat, bool),
    TogglePrivateAgenda,
    StageLandingPayment,
    UndoLandingPayment,
    RelocationTarget(Hex),
    RelocationShip(u64),
    RelocationPassenger(u64),
    AddRelocation,
    RemoveRelocation(usize),
    ResetRelocationTarget,
    GroundBuild(Kind, i8),
    DirectiveProduce,
    DirectiveUnitKind(Kind),
    GroundSpace,
    Sabotage(Option<String>),
    LawPayment(Option<bool>),
    DirectiveNote(usize),
    WinnuCard(u8),
    ReadOnly,
    StartingTechnology(Option<String>),
    StartingSecret(String),
    DiscardSecret(String),
    DiscardAction(usize),
    Mitosis(Hex, String, Kind),
    FleetShip(u64),
    Pick(u8),
    DraftRecipient(u8, Seat),
    Start(u8),
    StatusScore(String),
    SecretScore(String),
    Explore(String),
    ExploreTrait(String),
    Unit(Kind),
    Influence,
    Fragment(usize),
    Psychoarchaeology(Hex, String),
    Component(String),
    TradePartner(Seat),
    AgendaTradeActor(Seat),
    AgendaTradePartner(Seat, Seat),
    TradeAmount(u8, i8),
    TradeCard(bool, usize),
    TradeNote(bool, usize),
    TradeFragment(bool, usize),
    TradeAgreement(bool),
    ResearchAgreement(bool),
    CyberneticEnhancements(bool),
    TurnNote(bool, Option<(Hex, String)>, Option<usize>),
    PeaceAccords(Option<(Hex, String)>),
    DirectiveToken(ti4_core::resolution::TokenPool),
    DirectivePlanet(Hex, String),
    DirectiveSelfAssembly(Hex, String, Option<u64>),
    DirectiveUnit(u64),
    DirectiveGain(Option<ti4_core::resolution::TechnologyGain>),
    DirectiveGrant(String),
    DirectiveResearch,
    DirectivePrototype,
    DirectivePlace(bool),
    VoteCard(Option<(String, u16)>),
    Investment(u8, i8),
    InvestmentSubmit(bool),
    DirectivePlayer(Seat),
    DirectiveSystem(Hex),
    DirectiveCommands,
    DirectiveSwap(u8, Seat, u8),
    DirectiveDecline,
    ChooseRider(String),
    PlayRider(String, String),
    PassRider,
    Predict(Option<String>),
    PredictKeleres(Option<String>),
    PredictOdlynn(Option<String>),
    OdlynnVotes(i8),
    Committee(Option<Seat>),
    Quash(bool),
    Pressure(Option<Seat>),
    Foresight(Option<Hex>),
    Pillage(Option<bool>),
    PlayPromiseOfProtection(usize),
    PoliticalSecret(bool),
    Antivirus(bool),
    PlayTradeConvoys(usize),
    OpenTerraform(usize),
    TerraformTarget(Hex, String),
    AgendaOption(String),
    AgentTarget(Seat),
    UseXxchaAgent(Seat, Hex, String, Option<u64>),
    UseNekroAgent(Seat, Seat),
    UseArborecAgent(Seat, u64),
    ReplaceShip(Kind),
    DirectiveDiscardAction(usize),
    UnitId(u64),
    GroundAt(Hex, String),
    Forge(Kind),
    Discard(String),
    ScoreDiscard(String),
    NoDeployment,
    FabricationPool(usize),
    System(Hex),
    Ready(String),
    Speaker(Seat),
    Place(Kind, Hex, String),
    Free(Seat),
    Allocate(usize, i8),
    Extra(i8),
    PayPlanet(String, u8),
    Goods(u8, i8),
    Xander(u8, i8),
    Commands(bool, i8),
    Tech(String),
    Specialty(String),
    Aida,
    AddTech,
    Public(String),
    Build(Kind, i8),
    HacanHero,
    SwapFrom(String),
    SwapTo(String),
    RemoveSwap(usize),
    CancelSwap,
    NekroPlanet(Hex, String),
    NekroTech(String),
    ShowAction(usize),
    Ground(String),
    Submit,
    Skip,
}

struct Row {
    label: String,
    op: Op,
}
fn row(label: impl Into<String>, op: Op) -> Row {
    Row {
        label: label.into(),
        op,
    }
}
fn mark(on: bool) -> &'static str {
    if on {
        "[x]"
    } else {
        "[ ]"
    }
}
fn toggle<T: PartialEq>(items: &mut Vec<T>, item: T) {
    if let Some(i) = items.iter().position(|x| *x == item) {
        items.remove(i);
    } else {
        items.push(item);
    }
}
fn adjust(n: u8, d: i8) -> u8 {
    if d > 0 {
        n.saturating_add(1)
    } else {
        n.saturating_sub(1)
    }
}
fn adjust16(n: u16, d: i8) -> u16 {
    if d > 0 {
        n.saturating_add(1)
    } else {
        n.saturating_sub(1)
    }
}

pub struct PlayUi {
    mode: Mode,
    form: Form,
    cursor: usize,
    scroll: usize,
    error: String,
    pub human: Option<Seat>,
    pub activation_request: Option<(Hex, Payment)>,
}

impl Default for PlayUi {
    fn default() -> Self {
        Self {
            mode: Mode::Idle,
            form: Form::default(),
            cursor: 0,
            scroll: 0,
            error: String::new(),
            human: None,
            activation_request: None,
        }
    }
}

impl PlayUi {
    pub fn show_public_secrets(&mut self) {
        self.mode(Mode::PublicSecrets);
    }

    pub fn show_secret_score(&mut self, seat: Seat, alias: String) {
        self.mode(Mode::SecretScore(seat, alias));
    }
    pub fn show_draft_recipient(&mut self, card: u8) {
        self.mode(Mode::DraftRecipient(card));
    }

    pub fn show_components(&mut self) {
        self.mode(Mode::Components);
    }

    pub fn show_psychoarchaeology(&mut self) {
        self.mode(Mode::Psychoarchaeology);
    }

    pub fn show_component(&mut self, alias: String) {
        self.mode(Mode::Component(alias));
    }

    pub fn show_fleet(&mut self) {
        self.mode(Mode::Fleet);
    }

    pub fn show_activation_payment(&mut self, target: Hex) {
        self.mode(Mode::ActivationPayment(target));
    }

    pub fn show_hacan_agent(&mut self, seat: Seat) {
        self.mode(Mode::HacanAgent(seat));
    }

    pub fn show_nekro_agent(&mut self, seat: Seat) {
        self.mode(Mode::NekroAgent(seat));
    }

    pub fn show_arborec_agent(&mut self, seat: Seat) {
        self.mode(Mode::ArborecAgent(seat));
    }

    pub fn show_xxcha_agent(&mut self, seat: Seat) {
        self.mode(Mode::XxchaAgent(seat));
    }

    pub fn show_trade(&mut self, partner: Seat) {
        self.mode(Mode::Trade);
        self.form.trade.partner = partner;
    }

    pub fn show_agenda_trade(&mut self) {
        self.mode(Mode::AgendaTradeActors);
    }

    pub fn show_action_rider_target(&mut self, alias: String) {
        self.mode(Mode::ActionRider(Some(alias)));
    }

    pub fn show_terraform(&mut self, index: usize) {
        self.mode(Mode::Terraform(index));
    }

    pub fn is_idle(&self) -> bool {
        matches!(self.mode, Mode::Idle)
    }

    fn mode(&mut self, mode: Mode) {
        self.mode = mode;
        self.form = Form::default();
        self.cursor = 0;
        self.scroll = 0;
        self.error.clear();
    }

    fn agenda_viewer(&self, game: &Game) -> Option<Seat> {
        if self.human.is_none()
            && self.form.private_agenda
            && game.agenda.current(game.speaker) == Some(game.speaker)
        {
            Some(game.speaker)
        } else {
            self.human
        }
    }

    fn payment_rows(
        &self,
        rows: &mut Vec<Row>,
        game: &Game,
        state: &TacticalState,
        seat: Seat,
        kind: u8,
    ) {
        let pay = match kind {
            0 | 5 => &self.form.payment,
            1 => &self.form.score.resources,
            _ => &self.form.score.influence,
        };
        let influence = kind == 2 || kind == 5;
        let label = match kind {
            0 => "Payment",
            1 => "Resources",
            _ => "Influence",
        };
        for planet in state.payment_planets(seat) {
            if state.production.exhausted.contains(&(seat, planet.clone())) {
                continue;
            }
            rows.push(row(
                format!(
                    "{} {} {} ({})",
                    mark(pay.planets.contains(&planet)),
                    label,
                    if planet == TacticalState::CUSTODIA {
                        "Custodia Vigilia"
                    } else {
                        &planet
                    },
                    state
                        .payment_planet_value(seat, &planet, influence)
                        .unwrap_or(0)
                ),
                Op::PayPlanet(planet, kind),
            ));
        }
        rows.push(row(
            format!("{label} trade goods + ({})", pay.goods),
            Op::Goods(kind, 1),
        ));
        rows.push(row(
            format!("{label} trade goods - ({})", pay.goods),
            Op::Goods(kind, -1),
        ));
        if game.xander_owner(seat, 1).is_some() {
            rows.push(row(
                format!("{label} Xander commodities + ({})", pay.xander),
                Op::Xander(kind, 1),
            ));
            rows.push(row(
                format!("{label} Xander commodities - ({})", pay.xander),
                Op::Xander(kind, -1),
            ));
        }
    }

    fn allocation_rows(&self, rows: &mut Vec<Row>) {
        let a = self.form.allocation;
        for (i, (name, n)) in [
            ("Tactical", a.tactical),
            ("Fleet", a.fleet),
            ("Strategy", a.strategic),
        ]
        .iter()
        .enumerate()
        {
            rows.push(row(format!("{name} + ({n})"), Op::Allocate(i, 1)));
            rows.push(row(format!("{name} - ({n})"), Op::Allocate(i, -1)));
        }
    }

    fn production_payment_extras(
        &self,
        rows: &mut Vec<Row>,
        game: &Game,
        state: &TacticalState,
        seat: Seat,
    ) {
        if state.technology.has(seat, "iihq")
            && !state
                .production
                .exhausted
                .contains(&(seat, TacticalState::CUSTODIA.into()))
        {
            rows.push(row(
                format!(
                    "{} Pay Custodia Vigilia",
                    mark(
                        self.form
                            .production
                            .pay_planets
                            .contains(TacticalState::CUSTODIA)
                    )
                ),
                Op::PayPlanet(TacticalState::CUSTODIA.into(), 4),
            ));
        }
        if game.xander_owner(seat, 1).is_some() {
            rows.push(row(
                format!("Xander commodities + ({})", self.form.production.xander),
                Op::Xander(4, 1),
            ));
            rows.push(row(
                format!("Xander commodities - ({})", self.form.production.xander),
                Op::Xander(4, -1),
            ));
        }
    }

    fn score_rows(&self, rows: &mut Vec<Row>, game: &Game, state: &TacticalState, seat: Seat) {
        self.payment_rows(rows, game, state, seat, 1);
        self.payment_rows(rows, game, state, seat, 2);
        for (label, kind, n) in [("Trade goods", 3, self.form.score.goods)] {
            rows.push(row(format!("{label} + ({n})"), Op::Goods(kind, 1)));
            rows.push(row(format!("{label} - ({n})"), Op::Goods(kind, -1)));
        }
        if game.xander_owner(seat, 1).is_some() {
            rows.push(row(
                format!(
                    "Objective Xander commodities + ({})",
                    self.form.score.xander
                ),
                Op::Xander(3, 1),
            ));
            rows.push(row(
                format!(
                    "Objective Xander commodities - ({})",
                    self.form.score.xander
                ),
                Op::Xander(3, -1),
            ));
        }
        for (tactical, n) in [
            (true, self.form.score.tactical),
            (false, self.form.score.strategic),
        ] {
            rows.push(row(
                format!(
                    "{} command + ({n})",
                    if tactical { "Tactical" } else { "Strategy" }
                ),
                Op::Commands(tactical, 1),
            ));
            rows.push(row(
                format!(
                    "{} command - ({n})",
                    if tactical { "Tactical" } else { "Strategy" }
                ),
                Op::Commands(tactical, -1),
            ));
        }
    }

    fn tears_rows(&self, rows: &mut Vec<Row>, game: &Game, seat: Seat) {
        use ti4_core::relics::ProphetsTearsUse::*;
        if !game.relic_ready(seat, "prophetstears") {
            return;
        }
        for (choice, label) in [
            (IgnorePrerequisite, "Ignore one prerequisite"),
            (DrawAction, "Draw one action card"),
        ] {
            rows.push(row(
                format!(
                    "{} Prophet's Tears | {label}",
                    mark(self.form.tears == Some(choice))
                ),
                Op::Tears(choice),
            ));
        }
    }

    fn score_discard_rows(&self, rows: &mut Vec<Row>, game: &Game, seat: Seat, alias: &str) {
        if alias == "leak:fsn" {
            for card in &game.players[seat].actions {
                rows.push(row(
                    format!(
                        "{} Discard {}",
                        mark(self.form.score.discard.contains(&card.alias)),
                        card.name
                    ),
                    Op::ScoreDiscard(card.alias.clone()),
                ));
            }
        }
    }

    fn rows(&self, game: &Game, state: &TacticalState, board: &Board) -> (String, Vec<Row>) {
        let mut rows = Vec::new();
        let title = match &self.mode {
            Mode::Idle => String::new(),
            Mode::PublicSecrets => {
                for (seat, player) in game.players.iter().enumerate() {
                    if game.agenda.owned_by("warrant", seat) {
                        for card in &player.secrets {
                            rows.push(row(
                                format!("{} | {}", player.faction, card.name),
                                Op::ReadOnly,
                            ));
                        }
                        for card in &player.scored_secrets {
                            rows.push(row(
                                format!("{} | {} (scored)", player.faction, card.name),
                                Op::ReadOnly,
                            ));
                        }
                    }
                }
                if rows.is_empty() {
                    rows.push(row("No revealed secret objectives", Op::ReadOnly));
                }
                "Public secret objectives".into()
            }
            Mode::StartingTechnology => {
                if let Some((seat, options)) = game.starting_technology_choice(state) {
                    if options.is_empty() {
                        rows.push(row(
                            "Continue without another technology",
                            Op::StartingTechnology(None),
                        ));
                    }
                    for alias in options {
                        let label = state
                            .technology
                            .catalog
                            .cards
                            .get(&alias)
                            .map(|t| t.name.as_str())
                            .filter(|name| !name.is_empty())
                            .unwrap_or(&alias)
                            .to_owned();
                        rows.push(row(label, Op::StartingTechnology(Some(alias))));
                    }
                    format!("Seat {} | Choose a starting technology", seat + 1)
                } else {
                    "Starting technologies".into()
                }
            }
            Mode::StartingSecret => {
                if let Some((seat, cards)) = game.starting_secret_choice() {
                    for card in cards {
                        rows.push(row(
                            card.name.clone(),
                            Op::StartingSecret(card.alias.clone()),
                        ));
                    }
                    format!("Seat {} | Choose a starting secret objective", seat + 1)
                } else {
                    "Starting objectives".into()
                }
            }
            Mode::DiscardSecret => {
                if let Some(seat) = game.pending_secret_discard() {
                    for card in &game.players[seat].secrets {
                        rows.push(row(
                            card.name.clone(),
                            Op::DiscardSecret(card.alias.clone()),
                        ));
                    }
                    format!(
                        "Seat {} | Return one secret objective to the deck",
                        seat + 1
                    )
                } else {
                    "Secret objectives".into()
                }
            }
            Mode::DiscardAction => {
                if let Some(seat) = game.pending_action_discard() {
                    for (index, card) in game.players[seat].actions.iter().enumerate() {
                        rows.push(row(card.name.clone(), Op::DiscardAction(index)));
                    }
                    format!("Seat {} | Discard an action card", seat + 1)
                } else {
                    "Action cards".into()
                }
            }
            Mode::Mitosis => {
                if let Some(seat) = game.pending_mitosis() {
                    let mech_count = state
                        .units
                        .values()
                        .filter(|u| u.owner == seat && u.kind == Kind::Mech)
                        .count();
                    for ((system, planet), &owner) in &state.planet_owners {
                        if owner != seat
                            || state
                                .planet_info
                                .get(&(*system, planet.clone()))
                                .is_some_and(|p| p.blocked)
                        {
                            continue;
                        }
                        for kind in [Kind::Infantry, Kind::Mech] {
                            if kind == Kind::Mech
                                && (state.articles_of_war
                                    || mech_count >= 4
                                    || !state.production.profiles.contains_key(&(seat, kind)))
                            {
                                continue;
                            }
                            rows.push(row(
                                format!("Place {kind:?} on {planet}"),
                                Op::Mitosis(*system, planet.clone(), kind),
                            ));
                        }
                    }
                    format!("Seat {} | Mitosis", seat + 1)
                } else {
                    "Mitosis".into()
                }
            }
            Mode::Fleet => {
                if let Some((seat, system, ships)) = state.fleet_violation() {
                    for id in ships {
                        if let Some(unit) = state.units.get(&id) {
                            rows.push(row(
                                format!("Return {:?} #{id} to reinforcements", unit.kind),
                                Op::FleetShip(id),
                            ));
                        }
                    }
                    format!(
                        "Seat {} | Fleet limit in {},{}",
                        seat + 1,
                        system.q,
                        system.r
                    )
                } else {
                    "Fleet limit satisfied".into()
                }
            }
            Mode::Draft => {
                for card in 1..=8 {
                    if game.strategy_available(card) {
                        let goods = game.strategy_trade_goods(card);
                        let label = if goods > 0 {
                            format!("{} | {goods} trade goods", strategy_name(card))
                        } else {
                            strategy_name(card).to_owned()
                        };
                        rows.push(row(label, Op::Pick(card)));
                    }
                }
                format!("Seat {} | Choose strategy", game.turns.active() + 1)
            }
            Mode::DraftRecipient(card) => {
                for seat in game.draft_recipients() {
                    rows.push(row(
                        game.players[seat].faction.clone(),
                        Op::DraftRecipient(*card, seat),
                    ));
                }
                format!("{} | Choose recipient", strategy_name(*card))
            }
            Mode::Winner => "Game complete".into(),
            Mode::Explore => {
                if let Some(offer) = game.exploration.pending.front() {
                    for choice in
                        ti4_core::exploration::choices(offer, state, &game.players[offer.seat])
                    {
                        rows.push(row(choice.replace('_', " "), Op::Explore(choice)));
                    }
                    format!("Seat {} | Explore: {}", offer.seat + 1, offer.card.name)
                } else {
                    "Exploration".into()
                }
            }
            Mode::ExploreTrait => {
                if let Some(choice) = game.exploration.trait_choices.front() {
                    for trait_name in &choice.traits {
                        rows.push(row(
                            trait_name.clone(),
                            Op::ExploreTrait(trait_name.clone()),
                        ));
                    }
                    format!("Seat {} | Explore {}", choice.seat + 1, choice.planet)
                } else {
                    "Choose exploration deck".into()
                }
            }
            Mode::ActivationPayment(_) => {
                self.payment_rows(&mut rows, game, state, game.turns.active(), 5);
                rows.push(row("Confirm activation", Op::Submit));
                rows.push(row("Cancel activation", Op::Skip));
                "Council Keleres | Spend 2 influence to activate".into()
            }
            Mode::Custodians => {
                if let Some((seat, _, _)) = game.custodians {
                    if game.custodians_cost(seat) == 0 {
                        rows.push(row(
                            "Blood Ties: press Enter to claim Mecatol Rex",
                            Op::Submit,
                        ));
                        format!("Seat {} | Custodians: Blood Ties", seat + 1)
                    } else {
                        self.payment_rows(&mut rows, game, state, seat, 5);
                        format!("Seat {} | Custodians: spend 6 influence", seat + 1)
                    }
                } else {
                    "Custodians".into()
                }
            }
            Mode::KeleresLanding => {
                if let Some(landing) = &game.keleres_landing {
                    let count = self.form.landing_payments.len();
                    if count < landing.cost {
                        self.payment_rows(&mut rows, game, state, landing.seat, 5);
                        rows.push(row(
                            "Record this influence payment",
                            Op::StageLandingPayment,
                        ));
                    } else {
                        rows.push(row("Confirm landing", Op::Submit));
                    }
                    if count > 0 {
                        rows.push(row("Undo last payment", Op::UndoLandingPayment));
                    }
                    rows.push(row("Cancel landing", Op::Skip));
                    format!(
                        "Seat {} | Omniopiares: {count}/{} payments for {}",
                        landing.seat + 1,
                        landing.cost,
                        landing.planet
                    )
                } else {
                    "Keleres landing".into()
                }
            }
            Mode::XxchaAgent(owner) => {
                for planet in game.xxcha_agent_planets(state) {
                    let owner_name = state
                        .planet_owners
                        .get(&planet)
                        .map(|s| game.players[*s].faction.as_str())
                        .unwrap_or("Unknown");
                    rows.push(row(
                        format!("Ready {} ({owner_name})", planet.1),
                        Op::UseXxchaAgent(*owner, planet.0, planet.1.clone(), None),
                    ));
                    let mut shown = std::collections::BTreeSet::new();
                    for id in game.xxcha_agent_infantry(state, board, *owner, &planet) {
                        let infantry_owner = state.units[&id].owner;
                        if !shown.insert(infantry_owner) {
                            continue;
                        }
                        let faction = game.players[infantry_owner].faction.as_str();
                        rows.push(row(
                            format!("Ready {} and remove {faction} infantry", planet.1),
                            Op::UseXxchaAgent(*owner, planet.0, planet.1.clone(), Some(id)),
                        ));
                    }
                }
                "Ggrocuto Rinn | Ready a planet".into()
            }
            Mode::HacanAgent(owner) => {
                rows.push(row(
                    format!(
                        "{} Gain 2 commodities",
                        mark(self.form.agent_target == Some(*owner))
                    ),
                    Op::AgentTarget(*owner),
                ));
                for (seat, player) in game
                    .players
                    .iter()
                    .enumerate()
                    .filter(|(seat, _)| *seat != *owner)
                {
                    rows.push(row(
                        format!(
                            "{} Replenish seat {} ({})",
                            mark(self.form.agent_target == Some(seat)),
                            seat + 1,
                            player.faction
                        ),
                        Op::AgentTarget(seat),
                    ));
                }
                "Carth of Golden Sands | Exhaust agent".into()
            }
            Mode::ArborecAgent(owner) => {
                for id in game.arborec_agent_ships(state) {
                    let ship = &state.units[&id];
                    rows.push(row(
                        format!("Choose seat {} {:?} #{id}", ship.owner + 1, ship.kind),
                        Op::UseArborecAgent(*owner, id),
                    ));
                }
                "Letani Ospha | Choose a ship".into()
            }
            Mode::NekroAgent(owner) => {
                for (seat, player) in game.players.iter().enumerate() {
                    rows.push(row(
                        format!("Offer exchange to seat {} ({})", seat + 1, player.faction),
                        Op::UseNekroAgent(*owner, seat),
                    ));
                }
                "Ilyxum | Choose a player".into()
            }
            Mode::TradeAgreement => {
                if let Some((_, holder, owner)) = game.pending_trade_agreement() {
                    rows.push(row("Play Trade Agreement", Op::TradeAgreement(true)));
                    rows.push(row("Keep the note", Op::TradeAgreement(false)));
                    format!(
                        "Seat {} | {} replenished commodities",
                        holder + 1,
                        game.players[owner].faction
                    )
                } else {
                    "Trade Agreement".into()
                }
            }
            Mode::ResearchAgreement => {
                if let Some((holder, _, technology)) = game.pending_research_agreement() {
                    rows.push(row("Play Research Agreement", Op::ResearchAgreement(true)));
                    rows.push(row("Keep the note", Op::ResearchAgreement(false)));
                    format!("Seat {} | Gain {}", holder + 1, technology)
                } else {
                    "Research Agreement".into()
                }
            }
            Mode::CyberneticEnhancements => {
                if let Some((holder, _)) = game.pending_cybernetic_enhancements() {
                    rows.push(row(
                        "Gain one additional command token",
                        Op::CyberneticEnhancements(true),
                    ));
                    rows.push(row("Keep the note", Op::CyberneticEnhancements(false)));
                    format!("Seat {} | Cybernetic Enhancements", holder + 1)
                } else {
                    "Cybernetic Enhancements".into()
                }
            }
            Mode::Pillage => {
                if let Some((mentak, victim)) = game.pending_pillage() {
                    rows.push(row("Take 1 trade good", Op::Pillage(Some(false))));
                    if game.players[victim].commodities > 0 {
                        rows.push(row("Take 1 commodity", Op::Pillage(Some(true))));
                    }
                    rows.push(row("Decline Pillage", Op::Pillage(None)));
                    format!("Seat {} | Pillage seat {}", mentak + 1, victim + 1)
                } else {
                    "Pillage".into()
                }
            }
            Mode::Antivirus => {
                if let Some((holder, owner)) = game.pending_antivirus() {
                    rows.push(row("Play Antivirus", Op::Antivirus(true)));
                    rows.push(row("Keep note", Op::Antivirus(false)));
                    format!("Seat {} | Antivirus against seat {}", holder + 1, owner + 1)
                } else {
                    "Antivirus".into()
                }
            }
            Mode::Directive => {
                use ti4_core::resolution::{ResolutionChoice, TokenPool};
                if let Some(choice) = game.pending_resolution() {
                    let seat = choice.seat();
                    match choice {
                        ResolutionChoice::RelicPrototypeTarget { .. } => {
                            for (s, player) in game.players.iter().enumerate() {
                                rows.push(row(
                                    format!("Choose {}", player.faction),
                                    Op::DirectivePlayer(s),
                                ));
                            }
                            format!("Seat {} | JR-XS455-O", seat + 1)
                        }
                        ResolutionChoice::RelicPrototypePlace { .. } => {
                            for (h, p, kind) in game.prototype_targets(state, seat) {
                                let selected = self.form.system == Some(h)
                                    && self.form.production.planet.as_ref() == Some(&p)
                                    && self.form.unit == Some(kind);
                                rows.push(row(
                                    format!("{} {kind:?} on {p}", mark(selected)),
                                    Op::PrototypeTarget(h, p, kind),
                                ));
                            }
                            self.payment_rows(&mut rows, game, state, seat, 0);
                            rows.push(row(
                                "Pay 3 resources and place structure",
                                Op::RelicStructure,
                            ));
                            rows.push(row("Gain 1 trade good", Op::DirectivePlace(false)));
                            format!("Seat {} | JR-XS455-O", seat + 1)
                        }
                        ResolutionChoice::RelicExplore { .. } => {
                            for (h, p) in game.emphidia_planets(state, seat) {
                                rows.push(row(format!("Explore {p}"), Op::DirectivePlanet(h, p)));
                            }
                            rows.push(row("Keep Crown ready", Op::DirectiveDecline));
                            format!("Seat {} | Crown of Emphidia", seat + 1)
                        }
                        ResolutionChoice::RelicEmphidiaPoint { .. } => {
                            rows.push(row(
                                "Purge Crown for 1 victory point",
                                Op::DirectivePlace(true),
                            ));
                            rows.push(row("Keep Crown", Op::DirectiveDecline));
                            format!("Seat {} | Crown of Emphidia", seat + 1)
                        }
                        ResolutionChoice::RelicMaw { .. } => {
                            for card in state
                                .technology
                                .catalog
                                .cards
                                .values()
                                .filter(|c| state.technology.can_gain(seat, &c.alias))
                            {
                                rows.push(row(
                                    format!("Gain {}", card.name),
                                    Op::DirectiveGrant(card.alias.clone()),
                                ));
                            }
                            rows.push(row("Keep Maw of Worlds", Op::DirectiveDecline));
                            format!("Seat {} | Maw of Worlds", seat + 1)
                        }
                        ResolutionChoice::RelicPlanet { alias, .. } => {
                            for (system, planet) in game.relic_planets(state, board, seat, alias) {
                                rows.push(row(
                                    format!("Choose {planet}"),
                                    Op::DirectivePlanet(system, planet),
                                ));
                            }
                            let name = game.players[seat]
                                .relics
                                .iter()
                                .find(|c| c.alias == *alias)
                                .map_or(alias.as_str(), |c| c.name.as_str());
                            format!("Seat {} | {name}", seat + 1)
                        }
                        ResolutionChoice::RelicCodex { remaining, .. } => {
                            for card in game.codex_cards() {
                                rows.push(row(
                                    format!("Take {}", card.name),
                                    Op::DirectiveGrant(card.alias.clone()),
                                ));
                            }
                            rows.push(row("Finish taking cards", Op::DirectiveDecline));
                            format!("Seat {} | The Codex | Up to {remaining} cards", seat + 1)
                        }
                        ResolutionChoice::ExperimentalBattlestation { docks, .. } => {
                            for id in docks {
                                rows.push(row(
                                    format!("Use space dock #{id}"),
                                    Op::DirectiveUnit(*id),
                                ));
                            }
                            rows.push(row("Decline", Op::DirectiveDecline));
                            format!("Seat {} | Experimental Battlestation", seat + 1)
                        }
                        ResolutionChoice::MasterPlan { .. } => {
                            rows.push(row("Play Master Plan", Op::DirectivePlace(true)));
                            rows.push(row("End turn", Op::DirectivePlace(false)));
                            format!("Seat {} | Additional action", seat + 1)
                        }
                        ResolutionChoice::MasterPlanSabotage { .. } => {
                            for card in game.players[seat]
                                .actions
                                .iter()
                                .filter(|c| c.name == "Sabotage")
                            {
                                rows.push(row(
                                    "Play Sabotage",
                                    Op::Sabotage(Some(card.alias.clone())),
                                ));
                            }
                            rows.push(row("Allow Master Plan", Op::Sabotage(None)));
                            format!("Seat {} | Master Plan", seat + 1)
                        }
                        ResolutionChoice::MinisterPeace { .. } => {
                            rows.push(row("Discard Minister of Peace", Op::DirectivePlace(true)));
                            rows.push(row("Keep Minister of Peace", Op::DirectivePlace(false)));
                            format!("Seat {} | End the active player's turn?", seat + 1)
                        }
                        ResolutionChoice::DeadlyPlot { .. } => {
                            rows.push(row("Play Deadly Plot", Op::DirectivePlace(true)));
                            rows.push(row("Keep Deadly Plot", Op::DirectivePlace(false)));
                            format!("Seat {} | Agenda outcome pending", seat + 1)
                        }
                        ResolutionChoice::Parley { .. } => {
                            rows.push(row("Play Parley", Op::DirectivePlace(true)));
                            rows.push(row("Keep Parley", Op::DirectivePlace(false)));
                            format!("Seat {} | Ground forces committed", seat + 1)
                        }
                        ResolutionChoice::GhostSquad { .. } => {
                            rows.push(row("Play Ghost Squad", Op::DirectivePlace(true)));
                            rows.push(row("Keep Ghost Squad", Op::DirectivePlace(false)));
                            format!("Seat {} | Ground forces committed", seat + 1)
                        }
                        ResolutionChoice::GhostSquadPlanet { system, .. } => {
                            for planet in game.decoy_planets(state, seat, *system) {
                                rows.push(row(
                                    format!("Move to {planet}"),
                                    Op::DirectivePlanet(*system, planet),
                                ));
                            }
                            rows.push(row("Finish", Op::DirectiveDecline));
                            format!("Seat {} | Ghost Squad destination", seat + 1)
                        }
                        ResolutionChoice::GhostSquadUnit { system, planet, .. } => {
                            for id in game.ghost_squad_units(state, seat, *system, Some(planet)) {
                                rows.push(row(
                                    format!("Move {:?} #{id}", state.units[&id].kind),
                                    Op::DirectiveUnit(id),
                                ));
                            }
                            rows.push(row("Finish moving units", Op::DirectiveDecline));
                            format!("Seat {} | Move to {planet}", seat + 1)
                        }
                        ResolutionChoice::LegalText { elected, .. } => {
                            let name = if seat == *elected {
                                "Confusing Legal Text"
                            } else {
                                "Confounding Legal Text"
                            };
                            rows.push(row(format!("Play {name}"), Op::DirectivePlace(true)));
                            rows.push(row(format!("Keep {name}"), Op::DirectivePlace(false)));
                            format!("Seat {} | Seat {} elected", seat + 1, elected + 1)
                        }
                        ResolutionChoice::LegalTextPlayer { .. } => {
                            for other in 0..game.players.len() {
                                rows.push(row(
                                    game.players[other].faction.clone(),
                                    Op::DirectivePlayer(other),
                                ));
                            }
                            format!("Seat {} | Choose the elected player", seat + 1)
                        }
                        ResolutionChoice::RevealPrototype { .. } => {
                            let available = game.can_play_actions(seat)
                                && game.players[seat]
                                    .actions
                                    .iter()
                                    .any(|c| c.name == "Reveal Prototype");
                            if available {
                                rows.push(row("Play Reveal Prototype", Op::DirectivePlace(true)));
                            }
                            rows.push(row("Keep Reveal Prototype", Op::DirectivePlace(false)));
                            format!("Seat {} | Start of combat", seat + 1)
                        }
                        ResolutionChoice::PrototypeResearch { options, .. } => {
                            let nekro = game.players[seat].faction == "nekro";
                            if nekro || self.form.tech.is_some() {
                                rows.push(row("Resolve Reveal Prototype", Op::DirectivePrototype));
                                if let Some(tech) = self.form.tech.as_ref() {
                                    rows.push(row("Change technology", Op::Tech(tech.clone())));
                                    for (key, &owner) in &state.planet_owners {
                                        if owner == seat
                                            && state.technology.specialties.contains_key(key)
                                            && (state.technology.has(seat, "pa")
                                                || !state
                                                    .production
                                                    .exhausted
                                                    .contains(&(seat, key.1.clone())))
                                        {
                                            rows.push(row(
                                                format!(
                                                    "{} Specialty {}",
                                                    mark(self.form.specialties.contains(&key.1)),
                                                    key.1
                                                ),
                                                Op::Specialty(key.1.clone()),
                                            ));
                                        }
                                    }
                                    if state.technology.has(seat, "aida")
                                        && !state
                                            .technology
                                            .exhausted
                                            .contains(&(seat, "aida".into()))
                                    {
                                        rows.push(row(
                                            format!(
                                                "{} AI Development Algorithm",
                                                mark(self.form.aida)
                                            ),
                                            Op::Aida,
                                        ));
                                    }
                                }
                                self.payment_rows(&mut rows, game, state, seat, 0);
                            } else {
                                for alias in options {
                                    let card = &state.technology.catalog.cards[alias];
                                    rows.push(row(
                                        format!(
                                            "{} [{}]",
                                            card.name,
                                            card.requirements.as_deref().unwrap_or("-")
                                        ),
                                        Op::Tech(alias.clone()),
                                    ));
                                }
                            }
                            if (!nekro && options.is_empty())
                                || (nekro && game.prototype_payment(state, seat).is_none())
                            {
                                rows.push(row("Continue", Op::DirectiveGain(None)));
                            }
                            format!("Seat {} | Spend 4 resources", seat + 1)
                        }
                        ResolutionChoice::ReverseEngineer {
                            discarder,
                            alias,
                            name,
                            ..
                        } => {
                            if game.can_reverse_action(seat, alias) {
                                rows.push(row("Play Reverse Engineer", Op::DirectivePlace(true)));
                            }
                            rows.push(row("Keep Reverse Engineer", Op::DirectivePlace(false)));
                            format!("Seat {} discarded {}", discarder + 1, name)
                        }
                        ResolutionChoice::Coup { actor, card, .. } => {
                            rows.push(row("Play Coup d'Etat", Op::DirectivePlace(true)));
                            rows.push(row("Keep Coup d'Etat", Op::DirectivePlace(false)));
                            format!(
                                "Seat {} | Seat {} would use {}",
                                seat + 1,
                                actor + 1,
                                strategy_name(*card)
                            )
                        }
                        ResolutionChoice::PublicDisgrace { chooser, card, .. } => {
                            rows.push(row("Play Public Disgrace", Op::DirectivePlace(true)));
                            rows.push(row("Keep Public Disgrace", Op::DirectivePlace(false)));
                            format!(
                                "Seat {} | Seat {} chose {}",
                                seat + 1,
                                chooser + 1,
                                strategy_name(*card)
                            )
                        }
                        ResolutionChoice::DecoyOperation { system, .. } => {
                            rows.push(row("Play Decoy Operation", Op::DirectivePlace(true)));
                            rows.push(row("Keep Decoy Operation", Op::DirectivePlace(false)));
                            format!(
                                "Seat {} | Decoy Operation in {},{}",
                                seat + 1,
                                system.q,
                                system.r
                            )
                        }
                        ResolutionChoice::DecoyPlanet { system, .. } => {
                            for planet in game.decoy_planets(state, seat, *system) {
                                rows.push(row(
                                    format!("Place on {planet}"),
                                    Op::DirectivePlanet(*system, planet),
                                ));
                            }
                            rows.push(row("Finish without moving units", Op::DirectiveDecline));
                            format!("Seat {} | Choose a destination", seat + 1)
                        }
                        ResolutionChoice::DecoyUnit {
                            system,
                            planet,
                            remaining,
                            ..
                        } => {
                            for id in game.decoy_units(state, seat, *system, planet) {
                                rows.push(row(
                                    format!("Move {:?} #{id}", state.units[&id].kind),
                                    Op::DirectiveUnit(id),
                                ));
                            }
                            rows.push(row("Finish moving units", Op::DirectiveDecline));
                            format!("Seat {} | Move to {planet} | Up to {remaining}", seat + 1)
                        }
                        ResolutionChoice::Counterstroke { system, .. } => {
                            rows.push(row("Play Counterstroke", Op::DirectivePlace(true)));
                            rows.push(row("Keep Counterstroke", Op::DirectivePlace(false)));
                            format!(
                                "Seat {} | Counterstroke in {},{}",
                                seat + 1,
                                system.q,
                                system.r
                            )
                        }
                        ResolutionChoice::Reparations { conqueror, .. } => {
                            rows.push(row("Play Reparations", Op::DirectivePlace(true)));
                            rows.push(row("Keep Reparations", Op::DirectivePlace(false)));
                            format!(
                                "Seat {} | Reparations against seat {}",
                                seat + 1,
                                conqueror + 1
                            )
                        }
                        ResolutionChoice::ReparationsExhaust { conqueror, .. } => {
                            for (system, planet) in
                                game.directive_exhaust_targets(state, *conqueror)
                            {
                                rows.push(row(
                                    format!("Exhaust {planet}"),
                                    Op::DirectivePlanet(system, planet),
                                ));
                            }
                            format!(
                                "Seat {} | Exhaust a planet of seat {}",
                                seat + 1,
                                conqueror + 1
                            )
                        }
                        ResolutionChoice::Infiltrate {
                            planet, structures, ..
                        } => {
                            rows.push(row("Play Infiltrate", Op::DirectivePlace(true)));
                            rows.push(row("Keep Infiltrate", Op::DirectivePlace(false)));
                            format!(
                                "Seat {} | Infiltrate {} ({} structures)",
                                seat + 1,
                                planet,
                                structures.len()
                            )
                        }
                        ResolutionChoice::AgendaVoteCard { kind, .. } => {
                            let amount = self.form.payment.goods;
                            let available = state
                                .production
                                .trade_goods
                                .get(&seat)
                                .copied()
                                .unwrap_or(0);
                            if *kind == ti4_core::agenda::VoteCardKind::Bribery {
                                rows.push(row(
                                    format!("Trade goods + ({amount})"),
                                    Op::Goods(0, 1),
                                ));
                                rows.push(row(
                                    format!("Trade goods - ({amount})"),
                                    Op::Goods(0, -1),
                                ));
                            }
                            for card in game.players[seat]
                                .actions
                                .iter()
                                .filter(|c| c.name == kind.name())
                            {
                                let votes = if *kind == ti4_core::agenda::VoteCardKind::Bribery {
                                    amount
                                } else {
                                    5
                                };
                                if votes > 0
                                    && (*kind != ti4_core::agenda::VoteCardKind::Bribery
                                        || votes <= available)
                                {
                                    rows.push(row(
                                        format!(
                                            "Play {} for {votes} votes ({})",
                                            kind.name(),
                                            card.alias
                                        ),
                                        Op::VoteCard(Some((card.alias.clone(), votes))),
                                    ));
                                }
                            }
                            rows.push(row("Keep the card", Op::VoteCard(None)));
                            format!("Seat {} | {}", seat + 1, kind.name())
                        }
                        ResolutionChoice::RemoveExcessCargo { system, .. } => {
                            if let Some((_, ids)) = state.capacity_violation(seat) {
                                for id in ids {
                                    rows.push(row(
                                        format!("Remove {:?} #{id}", state.units[&id].kind),
                                        Op::DirectiveUnit(id),
                                    ));
                                }
                            }
                            format!(
                                "Seat {} | Remove excess units | {},{}",
                                seat + 1,
                                system.q,
                                system.r
                            )
                        }
                        ResolutionChoice::AgencySupply { sources, .. } => {
                            for &source in sources {
                                if let Some((system, planet, value)) =
                                    game.agency_source(state, seat, source)
                                {
                                    rows.push(row(
                                        format!(
                                            "Produce at {} | {},{} | {} | {value}",
                                            if source == Game::CUSTODIA_SOURCE {
                                                "Custodia Vigilia".into()
                                            } else {
                                                format!("unit #{source}")
                                            },
                                            system.q,
                                            system.r,
                                            planet.as_deref().unwrap_or("space")
                                        ),
                                        Op::DirectiveUnit(source),
                                    ));
                                }
                            }
                            rows.push(row(
                                "Decline Agency Supply Network",
                                Op::DirectiveGain(None),
                            ));
                            format!("Seat {} | Agency Supply Network", seat + 1)
                        }
                        ResolutionChoice::ArborecHero { system, .. }
                        | ResolutionChoice::AgencyProduction { system, .. }
                        | ResolutionChoice::MinisterIndustry { system, .. }
                        | ResolutionChoice::MuaatProduction { system, .. } => {
                            let agency_planet = match choice {
                                ResolutionChoice::AgencyProduction { source, .. } => game
                                    .agency_source(state, seat, *source)
                                    .and_then(|(_, p, _)| p),
                                _ => None,
                            };
                            if agency_planet.is_none() {
                                rows.push(row(
                                    format!(
                                        "{} Ground in space",
                                        mark(self.form.production.planet.is_none())
                                    ),
                                    Op::GroundSpace,
                                ));
                            }
                            for ((h, p), &owner) in &state.planet_owners {
                                if h == system
                                    && owner == seat
                                    && agency_planet.as_ref().is_none_or(|planet| planet == p)
                                {
                                    rows.push(row(
                                        format!(
                                            "{} Ground: {p}",
                                            mark(self.form.production.planet.as_ref() == Some(p))
                                        ),
                                        Op::Ground(p.clone()),
                                    ));
                                }
                            }
                            for kind in [Kind::Infantry, Kind::Mech] {
                                let n = self
                                    .form
                                    .production
                                    .ground_placements
                                    .iter()
                                    .filter(|(k, p, _)| {
                                        *k == kind && *p == self.form.production.planet
                                    })
                                    .map(|(_, _, n)| *n)
                                    .sum::<u16>();
                                rows.push(row(
                                    format!("{kind:?} at destination + ({n})"),
                                    Op::GroundBuild(kind, 1),
                                ));
                                rows.push(row(
                                    format!("{kind:?} at destination - ({n})"),
                                    Op::GroundBuild(kind, -1),
                                ));
                            }
                            for kind in [
                                Kind::Carrier,
                                Kind::Cruiser,
                                Kind::Destroyer,
                                Kind::Dreadnought,
                                Kind::Fighter,
                                Kind::Flagship,
                                Kind::WarSun,
                            ] {
                                if matches!(choice, ResolutionChoice::MuaatProduction { .. })
                                    && state
                                        .production
                                        .profiles
                                        .get(&(seat, kind))
                                        .is_none_or(|p| p.cost_halves > 8)
                                {
                                    continue;
                                }
                                let n = self.form.production.units.get(&kind).copied().unwrap_or(0);
                                rows.push(row(format!("{kind:?} + ({n})"), Op::Build(kind, 1)));
                                rows.push(row(format!("{kind:?} - ({n})"), Op::Build(kind, -1)));
                            }
                            for ((_, p), &owner) in &state.planet_owners {
                                if owner == seat
                                    && !state.production.exhausted.contains(&(seat, p.clone()))
                                {
                                    rows.push(row(
                                        format!(
                                            "{} Pay {p}",
                                            mark(self.form.production.pay_planets.contains(p))
                                        ),
                                        Op::PayPlanet(p.clone(), 4),
                                    ));
                                }
                            }
                            rows.push(row("Trade goods +", Op::Goods(4, 1)));
                            rows.push(row("Trade goods -", Op::Goods(4, -1)));
                            self.production_payment_extras(&mut rows, game, state, seat);
                            rows.push(row("Confirm production", Op::DirectiveProduce));
                            rows.push(row("Skip this system", Op::DirectiveGain(None)));
                            format!(
                                "Seat {} | {} | {},{}",
                                seat + 1,
                                if matches!(choice, ResolutionChoice::AgencyProduction { .. }) {
                                    "Agency Supply Network"
                                } else if matches!(
                                    choice,
                                    ResolutionChoice::MinisterIndustry { .. }
                                ) {
                                    "Minister of Industry"
                                } else if matches!(choice, ResolutionChoice::MuaatProduction { .. })
                                {
                                    "Umbat: up to 2 units, cost 4 or less"
                                } else {
                                    "Ultrasonic Emitter"
                                },
                                system.q,
                                system.r
                            )
                        }
                        ResolutionChoice::ArborecCommander { system, .. } => {
                            for kind in [
                                Kind::Carrier,
                                Kind::Cruiser,
                                Kind::Destroyer,
                                Kind::Dreadnought,
                                Kind::Fighter,
                                Kind::Infantry,
                                Kind::Mech,
                                Kind::Flagship,
                                Kind::WarSun,
                            ] {
                                rows.push(row(
                                    format!(
                                        "{} Produce {kind:?}",
                                        mark(self.form.unit == Some(kind))
                                    ),
                                    Op::DirectiveUnitKind(kind),
                                ));
                            }
                            rows.push(row(
                                format!(
                                    "{} Ground forces in space",
                                    mark(self.form.production.planet.is_none())
                                ),
                                Op::GroundSpace,
                            ));
                            for ((h, p), &owner) in &state.planet_owners {
                                if h == system && owner == seat {
                                    rows.push(row(
                                        format!(
                                            "{} Ground: {p}",
                                            mark(self.form.production.planet.as_ref() == Some(p))
                                        ),
                                        Op::Ground(p.clone()),
                                    ));
                                }
                            }
                            for ((_, p), &owner) in &state.planet_owners {
                                if owner == seat
                                    && !state.production.exhausted.contains(&(seat, p.clone()))
                                {
                                    rows.push(row(
                                        format!(
                                            "{} Pay {p}",
                                            mark(self.form.production.pay_planets.contains(p))
                                        ),
                                        Op::PayPlanet(p.clone(), 4),
                                    ));
                                }
                            }
                            rows.push(row("Trade goods +", Op::Goods(4, 1)));
                            rows.push(row("Trade goods -", Op::Goods(4, -1)));
                            self.production_payment_extras(&mut rows, game, state, seat);
                            if self.form.unit.is_some() {
                                rows.push(row("Confirm production", Op::DirectiveProduce));
                            }
                            rows.push(row("Decline production", Op::DirectiveGain(None)));
                            format!(
                                "Seat {} | Dirzuga Rophal | {},{}",
                                seat + 1,
                                system.q,
                                system.r
                            )
                        }
                        ResolutionChoice::Sabotage {
                            actor, component, ..
                        } => {
                            let name = component
                                .action_card()
                                .and_then(|alias| {
                                    game.players[*actor]
                                        .actions
                                        .iter()
                                        .find(|c| c.alias == alias)
                                })
                                .map_or("action card", |c| c.name.as_str());
                            for card in game.players[seat]
                                .actions
                                .iter()
                                .filter(|c| c.name == "Sabotage")
                            {
                                rows.push(row(
                                    format!("Play Sabotage ({})", card.alias),
                                    Op::Sabotage(Some(card.alias.clone())),
                                ));
                            }
                            rows.push(row("Allow the card", Op::Sabotage(None)));
                            format!(
                                "Seat {} | Cancel {name} played by seat {}",
                                seat + 1,
                                actor + 1
                            )
                        }
                        ResolutionChoice::KeleresLawOrder { .. } => {
                            if state
                                .production
                                .trade_goods
                                .get(&seat)
                                .copied()
                                .unwrap_or(0)
                                > 0
                            {
                                rows.push(row(
                                    "Spend 1 trade good to blank all laws",
                                    Op::LawPayment(Some(true)),
                                ));
                            }
                            if game.players[seat].commodities > 0 {
                                rows.push(row(
                                    "Spend 1 commodity to blank all laws",
                                    Op::LawPayment(Some(false)),
                                ));
                            }
                            rows.push(row("Decline Law's Order", Op::LawPayment(None)));
                            format!("Seat {} | Law's Order", seat + 1)
                        }
                        ResolutionChoice::KeleresUnlock { .. } => {
                            rows.push(row(
                                "Spend 1 trade good to unlock Suffi An (Xander may substitute)",
                                Op::DirectivePlace(true),
                            ));
                            rows.push(row("Keep the trade good", Op::DirectivePlace(false)));
                            format!("Seat {} | Unlock Keleres commander", seat + 1)
                        }
                        ResolutionChoice::KeleresAdditionalAction { .. } => {
                            rows.push(row(
                                "Perform an additional action",
                                Op::DirectivePlace(true),
                            ));
                            rows.push(row("Decline", Op::DirectivePlace(false)));
                            format!("Seat {} | Suffi An", seat + 1)
                        }
                        ResolutionChoice::NaaluNote { hero, .. } => {
                            for (index, note) in game.notes.iter().enumerate().filter(|(_, n)| {
                                n.holder == seat && !n.in_play && n.kind.available()
                            }) {
                                rows.push(row(
                                    format!("Give {} to seat {}", note.kind.name(), hero + 1),
                                    Op::DirectiveNote(index),
                                ));
                            }
                            format!("Seat {} | The Oracle | Choose a promissory note", seat + 1)
                        }
                        ResolutionChoice::GiveNote { recipient, .. } => {
                            for (index, note) in game.notes.iter().enumerate().filter(|(_, n)| {
                                n.holder == seat && !n.in_play && n.kind.available()
                            }) {
                                rows.push(row(
                                    format!("Give {} to seat {}", note.kind.name(), recipient + 1),
                                    Op::DirectiveNote(index),
                                ));
                            }
                            format!("Seat {} | Choose a promissory note", seat + 1)
                        }
                        ResolutionChoice::MentakNote { recipient, .. } => {
                            for (index, note) in game.notes.iter().enumerate().filter(|(_, n)| {
                                n.holder == seat && !n.in_play && n.kind.available()
                            }) {
                                rows.push(row(
                                    format!("Give {} to seat {}", note.kind.name(), recipient + 1),
                                    Op::DirectiveNote(index),
                                ));
                            }
                            format!(
                                "Seat {} | S'ula Mentarion | Choose a promissory note",
                                seat + 1
                            )
                        }
                        ResolutionChoice::YssarilShow { hero, .. } => {
                            for (index, card) in game.players[seat].actions.iter().enumerate() {
                                rows.push(row(
                                    format!("Show {} to seat {}", card.name, hero + 1),
                                    Op::ShowAction(index),
                                ));
                            }
                            format!("Seat {} | Show one action card", seat + 1)
                        }
                        ResolutionChoice::YssarilChoice { player, card, .. } => {
                            let name = game.players[*player]
                                .actions
                                .iter()
                                .find(|c| &c.alias == card)
                                .map_or(card.as_str(), |c| c.name.as_str());
                            rows.push(row(format!("Take {name}"), Op::DirectivePlace(true)));
                            rows.push(row(
                                "Discard 3 random cards from that player",
                                Op::DirectivePlace(false),
                            ));
                            format!(
                                "Seat {} | Guild of Spies | Seat {} showed a card",
                                seat + 1,
                                player + 1
                            )
                        }
                        ResolutionChoice::SardakkAgent { target, .. } => {
                            rows.push(row(
                                format!("Exhaust agent for seat {}", target + 1),
                                Op::DirectivePlace(true),
                            ));
                            rows.push(row("Keep agent ready", Op::DirectivePlace(false)));
                            format!("Seat {} | Sardakk agent", seat + 1)
                        }
                        ResolutionChoice::MentakAgent { victim, .. } => {
                            rows.push(row(
                                format!("Exhaust Suffi An: both draw with seat {}", victim + 1),
                                Op::DirectivePlace(true),
                            ));
                            rows.push(row("Keep agent ready", Op::DirectivePlace(false)));
                            format!("Seat {} | Suffi An", seat + 1)
                        }
                        ResolutionChoice::MentakCommander { opponent, .. } => {
                            rows.push(row(
                                format!("Force seat {} to give a promissory note", opponent + 1),
                                Op::DirectivePlace(true),
                            ));
                            rows.push(row("Decline commander", Op::DirectivePlace(false)));
                            format!("Seat {} | S'ula Mentarion", seat + 1)
                        }
                        ResolutionChoice::Dacxive { planet, .. } => {
                            rows.push(row(
                                format!("Place 1 infantry on {planet}"),
                                Op::DirectivePlace(true),
                            ));
                            rows.push(row("Decline Dacxive Animators", Op::DirectivePlace(false)));
                            format!("Seat {} | Dacxive Animators", seat + 1)
                        }
                        ResolutionChoice::Scanlink { system, .. } => {
                            for planet in game.scanlink_planets(state, seat, *system) {
                                rows.push(row(
                                    format!("Explore {planet}"),
                                    Op::DirectivePlanet(*system, planet),
                                ));
                            }
                            rows.push(row("Decline exploration", Op::DirectiveGain(None)));
                            format!("Seat {} | Scanlink Drone Network", seat + 1)
                        }
                        ResolutionChoice::BioStims { .. } => {
                            let (planets, technologies) = game.bio_stims_targets(state, seat);
                            for (system, planet) in planets {
                                rows.push(row(
                                    format!("Ready {planet}"),
                                    Op::DirectivePlanet(system, planet),
                                ));
                            }
                            for alias in technologies {
                                let name = state
                                    .technology
                                    .catalog
                                    .cards
                                    .get(&alias)
                                    .map_or(alias.as_str(), |c| c.name.as_str());
                                rows.push(row(format!("Ready {name}"), Op::DirectiveGrant(alias)));
                            }
                            rows.push(row("Decline Bio-Stims", Op::DirectiveGain(None)));
                            format!("Seat {} | Bio-Stims", seat + 1)
                        }
                        ResolutionChoice::SelfAssembly { system, .. } => {
                            for (planet, source) in game.self_assembly_targets(state, seat, *system)
                            {
                                let suffix = source
                                    .map_or_else(String::new, |id| format!(" | return mech #{id}"));
                                rows.push(row(
                                    format!("Place mech on {planet}{suffix}"),
                                    Op::DirectiveSelfAssembly(*system, planet, source),
                                ));
                            }
                            rows.push(row(
                                "Decline Self-Assembly Routines",
                                Op::DirectiveGain(None),
                            ));
                            format!("Seat {} | Self-Assembly Routines", seat + 1)
                        }
                        ResolutionChoice::YinSpinner { remaining, .. } => {
                            for location in game.yin_spinner_targets(state, seat) {
                                match location {
                                    ti4_core::tactical::Location::Planet { system, planet } => {
                                        rows.push(row(
                                            format!("Place infantry on {planet}"),
                                            Op::DirectivePlanet(system, planet),
                                        ));
                                    }
                                    ti4_core::tactical::Location::Space(system) => {
                                        rows.push(row(
                                            format!("Place infantry in {},{}", system.q, system.r),
                                            Op::DirectiveSystem(system),
                                        ));
                                    }
                                    _ => (),
                                }
                            }
                            rows.push(row("Finish placing infantry", Op::DirectiveGain(None)));
                            format!("Seat {} | Yin Spinner | {remaining} remaining", seat + 1)
                        }
                        ResolutionChoice::MuaatTarget { .. } => {
                            for target in 0..game.players.len() {
                                if !game.muaat_agent_systems(state, target).is_empty() {
                                    rows.push(row(
                                        format!("Choose seat {}", target + 1),
                                        Op::DirectivePlayer(target),
                                    ));
                                }
                            }
                            rows.push(row("Decline production", Op::DirectiveGain(None)));
                            format!("Seat {} | Umbat", seat + 1)
                        }
                        ResolutionChoice::MuaatSystem { .. } => {
                            for h in game.muaat_agent_systems(state, seat) {
                                rows.push(row(
                                    format!("System {},{}", h.q, h.r),
                                    Op::DirectiveSystem(h),
                                ));
                            }
                            rows.push(row("Decline production", Op::DirectiveGain(None)));
                            format!("Seat {} | Umbat | Choose system", seat + 1)
                        }
                        ResolutionChoice::SardakkInfantry { system, .. } => {
                            for (h, p) in game.sardakk_agent_planets(state, seat, *system) {
                                rows.push(row(
                                    format!("Place 2 infantry on {p}"),
                                    Op::DirectivePlanet(h, p),
                                ));
                            }
                            rows.push(row("Decline placement", Op::DirectiveGain(None)));
                            format!("Seat {} | Sardakk agent placement", seat + 1)
                        }
                        ResolutionChoice::NaazAgent { target, .. } => {
                            for (system, planet) in game.naaz_agent_planets(state, *target) {
                                rows.push(row(
                                    format!("Let seat {} explore {planet}", target + 1),
                                    Op::DirectivePlanet(system, planet),
                                ));
                            }
                            rows.push(row("Keep agent ready", Op::DirectiveGain(None)));
                            format!("Seat {} | Garv and Gunn", seat + 1)
                        }
                        ResolutionChoice::ArborecAgent { ship, .. } => {
                            for kind in game.arborec_replacements(state, *ship) {
                                rows.push(row(
                                    format!("Replace with {kind:?}"),
                                    Op::ReplaceShip(kind),
                                ));
                            }
                            rows.push(row("Keep ship", Op::DirectiveGain(None)));
                            format!("Seat {} | Letani Ospha", seat + 1)
                        }
                        ResolutionChoice::NekroAgent { .. } => {
                            for (index, card) in game.players[seat].actions.iter().enumerate() {
                                rows.push(row(
                                    format!("Discard {} for 2 trade goods", card.name),
                                    Op::DirectiveDiscardAction(index),
                                ));
                            }
                            for (name, count, pool) in [
                                (
                                    "Tactical",
                                    u16::from(state.reserves.get(&seat).copied().unwrap_or(0)),
                                    TokenPool::Tactical,
                                ),
                                (
                                    "Fleet",
                                    state
                                        .production
                                        .fleet_supply
                                        .get(&seat)
                                        .copied()
                                        .unwrap_or(0),
                                    TokenPool::Fleet,
                                ),
                                (
                                    "Strategic",
                                    u16::from(game.players[seat].strategic),
                                    TokenPool::Strategic,
                                ),
                            ] {
                                if count > 0 {
                                    rows.push(row(
                                        format!("Spend {name} token for 2 trade goods"),
                                        Op::DirectiveToken(pool),
                                    ));
                                }
                            }
                            rows.push(row("Decline exchange", Op::DirectiveGain(None)));
                            format!("Seat {} | Ilyxum", seat + 1)
                        }
                        ResolutionChoice::CustodiaVigilia { .. } => {
                            self.allocation_rows(&mut rows);
                            rows.push(row(
                                "Exhaust Custodia Vigilia and gain tokens",
                                Op::DirectiveCommands,
                            ));
                            rows.push(row(
                                "Keep the legendary ability ready",
                                Op::DirectiveGain(None),
                            ));
                            format!("Seat {} | Custodia Vigilia", seat + 1)
                        }
                        ResolutionChoice::RiderCommands { count, .. } => {
                            self.allocation_rows(&mut rows);
                            rows.push(row("Confirm command allocation", Op::DirectiveCommands));
                            format!("Seat {} | Gain {count} command tokens", seat + 1)
                        }
                        ResolutionChoice::RiderDiplomacy { .. } => {
                            for h in game.rider_diplomacy_targets(state, seat) {
                                rows.push(row(
                                    format!("Choose system {},{}", h.q, h.r),
                                    Op::DirectiveSystem(h),
                                ));
                            }
                            format!("Seat {} | Diplomacy Rider", seat + 1)
                        }
                        ResolutionChoice::RiderUnit { kind, .. } => {
                            for location in game.rider_unit_targets(state, seat, *kind) {
                                match location {
                                    ti4_core::tactical::Location::Planet { system, planet } => rows
                                        .push(row(
                                            format!("Place {kind:?} on {planet}"),
                                            Op::DirectivePlanet(system, planet),
                                        )),
                                    ti4_core::tactical::Location::Space(h) => rows.push(row(
                                        format!("Place {kind:?} in {},{}", h.q, h.r),
                                        Op::DirectiveSystem(h),
                                    )),
                                    _ => {}
                                }
                            }
                            rows.push(row("Decline placement", Op::DirectiveGain(None)));
                            format!("Seat {} | Rider placement", seat + 1)
                        }
                        ResolutionChoice::RemoveTokens { remaining, .. } => {
                            for (name, count, pool) in [
                                (
                                    "Tactical",
                                    u16::from(state.reserves.get(&seat).copied().unwrap_or(0)),
                                    TokenPool::Tactical,
                                ),
                                (
                                    "Fleet",
                                    state
                                        .production
                                        .fleet_supply
                                        .get(&seat)
                                        .copied()
                                        .unwrap_or(0),
                                    TokenPool::Fleet,
                                ),
                                (
                                    "Strategic",
                                    u16::from(game.players[seat].strategic),
                                    TokenPool::Strategic,
                                ),
                            ] {
                                if count > 0 {
                                    rows.push(row(
                                        format!("Remove {name} token ({count})"),
                                        Op::DirectiveToken(pool),
                                    ));
                                }
                            }
                            format!(
                                "Seat {} | Clandestine Operations | Remove {remaining} tokens",
                                seat + 1
                            )
                        }
                        ResolutionChoice::PlaceMech { .. } => {
                            for (system, planet) in game.directive_mech_targets(state, board, seat)
                            {
                                rows.push(row(
                                    format!("Place mech on {planet}"),
                                    Op::DirectivePlanet(system, planet),
                                ));
                            }
                            format!("Seat {} | Rearmament Agreement", seat + 1)
                        }
                        ResolutionChoice::DestroyShip { kind, .. } => {
                            for id in game.directive_ship_targets(state, seat, *kind) {
                                rows.push(row(
                                    format!("Destroy {kind:?} #{id}"),
                                    Op::DirectiveUnit(id),
                                ));
                            }
                            format!("Seat {} | Arms Reduction", seat + 1)
                        }
                        ResolutionChoice::DestroyPds { planet, .. } => {
                            for id in game.directive_pds_targets(state, seat, planet) {
                                rows.push(row(format!("Destroy PDS #{id}"), Op::DirectiveUnit(id)));
                            }
                            format!("Seat {} | Homeland Defense Act", seat + 1)
                        }
                        ResolutionChoice::ReadyPlanet { remaining, .. } => {
                            for (system, planet) in game.directive_ready_targets(state, seat) {
                                rows.push(row(
                                    format!("Ready {planet}"),
                                    Op::DirectivePlanet(system, planet),
                                ));
                            }
                            format!(
                                "Seat {} | Checks and Balances | Ready {remaining} planets",
                                seat + 1
                            )
                        }
                        ResolutionChoice::ExhaustPlanet { remaining, .. } => {
                            for (system, planet) in game.directive_exhaust_targets(state, seat) {
                                rows.push(row(
                                    format!("Exhaust {planet}"),
                                    Op::DirectivePlanet(system, planet),
                                ));
                            }
                            format!("Seat {} | Anti-Intellectual Revolution | Exhaust {remaining} planets", seat + 1)
                        }
                        ResolutionChoice::DestroyNonFighter { .. } => {
                            for id in game.directive_nonfighter_targets(state, seat) {
                                rows.push(row(
                                    format!("Destroy {:?} #{id}", state.units[&id].kind),
                                    Op::DirectiveUnit(id),
                                ));
                            }
                            format!(
                                "Seat {} | Anti-Intellectual Revolution | Destroy a ship",
                                seat + 1
                            )
                        }
                        ResolutionChoice::GainTechnology { options, .. } => {
                            for gain in options {
                                let token = match gain.token {
                                    Some(0) => " | Valefar X",
                                    Some(_) => " | Valefar Y",
                                    None => "",
                                };
                                rows.push(row(
                                    format!(
                                        "Gain {} from seat {}{token}",
                                        gain.alias,
                                        gain.source + 1
                                    ),
                                    Op::DirectiveGain(Some(gain.clone())),
                                ));
                            }
                            rows.push(row("Decline technology", Op::DirectiveGain(None)));
                            format!("Seat {} | Nekro technology", seat + 1)
                        }
                        ResolutionChoice::ResearchGrant { options, .. } => {
                            for alias in options {
                                let cost = state
                                    .technology
                                    .catalog
                                    .cards
                                    .get(alias)
                                    .and_then(|c| c.requirements.as_deref())
                                    .unwrap_or("")
                                    .len();
                                rows.push(row(
                                    format!("Gain {alias} | remove {cost} fleet tokens"),
                                    Op::DirectiveGrant(alias.clone()),
                                ));
                            }
                            format!("Seat {} | Research Grant Reallocation", seat + 1)
                        }
                        ResolutionChoice::FreeResearch { remaining, .. } => {
                            self.tears_rows(&mut rows, game, seat);
                            if let Some(tech) = &self.form.tech {
                                rows.push(row(format!("Research {tech}",), Op::DirectiveResearch));
                                rows.push(row(
                                    format!("{} Change technology", mark(false)),
                                    Op::Tech(tech.clone()),
                                ));
                                for (key, &owner) in &state.planet_owners {
                                    if owner == seat
                                        && state.technology.specialties.contains_key(key)
                                        && (state.technology.has(seat, "pa")
                                            || !state
                                                .production
                                                .exhausted
                                                .contains(&(seat, key.1.clone())))
                                    {
                                        rows.push(row(
                                            format!(
                                                "{} Specialty {}",
                                                mark(self.form.specialties.contains(&key.1)),
                                                key.1
                                            ),
                                            Op::Specialty(key.1.clone()),
                                        ));
                                    }
                                }
                                if state.technology.has(seat, "aida")
                                    && !state.technology.exhausted.contains(&(seat, "aida".into()))
                                {
                                    rows.push(row(
                                        format!(
                                            "{} AI Development Algorithm",
                                            mark(self.form.aida)
                                        ),
                                        Op::Aida,
                                    ));
                                }
                            } else {
                                for card in state
                                    .technology
                                    .catalog
                                    .cards
                                    .values()
                                    .filter(|c| state.technology.available(seat, &c.alias))
                                {
                                    rows.push(row(
                                        format!(
                                            "{} [{}]",
                                            if card.name.is_empty() {
                                                &card.alias
                                            } else {
                                                &card.name
                                            },
                                            card.requirements.as_deref().unwrap_or("-")
                                        ),
                                        Op::Tech(card.alias.clone()),
                                    ));
                                }
                            }
                            rows.push(row("Decline remaining research", Op::DirectiveGain(None)));
                            format!("Seat {} | Research {remaining} technologies", seat + 1)
                        }
                        ResolutionChoice::DestroyInSystem {
                            system, remaining, ..
                        } => {
                            for id in game.directive_system_units(state, seat, *system) {
                                rows.push(row(
                                    format!("Destroy {:?} #{id}", state.units[&id].kind),
                                    Op::DirectiveUnit(id),
                                ));
                            }
                            format!(
                                "Seat {} | Ixthian Artifact | Destroy {remaining} units",
                                seat + 1
                            )
                        }
                        ResolutionChoice::RedistributionChoose { planet, .. } => {
                            for recipient in game.redistribution_candidates() {
                                rows.push(row(
                                    format!("Choose {}", game.players[recipient].faction),
                                    Op::DirectivePlayer(recipient),
                                ));
                            }
                            format!(
                                "Seat {} | Colonial Redistribution | Choose recipient for {planet}",
                                seat + 1
                            )
                        }
                        ResolutionChoice::RedistributionPlace { planet, .. } => {
                            rows.push(row(
                                format!("Place 1 infantry on {planet}"),
                                Op::DirectivePlace(true),
                            ));
                            rows.push(row("Decline placement", Op::DirectivePlace(false)));
                            format!("Seat {} | Colonial Redistribution", seat + 1)
                        }
                        ResolutionChoice::Reclamation { kind, .. } => {
                            rows.push(row(
                                format!("Place {kind:?} on Mecatol Rex"),
                                Op::DirectivePlace(true),
                            ));
                            rows.push(row("Decline placement", Op::DirectivePlace(false)));
                            format!("Seat {} | Reclamation", seat + 1)
                        }
                        ResolutionChoice::CommanderTradeGood { faction, .. } => {
                            rows.push(row("Gain 1 trade good", Op::DirectivePlace(true)));
                            rows.push(row("Decline", Op::DirectivePlace(false)));
                            format!("Seat {} | {faction} commander", seat + 1)
                        }
                        ResolutionChoice::CommanderActionCard { .. } => {
                            rows.push(row("Draw 1 action card", Op::DirectivePlace(true)));
                            rows.push(row("Decline", Op::DirectivePlace(false)));
                            format!("Seat {} | Nekro commander", seat + 1)
                        }
                        ResolutionChoice::StrategyTradeGoods { amount, .. } => {
                            rows.push(row(
                                format!("Collect {amount} trade goods"),
                                Op::DirectivePlace(true),
                            ));
                            format!("Seat {} | Strategy card trade goods", seat + 1)
                        }
                        ResolutionChoice::Investments { .. } => {
                            let total: u8 = self.form.investments.iter().sum();
                            for card in 1..=8 {
                                let count = self.form.investments[usize::from(card - 1)];
                                rows.push(row(
                                    format!("{} + ({count})", strategy_name(card)),
                                    Op::Investment(card, 1),
                                ));
                                if count > 0 {
                                    rows.push(row(
                                        format!("{} - ({count})", strategy_name(card)),
                                        Op::Investment(card, -1),
                                    ));
                                }
                            }
                            if total == 5
                                && self.form.investments.iter().filter(|&&n| n > 0).count() >= 3
                            {
                                rows.push(row(
                                    "Play Manipulate Investments",
                                    Op::InvestmentSubmit(true),
                                ));
                            }
                            rows.push(row(
                                "Keep Manipulate Investments",
                                Op::InvestmentSubmit(false),
                            ));
                            format!("Seat {} | Place trade goods ({total}/5)", seat + 1)
                        }
                        ResolutionChoice::PoliticalStability { .. } => {
                            rows.push(row(
                                "Play Political Stability and retain strategy cards",
                                Op::DirectivePlace(true),
                            ));
                            rows.push(row(
                                "Return strategy cards normally",
                                Op::DirectivePlace(false),
                            ));
                            format!("Seat {} | Status phase", seat + 1)
                        }
                        ResolutionChoice::ReactionSabotage { actor, effect, .. } => {
                            for card in game.players[seat]
                                .actions
                                .iter()
                                .filter(|c| c.name == "Sabotage")
                            {
                                rows.push(row(
                                    format!("Play Sabotage ({})", card.alias),
                                    Op::Sabotage(Some(card.alias.clone())),
                                ));
                            }
                            rows.push(row("Allow the card", Op::Sabotage(None)));
                            format!(
                                "Seat {} | Cancel {} played by seat {}",
                                seat + 1,
                                effect.name(),
                                actor + 1
                            )
                        }
                        ResolutionChoice::Summit { .. } => {
                            rows.push(row("Play Summit", Op::DirectivePlace(true)));
                            rows.push(row("Keep Summit", Op::DirectivePlace(false)));
                            format!("Seat {} | Start of strategy phase", seat + 1)
                        }
                        ResolutionChoice::CrisisComplete { .. } => {
                            rows.push(row("Finish Galactic Crisis Pact", Op::DirectivePlace(true)));
                            "Galactic Crisis Pact".into()
                        }
                        ResolutionChoice::EmpyreanAgent { target, .. } => {
                            rows.push(row("Exhaust Acamar", Op::DirectivePlace(true)));
                            rows.push(row("Decline", Op::DirectivePlace(false)));
                            format!("Seat {} | Acamar for seat {}", seat + 1, target + 1)
                        }
                        ResolutionChoice::WormholeCleanup { .. } => {
                            rows.push(row("Resolve ship destruction", Op::DirectivePlace(true)));
                            format!("Wormhole Research | Resolve remaining effect")
                        }
                        ResolutionChoice::ImperialArbiter { .. } => {
                            for &own in game.turns.cards(seat).unwrap_or_default() {
                                for other in 0..game.players.len() {
                                    if other == seat {
                                        continue;
                                    }
                                    for &theirs in game.turns.cards(other).unwrap_or_default() {
                                        rows.push(row(
                                            format!(
                                                "Swap strategy {own} for {theirs} with seat {}",
                                                other + 1
                                            ),
                                            Op::DirectiveSwap(own, other, theirs),
                                        ));
                                    }
                                }
                            }
                            rows.push(row("Keep Imperial Arbiter", Op::DirectiveDecline));
                            format!("Seat {} | Imperial Arbiter", seat + 1)
                        }
                        ResolutionChoice::MinisterWar { .. } => {
                            for (&system, _) in state
                                .tokens
                                .iter()
                                .filter(|(_, tokens)| tokens.contains(&seat))
                            {
                                rows.push(row(
                                    format!(
                                        "Discard Minister of War and remove token at {}, {}",
                                        system.q, system.r
                                    ),
                                    Op::DirectiveSystem(system),
                                ));
                            }
                            rows.push(row(
                                "Keep Minister of War and end turn",
                                Op::DirectiveDecline,
                            ));
                            format!("Seat {} | Minister of War", seat + 1)
                        }
                        ResolutionChoice::InsiderInformation { cards, .. } => {
                            for card in cards {
                                rows.push(row(card.name.clone(), Op::ReadOnly));
                            }
                            rows.push(row("Close private view", Op::DirectivePlace(true)));
                            format!("Seat {} | Insider Information", seat + 1)
                        }
                    }
                } else {
                    "Agenda directive".into()
                }
            }
            Mode::PeaceAccords => {
                if let Some(seat) = game.pending_peace_accords() {
                    for (system, planet) in game.peace_accords_targets(state, board, seat) {
                        rows.push(row(
                            format!("Gain control of {planet}"),
                            Op::PeaceAccords(Some((system, planet))),
                        ));
                    }
                    rows.push(row("Decline Peace Accords", Op::PeaceAccords(None)));
                    format!("Seat {} | Peace Accords", seat + 1)
                } else {
                    "Peace Accords".into()
                }
            }
            Mode::TurnNote => {
                if let Some((kind, holder, owner)) = game.pending_turn_note() {
                    match kind {
                        ti4_core::promissory::Kind::MilitarySupport => {
                            for (system, planet) in game.military_support_planets(state, holder) {
                                rows.push(row(
                                    format!("Place 2 infantry on {planet}"),
                                    Op::TurnNote(true, Some((system, planet)), None),
                                ));
                            }
                            rows.push(row(
                                "Play without placing infantry",
                                Op::TurnNote(true, None, None),
                            ));
                        }
                        ti4_core::promissory::Kind::SpyNet => {
                            for (index, card) in game.players[owner].actions.iter().enumerate() {
                                rows.push(row(
                                    card.name.clone(),
                                    Op::TurnNote(true, None, Some(index)),
                                ));
                            }
                        }
                        _ => (),
                    }
                    rows.push(row("Keep the note", Op::TurnNote(false, None, None)));
                    format!("Seat {} | {}", holder + 1, kind.name())
                } else {
                    "Start of turn".into()
                }
            }
            Mode::PoliticalSecret => {
                if let Some((_, holder, owner)) = game.pending_political_secret() {
                    rows.push(row("Play Political Secret", Op::PoliticalSecret(true)));
                    rows.push(row("Keep the note", Op::PoliticalSecret(false)));
                    format!(
                        "Seat {} | Prevent {} from voting",
                        holder + 1,
                        game.players[owner].faction
                    )
                } else {
                    "Political Secret".into()
                }
            }
            Mode::Freelancers => {
                if let Some(offer) = game.exploration.pending.front() {
                    for kind in [
                        Kind::Carrier,
                        Kind::Cruiser,
                        Kind::Destroyer,
                        Kind::Dreadnought,
                        Kind::Fighter,
                        Kind::Infantry,
                        Kind::Mech,
                        Kind::Flagship,
                        Kind::WarSun,
                    ] {
                        rows.push(row(
                            format!("{} {kind:?}", mark(self.form.unit == Some(kind))),
                            Op::Unit(kind),
                        ));
                    }
                    for ((h, p), &owner) in &state.planet_owners {
                        if *h == offer.system && owner == offer.seat {
                            rows.push(row(
                                format!(
                                    "{} Ground: {p}",
                                    mark(self.form.production.planet.as_ref() == Some(p))
                                ),
                                Op::Ground(p.clone()),
                            ));
                        }
                    }
                    rows.push(row(
                        format!("{} Pay with influence", mark(self.form.influence)),
                        Op::Influence,
                    ));
                    self.payment_rows(
                        &mut rows,
                        game,
                        state,
                        offer.seat,
                        if self.form.influence { 5 } else { 0 },
                    );
                }
                "Freelancers | Produce one unit".into()
            }
            Mode::Psychoarchaeology => {
                let seat = game.turns.active();
                for (system, planet) in game.psychoarchaeology_planets(state, seat) {
                    rows.push(row(
                        format!("Exhaust {planet} for 1 trade good"),
                        Op::Psychoarchaeology(system, planet),
                    ));
                }
                format!("Seat {} | Psychoarchaeology", seat + 1)
            }
            Mode::Fragments => {
                let seat = game.turns.active();
                if let Some(cards) = game.exploration.fragments.get(&seat) {
                    for (i, card) in cards.iter().enumerate() {
                        rows.push(row(
                            format!(
                                "{} {} ({})",
                                mark(self.form.fragments.contains(&i)),
                                card.name,
                                card.trait_name
                            ),
                            Op::Fragment(i),
                        ));
                    }
                }
                format!("Seat {} | Purge three fragments", seat + 1)
            }
            Mode::TradePartners => {
                for (seat, player) in game.players.iter().enumerate() {
                    if game.can_trade(state, board, seat) {
                        rows.push(row(player.faction.clone(), Op::TradePartner(seat)));
                    }
                }
                "Choose a trading partner".into()
            }
            Mode::AgendaTradeActors => {
                for (seat, player) in game.players.iter().enumerate() {
                    if (0..game.players.len()).any(|p| game.can_trade_as(state, board, seat, p)) {
                        rows.push(row(player.faction.clone(), Op::AgendaTradeActor(seat)));
                    }
                }
                "Choose the first player for an agenda transaction".into()
            }
            Mode::AgendaTradePartners(actor) => {
                for (partner, player) in game.players.iter().enumerate() {
                    if game.can_trade_as(state, board, *actor, partner) {
                        rows.push(row(
                            player.faction.clone(),
                            Op::AgendaTradePartner(*actor, partner),
                        ));
                    }
                }
                "Choose a trading partner".into()
            }
            Mode::Trade => {
                let offer = &self.form.trade;
                let a = offer.initiator.unwrap_or_else(|| game.turns.active());
                let b = offer.partner;
                for (i, label, n) in [
                    (0, "Give trade goods", offer.give_goods),
                    (1, "Give commodities", u16::from(offer.give_commodities)),
                    (2, "Receive trade goods", offer.take_goods),
                    (3, "Receive commodities", u16::from(offer.take_commodities)),
                ] {
                    rows.push(row(format!("{label} + ({n})"), Op::TradeAmount(i, 1)));
                    rows.push(row(format!("{label} - ({n})"), Op::TradeAmount(i, -1)));
                }
                if game.players[a].faction == "hacan" || game.players[b].faction == "hacan" {
                    for (give, seat, selected) in
                        [(true, a, &offer.give_cards), (false, b, &offer.take_cards)]
                    {
                        for (i, card) in game.players[seat].actions.iter().enumerate() {
                            rows.push(row(
                                format!(
                                    "{} {}: {}",
                                    mark(selected.contains(&i)),
                                    if give { "Give" } else { "Receive" },
                                    card.name
                                ),
                                Op::TradeCard(give, i),
                            ));
                        }
                    }
                }
                for (give, seat, selected) in
                    [(true, a, &offer.give_notes), (false, b, &offer.take_notes)]
                {
                    for (i, note) in game.notes.iter().enumerate() {
                        if note.holder == seat && !note.in_play && note.kind.available() {
                            rows.push(row(
                                format!(
                                    "{} {}: {} ({})",
                                    mark(selected.contains(&i)),
                                    if give { "Give" } else { "Receive" },
                                    note.kind.name(),
                                    game.players[note.owner].faction
                                ),
                                Op::TradeNote(give, i),
                            ));
                        }
                    }
                }
                for (give, seat, selected) in [
                    (true, a, &offer.give_fragments),
                    (false, b, &offer.take_fragments),
                ] {
                    if let Some(cards) = game.exploration.fragments.get(&seat) {
                        for (i, card) in cards.iter().enumerate() {
                            rows.push(row(
                                format!(
                                    "{} {} fragment: {}",
                                    mark(selected.contains(&i)),
                                    if give { "Give" } else { "Receive" },
                                    card.trait_name
                                ),
                                Op::TradeFragment(give, i),
                            ));
                        }
                    }
                }
                format!(
                    "Trade with {} | Enter to confirm both sides",
                    game.players[b].faction
                )
            }
            Mode::Components => {
                let seat = game.turns.active();
                if game.relic_ready(seat, "emelpar") && game.reinforcements(state, seat) > 0 {
                    rows.push(row(
                        format!(
                            "Use Scepter of Emelpar for next strategy token: {}",
                            if game.scepter_requested(seat) {
                                "On"
                            } else {
                                "Off"
                            }
                        ),
                        Op::Scepter(seat, !game.scepter_requested(seat)),
                    ));
                }
                for (index, note) in game.notes.iter().enumerate() {
                    if game.can_play_promise_of_protection(state, index) {
                        rows.push(row(
                            format!(
                                "Promise of Protection ({})",
                                game.players[note.owner].faction
                            ),
                            Op::PlayPromiseOfProtection(index),
                        ));
                    }
                    if game.can_play_trade_convoys(state, index) {
                        rows.push(row(
                            format!("Trade Convoys ({})", game.players[note.owner].faction),
                            Op::PlayTradeConvoys(index),
                        ));
                    }
                    if !game.terraform_targets(state, board, index).is_empty() {
                        rows.push(row(
                            format!("Terraform ({})", game.players[note.owner].faction),
                            Op::OpenTerraform(index),
                        ));
                    }
                }
                if game.players[seat].faction == "sol" && game.can_spend_strategy_token(state, seat)
                {
                    rows.push(row("Orbital Drop", Op::Component("orbital".into())));
                }
                if game.can_use_titans_hero(state, seat) {
                    rows.push(row(
                        "Ul the Progenitor",
                        Op::Component("titans_hero".into()),
                    ));
                }
                if game.can_use_relocation_hero(state, seat, "l1z1x") {
                    rows.push(row("The Helmsman", Op::Component("l1z1x_hero".into())));
                }
                if game.can_use_relocation_hero(state, seat, "argent") {
                    rows.push(row("Helix Protocol", Op::Component("argent_hero".into())));
                }
                if game.can_use_arborec_hero(state, seat) {
                    rows.push(row(
                        "Ultrasonic Emitter",
                        Op::Component("arborec_hero".into()),
                    ));
                }
                if game.can_use_muaat_agent(state, seat) {
                    rows.push(row("Umbat", Op::Component("muaat_agent".into())));
                }
                if game.can_use_sol_hero(state, seat) {
                    rows.push(row("Federation Hero", Op::Component("sol_hero".into())));
                }
                if game.can_use_nomad_hero(state, seat) {
                    rows.push(row("Sole Survivor", Op::Component("nomad_hero".into())));
                }
                if game.can_use_letnev_hero(state, seat) {
                    rows.push(row("Void Revenant", Op::Component("letnev_hero".into())));
                }
                if game.can_use_empyrean_hero(state, seat) {
                    rows.push(row(
                        "One with the Void",
                        Op::Component("empyrean_hero".into()),
                    ));
                }
                if game.can_use_jolnar_hero(state, seat) {
                    rows.push(row("Genetic Memory", Op::Component("jolnar_hero".into())));
                }
                if game.can_use_nekro_hero(state, seat) {
                    rows.push(row(
                        "Polymorphic Algorithm",
                        Op::Component("nekro_hero".into()),
                    ));
                }
                if game.can_use_yssaril_hero(state, seat) {
                    rows.push(row("Guild of Spies", Op::Component("yssaril_hero".into())));
                }
                if game.can_use_keleres_harka_hero(state, seat) {
                    rows.push(row(
                        "Erwan's Covenant",
                        Op::Component("keleres_harka".into()),
                    ));
                }
                if game.can_use_naalu_hero(state, seat) {
                    rows.push(row("The Oracle", Op::Component("naalu_hero".into())));
                }
                if game.can_use_winnu_hero(state, seat) {
                    rows.push(row("Reclamation", Op::Component("winnu_hero".into())));
                }
                if game.can_use_saar_hero(state, board, seat) {
                    rows.push(row(
                        "Captain of the First Fleet",
                        Op::Component("saar_hero".into()),
                    ));
                }
                if game.players[seat].faction == "muaat"
                    && game.can_spend_strategy_token(state, seat)
                    && game.can_use_faction_ability(seat)
                {
                    rows.push(row("Star Forge", Op::Component("forge".into())));
                }
                if game.players[seat].faction == "yssaril" && !game.players[seat].actions.is_empty()
                {
                    rows.push(row("Stall Tactics", Op::Component("stall".into())));
                }
                if game.players[seat].faction == "naaz"
                    && game
                        .exploration
                        .fragments
                        .get(&seat)
                        .is_some_and(|f| !f.is_empty())
                {
                    rows.push(row("Fabrication", Op::Component("fabrication".into())));
                }
                for alias in game.relic_actions(state, board, seat) {
                    let name = game.players[seat]
                        .relics
                        .iter()
                        .find(|c| c.alias == alias)
                        .map_or(alias.as_str(), |c| c.name.as_str());
                    rows.push(row(name, Op::Component(format!("relic:{alias}"))));
                }
                for card in game.players[seat]
                    .actions
                    .iter()
                    .filter(|_| game.can_play_actions(seat))
                {
                    if card.is_component_action() {
                        rows.push(row(card.name.clone(), Op::Component(card.alias.clone())));
                    }
                }
                format!("Seat {} | Component actions", seat + 1)
            }
            Mode::Terraform(index) => {
                for (system, planet) in game.terraform_targets(state, board, *index) {
                    rows.push(row(
                        format!(
                            "{} {planet}",
                            mark(
                                self.form.system == Some(system)
                                    && self.form.production.planet.as_ref() == Some(&planet)
                            )
                        ),
                        Op::TerraformTarget(system, planet),
                    ));
                }
                "Terraform | Choose a controlled non-home planet".into()
            }
            Mode::Component(id) => {
                let seat = game.turns.active();
                if game.players[seat].actions.iter().any(|c| {
                    c.alias == *id
                        && matches!(c.name.as_str(), "Focused Research" | "Divert Funding")
                }) {
                    self.tears_rows(&mut rows, game, seat);
                }
                match id.as_str() {
                    "titans_hero" => {
                        rows.push(row("Attach Ul to Elysium and ready it", Op::Submit))
                    }
                    "l1z1x_hero" | "argent_hero" => {
                        let helmsman = id == "l1z1x_hero";
                        for (i, m) in self.form.relocations.iter().enumerate() {
                            rows.push(row(
                                format!(
                                    "Remove ship #{} to {},{}",
                                    m.ship, m.destination.q, m.destination.r
                                ),
                                Op::RemoveRelocation(i),
                            ));
                        }
                        if let Some(target) = self.form.system {
                            rows.push(row(
                                if helmsman {
                                    "Change destination and clear fleet"
                                } else {
                                    "Choose another destination"
                                },
                                Op::ResetRelocationTarget,
                            ));
                            if let Some(ship) = self.form.relocation_ship {
                                let origin = match state.units[&ship].location {
                                    ti4_core::tactical::Location::Space(h) => h,
                                    _ => unreachable!(),
                                };
                                for u in state.units.values().filter(|u| u.owner == seat && matches!(u.kind, Kind::Fighter | Kind::Infantry | Kind::Mech)
                                    && matches!(&u.location, ti4_core::tactical::Location::Space(h) | ti4_core::tactical::Location::Planet { system: h, .. } if *h == origin)
                                    && u.id != ship && !self.form.relocations.iter().any(|m| m.ship == u.id || m.passengers.contains(&u.id))) {
                                    rows.push(row(format!("{} Carry {:?} #{}", mark(self.form.units.contains(&u.id)), u.kind, u.id), Op::RelocationPassenger(u.id)));
                                }
                                rows.push(row(
                                    format!("Add ship #{ship} to {},{}", target.q, target.r),
                                    Op::AddRelocation,
                                ));
                            } else {
                                for u in state.units.values().filter(|u| u.owner == seat && u.kind.is_ship()
                                    && (!helmsman || matches!(u.kind, Kind::Flagship | Kind::Dreadnought))
                                    && matches!(u.location, ti4_core::tactical::Location::Space(h) if h != target)
                                    && !self.form.relocations.iter().any(|m| m.ship == u.id || m.passengers.contains(&u.id))) {
                                    rows.push(row(format!("Move {:?} #{}", u.kind, u.id), Op::RelocationShip(u.id)));
                                }
                            }
                        } else {
                            for tile in board.tiles().filter(|t| {
                                game.can_relocate_to(state, board, seat, t.position, !helmsman)
                            }) {
                                rows.push(row(
                                    format!(
                                        "Destination {} ({},{})",
                                        tile.id, tile.position.q, tile.position.r
                                    ),
                                    Op::RelocationTarget(tile.position),
                                ));
                            }
                        }
                        if (!helmsman || self.form.system.is_some())
                            && self.form.relocation_ship.is_none()
                        {
                            rows.push(row("Resolve movement and purge hero", Op::Submit));
                        }
                    }
                    "keleres_harka" => {
                        rows.push(row("Draw three component action cards", Op::Submit))
                    }
                    "naalu_hero" => rows.push(row(
                        "Request a promissory note from each other player",
                        Op::Submit,
                    )),
                    "winnu_hero" => {
                        for card in 1..=8 {
                            rows.push(row(
                                format!(
                                    "{} {}",
                                    mark(self.form.winnu_card == Some(card)),
                                    strategy_name(card)
                                ),
                                Op::WinnuCard(card),
                            ));
                        }
                        for (other, player) in
                            game.players.iter().enumerate().filter(|(s, _)| *s != seat)
                        {
                            rows.push(row(
                                format!(
                                    "{} Invite {}",
                                    mark(self.form.free.contains(&other)),
                                    player.faction
                                ),
                                Op::Free(other),
                            ));
                        }
                        if self.form.winnu_card.is_some() {
                            rows.push(row("Resolve strategy primary", Op::Submit));
                        }
                    }
                    "yssaril_hero" => {
                        rows.push(row("Each other player shows one action card", Op::Submit))
                    }
                    "nekro_hero" => {
                        for (h, p) in game.nekro_hero_planets(state, seat) {
                            rows.push(row(
                                format!(
                                    "{} Specialty planet {p}",
                                    mark(
                                        self.form.system == Some(h)
                                            && self.form.production.planet.as_ref() == Some(&p)
                                    )
                                ),
                                Op::NekroPlanet(h, p),
                            ));
                        }
                        if let Some(key) = self.form.system.zip(self.form.production.planet.clone())
                        {
                            for tech in state.technologies_for_specialty(seat, &key) {
                                rows.push(row(
                                    format!(
                                        "{} Gain {}",
                                        mark(self.form.tech.as_ref() == Some(&tech)),
                                        state.technology.catalog.cards[&tech].name
                                    ),
                                    Op::NekroTech(tech),
                                ));
                            }
                            rows.push(row(
                                "Destroy opposing units, gain goods and purge hero",
                                Op::Submit,
                            ));
                        }
                    }
                    "jolnar_hero" => {
                        for (i, (from, to)) in self.form.technology_swaps.iter().enumerate() {
                            rows.push(row(
                                format!("Remove replacement {from} -> {to}"),
                                Op::RemoveSwap(i),
                            ));
                        }
                        if let Some(from) = &self.form.swap_from {
                            for to in state.technology_swap_targets(seat, from) {
                                if !self
                                    .form
                                    .technology_swaps
                                    .iter()
                                    .any(|(_, chosen)| chosen == &to)
                                {
                                    let name = &state.technology.catalog.cards[&to].name;
                                    rows.push(row(
                                        format!("Replace {from} with {name}"),
                                        Op::SwapTo(to),
                                    ));
                                }
                            }
                            rows.push(row("Choose another technology", Op::CancelSwap));
                        } else if let Some(owned) = state.technology.owned.get(&seat) {
                            for from in owned {
                                if !self
                                    .form
                                    .technology_swaps
                                    .iter()
                                    .any(|(chosen, _)| chosen == from)
                                    && !state.technology_swap_targets(seat, from).is_empty()
                                {
                                    rows.push(row(
                                        format!(
                                            "Select technology to replace: {}",
                                            state.technology.catalog.cards[from].name
                                        ),
                                        Op::SwapFrom(from.clone()),
                                    ));
                                }
                            }
                        }
                        rows.push(row("Confirm replacements and purge hero", Op::Submit));
                    }
                    "empyrean_hero" => {
                        rows.push(row(
                            "Place and explore frontier tokens, then purge the hero",
                            Op::Submit,
                        ));
                    }
                    "letnev_hero" => {
                        rows.push(row("Remove fleet limits for this round", Op::Submit));
                    }
                    "nomad_hero" => {
                        rows.push(row(
                            "Allow the flagship to leave activated systems this round",
                            Op::Submit,
                        ));
                    }
                    "saar_hero" => {
                        for h in game.saar_hero_targets(state, board, seat) {
                            let count = game.saar_hero_units(state, seat, h).len();
                            rows.push(row(
                                format!(
                                    "{} System {},{} | {count} enemy units",
                                    mark(self.form.system == Some(h)),
                                    h.q,
                                    h.r
                                ),
                                Op::System(h),
                            ));
                        }
                    }
                    "sol_hero" => {
                        rows.push(row(
                            "Remove your command tokens and purge Jace X",
                            Op::Submit,
                        ));
                    }
                    "muaat_agent" => {
                        rows.push(row("Exhaust Umbat and choose a player", Op::Submit))
                    }
                    "fabrication" => {
                        if let Some(fragments) = game.exploration.fragments.get(&seat) {
                            for (index, fragment) in fragments.iter().enumerate() {
                                rows.push(row(
                                    format!(
                                        "{} {} ({})",
                                        mark(self.form.fragments.contains(&index)),
                                        fragment.name,
                                        fragment.trait_name
                                    ),
                                    Op::Fragment(index),
                                ));
                            }
                        }
                        if self.form.fragments.len() == 1 {
                            for (i, (name, count)) in [
                                ("Tactical", self.form.allocation.tactical),
                                ("Fleet", self.form.allocation.fleet),
                                ("Strategy", self.form.allocation.strategic),
                            ]
                            .iter()
                            .enumerate()
                            {
                                rows.push(row(
                                    format!("{} Command pool: {name}", mark(*count == 1)),
                                    Op::FabricationPool(i),
                                ));
                            }
                        }
                    }
                    "stall" => {
                        for card in &game.players[seat].actions {
                            rows.push(row(
                                format!(
                                    "{} Discard {}",
                                    mark(self.form.discard.contains(&card.alias)),
                                    card.name
                                ),
                                Op::Discard(card.alias.clone()),
                            ));
                        }
                        rows.push(row(
                            format!("{} No mech deployment", mark(self.form.system.is_none())),
                            Op::NoDeployment,
                        ));
                        for ((h, p), &owner) in &state.planet_owners {
                            if owner == seat
                                && !state
                                    .planet_info
                                    .get(&(*h, p.clone()))
                                    .is_some_and(|i| i.blocked)
                            {
                                rows.push(row(
                                    format!(
                                        "{} Deploy mech on {p}",
                                        mark(
                                            self.form.system == Some(*h)
                                                && self.form.production.planet.as_ref() == Some(p)
                                        )
                                    ),
                                    Op::GroundAt(*h, p.clone()),
                                ));
                            }
                        }
                    }
                    "orbital" => {
                        for ((h, p), &owner) in &state.planet_owners {
                            if owner == seat {
                                rows.push(row(
                                    format!(
                                        "{} {p}",
                                        mark(
                                            self.form.system == Some(*h)
                                                && self.form.production.planet.as_ref() == Some(p)
                                        )
                                    ),
                                    Op::GroundAt(*h, p.clone()),
                                ));
                            }
                        }
                    }
                    "forge" => {
                        for u in state
                            .units
                            .values()
                            .filter(|u| u.owner == seat && u.kind == Kind::WarSun)
                        {
                            if let ti4_core::tactical::Location::Space(h) = u.location {
                                rows.push(row(
                                    format!(
                                        "{} System {},{}",
                                        mark(self.form.system == Some(h)),
                                        h.q,
                                        h.r
                                    ),
                                    Op::System(h),
                                ));
                            }
                        }
                        for kind in [Kind::Destroyer, Kind::Fighter] {
                            rows.push(row(
                                format!("{} {kind:?}", mark(self.form.unit == Some(kind))),
                                Op::Forge(kind),
                            ));
                        }
                    }
                    _ => {
                        let name = game.players[seat]
                            .actions
                            .iter()
                            .find(|c| &c.alias == id)
                            .map(|c| c.name.as_str());
                        if matches!(name, Some("Ancient Burial Sites" | "Insubordination")) {
                            for (other, player) in game.players.iter().enumerate() {
                                if name == Some("Insubordination") && other == seat {
                                    continue;
                                }
                                rows.push(row(
                                    format!(
                                        "{} {}",
                                        mark(self.form.speaker == Some(other)),
                                        player.faction
                                    ),
                                    Op::Speaker(other),
                                ));
                            }
                        } else if name == Some("Reactor Meltdown") {
                            for u in state.units.values().filter(|u| u.kind == Kind::SpaceDock) {
                                let system = match u.location {
                                    ti4_core::tactical::Location::Space(h)
                                    | ti4_core::tactical::Location::Planet { system: h, .. } => {
                                        Some(h)
                                    }
                                    _ => None,
                                };
                                if system.is_some_and(|h| !board.is_home_system(h)) {
                                    rows.push(row(
                                        format!(
                                            "{} {} space dock #{}",
                                            mark(self.form.units.contains(&u.id)),
                                            game.players[u.owner].faction,
                                            u.id
                                        ),
                                        Op::UnitId(u.id),
                                    ));
                                }
                            }
                        } else if name == Some("Tactical Bombardment") {
                            let systems: std::collections::BTreeSet<_> = state
                                .units
                                .values()
                                .filter(|u| {
                                    u.owner == seat
                                        && state
                                            .production
                                            .profiles
                                            .get(&(seat, u.kind))
                                            .is_some_and(|p| p.bombardment.is_some())
                                })
                                .filter_map(|u| match u.location {
                                    ti4_core::tactical::Location::Space(h) => Some(h),
                                    _ => None,
                                })
                                .collect();
                            for h in systems {
                                rows.push(row(
                                    format!(
                                        "{} System {},{}",
                                        mark(self.form.system == Some(h)),
                                        h.q,
                                        h.r
                                    ),
                                    Op::System(h),
                                ));
                            }
                        } else if matches!(name, Some("Uprising" | "Unstable Planet")) {
                            for (key, &owner) in &state.planet_owners {
                                let eligible = if name == Some("Uprising") {
                                    owner != seat
                                        && !board.is_home_system(key.0)
                                        && !state
                                            .production
                                            .exhausted
                                            .contains(&(owner, key.1.clone()))
                                } else {
                                    state
                                        .planet_info
                                        .get(key)
                                        .and_then(|p| p.trait_name.as_deref())
                                        .is_some_and(|t| {
                                            t.split(',').any(|v| v.trim() == "HAZARDOUS")
                                        })
                                };
                                if eligible {
                                    rows.push(row(
                                        format!(
                                            "{} {}",
                                            mark(
                                                self.form.system == Some(key.0)
                                                    && self.form.production.planet.as_ref()
                                                        == Some(&key.1)
                                            ),
                                            key.1
                                        ),
                                        Op::GroundAt(key.0, key.1.clone()),
                                    ));
                                }
                            }
                            if name == Some("Unstable Planet") {
                                for u in state.units.values().filter(|u| u.kind == Kind::Infantry && matches!(&u.location, ti4_core::tactical::Location::Planet { system, planet } if Some(*system) == self.form.system && Some(planet) == self.form.production.planet.as_ref())) {
                                    rows.push(row(format!("{} Infantry #{}", mark(self.form.units.contains(&u.id)), u.id), Op::UnitId(u.id)));
                                }
                            }
                        } else if matches!(
                            name,
                            Some("Frontline Deployment" | "Mining Initiative" | "Cripple Defenses")
                        ) {
                            for (h, planets) in &state.planets {
                                for p in planets {
                                    if name != Some("Cripple Defenses")
                                        && state.planet_owners.get(&(*h, p.clone())) != Some(&seat)
                                    {
                                        continue;
                                    }
                                    rows.push(row(
                                        format!(
                                            "{} {p}",
                                            mark(
                                                self.form.system == Some(*h)
                                                    && self.form.production.planet.as_ref()
                                                        == Some(p)
                                            )
                                        ),
                                        Op::GroundAt(*h, p.clone()),
                                    ));
                                }
                            }
                        } else if name == Some("Forward Supply Base") {
                            for (other, player) in
                                game.players.iter().enumerate().filter(|(s, _)| *s != seat)
                            {
                                rows.push(row(
                                    format!(
                                        "{} {}",
                                        mark(self.form.speaker == Some(other)),
                                        player.faction
                                    ),
                                    Op::Speaker(other),
                                ));
                            }
                        } else if name == Some("Signal Jamming") {
                            for h in game.signal_jamming_systems(state, board, seat) {
                                rows.push(row(
                                    format!(
                                        "{} System {},{}",
                                        mark(self.form.system == Some(h)),
                                        h.q,
                                        h.r
                                    ),
                                    Op::System(h),
                                ));
                            }
                            for (other, player) in
                                game.players.iter().enumerate().filter(|(s, _)| *s != seat)
                            {
                                rows.push(row(
                                    format!(
                                        "{} {}",
                                        mark(self.form.speaker == Some(other)),
                                        player.faction
                                    ),
                                    Op::Speaker(other),
                                ));
                            }
                        } else if matches!(name, Some("Unexpected Action" | "Ghost Ship")) {
                            for tile in board.tiles() {
                                let h = tile.position;
                                let eligible = if name == Some("Unexpected Action") {
                                    state.tokens.get(&h).is_some_and(|s| s.contains(&seat))
                                } else {
                                    !board.is_home_system(h)
                                        && state
                                            .terrain
                                            .get(&h)
                                            .is_some_and(|t| !t.wormholes.is_empty())
                                        && !state.units.values().any(|u| {
                                            u.owner != seat
                                                && u.kind.is_ship()
                                                && u.location
                                                    == ti4_core::tactical::Location::Space(h)
                                        })
                                };
                                if eligible {
                                    rows.push(row(
                                        format!(
                                            "{} System {},{}",
                                            mark(self.form.system == Some(h)),
                                            h.q,
                                            h.r
                                        ),
                                        Op::System(h),
                                    ));
                                }
                            }
                        } else if name == Some("War Effort") {
                            let systems: std::collections::BTreeSet<_> = state
                                .units
                                .values()
                                .filter(|u| u.owner == seat && u.kind.is_ship())
                                .filter_map(|u| match u.location {
                                    ti4_core::tactical::Location::Space(h) => Some(h),
                                    _ => None,
                                })
                                .collect();
                            for h in systems {
                                rows.push(row(
                                    format!(
                                        "{} System {},{}",
                                        mark(self.form.system == Some(h)),
                                        h.q,
                                        h.r
                                    ),
                                    Op::System(h),
                                ));
                            }
                        } else if name == Some("Archaeological Expedition") {
                            for trait_name in game.expedition_traits(state, seat) {
                                rows.push(row(
                                    format!(
                                        "{} {trait_name}",
                                        mark(self.form.public.as_ref() == Some(&trait_name))
                                    ),
                                    Op::Public(trait_name),
                                ));
                            }
                        } else if name == Some("Exploration Probe") {
                            for h in game.probe_targets(state, board, seat) {
                                rows.push(row(
                                    format!(
                                        "{} Frontier {},{}",
                                        mark(self.form.system == Some(h)),
                                        h.q,
                                        h.r
                                    ),
                                    Op::System(h),
                                ));
                            }
                        } else if name == Some("Seize Artifact") {
                            for (other, player) in game.players.iter().enumerate() {
                                if game.are_neighbors(state, board, seat, other)
                                    && game
                                        .exploration
                                        .fragments
                                        .get(&other)
                                        .is_some_and(|f| !f.is_empty())
                                {
                                    rows.push(row(
                                        format!(
                                            "{} {}",
                                            mark(self.form.speaker == Some(other)),
                                            player.faction
                                        ),
                                        Op::Speaker(other),
                                    ));
                                }
                            }
                            if let Some(fragments) = self
                                .form
                                .speaker
                                .and_then(|s| game.exploration.fragments.get(&s))
                            {
                                for (i, fragment) in fragments.iter().enumerate() {
                                    rows.push(row(
                                        format!(
                                            "{} {}",
                                            mark(self.form.fragments.contains(&i)),
                                            fragment.name
                                        ),
                                        Op::Fragment(i),
                                    ));
                                }
                            }
                        } else if name == Some("Repeal Law") {
                            for law in &game.agenda.laws {
                                rows.push(row(
                                    format!(
                                        "{} {}",
                                        mark(self.form.public.as_ref() == Some(&law.card.alias)),
                                        law.card.name
                                    ),
                                    Op::Public(law.card.alias.clone()),
                                ));
                            }
                        } else if name == Some("Spy") {
                            for (other, player) in game
                                .players
                                .iter()
                                .enumerate()
                                .filter(|(s, p)| *s != seat && !p.actions.is_empty())
                            {
                                rows.push(row(
                                    format!(
                                        "{} {}",
                                        mark(self.form.speaker == Some(other)),
                                        player.faction
                                    ),
                                    Op::Speaker(other),
                                ));
                            }
                        } else if name == Some("Lucky Shot") {
                            for u in state.units.values().filter(|u| {
                                matches!(
                                    u.kind,
                                    Kind::Dreadnought | Kind::Cruiser | Kind::Destroyer
                                )
                            }) {
                                if let ti4_core::tactical::Location::Space(h) = u.location {
                                    if state
                                        .planet_owners
                                        .iter()
                                        .any(|((system, _), &owner)| *system == h && owner == seat)
                                    {
                                        rows.push(row(
                                            format!(
                                                "{} {:?} #{}",
                                                mark(self.form.units.contains(&u.id)),
                                                u.kind,
                                                u.id
                                            ),
                                            Op::UnitId(u.id),
                                        ));
                                    }
                                }
                            }
                        } else if name == Some("Plague") {
                            for ((h, p), &owner) in &state.planet_owners {
                                if owner != seat {
                                    rows.push(row(
                                        format!(
                                            "{} {p}",
                                            mark(
                                                self.form.system == Some(*h)
                                                    && self.form.production.planet.as_ref()
                                                        == Some(p)
                                            )
                                        ),
                                        Op::GroundAt(*h, p.clone()),
                                    ));
                                }
                            }
                        } else if name == Some("Scuttle") {
                            for unit in state.units.values().filter(|u| {
                                u.owner == seat
                                    && u.kind.is_ship()
                                    && u.kind != Kind::Fighter
                                    && matches!(u.location, ti4_core::tactical::Location::Space(_))
                            }) {
                                rows.push(row(
                                    format!(
                                        "{} {:?} #{}",
                                        mark(self.form.units.contains(&unit.id)),
                                        unit.kind,
                                        unit.id
                                    ),
                                    Op::UnitId(unit.id),
                                ));
                            }
                        } else if name == Some("Impersonation") {
                            self.payment_rows(&mut rows, game, state, seat, 5);
                        } else if name == Some("Divert Funding") {
                            if let Some(from) = &self.form.swap_from {
                                rows.push(row(
                                    format!(
                                        "Return: {}",
                                        state.technology.catalog.cards[from].name
                                    ),
                                    Op::CancelSwap,
                                ));
                                if let Some(tech) = &self.form.tech {
                                    rows.push(row(
                                        format!("Research: {tech}"),
                                        Op::Tech(tech.clone()),
                                    ));
                                    for (key, &owner) in &state.planet_owners {
                                        if owner == seat
                                            && state.technology.specialties.contains_key(key)
                                        {
                                            rows.push(row(
                                                format!(
                                                    "{} Specialty {}",
                                                    mark(self.form.specialties.contains(&key.1)),
                                                    key.1
                                                ),
                                                Op::Specialty(key.1.clone()),
                                            ));
                                        }
                                    }
                                    rows.push(row(
                                        format!(
                                            "{} AI Development Algorithm",
                                            mark(self.form.aida)
                                        ),
                                        Op::Aida,
                                    ));
                                } else {
                                    for c in state.technology.catalog.cards.values().filter(|c| {
                                        &c.alias != from
                                            && state.technology.available(seat, &c.alias)
                                    }) {
                                        rows.push(row(
                                            format!(
                                                "{} [{}]",
                                                c.alias,
                                                c.requirements.as_deref().unwrap_or("-")
                                            ),
                                            Op::Tech(c.alias.clone()),
                                        ));
                                    }
                                }
                            } else {
                                for from in state.divert_funding_returns(seat) {
                                    rows.push(row(
                                        format!(
                                            "Return: {}",
                                            state.technology.catalog.cards[&from].name
                                        ),
                                        Op::SwapFrom(from),
                                    ));
                                }
                            }
                        } else if name == Some("Focused Research") {
                            if game.xander_owner(seat, 1).is_some() {
                                rows.push(row(
                                    format!("Xander commodities + ({})", self.form.payment.xander),
                                    Op::Xander(0, 1),
                                ));
                                rows.push(row(
                                    format!("Xander commodities - ({})", self.form.payment.xander),
                                    Op::Xander(0, -1),
                                ));
                            }
                            if let Some(tech) = &self.form.tech {
                                rows.push(row(format!("Research: {tech}"), Op::Tech(tech.clone())));
                                for (key, &owner) in &state.planet_owners {
                                    if owner == seat
                                        && state.technology.specialties.contains_key(key)
                                    {
                                        rows.push(row(
                                            format!(
                                                "{} Specialty {}",
                                                mark(self.form.specialties.contains(&key.1)),
                                                key.1
                                            ),
                                            Op::Specialty(key.1.clone()),
                                        ));
                                    }
                                }
                                rows.push(row(
                                    format!("{} AI Development Algorithm", mark(self.form.aida)),
                                    Op::Aida,
                                ));
                            } else {
                                let mut cards: Vec<_> = state
                                    .technology
                                    .catalog
                                    .cards
                                    .values()
                                    .filter(|c| state.technology.available(seat, &c.alias))
                                    .collect();
                                cards.sort_by_key(|c| &c.alias);
                                for c in cards {
                                    rows.push(row(
                                        format!(
                                            "{} [{}]",
                                            c.alias,
                                            c.requirements.as_deref().unwrap_or("-")
                                        ),
                                        Op::Tech(c.alias.clone()),
                                    ));
                                }
                            }
                        } else if name == Some("Plagiarize") {
                            for tech in game.plagiarize_targets(state, board, seat) {
                                rows.push(row(
                                    format!(
                                        "{} Technology: {tech}",
                                        mark(self.form.tech.as_ref() == Some(&tech))
                                    ),
                                    Op::Tech(tech),
                                ));
                            }
                            for (key, &owner) in &state.planet_owners {
                                if owner == seat
                                    && !state.production.exhausted.contains(&(seat, key.1.clone()))
                                {
                                    let value =
                                        state.production.planet_value(seat, key, true).unwrap_or(0);
                                    rows.push(row(
                                        format!(
                                            "{} {} | {value} influence",
                                            mark(self.form.payment.planets.contains(&key.1)),
                                            key.1
                                        ),
                                        Op::PayPlanet(key.1.clone(), 0),
                                    ));
                                }
                            }
                            if state.technology.has(seat, "iihq")
                                && !state
                                    .production
                                    .exhausted
                                    .contains(&(seat, TacticalState::CUSTODIA.into()))
                            {
                                rows.push(row(
                                    format!(
                                        "{} Custodia Vigilia | 3 influence",
                                        mark(
                                            self.form
                                                .payment
                                                .planets
                                                .contains(TacticalState::CUSTODIA)
                                        )
                                    ),
                                    Op::PayPlanet(TacticalState::CUSTODIA.into(), 0),
                                ));
                            }
                            rows.push(row(
                                format!("Trade goods + ({})", self.form.payment.goods),
                                Op::Goods(0, 1),
                            ));
                            rows.push(row(
                                format!("Trade goods - ({})", self.form.payment.goods),
                                Op::Goods(0, -1),
                            ));
                        } else if name == Some("Refit Troops") {
                            for u in state
                                .units
                                .values()
                                .filter(|u| u.owner == seat && u.kind == Kind::Infantry)
                            {
                                rows.push(row(
                                    format!(
                                        "{} Infantry #{}",
                                        mark(self.form.units.contains(&u.id)),
                                        u.id
                                    ),
                                    Op::UnitId(u.id),
                                ));
                            }
                        }
                    }
                }
                let title = game.players[seat]
                    .actions
                    .iter()
                    .find(|c| &c.alias == id)
                    .map(|c| c.name.as_str())
                    .or_else(|| {
                        id.strip_prefix("relic:").and_then(|alias| {
                            game.players[seat]
                                .relics
                                .iter()
                                .find(|c| c.alias == alias)
                                .map(|c| c.name.as_str())
                        })
                    })
                    .unwrap_or(match id.as_str() {
                        "stall" => "Stall Tactics",
                        "orbital" => "Orbital Drop",
                        "forge" => "Star Forge",
                        "fabrication" => "Fabrication",
                        "sol_hero" => "Federation Hero",
                        "arborec_hero" => "Ultrasonic Emitter",
                        "muaat_agent" => "Umbat",
                        "titans_hero" => "Ul the Progenitor",
                        "l1z1x_hero" => "The Helmsman",
                        "argent_hero" => "Helix Protocol",
                        "nomad_hero" => "Sole Survivor",
                        "letnev_hero" => "Void Revenant",
                        "empyrean_hero" => "One with the Void",
                        "saar_hero" => "Captain of the First Fleet",
                        "jolnar_hero" => "Genetic Memory",
                        "nekro_hero" => "Polymorphic Algorithm",
                        "yssaril_hero" => "Guild of Spies",
                        "winnu_hero" => "Reclamation",
                        "naalu_hero" => "The Oracle",
                        "keleres_harka" => "Erwan's Covenant",
                        _ => id,
                    });
                format!("Component action | {title}")
            }
            Mode::Strategies => {
                let seat = game.turns.active();
                for &card in game.turns.cards(seat).unwrap_or(&[]) {
                    if !game.turns.used(seat, card) {
                        rows.push(row(strategy_name(card), Op::Start(card)));
                    }
                }
                format!("Seat {} | Play strategy", seat + 1)
            }
            Mode::Foresight => {
                if let Some((seat, origin)) = game.pending_foresight() {
                    for h in game.foresight_destinations(state, board, seat, origin) {
                        let name = board.get(h).map_or("", |t| t.id.as_str());
                        rows.push(row(
                            format!("Move ships to system {name} ({}, {})", h.q, h.r),
                            Op::Foresight(Some(h)),
                        ));
                    }
                    if game.relic_ready(seat, "emelpar") && game.reinforcements(state, seat) > 0 {
                        rows.push(row(
                            format!(
                                "Use Scepter of Emelpar: {}",
                                if game.scepter_requested(seat) {
                                    "On"
                                } else {
                                    "Off"
                                }
                            ),
                            Op::Scepter(seat, !game.scepter_requested(seat)),
                        ));
                    }
                    rows.push(row("Decline Foresight", Op::Foresight(None)));
                    format!("Seat {} | Foresight", seat + 1)
                } else {
                    "Foresight".into()
                }
            }
            Mode::Quash => {
                if let Some(seat) = game.pending_pressure() {
                    for target in game.pressure_targets(seat) {
                        rows.push(row(
                            format!("Play Diplomatic Pressure on seat {}", target + 1),
                            Op::Pressure(Some(target)),
                        ));
                    }
                    rows.push(row("Keep Diplomatic Pressure", Op::Pressure(None)));
                    return (format!("Seat {} | Diplomatic Pressure", seat + 1), rows);
                }
                if let Some(seat) = game.pending_veto() {
                    rows.push(row("Play Veto to reveal a new agenda", Op::Quash(true)));
                    rows.push(row("Keep Veto", Op::Quash(false)));
                    return (format!("Seat {} | Veto", seat + 1), rows);
                }
                let seat = game.pending_quash().unwrap_or(0);
                if game.relic_ready(seat, "emelpar") && game.reinforcements(state, seat) > 0 {
                    rows.push(row(
                        format!(
                            "Use Scepter of Emelpar: {}",
                            if game.scepter_requested(seat) {
                                "On"
                            } else {
                                "Off"
                            }
                        ),
                        Op::Scepter(seat, !game.scepter_requested(seat)),
                    ));
                }
                let name = game
                    .agenda
                    .session
                    .as_ref()
                    .map(|s| {
                        s.visible_card(self.agenda_viewer(game), game.speaker)
                            .name
                            .as_str()
                    })
                    .unwrap_or("");
                rows.push(row(
                    "Spend 1 strategy token to discard and reveal a new agenda",
                    Op::Quash(true),
                ));
                rows.push(row("Keep this agenda", Op::Quash(false)));
                format!("Seat {} | Quash | {name}", seat + 1)
            }
            Mode::GalacticThreat => {
                let seat = game.pending_galactic_threat().unwrap_or(0);
                for (id, label) in game.agenda_options(state) {
                    rows.push(row(format!("Predict {label}"), Op::Predict(Some(id))));
                }
                rows.push(row("Decline prediction", Op::Predict(None)));
                format!("Seat {} | Galactic Threat", seat + 1)
            }
            Mode::KeleresRider => {
                let seat = game.pending_keleres_rider().map_or(0, |(_, s)| s);
                for (id, label) in game.agenda_options(state) {
                    rows.push(row(
                        format!("Predict {label}"),
                        Op::PredictKeleres(Some(id)),
                    ));
                }
                rows.push(row("Keep Keleres Rider", Op::PredictKeleres(None)));
                format!("Seat {} | Keleres Rider", seat + 1)
            }
            Mode::Odlynn => {
                let seat = game.pending_odlynn().unwrap_or(0);
                for (id, label) in game.agenda_options(state) {
                    rows.push(row(format!("Predict {label}"), Op::PredictOdlynn(Some(id))));
                }
                rows.push(row("Keep Operation Archon", Op::PredictOdlynn(None)));
                format!("Seat {} | Operation Archon", seat + 1)
            }
            Mode::ActionRider(selected) => {
                let seat = game.pending_action_rider().unwrap_or(0);
                if let Some(alias) = selected {
                    if alias == "assassin" {
                        for (target, player) in game.players.iter().enumerate() {
                            rows.push(row(
                                format!("Prevent {} from voting", player.faction),
                                Op::PlayRider(alias.clone(), format!("player:{target}")),
                            ));
                        }
                    } else {
                        for (id, label) in game.agenda_options(state) {
                            rows.push(row(
                                format!("Predict {label}"),
                                Op::PlayRider(alias.clone(), id),
                            ));
                        }
                    }
                } else {
                    for alias in game.action_rider_cards(seat) {
                        let name = game.players[seat]
                            .actions
                            .iter()
                            .find(|c| c.alias == alias)
                            .map_or(alias.as_str(), |c| c.name.as_str());
                        rows.push(row(format!("Play {name}"), Op::ChooseRider(alias)));
                    }
                }
                rows.push(row("Pass on action cards", Op::PassRider));
                let title = if selected.as_deref() == Some("assassin") {
                    "Assassinate Representative"
                } else {
                    "Agenda action card"
                };
                format!("Seat {} | {title}", seat + 1)
            }
            Mode::Committee => {
                let owner = game.pending_committee().unwrap_or(0);
                for (seat, player) in game.players.iter().enumerate() {
                    rows.push(row(
                        format!("Elect {} ({})", seat + 1, player.faction),
                        Op::Committee(Some(seat)),
                    ));
                }
                rows.push(row("Keep Committee Formation", Op::Committee(None)));
                format!("Seat {} | Committee Formation", owner + 1)
            }
            Mode::Agenda => {
                let Some(session) = game.agenda.session.as_ref() else {
                    return ("Agenda".into(), rows);
                };
                let seat = game.agenda.current(game.speaker).unwrap_or(game.speaker);
                if session.cover.is_some() && self.human.is_none() && seat == game.speaker {
                    rows.push(row(
                        if self.form.private_agenda {
                            "Hide private agenda"
                        } else {
                            "Show private agenda to speaker"
                        },
                        Op::TogglePrivateAgenda,
                    ));
                }
                for (id, label) in game.agenda_options(state) {
                    if session.tied.is_empty() || session.tied.contains(&id) {
                        rows.push(row(
                            format!("{} {label}", mark(self.form.public.as_ref() == Some(&id))),
                            Op::AgendaOption(id),
                        ));
                    }
                }
                if session.tied.is_empty() && !game.agenda.single_vote() {
                    if session
                        .odlynn
                        .as_ref()
                        .is_some_and(|(owner, _)| *owner == seat)
                    {
                        let votes = self.form.odlynn_votes;
                        rows.push(row(
                            format!("Operation Archon votes + ({votes})"),
                            Op::OdlynnVotes(1),
                        ));
                        rows.push(row(
                            format!("Operation Archon votes - ({votes})"),
                            Op::OdlynnVotes(-1),
                        ));
                    }
                    let xxcha = game.can_use_commander(state, seat, "xxcha");
                    let hacan = game.can_use_commander(state, seat, "hacan");
                    for planet in state.payment_planets(seat) {
                        if !state.production.exhausted.contains(&(seat, planet.clone())) {
                            let influence =
                                state.payment_planet_value(seat, &planet, true).unwrap_or(0);
                            if influence > 0 || xxcha {
                                rows.push(row(
                                    format!(
                                        "{} {} ({} votes)",
                                        mark(self.form.payment.planets.contains(&planet)),
                                        if planet == TacticalState::CUSTODIA {
                                            "Custodia Vigilia"
                                        } else {
                                            &planet
                                        },
                                        influence + u16::from(xxcha)
                                    ),
                                    Op::PayPlanet(planet, 5),
                                ));
                            }
                        }
                    }
                    if hacan {
                        let goods = self.form.payment.goods;
                        rows.push(row(
                            format!("Commander trade goods + ({goods})"),
                            Op::Goods(5, 1),
                        ));
                        rows.push(row(
                            format!("Commander trade goods - ({goods})"),
                            Op::Goods(5, -1),
                        ));
                        if game.xander_owner(seat, 1).is_some() {
                            rows.push(row(
                                format!(
                                    "Commander Xander commodities + ({})",
                                    self.form.payment.xander
                                ),
                                Op::Xander(5, 1),
                            ));
                            rows.push(row(
                                format!(
                                    "Commander Xander commodities - ({})",
                                    self.form.payment.xander
                                ),
                                Op::Xander(5, -1),
                            ));
                        }
                    }
                }
                format!(
                    "Agenda {} | {} | Seat {}{}{}",
                    session.number,
                    session
                        .visible_card(self.agenda_viewer(game), game.speaker)
                        .name,
                    seat + 1,
                    if session.tied.is_empty() {
                        " votes"
                    } else {
                        " breaks tie"
                    },
                    if session.tied.is_empty()
                        && !game.agenda.single_vote()
                        && game.players[seat].faction == "argent"
                    {
                        format!(" | Zeal +{}", game.players.len())
                    } else {
                        String::new()
                    }
                ) + " | T: trade"
            }
            Mode::Status(seat) => {
                for card in &game.public {
                    if !game.players[*seat].scored_public.contains(&card.alias)
                        && (!card.alias.starts_with("leak:") || card.phase == "Status")
                    {
                        rows.push(row(
                            format!("{} ({} VP)", card.name, card.points),
                            Op::StatusScore(card.alias.clone()),
                        ));
                    }
                }
                for card in &game.players[*seat].secrets {
                    if card.phase == "Status" {
                        rows.push(row(
                            format!("Secret: {} ({} VP)", card.name, card.points),
                            Op::SecretScore(card.alias.clone()),
                        ));
                    }
                }
                format!("Seat {} | Score public objective", seat + 1)
            }
            Mode::Score(seat, alias) => {
                self.score_rows(&mut rows, game, state, *seat);
                self.score_discard_rows(&mut rows, game, *seat, alias);
                format!("Seat {} | Score {alias}", seat + 1)
            }
            Mode::SecretScore(seat, alias) => {
                if alias == "dhw" {
                    if let Some(fragments) = game.exploration.fragments.get(seat) {
                        for (index, card) in fragments.iter().enumerate() {
                            rows.push(row(
                                format!(
                                    "{} Purge {}",
                                    mark(self.form.fragments.contains(&index)),
                                    card.name
                                ),
                                Op::Fragment(index),
                            ));
                        }
                    }
                }
                if alias == "fsn" {
                    for card in &game.players[*seat].actions {
                        rows.push(row(
                            format!(
                                "{} Discard {}",
                                mark(self.form.discard.contains(&card.alias)),
                                card.name
                            ),
                            Op::Discard(card.alias.clone()),
                        ));
                    }
                }
                format!("Seat {} | Secret: {alias}", seat + 1)
            }
            Mode::Allocate(seat, count) => {
                self.allocation_rows(&mut rows);
                format!("Seat {} | Allocate {count} commands", seat + 1)
            }
            Mode::Strategy => {
                let Some(s) = game.strategy.as_ref() else {
                    return (String::new(), rows);
                };
                let seat = s.actor;
                if game.relic_ready(seat, "emelpar") && game.reinforcements(state, seat) > 0 {
                    rows.push(row(
                        format!(
                            "Use Scepter of Emelpar for next strategy token: {}",
                            if game.scepter_requested(seat) {
                                "On"
                            } else {
                                "Off"
                            }
                        ),
                        Op::Scepter(seat, !game.scepter_requested(seat)),
                    ));
                }
                match s.card {
                    1 => {
                        rows.push(row(
                            format!("Buy command + ({})", self.form.extra),
                            Op::Extra(1),
                        ));
                        rows.push(row(
                            format!("Buy command - ({})", self.form.extra),
                            Op::Extra(-1),
                        ));
                        self.payment_rows(&mut rows, game, state, seat, 5);
                        self.allocation_rows(&mut rows);
                    }
                    2 => {
                        if s.primary {
                            for tile in board.tiles().filter(|t| {
                                t.id != "18"
                                    && state
                                        .planet_owners
                                        .iter()
                                        .any(|((h, _), &o)| *h == t.position && o == seat)
                            }) {
                                rows.push(row(
                                    format!(
                                        "{} System {}",
                                        mark(self.form.system == Some(tile.position)),
                                        tile.id
                                    ),
                                    Op::System(tile.position),
                                ));
                            }
                        }
                        for ((_, p), &owner) in &state.planet_owners {
                            if owner == seat
                                && state.production.exhausted.contains(&(seat, p.clone()))
                            {
                                rows.push(row(
                                    format!("{} Ready {p}", mark(self.form.ready.contains(p))),
                                    Op::Ready(p.clone()),
                                ));
                            }
                        }
                    }
                    3 if s.primary => {
                        for (i, p) in game
                            .players
                            .iter()
                            .enumerate()
                            .filter(|(i, _)| *i != game.speaker)
                        {
                            rows.push(row(
                                format!(
                                    "{} Speaker: {}",
                                    mark(self.form.speaker == Some(i)),
                                    p.faction
                                ),
                                Op::Speaker(i),
                            ));
                        }
                    }
                    4 => {
                        for ((h, p), &owner) in &state.planet_owners {
                            if owner != seat {
                                continue;
                            }
                            for kind in [Kind::SpaceDock, Kind::Pds] {
                                let key = (kind, *h, p.clone());
                                rows.push(row(
                                    format!(
                                        "{} {kind:?} on {p}",
                                        mark(self.form.placements.contains(&key))
                                    ),
                                    Op::Place(kind, *h, p.clone()),
                                ));
                            }
                        }
                    }
                    5 if s.primary => {
                        for (i, p) in game.players.iter().enumerate().filter(|(i, _)| *i != seat) {
                            rows.push(row(
                                format!(
                                    "{} Free trade: {}",
                                    mark(self.form.free.contains(&i)),
                                    p.faction
                                ),
                                Op::Free(i),
                            ));
                        }
                    }
                    6 if s.primary => {
                        for (h, _) in state
                            .tokens
                            .iter()
                            .filter(|(_, seats)| seats.contains(&seat))
                        {
                            rows.push(row(
                                format!(
                                    "{} Remove token {},{}",
                                    mark(self.form.system == Some(*h)),
                                    h.q,
                                    h.r
                                ),
                                Op::System(*h),
                            ));
                        }
                        self.allocation_rows(&mut rows);
                    }
                    6 => {
                        for tile in board
                            .tiles()
                            .filter(|t| t.faction.as_deref() == Some(&game.players[seat].faction))
                        {
                            rows.push(row(
                                format!(
                                    "{} Home system {}",
                                    mark(self.form.system == Some(tile.position)),
                                    tile.id
                                ),
                                Op::System(tile.position),
                            ));
                        }
                        if game.can_use_hacan_hero(seat) {
                            rows.push(row(
                                format!(
                                    "{} Hacan hero: free production",
                                    mark(self.form.production.hacan_hero)
                                ),
                                Op::HacanHero,
                            ));
                        }
                        for kind in [
                            Kind::Carrier,
                            Kind::Cruiser,
                            Kind::Destroyer,
                            Kind::Dreadnought,
                            Kind::Fighter,
                            Kind::Infantry,
                            Kind::Mech,
                            Kind::Flagship,
                            Kind::WarSun,
                        ] {
                            let n = self.form.production.units.get(&kind).copied().unwrap_or(0);
                            rows.push(row(format!("{kind:?} + ({n})"), Op::Build(kind, 1)));
                            rows.push(row(format!("{kind:?} - ({n})"), Op::Build(kind, -1)));
                        }
                        for ((_, p), &owner) in &state.planet_owners {
                            if owner == seat {
                                rows.push(row(
                                    format!(
                                        "{} Ground: {p}",
                                        mark(self.form.production.planet.as_ref() == Some(p))
                                    ),
                                    Op::Ground(p.clone()),
                                ));
                            }
                        }
                        for ((_, p), &owner) in &state.planet_owners {
                            if owner == seat
                                && !state.production.exhausted.contains(&(seat, p.clone()))
                            {
                                rows.push(row(
                                    format!(
                                        "{} Pay {p}",
                                        mark(self.form.production.pay_planets.contains(p))
                                    ),
                                    Op::PayPlanet(p.clone(), 4),
                                ));
                            }
                        }
                        rows.push(row("Trade goods +", Op::Goods(4, 1)));
                        rows.push(row("Trade goods -", Op::Goods(4, -1)));
                        self.production_payment_extras(&mut rows, game, state, seat);
                    }
                    7 if game.players[seat].faction == "nekro" => {
                        self.allocation_rows(&mut rows);
                    }
                    7 => {
                        self.tears_rows(&mut rows, game, seat);
                        if let Some(tech) = &self.form.tech {
                            rows.push(row(format!("Research: {tech}"), Op::Tech(tech.clone())));
                            for (key, &owner) in &state.planet_owners {
                                if owner != seat {
                                    continue;
                                }
                                if state.technology.specialties.contains_key(key) {
                                    rows.push(row(
                                        format!(
                                            "{} Specialty {}",
                                            mark(self.form.specialties.contains(&key.1)),
                                            key.1
                                        ),
                                        Op::Specialty(key.1.clone()),
                                    ));
                                }
                            }
                            rows.push(row(
                                format!("{} AI Development Algorithm", mark(self.form.aida)),
                                Op::Aida,
                            ));
                            self.payment_rows(&mut rows, game, state, seat, 0);
                            rows.push(row("Add research to order", Op::AddTech));
                        } else {
                            let mut cards: Vec<_> = state
                                .technology
                                .catalog
                                .cards
                                .values()
                                .filter(|c| state.technology.available(seat, &c.alias))
                                .collect();
                            cards.sort_by_key(|c| &c.alias);
                            for c in cards {
                                rows.push(row(
                                    format!(
                                        "{} [{}]",
                                        c.alias,
                                        c.requirements.as_deref().unwrap_or("-")
                                    ),
                                    Op::Tech(c.alias.clone()),
                                ));
                            }
                        }
                    }
                    8 if s.primary => {
                        for card in &game.public {
                            if card.alias.starts_with("leak:") && card.phase != "Status" {
                                continue;
                            }
                            rows.push(row(
                                format!(
                                    "{} {}",
                                    mark(self.form.public.as_ref() == Some(&card.alias)),
                                    card.name
                                ),
                                Op::Public(card.alias.clone()),
                            ));
                        }
                        if self.form.public.is_some() {
                            self.score_rows(&mut rows, game, state, seat);
                            self.score_discard_rows(
                                &mut rows,
                                game,
                                seat,
                                self.form.public.as_deref().unwrap(),
                            );
                        }
                    }
                    _ => {}
                }
                format!(
                    "Seat {} | {} | {}",
                    seat + 1,
                    strategy_name(s.card),
                    if s.primary { "Primary" } else { "Secondary" }
                )
            }
        };
        (title, rows)
    }

    fn strategy_mode(&mut self, game: &Game, state: &TacticalState) {
        self.mode(Mode::Strategy);
        if let Some(s) = &game.strategy {
            self.form.allocation.tactical = match s.card {
                1 if s.primary => {
                    let seat = s.actor;
                    let on_board =
                        state.tokens.values().filter(|t| t.contains(&seat)).count() as u16;
                    let in_pools = u16::from(*state.reserves.get(&seat).unwrap_or(&0))
                        + *state.production.fleet_supply.get(&seat).unwrap_or(&0)
                        + u16::from(game.players[seat].strategic);
                    16u16.saturating_sub(on_board + in_pools).min(3) as u8
                }
                6 if s.primary => 1,
                7 if game.players[s.actor].faction == "nekro" => {
                    let limit = if s.primary { 6 } else { 3 };
                    (game.reinforcements(state, s.actor).min(limit) / 3 * 3) as u8
                }
                _ => 0,
            };
        }
    }

    fn choice(&self, game: &Game) -> Result<Choice, &'static str> {
        let s = game.strategy.as_ref().ok_or("No strategy")?;
        let f = &self.form;
        Ok(match s.card {
            1 => Choice::Leadership {
                extra: f.extra,
                payment: f.payment.clone(),
                allocation: f.allocation,
            },
            2 => Choice::Diplomacy {
                system: f.system,
                ready: f.ready.clone(),
            },
            3 => Choice::Politics { speaker: f.speaker },
            4 => Choice::Construction {
                placements: f.placements.clone(),
            },
            5 => Choice::Trade {
                free: f.free.clone(),
            },
            6 if s.primary => Choice::Warfare {
                remove: f.system,
                allocation: f.allocation,
            },
            6 => Choice::WarfareProduction {
                system: f.system.ok_or("Choose a home system")?,
                order: f.production.clone(),
            },
            7 if game.players[s.actor].faction == "nekro" => Choice::Propagation {
                allocation: f.allocation,
            },
            7 => {
                let mut research = f.research.clone();
                if let Some(technology) = &f.tech {
                    research.push(ResearchOrder {
                        technology: technology.clone(),
                        specialties: f.specialties.clone(),
                        aida: f.aida,
                        tears: f.tears,
                        payment: f.payment.clone(),
                    });
                }
                Choice::Technology { research }
            }
            8 => Choice::Imperial {
                public: f.public.clone(),
                payment: f.score.clone(),
            },
            _ => return Err("Unknown strategy"),
        })
    }

    fn advance_status(&mut self, game: &mut Game, state: &mut TacticalState, seat: Seat) {
        if game.winner.is_some() {
            self.mode(Mode::Idle);
            return;
        }
        if self.human.is_none() && seat + 1 < game.players.len() {
            self.mode(Mode::Status(seat + 1));
        } else {
            match game.finish_status(state) {
                Ok(()) => self.mode(Mode::Idle),
                Err(e) => self.error = e.into(),
            }
        }
    }

    fn submit(&mut self, game: &mut Game, state: &mut TacticalState, board: &Board) {
        let result = match self.mode.clone() {
            Mode::ActivationPayment(target) => {
                let mut next_game = game.clone();
                let mut next_state = state.clone();
                next_game
                    .activate_with_payment(&mut next_state, board, target, &self.form.payment)
                    .map(|_| {
                        self.activation_request = Some((target, self.form.payment.clone()));
                    })
            }
            Mode::Strategy => self
                .choice(game)
                .and_then(|c| game.resolve(state, c, board)),
            Mode::Score(seat, alias) => {
                game.score_public(state, board, seat, &alias, &self.form.score)
            }
            Mode::SecretScore(seat, alias) => {
                let fragments: Vec<_> = self.form.fragments.iter().copied().collect();
                game.score_secret_with_fragments(
                    state,
                    board,
                    seat,
                    &alias,
                    &self.form.discard,
                    &fragments,
                )
            }
            Mode::Allocate(seat, _) => game.allocate_status(state, seat, self.form.allocation),
            Mode::Agenda => (|| -> Result<(), &'static str> {
                let seat = game.agenda.current(game.speaker).ok_or("No agenda vote")?;
                if game
                    .agenda
                    .session
                    .as_ref()
                    .is_some_and(|s| !s.tied.is_empty())
                {
                    let outcome = self.form.public.as_deref().ok_or("Choose a tied outcome")?;
                    game.break_agenda_tie(state, board, seat, outcome)
                } else {
                    game.cast_vote_with_spend(
                        state,
                        board,
                        seat,
                        self.form.public.as_deref(),
                        &self.form.payment.planets,
                        self.form.payment.goods,
                        self.form.odlynn_votes,
                        self.form.payment.xander,
                    )
                }
            })(),
            Mode::Trade => game.trade(state, board, self.form.trade.clone()),
            Mode::Terraform(index) => self
                .form
                .system
                .zip(self.form.production.planet.clone())
                .ok_or("Choose a planet")
                .and_then(|target| game.play_terraform(state, board, index, target)),
            Mode::Explore => game.resolve_exploration(state, None),
            Mode::Custodians => game.resolve_custodians(state, Some(&self.form.payment)),
            Mode::KeleresLanding => {
                game.resolve_keleres_landing(state, Some(&self.form.landing_payments))
            }
            Mode::HacanAgent(owner) => self
                .form
                .agent_target
                .ok_or("Choose an agent target")
                .and_then(|target| {
                    game.use_hacan_agent(state, owner, (target != owner).then_some(target))
                }),
            Mode::Freelancers => self.form.unit.ok_or("Choose a unit").and_then(|kind| {
                game.resolve_freelancers(
                    state,
                    kind,
                    self.form.production.planet.clone(),
                    &self.form.payment,
                    self.form.influence,
                )
            }),
            Mode::Fragments => game.purge_fragments(state, &self.form.fragments),
            Mode::Component(id) => {
                let seat = game.turns.active();
                let card_name = game.players[seat]
                    .actions
                    .iter()
                    .find(|c| c.alias == id)
                    .map(|c| c.name.as_str());
                let choice = match id.as_str() {
                    _ if id.starts_with("relic:") => Some(Component::RelicAction {
                        alias: id.trim_start_matches("relic:").into(),
                    }),
                    "keleres_harka" => Some(Component::KeleresHarkaHero),
                    "naalu_hero" => Some(Component::NaaluHero),
                    "winnu_hero" => self.form.winnu_card.map(|card| Component::WinnuHero {
                        card,
                        invited: self.form.free.clone(),
                    }),
                    "yssaril_hero" => Some(Component::YssarilHero),
                    "nekro_hero" => self
                        .form
                        .system
                        .zip(self.form.production.planet.clone())
                        .map(|(system, planet)| Component::NekroHero {
                            system,
                            planet,
                            technology: self.form.tech.clone(),
                        }),
                    "jolnar_hero" => Some(Component::JolNarHero {
                        replacements: self.form.technology_swaps.clone(),
                    }),
                    "sol_hero" => Some(Component::SolHero),
                    "arborec_hero" => Some(Component::ArborecHero),
                    "muaat_agent" => Some(Component::MuaatAgent),
                    "titans_hero" => Some(Component::TitansHero),
                    "l1z1x_hero" => self.form.system.map(|destination| Component::L1z1xHero {
                        destination,
                        moves: self.form.relocations.clone(),
                    }),
                    "argent_hero" => Some(Component::ArgentHero {
                        moves: self.form.relocations.clone(),
                    }),
                    "nomad_hero" => Some(Component::NomadHero),
                    "letnev_hero" => Some(Component::LetnevHero),
                    "empyrean_hero" => Some(Component::EmpyreanHero),
                    "saar_hero" => self
                        .form
                        .system
                        .map(|system| Component::SaarHero { system }),
                    "fabrication" => Some(Component::Fabrication {
                        fragments: self.form.fragments.clone(),
                        allocation: self.form.allocation,
                    }),
                    "stall" if self.form.discard.len() == 1 => Some(Component::StallTactics {
                        card: self.form.discard[0].clone(),
                        deploy: self.form.system.zip(self.form.production.planet.clone()),
                    }),
                    "orbital" => self
                        .form
                        .system
                        .zip(self.form.production.planet.clone())
                        .map(|(system, planet)| Component::OrbitalDrop { system, planet }),
                    "forge" => self
                        .form
                        .system
                        .zip(self.form.unit)
                        .map(|(system, kind)| Component::StarForge { system, kind }),
                    _ if card_name == Some("War Effort") => self
                        .form
                        .system
                        .map(|system| Component::WarEffort { card: id, system }),
                    _ if card_name == Some("Ancient Burial Sites") => self
                        .form
                        .speaker
                        .map(|target| Component::AncientBurialSites { card: id, target }),
                    _ if card_name == Some("Insubordination") => self
                        .form
                        .speaker
                        .map(|target| Component::Insubordination { card: id, target }),
                    _ if card_name == Some("Signal Jamming") => self
                        .form
                        .system
                        .zip(self.form.speaker)
                        .map(|(system, target)| Component::SignalJamming {
                            card: id,
                            system,
                            target,
                        }),
                    _ if card_name == Some("Uprising") => self
                        .form
                        .system
                        .zip(self.form.production.planet.clone())
                        .map(|(system, planet)| Component::Uprising {
                            card: id,
                            system,
                            planet,
                        }),
                    _ if card_name == Some("Unstable Planet") => self
                        .form
                        .system
                        .zip(self.form.production.planet.clone())
                        .map(|(system, planet)| Component::UnstablePlanet {
                            card: id,
                            system,
                            planet,
                            infantry: self.form.units.clone(),
                        }),
                    _ if card_name == Some("Tactical Bombardment") => self
                        .form
                        .system
                        .map(|system| Component::TacticalBombardment { card: id, system }),
                    _ if card_name == Some("Reactor Meltdown") => self
                        .form
                        .units
                        .first()
                        .copied()
                        .filter(|_| self.form.units.len() == 1)
                        .map(|dock| Component::ReactorMeltdown { card: id, dock }),
                    _ if card_name == Some("Frontline Deployment") => self
                        .form
                        .system
                        .zip(self.form.production.planet.clone())
                        .map(|(system, planet)| Component::FrontlineDeployment {
                            card: id,
                            system,
                            planet,
                        }),
                    _ if card_name == Some("Mining Initiative") => self
                        .form
                        .system
                        .zip(self.form.production.planet.clone())
                        .map(|(system, planet)| Component::MiningInitiative {
                            card: id,
                            system,
                            planet,
                        }),
                    _ if card_name == Some("Cripple Defenses") => self
                        .form
                        .system
                        .zip(self.form.production.planet.clone())
                        .map(|(system, planet)| Component::CrippleDefenses {
                            card: id,
                            system,
                            planet,
                        }),
                    _ if card_name == Some("Forward Supply Base") => {
                        self.form
                            .speaker
                            .map(|recipient| Component::ForwardSupplyBase {
                                card: id,
                                recipient,
                            })
                    }
                    _ if card_name == Some("Unexpected Action") => self
                        .form
                        .system
                        .map(|system| Component::UnexpectedAction { card: id, system }),
                    _ if card_name == Some("Ghost Ship") => self
                        .form
                        .system
                        .map(|system| Component::GhostShip { card: id, system }),
                    _ if card_name == Some("Rise of a Messiah") => {
                        Some(Component::RiseOfAMessiah { card: id })
                    }
                    _ if card_name == Some("Industrial Initiative") => {
                        Some(Component::IndustrialInitiative { card: id })
                    }
                    _ if card_name == Some("Economic Initiative") => {
                        Some(Component::EconomicInitiative { card: id })
                    }
                    _ if card_name == Some("Refit Troops") => Some(Component::Refit {
                        card: id,
                        infantry: self.form.units.clone(),
                    }),
                    _ if card_name == Some("Plagiarize") => {
                        self.form
                            .tech
                            .clone()
                            .map(|technology| Component::Plagiarize {
                                card: id,
                                technology,
                                payment: self.form.payment.clone(),
                            })
                    }
                    _ if card_name == Some("Divert Funding") => {
                        self.form.swap_from.clone().zip(self.form.tech.clone()).map(
                            |(returned, technology)| Component::DivertFunding {
                                card: id,
                                returned,
                                technology,
                                specialties: self.form.specialties.clone(),
                                aida: self.form.aida,
                            },
                        )
                    }
                    _ if card_name == Some("Focused Research") => {
                        self.form
                            .tech
                            .clone()
                            .map(|technology| Component::FocusedResearch {
                                card: id,
                                technology,
                                specialties: self.form.specialties.clone(),
                                aida: self.form.aida,
                                xander: self.form.payment.xander,
                            })
                    }
                    _ if card_name == Some("Impersonation") => Some(Component::Impersonation {
                        card: id,
                        payment: self.form.payment.clone(),
                    }),
                    _ if card_name == Some("Scuttle") => Some(Component::Scuttle {
                        card: id,
                        ships: self.form.units.clone(),
                    }),
                    _ if card_name == Some("Lucky Shot") && self.form.units.len() == 1 => {
                        Some(Component::LuckyShot {
                            card: id,
                            ship: self.form.units[0],
                        })
                    }
                    _ if card_name == Some("Plague") => self
                        .form
                        .system
                        .zip(self.form.production.planet.clone())
                        .map(|(system, planet)| Component::Plague {
                            card: id,
                            system,
                            planet,
                        }),
                    _ if card_name == Some("Spy") => self
                        .form
                        .speaker
                        .map(|target| Component::Spy { card: id, target }),
                    _ if card_name == Some("Repeal Law") => self
                        .form
                        .public
                        .clone()
                        .map(|law| Component::RepealLaw { card: id, law }),
                    _ if card_name == Some("Archaeological Expedition") => {
                        self.form.public.clone().map(|trait_name| {
                            Component::ArchaeologicalExpedition {
                                card: id,
                                trait_name,
                            }
                        })
                    }
                    _ if card_name == Some("Exploration Probe") => self
                        .form
                        .system
                        .map(|system| Component::ExplorationProbe { card: id, system }),
                    _ if card_name == Some("Seize Artifact") && self.form.fragments.len() == 1 => {
                        self.form.speaker.map(|target| Component::SeizeArtifact {
                            card: id,
                            target,
                            fragment: self.form.fragments[0],
                        })
                    }
                    _ if card_name == Some("Fighter Conscription") => {
                        Some(Component::FighterConscription { card: id })
                    }
                    _ => None,
                };
                choice.ok_or("Choose a target").and_then(|c| {
                    let seat = game.turns.active();
                    if let Some(choice) = self.form.tears {
                        game.request_prophets_tears(seat, Some(choice))?;
                    }
                    let result = game.component(state, board, c);
                    if result.is_err() && game.relic_ready(seat, "prophetstears") {
                        let _ = game.request_prophets_tears(seat, None);
                    }
                    result
                })
            }
            _ => return,
        };
        if let Err(e) = result {
            self.error = e.into();
            return;
        }
        match self.mode.clone() {
            Mode::Component(ref id) if id == "winnu_hero" && game.strategy.is_some() => {
                self.strategy_mode(game, state)
            }
            Mode::Strategy if game.strategy.is_some() => self.strategy_mode(game, state),
            Mode::Strategy => self.mode(Mode::Idle),
            Mode::Score(seat, _) => self.advance_status(game, state, seat),
            Mode::SecretScore(seat, _) => self.advance_status(game, state, seat),
            Mode::Allocate(_, _) => self.mode(Mode::Idle),
            Mode::Explore
            | Mode::Custodians
            | Mode::KeleresLanding
            | Mode::ActivationPayment(_)
            | Mode::HacanAgent(_)
            | Mode::Agenda => self.mode(Mode::Idle),
            Mode::Freelancers
            | Mode::Fragments
            | Mode::Component(_)
            | Mode::Trade
            | Mode::Terraform(_) => self.mode(Mode::Idle),
            _ => {}
        }
    }

    fn operate(&mut self, op: Op, game: &mut Game, state: &mut TacticalState, board: &Board) {
        match op {
            Op::StageLandingPayment => {
                if let Some(landing) = &game.keleres_landing {
                    let mut payments = self.form.landing_payments.clone();
                    payments.push(self.form.payment.clone());
                    match game.validate_influence_payments(state, landing.seat, &payments) {
                        Ok(()) if payments.len() <= landing.cost => {
                            self.form.landing_payments = payments;
                            self.form.payment = Payment::default();
                            self.error.clear();
                        }
                        Ok(()) => self.error = "All payments are recorded".into(),
                        Err(e) => self.error = e.into(),
                    }
                }
            }
            Op::UndoLandingPayment => {
                if let Some(payment) = self.form.landing_payments.pop() {
                    self.form.payment = payment;
                    self.error.clear();
                }
            }
            Op::RelocationTarget(h) => {
                self.form.system = Some(h);
                self.form.relocation_ship = None;
                self.form.units.clear();
            }
            Op::ResetRelocationTarget => {
                self.form.system = None;
                self.form.relocation_ship = None;
                self.form.units.clear();
                if matches!(&self.mode, Mode::Component(id) if id == "l1z1x_hero") {
                    self.form.relocations.clear();
                }
            }
            Op::RelocationShip(id) => {
                self.form.relocation_ship = Some(id);
                self.form.units.clear();
            }
            Op::RelocationPassenger(id) => toggle(&mut self.form.units, id),
            Op::AddRelocation => {
                if let Some((ship, destination)) = self.form.relocation_ship.zip(self.form.system) {
                    self.form.relocations.push(ti4_core::relocation::ShipMove {
                        ship,
                        destination,
                        passengers: std::mem::take(&mut self.form.units),
                    });
                    self.form.relocation_ship = None;
                    if matches!(&self.mode, Mode::Component(id) if id == "argent_hero") {
                        self.form.system = None;
                    }
                }
            }
            Op::RemoveRelocation(i) => {
                if i < self.form.relocations.len() {
                    self.form.relocations.remove(i);
                }
            }
            Op::GroundBuild(kind, d) => {
                let planet = self.form.production.planet.clone();
                let placements = &mut self.form.production.ground_placements;
                let i = placements
                    .iter()
                    .position(|(k, p, _)| *k == kind && *p == planet);
                let units = self.form.production.units.entry(kind).or_default();
                if d > 0 {
                    if *units < u16::MAX {
                        *units += 1;
                        if let Some(i) = i {
                            placements[i].2 += 1;
                        } else {
                            placements.push((kind, planet, 1));
                        }
                    }
                } else if let Some(i) = i {
                    *units = units.saturating_sub(1);
                    placements[i].2 -= 1;
                    if placements[i].2 == 0 {
                        placements.remove(i);
                    }
                }
            }
            Op::DirectiveUnitKind(kind) => {
                self.form.unit = Some(kind);
                self.form.production.units.clear();
                self.form.production.units.insert(kind, 1);
            }
            Op::GroundSpace => self.form.production.planet = None,
            Op::DirectiveProduce => {
                if let Some(seat) = game.pending_resolution().map(|c| c.seat()) {
                    match game.resolve_choice(
                        state,
                        board,
                        seat,
                        ti4_core::resolution::ResolutionDecision::Produce(
                            self.form.production.clone(),
                        ),
                    ) {
                        Ok(()) => self.mode(Mode::Idle),
                        Err(e) => self.error = e.into(),
                    }
                }
            }
            Op::Sabotage(card) => {
                if let Some(seat) = game.pending_resolution().map(|c| c.seat()) {
                    match game.resolve_choice(
                        state,
                        board,
                        seat,
                        ti4_core::resolution::ResolutionDecision::Sabotage(card),
                    ) {
                        Ok(()) => self.mode(Mode::Idle),
                        Err(e) => self.error = e.into(),
                    }
                }
            }
            Op::LawPayment(payment) => {
                if let Some(seat) = game.pending_resolution().map(|c| c.seat()) {
                    match game.resolve_choice(
                        state,
                        board,
                        seat,
                        ti4_core::resolution::ResolutionDecision::LawPayment(payment),
                    ) {
                        Ok(()) => self.mode(Mode::Idle),
                        Err(e) => self.error = e.into(),
                    }
                }
            }
            Op::DirectiveNote(index) => {
                if let Some(seat) = game.pending_resolution().map(|c| c.seat()) {
                    match game.resolve_choice(
                        state,
                        board,
                        seat,
                        ti4_core::resolution::ResolutionDecision::Note(index),
                    ) {
                        Ok(()) => self.mode(Mode::Idle),
                        Err(e) => self.error = e.into(),
                    }
                }
            }
            Op::WinnuCard(card) => self.form.winnu_card = Some(card),
            Op::ReadOnly => {}
            Op::StartingTechnology(alias) => {
                if let Some((seat, _)) = game.starting_technology_choice(state) {
                    match game.choose_starting_technology(state, seat, alias.as_deref()) {
                        Ok(()) => self.mode(Mode::Idle),
                        Err(e) => self.error = e.into(),
                    }
                }
            }
            Op::StartingSecret(alias) => {
                if let Some((seat, _)) = game.starting_secret_choice() {
                    match game.choose_starting_secret(seat, &alias) {
                        Ok(()) => self.mode(Mode::Idle),
                        Err(e) => self.error = e.into(),
                    }
                }
            }
            Op::DiscardSecret(alias) => {
                if let Some(seat) = game.pending_secret_discard() {
                    match game.discard_secret(seat, &alias) {
                        Ok(()) => self.mode(Mode::Idle),
                        Err(e) => self.error = e.into(),
                    }
                }
            }
            Op::DiscardAction(index) => {
                if let Some(seat) = game.pending_action_discard() {
                    match game.discard_action_card(seat, index) {
                        Ok(()) => self.mode(Mode::Idle),
                        Err(e) => self.error = e.into(),
                    }
                }
            }
            Op::Mitosis(system, planet, kind) => {
                if let Some(seat) = game.pending_mitosis() {
                    match game.resolve_mitosis(state, seat, system, &planet, kind) {
                        Ok(()) => self.mode(Mode::Idle),
                        Err(e) => self.error = e.into(),
                    }
                }
            }
            Op::FleetShip(id) => {
                if let Some((seat, system, _)) = state.fleet_violation() {
                    match state.return_fleet_ship(seat, system, id) {
                        Ok(()) => self.mode(Mode::Idle),
                        Err(e) => self.error = e.into(),
                    }
                }
            }
            Op::Pick(card) => {
                if game.draft_recipients().len() > 1 {
                    self.mode(Mode::DraftRecipient(card));
                } else {
                    match game.pick(card) {
                        Ok(()) => self.mode(Mode::Idle),
                        Err(e) => self.error = e.into(),
                    }
                }
            }
            Op::DraftRecipient(card, seat) => match game.pick_for(card, seat) {
                Ok(()) => self.mode(Mode::Idle),
                Err(e) => self.error = e.into(),
            },
            Op::Start(card) => match game.start_strategy(state, card) {
                Ok(()) if game.strategy.is_some() => self.strategy_mode(game, state),
                Ok(()) => self.mode(Mode::Directive),
                Err(e) => self.error = e.into(),
            },
            Op::StatusScore(alias) => {
                if let Mode::Status(seat) = self.mode {
                    self.mode(Mode::Score(seat, alias));
                }
            }
            Op::SecretScore(alias) => {
                if let Mode::Status(seat) = self.mode {
                    self.mode(Mode::SecretScore(seat, alias));
                }
            }
            Op::Explore(choice) if choice == "produce" => self.mode(Mode::Freelancers),
            Op::ExploreTrait(trait_name) => {
                if let Some(choice) = game.exploration.trait_choices.front() {
                    let seat = choice.seat;
                    match game.choose_exploration_trait(seat, &trait_name) {
                        Ok(()) => self.mode(Mode::Idle),
                        Err(e) => self.error = e.into(),
                    }
                }
            }
            Op::Explore(choice) => match game.resolve_exploration(state, Some(&choice)) {
                Ok(()) => self.mode(Mode::Idle),
                Err(e) => self.error = e.into(),
            },
            Op::Unit(kind) => self.form.unit = Some(kind),
            Op::TradePartner(seat) => {
                self.mode(Mode::Trade);
                self.form.trade.partner = seat;
            }
            Op::AgendaTradeActor(actor) => self.mode(Mode::AgendaTradePartners(actor)),
            Op::AgendaTradePartner(actor, partner) => {
                self.mode(Mode::Trade);
                self.form.trade.initiator = Some(actor);
                self.form.trade.partner = partner;
            }
            Op::TradeAmount(kind, d) => match kind {
                0 => self.form.trade.give_goods = adjust16(self.form.trade.give_goods, d),
                1 => self.form.trade.give_commodities = adjust(self.form.trade.give_commodities, d),
                2 => self.form.trade.take_goods = adjust16(self.form.trade.take_goods, d),
                _ => self.form.trade.take_commodities = adjust(self.form.trade.take_commodities, d),
            },
            Op::TradeCard(give, index) => {
                let cards = if give {
                    &mut self.form.trade.give_cards
                } else {
                    &mut self.form.trade.take_cards
                };
                if !cards.remove(&index) {
                    cards.insert(index);
                }
            }
            Op::TradeNote(give, index) => {
                let notes = if give {
                    &mut self.form.trade.give_notes
                } else {
                    &mut self.form.trade.take_notes
                };
                let was_selected = notes.contains(&index);
                notes.clear();
                if !was_selected {
                    notes.insert(index);
                }
            }
            Op::TradeFragment(give, index) => {
                let fragments = if give {
                    &mut self.form.trade.give_fragments
                } else {
                    &mut self.form.trade.take_fragments
                };
                if !fragments.remove(&index) {
                    fragments.insert(index);
                }
            }
            Op::TradeAgreement(play) => {
                if let Some((_, holder, _)) = game.pending_trade_agreement() {
                    match game.resolve_trade_agreement(state, holder, play) {
                        Ok(()) => self.mode(Mode::Idle),
                        Err(e) => self.error = e.into(),
                    }
                }
            }
            Op::ResearchAgreement(play) => {
                if let Some((holder, _, _)) = game.pending_research_agreement() {
                    match game.resolve_research_agreement(state, holder, play) {
                        Ok(()) => self.mode(Mode::Idle),
                        Err(e) => self.error = e.into(),
                    }
                }
            }
            Op::CyberneticEnhancements(play) => {
                if let Some((holder, _)) = game.pending_cybernetic_enhancements() {
                    match game.resolve_cybernetic_enhancements(holder, play) {
                        Ok(()) => self.mode(Mode::Idle),
                        Err(e) => self.error = e.into(),
                    }
                }
            }
            Op::Antivirus(play) => {
                if let Some((holder, _)) = game.pending_antivirus() {
                    match game.resolve_antivirus(holder, play) {
                        Ok(()) => self.mode(Mode::Idle),
                        Err(e) => self.error = e.into(),
                    }
                }
            }
            Op::DirectivePrototype => {
                if let Some(seat) = game.pending_resolution().map(|c| c.seat()) {
                    let alias = if game.players[seat].faction == "nekro" {
                        None
                    } else {
                        self.form.tech.clone()
                    };
                    let decision = ti4_core::resolution::ResolutionDecision::Prototype {
                        alias,
                        specialties: self.form.specialties.clone(),
                        aida: self.form.aida,
                        payment: self.form.payment.clone(),
                    };
                    match game.resolve_choice(state, board, seat, decision) {
                        Ok(()) => self.mode(Mode::Idle),
                        Err(e) => self.error = e.into(),
                    }
                }
            }
            Op::DirectiveResearch => {
                if let (Some(seat), Some(alias)) = (
                    game.pending_resolution().map(|c| c.seat()),
                    self.form.tech.clone(),
                ) {
                    if let Some(choice) = self.form.tears {
                        if let Err(e) = game.request_prophets_tears(seat, Some(choice)) {
                            self.error = e.into();
                            return;
                        }
                    }
                    let decision = ti4_core::resolution::ResolutionDecision::Research {
                        alias,
                        specialties: self.form.specialties.clone(),
                        aida: self.form.aida,
                    };
                    match game.resolve_choice(state, board, seat, decision) {
                        Ok(()) => self.mode(Mode::Idle),
                        Err(e) => {
                            if game.relic_ready(seat, "prophetstears") {
                                let _ = game.request_prophets_tears(seat, None);
                            }
                            self.error = e.into();
                        }
                    }
                }
            }
            Op::DirectiveGrant(alias) => {
                if let Some(seat) = game.pending_resolution().map(|c| c.seat()) {
                    match game.resolve_choice(
                        state,
                        board,
                        seat,
                        ti4_core::resolution::ResolutionDecision::Grant(alias),
                    ) {
                        Ok(()) => self.mode(Mode::Idle),
                        Err(e) => self.error = e.into(),
                    }
                }
            }
            Op::DirectiveSelfAssembly(system, planet, source) => {
                if let Some(seat) = game.pending_resolution().map(|c| c.seat()) {
                    match game.resolve_choice(
                        state,
                        board,
                        seat,
                        ti4_core::resolution::ResolutionDecision::SelfAssembly(
                            system, planet, source,
                        ),
                    ) {
                        Ok(()) => self.mode(Mode::Idle),
                        Err(e) => self.error = e.into(),
                    }
                }
            }
            Op::ReplaceShip(kind) => {
                if let Some(seat) = game.pending_resolution().map(|c| c.seat()) {
                    match game.resolve_choice(
                        state,
                        board,
                        seat,
                        ti4_core::resolution::ResolutionDecision::ReplaceShip(kind),
                    ) {
                        Ok(()) => self.mode(Mode::Idle),
                        Err(e) => self.error = e.into(),
                    }
                }
            }
            Op::UseArborecAgent(owner, ship) => match game.use_arborec_agent(state, owner, ship) {
                Ok(()) => self.mode(Mode::Idle),
                Err(e) => self.error = e.into(),
            },
            Op::DirectiveDiscardAction(index) => {
                if let Some(seat) = game.pending_resolution().map(|c| c.seat()) {
                    match game.resolve_choice(
                        state,
                        board,
                        seat,
                        ti4_core::resolution::ResolutionDecision::DiscardAction(index),
                    ) {
                        Ok(()) => self.mode(Mode::Idle),
                        Err(e) => self.error = e.into(),
                    }
                }
            }
            Op::UseNekroAgent(owner, target) => match game.use_nekro_agent(state, owner, target) {
                Ok(()) => self.mode(Mode::Idle),
                Err(e) => self.error = e.into(),
            },
            Op::DirectiveToken(pool) => {
                if let Some(seat) = game.pending_resolution().map(|c| c.seat()) {
                    match game.resolve_choice(
                        state,
                        board,
                        seat,
                        ti4_core::resolution::ResolutionDecision::Token(pool),
                    ) {
                        Ok(()) => self.mode(Mode::Idle),
                        Err(e) => self.error = e.into(),
                    }
                }
            }
            Op::DirectiveSystem(system) => {
                if let Some(seat) = game.pending_resolution().map(|c| c.seat()) {
                    match game.resolve_choice(
                        state,
                        board,
                        seat,
                        ti4_core::resolution::ResolutionDecision::System(system),
                    ) {
                        Ok(()) => self.mode(Mode::Idle),
                        Err(e) => self.error = e.into(),
                    }
                }
            }
            Op::DirectiveCommands => {
                if let Some(seat) = game.pending_resolution().map(|c| c.seat()) {
                    match game.resolve_choice(
                        state,
                        board,
                        seat,
                        ti4_core::resolution::ResolutionDecision::Allocation(self.form.allocation),
                    ) {
                        Ok(()) => self.mode(Mode::Idle),
                        Err(e) => self.error = e.into(),
                    }
                }
            }
            Op::DirectiveSwap(own, other, theirs) => {
                if let Some(seat) = game.pending_resolution().map(|c| c.seat()) {
                    match game.resolve_choice(
                        state,
                        board,
                        seat,
                        ti4_core::resolution::ResolutionDecision::StrategySwap {
                            own,
                            other,
                            theirs,
                        },
                    ) {
                        Ok(()) => self.mode(Mode::Idle),
                        Err(e) => self.error = e.into(),
                    }
                }
            }
            Op::DirectiveDecline => {
                if let Some(seat) = game.pending_resolution().map(|c| c.seat()) {
                    match game.resolve_choice(
                        state,
                        board,
                        seat,
                        ti4_core::resolution::ResolutionDecision::Decline,
                    ) {
                        Ok(()) => self.mode(Mode::Idle),
                        Err(e) => self.error = e.into(),
                    }
                }
            }
            Op::ChooseRider(alias) => {
                if alias == "hack" || alias == "insider" {
                    if let Some(seat) = game.pending_action_rider() {
                        match game.play_action_rider(state, seat, Some((&alias, ""))) {
                            Ok(()) => self.mode(Mode::Idle),
                            Err(e) => self.error = e.into(),
                        }
                    }
                } else {
                    self.mode(Mode::ActionRider(Some(alias)));
                }
            }
            Op::PlayRider(alias, outcome) => {
                if let Some(seat) = game.pending_action_rider() {
                    match game.play_action_rider(state, seat, Some((&alias, &outcome))) {
                        Ok(()) => self.mode(Mode::Idle),
                        Err(e) => self.error = e.into(),
                    }
                }
            }
            Op::PassRider => {
                if let Some(seat) = game.pending_action_rider() {
                    match game.play_action_rider(state, seat, None) {
                        Ok(()) => self.mode(Mode::Idle),
                        Err(e) => self.error = e.into(),
                    }
                }
            }
            Op::DirectivePlanet(system, planet) => {
                if let Some(seat) = game.pending_resolution().map(|c| c.seat()) {
                    match game.resolve_choice(
                        state,
                        board,
                        seat,
                        ti4_core::resolution::ResolutionDecision::Planet(system, planet),
                    ) {
                        Ok(()) => self.mode(Mode::Idle),
                        Err(e) => self.error = e.into(),
                    }
                }
            }
            Op::DirectiveUnit(id) => {
                if let Some(seat) = game.pending_resolution().map(|c| c.seat()) {
                    match game.resolve_choice(
                        state,
                        board,
                        seat,
                        ti4_core::resolution::ResolutionDecision::Unit(id),
                    ) {
                        Ok(()) => self.mode(Mode::Idle),
                        Err(e) => self.error = e.into(),
                    }
                }
            }
            Op::DirectivePlayer(recipient) => {
                if let Some(seat) = game.pending_resolution().map(|c| c.seat()) {
                    match game.resolve_choice(
                        state,
                        board,
                        seat,
                        ti4_core::resolution::ResolutionDecision::Player(recipient),
                    ) {
                        Ok(()) => self.mode(Mode::Idle),
                        Err(e) => self.error = e.into(),
                    }
                }
            }
            Op::Investment(card, delta) => {
                let index = usize::from(card - 1);
                let total: u8 = self.form.investments.iter().sum();
                if delta > 0 && total < 5 {
                    self.form.investments[index] += 1;
                } else if delta < 0 {
                    self.form.investments[index] = self.form.investments[index].saturating_sub(1);
                }
            }
            Op::InvestmentSubmit(play) => {
                if let Some(seat) = game.pending_resolution().map(|c| c.seat()) {
                    let placements = if play {
                        self.form
                            .investments
                            .iter()
                            .enumerate()
                            .filter_map(|(i, &n)| (n > 0).then_some((i as u8 + 1, n)))
                            .collect()
                    } else {
                        Vec::new()
                    };
                    match game.resolve_choice(
                        state,
                        board,
                        seat,
                        ti4_core::resolution::ResolutionDecision::StrategyGoods(placements),
                    ) {
                        Ok(()) => self.mode(Mode::Idle),
                        Err(e) => self.error = e.into(),
                    }
                }
            }
            Op::VoteCard(card) => {
                if let Some(seat) = game.pending_resolution().map(|c| c.seat()) {
                    match game.resolve_choice(
                        state,
                        board,
                        seat,
                        ti4_core::resolution::ResolutionDecision::VoteCard(card),
                    ) {
                        Ok(()) => self.mode(Mode::Idle),
                        Err(e) => self.error = e.into(),
                    }
                }
            }
            Op::DirectivePlace(place) => {
                if let Some(seat) = game.pending_resolution().map(|c| c.seat()) {
                    match game.resolve_choice(
                        state,
                        board,
                        seat,
                        ti4_core::resolution::ResolutionDecision::Place(place),
                    ) {
                        Ok(()) => self.mode(Mode::Idle),
                        Err(e) => self.error = e.into(),
                    }
                }
            }
            Op::DirectiveGain(gain) => {
                if let Some(seat) = game.pending_resolution().map(|c| c.seat()) {
                    let decision = gain.map_or(
                        ti4_core::resolution::ResolutionDecision::Decline,
                        ti4_core::resolution::ResolutionDecision::Technology,
                    );
                    match game.resolve_choice(state, board, seat, decision) {
                        Ok(()) => self.mode(Mode::Idle),
                        Err(e) => self.error = e.into(),
                    }
                }
            }
            Op::Foresight(destination) => {
                if let Some((seat, _)) = game.pending_foresight() {
                    match game.resolve_foresight(state, board, seat, destination) {
                        Ok(()) => self.mode(Mode::Idle),
                        Err(e) => self.error = e.into(),
                    }
                }
            }
            Op::Pressure(target) => {
                if let Some(seat) = game.pending_pressure() {
                    match game.resolve_pressure(state, seat, target) {
                        Ok(()) => self.mode(Mode::Idle),
                        Err(e) => self.error = e.into(),
                    }
                }
            }
            Op::Quash(play) => {
                if let Some(seat) = game.pending_veto() {
                    match game.resolve_veto(board, state, seat, play) {
                        Ok(()) => self.mode(Mode::Idle),
                        Err(e) => self.error = e.into(),
                    }
                } else if let Some(seat) = game.pending_quash() {
                    match game.resolve_quash(board, state, seat, play) {
                        Ok(()) => self.mode(Mode::Idle),
                        Err(e) => self.error = e.into(),
                    }
                }
            }
            Op::Predict(outcome) => {
                if let Some(seat) = game.pending_galactic_threat() {
                    match game.predict_galactic_threat(state, seat, outcome.as_deref()) {
                        Ok(()) => self.mode(Mode::Idle),
                        Err(e) => self.error = e.into(),
                    }
                }
            }
            Op::PredictKeleres(outcome) => {
                if let Some((_, seat)) = game.pending_keleres_rider() {
                    match game.predict_keleres_rider(state, seat, outcome.as_deref()) {
                        Ok(()) => self.mode(Mode::Idle),
                        Err(e) => self.error = e.into(),
                    }
                }
            }
            Op::PredictOdlynn(outcome) => {
                if let Some(seat) = game.pending_odlynn() {
                    match game.predict_odlynn(state, seat, outcome.as_deref()) {
                        Ok(()) => self.mode(Mode::Idle),
                        Err(e) => self.error = e.into(),
                    }
                }
            }
            Op::OdlynnVotes(d) => {
                self.form.odlynn_votes = adjust(self.form.odlynn_votes, d).min(6);
            }
            Op::Committee(elected) => {
                if let Some(owner) = game.pending_committee() {
                    match game.resolve_committee(state, board, owner, elected) {
                        Ok(()) => self.mode(Mode::Idle),
                        Err(e) => self.error = e.into(),
                    }
                }
            }
            Op::PeaceAccords(target) => {
                if let Some(seat) = game.pending_peace_accords() {
                    match game.resolve_peace_accords(state, board, seat, target) {
                        Ok(()) => self.mode(Mode::Idle),
                        Err(e) => self.error = e.into(),
                    }
                }
            }
            Op::TurnNote(play, planet, card) => {
                if let Some((_, holder, _)) = game.pending_turn_note() {
                    match game.resolve_turn_note(state, holder, play, planet, card) {
                        Ok(()) => self.mode(Mode::Idle),
                        Err(e) => self.error = e.into(),
                    }
                }
            }
            Op::Pillage(choice) => {
                if let Some((mentak, victim)) = game.pending_pillage() {
                    match game.resolve_pillage(state, mentak, victim, choice) {
                        Ok(()) => self.mode(Mode::Idle),
                        Err(e) => self.error = e.into(),
                    }
                }
            }
            Op::PlayPromiseOfProtection(index) => {
                match game.play_promise_of_protection(state, index) {
                    Ok(()) => self.mode(Mode::Idle),
                    Err(e) => self.error = e.into(),
                }
            }
            Op::PoliticalSecret(play) => {
                if let Some((_, holder, _)) = game.pending_political_secret() {
                    match game.resolve_political_secret(holder, play) {
                        Ok(()) => self.mode(Mode::Idle),
                        Err(e) => self.error = e.into(),
                    }
                }
            }
            Op::PlayTradeConvoys(index) => match game.play_trade_convoys(state, index) {
                Ok(()) => self.mode(Mode::Idle),
                Err(e) => self.error = e.into(),
            },
            Op::OpenTerraform(index) => self.mode(Mode::Terraform(index)),
            Op::TerraformTarget(system, planet) => {
                self.form.system = Some(system);
                self.form.production.planet = Some(planet);
            }
            Op::TogglePrivateAgenda => self.form.private_agenda = !self.form.private_agenda,
            Op::AgendaOption(id) => self.form.public = Some(id),
            Op::Influence => {
                self.form.influence = !self.form.influence;
                self.form.payment = Payment::default();
            }
            Op::Fragment(index) => toggle(&mut self.form.fragments, index),
            Op::Psychoarchaeology(system, planet) => {
                match game.use_psychoarchaeology(state, game.turns.active(), (system, planet)) {
                    Ok(()) => self.mode(Mode::Idle),
                    Err(e) => self.error = e.into(),
                }
            }
            Op::PrototypeTarget(h, p, kind) => {
                self.form.system = Some(h);
                self.form.production.planet = Some(p);
                self.form.unit = Some(kind);
            }
            Op::RelicStructure => {
                if let (Some(seat), Some(h), Some(p), Some(kind)) = (
                    game.pending_resolution().map(|c| c.seat()),
                    self.form.system,
                    self.form.production.planet.clone(),
                    self.form.unit,
                ) {
                    match game.resolve_choice(
                        state,
                        board,
                        seat,
                        ti4_core::resolution::ResolutionDecision::RelicStructure(
                            h,
                            p,
                            kind,
                            self.form.payment.clone(),
                        ),
                    ) {
                        Ok(()) => self.mode(Mode::Idle),
                        Err(e) => self.error = e.into(),
                    }
                }
            }
            Op::Scepter(seat, requested) => {
                if let Err(e) = game.request_scepter(seat, requested) {
                    self.error = e.into();
                }
            }
            Op::Component(id) => {
                let fabrication = id == "fabrication";
                self.mode(Mode::Component(id));
                if fabrication {
                    self.form.allocation.tactical = 1;
                }
            }
            Op::UnitId(id) => toggle(&mut self.form.units, id),
            Op::GroundAt(h, p) => {
                if self.form.system != Some(h) || self.form.production.planet.as_ref() != Some(&p) {
                    self.form.units.clear();
                }
                self.form.system = Some(h);
                self.form.production.planet = Some(p);
            }
            Op::Forge(kind) => self.form.unit = Some(kind),
            Op::Discard(alias) => toggle(&mut self.form.discard, alias),
            Op::ScoreDiscard(alias) => toggle(&mut self.form.score.discard, alias),
            Op::NoDeployment => {
                self.form.system = None;
                self.form.production.planet = None;
            }
            Op::FabricationPool(pool) => {
                self.form.allocation = Allocation {
                    tactical: u8::from(pool == 0),
                    fleet: u8::from(pool == 1),
                    strategic: u8::from(pool == 2),
                };
            }
            Op::System(h) => {
                self.form.system = if self.form.system == Some(h) {
                    None
                } else {
                    Some(h)
                };
            }
            Op::Ready(p) => toggle(&mut self.form.ready, p),
            Op::Speaker(s) => {
                if self.form.speaker != Some(s) {
                    self.form.fragments.clear();
                }
                self.form.speaker = Some(s);
            }
            Op::Place(k, h, p) => toggle(&mut self.form.placements, (k, h, p)),
            Op::Free(s) => toggle(&mut self.form.free, s),
            Op::Allocate(i, d) => {
                let a = &mut self.form.allocation;
                let n = match i {
                    0 => &mut a.tactical,
                    1 => &mut a.fleet,
                    _ => &mut a.strategic,
                };
                *n = adjust(*n, d);
            }
            Op::Extra(d) => {
                self.form.extra = adjust(self.form.extra, d);
                if d > 0 {
                    self.form.allocation.tactical = self.form.allocation.tactical.saturating_add(1);
                } else {
                    self.form.allocation.tactical = self.form.allocation.tactical.saturating_sub(1);
                }
            }
            Op::PayPlanet(p, kind) => match kind {
                0 | 5 => {
                    if !self.form.payment.planets.remove(&p) {
                        self.form.payment.planets.insert(p);
                    }
                }
                1 => {
                    if !self.form.score.resources.planets.remove(&p) {
                        self.form.score.resources.planets.insert(p);
                    }
                }
                2 => {
                    if !self.form.score.influence.planets.remove(&p) {
                        self.form.score.influence.planets.insert(p);
                    }
                }
                4 => {
                    if !self.form.production.pay_planets.remove(&p) {
                        self.form.production.pay_planets.insert(p);
                    }
                }
                _ => {}
            },
            Op::Goods(kind, d) => {
                let n = match kind {
                    0 | 5 => &mut self.form.payment.goods,
                    1 => &mut self.form.score.resources.goods,
                    2 => &mut self.form.score.influence.goods,
                    3 => &mut self.form.score.goods,
                    _ => &mut self.form.production.trade_goods,
                };
                *n = adjust16(*n, d);
            }
            Op::Xander(kind, d) => {
                let n = match kind {
                    0 | 5 => &mut self.form.payment.xander,
                    1 => &mut self.form.score.resources.xander,
                    2 => &mut self.form.score.influence.xander,
                    3 => &mut self.form.score.xander,
                    _ => &mut self.form.production.xander,
                };
                *n = adjust16(*n, d);
            }
            Op::AgentTarget(seat) => self.form.agent_target = Some(seat),
            Op::UseXxchaAgent(seat, system, planet, infantry) => {
                match game.use_xxcha_agent(state, board, seat, (system, planet), infantry) {
                    Ok(()) => self.mode(Mode::Idle),
                    Err(e) => self.error = e.into(),
                }
            }
            Op::Commands(tactical, d) => {
                let n = if tactical {
                    &mut self.form.score.tactical
                } else {
                    &mut self.form.score.strategic
                };
                *n = adjust(*n, d);
            }
            Op::Tech(t) => {
                self.form.tech = if self.form.tech.as_ref() == Some(&t) {
                    None
                } else {
                    Some(t)
                };
                self.form.specialties.clear();
                self.form.payment = Payment::default();
                self.form.aida = false;
            }
            Op::Specialty(p) => toggle(&mut self.form.specialties, p),
            Op::Aida => self.form.aida = !self.form.aida,
            Op::Tears(choice) => {
                self.form.tears = if self.form.tears == Some(choice) {
                    None
                } else {
                    Some(choice)
                };
            }
            Op::AddTech => {
                if let Some(technology) = self.form.tech.take() {
                    self.form.research.push(ResearchOrder {
                        technology,
                        specialties: std::mem::take(&mut self.form.specialties),
                        aida: self.form.aida,
                        tears: self.form.tears.take(),
                        payment: std::mem::take(&mut self.form.payment),
                    });
                    self.form.aida = false;
                    self.cursor = 0;
                    self.scroll = 0;
                }
            }
            Op::Public(p) => {
                self.form.public = if self.form.public.as_ref() == Some(&p) {
                    None
                } else {
                    Some(p)
                };
                self.form.score = ScorePayment::default();
            }
            Op::Build(kind, d) => {
                let n = self.form.production.units.entry(kind).or_default();
                *n = if d > 0 {
                    n.saturating_add(1)
                } else {
                    n.saturating_sub(1)
                };
            }
            Op::HacanHero => {
                self.form.production.hacan_hero = !self.form.production.hacan_hero;
                if self.form.production.hacan_hero {
                    self.form.production.pay_planets.clear();
                    self.form.production.trade_goods = 0;
                    self.form.production.xander = 0;
                }
            }
            Op::SwapFrom(from) => self.form.swap_from = Some(from),
            Op::SwapTo(to) => {
                if let Some(from) = self.form.swap_from.take() {
                    self.form.technology_swaps.push((from, to));
                }
            }
            Op::RemoveSwap(index) => {
                if index < self.form.technology_swaps.len() {
                    self.form.technology_swaps.remove(index);
                }
            }
            Op::CancelSwap => {
                self.form.swap_from = None;
                self.form.tech = None;
                self.form.specialties.clear();
                self.form.aida = false;
            }
            Op::NekroPlanet(h, p) => {
                self.form.system = Some(h);
                self.form.production.planet = Some(p);
                self.form.tech = None;
            }
            Op::NekroTech(tech) => self.form.tech = Some(tech),
            Op::ShowAction(index) => {
                if let Some(seat) = game.pending_resolution().map(|c| c.seat()) {
                    match game.resolve_choice(
                        state,
                        board,
                        seat,
                        ti4_core::resolution::ResolutionDecision::ShowAction(index),
                    ) {
                        Ok(()) => self.mode(Mode::Idle),
                        Err(e) => self.error = e.into(),
                    }
                }
            }
            Op::Ground(p) => self.form.production.planet = Some(p),
            Op::Submit => self.submit(game, state, board),
            Op::Skip => match self.mode.clone() {
                Mode::KeleresLanding => match game.resolve_keleres_landing(state, None) {
                    Ok(()) => self.mode(Mode::Idle),
                    Err(e) => self.error = e.into(),
                },
                Mode::Custodians => match game.resolve_custodians(state, None) {
                    Ok(()) => self.mode(Mode::Idle),
                    Err(e) => self.error = e.into(),
                },
                Mode::Agenda => {
                    if let Some(seat) = game.agenda.current(game.speaker) {
                        if game
                            .agenda
                            .session
                            .as_ref()
                            .is_some_and(|s| s.tied.is_empty())
                        {
                            match game.cast_vote(state, board, seat, None, &Default::default()) {
                                Ok(()) => self.mode(Mode::Idle),
                                Err(e) => self.error = e.into(),
                            }
                        }
                    }
                }
                Mode::Status(seat) => self.advance_status(game, state, seat),
                Mode::Strategy => match game.decline() {
                    Ok(()) if game.strategy.is_some() => self.strategy_mode(game, state),
                    Ok(()) => self.mode(Mode::Idle),
                    Err(e) => self.error = e.into(),
                },
                _ => {}
            },
        }
    }

    /// Return true while the form owns input.
    pub fn update(
        &mut self,
        game: &mut Game,
        state: &mut TacticalState,
        board: &Board,
        busy: bool,
    ) -> bool {
        if !game.exploration.trait_choices.is_empty() && !matches!(self.mode, Mode::ExploreTrait) {
            self.mode(Mode::ExploreTrait);
        }
        if game.pending_trade_agreement().is_some() && !matches!(self.mode, Mode::TradeAgreement) {
            self.mode(Mode::TradeAgreement);
        }
        if game.pending_research_agreement().is_some()
            && !matches!(self.mode, Mode::ResearchAgreement)
        {
            self.mode(Mode::ResearchAgreement);
        }
        if game.pending_cybernetic_enhancements().is_some()
            && !matches!(self.mode, Mode::CyberneticEnhancements)
        {
            self.mode(Mode::CyberneticEnhancements);
        }
        if game.pending_turn_note().is_some() && !matches!(self.mode, Mode::TurnNote) {
            self.mode(Mode::TurnNote);
        }
        if game.pending_peace_accords().is_some() && !matches!(self.mode, Mode::PeaceAccords) {
            self.mode(Mode::PeaceAccords);
        }
        if game.pending_resolution().is_some() && !matches!(self.mode, Mode::Directive) {
            self.mode(Mode::Directive);
            if let Some(ti4_core::resolution::ResolutionChoice::AgencyProduction {
                seat,
                source,
                ..
            }) = game.pending_resolution()
            {
                self.form.production.planet = game
                    .agency_source(state, *seat, *source)
                    .and_then(|(_, planet, _)| planet);
            }
            if let Some(ti4_core::resolution::ResolutionChoice::RiderCommands { seat, count }) =
                game.pending_resolution()
            {
                self.form.allocation.tactical =
                    (*count).min(game.reinforcements(state, *seat) as u8);
            }
            if let Some(ti4_core::resolution::ResolutionChoice::CustodiaVigilia { seat }) =
                game.pending_resolution()
            {
                self.form.allocation.tactical = 2.min(game.reinforcements(state, *seat) as u8);
            }
        }
        if game.pending_antivirus().is_some() && !matches!(self.mode, Mode::Antivirus) {
            self.mode(Mode::Antivirus);
        }
        if game.pending_foresight().is_some() && !matches!(self.mode, Mode::Foresight) {
            self.mode(Mode::Foresight);
        }
        if game.pending_resolution().is_none()
            && game.pending_galactic_threat().is_some()
            && !matches!(self.mode, Mode::GalacticThreat)
        {
            self.mode(Mode::GalacticThreat);
        }
        if game.pending_pillage().is_some() && !matches!(self.mode, Mode::Pillage) {
            self.mode(Mode::Pillage);
        }
        if game.pending_political_secret().is_some()
            && game.pending_quash().is_none()
            && !matches!(self.mode, Mode::PoliticalSecret)
        {
            self.mode(Mode::PoliticalSecret);
        }
        if (game.pending_quash().is_some()
            || game.pending_veto().is_some()
            || game.pending_pressure().is_some())
            && !matches!(self.mode, Mode::Quash)
        {
            self.mode(Mode::Quash);
        }
        if game.pending_keleres_rider().is_some() && !matches!(self.mode, Mode::KeleresRider) {
            self.mode(Mode::KeleresRider);
        }
        if game.pending_action_rider().is_some() && !matches!(self.mode, Mode::ActionRider(_)) {
            self.mode(Mode::ActionRider(None));
        }
        if game.pending_odlynn().is_some() && !matches!(self.mode, Mode::Odlynn) {
            self.mode(Mode::Odlynn);
        }
        if game.pending_committee().is_some() && !matches!(self.mode, Mode::Committee) {
            self.mode(Mode::Committee);
        }
        if game.pending_political_secret().is_none() && game.turns.phase() == &Phase::Agenda {
            if let Some(seat) = game.agenda.current(game.speaker) {
                if game.political_secret_blocks(seat)
                    && !game.can_use_commander(state, seat, "xxcha")
                    && game
                        .agenda
                        .session
                        .as_ref()
                        .is_some_and(|s| s.tied.is_empty())
                {
                    if let Err(e) = game.cast_vote(state, board, seat, None, &Default::default()) {
                        self.error = e.into();
                    }
                    self.mode(Mode::Idle);
                    return true;
                }
            }
        }
        if !busy && state.fleet_violation().is_some() && !matches!(self.mode, Mode::Fleet) {
            self.mode(Mode::Fleet);
        }
        if matches!(self.mode, Mode::Fleet) && state.fleet_violation().is_none() {
            self.mode(Mode::Idle);
        }
        if game.pending_secret_discard().is_some() && !matches!(self.mode, Mode::DiscardSecret) {
            self.mode(Mode::DiscardSecret);
        } else if game.pending_secret_discard().is_none()
            && game.pending_action_discard().is_some()
            && !matches!(self.mode, Mode::DiscardAction)
        {
            self.mode(Mode::DiscardAction);
        }
        if matches!(self.mode, Mode::Idle) {
            if game.winner.is_some() {
                self.mode(Mode::Winner);
            } else if game.starting_technology_choice(state).is_some() {
                self.mode(Mode::StartingTechnology);
            } else if game.starting_secret_choice().is_some() {
                self.mode(Mode::StartingSecret);
            } else if game.custodians.is_some() {
                self.mode(Mode::Custodians);
            } else if game.keleres_landing.is_some() {
                self.mode(Mode::KeleresLanding);
            } else if !game.exploration.pending.is_empty() {
                self.mode(Mode::Explore);
            } else if game.strategy.is_some() {
                self.strategy_mode(game, state);
            } else if matches!(game.turns.phase(), Phase::Draft { .. }) {
                self.mode(Mode::Draft);
            } else if game.turns.phase() == &Phase::Agenda {
                self.mode(Mode::Agenda);
            } else if game.turns.phase() == &Phase::Status {
                if game.pending_mitosis().is_some() {
                    self.mode(Mode::Mitosis);
                } else if !game.status_started() {
                    self.mode(Mode::Status(self.human.unwrap_or(0)));
                } else if let Some((seat, count)) = game.pending_allocation() {
                    self.mode(Mode::Allocate(seat, count));
                    self.form.allocation.tactical = count;
                } else {
                    match game.next_round(board, state) {
                        Ok(()) => self.mode(Mode::Idle),
                        Err(e) => self.error = e.into(),
                    }
                }
            } else if !busy {
                if is_key_pressed(KeyCode::S) && game.can_act(state) {
                    self.mode(Mode::Strategies);
                } else if is_key_pressed(KeyCode::G) {
                    let owner = self.human.unwrap_or(game.turns.active());
                    if game.can_use_hacan_agent(state, owner) {
                        self.mode(Mode::HacanAgent(owner));
                    } else if game.can_use_arborec_agent(state, owner) {
                        self.mode(Mode::ArborecAgent(owner));
                    } else if game.can_use_nekro_agent(state, owner) {
                        self.mode(Mode::NekroAgent(owner));
                    } else if game.can_use_xxcha_agent(state, owner) {
                        self.mode(Mode::XxchaAgent(owner));
                    }
                } else if is_key_pressed(KeyCode::R) && game.can_act(state) {
                    self.mode(Mode::Fragments);
                } else if is_key_pressed(KeyCode::J)
                    && !game
                        .psychoarchaeology_planets(state, game.turns.active())
                        .is_empty()
                {
                    self.show_psychoarchaeology();
                } else if is_key_pressed(KeyCode::X) && game.can_act(state) {
                    self.mode(Mode::Components);
                } else if is_key_pressed(KeyCode::T) {
                    self.mode(Mode::TradePartners);
                } else if is_key_pressed(KeyCode::E) {
                    if let Err(e) = game.end_turn(state) {
                        self.error = e.into();
                    }
                    return true;
                }
            }
        }
        if matches!(self.mode, Mode::Idle) {
            return false;
        }
        if matches!(self.mode, Mode::Winner) {
            return true;
        }
        let (_, rows) = self.rows(game, state, board);
        let visible = (((screen_height() - 190.0) / 27.0) as usize).max(1);
        if is_key_pressed(KeyCode::Up) {
            self.cursor = self.cursor.saturating_sub(1);
        }
        if is_key_pressed(KeyCode::Down) {
            self.cursor = (self.cursor + 1).min(rows.len().saturating_sub(1));
        }
        let wheel = mouse_wheel().1;
        if wheel > 0.0 {
            self.scroll = self.scroll.saturating_sub(3);
        }
        if wheel < 0.0 {
            self.scroll = (self.scroll + 3).min(rows.len().saturating_sub(visible));
        }
        if is_key_pressed(KeyCode::Up) || is_key_pressed(KeyCode::Down) {
            if self.cursor < self.scroll {
                self.scroll = self.cursor;
            }
            if self.cursor >= self.scroll + visible {
                self.scroll = self.cursor + 1 - visible;
            }
        }
        let mouse: Vec2 = mouse_position().into();
        if is_mouse_button_pressed(MouseButton::Left) {
            let index = ((mouse.y - 104.0) / 27.0).floor() as i32;
            if index >= 0 && (index as usize) < visible && mouse.y >= 104.0 {
                self.cursor = self.scroll + index as usize;
                if let Some(item) = rows.get(self.cursor) {
                    self.operate(item.op.clone(), game, state, board);
                }
                return true;
            }
        }
        if matches!(self.mode, Mode::Agenda) && is_key_pressed(KeyCode::T) {
            self.mode(Mode::AgendaTradeActors);
        } else if is_key_pressed(KeyCode::Escape) {
            match self.mode.clone() {
                Mode::TradeAgreement
                | Mode::ResearchAgreement
                | Mode::CyberneticEnhancements
                | Mode::TurnNote
                | Mode::PeaceAccords
                | Mode::Directive
                | Mode::GalacticThreat
                | Mode::KeleresRider
                | Mode::Odlynn
                | Mode::ActionRider(_)
                | Mode::Committee
                | Mode::Quash
                | Mode::Foresight
                | Mode::Pillage
                | Mode::PoliticalSecret
                | Mode::Antivirus
                | Mode::ExploreTrait => {}
                Mode::Strategies => self.mode(Mode::Idle),
                Mode::PublicSecrets => self.mode(Mode::Idle),
                Mode::Score(seat, _) => self.mode(Mode::Status(seat)),
                Mode::SecretScore(seat, _) => self.mode(Mode::Status(seat)),
                Mode::Freelancers => self.mode(Mode::Explore),
                Mode::Fragments => self.mode(Mode::Idle),
                Mode::Psychoarchaeology => self.mode(Mode::Idle),
                Mode::HacanAgent(_) => self.mode(Mode::Idle),
                Mode::ArborecAgent(_) => self.mode(Mode::Idle),
                Mode::NekroAgent(_) => self.mode(Mode::Idle),
                Mode::XxchaAgent(_) => self.mode(Mode::Idle),
                Mode::Components => self.mode(Mode::Idle),
                Mode::Terraform(_) => self.mode(Mode::Components),
                Mode::Component(_) => self.mode(Mode::Components),
                Mode::TradePartners
                | Mode::Trade
                | Mode::AgendaTradeActors
                | Mode::AgendaTradePartners(_) => self.mode(Mode::Idle),
                _ => {}
            }
        } else if is_key_pressed(KeyCode::D) {
            self.operate(Op::Skip, game, state, board);
        } else if is_key_pressed(KeyCode::Space)
            || (is_key_pressed(KeyCode::Enter)
                && matches!(
                    self.mode,
                    Mode::StartingTechnology
                        | Mode::StartingSecret
                        | Mode::DiscardSecret
                        | Mode::DiscardAction
                        | Mode::Draft
                        | Mode::DraftRecipient(_)
                        | Mode::Strategies
                        | Mode::AgendaTradeActors
                        | Mode::AgendaTradePartners(_)
                        | Mode::ArborecAgent(_)
                        | Mode::NekroAgent(_)
                        | Mode::TradeAgreement
                        | Mode::ResearchAgreement
                        | Mode::CyberneticEnhancements
                        | Mode::TurnNote
                        | Mode::PeaceAccords
                        | Mode::Directive
                        | Mode::GalacticThreat
                        | Mode::KeleresRider
                        | Mode::Odlynn
                        | Mode::ActionRider(_)
                        | Mode::Committee
                        | Mode::Quash
                        | Mode::Foresight
                        | Mode::Pillage
                        | Mode::PoliticalSecret
                        | Mode::Antivirus
                        | Mode::ExploreTrait
                        | Mode::Status(_)
                ))
        {
            if let Some(item) = rows.get(self.cursor) {
                self.operate(item.op.clone(), game, state, board);
            }
        } else if is_key_pressed(KeyCode::Enter) {
            self.operate(Op::Submit, game, state, board);
        }
        true
    }

    pub fn draw(&self, game: &Game, state: &TacticalState, board: &Board) {
        if matches!(self.mode, Mode::Idle) {
            return;
        }
        draw_rectangle(
            0.0,
            0.0,
            screen_width(),
            screen_height(),
            Color::from_rgba(8, 13, 23, 245),
        );
        let (title, rows) = self.rows(game, state, board);
        draw_text(&title, 32.0, 45.0, 28.0, SKYBLUE);
        draw_text("TWILIGHT IMPERIUM", 32.0, 76.0, 16.0, LIGHTGRAY);
        if matches!(self.mode, Mode::Winner) {
            if let Some(seat) = game.winner {
                draw_text(
                    &format!("{} wins", game.players[seat].faction),
                    32.0,
                    128.0,
                    26.0,
                    GOLD,
                );
            }
            return;
        }
        let visible = (((screen_height() - 190.0) / 27.0) as usize).max(1);
        for (i, item) in rows.iter().enumerate().skip(self.scroll).take(visible) {
            let y = 104.0 + (i - self.scroll) as f32 * 27.0;
            if i == self.cursor {
                draw_rectangle(
                    24.0,
                    y,
                    if matches!(
                        self.mode,
                        Mode::StartingSecret | Mode::DiscardSecret | Mode::DiscardAction
                    ) || (matches!(self.mode, Mode::Directive)
                        && matches!(
                            game.pending_resolution(),
                            Some(ti4_core::resolution::ResolutionChoice::InsiderInformation { .. })
                        ))
                    {
                        screen_width() * 0.50
                    } else {
                        screen_width() - 48.0
                    },
                    26.0,
                    Color::from_rgba(32, 57, 79, 255),
                );
            }
            draw_text(
                &item.label,
                36.0,
                y + 20.0,
                19.0,
                if i == self.cursor { GOLD } else { WHITE },
            );
        }
        if matches!(
            self.mode,
            Mode::StartingSecret | Mode::DiscardSecret | Mode::DiscardAction
        ) {
            let cards = match self.mode {
                Mode::StartingSecret => game.starting_secret_choice().map(|(_, cards)| cards),
                Mode::DiscardSecret => game
                    .pending_secret_discard()
                    .map(|seat| game.players[seat].secrets.as_slice()),
                Mode::DiscardAction => game
                    .pending_action_discard()
                    .map(|seat| game.players[seat].actions.as_slice()),
                _ => None,
            };
            if let Some(card) = cards.and_then(|cards| cards.get(self.cursor)) {
                let x = screen_width() * 0.55;
                let mut line = String::new();
                let mut y = 130.0;
                for word in card.text.split_whitespace() {
                    let next = if line.is_empty() {
                        word.to_owned()
                    } else {
                        format!("{line} {word}")
                    };
                    if !line.is_empty()
                        && measure_text(&next, None, 18, 1.0).width > screen_width() - x - 28.0
                    {
                        draw_text(&line, x, y, 18.0, LIGHTGRAY);
                        y += 23.0;
                        line = word.to_owned();
                    } else {
                        line = next;
                    }
                }
                draw_text(&line, x, y, 18.0, LIGHTGRAY);
                draw_text(&card.phase, x, y + 32.0, 18.0, SKYBLUE);
            }
        }
        if matches!(self.mode, Mode::Directive) {
            if let Some(ti4_core::resolution::ResolutionChoice::InsiderInformation {
                cards, ..
            }) = game.pending_resolution()
            {
                if let Some(card) = cards.get(self.cursor) {
                    let x = screen_width() * 0.55;
                    let text = format!("{}  {}", card.text1, card.text2);
                    let mut line = String::new();
                    let mut y = 130.0;
                    for word in text.split_whitespace() {
                        let next = if line.is_empty() {
                            word.to_owned()
                        } else {
                            format!("{line} {word}")
                        };
                        if !line.is_empty()
                            && measure_text(&next, None, 18, 1.0).width > screen_width() - x - 28.0
                        {
                            draw_text(&line, x, y, 18.0, LIGHTGRAY);
                            y += 23.0;
                            line = word.to_owned();
                        } else {
                            line = next;
                        }
                    }
                    draw_text(&line, x, y, 18.0, LIGHTGRAY);
                }
            }
        }
        if matches!(self.mode, Mode::Agenda) {
            if let Some(session) = &game.agenda.session {
                let x = screen_width() * 0.55;
                let card = session.visible_card(self.agenda_viewer(game), game.speaker);
                let text = if card.text2.is_empty() {
                    card.text1.clone()
                } else {
                    format!("{}  {}", card.text1, card.text2)
                };
                let mut line = String::new();
                let mut y = 130.0;
                for word in text.split_whitespace() {
                    let next = if line.is_empty() {
                        word.to_owned()
                    } else {
                        format!("{line} {word}")
                    };
                    if !line.is_empty()
                        && measure_text(&next, None, 18, 1.0).width > screen_width() - x - 28.0
                    {
                        draw_text(&line, x, y, 18.0, LIGHTGRAY);
                        y += 23.0;
                        line = word.to_owned();
                    } else {
                        line = next;
                    }
                }
                draw_text(&line, x, y, 18.0, LIGHTGRAY);
            }
        }
        if matches!(self.mode, Mode::Explore) {
            if let Some(offer) = game.exploration.pending.front() {
                let x = screen_width() * 0.53;
                let mut line = String::new();
                let mut y = 130.0;
                for word in offer.card.text.split_whitespace() {
                    let next = if line.is_empty() {
                        word.to_owned()
                    } else {
                        format!("{line} {word}")
                    };
                    if !line.is_empty()
                        && measure_text(&next, None, 20, 1.0).width > screen_width() - x - 32.0
                    {
                        draw_text(&line, x, y, 20.0, LIGHTGRAY);
                        y += 25.0;
                        line = word.to_owned();
                    } else {
                        line = next;
                    }
                }
                draw_text(&line, x, y, 20.0, LIGHTGRAY);
            }
        }
        draw_text(&self.error, 32.0, screen_height() - 55.0, 18.0, ORANGE);
        let hint = match self.mode {
            Mode::GalacticThreat | Mode::KeleresRider | Mode::Odlynn => {
                "Click / Space / Enter: choose prediction | Arrows: navigate"
            }
            Mode::Agenda if game.agenda.single_vote() => {
                "Select outcome | Enter: cast 1 vote | D: abstain"
            }
            Mode::Agenda => "Select outcome and planets | Enter: vote | D: abstain",
            Mode::PublicSecrets => "Public information | Esc: close",
            Mode::DiscardAction => "Click / Space / Enter: discard card | Arrows: navigate",
            Mode::StartingTechnology => {
                "Click / Space / Enter: choose technology | Arrows: navigate"
            }
            Mode::StartingSecret | Mode::DiscardSecret => {
                "Click / Space / Enter: choose objective | Arrows: navigate"
            }
            Mode::Draft | Mode::Strategies | Mode::Status(_) => {
                "Click / Space: select | Arrows: navigate | D: skip status"
            }
            _ => "Click / Space: select | Enter: confirm | D: decline secondary | Esc: back",
        };
        draw_text(hint, 32.0, screen_height() - 25.0, 18.0, SKYBLUE);
    }
}

fn strategy_name(card: u8) -> &'static str {
    match card {
        1 => "1  Leadership",
        2 => "2  Diplomacy",
        3 => "3  Politics",
        4 => "4  Construction",
        5 => "5  Trade",
        6 => "6  Warfare",
        7 => "7  Technology",
        8 => "8  Imperial",
        _ => "Unknown",
    }
}
