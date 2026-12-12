#![cfg_attr(not(test), windows_subsystem = "windows")]
//! Bubble Garden: flowers blow bubbles. Pop them before they float away; same colors in a row make combos.

use jace_play::{center, load_num, run, save_num, window, Achievements, Game, Input};
use macroquad::prelude::*;
use macroquad::rand::gen_range;

const W: f32 = 480.0;
const H: f32 = 640.0;
const COLORS: [(u8, u8, u8); 5] = [(255, 107, 139), (95, 201, 255), (255, 210, 63), (143, 123, 255), (95, 227, 154)];
fn col(i: usize, a: u8) -> Color {
    let (r, g, b) = COLORS[i];
    Color::from_rgba(r, g, b, a)
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Plain,
    Gold,
    Snow,
    Thorn,
}
struct Bubble {
    x: f32,
    y: f32,
    r: f32,
    vy: f32,
    wob: f32,
    kind: Kind,
    c: usize,
}
struct Bit {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    life: f32,
    c: Color,
}
#[derive(PartialEq)]
enum State {
    Title,
    Play,
    Over,
}

pub struct Garden {
    state: State,
    bubbles: Vec<Bubble>,
    bits: Vec<Bit>,
    score: u64,
    lives: i32,
    streak: u64,
    last: Option<usize>,
    combo: u64,
    frame: u64,
    popped: u64,
    slow: u32,
    best: u64,
}

impl Garden {
    fn new() -> Self {
        Self { state: State::Title, bubbles: vec![], bits: vec![], score: 0, lives: 5, streak: 0, last: None, combo: 1, frame: 0, popped: 0, slow: 0, best: load_num("bubble-best") }
    }
    fn start(&mut self) {
        let best = self.best;
        *self = Self::new();
        self.best = best;
        self.state = State::Play;
    }
    fn spawn(&mut self) {
        let level = (self.score as f32 / 400.0).min(10.0);
        let r = gen_range(0.0, 1.0);
        let kind = if r < 0.02 {
            Kind::Gold
        } else if r < 0.05 {
            Kind::Snow
        } else if r < 0.1 + level * 0.01 {
            Kind::Thorn
        } else {
            Kind::Plain
        };
        let size = if kind == Kind::Plain { gen_range(20.0, 38.0) } else { 26.0 };
        self.bubbles.push(Bubble { x: gen_range(40.0, W - 40.0), y: H - 70.0, r: size, vy: -(gen_range(0.8, 1.6) + level * 0.18), wob: gen_range(0.0, 6.0), kind, c: gen_range(0, COLORS.len()) });
    }
    fn burst(&mut self, x: f32, y: f32, c: Color) {
        for _ in 0..10 {
            let a = gen_range(0.0, std::f32::consts::TAU);
            self.bits.push(Bit { x, y, vx: a.cos() * 3.0, vy: a.sin() * 3.0, life: 24.0, c });
        }
    }
    fn end(&mut self) {
        self.state = State::Over;
        if self.score > self.best {
            self.best = self.score;
            save_num("bubble-best", self.best);
        }
    }
    fn miss(&mut self) {
        self.streak = 0;
        self.combo = 1;
    }
    fn pop_at(&mut self, p: Vec2, ach: &mut Achievements) {
        let Some(i) = self.bubbles.iter().rposition(|b| (b.x - p.x).hypot(b.y - p.y) <= b.r + 6.0) else { return self.miss() };
        let b = self.bubbles.remove(i);
        let c = match b.kind {
            Kind::Gold => Color::from_rgba(255, 210, 63, 255),
            Kind::Thorn => Color::from_rgba(122, 74, 42, 255),
            Kind::Snow => WHITE,
            Kind::Plain => col(b.c, 255),
        };
        self.burst(b.x, b.y, c);
        match b.kind {
            Kind::Thorn => {
                self.lives -= 1;
                self.miss();
                if self.lives <= 0 {
                    self.end();
                }
                return;
            }
            Kind::Gold => {
                self.score += 250;
                ach.unlock("golden");
            }
            Kind::Snow => {
                self.slow = 300;
                ach.unlock("snowflake");
            }
            Kind::Plain => {
                self.combo = if self.last == Some(b.c) { (self.combo + 1).min(8) } else { 1 };
                self.last = Some(b.c);
                self.score += 10 * self.combo;
                if self.combo >= 5 {
                    ach.unlock("combo_5");
                }
            }
        }
        self.popped += 1;
        self.streak += 1;
        if self.popped == 1 {
            ach.unlock("first_pop");
        }
        if self.streak >= 30 {
            ach.unlock("streak_30");
        }
        if self.score >= 2000 {
            ach.unlock("score_2000");
        }
        if self.score >= 10000 {
            ach.unlock("score_10000");
        }
    }
}

impl Game for Garden {
    const W: f32 = W;
    const H: f32 = H;

    fn update(&mut self, i: &Input, ach: &mut Achievements) {
        if self.state != State::Play {
            if i.action || i.clicked {
                self.start();
            }
            return;
        }
        if i.clicked {
            self.pop_at(i.pointer, ach);
            if self.state != State::Play {
                return;
            }
        }
        self.frame += 1;
        let every = (45 - (self.score / 300) as i64).max(14) as u64;
        if self.frame % every == 0 {
            self.spawn();
        }
        self.slow = self.slow.saturating_sub(1);
        let speed = if self.slow > 0 { 0.4 } else { 1.0 };
        for b in &mut self.bubbles {
            b.y += b.vy * speed;
            b.wob += 0.05;
            b.x += b.wob.sin() * 0.6;
        }
        let mut lost = 0;
        self.bubbles.retain(|b| {
            let gone = b.y < -b.r;
            if gone && b.kind != Kind::Thorn {
                lost += 1;
            }
            !gone
        });
        for _ in 0..lost {
            self.lives -= 1;
            self.miss();
        }
        if self.lives <= 0 {
            return self.end();
        }
        for b in &mut self.bits {
            b.x += b.vx;
            b.y += b.vy;
            b.vy += 0.1;
            b.life -= 1.0;
        }
        self.bits.retain(|b| b.life > 0.0);
    }

    fn draw(&self) {
        for b in 0..32 {
            let t = b as f32 / 31.0;
            draw_rectangle(0.0, b as f32 * H / 32.0, W, H / 32.0 + 1.0, Color::new((158.0 + 74.0 * t) / 255.0, (230.0 + 25.0 * t) / 255.0, (255.0 - 13.0 * t) / 255.0, 1.0));
        }
        draw_rectangle(0.0, H - 24.0, W, 24.0, Color::from_rgba(111, 207, 139, 255));
        for (n, x) in [60.0, 150.0, 240.0, 330.0, 420.0].into_iter().enumerate() {
            draw_line(x, H, x, H - 50.0, 4.0, Color::from_rgba(46, 125, 79, 255));
            for k in 0..6 {
                let a = k as f32 * std::f32::consts::PI / 3.0;
                draw_circle(x + a.cos() * 11.0, H - 58.0 + a.sin() * 11.0, 8.0, col(n, 255));
            }
            draw_circle(x, H - 58.0, 7.0, Color::from_rgba(255, 210, 63, 255));
        }
        for b in &self.bubbles {
            match b.kind {
                Kind::Thorn => {
                    draw_poly(b.x, b.y, 8, b.r, b.wob * 10.0 + 22.5, Color::from_rgba(90, 52, 28, 255));
                    draw_poly(b.x, b.y, 8, b.r * 0.7, b.wob * 10.0, Color::from_rgba(122, 74, 42, 255));
                }
                _ => {
                    let c = match b.kind {
                        Kind::Gold => (255, 210, 63),
                        Kind::Snow => (255, 255, 255),
                        _ => COLORS[b.c],
                    };
                    draw_circle(b.x, b.y, b.r, Color::from_rgba(c.0, c.1, c.2, 90));
                    draw_circle_lines(b.x, b.y, b.r, 3.0, Color::from_rgba(c.0, c.1, c.2, 255));
                    draw_circle(b.x - b.r * 0.35, b.y - b.r * 0.35, b.r * 0.22, Color::new(1.0, 1.0, 1.0, 0.8));
                    if b.kind == Kind::Gold {
                        draw_poly(b.x, b.y, 5, b.r * 0.45, -90.0, Color::from_rgba(184, 134, 11, 255));
                    }
                    if b.kind == Kind::Snow {
                        for k in 0..3 {
                            let a = k as f32 * std::f32::consts::PI / 3.0;
                            draw_line(b.x - a.cos() * b.r * 0.5, b.y - a.sin() * b.r * 0.5, b.x + a.cos() * b.r * 0.5, b.y + a.sin() * b.r * 0.5, 3.0, Color::from_rgba(95, 201, 255, 255));
                        }
                    }
                }
            }
        }
        for b in &self.bits {
            draw_rectangle(b.x, b.y, 4.0, 4.0, Color::new(b.c.r, b.c.g, b.c.b, b.life / 24.0));
        }
        let ink = Color::from_rgba(17, 34, 51, 255);
        match self.state {
            State::Play => {
                draw_text(&format!("Score {}", self.score), 14.0, 32.0, 28.0, ink);
                if self.combo > 1 {
                    if let Some(c) = self.last {
                        draw_text(&format!("Combo x{}", self.combo), 14.0, 60.0, 26.0, col(c, 255));
                    }
                }
                for k in 0..self.lives.max(0) {
                    draw_circle(W - 24.0 - k as f32 * 26.0, 24.0, 9.0, Color::from_rgba(204, 51, 51, 255));
                }
                if self.slow > 0 {
                    draw_text("Slow time!", W - 130.0, 60.0, 26.0, Color::from_rgba(29, 143, 208, 255));
                }
            }
            State::Title => {
                center("Bubble Garden", W / 2.0, 190.0, 60.0, ink);
                for (k, l) in ["Click bubbles before they float away.", "Same color in a row = combo.", "Gold = bonus.  Snow = slow time.", "Don't pop the thorny ones!"].iter().enumerate() {
                    center(l, W / 2.0, 240.0 + k as f32 * 30.0, 24.0, ink);
                }
                center("Click or press Space to start", W / 2.0, 400.0, 28.0, Color::from_rgba(31, 157, 90, 255));
                center(&format!("Best: {}", self.best), W / 2.0, 440.0, 22.0, ink);
            }
            State::Over => {
                draw_rectangle(0.0, 0.0, W, H, Color::new(1.0, 1.0, 1.0, 0.7));
                center("Garden closed!", W / 2.0, 240.0, 52.0, ink);
                center(&format!("Score {}   Best {}", self.score, self.best), W / 2.0, 282.0, 26.0, ink);
                center("Click to play again", W / 2.0, 340.0, 28.0, Color::from_rgba(31, 157, 90, 255));
            }
        }
    }
}

fn conf() -> Conf {
    window("Bubble Garden", 600, 800)
}

#[macroquad::main(conf)]
async fn main() {
    run(Garden::new()).await;
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn plays_and_unlocks() {
        std::env::set_var("JACE_NO_SAVE", "1");
        let mut g = Garden::new();
        let mut a = Achievements::offline();
        g.update(&Input { action: true, ..Default::default() }, &mut a);
        for f in 0..20_000u32 {
            let target = g.bubbles.iter().find(|b| b.kind != Kind::Thorn).map(|b| vec2(b.x, b.y));
            let i = Input { clicked: f % 6 == 0 && target.is_some(), pointer: target.unwrap_or_default(), ..Default::default() };
            g.update(&i, &mut a);
            if g.state == State::Over {
                g.update(&Input { action: true, ..Default::default() }, &mut a);
            }
        }
        assert!(a.has("first_pop"));
    }
}
