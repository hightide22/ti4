//! Turn scheduling without UI dependencies. Faction abilities and strategy
//! resolution are handled by the rules layer before ending a turn.

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Phase {
    Draft { cursor: usize },
    Action,
    Status,
    Agenda,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TurnOrder {
    seats: usize,
    speaker: usize,
    phase: Phase,
    round: u32,
    cards: Vec<Vec<u8>>,
    used: Vec<Vec<u8>>,
    passed: Vec<bool>,
    initiative: Vec<usize>,
    active: usize,
    actions: u8,
    #[serde(default)]
    additional_actions: u8,
}

impl TurnOrder {
    pub fn new(seats: usize, speaker: usize) -> Result<Self, &'static str> {
        if !(3..=6).contains(&seats) || speaker >= seats {
            return Err("Invalid player count or speaker");
        }
        Ok(Self {
            seats,
            speaker,
            phase: Phase::Draft { cursor: 0 },
            round: 1,
            cards: vec![vec![]; seats],
            used: vec![vec![]; seats],
            passed: vec![false; seats],
            initiative: (0..seats).collect(),
            active: speaker,
            actions: 0,
            additional_actions: 0,
        })
    }

    pub fn phase(&self) -> &Phase {
        &self.phase
    }
    pub fn round(&self) -> u32 {
        self.round
    }
    pub fn active(&self) -> usize {
        self.active
    }

    pub fn actions_taken(&self) -> u8 {
        self.actions
    }

    pub(crate) fn response_order(&self) -> Vec<usize> {
        let mut order = self.initiative.clone();
        if let Some(index) = order.iter().position(|&seat| seat == self.active) {
            order.rotate_left(index);
        }
        order
    }

    pub fn can_act(&self, fleet_logistics: bool) -> bool {
        self.phase == Phase::Action
            && !self.passed[self.active]
            && self.actions
                < (if fleet_logistics { 2u8 } else { 1u8 }).saturating_add(self.additional_actions)
    }

    pub fn used(&self, seat: usize, card: u8) -> bool {
        self.used
            .get(seat)
            .is_some_and(|cards| cards.contains(&card))
    }

    pub(crate) fn prioritize(&mut self, seat: usize) {
        if self.phase == Phase::Action && self.initiative.contains(&seat) {
            self.initiative.retain(|&s| s != seat);
            self.initiative.insert(0, seat);
            self.active = seat;
        }
    }

    pub(crate) fn swap_strategy_cards(
        &mut self,
        seat: usize,
        own: u8,
        other: usize,
        theirs: u8,
    ) -> Result<(), &'static str> {
        if self.phase != Phase::Action || self.actions != 0 || seat == other {
            return Err("Strategy cards cannot be swapped now");
        }
        let a = self
            .cards
            .get(seat)
            .and_then(|cards| cards.iter().position(|&c| c == own))
            .ok_or("Strategy card unavailable")?;
        let b = self
            .cards
            .get(other)
            .and_then(|cards| cards.iter().position(|&c| c == theirs))
            .ok_or("Strategy card unavailable")?;
        self.cards[seat][a] = theirs;
        self.cards[other][b] = own;
        self.initiative
            .sort_by_key(|&s| self.cards[s].iter().min().copied().unwrap_or(99));
        self.active = self.initiative[0];
        Ok(())
    }

    pub fn passed(&self, seat: usize) -> bool {
        self.passed.get(seat).copied().unwrap_or(false)
    }
    pub fn cards(&self, seat: usize) -> Option<&[u8]> {
        self.cards.get(seat).map(Vec::as_slice)
    }

    fn picks_per_seat(&self) -> usize {
        if self.seats <= 4 {
            2
        } else {
            1
        }
    }

    pub fn pick(&mut self, card: u8) -> Result<(), &'static str> {
        self.pick_for(card, self.active)
    }

    pub fn draft_limit(&self) -> usize {
        self.picks_per_seat()
    }

    pub fn pick_for(&mut self, card: u8, recipient: usize) -> Result<(), &'static str> {
        let Phase::Draft { cursor } = self.phase else {
            return Err("Draft is not active");
        };
        if !(1..=8).contains(&card) || self.cards.iter().flatten().any(|&c| c == card) {
            return Err("Strategy card is unavailable");
        }
        if recipient >= self.seats || self.cards[recipient].len() >= self.picks_per_seat() {
            return Err("Strategy card recipient is unavailable");
        }
        self.cards[recipient].push(card);
        let next = cursor + 1;
        if next == self.seats * self.picks_per_seat() {
            self.initiative
                .sort_by_key(|&seat| self.cards[seat].iter().min().copied().unwrap_or(99));
            self.active = self.initiative[0];
            self.phase = Phase::Action;
        } else {
            self.active = (self.speaker + next) % self.seats;
            self.phase = Phase::Draft { cursor: next };
        }
        Ok(())
    }

    /// Call after a rules controller has completed an action.
    /// Fleet Logistics may raise the limit to two for the active player.
    pub fn complete_action(&mut self, fleet_logistics: bool) -> Result<(), &'static str> {
        if !self.can_act(fleet_logistics) {
            return Err("Action unavailable");
        }
        self.actions += 1;
        Ok(())
    }

    pub(crate) fn grant_additional_action(&mut self) -> Result<(), &'static str> {
        if self.phase != Phase::Action || self.actions == 0 {
            return Err("No completed action");
        }
        self.additional_actions = self
            .additional_actions
            .checked_add(1)
            .ok_or("Too many actions")?;
        Ok(())
    }

    pub fn use_strategy(&mut self, card: u8, fleet_logistics: bool) -> Result<(), &'static str> {
        if !self.cards[self.active].contains(&card) || self.used[self.active].contains(&card) {
            return Err("Strategy card unavailable");
        }
        self.complete_action(fleet_logistics)?;
        self.used[self.active].push(card);
        Ok(())
    }

    pub fn end_turn(&mut self) -> Result<(), &'static str> {
        if self.phase != Phase::Action {
            return Err("Action phase is not active");
        }
        if self.actions == 0 {
            if self.cards[self.active]
                .iter()
                .any(|c| !self.used[self.active].contains(c))
            {
                return Err("Use all strategy cards before passing");
            }
            self.passed[self.active] = true;
        }
        self.actions = 0;
        self.additional_actions = 0;
        if self.passed.iter().all(|&p| p) {
            self.phase = Phase::Status;
            return Ok(());
        }
        let index = self
            .initiative
            .iter()
            .position(|&s| s == self.active)
            .unwrap();
        for offset in 1..=self.seats {
            let seat = self.initiative[(index + offset) % self.seats];
            if !self.passed[seat] {
                self.active = seat;
                break;
            }
        }
        Ok(())
    }

    /// The caller must resolve status and command allocation before this call.
    pub(crate) fn begin_agenda(&mut self) -> Result<(), &'static str> {
        if self.phase != Phase::Status {
            return Err("Status is not active");
        }
        self.phase = Phase::Agenda;
        Ok(())
    }

    pub fn begin_next_draft(&mut self, speaker: usize) -> Result<(), &'static str> {
        if !matches!(self.phase, Phase::Status | Phase::Agenda) || speaker >= self.seats {
            return Err("Cannot start draft");
        }
        self.speaker = speaker;
        self.active = speaker;
        self.round += 1;
        self.cards.iter_mut().for_each(Vec::clear);
        self.used.iter_mut().for_each(Vec::clear);
        self.passed.fill(false);
        self.phase = Phase::Draft { cursor: 0 };
        Ok(())
    }
}
use serde::{Deserialize, Serialize};
