//! Local game setup for the starter galaxies.
use macroquad::prelude::*;
use std::{fs, path::Path};
use ti4_core::{board::Board, catalog::load_faction_setup};

pub async fn choose(root: &Path, resources: &Path, smoke: bool) -> Option<(Board, Option<usize>)> {
    let factions = load_faction_setup(resources).expect("Cannot load factions");
    let mut count = 3usize;
    let mut seat = 0usize;
    let mut human = Some(0usize);
    let mut picks: Vec<usize> = [
        "sol", "jolnar", "letnev", "hacan", "xxcha", "saar", "sardakk", "l1z1x",
    ]
    .iter()
    .map(|alias| factions.iter().position(|f| &f.alias == alias).unwrap())
    .collect();
    let mut cursor = picks[0];
    let mut scroll = cursor.saturating_sub(8);
    let mut frames = 0;
    let mut error = String::new();
    loop {
        let visible = (((screen_height() - 210.0) / 27.0) as usize).max(1);
        if is_key_pressed(KeyCode::Escape) {
            return None;
        }
        let requested = [
            (KeyCode::Key3, 3),
            (KeyCode::Key4, 4),
            (KeyCode::Key5, 5),
            (KeyCode::Key6, 6),
            (KeyCode::Key7, 7),
            (KeyCode::Key8, 8),
        ]
        .into_iter()
        .find_map(|(key, n)| is_key_pressed(key).then_some(n));
        if let Some(n) = requested {
            count = n;
            seat = seat.min(count - 1);
            human = human.map(|h| h.min(count - 1));
        }
        if is_key_pressed(KeyCode::Tab) {
            seat = (seat + 1) % count;
        }
        if is_key_pressed(KeyCode::H) {
            human = if human.is_some() { None } else { Some(seat) };
        }
        if is_key_pressed(KeyCode::Y) {
            human = Some(seat);
        }
        if is_key_pressed(KeyCode::Up) {
            cursor = cursor.saturating_sub(1);
        }
        if is_key_pressed(KeyCode::Down) {
            cursor = (cursor + 1).min(factions.len() - 1);
        }
        let mouse = mouse_position();
        let clicked = is_mouse_button_pressed(MouseButton::Left);
        if clicked && mouse.0 < screen_width() * 0.45 && mouse.1 >= 150.0 {
            let index = ((mouse.1 - 150.0) / 35.0) as usize;
            if index < count {
                seat = index;
            }
        }
        let mut assign = is_key_pressed(KeyCode::Space);
        if clicked && mouse.0 >= screen_width() * 0.45 && mouse.1 >= 150.0 {
            let index = scroll + ((mouse.1 - 150.0) / 27.0) as usize;
            if index < factions.len() {
                cursor = index;
                assign = true;
            }
        }
        if assign {
            if picks
                .iter()
                .take(count)
                .enumerate()
                .any(|(i, &p)| i != seat && p == cursor)
            {
                error = "This faction is already selected".into();
            } else {
                picks[seat] = cursor;
                seat = (seat + 1) % count;
                error.clear();
            }
        }
        let wheel = mouse_wheel().1;
        if wheel > 0.0 {
            scroll = scroll.saturating_sub(3);
        }
        if wheel < 0.0 {
            scroll = (scroll + 3).min(factions.len().saturating_sub(visible));
        }
        if is_key_pressed(KeyCode::Up) || is_key_pressed(KeyCode::Down) {
            if cursor < scroll {
                scroll = cursor;
            }
            if cursor >= scroll + visible {
                scroll = cursor + 1 - visible;
            }
        }
        if is_key_pressed(KeyCode::Enter) {
            let map = root.join(match count {
                3 => "maps/three_player.json".into(),
                4 => "maps/four_player.json".into(),
                _ => format!("maps/{count}_player.json"),
            });
            let result = fs::read_to_string(map)
                .map_err(|e| e.to_string())
                .and_then(|json| Board::from_json(&json).map_err(|e| e.to_string()))
                .and_then(|board| {
                    board.with_factions(
                        &picks[..count]
                            .iter()
                            .map(|&i| factions[i].clone())
                            .collect::<Vec<_>>(),
                    )
                });
            match result {
                Ok(board) => return Some((board, human)),
                Err(e) => error = e,
            }
        }
        clear_background(Color::from_rgba(8, 13, 23, 255));
        draw_text("TWILIGHT IMPERIUM | New game", 32.0, 48.0, 30.0, SKYBLUE);
        draw_text(
            &format!(
                "{} players | {}",
                count,
                if human.is_some() {
                    "Against computer"
                } else {
                    "Hotseat"
                }
            ),
            32.0,
            92.0,
            22.0,
            WHITE,
        );
        draw_text("Seats", 32.0, 135.0, 19.0, SKYBLUE);
        draw_text("Factions", screen_width() * 0.45, 135.0, 19.0, SKYBLUE);
        for (i, &p) in picks.iter().take(count).enumerate() {
            draw_text(
                &format!(
                    "{} {} {}. {}",
                    if seat == i { ">" } else { " " },
                    if human == Some(i) { "[Human]" } else { "" },
                    i + 1,
                    factions[p].name
                ),
                32.0,
                172.0 + i as f32 * 35.0,
                20.0,
                if seat == i { GOLD } else { WHITE },
            );
        }
        for (i, faction) in factions.iter().enumerate().skip(scroll).take(visible) {
            draw_text(
                &format!("{} {}", if cursor == i { ">" } else { " " }, faction.name),
                screen_width() * 0.45,
                171.0 + (i - scroll) as f32 * 27.0,
                20.0,
                if cursor == i { GOLD } else { WHITE },
            );
        }
        draw_text(&error, 32.0, screen_height() - 63.0, 18.0, ORANGE);
        draw_text(
            "3-8: players | Tab: seat | H: mode | Y: human seat",
            32.0,
            screen_height() - 49.0,
            18.0,
            SKYBLUE,
        );
        draw_text(
            "Arrows: faction | Space: assign | Enter: start",
            32.0,
            screen_height() - 25.0,
            18.0,
            SKYBLUE,
        );
        if smoke {
            frames += 1;
            if frames == 12 {
                let directory = root.join("previews");
                fs::create_dir_all(&directory).expect("Cannot create preview directory");
                get_screen_data()
                    .export_png(&directory.join("rust-setup-smoke.png").to_string_lossy());
                std::process::exit(0);
            }
        }
        next_frame().await;
    }
}
