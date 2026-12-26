use macroquad::prelude::*;
use ti4_core::{
    combat::Battle,
    game::{Game, Payment},
    tactical::{Kind, TacticalState, UnitId},
};

#[derive(Clone)]
enum Row {
    Target(UnitId),
    Kind(Kind),
    Planet(String),
    Goods(i8),
    Xander(i8),
}

#[derive(Default)]
pub struct IndoctrinationUi {
    cursor: usize,
    target: Option<UnitId>,
    kind: Option<Kind>,
    payment: Payment,
    error: String,
}

impl IndoctrinationUi {
    fn rows(
        &self,
        game: &Game,
        state: &TacticalState,
        seat: usize,
        targets: &[UnitId],
        kinds: &[Kind],
    ) -> Vec<(String, Row)> {
        let mut rows = Vec::new();
        for &id in targets {
            rows.push((
                format!(
                    "{} Enemy infantry #{id}",
                    if self.target == Some(id) {
                        "[x]"
                    } else {
                        "[ ]"
                    }
                ),
                Row::Target(id),
            ));
        }
        for &kind in kinds {
            rows.push((
                format!(
                    "{} {kind:?} ({} influence)",
                    if self.kind == Some(kind) {
                        "[x]"
                    } else {
                        "[ ]"
                    },
                    if kind == Kind::Mech { 3 } else { 2 }
                ),
                Row::Kind(kind),
            ));
        }
        for (key, &owner) in &state.planet_owners {
            if owner == seat && !state.production.exhausted.contains(&(seat, key.1.clone())) {
                rows.push((
                    format!(
                        "{} {} ({} influence)",
                        if self.payment.planets.contains(&key.1) {
                            "[x]"
                        } else {
                            "[ ]"
                        },
                        key.1,
                        state.production.influence.get(key).unwrap_or(&0)
                    ),
                    Row::Planet(key.1.clone()),
                ));
            }
        }
        rows.push((
            format!("Trade goods + ({})", self.payment.goods),
            Row::Goods(1),
        ));
        rows.push((
            format!("Trade goods - ({})", self.payment.goods),
            Row::Goods(-1),
        ));
        if game.xander_owner(seat, 1).is_some() {
            rows.push((
                format!("Xander commodities + ({})", self.payment.xander),
                Row::Xander(1),
            ));
            rows.push((
                format!("Xander commodities - ({})", self.payment.xander),
                Row::Xander(-1),
            ));
        }
        rows
    }

    pub fn update(
        &mut self,
        game: &mut Game,
        state: &mut TacticalState,
        battle: &mut Battle,
    ) -> Option<String> {
        let (side, targets, kinds) = game.indoctrination_options(state, battle)?;
        let seat = battle.owner(side)?;
        self.target.get_or_insert(targets[0]);
        self.kind.get_or_insert(kinds[0]);
        let rows = self.rows(game, state, seat, &targets, &kinds);
        if is_key_pressed(KeyCode::Down) {
            self.cursor = (self.cursor + 1) % rows.len();
        }
        if is_key_pressed(KeyCode::Up) {
            self.cursor = (self.cursor + rows.len() - 1) % rows.len();
        }
        let visible = ((screen_height() - 160.0) / 25.0).max(1.0) as usize;
        let start = self.cursor.saturating_sub(visible - 1);
        if is_mouse_button_pressed(MouseButton::Left) {
            let i = ((mouse_position().1 - 105.0) / 25.0).floor() as i32;
            if i >= 0 && (i as usize) < visible && start + (i as usize) < rows.len() {
                self.cursor = start + i as usize;
            }
        }
        if is_key_pressed(KeyCode::Space) || is_mouse_button_pressed(MouseButton::Left) {
            match rows[self.cursor].1.clone() {
                Row::Target(id) => self.target = Some(id),
                Row::Kind(kind) => self.kind = Some(kind),
                Row::Planet(p) => {
                    if !self.payment.planets.remove(&p) {
                        self.payment.planets.insert(p);
                    }
                }
                Row::Goods(d) => {
                    self.payment.goods = if d > 0 {
                        self.payment.goods.saturating_add(1)
                    } else {
                        self.payment.goods.saturating_sub(1)
                    };
                }
                Row::Xander(d) => {
                    self.payment.xander = if d > 0 {
                        self.payment.xander.saturating_add(1)
                    } else {
                        self.payment.xander.saturating_sub(1)
                    };
                }
            }
        }
        let choice = if is_key_pressed(KeyCode::D) {
            Some(None)
        } else if is_key_pressed(KeyCode::Enter) {
            Some(Some((self.target?, self.kind?, self.payment.clone())))
        } else {
            None
        };
        if let Some(choice) = choice {
            match game.resolve_indoctrination(state, battle, choice) {
                Ok(()) => {
                    *self = Self::default();
                    return Some("Indoctrination resolved".into());
                }
                Err(e) => {
                    self.error = e.into();
                    return Some(e.into());
                }
            }
        }
        None
    }

    pub fn draw(&self, game: &Game, state: &TacticalState, battle: &Battle) {
        let Some((side, targets, kinds)) = game.indoctrination_options(state, battle) else {
            return;
        };
        let Some(seat) = battle.owner(side) else {
            return;
        };
        let rows = self.rows(game, state, seat, &targets, &kinds);
        draw_rectangle(
            0.0,
            0.0,
            screen_width(),
            screen_height(),
            Color::from_rgba(8, 13, 23, 250),
        );
        draw_text("YIN INDOCTRINATION", 32.0, 45.0, 28.0, SKYBLUE);
        let visible = ((screen_height() - 160.0) / 25.0).max(1.0) as usize;
        let start = self.cursor.saturating_sub(visible - 1);
        for (i, (label, _)) in rows.iter().enumerate().skip(start).take(visible) {
            draw_text(
                label,
                32.0,
                120.0 + (i - start) as f32 * 25.0,
                20.0,
                if i == self.cursor { GOLD } else { WHITE },
            );
        }
        draw_text(&self.error, 32.0, screen_height() - 58.0, 18.0, ORANGE);
        draw_text(
            "Up/Down: select | Space: toggle | Enter: pay and replace | D: decline",
            32.0,
            screen_height() - 30.0,
            20.0,
            SKYBLUE,
        );
    }
}
