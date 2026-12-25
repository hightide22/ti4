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
}

impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Self::SupportForTheThrone => "Support for the Throne",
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
    (0..seats)
        .map(|owner| Note {
            kind: Kind::SupportForTheThrone,
            owner,
            holder: owner,
            in_play: false,
        })
        .collect()
}

impl Game {
    /// Resolve notes that enter a play area immediately upon receipt.
    pub(crate) fn receive_note(&mut self, index: usize, recipient: Seat) {
        let note = &mut self.notes[index];
        note.holder = recipient;
        if recipient != note.owner && note.kind == Kind::SupportForTheThrone {
            note.in_play = true;
            let player = &mut self.players[recipient];
            player.points = player.points.saturating_add(1);
            if player.points >= 10 {
                self.winner = Some(recipient);
            }
        }
    }

    /// Use the activation's initial position even if the units later move or die.
    pub(crate) fn return_support_on_activation(&mut self, active: Seat, activation: &Activation) {
        for note in &mut self.notes {
            if note.kind == Kind::SupportForTheThrone
                && note.in_play
                && note.holder == active
                && activation.had_units(note.owner)
            {
                self.players[active].points = self.players[active].points.saturating_sub(1);
                note.holder = note.owner;
                note.in_play = false;
            }
        }
    }
}
