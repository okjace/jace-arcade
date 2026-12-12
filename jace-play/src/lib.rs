//! What the Jace arcade games share: the window (full screen, scaled to fit, F to switch),
//! a steady 60 updates a second, input, and Jace Games achievements.
//!
//! Achievements: the Jace Games Launcher starts store games with JACE_PLAY_TOKEN (a play key
//! for this player and game) and JACE_PLAY_API. Without them the game just plays normally.

use macroquad::prelude::*;
use std::collections::HashSet;
use std::sync::mpsc::{channel, Receiver, Sender};

/// What the player pressed this update, in the game's own coordinates.
#[derive(Default, Clone)]
pub struct Input {
    pub left: bool,
    pub right: bool,
    pub up: bool,
    pub down: bool,
    /// Pressed this update (not held).
    pub left_pressed: bool,
    pub right_pressed: bool,
    pub up_pressed: bool,
    pub down_pressed: bool,
    /// Space or Enter pressed this update.
    pub action: bool,
    /// Escape pressed this update.
    pub back: bool,
    /// The mouse or finger, in game coordinates.
    pub pointer: Vec2,
    pub pointer_down: bool,
    pub clicked: bool,
    pub released: bool,
}

/// A game: its size, its rules (update) and its looks (draw).
pub trait Game {
    const W: f32;
    const H: f32;
    fn update(&mut self, input: &Input, ach: &mut Achievements);
    fn draw(&self);
}

/// Unlocks achievements in the background and shows "Achievement unlocked" notes.
pub struct Achievements {
    token: Option<String>,
    api: String,
    sent: HashSet<String>,
    tx: Sender<String>,
    rx: Receiver<String>,
    toasts: Vec<(String, f32)>,
}

impl Default for Achievements {
    fn default() -> Self {
        Self::from_env()
    }
}

impl Achievements {
    pub fn from_env() -> Self {
        let (tx, rx) = channel();
        let token = std::env::var("JACE_PLAY_TOKEN").ok().filter(|t| t.starts_with("jgp_"));
        let api = std::env::var("JACE_PLAY_API").ok().filter(|a| a.starts_with("https://")).unwrap_or_else(|| "https://game.jace.company/api/play".into());
        Self { token, api, sent: HashSet::new(), tx, rx, toasts: vec![] }
    }
    /// For tests: never sends anything.
    pub fn offline() -> Self {
        let mut a = Self::from_env();
        a.token = None;
        a
    }
    /// Unlocks one (once per run; the server ignores repeats anyway).
    pub fn unlock(&mut self, id: &str) {
        if !self.sent.insert(id.to_string()) {
            return;
        }
        let Some(token) = self.token.clone() else { return };
        let (url, id, tx) = (format!("{}/unlock", self.api), id.to_string(), self.tx.clone());
        std::thread::spawn(move || {
            let res = ureq::post(&url)
                .timeout(std::time::Duration::from_secs(15))
                .set("Authorization", &format!("Bearer {token}"))
                .send_json(serde_json::json!({ "achievement": id }));
            if let Ok(r) = res {
                if let Ok(v) = r.into_json::<serde_json::Value>() {
                    if v.get("new").and_then(|n| n.as_bool()) == Some(true) {
                        let name = v.get("name").and_then(|n| n.as_str()).unwrap_or(&id).to_string();
                        let _ = tx.send(name);
                    }
                }
            }
        });
    }
    /// Was this one unlocked this run? (for tests)
    pub fn has(&self, id: &str) -> bool {
        self.sent.contains(id)
    }
    fn tick(&mut self, dt: f32) {
        while let Ok(name) = self.rx.try_recv() {
            self.toasts.push((name, 4.0));
        }
        for t in &mut self.toasts {
            t.1 -= dt;
        }
        self.toasts.retain(|t| t.1 > 0.0);
    }
    fn draw(&self) {
        for (i, (name, _)) in self.toasts.iter().enumerate() {
            let text = format!("Achievement unlocked: {name}");
            let size = 26.0;
            let w = measure_text(&text, None, size as u16, 1.0).width + 40.0;
            let (x, y) = ((screen_width() - w) / 2.0, screen_height() - 80.0 - i as f32 * 60.0);
            draw_rectangle(x, y, w, 46.0, Color::from_rgba(20, 35, 28, 235));
            draw_rectangle_lines(x, y, w, 46.0, 2.0, Color::from_rgba(31, 157, 90, 255));
            draw_text(&text, x + 20.0, y + 31.0, size, WHITE);
        }
    }
}

/// Window settings for a game (full screen, with a normal window size to come back to).
pub fn window(title: &str, w: i32, h: i32) -> Conf {
    Conf { window_title: title.to_string(), window_width: w, window_height: h, fullscreen: std::env::var_os("JACE_SHOT").is_none(), high_dpi: true, ..Default::default() }
}

/// Runs a game: scaled to fit the screen (with bars if the shape differs), 60 updates a second.
pub async fn run<G: Game>(mut game: G) {
    rand::srand(macroquad::miniquad::date::now() as u64);
    let rt = render_target(G::W as u32 * 2, G::H as u32 * 2);
    rt.texture.set_filter(FilterMode::Linear);
    let mut cam = Camera2D::from_display_rect(Rect::new(0.0, 0.0, G::W, G::H));
    cam.render_target = Some(rt.clone());
    let mut ach = Achievements::from_env();
    let mut full = true;
    let mut acc = 0.0f32;
    let step = 1.0 / 60.0;
    let mut pending = Input::default();
    let mut shots = 0u32;
    loop {
        if is_key_pressed(KeyCode::F) || is_key_pressed(KeyCode::F11) {
            full = !full;
            set_fullscreen(full);
        }
        let scale = (screen_width() / G::W).min(screen_height() / G::H);
        let (ox, oy) = ((screen_width() - G::W * scale) / 2.0, (screen_height() - G::H * scale) / 2.0);
        let (mx, my) = mouse_position();
        let touch = touches().first().map(|t| t.position);
        let p = touch.unwrap_or(vec2(mx, my));
        // Presses are kept until the next update uses them (frames can be faster than updates).
        let k = |a: KeyCode, b: KeyCode| is_key_down(a) || is_key_down(b);
        let kp = |a: KeyCode, b: KeyCode| is_key_pressed(a) || is_key_pressed(b);
        pending.left = k(KeyCode::Left, KeyCode::A);
        pending.right = k(KeyCode::Right, KeyCode::D);
        pending.up = k(KeyCode::Up, KeyCode::W);
        pending.down = k(KeyCode::Down, KeyCode::S);
        pending.left_pressed |= kp(KeyCode::Left, KeyCode::A);
        pending.right_pressed |= kp(KeyCode::Right, KeyCode::D);
        pending.up_pressed |= kp(KeyCode::Up, KeyCode::W);
        pending.down_pressed |= kp(KeyCode::Down, KeyCode::S);
        pending.action |= kp(KeyCode::Space, KeyCode::Enter);
        pending.back |= is_key_pressed(KeyCode::Escape);
        pending.pointer = vec2((p.x - ox) / scale, (p.y - oy) / scale);
        pending.pointer_down = is_mouse_button_down(MouseButton::Left) || touch.is_some();
        pending.clicked |= is_mouse_button_pressed(MouseButton::Left) || touches().iter().any(|t| t.phase == TouchPhase::Started);
        pending.released |= is_mouse_button_released(MouseButton::Left) || touches().iter().any(|t| t.phase == TouchPhase::Ended);

        acc += get_frame_time().min(0.1);
        while acc >= step {
            game.update(&pending, &mut ach);
            pending = Input { pointer: pending.pointer, pointer_down: pending.pointer_down, left: pending.left, right: pending.right, up: pending.up, down: pending.down, ..Default::default() };
            acc -= step;
        }
        ach.tick(get_frame_time());

        set_camera(&cam);
        clear_background(BLACK);
        game.draw();
        set_default_camera();
        clear_background(BLACK);
        draw_texture_ex(&rt.texture, ox, oy, WHITE, DrawTextureParams { dest_size: Some(vec2(G::W * scale, G::H * scale)), flip_y: true, ..Default::default() });
        ach.draw();
        draw_text("F: full screen", 12.0, screen_height() - 12.0, 18.0, Color::from_rgba(255, 255, 255, 90));
        // For checking how a game looks: JACE_SHOT=<file.png> saves the 30th frame and quits.
        shots += 1;
        if shots == 30 {
            if let Some(p) = std::env::var_os("JACE_SHOT") {
                get_screen_data().export_png(&p.to_string_lossy());
                std::process::exit(0);
            }
        }
        next_frame().await;
    }
}

/// Big centered text.
pub fn center(text: &str, x: f32, y: f32, size: f32, color: Color) {
    let m = measure_text(text, None, size as u16, 1.0);
    draw_text(text, x - m.width / 2.0, y, size, color);
}

/// A small saved number (best score and so on), kept next to the game.
pub fn load_num(name: &str) -> u64 {
    if std::env::var_os("JACE_NO_SAVE").is_some() {
        return 0;
    }
    std::fs::read_to_string(save_path(name)).ok().and_then(|s| s.trim().parse().ok()).unwrap_or(0)
}
pub fn save_num(name: &str, v: u64) {
    if std::env::var_os("JACE_NO_SAVE").is_some() {
        return;
    }
    let p = save_path(name);
    if let Some(d) = p.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    let _ = std::fs::write(p, v.to_string());
}
fn save_path(name: &str) -> std::path::PathBuf {
    let base = std::env::var_os("APPDATA").or_else(|| std::env::var_os("XDG_DATA_HOME")).map(std::path::PathBuf::from).or_else(|| std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".local/share")));
    base.unwrap_or_else(std::env::temp_dir).join("jace-arcade").join(name)
}
