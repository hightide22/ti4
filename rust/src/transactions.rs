//! Transactions during the action phase. Commodities received from another
//! player become trade goods. Both sides are validated before anything moves.
use crate::{
    board::Board,
    game::{Game, TradeOffer},
    hex::Hex,
    tactical::{Location, Seat, TacticalState},
    turns::Phase,
};
use std::collections::BTreeSet;

fn occupied(state: &TacticalState, seat: Seat) -> BTreeSet<Hex> {
    let mut systems: BTreeSet<_> = state
        .planet_owners
        .iter()
        .filter(|(_, &owner)| owner == seat)
        .map(|((h, _), _)| *h)
        .collect();
    for unit in state.units.values().filter(|u| u.owner == seat) {
        match &unit.location {
            Location::Space(h) | Location::Planet { system: h, .. } => {
                systems.insert(*h);
            }
            Location::Cargo { carrier } => {
                if let Some(carrier) = state.units.get(carrier) {
                    if let Location::Space(h) | Location::Planet { system: h, .. } =
                        carrier.location
                    {
                        systems.insert(h);
                    }
                }
            }
        }
    }
    systems
}

impl Game {
    pub fn can_trade(&self, state: &TacticalState, board: &Board, partner: Seat) -> bool {
        let active = self.turns.active();
        if self.turns.phase() != &Phase::Action
            || self.pending_trade_agreement().is_some()
            || self.pending_research_agreement().is_some()
            || self.pending_turn_note().is_some()
            || self.has_pending_discards()
            || self.winner.is_some()
            || self.strategy.is_some()
            || state.active.is_some()
            || self.custodians.is_some()
            || !self.exploration.pending.is_empty()
            || !self.exploration.trait_choices.is_empty()
            || partner == active
            || partner >= self.players.len()
            || self.traded_with.contains(&partner)
        {
            return false;
        }
        let a = &self.players[active].faction;
        let b = &self.players[partner].faction;
        if a == "hacan"
            || b == "hacan"
            || self.has_trade_convoys(active)
            || self.has_trade_convoys(partner)
        {
            return true;
        }
        self.are_neighbors(state, board, active, partner)
    }

    pub fn are_neighbors(&self, state: &TacticalState, board: &Board, a: Seat, b: Seat) -> bool {
        if a == b || a >= self.players.len() || b >= self.players.len() {
            return false;
        }
        let first = occupied(state, a);
        let second = occupied(state, b);
        let a = &self.players[a].faction;
        let b = &self.players[b].faction;
        let ghost = a == "ghost" || b == "ghost";
        first.iter().any(|h| {
            second.iter().any(|other| {
                if h == other || state.adjacent(board, *h).contains(other) {
                    return true;
                }
                let holes = state.terrain.get(h).map(|t| &t.wormholes);
                let others = state.terrain.get(other).map(|t| &t.wormholes);
                match (holes, others) {
                    (Some(x), Some(y)) => {
                        !x.is_disjoint(y)
                            || (ghost
                                && (x.contains("ALPHA") || x.contains("BETA"))
                                && (y.contains("ALPHA") || y.contains("BETA")))
                    }
                    _ => false,
                }
            })
        })
    }

    pub fn trade(
        &mut self,
        state: &mut TacticalState,
        board: &Board,
        offer: TradeOffer,
    ) -> Result<(), &'static str> {
        if !self.can_trade(state, board, offer.partner) {
            return Err("Partner is unavailable");
        }
        let a = self.turns.active();
        let b = offer.partner;
        let pa = &self.players[a];
        let pb = &self.players[b];
        let cards = !offer.give_cards.is_empty() || !offer.take_cards.is_empty();
        if cards && pa.faction != "hacan" && pb.faction != "hacan" {
            return Err("Hacan is required to trade action cards");
        }
        if offer.give_cards.iter().any(|&i| i >= pa.actions.len())
            || offer.take_cards.iter().any(|&i| i >= pb.actions.len())
        {
            return Err("An action card is unavailable");
        }
        if offer.give_notes.len() > 1 || offer.take_notes.len() > 1 {
            return Err("Each player may exchange at most one promissory note");
        }
        for (indices, holder) in [(&offer.give_notes, a), (&offer.take_notes, b)] {
            if indices.iter().any(|&i| {
                !self
                    .notes
                    .get(i)
                    .is_some_and(|n| n.holder == holder && !n.in_play && n.kind.available())
            }) {
                return Err("A promissory note is unavailable");
            }
        }
        let ga = *state.production.trade_goods.get(&a).unwrap_or(&0);
        let gb = *state.production.trade_goods.get(&b).unwrap_or(&0);
        if ga < offer.give_goods
            || gb < offer.take_goods
            || pa.commodities < offer.give_commodities
            || pb.commodities < offer.take_commodities
        {
            return Err("Offer exceeds available items");
        }
        if !cards
            && offer.give_notes.is_empty()
            && offer.take_notes.is_empty()
            && offer.give_goods == 0
            && offer.take_goods == 0
            && offer.give_commodities == 0
            && offer.take_commodities == 0
        {
            return Err("Empty transaction");
        }
        let new_a = (ga - offer.give_goods)
            .checked_add(offer.take_goods)
            .and_then(|n| n.checked_add(u16::from(offer.take_commodities)))
            .ok_or("Trade goods overflow")?;
        let new_b = (gb - offer.take_goods)
            .checked_add(offer.give_goods)
            .and_then(|n| n.checked_add(u16::from(offer.give_commodities)))
            .ok_or("Trade goods overflow")?;
        self.refresh_commanders(state);
        let mut received_a = Vec::new();
        let mut received_b = Vec::new();
        for (i, card) in std::mem::take(&mut self.players[a].actions)
            .into_iter()
            .enumerate()
        {
            if offer.give_cards.contains(&i) {
                received_b.push(card);
            } else {
                self.players[a].actions.push(card);
            }
        }
        for (i, card) in std::mem::take(&mut self.players[b].actions)
            .into_iter()
            .enumerate()
        {
            if offer.take_cards.contains(&i) {
                received_a.push(card);
            } else {
                self.players[b].actions.push(card);
            }
        }
        self.players[a].actions.extend(received_a);
        self.players[b].actions.extend(received_b);
        self.queue_action_limit(a);
        self.queue_action_limit(b);
        for &index in &offer.give_notes {
            self.receive_note(index, b);
        }
        for &index in &offer.take_notes {
            self.receive_note(index, a);
        }
        self.players[a].commodities -= offer.give_commodities;
        self.players[b].commodities -= offer.take_commodities;
        state.production.trade_goods.insert(a, new_a);
        state.production.trade_goods.insert(b, new_b);
        self.refresh_commanders(state);
        self.traded_with.insert(b);
        Ok(())
    }
}
