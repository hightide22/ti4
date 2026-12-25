//! Promissory notes retain their original owner when transferred. Notes in a
//! play area cannot be traded until they return to their owner.
use crate::{
    game::Game,
    tactical::{Activation, Seat},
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
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Note {
    pub kind: Kind,
    pub owner: Seat,
    pub holder: Seat,
    pub in_play: bool,
}

pub(crate) fn starting_notes(seats: usize) -> Vec<Note> {
    let mut notes = Vec::new();
    add_missing_notes(&mut notes, seats);
    notes
}

pub(crate) fn add_missing_notes(notes: &mut Vec<Note>, seats: usize) {
    // Append new kinds so existing note indices remain stable in saves.
    for kind in [
        Kind::SupportForTheThrone,
        Kind::Alliance,
        Kind::TradeAgreement,
        Kind::Ceasefire,
        Kind::PoliticalSecret,
        Kind::TradeConvoys,
    ] {
        for owner in 0..seats {
            if !notes.iter().any(|n| n.kind == kind && n.owner == owner) {
                notes.push(Note {
                    kind,
                    owner,
                    holder: owner,
                    in_play: false,
                });
            }
        }
    }
}

impl Game {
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
            self.players[owner].commodities = 0;
            self.notes[index].holder = owner;
        }
        self.pending_trade_agreements.remove(0);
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
        let &index = self.pending_political_secrets.first()?;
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
        }
        self.pending_political_secrets.remove(0);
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
            if note.in_play && note.holder == active && activation.had_units(note.owner) {
                if note.kind == Kind::SupportForTheThrone {
                    self.players[active].points = self.players[active].points.saturating_sub(1);
                }
                note.holder = note.owner;
                note.in_play = false;
            }
        }
    }
}
