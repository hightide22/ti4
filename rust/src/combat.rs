//! Base combat round resolution. Dice are supplied by the game RNG so replay
//! and undo do not depend on a global random generator.
use crate::{
    board::Board,
    hex::Hex,
    production::Ability,
    tactical::{Location, Seat, TacticalState, UnitId},
};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

#[derive(Debug, Clone)]
pub struct Combatant {
    pub hits_on: u8,
    pub dice: u8,
    pub sustain: bool,
    pub damaged: bool,
}

impl Combatant {
    pub fn from_unit(unit: &crate::tactical::Unit) -> Option<Self> {
        if !(1..=10).contains(&unit.combat_hits_on) || unit.combat_dice == 0 {
            return None;
        }
        Some(Self {
            hits_on: unit.combat_hits_on,
            dice: unit.combat_dice,
            sustain: unit.sustain,
            damaged: unit.damaged,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Ongoing,
    Winner(usize),
    MutualDestruction,
    RetreatDraw,
}

#[derive(Debug, Clone, Copy)]
pub struct GroundDie {
    pub value: u8,
    pub threshold: i16,
    pub extra_hits_on_nine: bool,
}

impl GroundDie {
    pub fn hit(self) -> bool {
        i16::from(self.value) >= self.threshold
    }

    fn hits(self) -> u32 {
        u32::from(self.hit())
            + if self.extra_hits_on_nine && self.value >= 9 {
                2
            } else {
                0
            }
    }
}

#[derive(Debug, Clone)]
pub struct Battle {
    sides: [BTreeMap<UnitId, Combatant>; 2],
    participants: Vec<UnitId>,
    pending: [u32; 2],
    round: u32,
    bonus: [i8; 2],
    faction_bonus: [i8; 2],
    unit_bonus: BTreeMap<UnitId, i8>,
    flagship_ids: [Option<UnitId>; 2],
    mentak_suppression: [bool; 2],
    mentak_mechs: [BTreeSet<UnitId>; 2],
    jolnar_mechs: [BTreeSet<UnitId>; 2],
    jolnar_infantry: [BTreeSet<UnitId>; 2],
    extra_hits_on_nine: BTreeSet<UnitId>,
    repair_at_round_start: BTreeSet<UnitId>,
    fighter_bonus: [i8; 2],
    prophecy_bonus: [bool; 2],
    fighters: std::collections::BTreeSet<UnitId>,
    barrage: [Vec<(UnitId, Ability)>; 2],
    barrage_pending: bool,
    barrage_all_ships: [bool; 2],
    ambush_side: Option<usize>,
    ambush_units: BTreeMap<UnitId, u8>,
    harrow_weapons: BTreeMap<UnitId, Ability>,
    harrow_round: u32,
    harrow_plasma: bool,
    space: bool,
    system: Option<Hex>,
    retreat_stage: Option<usize>,
    retreat: Option<(usize, Hex)>,
    forced_retreat: bool,
    round_end_pending: bool,
    retreated: BTreeSet<UnitId>,
    owners: [Option<Seat>; 2],
    last_sustain: Option<(usize, UnitId)>,
    played_cards: BTreeSet<(usize, String)>,
    direct_hit_immune: BTreeSet<UnitId>,
    ground_rolls: Option<[Vec<GroundDie>; 2]>,
    space_rolls: Option<[Vec<GroundDie>; 2]>,
    roll_units: [Vec<UnitId>; 2],
    munitions: [bool; 2],
    indoctrination_closed: bool,
    skilled_retreat: bool,
    retreat_draw: bool,
    destroyed_sides: BTreeSet<usize>,
    destroyed_units: VecDeque<(usize, UnitId, bool, bool)>,
    barrage_resolving: bool,
    barrage_casualties: bool,
    yin_agent: Option<(Seat, usize, crate::tactical::Kind, Location)>,
    courageous_offers: VecDeque<(usize, u8)>,
    courageous_targets: Option<(usize, u8)>,
    sustain_hits: [u32; 2],
    duranium: [bool; 2],
    duranium_resolved: [bool; 2],
    sustained_round: BTreeSet<UnitId>,
    magen_sides: VecDeque<usize>,
    magen_target: Option<UnitId>,
    double_ground: [bool; 2],
    valkyrie: [bool; 2],
    x89_harrow: Option<(Hex, String)>,
    profile_stats: BTreeMap<UnitId, (u8, u8, bool)>,
    barrage_resolved: bool,
    barrage_scramble: Option<[Vec<u8>; 2]>,
    devotion_enabled: [bool; 2],
    devotion_side: Option<usize>,
    devotion_target: Option<(usize, UnitId)>,
    sol_reinforcement: Option<(usize, Hex, String)>,
    kuuasi_side: Option<usize>,
    kuuasi_decided_round: Option<u32>,
    assault_cannon: [bool; 2],
}

impl Battle {
    pub fn ground(
        state: &crate::tactical::TacticalState,
        target: crate::hex::Hex,
        planet: &str,
        attacker: usize,
    ) -> Result<Option<Self>, &'static str> {
        use crate::tactical::{Kind, Location};
        let mut sides = [BTreeMap::new(), BTreeMap::new()];
        let mut defender = None;
        for unit in state.units.values().filter(|u| state.is_ground_force(u) &&
            matches!(&u.location, Location::Planet { system, planet: p } if *system == target && p == planet)) {
            let side = if unit.owner == attacker { 0 } else {
                if defender.is_some_and(|owner| owner != unit.owner) { return Err("Multiple defending factions"); }
                defender = Some(unit.owner);
                1
            };
            sides[side].insert(unit.id, Combatant::from_unit(unit).ok_or("Missing combat profile")?);
        }
        if sides[0].is_empty() || sides[1].is_empty() {
            return Ok(None);
        }
        let mut battle = Self::new(sides)?;
        battle.owners = [Some(attacker), defender];
        battle.system = Some(target);
        battle.double_ground = battle
            .owners
            .map(|owner| owner.is_some_and(|s| state.technology.has(s, "x89c4")));
        battle.valkyrie = battle
            .owners
            .map(|owner| owner.is_some_and(|s| state.technology.has(s, "vpw")));
        battle.set_faction_bonuses(state);
        battle.set_unit_modifiers(state, target);
        battle.remember_profiles(state);
        for side in 0..2 {
            if let Some(owner) = battle.owners[side] {
                if state.technology.has(owner, "md")
                    && state.units.values().any(|u| {
                        u.owner == owner
                            && matches!(u.kind, Kind::Pds | Kind::SpaceDock)
                            && u.location
                                == (Location::Planet {
                                    system: target,
                                    planet: planet.to_owned(),
                                })
                    })
                {
                    battle.magen_sides.push_back(side);
                }
            }
        }
        if state.technology.factions.get(&attacker).map(String::as_str) == Some("l1z1x")
            && crate::fire::FireWindow::bombard_targets(state, target, attacker)
                .iter()
                .any(|p| p == planet)
        {
            for id in crate::fire::FireWindow::bombard_ships(state, target, attacker) {
                let unit = &state.units[&id];
                if let Some(ability) = state
                    .production
                    .profiles
                    .get(&(attacker, unit.kind))
                    .and_then(|p| p.bombardment)
                    .or_else(|| {
                        (state.effects.blitz && unit.kind != crate::tactical::Kind::Fighter)
                            .then_some(Ability {
                                hits_on: 6,
                                dice: 1,
                            })
                    })
                {
                    battle.harrow_weapons.insert(id, ability);
                }
            }
            battle.harrow_plasma = state.technology.has(attacker, "ps");
            if state.technology.has(attacker, "x89c4") {
                battle.x89_harrow = Some((target, planet.to_owned()));
            }
        }
        Ok(Some(battle))
    }
    pub fn space(
        state: &crate::tactical::TacticalState,
        target: crate::hex::Hex,
        attacker: usize,
    ) -> Result<Option<Self>, &'static str> {
        use crate::tactical::{Kind, Location};
        let mut sides = [BTreeMap::new(), BTreeMap::new()];
        let mut defender = None;
        for unit in state
            .units
            .values()
            .filter(|u| u.kind.is_ship() && u.location == Location::Space(target))
        {
            let side = if unit.owner == attacker {
                0
            } else {
                if defender.is_some_and(|owner| owner != unit.owner) {
                    return Err("Multiple defending factions");
                }
                defender = Some(unit.owner);
                1
            };
            let mut combatant = Combatant::from_unit(unit).ok_or("Missing combat profile")?;
            if state.publicized_schematics && unit.kind == crate::tactical::Kind::WarSun {
                combatant.sustain = false;
            }
            sides[side].insert(unit.id, combatant);
        }
        if sides[0].is_empty() || sides[1].is_empty() {
            return Ok(None);
        }
        let mut battle = Self::new(sides)?;
        battle.space = true;
        battle.owners = [Some(attacker), defender];
        battle.set_faction_bonuses(state);
        battle.set_unit_modifiers(state, target);
        battle.remember_profiles(state);
        battle.repair_round_start();
        battle.system = Some(target);
        battle.retreat_stage = Some(1);
        battle.fighters = state
            .units
            .values()
            .filter(|u| {
                u.kind == crate::tactical::Kind::Fighter && u.location == Location::Space(target)
            })
            .map(|u| u.id)
            .collect();
        battle.direct_hit_immune = battle
            .participants
            .iter()
            .filter(|id| {
                let u = &state.units[id];
                state
                    .production
                    .profiles
                    .get(&(u.owner, u.kind))
                    .is_some_and(|p| p.direct_hit_immune)
            })
            .copied()
            .collect();
        for side in 0..2 {
            for id in battle.sides[side].keys() {
                let unit = &state.units[id];
                if let Some(ability) = state
                    .production
                    .profiles
                    .get(&(unit.owner, unit.kind))
                    .and_then(|p| p.barrage)
                {
                    battle.barrage[side].push((*id, ability));
                }
            }
        }
        battle.barrage_pending = battle.barrage.iter().any(|a| !a.is_empty());
        battle.assault_cannon = battle
            .owners
            .map(|owner| owner.is_some_and(|s| state.technology.has(s, "asc")));
        for side in 0..2 {
            if battle.owners[side]
                .and_then(|s| state.technology.factions.get(&s))
                .map(String::as_str)
                == Some("mentak")
            {
                for id in battle.sides[side].keys() {
                    let unit = &state.units[id];
                    if matches!(unit.kind, Kind::Cruiser | Kind::Destroyer) {
                        battle.ambush_units.insert(*id, unit.combat_hits_on);
                    }
                }
                if !battle.ambush_units.is_empty() {
                    battle.ambush_side = Some(side);
                }
            }
        }
        Ok(Some(battle))
    }

    pub fn dice_count(&self, side: usize) -> usize {
        self.sides
            .get(side)
            .map(|s| s.values().map(|u| usize::from(u.dice)).sum())
            .unwrap_or(0)
    }
    pub fn new(sides: [BTreeMap<UnitId, Combatant>; 2]) -> Result<Self, &'static str> {
        if sides[0].keys().any(|id| sides[1].contains_key(id))
            || sides
                .iter()
                .flat_map(|s| s.values())
                .any(|u| !(1..=10).contains(&u.hits_on) || u.dice == 0)
        {
            return Err("Invalid combatants");
        }
        let participants = sides.iter().flat_map(|side| side.keys().copied()).collect();
        Ok(Self {
            sides,
            participants,
            pending: [0, 0],
            round: 0,
            bonus: [0; 2],
            faction_bonus: [0; 2],
            unit_bonus: BTreeMap::new(),
            flagship_ids: [None; 2],
            mentak_suppression: [false; 2],
            mentak_mechs: Default::default(),
            jolnar_mechs: Default::default(),
            jolnar_infantry: Default::default(),
            extra_hits_on_nine: BTreeSet::new(),
            repair_at_round_start: BTreeSet::new(),
            fighter_bonus: [0; 2],
            prophecy_bonus: [false; 2],
            fighters: Default::default(),
            barrage: Default::default(),
            barrage_pending: false,
            barrage_all_ships: [false; 2],
            ambush_side: None,
            ambush_units: BTreeMap::new(),
            harrow_weapons: BTreeMap::new(),
            harrow_round: 0,
            harrow_plasma: false,
            space: false,
            system: None,
            retreat_stage: None,
            retreat: None,
            forced_retreat: false,
            round_end_pending: false,
            retreated: BTreeSet::new(),
            owners: [None, None],
            last_sustain: None,
            played_cards: BTreeSet::new(),
            direct_hit_immune: BTreeSet::new(),
            ground_rolls: None,
            space_rolls: None,
            roll_units: [Vec::new(), Vec::new()],
            munitions: [false; 2],
            indoctrination_closed: false,
            skilled_retreat: false,
            retreat_draw: false,
            destroyed_sides: BTreeSet::new(),
            destroyed_units: VecDeque::new(),
            barrage_resolving: false,
            barrage_casualties: false,
            yin_agent: None,
            courageous_offers: VecDeque::new(),
            courageous_targets: None,
            sustain_hits: [1; 2],
            duranium: [false; 2],
            duranium_resolved: [false; 2],
            sustained_round: BTreeSet::new(),
            magen_sides: VecDeque::new(),
            magen_target: None,
            double_ground: [false; 2],
            valkyrie: [false; 2],
            x89_harrow: None,
            profile_stats: BTreeMap::new(),
            barrage_resolved: false,
            barrage_scramble: None,
            devotion_enabled: [false; 2],
            devotion_side: None,
            devotion_target: None,
            sol_reinforcement: None,
            kuuasi_side: None,
            kuuasi_decided_round: None,
            assault_cannon: [false; 2],
        })
    }

    fn remember_profiles(&mut self, state: &TacticalState) {
        self.profile_stats = self
            .participants
            .iter()
            .filter_map(|id| {
                state
                    .units
                    .get(id)
                    .map(|u| (*id, (u.combat_hits_on, u.combat_dice, u.sustain)))
            })
            .collect();
    }

    /// Refresh surviving combatants after a technology is gained during combat.
    pub fn refresh_unit_profiles(&mut self, state: &TacticalState) {
        for side in &mut self.sides {
            for (id, unit) in side {
                let Some(source) = state.units.get(id) else {
                    continue;
                };
                let stats = (source.combat_hits_on, source.combat_dice, source.sustain);
                if self.profile_stats.get(id) != Some(&stats) {
                    unit.hits_on = stats.0;
                    unit.dice = stats.1;
                    unit.sustain = stats.2;
                    self.profile_stats.insert(*id, stats);
                }
            }
        }
        if self.space && self.round == 0 && !self.barrage_resolved {
            for side in 0..2 {
                self.barrage[side] = self.sides[side]
                    .keys()
                    .filter_map(|id| {
                        let u = state.units.get(id)?;
                        let ability = state.production.profiles.get(&(u.owner, u.kind))?.barrage?;
                        Some((*id, ability))
                    })
                    .collect();
            }
            self.barrage_pending = self.barrage.iter().any(|a| !a.is_empty());
        }
    }

    /// Destruction triggers are consumed once, even if the opportunity is declined.
    pub fn take_destroyed_sides(&mut self) -> BTreeSet<usize> {
        std::mem::take(&mut self.destroyed_sides)
    }

    fn record_destruction(&mut self, side: usize, id: UnitId) {
        self.destroyed_sides.insert(side);
        self.destroyed_units.push_back((
            side,
            id,
            self.barrage_resolving || self.barrage_casualties,
            true,
        ));
    }

    pub(crate) fn next_destroyed_unit(&mut self) -> Option<(usize, UnitId, bool, bool)> {
        self.destroyed_units.pop_front()
    }

    pub fn yin_agent(&self) -> Option<&(Seat, usize, crate::tactical::Kind, Location)> {
        self.yin_agent.as_ref()
    }

    pub(crate) fn offer_yin_agent(
        &mut self,
        offer: (Seat, usize, crate::tactical::Kind, Location),
    ) {
        self.yin_agent = Some(offer);
    }

    pub(crate) fn close_yin_agent(&mut self) {
        self.yin_agent = None;
    }

    pub(crate) fn offer_courageous(&mut self, side: usize, threshold: u8) {
        self.courageous_offers.push_back((side, threshold));
    }

    pub fn courageous_offer(&self) -> Option<(usize, u8)> {
        self.courageous_offers.front().copied()
    }

    pub(crate) fn close_courageous(&mut self, hits: u8) -> Result<(), &'static str> {
        let (side, _) = self
            .courageous_offers
            .pop_front()
            .ok_or("No Courageous offer")?;
        self.start_courageous_targets(side, hits);
        Ok(())
    }

    pub(crate) fn start_courageous_targets(&mut self, side: usize, hits: u8) {
        let count = hits.min(self.sides[1 - side].len() as u8);
        if count > 0 {
            self.courageous_targets = Some((1 - side, count));
        }
    }

    pub fn courageous_target_side(&self) -> Option<usize> {
        self.courageous_targets.map(|(side, _)| side)
    }

    pub fn resolve_courageous_target(&mut self, id: UnitId) -> Result<(), &'static str> {
        let (side, count) = self.courageous_targets.ok_or("No Courageous target")?;
        if self.sides[side].remove(&id).is_none() {
            return Err("Choose an opposing ship");
        }
        self.record_destruction(side, id);
        // Courageous can destroy a ship while combat hits are still awaiting
        // assignment. Hits in excess of the remaining ships are discarded.
        self.pending[side] = self.pending[side].min(self.hit_points(side));
        self.courageous_targets = if count > 1 && !self.sides[side].is_empty() {
            Some((side, count - 1))
        } else {
            None
        };
        Ok(())
    }

    /// Magen chooses the opposing ground force that receives its opening hit.
    pub fn magen_pending(&self) -> Option<usize> {
        self.magen_sides.front().copied()
    }

    pub fn magen_target(&self) -> Option<UnitId> {
        self.magen_target
    }

    pub fn magen_targets(&self) -> Vec<UnitId> {
        self.magen_pending().map_or_else(Vec::new, |side| {
            self.sides[1 - side].keys().copied().collect()
        })
    }

    pub fn select_magen_target(&mut self, id: UnitId) -> Result<(), &'static str> {
        if self.magen_target.is_some() || !self.magen_targets().contains(&id) {
            return Err("Choose an opposing ground force");
        }
        self.magen_target = Some(id);
        Ok(())
    }

    pub fn magen_can_sustain(&self) -> bool {
        self.magen_pending()
            .zip(self.magen_target)
            .is_some_and(|(side, id)| {
                self.sides[1 - side]
                    .get(&id)
                    .is_some_and(|u| self.sustain_allowed(1 - side, u))
            })
    }

    pub fn resolve_magen_hit(&mut self, sustain: bool) -> Result<(), &'static str> {
        let side = self.magen_pending().ok_or("Magen unavailable")?;
        let id = self.magen_target.ok_or("Choose a Magen target")?;
        if sustain && !self.magen_can_sustain() {
            return Err("This unit cannot sustain damage");
        }
        if sustain {
            self.sides[1 - side]
                .get_mut(&id)
                .ok_or("Missing unit")?
                .damaged = true;
        } else {
            self.sides[1 - side].remove(&id);
            self.record_destruction(1 - side, id);
        }
        self.magen_target = None;
        self.magen_sides.pop_front();
        if self.sides.iter().any(|s| s.is_empty()) {
            self.magen_sides.clear();
        }
        Ok(())
    }

    pub(crate) fn enable_devotion(&mut self, side: usize) {
        self.devotion_enabled[side] = true;
    }

    pub fn devotion_side(&self) -> Option<usize> {
        self.devotion_side
    }
    pub fn devotion_target(&self) -> Option<(usize, UnitId)> {
        self.devotion_target
    }

    pub fn devotion_ships(&self, state: &TacticalState) -> Vec<UnitId> {
        let Some(side) = self.devotion_side else {
            return Vec::new();
        };
        self.sides[side]
            .keys()
            .filter(|id| {
                state.units.get(id).is_some_and(|u| {
                    matches!(
                        u.kind,
                        crate::tactical::Kind::Cruiser | crate::tactical::Kind::Destroyer
                    )
                })
            })
            .copied()
            .collect()
    }

    /// Yin selects both the sacrificed ship and the enemy ship receiving the hit.
    pub fn use_devotion(
        &mut self,
        state: &TacticalState,
        selection: Option<(UnitId, UnitId)>,
    ) -> Result<(), &'static str> {
        let side = self.devotion_side.ok_or("Devotion unavailable")?;
        if let Some((sacrifice, target)) = selection {
            if !self.devotion_ships(state).contains(&sacrifice)
                || !self.sides[1 - side].contains_key(&target)
            {
                return Err("Invalid Devotion ships");
            }
            self.sides[side].remove(&sacrifice);
            self.destroyed_sides.insert(side);
            self.destroyed_units
                .push_back((side, sacrifice, false, false));
            self.devotion_target = Some((1 - side, target));
        }
        self.devotion_side = None;
        if self.devotion_target.is_none() {
            self.begin_next_space_round();
        }
        Ok(())
    }

    pub fn devotion_can_sustain(&self) -> bool {
        self.devotion_target.is_some_and(|(side, id)| {
            self.sides[side]
                .get(&id)
                .is_some_and(|u| self.sustain_allowed(side, u))
        })
    }

    pub fn resolve_devotion_hit(&mut self, sustain: bool) -> Result<(), &'static str> {
        let (side, id) = self.devotion_target.ok_or("No Devotion hit")?;
        if sustain && !self.devotion_can_sustain() {
            return Err("This ship cannot sustain damage");
        }
        if sustain {
            self.sides[side].get_mut(&id).unwrap().damaged = true;
            self.last_sustain = Some((side, id));
        } else {
            self.sides[side].remove(&id);
            self.record_destruction(side, id);
        }
        self.devotion_target = None;
        self.begin_next_space_round();
        Ok(())
    }

    fn begin_next_space_round(&mut self) {
        if self.sides.iter().all(|side| !side.is_empty()) {
            self.repair_round_start();
            self.retreat_stage = Some(1);
        }
    }

    pub fn owner(&self, side: usize) -> Option<Seat> {
        self.owners.get(side).copied().flatten()
    }

    pub(crate) fn set_winnu_commander_bonus(&mut self, side: usize) {
        self.faction_bonus[side] = 2;
    }

    /// Current combat threshold, including faction, unit and card modifiers.
    pub fn hit_threshold(&self, side: usize, id: UnitId) -> Option<i16> {
        self.threshold_with_modifier(side, id, 0)
    }

    fn threshold_with_modifier(&self, side: usize, id: UnitId, modifier: i8) -> Option<i16> {
        let unit = self.sides.get(side)?.get(&id)?;
        let fighter = if self.fighters.contains(&id) {
            self.fighter_bonus[side] + i8::from(self.prophecy_bonus[side])
        } else {
            0
        };
        let flagship = if self.flagship_present(side) {
            *self.unit_bonus.get(&id).unwrap_or(&0)
        } else {
            0
        };
        let mech_support = i16::from(
            self.jolnar_infantry[side].contains(&id)
                && self.jolnar_mechs[side]
                    .iter()
                    .any(|m| self.sides[side].contains_key(m)),
        );
        Some(
            i16::from(unit.hits_on)
                - i16::from(modifier)
                - i16::from(self.bonus[side])
                - i16::from(self.faction_bonus[side])
                - i16::from(flagship)
                - mech_support
                - i16::from(fighter),
        )
    }

    pub(crate) fn indoctrination_open(&self) -> bool {
        !self.space && self.round == 0 && !self.indoctrination_closed
    }

    pub(crate) fn close_indoctrination(&mut self) {
        self.indoctrination_closed = true;
    }

    pub(crate) fn replace_indoctrinated(
        &mut self,
        state: &crate::tactical::TacticalState,
        side: usize,
        old: UnitId,
        unit: &crate::tactical::Unit,
    ) -> Result<(), &'static str> {
        if !self.indoctrination_open() || side > 1 || !self.sides[1 - side].contains_key(&old) {
            return Err("Indoctrination unavailable");
        }
        let replacement = Combatant::from_unit(unit).ok_or("Missing combat profile")?;
        self.sides[1 - side].remove(&old);
        self.participants.retain(|id| *id != old);
        self.sides[side].insert(unit.id, replacement);
        self.participants.push(unit.id);
        self.close_indoctrination();
        if let Some(system) = self.system {
            self.set_unit_modifiers(state, system);
        }
        Ok(())
    }

    pub fn system(&self) -> Option<Hex> {
        self.system
    }
    pub fn sol_reinforcement(&self) -> Option<&(usize, Hex, String)> {
        self.sol_reinforcement.as_ref()
    }
    pub(crate) fn offer_sol_reinforcement(&mut self, side: usize, system: Hex, planet: String) {
        self.sol_reinforcement = Some((side, system, planet));
    }
    pub(crate) fn resolve_sol_reinforcement(
        &mut self,
        state: &TacticalState,
        unit: Option<&crate::tactical::Unit>,
    ) -> Result<(), &'static str> {
        let (side, _, _) = self
            .sol_reinforcement
            .as_ref()
            .ok_or("No Sol reinforcement window")?;
        if let Some(unit) = unit {
            self.sides[*side].insert(
                unit.id,
                Combatant::from_unit(unit).ok_or("Missing combat profile")?,
            );
            self.participants.push(unit.id);
        }
        self.sol_reinforcement = None;
        if let Some(system) = self.system {
            self.set_unit_modifiers(state, system);
        }
        Ok(())
    }
    pub fn is_space(&self) -> bool {
        self.space
    }

    fn set_faction_bonuses(&mut self, state: &TacticalState) {
        for side in 0..2 {
            self.sustain_hits[side] = self.owners[side].map_or(1, |s| state.sustain_hits(s));
            self.duranium[side] = self.owners[side].is_some_and(|s| state.technology.has(s, "da"));
            self.faction_bonus[side] = match self.owners[side]
                .and_then(|owner| state.technology.factions.get(&owner))
                .map(String::as_str)
            {
                Some("sardakk") => 1,
                Some("jolnar") => -1,
                _ => 0,
            };
        }
    }

    fn set_unit_modifiers(&mut self, state: &TacticalState, system: Hex) {
        use crate::tactical::Kind;
        self.mentak_mechs = Default::default();
        self.jolnar_mechs = Default::default();
        self.jolnar_infantry = Default::default();
        self.flagship_ids = self.owners.map(|owner| {
            owner.and_then(|seat| {
                state
                    .units
                    .values()
                    .find(|u| {
                        u.owner == seat
                            && u.kind == Kind::Flagship
                            && u.location == Location::Space(system)
                    })
                    .map(|u| u.id)
            })
        });
        for side in 0..2 {
            self.prophecy_bonus[side] = self.space
                && self.owners[side].is_some()
                && self.owners[side] == state.prophecy_owner;
            let faction = self.owners[side]
                .and_then(|s| state.technology.factions.get(&s))
                .map(String::as_str);
            self.mentak_suppression[side] = self.space && faction == Some("mentak");
            let has_mech = !self.space
                && !state.articles_of_war
                && self.sides[side]
                    .keys()
                    .any(|id| state.units[id].kind == Kind::Mech);
            for (id, unit) in &mut self.sides[side] {
                let kind = state.units[id].kind;
                match (faction, kind) {
                    (Some("mentak"), Kind::Mech) if has_mech => {
                        self.mentak_mechs[side].insert(*id);
                    }
                    (Some("jolnar"), Kind::Mech) if has_mech => {
                        self.jolnar_mechs[side].insert(*id);
                    }
                    (Some("jolnar"), Kind::Infantry) if has_mech => {
                        self.jolnar_infantry[side].insert(*id);
                    }
                    (Some("sardakk"), k)
                        if self.space
                            && self.flagship_ids[side].is_some()
                            && k != Kind::Flagship =>
                    {
                        self.unit_bonus.insert(*id, 1);
                    }
                    (Some("jolnar"), Kind::Flagship) if self.space => {
                        self.extra_hits_on_nine.insert(*id);
                    }
                    (Some("letnev"), Kind::Flagship) if self.space => {
                        self.repair_at_round_start.insert(*id);
                    }
                    (Some("naaz"), Kind::Mech)
                        if !self.space && self.flagship_ids[side].is_some() =>
                    {
                        unit.dice = unit.dice.saturating_add(1);
                    }
                    _ => (),
                }
            }
        }
    }

    fn flagship_present(&self, side: usize) -> bool {
        self.flagship_ids[side].is_some_and(|id| self.sides[side].contains_key(&id))
    }

    fn sustain_allowed(&self, side: usize, unit: &Combatant) -> bool {
        unit.sustain
            && !unit.damaged
            && !(self.mentak_suppression[1 - side] && self.flagship_present(1 - side))
            && !self.mentak_mechs[1 - side]
                .iter()
                .any(|id| self.sides[1 - side].contains_key(id))
    }

    fn hit_points(&self, side: usize) -> u32 {
        self.sides[side]
            .values()
            .map(|u| {
                1 + if self.sustain_allowed(side, u) {
                    self.sustain_hits[side]
                } else {
                    0
                }
            })
            .sum()
    }

    fn repair_round_start(&mut self) {
        for id in &self.repair_at_round_start {
            for side in &mut self.sides {
                if let Some(unit) = side.get_mut(id) {
                    unit.damaged = false;
                }
            }
        }
    }

    /// Damaged units eligible for Duranium Armor after this round's hits.
    pub fn duranium_pending(&self) -> Option<(usize, Vec<UnitId>)> {
        if self.round == 0
            || self.pending != [0; 2]
            || self.last_sustain.is_some()
            || self.munitions.iter().any(|&v| v)
            || self.yin_agent.is_some()
        {
            return None;
        }
        (0..2).find_map(|side| {
            if !self.duranium[side] || self.duranium_resolved[side] {
                return None;
            }
            let units: Vec<_> = self.sides[side]
                .iter()
                .filter_map(|(id, u)| {
                    (u.damaged && !self.sustained_round.contains(id)).then_some(*id)
                })
                .collect();
            (!units.is_empty()).then_some((side, units))
        })
    }

    pub fn resolve_duranium(&mut self, side: usize, repair: UnitId) -> Result<(), &'static str> {
        let (owner, units) = self
            .duranium_pending()
            .ok_or("Duranium Armor unavailable")?;
        if side != owner || !units.contains(&repair) {
            return Err("Choose an eligible damaged unit");
        }
        self.sides[side].get_mut(&repair).unwrap().damaged = false;
        self.duranium_resolved[side] = true;
        Ok(())
    }

    pub fn salvage_opponent(&self, side: usize) -> Option<Seat> {
        if !self.space
            || side > 1
            || self.round_end_pending
            || self.outcome() != Outcome::Winner(side)
            || self.played_cards.contains(&(side, "Salvage".into()))
        {
            return None;
        }
        self.owner(1 - side)
    }

    pub fn mark_salvage(&mut self, side: usize) -> Result<Seat, &'static str> {
        let opponent = self
            .salvage_opponent(side)
            .ok_or("Salvage is unavailable")?;
        self.played_cards.insert((side, "Salvage".into()));
        Ok(opponent)
    }
    pub fn sustain_reaction(&self) -> Option<(usize, UnitId)> {
        self.last_sustain
    }
    pub fn close_sustain_reaction(&mut self) {
        self.last_sustain = None;
    }

    pub fn fire_team_dice(&self, side: usize) -> Option<&[GroundDie]> {
        if self.space || side > 1 || self.played_cards.contains(&(side, "Fire Team".into())) {
            return None;
        }
        self.ground_rolls.as_ref().map(|r| r[side].as_slice())
    }

    pub fn thalnos_dice(&self, side: usize) -> Option<&[GroundDie]> {
        if side > 1
            || self
                .played_cards
                .contains(&(side, "Crown of Thalnos".into()))
            || self.munitions.iter().any(|&v| v)
            || self.last_sustain.is_some()
        {
            return None;
        }
        self.space_rolls
            .as_ref()
            .or(self.ground_rolls.as_ref())
            .map(|r| r[side].as_slice())
    }

    pub fn decline_thalnos(&mut self, side: usize) {
        if side < 2 {
            self.played_cards.insert((side, "Crown of Thalnos".into()));
        }
    }

    pub(crate) fn validate_thalnos(
        &self,
        side: usize,
        selected: &BTreeSet<usize>,
    ) -> Result<(), &'static str> {
        let dice = self
            .thalnos_dice(side)
            .ok_or("Crown of Thalnos unavailable")?;
        if selected.is_empty() || selected.iter().any(|&i| i >= dice.len()) {
            return Err("Select valid combat dice");
        }
        Ok(())
    }

    pub(crate) fn reroll_thalnos(
        &mut self,
        side: usize,
        selected: &BTreeSet<usize>,
        values: &[u8],
    ) -> Result<(), &'static str> {
        self.validate_thalnos(side, selected)?;
        if values.len() != selected.len() || values.iter().any(|v| !(1..=10).contains(v)) {
            return Err("Invalid reroll dice");
        }
        let rolls = if self.space {
            self.space_rolls.as_mut().unwrap()
        } else {
            self.ground_rolls.as_mut().unwrap()
        };
        let mut units = BTreeMap::<UnitId, bool>::new();
        for (&index, &value) in selected.iter().zip(values) {
            let die = &mut rolls[side][index];
            die.value = value + 1;
            *units.entry(self.roll_units[side][index]).or_default() |= die.hits() > 0;
        }
        let hits = rolls
            .each_ref()
            .map(|r| r.iter().map(|d| d.hits()).sum::<u32>());
        let hits = if self.space {
            hits
        } else {
            self.ground_combat_hits(hits)
        };
        for (id, hit) in units {
            if !hit {
                self.sides[side].remove(&id);
                self.record_destruction(side, id);
            }
        }
        for s in 0..2 {
            self.pending[s] = hits[1 - s].min(self.hit_points(s));
        }
        self.played_cards.insert((side, "Crown of Thalnos".into()));
        Ok(())
    }

    pub fn can_use_munitions(&self, side: usize) -> bool {
        side < 2
            && self.space
            && !self.barrage_pending()
            && self.ambush_side.is_none()
            && self.retreat_stage.is_none()
            && !self.round_end_pending
            && self.pending == [0; 2]
            && self.last_sustain.is_none()
            && self.outcome() == Outcome::Ongoing
            && !self.munitions[side]
    }

    pub(crate) fn enable_munitions(&mut self, side: usize) -> Result<(), &'static str> {
        if !self.can_use_munitions(side) {
            return Err("Munitions Reserves unavailable");
        }
        self.munitions[side] = true;
        Ok(())
    }

    pub fn munitions_dice(&self, side: usize) -> Option<&[GroundDie]> {
        if side > 1 || !self.munitions[side] {
            return None;
        }
        self.space_rolls
            .as_ref()
            .map(|rolls| rolls[side].as_slice())
    }

    pub fn reroll_munitions(
        &mut self,
        side: usize,
        selected: &BTreeSet<usize>,
        values: &[u8],
    ) -> Result<(), &'static str> {
        let dice = self
            .munitions_dice(side)
            .ok_or("Munitions Reserves unavailable")?;
        if selected.iter().any(|&i| i >= dice.len())
            || values.len() != selected.len()
            || values.iter().any(|v| !(1..=10).contains(v))
        {
            return Err("Choose valid combat dice");
        }
        let rolls = self.space_rolls.as_mut().unwrap();
        for (&index, &value) in selected.iter().zip(values) {
            rolls[side][index].value = value;
        }
        let hits = rolls
            .each_ref()
            .map(|dice| dice.iter().map(|d| d.hits()).sum::<u32>());
        for side in 0..2 {
            self.pending[side] = hits[1 - side].min(self.hit_points(side));
        }
        self.munitions[side] = false;
        Ok(())
    }

    pub fn validate_fire_team(
        &self,
        side: usize,
        selected: &BTreeSet<usize>,
    ) -> Result<(), &'static str> {
        let dice = self
            .fire_team_dice(side)
            .ok_or("Fire Team is unavailable")?;
        if selected.is_empty() || selected.iter().any(|i| *i >= dice.len()) {
            return Err("Select valid dice to reroll");
        }
        Ok(())
    }

    fn ground_combat_hits(&self, rolled: [u32; 2]) -> [u32; 2] {
        std::array::from_fn(|side| {
            rolled[side] * if self.double_ground[side] { 2 } else { 1 }
                + u32::from(self.valkyrie[side] && rolled[1 - side] > 0)
        })
    }

    pub fn reroll_fire_team(
        &mut self,
        side: usize,
        selected: &BTreeSet<usize>,
        values: &[u8],
    ) -> Result<(), &'static str> {
        self.validate_fire_team(side, selected)?;
        if values.len() != selected.len() || values.iter().any(|v| !(1..=10).contains(v)) {
            return Err("Invalid reroll dice");
        }
        let rolls = self.ground_rolls.as_mut().unwrap();
        for (&index, &value) in selected.iter().zip(values) {
            rolls[side][index].value = value;
        }
        let hits = rolls
            .each_ref()
            .map(|r| r.iter().map(|d| d.hits()).sum::<u32>());
        let hits = self.ground_combat_hits(hits);
        for side in 0..2 {
            let hp = self.hit_points(side);
            self.pending[side] = hits[1 - side].min(hp);
        }
        self.played_cards.insert((side, "Fire Team".into()));
        Ok(())
    }

    pub fn retreat_stage(&self) -> Option<usize> {
        if self.assault_side().is_some()
            || self.yin_agent.is_some()
            || self.kuuasi_pending().is_some()
            || self.barrage_pending()
            || self.ambush_side.is_some()
            || self.pending != [0; 2]
            || self.last_sustain.is_some()
            || self.outcome() != Outcome::Ongoing
        {
            None
        } else {
            self.retreat_stage
        }
    }

    pub(crate) fn enable_kuuasi(&mut self, side: usize) {
        self.kuuasi_side = Some(side);
    }

    /// Overwing Zeta can be offered at the beginning of each space combat round.
    pub fn kuuasi_pending(&self) -> Option<usize> {
        if self.yin_agent.is_none()
            && self.space
            && self.assault_side().is_none()
            && self.retreat_stage == Some(1)
            && !self.barrage_pending
            && self.ambush_side.is_none()
            && self.pending == [0, 0]
            && self.last_sustain.is_none()
            && self.outcome() == Outcome::Ongoing
            && self.kuuasi_decided_round != Some(self.round)
        {
            self.kuuasi_side
        } else {
            None
        }
    }

    pub(crate) fn close_kuuasi(&mut self) -> Result<(), &'static str> {
        if self.kuuasi_pending().is_none() {
            return Err("Overwing Zeta unavailable");
        }
        self.kuuasi_decided_round = Some(self.round);
        Ok(())
    }

    pub(crate) fn consume_kuuasi(&mut self) {
        self.kuuasi_side = None;
    }

    pub(crate) fn destroyed_participant(&self, id: UnitId) -> bool {
        self.participants.contains(&id) && !self.sides.iter().any(|s| s.contains_key(&id))
    }

    /// Make the tactical snapshot reflect casualties before placing reinforcements.
    pub(crate) fn materialize_casualties(&mut self, state: &mut TacticalState) {
        let destroyed: BTreeSet<_> = self
            .participants
            .iter()
            .copied()
            .filter(|id| self.destroyed_participant(*id))
            .collect();
        state.units.retain(|id, u| !destroyed.contains(id)
            && !matches!(u.location, Location::Cargo { carrier } if destroyed.contains(&carrier)));
        self.participants.retain(|id| !destroyed.contains(id));
        for (id, unit) in self.sides.iter().flat_map(|s| s.iter()) {
            if let Some(source) = state.units.get_mut(id) {
                source.damaged = unit.damaged;
            }
        }
    }

    pub(crate) fn sync_space_reinforcements(
        &mut self,
        state: &TacticalState,
        side: usize,
        added: &[UnitId],
    ) -> Result<(), &'static str> {
        for s in 0..2 {
            self.sides[s].retain(|id, _| state.units.contains_key(id));
        }
        self.participants.retain(|id| state.units.contains_key(id));
        for id in added {
            let unit = state.units.get(id).ok_or("Missing reinforcement")?;
            self.sides[side].insert(
                *id,
                Combatant::from_unit(unit).ok_or("Missing combat profile")?,
            );
            self.participants.push(*id);
        }
        if let Some(system) = self.system {
            self.fighters = state
                .units
                .values()
                .filter(|u| {
                    u.kind == crate::tactical::Kind::Fighter
                        && u.location == Location::Space(system)
                })
                .map(|u| u.id)
                .collect();
            self.set_unit_modifiers(state, system);
            self.remember_profiles(state);
        }
        Ok(())
    }

    pub fn announced_retreat(&self) -> Option<(usize, Hex)> {
        self.retreat
    }

    pub fn retreat_destinations(
        &self,
        state: &TacticalState,
        board: &Board,
        side: usize,
    ) -> Vec<Hex> {
        let (Some(system), Some(units)) = (self.system, self.sides.get(side)) else {
            return Vec::new();
        };
        let Some(owner) = units
            .keys()
            .find_map(|id| state.units.get(id).map(|u| u.owner))
        else {
            return Vec::new();
        };
        let abilities = state.technology.movement(owner);
        let mut destinations =
            state.movement_adjacent(board, system, owner, abilities.quantum_entanglement);
        destinations.retain(|h| {
            let friendly = state
                .planet_owners
                .iter()
                .any(|((p, _), &s)| p == h && s == owner)
                || state.units.values().any(|u| {
                    u.owner == owner
                        && match &u.location {
                            Location::Space(p) | Location::Planet { system: p, .. } => p == h,
                            Location::Cargo { .. } => false,
                        }
                });
            let hostile_ships = state
                .units
                .values()
                .any(|u| u.owner != owner && u.kind.is_ship() && u.location == Location::Space(*h));
            friendly && !hostile_ships
        });
        destinations.sort();
        destinations.dedup();
        destinations
    }

    pub fn skilled_retreat_destinations(
        &self,
        state: &TacticalState,
        board: &Board,
        side: usize,
    ) -> Vec<Hex> {
        if !self.space
            || side > 1
            || self.assault_side().is_some()
            || self.barrage_pending()
            || self.ambush_side.is_some()
            || self.round_end_pending
            || self.pending != [0, 0]
            || self.last_sustain.is_some()
            || self.retreat.is_some()
            || self.outcome() != Outcome::Ongoing
            || self.sides[side].is_empty()
        {
            return Vec::new();
        }
        let (Some(system), Some(owner)) = (self.system, self.owner(side)) else {
            return Vec::new();
        };
        let abilities = state.technology.movement(owner);
        let mut destinations =
            state.movement_adjacent(board, system, owner, abilities.quantum_entanglement);
        destinations.retain(|h| {
            let terrain = state.terrain.get(h).cloned().unwrap_or_default();
            !terrain.nebula
                && (!terrain.asteroid || abilities.antimass)
                && (!terrain.supernova || abilities.enter_supernova)
                && !state.units.values().any(|u| {
                    u.owner != owner && u.kind.is_ship() && u.location == Location::Space(*h)
                })
        });
        destinations.sort();
        destinations.dedup();
        destinations
    }

    pub fn begin_skilled_retreat(
        &mut self,
        state: &TacticalState,
        board: &Board,
        side: usize,
        destination: Hex,
    ) -> Result<(), &'static str> {
        if !self
            .skilled_retreat_destinations(state, board, side)
            .contains(&destination)
        {
            return Err("Invalid Skilled Retreat destination");
        }
        self.retreat = Some((side, destination));
        self.retreat_stage = None;
        self.skilled_retreat = true;
        self.munitions = [false; 2];
        self.round_end_pending = true;
        Ok(())
    }

    /// Rout forces the attacker to announce a retreat when one is legal.
    pub fn play_rout(
        &mut self,
        state: &TacticalState,
        board: &Board,
        side: usize,
    ) -> Result<bool, &'static str> {
        if !self.space
            || side != 1
            || self.retreat_stage() != Some(1)
            || self.played_cards.contains(&(side, "Rout".into()))
        {
            return Err("Rout is unavailable in this window");
        }
        self.played_cards.insert((side, "Rout".into()));
        self.forced_retreat = !self.retreat_destinations(state, board, 0).is_empty();
        if self.forced_retreat {
            self.retreat_stage = Some(0);
        }
        Ok(self.forced_retreat)
    }

    pub fn retreat_is_forced(&self) -> bool {
        self.forced_retreat && self.retreat_stage() == Some(0)
    }

    pub fn decline_retreat(&mut self, side: usize) -> Result<(), &'static str> {
        if self.retreat_stage() != Some(side) || self.retreat_is_forced() {
            return Err("Not this player's retreat step");
        }
        self.retreat_stage = if side == 1 { Some(0) } else { None };
        Ok(())
    }

    pub fn announce_retreat(
        &mut self,
        state: &TacticalState,
        board: &Board,
        side: usize,
        destination: Hex,
    ) -> Result<(), &'static str> {
        if self.retreat_stage() != Some(side)
            || !self
                .retreat_destinations(state, board, side)
                .contains(&destination)
        {
            return Err("Invalid retreat destination");
        }
        self.retreat = Some((side, destination));
        self.retreat_stage = None;
        self.forced_retreat = false;
        Ok(())
    }

    /// Resolve an announced retreat after hits are assigned. Return the token to place.
    pub fn finish_space_round(
        &mut self,
        state: &mut TacticalState,
        board: &Board,
    ) -> Result<Option<(Seat, Hex)>, &'static str> {
        if !self.round_end_pending
            || self.duranium_pending().is_some()
            || self.pending != [0, 0]
            || self.munitions.iter().any(|&v| v)
        {
            return Err("Space round is not ready");
        }
        self.round_end_pending = false;
        self.space_rolls = None;
        let announced = self.retreat.take();
        if self.outcome() != Outcome::Ongoing {
            return Ok(None);
        }
        if let Some((side, destination)) = announced {
            let legal = if self.skilled_retreat {
                // The choice was validated before the card was played.
                true
            } else {
                self.retreat_destinations(state, board, side)
                    .contains(&destination)
            };
            if legal {
                let mut ids: Vec<_> = self.sides[side].keys().copied().collect();
                let owner = state.units[&ids[0]].owner;
                let mut cargo_sources: BTreeSet<_> = self.participants.iter().copied().collect();
                if state.production.fleet_supply.contains_key(&owner) {
                    let fleet = state.fleet_limit(owner);
                    let mut ships: Vec<_> = state
                        .units
                        .values()
                        .filter(|u| {
                            u.owner == owner
                                && u.kind.is_ship()
                                && u.kind != crate::tactical::Kind::Fighter
                                && (u.location == Location::Space(destination)
                                    || ids.contains(&u.id))
                        })
                        .map(|u| {
                            (
                                state
                                    .production
                                    .profiles
                                    .get(&(owner, u.kind))
                                    .map_or(0, |p| p.cost_halves),
                                u.id,
                            )
                        })
                        .collect();
                    ships.sort();
                    let excess = ships.len().saturating_sub(usize::from(fleet));
                    for (_, id) in ships.into_iter().take(excess) {
                        if ids.contains(&id) {
                            ids.retain(|v| *v != id);
                            self.sides[side].remove(&id);
                        } else {
                            cargo_sources.insert(id);
                            state.units.remove(&id);
                        }
                    }
                }
                // Capacity is checked after combat. Preserve ground forces first, then fighters.
                let mut carriers: Vec<_> = ids
                    .iter()
                    .filter_map(|id| {
                        state
                            .units
                            .get(id)
                            .filter(|u| u.capacity > 0)
                            .map(|u| (u.id, u16::from(u.capacity)))
                    })
                    .collect();
                for u in state.units.values().filter(|u| {
                    u.owner == owner
                        && u.kind.is_ship()
                        && u.location == Location::Space(destination)
                        && u.capacity > 0
                }) {
                    let used: u16 = state
                        .units
                        .values()
                        .filter(|c| {
                            c.location == (Location::Cargo { carrier: u.id })
                                && !cargo_sources.contains(&u.id)
                        })
                        .map(|c| u16::from(c.capacity_used))
                        .sum();
                    carriers.push((u.id, u16::from(u.capacity).saturating_sub(used)));
                }
                let mut cargo: Vec<_> = state.units.values().filter(|u| u.owner == owner &&
                    matches!(u.location, Location::Cargo { carrier } if cargo_sources.contains(&carrier)))
                    .map(|u| (u.id, u.capacity_used)).collect();
                cargo.sort();
                for (id, used) in cargo {
                    if let Some((carrier, free)) = carriers
                        .iter_mut()
                        .find(|(_, free)| *free >= u16::from(used))
                    {
                        *free -= u16::from(used);
                        state.units.get_mut(&id).unwrap().location =
                            Location::Cargo { carrier: *carrier };
                    } else {
                        state.units.remove(&id);
                    }
                }
                let mut capacity: u16 = carriers.iter().map(|(_, free)| *free).sum();
                let existing_fighters: Vec<_> = state
                    .units
                    .values()
                    .filter(|u| {
                        u.owner == owner
                            && u.kind == crate::tactical::Kind::Fighter
                            && u.location == Location::Space(destination)
                    })
                    .map(|u| (u.id, u16::from(u.capacity_used)))
                    .collect();
                for (id, used) in existing_fighters {
                    if used > capacity {
                        state.units.remove(&id);
                    } else {
                        capacity -= used;
                    }
                }
                let mut moved = false;
                for id in ids {
                    let unit = &state.units[&id];
                    if unit.kind == crate::tactical::Kind::Fighter {
                        let used = u16::from(unit.capacity_used);
                        if used > capacity {
                            self.sides[side].remove(&id);
                            continue;
                        }
                        capacity -= used;
                    }
                    state.units.get_mut(&id).unwrap().location = Location::Space(destination);
                    self.retreated.insert(id);
                    self.sides[side].remove(&id);
                    moved = true;
                }
                self.retreat_draw = self.skilled_retreat;
                self.skilled_retreat = false;
                return Ok(moved.then_some((owner, destination)));
            }
        }
        for side in 0..2 {
            if self.devotion_enabled[side]
                && !self.sides[1 - side].is_empty()
                && self.sides[side].keys().any(|id| {
                    state.units.get(id).is_some_and(|u| {
                        matches!(
                            u.kind,
                            crate::tactical::Kind::Cruiser | crate::tactical::Kind::Destroyer
                        )
                    })
                })
            {
                self.devotion_side = Some(side);
                return Ok(None);
            }
        }
        self.begin_next_space_round();
        Ok(None)
    }

    pub fn round_needs_finish(&self) -> bool {
        self.round_end_pending
            && self.duranium_pending().is_none()
            && self.pending == [0, 0]
            && self.last_sustain.is_none()
            && !self.munitions.iter().any(|&v| v)
    }

    pub fn card_effect(&mut self, side: usize, name: &str) -> Result<(), &'static str> {
        if self.barrage_scramble.is_some()
            || side > 1
            || self.assault_side().is_some()
            || self.sol_reinforcement.is_some()
            || self.devotion_side.is_some()
            || self.devotion_target.is_some()
            || self.ambush_side.is_some()
            || (self.barrage_pending() && name != "Waylay")
            || (self.space_rolls.is_some() && self.munitions.iter().any(|&v| v))
            || self.outcome() != Outcome::Ongoing
        {
            return Err("Combat card unavailable");
        }
        if self.played_cards.contains(&(side, name.to_owned())) {
            return Err("This card was already played this round");
        }
        if self.last_sustain.is_some() && !matches!(name, "Direct Hit" | "Reflective Shielding") {
            return Err("Resolve the sustain reaction first");
        }
        match name {
            "Waylay" if self.barrage_pending() && self.barrage_dice(side) > 0 => {
                self.barrage_all_ships[side] = true;
            }
            "Morale Boost" if self.pending == [0, 0] => self.bonus[side] += 1,
            "Fighter Prototype" if self.space && self.round == 0 && self.pending == [0, 0] => {
                self.fighter_bonus[side] += 2
            }
            "Emergency Repairs" if self.pending == [0, 0] => {
                for unit in self.sides[side].values_mut() {
                    unit.damaged = false;
                }
            }
            "Shields Holding" if self.space && self.pending[side] > 0 => {
                self.pending[side] = self.pending[side].saturating_sub(2);
            }
            "Intercept"
                if self.space
                    && self.retreat.is_some_and(|(s, _)| s != side)
                    && self.pending == [0, 0] =>
            {
                self.retreat = None;
            }
            "Reflective Shielding"
                if self.space && self.last_sustain.is_some_and(|(s, _)| s == side) =>
            {
                let opponent = 1 - side;
                self.pending[opponent] = self.pending[opponent]
                    .saturating_add(2)
                    .min(self.hit_points(opponent));
            }
            "Direct Hit"
                if self.space
                    && self.last_sustain.is_some_and(|(s, id)| {
                        s != side && !self.direct_hit_immune.contains(&id)
                    }) =>
            {
                let (target_side, id) = self.last_sustain.take().unwrap();
                self.sides[target_side].remove(&id);
                self.record_destruction(target_side, id);
                let hp = self.hit_points(target_side);
                self.pending[target_side] = self.pending[target_side].min(hp);
            }
            _ => return Err("Card cannot be played in this combat window"),
        }
        self.played_cards.insert((side, name.to_owned()));
        Ok(())
    }

    pub fn outcome(&self) -> Outcome {
        if self.barrage_scramble.is_some()
            || self.magen_pending().is_some()
            || self.duranium_pending().is_some()
            || self.yin_agent.is_some()
            || !self.courageous_offers.is_empty()
            || self.courageous_targets.is_some()
            || self.devotion_side.is_some()
            || self.devotion_target.is_some()
        {
            return Outcome::Ongoing;
        }
        if self.pending != [0, 0] || self.last_sustain.is_some() || self.harrow_ready() {
            return Outcome::Ongoing;
        }
        if self.retreat_draw {
            return Outcome::RetreatDraw;
        }
        match (self.sides[0].is_empty(), self.sides[1].is_empty()) {
            (true, true) => Outcome::MutualDestruction,
            (false, true) => Outcome::Winner(0),
            (true, false) => Outcome::Winner(1),
            _ => Outcome::Ongoing,
        }
    }

    pub fn harrow_ready(&self) -> bool {
        !self.harrow_weapons.is_empty()
            && self.round > self.harrow_round
            && self.pending == [0, 0]
            && !self.sides[1].is_empty()
    }

    pub(crate) fn disable_harrow(&mut self) {
        self.harrow_weapons.clear();
    }

    pub fn harrow_weapons(&self) -> &BTreeMap<UnitId, Ability> {
        &self.harrow_weapons
    }

    /// Resolve one bombardment per selected ship at the end of a ground round.
    pub fn roll_harrow(
        &mut self,
        state: &mut TacticalState,
        ships: &[UnitId],
        dice: &[u8],
    ) -> Result<u32, &'static str> {
        if !self.harrow_ready()
            || ships.iter().collect::<BTreeSet<_>>().len() != ships.len()
            || ships.iter().any(|id| !self.harrow_weapons.contains_key(id))
        {
            return Err("Harrow unavailable");
        }
        let mut weapons: Vec<_> = ships.iter().map(|id| self.harrow_weapons[id]).collect();
        if self.harrow_plasma {
            if let Some(best) = weapons.iter_mut().min_by_key(|w| w.hits_on) {
                best.dice = best.dice.saturating_add(1);
            }
        }
        let count: usize = weapons.iter().map(|w| usize::from(w.dice)).sum();
        if dice.len() != count || dice.iter().any(|d| !(1..=10).contains(d)) {
            return Err("Invalid Harrow dice");
        }
        let mut rolls = dice.iter();
        let mut hits = 0;
        for weapon in weapons {
            for _ in 0..weapon.dice {
                hits += u32::from(*rolls.next().unwrap() >= weapon.hits_on);
            }
        }
        if !ships.is_empty() {
            if let Some((system, planet)) = &self.x89_harrow {
                hits *= 2;
                if let Some(&owner) = state.planet_owners.get(&(*system, planet.clone())) {
                    state.production.exhausted.insert((owner, planet.clone()));
                }
            }
        }
        self.pending[1] = hits.min(self.hit_points(1));
        self.harrow_round = self.round;
        self.ground_rolls = None;
        Ok(hits)
    }

    pub fn harrow_dice(&self, ships: &[UnitId]) -> usize {
        let count: usize = ships
            .iter()
            .filter_map(|id| self.harrow_weapons.get(id))
            .map(|w| usize::from(w.dice))
            .sum();
        count + usize::from(self.harrow_plasma && count > 0)
    }

    pub fn barrage_pending(&self) -> bool {
        self.barrage_pending
            && self.barrage_scramble.is_none()
            && self.assault_side().is_none()
            && self.ambush_side.is_none()
            && self.pending == [0; 2]
            && self.last_sustain.is_none()
            && self.outcome() == Outcome::Ongoing
            && (0..2).any(|side| {
                self.barrage[side]
                    .iter()
                    .any(|(id, _)| self.sides[side].contains_key(id))
            })
    }

    /// The active player resolves start-of-combat abilities before the defender.
    pub fn assault_side(&self) -> Option<usize> {
        if !self.space || self.round != 0 || self.pending != [0; 2] || self.last_sustain.is_some() {
            return None;
        }
        (0..2).find(|&side| {
            self.assault_cannon[side]
                && !(side == 1 && self.ambush_side == Some(0))
                && self.sides[side]
                    .keys()
                    .filter(|id| !self.fighters.contains(id))
                    .count()
                    >= 3
                && self.sides[1 - side]
                    .keys()
                    .any(|id| !self.fighters.contains(id))
        })
    }

    pub fn assault_targets(&self) -> Vec<UnitId> {
        self.assault_side().map_or_else(Vec::new, |side| {
            self.sides[1 - side]
                .keys()
                .filter(|id| !self.fighters.contains(id))
                .copied()
                .collect()
        })
    }

    /// The opponent destroys a non-fighter ship without using Sustain Damage.
    pub fn resolve_assault(&mut self, target: UnitId) -> Result<(), &'static str> {
        let side = self.assault_side().ok_or("Assault Cannon unavailable")?;
        if !self.assault_targets().contains(&target) {
            return Err("Choose an opposing non-fighter ship");
        }
        self.assault_cannon[side] = false;
        self.sides[1 - side].remove(&target);
        self.record_destruction(1 - side, target);
        self.ambush_units.remove(&target);
        if self.ambush_units.is_empty() {
            self.ambush_side = None;
        }
        Ok(())
    }

    pub fn ambush_side(&self) -> Option<usize> {
        self.ambush_side
            .filter(|side| self.assault_side().is_none_or(|s| s > *side))
    }
    pub fn ambush_candidates(&self) -> Vec<UnitId> {
        self.ambush_units.keys().copied().collect()
    }
    pub(crate) fn disable_ambush(&mut self, side: usize) {
        if self.ambush_side == Some(side) {
            self.ambush_side = None;
            self.ambush_units.clear();
        }
    }
    /// Resolve up to two selected cruisers or destroyers before anti-fighter barrage.
    pub fn roll_ambush(&mut self, ships: &[UnitId], dice: &[u8]) -> Result<u32, &'static str> {
        let side = self.ambush_side().ok_or("Ambush unavailable")?;
        if ships.len() > 2
            || ships.len() != dice.len()
            || ships.iter().collect::<BTreeSet<_>>().len() != ships.len()
            || ships.iter().any(|id| !self.ambush_units.contains_key(id))
            || dice.iter().any(|d| !(1..=10).contains(d))
        {
            return Err("Invalid ambush selection or dice");
        }
        let hits = ships
            .iter()
            .zip(dice)
            .filter(|(id, die)| **die >= self.ambush_units[id])
            .count() as u32;
        self.pending[1 - side] = hits.min(self.hit_points(1 - side));
        self.ambush_side = None;
        self.ambush_units.clear();
        Ok(hits)
    }

    pub fn barrage_dice(&self, side: usize) -> usize {
        self.barrage
            .get(side)
            .map(|v| {
                v.iter()
                    .filter(|(id, _)| self.sides[side].contains_key(id))
                    .map(|(_, a)| usize::from(a.dice))
                    .sum()
            })
            .unwrap_or(0)
    }

    pub fn has_barrage_scramble(&self) -> bool {
        self.barrage_scramble.is_some()
    }

    pub fn hold_barrage_scramble(&mut self, dice: [&[u8]; 2]) -> Result<(), &'static str> {
        self.clone().roll_barrage(dice)?;
        self.barrage_scramble = Some([dice[0].to_vec(), dice[1].to_vec()]);
        Ok(())
    }

    pub fn close_barrage_scramble(
        &mut self,
        reroll: Option<(usize, &[u8])>,
    ) -> Result<[u32; 2], &'static str> {
        let mut dice = self
            .barrage_scramble
            .clone()
            .ok_or("No barrage roll to resolve")?;
        if let Some((side, rolls)) = reroll {
            if side > 1
                || rolls.len() != self.barrage_dice(side)
                || rolls.iter().any(|d| !(1..=10).contains(d))
            {
                return Err("Invalid barrage reroll");
            }
            dice[side] = rolls.to_vec();
        }
        self.barrage_scramble = None;
        self.roll_barrage([&dice[0], &dice[1]])
    }

    /// Both sides roll before casualties are resolved.
    pub fn roll_barrage(&mut self, dice: [&[u8]; 2]) -> Result<[u32; 2], &'static str> {
        if !self.barrage_pending() {
            return Err("Barrage is not available");
        }
        let mut hits = [0u32; 2];
        for side in 0..2 {
            if dice[side].len() != self.barrage_dice(side)
                || dice[side].iter().any(|d| !(1..=10).contains(d))
            {
                return Err("Invalid barrage dice");
            }
            let mut rolls = dice[side].iter();
            for (_, ability) in self.barrage[side]
                .iter()
                .filter(|(id, _)| self.sides[side].contains_key(id))
            {
                for _ in 0..ability.dice {
                    if *rolls.next().unwrap() >= ability.hits_on {
                        hits[side] += 1;
                    }
                }
            }
        }
        self.barrage_resolving = true;
        for side in 0..2 {
            if self.barrage_all_ships[1 - side] {
                self.pending[side] = hits[1 - side].min(self.hit_points(side));
                continue;
            }
            let targets: Vec<_> = self.sides[side]
                .keys()
                .filter(|id| self.fighters.contains(id))
                .copied()
                .take(hits[1 - side] as usize)
                .collect();
            for id in targets {
                self.sides[side].remove(&id);
                self.record_destruction(side, id);
            }
        }
        self.barrage_resolving = false;
        self.barrage_casualties = self.pending != [0, 0];
        self.barrage_pending = false;
        self.barrage_resolved = true;
        Ok(hits)
    }

    pub fn pending(&self, side: usize) -> Option<u32> {
        self.pending.get(side).copied()
    }
    pub fn side(&self, side: usize) -> Option<&BTreeMap<UnitId, Combatant>> {
        self.sides.get(side)
    }
    pub fn round(&self) -> u32 {
        self.round
    }

    /// Commit resolved casualties to the tactical state, including cargo lost
    /// with destroyed carriers. Other units are left untouched.
    pub fn apply(&self, state: &mut crate::tactical::TacticalState) -> Result<(), &'static str> {
        if self.outcome() == Outcome::Ongoing || self.round_end_pending {
            return Err("Battle is not resolved");
        }
        for id in &self.participants {
            if self.retreated.contains(id) {
                continue;
            }
            let survivor = self.sides.iter().find_map(|side| side.get(id));
            if let Some(unit) = survivor {
                if let Some(target) = state.units.get_mut(id) {
                    target.damaged = unit.damaged;
                }
            } else {
                state.units.remove(id);
                state
                    .units
                    .retain(|_, u| u.location != crate::tactical::Location::Cargo { carrier: *id });
            }
        }
        Ok(())
    }

    /// Dice order is ascending unit ID. Both sides roll before casualties.
    pub fn roll(&mut self, dice: [&[u8]; 2], modifiers: [i8; 2]) -> Result<(), &'static str> {
        if self.barrage_scramble.is_some()
            || self.assault_side().is_some()
            || self.magen_pending().is_some()
            || self.duranium_pending().is_some()
            || self.yin_agent.is_some()
            || !self.courageous_offers.is_empty()
            || self.courageous_targets.is_some()
            || self.sol_reinforcement.is_some()
            || self.devotion_side.is_some()
            || self.devotion_target.is_some()
            || self.barrage_pending()
            || self.harrow_ready()
            || self.ambush_side.is_some()
            || self.retreat_stage.is_some()
            || self.round_end_pending
            || self.last_sustain.is_some()
            || self.pending != [0, 0]
            || self.outcome() != Outcome::Ongoing
        {
            return Err("Cannot roll now");
        }
        let mut hits = [0u32; 2];
        let mut ground_rolls = [Vec::new(), Vec::new()];
        self.roll_units = [Vec::new(), Vec::new()];
        for side in 0..2 {
            let expected: usize = self.sides[side].values().map(|u| usize::from(u.dice)).sum();
            if dice[side].len() != expected || dice[side].iter().any(|d| !(1..=10).contains(d)) {
                return Err("Invalid dice");
            }
            let mut rolls = dice[side].iter();
            for (id, unit) in &self.sides[side] {
                for _ in 0..unit.dice {
                    let die = GroundDie {
                        value: *rolls.next().unwrap(),
                        extra_hits_on_nine: self.extra_hits_on_nine.contains(id),
                        threshold: self
                            .threshold_with_modifier(side, *id, modifiers[side])
                            .unwrap(),
                    };
                    ground_rolls[side].push(die);
                    self.roll_units[side].push(*id);
                    hits[side] += die.hits();
                }
            }
        }
        self.bonus = [0; 2];
        self.fighter_bonus = [0; 2];
        if !self.space {
            hits = self.ground_combat_hits(hits);
        }
        // Excess hits cannot be assigned beyond available hit points.
        for side in 0..2 {
            let hp = self.hit_points(side);
            self.pending[side] = hits[1 - side].min(hp);
        }
        self.round += 1;
        self.duranium_resolved = [false; 2];
        self.sustained_round.clear();
        self.barrage_resolved = true;
        self.played_cards.clear();
        self.space_rolls = self.space.then_some(ground_rolls.clone());
        self.ground_rolls = (!self.space).then_some(ground_rolls);
        self.round_end_pending = self.space;
        Ok(())
    }

    pub fn assign_hit(
        &mut self,
        side: usize,
        id: UnitId,
        sustain: bool,
    ) -> Result<(), &'static str> {
        if self.yin_agent.is_some()
            || !self.courageous_offers.is_empty()
            || self.courageous_targets.is_some()
            || side > 1
            || self.pending[side] == 0
            || self.last_sustain.is_some()
            || self.munitions.iter().any(|&v| v)
        {
            return Err("No hit to assign");
        }
        let unit = self.sides[side].get(&id).ok_or("Unknown combatant")?;
        let can_sustain = self.sustain_allowed(side, unit);
        if sustain {
            if !can_sustain {
                return Err("Cannot sustain damage");
            }
            self.sides[side].get_mut(&id).unwrap().damaged = true;
            self.sustained_round.insert(id);
            if self.space {
                self.last_sustain = Some((side, id));
            }
        } else {
            self.sides[side].remove(&id);
            self.record_destruction(side, id);
        }
        self.pending[side] = self.pending[side]
            .saturating_sub(if sustain { self.sustain_hits[side] } else { 1 })
            .min(self.hit_points(side));
        if self.pending == [0, 0] {
            self.barrage_casualties = false;
        }
        self.ground_rolls = None;
        self.space_rolls = None;
        Ok(())
    }
}

#[cfg(test)]
mod munitions_tests {
    use super::*;
    use crate::tactical::{Kind, Unit};

    #[test]
    fn courageous_discards_hits_without_remaining_targets() {
        let system = Hex { q: 0, r: 0 };
        let mut state = TacticalState::new(BTreeMap::new());
        for (id, owner) in [(1, 0), (2, 1)] {
            state.units.insert(
                id,
                Unit {
                    id,
                    owner,
                    kind: Kind::Cruiser,
                    location: Location::Space(system),
                    move_value: 1,
                    capacity: 0,
                    capacity_used: 1,
                    combat_hits_on: 5,
                    combat_dice: 1,
                    sustain: false,
                    damaged: false,
                },
            );
        }
        let mut battle = Battle::space(&state, system, 0).unwrap().unwrap();
        battle.decline_retreat(1).unwrap();
        battle.decline_retreat(0).unwrap();
        battle.roll([&[10], &[10]], [0, 0]).unwrap();
        battle.assign_hit(0, 1, false).unwrap();
        battle.courageous_targets = Some((1, 1));
        battle.resolve_courageous_target(2).unwrap();
        assert_eq!(battle.pending(1), Some(0));
        assert_eq!(battle.outcome(), Outcome::MutualDestruction);
    }

    #[test]
    fn excess_hits_are_discarded_when_last_ship_is_destroyed_without_sustaining() {
        let system = Hex { q: 0, r: 0 };
        let mut state = TacticalState::new(BTreeMap::new());
        for (id, owner, dice, sustain) in [(1, 0, 2, false), (2, 1, 1, true)] {
            state.units.insert(
                id,
                Unit {
                    id,
                    owner,
                    kind: Kind::Dreadnought,
                    location: Location::Space(system),
                    move_value: 1,
                    capacity: 0,
                    capacity_used: 1,
                    combat_hits_on: 5,
                    combat_dice: dice,
                    sustain,
                    damaged: false,
                },
            );
        }
        let mut battle = Battle::space(&state, system, 0).unwrap().unwrap();
        battle.decline_retreat(1).unwrap();
        battle.decline_retreat(0).unwrap();
        battle.roll([&[10, 10], &[1]], [0, 0]).unwrap();
        assert_eq!(battle.pending(1), Some(2));
        battle.assign_hit(1, 2, false).unwrap();
        assert_eq!(battle.pending(1), Some(0));
    }

    #[test]
    fn thalnos_adds_one_and_destroys_units_without_a_rerolled_hit() {
        let system = Hex { q: 0, r: 0 };
        let mut state = TacticalState::new(BTreeMap::new());
        for (id, owner) in [(1, 0), (2, 1)] {
            state.units.insert(
                id,
                Unit {
                    id,
                    owner,
                    kind: Kind::Cruiser,
                    location: Location::Space(system),
                    move_value: 1,
                    capacity: 0,
                    capacity_used: 1,
                    combat_hits_on: 8,
                    combat_dice: 1,
                    sustain: false,
                    damaged: false,
                },
            );
        }
        let mut battle = Battle::space(&state, system, 0).unwrap().unwrap();
        battle.decline_retreat(1).unwrap();
        battle.decline_retreat(0).unwrap();
        battle.roll([&[1], &[1]], [0, 0]).unwrap();
        let mut hit = battle.clone();
        hit.reroll_thalnos(0, &[0].into(), &[7]).unwrap();
        assert_eq!(hit.pending(1), Some(1));
        assert!(hit.side(0).unwrap().contains_key(&1));
        battle.reroll_thalnos(0, &[0].into(), &[6]).unwrap();
        assert!(!battle.side(0).unwrap().contains_key(&1));
        assert!(battle.thalnos_dice(0).is_none());
    }

    #[test]
    fn reroll_updates_hits_before_casualties() {
        let system = Hex { q: 0, r: 0 };
        let mut state = TacticalState::new(BTreeMap::new());
        for (id, owner) in [(1, 0), (2, 1)] {
            state.units.insert(
                id,
                Unit {
                    id,
                    owner,
                    kind: Kind::Cruiser,
                    location: Location::Space(system),
                    move_value: 1,
                    capacity: 0,
                    capacity_used: 1,
                    combat_hits_on: 8,
                    combat_dice: 1,
                    sustain: false,
                    damaged: false,
                },
            );
        }
        let mut battle = Battle::space(&state, system, 0).unwrap().unwrap();
        battle.decline_retreat(1).unwrap();
        battle.decline_retreat(0).unwrap();
        battle.enable_munitions(0).unwrap();
        assert!(battle.enable_munitions(0).is_err());
        battle.roll([&[2], &[10]], [0, 0]).unwrap();
        assert_eq!(battle.pending(0), Some(1));
        assert!(battle.assign_hit(0, 1, false).is_err());
        assert!(battle.reroll_munitions(0, &[2].into(), &[9]).is_err());
        battle.reroll_munitions(0, &[0].into(), &[9]).unwrap();
        assert_eq!(battle.pending(1), Some(1));
        assert!(battle.munitions_dice(0).is_none());
        battle.assign_hit(0, 1, false).unwrap();
        battle.assign_hit(1, 2, false).unwrap();
        battle
            .finish_space_round(
                &mut state,
                &Board::from_json(r#"{"tiles":[{"q":0,"r":0,"id":"01"}]}"#).unwrap(),
            )
            .unwrap();
        assert_eq!(battle.outcome(), Outcome::MutualDestruction);
    }
}
