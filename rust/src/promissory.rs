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
}

impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Self::SupportForTheThrone => "Support for the Throne",
            Self::Alliance => "Alliance",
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
    for kind in [Kind::SupportForTheThrone, Kind::Alliance] {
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
    /// Resolve notes that enter a play area immediately upon receipt.
    pub(crate) fn receive_note(&mut self, index: usize, recipient: Seat) {
        let note = &mut self.notes[index];
        note.holder = recipient;
        if recipient != note.owner {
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
