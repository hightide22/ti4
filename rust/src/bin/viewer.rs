use macroquad::prelude::*;
use std::{collections::BTreeMap, fs, path::PathBuf};
use ti4_core::{board::Board, hex::Hex};

#[derive(serde::Deserialize)]
struct System {
    name: String,
    #[serde(rename = "imagePath")]
    image: String,
}

fn window_conf() -> Conf {
    Conf { window_title: "Twilight Imperium | Galaxy Viewer".into(), window_width: 1440,
        window_height: 900, high_dpi: true, ..Default::default() }
}

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).parent().unwrap().to_path_buf()
}

fn point(hex: Hex) -> Vec2 {
    let (x, y) = hex.world();
    vec2(x as f32, -y as f32)
}

fn fit(board: &Board, width: f32, height: f32) -> (Vec2, f32) {
    let points: Vec<_> = board.tiles().map(|t| point(t.position)).collect();
    let min = points.iter().fold(vec2(f32::INFINITY, f32::INFINITY), |a, &b| a.min(b));
    let max = points.iter().fold(vec2(f32::NEG_INFINITY, f32::NEG_INFINITY), |a, &b| a.max(b));
    let span = max - min + vec2(2.4, 2.4);
    ((min + max) * 0.5, (width / span.x).min(height / span.y).max(8.0))
}

#[macroquad::main(window_conf)]
async fn main() {
    let root = root();
    let args: Vec<_> = std::env::args().skip(1).collect();
    let smoke = args.iter().any(|a| a == "--smoke-test");
    let map = args.iter().find(|a| a.as_str() != "--smoke-test").map(PathBuf::from)
        .unwrap_or_else(|| root.join("maps/three_player.json"));
    let board = Board::from_json(&fs::read_to_string(map).expect("Cannot read map"))
        .expect("Invalid map");
    let resources = root.join("assets/source/asyncti4/src/main/resources");
    let mut systems = BTreeMap::new();
    for tile in board.tiles() {
        if systems.contains_key(&tile.id) { continue; }
        let definition = fs::read_to_string(resources.join("systems").join(format!("{}.json", tile.id)))
            .ok().and_then(|s| serde_json::from_str::<System>(&s).ok());
        if let Some(definition) = definition {
            let texture = load_texture(&resources.join("tiles").join(&definition.image).to_string_lossy()).await.ok();
            if let Some(ref texture) = texture { texture.set_filter(FilterMode::Linear); }
            systems.insert(tile.id.clone(), (definition.name, texture));
        }
    }
    let mut selected: Option<Hex> = None;
    let (mut center, mut zoom) = fit(&board, 1000.0, 700.0);
    let mut last_size = vec2(0.0, 0.0);
    let mut manual = false;
    let mut drag: Option<Vec2> = None;
    let mut frames = 0;
    loop {
        let size = vec2(screen_width(), screen_height());
        let panel = 280.0_f32.min(size.x * 0.32);
        let area = size.x - panel;
        if (!manual && size != last_size) || is_key_pressed(KeyCode::F) {
            (center, zoom) = fit(&board, area - 36.0, size.y - 80.0);
            manual = false;
        }
        last_size = size;
        let origin = vec2(area * 0.5, size.y * 0.5);
        let mouse: Vec2 = mouse_position().into();
        if mouse.x < area {
            let wheel = mouse_wheel().1;
            if wheel != 0.0 {
                let before = center + (mouse - origin) / zoom;
                zoom = (zoom * 1.15_f32.powf(wheel)).clamp(8.0, 400.0);
                center = before - (mouse - origin) / zoom;
                manual = true;
            }
            if is_mouse_button_pressed(MouseButton::Right) || is_mouse_button_pressed(MouseButton::Middle) {
                drag = Some(mouse);
            }
        }
        if !is_mouse_button_down(MouseButton::Right) && !is_mouse_button_down(MouseButton::Middle) { drag = None; }
        if let Some(previous) = drag {
            center -= (mouse - previous) / zoom;
            drag = Some(mouse);
            manual = true;
        }
        let screen = |h: Hex| origin + (point(h) - center) * zoom;
        let hover = board.tiles().filter(|t| screen(t.position).distance(mouse) < zoom * 0.9)
            .min_by(|a,b| screen(a.position).distance(mouse).total_cmp(&screen(b.position).distance(mouse)))
            .map(|t| t.position).filter(|_| mouse.x < area);
        if is_mouse_button_pressed(MouseButton::Left) && mouse.x < area { selected = hover; }
        if is_key_pressed(KeyCode::Escape) { selected = None; }
        clear_background(Color::from_rgba(9, 14, 25, 255));
        for i in 0..160_u32 {
            let x = ((i.wrapping_mul(7919) % 1009) as f32 / 1009.0) * area;
            let y = ((i.wrapping_mul(3571) % 997) as f32 / 997.0) * size.y;
            draw_circle(x, y, 1.0, Color::from_rgba(90, 117, 150, 105));
        }
        for tile in board.tiles() {
            let p = screen(tile.position);
            if p.x > area + zoom || p.x < -zoom || p.y < -zoom || p.y > size.y + zoom { continue; }
            if let Some((_, Some(texture))) = systems.get(&tile.id) {
                let w = zoom * 2.0;
                let h = w * texture.height() / texture.width();
                draw_texture_ex(texture, p.x - w/2.0, p.y - h/2.0, WHITE,
                    DrawTextureParams { dest_size: Some(vec2(w,h)), ..Default::default() });
            } else { draw_poly(p.x, p.y, 6, zoom, 30.0, DARKGRAY); }
            if selected == Some(tile.position) || hover == Some(tile.position) {
                draw_poly_lines(p.x, p.y, 6, zoom * 0.98, 30.0, 3.0,
                    if selected == Some(tile.position) { GOLD } else { SKYBLUE });
            }
        }
        draw_rectangle(area, 0.0, panel, size.y, Color::from_rgba(18, 27, 43, 255));
        draw_rectangle(area, 0.0, 2.0, size.y, Color::from_rgba(61, 97, 127, 255));
        draw_text("TWILIGHT IMPERIUM", area + 18.0, 38.0, 23.0, SKYBLUE);
        draw_text("GALAXY VIEWER", area + 18.0, 62.0, 16.0, LIGHTGRAY);
        draw_line(area + 18.0, 78.0, size.x - 18.0, 78.0, 1.0, DARKGRAY);
        if let Some(tile) = selected.and_then(|h| board.get(h)) {
            let name = systems.get(&tile.id).map(|s| s.0.as_str()).unwrap_or("Unknown system");
            draw_text(&tile.id, area + 18.0, 112.0, 24.0, GOLD);
            let words: Vec<_> = name.split_whitespace().collect();
            let mut line = String::new();
            let mut y = 142.0;
            for word in words {
                let candidate = format!("{line} {word}").trim().to_owned();
                if !line.is_empty() && measure_text(&candidate, None, 20, 1.0).width > panel - 36.0 {
                    draw_text(&line, area + 18.0, y, 20.0, WHITE); y += 24.0; line.clear();
                }
                if !line.is_empty() { line.push(' '); } line.push_str(word);
            }
            draw_text(&line, area + 18.0, y, 20.0, WHITE);
        } else { draw_text("Select a system", area + 18.0, 112.0, 20.0, LIGHTGRAY); }
        draw_text("Wheel: zoom", area + 18.0, size.y - 65.0, 16.0, LIGHTGRAY);
        draw_text("Right drag: pan", area + 18.0, size.y - 43.0, 16.0, LIGHTGRAY);
        draw_text("F: fit galaxy", area + 18.0, size.y - 21.0, 16.0, LIGHTGRAY);
        if smoke {
            frames += 1;
            if frames == 12 {
                let directory = root.join("previews");
                fs::create_dir_all(&directory).expect("Cannot create preview directory");
                get_screen_data().export_png(&directory.join("rust-galaxy-smoke.png").to_string_lossy());
                std::process::exit(0);
            }
        }
        next_frame().await;
    }
}
