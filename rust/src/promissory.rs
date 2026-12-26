//! Promissory notes retain their original owner when transferred. Notes in a
//! play area cannot be traded until they return to their owner.
use crate::{
    board::Board,
    game::Game,
    hex::Hex,
    tactical::{Activation, Seat, TacticalState},
};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Kind {
    SupportForTheThrone,
    Alliance,
    TradeAgreement,
    Ceasefire,
    PoliticalSecret,
    TradeConvoys,
    Terraform,
    ResearchAgreement,
    CyberneticEnhancements,
    MilitarySupport,
    SpyNet,
    PromiseOfProtection,
    Antivirus,
    KeleresRider,
    Unavailable,
}

impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Self::SupportForTheThrone => "Support for the Throne",
            Self::Alliance => "Alliance",
            Self::TradeAgreement => "Trade Agreement",
            Self::Ceasefire => "Ceasefire",
            Self::PoliticalSecret => "Political Secret",
            Self::TradeConvoys => "Trade Convoys",
            Self::Terraform => "Terraform",
            Self::ResearchAgreement => "Research Agreement",
            Self::CyberneticEnhancements => "Cybernetic Enhancements",
            Self::MilitarySupport => "Military Support",
            Self::SpyNet => "Spy Net",
            Self::PromiseOfProtection => "Promise of Protection",
            Self::Antivirus => "Antivirus",
            Self::KeleresRider => "Keleres Rider",
            Self::Unavailable => "Unavailable",
        }
    }

    fn faction(self) -> Option<&'static str> {
        match self {
            Self::TradeConvoys => Some("hacan"),
            Self::Terraform => Some("titans"),
            Self::ResearchAgreement => Some("jolnar"),
            Self::CyberneticEnhancements => Some("l1z1x"),
            Self::MilitarySupport => Some("sol"),
            Self::SpyNet => Some("yssaril"),
            Self::PromiseOfProtection => Some("mentak"),
            Self::Antivirus => Some("nekro"),
            Self::KeleresRider => Some("keleres"),
            _ => None,
        }
    }

    pub fn available(self) -> bool {
        self != Self::Unavailable
    }

    fn belongs_to(self, faction: &str) -> bool {
        self.faction()
            .is_none_or(|f| f == faction || (f == "keleres" && faction.starts_with("keleres")))
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Note {
    pub kind: Kind,
    pub owner: Seat,
    pub holder: Seat,
    pub in_play: bool,
    #[serde(default)]
    pub attached_planet: Option<(Hex, String)>,
}

pub(crate) fn starting_notes(factions: &[String]) -> Vec<Note> {
    let mut notes = Vec::new();
    add_missing_notes(&mut notes, factions);
    notes
}

pub(crate) fn add_missing_notes(notes: &mut Vec<Note>, factions: &[String]) {
    // Earlier saves included every supported faction note for every seat.
    // Keep indices stable while removing cards belonging to absent factions.
    for note in notes.iter_mut() {
        if !factions
            .get(note.owner)
            .is_some_and(|f| note.kind.belongs_to(f))
        {
            note.kind = Kind::Unavailable;
            note.in_play = false;
            note.attached_planet = None;
        }
    }
    // Append new kinds so existing note indices remain stable in saves.
    for kind in [
        Kind::SupportForTheThrone,
        Kind::Alliance,
        Kind::TradeAgreement,
        Kind::Ceasefire,
        Kind::PoliticalSecret,
        Kind::TradeConvoys,
        Kind::Terraform,
        Kind::ResearchAgreement,
        Kind::CyberneticEnhancements,
        Kind::MilitarySupport,
        Kind::SpyNet,
        Kind::PromiseOfProtection,
        Kind::Antivirus,
        Kind::KeleresRider,
    ] {
        for (owner, faction) in factions.iter().enumerate() {
            if !kind.belongs_to(faction) {
                continue;
            }
            if !notes.iter().any(|n| n.kind == kind && n.owner == owner) {
                notes.push(Note {
                    kind,
                    owner,
                    holder: owner,
                    in_play: false,
                    attached_planet: None,
                });
            }
        }
    }
}

impl Game {
    pub fn pending_antivirus(&self) -> Option<(Seat, Seat)> {
        let note = self.notes.get(self.pending_antivirus?)?;
        Some((note.holder, note.owner))
    }

    pub fn resolve_antivirus(&mut self, holder: Seat, play: bool) -> Result<(), &'static str> {
        let (recipient, _) = self.pending_antivirus().ok_or("No Antivirus window")?;
        if holder != recipient {
            return Err("This Antivirus belongs to another player");
        }
        let index = self.pending_antivirus.take().unwrap();
        if play {
            self.notes[index].in_play = true;
        }
        Ok(())
    }

    pub fn antivirus_blocks(&self, nekro: Seat, opponent: Seat) -> bool {
        self.notes.iter().any(|n| {
            n.kind == Kind::Antivirus && n.in_play && n.owner == nekro && n.holder == opponent
        })
    }

    pub(crate) fn open_antivirus_window(&mut self, battle: &crate::combat::Battle) {
        self.pending_antivirus = self.notes.iter().position(|n| {
            n.kind == Kind::Antivirus
                && !n.in_play
                && n.holder != n.owner
                && (0..2).any(|side| battle.owner(side) == Some(n.holder))
        });
    }

    pub(crate) fn return_antivirus_in_system(&mut self, state: &TacticalState, system: Hex) {
        let active = self.turns.active();
        for note in &mut self.notes {
            if note.kind == Kind::Antivirus
                && note.in_play
                && note.holder == active
                && state.units.values().any(|u| {
                    u.owner == note.owner && crate::objectives::system(state, u) == Some(system)
                })
            {
                note.in_play = false;
                note.holder = note.owner;
            }
        }
    }
    pub fn can_play_promise_of_protection(&self, state: &TacticalState, index: usize) -> bool {
        self.can_act(state)
            && state.active.is_none()
            && self.notes.get(index).is_some_and(|n| {
                n.kind == Kind::PromiseOfProtection
                    && !n.in_play
                    && n.holder == self.turns.active()
                    && n.owner != n.holder
            })
    }

    pub fn play_promise_of_protection(
        &mut self,
        state: &TacticalState,
        index: usize,
    ) -> Result<(), &'static str> {
        if !self.can_play_promise_of_protection(state, index) {
            return Err("Promise of Protection unavailable");
        }
        self.turns
            .complete_action(state.technology.has(self.turns.active(), "fl"))?;
        self.notes[index].in_play = true;
        self.queue_keleres_component(self.turns.active(), false, state);
        Ok(())
    }

    pub fn pillage_protected(&self, mentak: Seat, victim: Seat) -> bool {
        self.notes.iter().any(|n| {
            n.kind == Kind::PromiseOfProtection
                && n.in_play
                && n.owner == mentak
                && n.holder == victim
        })
    }

    /// Capture start-of-turn triggers before the active player takes an action.
    pub(crate) fn queue_start_turn_notes(&mut self) {
        let active = self.turns.active();
        self.pending_turn_notes = self
            .notes
            .iter()
            .enumerate()
            .filter_map(|(i, n)| {
                if n.in_play || n.owner == n.holder {
                    return None;
                }
                let triggered = match n.kind {
                    Kind::MilitarySupport => n.owner == active,
                    Kind::SpyNet => n.holder == active,
                    _ => false,
                };
                triggered.then_some(i)
            })
            .collect();
        if !self.agenda.laws.is_empty() {
            if let Some(seat) = self
                .players
                .iter()
                .position(|p| p.faction.starts_with("keleres"))
            {
                self.resolutions
                    .push_back(crate::resolution::ResolutionChoice::KeleresLawOrder { seat });
            }
        }
    }

    pub fn pending_turn_note(&self) -> Option<(Kind, Seat, Seat)> {
        let note = self.notes.get(*self.pending_turn_notes.first()?)?;
        Some((note.kind, note.holder, note.owner))
    }

    pub fn military_support_planets(
        &self,
        state: &TacticalState,
        holder: Seat,
    ) -> Vec<(Hex, String)> {
        state
            .planet_owners
            .iter()
            .filter(|(key, &owner)| {
                owner == holder && !state.planet_info.get(*key).is_some_and(|p| p.blocked)
            })
            .map(|(key, _)| key.clone())
            .collect()
    }

    /// Resolve a start-of-turn note. A declined note remains in its holder's hand.
    pub fn resolve_turn_note(
        &mut self,
        state: &mut TacticalState,
        holder: Seat,
        play: bool,
        planet: Option<(Hex, String)>,
        card: Option<usize>,
    ) -> Result<(), &'static str> {
        let (kind, recipient, owner) = self.pending_turn_note().ok_or("No start-of-turn note")?;
        if holder != recipient {
            return Err("This note belongs to another player");
        }
        let index = self.pending_turn_notes[0];
        if play {
            match kind {
                Kind::MilitarySupport => {
                    if card.is_some()
                        || planet.as_ref().is_some_and(|p| {
                            !self.military_support_planets(state, holder).contains(p)
                        })
                    {
                        return Err("Choose a controlled planet");
                    }
                    if let Some((system, planet)) = planet {
                        for _ in 0..2 {
                            Self::place_unit(
                                state,
                                holder,
                                crate::tactical::Kind::Infantry,
                                crate::tactical::Location::Planet {
                                    system,
                                    planet: planet.clone(),
                                },
                            )?;
                        }
                    }
                    self.players[owner].strategic = self.players[owner].strategic.saturating_sub(1);
                }
                Kind::SpyNet => {
                    if planet.is_some() {
                        return Err("Choose an action card");
                    }
                    let i = card.ok_or("Choose an action card")?;
                    if i >= self.players[owner].actions.len() {
                        return Err("Action card unavailable");
                    }
                    let action = self.players[owner].actions.remove(i);
                    self.players[holder].actions.push(action);
                    self.queue_action_limit(holder);
                }
                _ => return Err("Invalid start-of-turn note"),
            }
            self.notes[index].holder = owner;
        }
        self.pending_turn_notes.remove(0);
        Ok(())
    }

    pub fn pending_cybernetic_enhancements(&self) -> Option<(Seat, Seat)> {
        let index = *self.pending_cybernetic.first()?;
        let note = self.notes.get(index)?;
        Some((note.holder, note.owner))
    }

    pub fn resolve_cybernetic_enhancements(
        &mut self,
        holder: Seat,
        play: bool,
    ) -> Result<(), &'static str> {
        let (recipient, _) = self
            .pending_cybernetic_enhancements()
            .ok_or("No Cybernetic Enhancements window")?;
        if recipient != holder {
            return Err("This note belongs to another player");
        }
        let index = self.pending_cybernetic[0];
        if play {
            let pending = self
                .status_pending
                .as_mut()
                .ok_or("Status allocation unavailable")?;
            *pending
                .get_mut(&holder)
                .ok_or("Status allocation unavailable")? += 1;
            self.notes[index].holder = self.notes[index].owner;
        }
        self.pending_cybernetic.remove(0);
        Ok(())
    }

    /// Research is distinct from gaining a technology without research.
    pub(crate) fn research_technology(
        &mut self,
        state: &mut TacticalState,
        seat: Seat,
        alias: &str,
        planets: &[String],
        aida: bool,
    ) -> Result<(), &'static str> {
        use crate::relics::ProphetsTearsUse;
        let tears = self.prophets_tears_use(seat);
        if tears.is_some() && !self.relic_ready(seat, "prophetstears") {
            return Err("Prophet's Tears unavailable");
        }
        state.research_with_ignore(
            seat,
            alias,
            planets,
            aida,
            tears == Some(ProphetsTearsUse::IgnorePrerequisite),
        )?;
        if let Some(choice) = tears {
            self.exhaust_relic(seat, "prophetstears")?;
            self.prophets_tears_use.remove(&seat);
            if choice == ProphetsTearsUse::DrawAction {
                self.draw_actions(seat, 1);
            }
        }
        self.record_technology_gain(state, seat);
        self.queue_revolution_research(state, seat);
        if state.technology.catalog.cards[alias].faction.is_none() {
            for (index, note) in self.notes.iter().enumerate() {
                if note.kind == Kind::ResearchAgreement
                    && note.owner == seat
                    && note.holder != seat
                    && !note.in_play
                    && state.technology.can_gain(note.holder, alias)
                {
                    self.pending_research_agreements
                        .push((index, alias.to_owned()));
                }
            }
        }
        Ok(())
    }

    pub fn pending_research_agreement(&self) -> Option<(Seat, Seat, &str)> {
        let (index, alias) = self.pending_research_agreements.first()?;
        let note = self.notes.get(*index)?;
        Some((note.holder, note.owner, alias))
    }

    pub fn resolve_research_agreement(
        &mut self,
        state: &mut TacticalState,
        holder: Seat,
        play: bool,
    ) -> Result<(), &'static str> {
        let (recipient, _, alias) = self
            .pending_research_agreement()
            .ok_or("No Research Agreement window")?;
        if recipient != holder {
            return Err("This Research Agreement belongs to another player");
        }
        let alias = alias.to_owned();
        let index = self.pending_research_agreements[0].0;
        if play {
            state.gain_technology(holder, &alias)?;
            self.record_technology_gain(state, holder);
            self.notes[index].holder = self.notes[index].owner;
            self.pending_research_agreements
                .retain(|(i, _)| *i != index);
        } else {
            self.pending_research_agreements.remove(0);
        }
        Ok(())
    }

    /// Terraform attaches permanently to an eligible controlled planet.
    pub fn terraform_targets(
        &self,
        state: &TacticalState,
        board: &Board,
        index: usize,
    ) -> Vec<(Hex, String)> {
        if !self.can_act(state)
            || state.active.is_some()
            || !self.notes.get(index).is_some_and(|n| {
                n.kind == Kind::Terraform
                    && !n.in_play
                    && n.holder == self.turns.active()
                    && n.owner != n.holder
            })
        {
            return Vec::new();
        }
        let seat = self.turns.active();
        state
            .planet_owners
            .iter()
            .filter(|(key, &owner)| {
                owner == seat
                    && key.1 != "mr"
                    && board.get(key.0).is_some_and(|t| t.faction.is_none())
                    && state.production.resources.contains_key(*key)
                    && state.production.influence.contains_key(*key)
            })
            .map(|(key, _)| key.clone())
            .collect()
    }

    pub fn play_terraform(
        &mut self,
        state: &mut TacticalState,
        board: &Board,
        index: usize,
        target: (Hex, String),
    ) -> Result<(), &'static str> {
        if !self
            .terraform_targets(state, board, index)
            .contains(&target)
        {
            return Err("Choose an eligible Terraform planet");
        }
        let seat = self.turns.active();
        self.turns
            .complete_action(state.technology.has(seat, "fl"))?;
        let resources = state.production.resources.get_mut(&target).unwrap();
        *resources = resources.saturating_add(1);
        let influence = state.production.influence.get_mut(&target).unwrap();
        *influence = influence.saturating_add(1);
        let info = state.planet_info.entry(target.clone()).or_default();
        info.trait_name = Some("CULTURAL, HAZARDOUS, INDUSTRIAL".into());
        info.attachments = info.attachments.saturating_add(1);
        self.notes[index].in_play = true;
        self.notes[index].attached_planet = Some(target);
        self.queue_keleres_component(seat, false, state);
        Ok(())
    }

    pub fn has_trade_convoys(&self, seat: Seat) -> bool {
        self.notes
            .iter()
            .any(|n| n.kind == Kind::TradeConvoys && n.in_play && n.holder == seat)
    }

    pub fn can_play_trade_convoys(
        &self,
        state: &crate::tactical::TacticalState,
        index: usize,
    ) -> bool {
        self.can_act(state)
            && state.active.is_none()
            && self.notes.get(index).is_some_and(|n| {
                n.kind == Kind::TradeConvoys
                    && !n.in_play
                    && n.holder == self.turns.active()
                    && n.owner != n.holder
            })
    }

    /// Playing Trade Convoys is a component action.
    pub fn play_trade_convoys(
        &mut self,
        state: &crate::tactical::TacticalState,
        index: usize,
    ) -> Result<(), &'static str> {
        if !self.can_play_trade_convoys(state, index) {
            return Err("Trade Convoys unavailable");
        }
        self.turns
            .complete_action(state.technology.has(self.turns.active(), "fl"))?;
        self.notes[index].in_play = true;
        self.queue_keleres_component(self.turns.active(), false, state);
        Ok(())
    }

    /// Resolve notes that enter a play area immediately upon receipt.
    pub(crate) fn receive_note(&mut self, index: usize, recipient: Seat) {
        let note = &mut self.notes[index];
        note.holder = recipient;
        if recipient != note.owner
            && matches!(note.kind, Kind::SupportForTheThrone | Kind::Alliance)
        {
            note.in_play = true;
            if note.kind == Kind::SupportForTheThrone {
                let player = &mut self.players[recipient];
                player.points = player.points.saturating_add(1);
                if player.points >= 10 {
                    self.winner = Some(recipient);
                }
            }
        }
    }

    /// Replenishment opens a window even at the commodity limit.
    pub(crate) fn queue_trade_agreement(&mut self, owner: Seat) {
        for (index, note) in self.notes.iter().enumerate() {
            if note.kind == Kind::TradeAgreement
                && note.owner == owner
                && note.holder != owner
                && !note.in_play
                && !self.pending_trade_agreements.contains(&index)
            {
                self.pending_trade_agreements.push(index);
            }
        }
    }

    pub fn pending_trade_agreement(&self) -> Option<(usize, Seat, Seat)> {
        let &index = self.pending_trade_agreements.first()?;
        let note = self.notes.get(index)?;
        Some((index, note.holder, note.owner))
    }

    /// The holder may play the note to receive the owner's commodities.
    pub fn resolve_trade_agreement(
        &mut self,
        state: &mut crate::tactical::TacticalState,
        holder: Seat,
        play: bool,
    ) -> Result<(), &'static str> {
        let (index, recipient, owner) = self
            .pending_trade_agreement()
            .ok_or("No Trade Agreement window")?;
        if holder != recipient {
            return Err("This Trade Agreement belongs to another player");
        }
        if play {
            let amount = u16::from(self.players[owner].commodities);
            let total = state
                .production
                .trade_goods
                .get(&holder)
                .copied()
                .unwrap_or(0)
                .checked_add(amount)
                .ok_or("Trade goods overflow")?;
            state.production.trade_goods.insert(holder, total);
            if amount > 0 {
                state.production.trade_good_events.push(holder);
            }
            self.players[owner].commodities = 0;
            self.notes[index].holder = owner;
        }
        self.pending_trade_agreements.remove(0);
        self.collect_pillage(state);
        Ok(())
    }

    /// Ceasefire can be played immediately after its owner's system activation.
    pub fn ceasefire_window(&self, activation: &Activation) -> Option<(usize, Seat)> {
        if !activation.can_play_activation_card() || activation.movement_blocked() {
            return None;
        }
        let active = self.turns.active();
        self.notes.iter().enumerate().find_map(|(index, note)| {
            (note.kind == Kind::Ceasefire
                && note.owner == active
                && note.holder != active
                && activation.had_units(note.holder))
            .then_some((index, note.holder))
        })
    }

    pub fn play_ceasefire(
        &self,
        activation: &mut Activation,
        holder: Seat,
    ) -> Result<(), &'static str> {
        let (index, eligible) = self
            .ceasefire_window(activation)
            .ok_or("Ceasefire unavailable")?;
        if holder != eligible {
            return Err("This Ceasefire belongs to another player");
        }
        activation.block_movement(index);
        Ok(())
    }

    pub(crate) fn return_ceasefire(&mut self, activation: &Activation) {
        if let Some(index) = activation.ceasefire_note() {
            if let Some(note) = self.notes.get_mut(index) {
                note.holder = note.owner;
            }
        }
    }

    pub(crate) fn queue_political_secrets(&mut self) {
        self.pending_political_secrets = self
            .notes
            .iter()
            .enumerate()
            .filter_map(|(i, n)| {
                (n.kind == Kind::PoliticalSecret && n.holder != n.owner && !n.in_play).then_some(i)
            })
            .collect();
    }

    pub fn pending_political_secret(&self) -> Option<(usize, Seat, Seat)> {
        let crate::agenda::WhenAgenda::PoliticalSecret(index) = self.pending_when_agenda()? else {
            return None;
        };
        let note = self.notes.get(index)?;
        Some((index, note.holder, note.owner))
    }

    pub fn resolve_political_secret(
        &mut self,
        holder: Seat,
        play: bool,
    ) -> Result<(), &'static str> {
        let (index, recipient, _) = self
            .pending_political_secret()
            .ok_or("No Political Secret window")?;
        if holder != recipient {
            return Err("This Political Secret belongs to another player");
        }
        if play {
            self.notes[index].in_play = true;
            self.queue_political_secrets();
            if let Some(session) = self.agenda.session.as_mut() {
                if let Some(position) = session.reveal_order.iter().position(|&s| s == holder) {
                    session.when_cursor = (position + 1) % session.reveal_order.len();
                }
                session.veto_passed.clear();
                session.quash_decided = false;
            }
        } else {
            self.pending_political_secrets.retain(|&i| i != index);
        }
        Ok(())
    }

    pub fn political_secret_blocks(&self, seat: Seat) -> bool {
        self.notes
            .iter()
            .any(|n| n.kind == Kind::PoliticalSecret && n.in_play && n.owner == seat)
    }

    pub(crate) fn return_political_secrets(&mut self) {
        for note in &mut self.notes {
            if note.kind == Kind::PoliticalSecret && note.in_play {
                note.in_play = false;
                note.holder = note.owner;
            }
        }
    }

    /// Use the activation's initial position even if the units later move or die.
    pub(crate) fn return_play_area_notes(&mut self, active: Seat, activation: &Activation) {
        for note in &mut self.notes {
            if note.in_play
                && matches!(
                    note.kind,
                    Kind::SupportForTheThrone
                        | Kind::Alliance
                        | Kind::TradeConvoys
                        | Kind::PromiseOfProtection
                        | Kind::Antivirus
                )
                && note.holder == active
                && activation.had_units(note.owner)
            {
                if note.kind == Kind::SupportForTheThrone {
                    self.players[active].points = self.players[active].points.saturating_sub(1);
                }
                note.holder = note.owner;
                note.in_play = false;
            }
        }
    }
}
