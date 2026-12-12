#![cfg_attr(not(test), windows_subsystem = "windows")]
//! Sky Hopper: bounce from cloud to cloud, grab stars, don't fall.

use jace_play::{center, load_num, run, save_num, window, Achievements, Game, Input};
use macroquad::prelude::*;
use macroquad::rand::gen_range;

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Plain,
    Moving,
    Puff,
    Spring,
}
struct Cloud {
    x: f32,
    y: f32,
    w: f32,
    kind: Kind,
    dx: f32,
    gone: bool,
}
struct Star {
    x: f32,
    y: f32,
    got: bool,
    spin: f32,
}
#[derive(PartialEq)]
enum State {
    Title,
    Play,
    Over,
}

pub struct Hopper {
    state: State,
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    face: f32,
    clouds: Vec<Cloud>,
    stars: Vec<Star>,
    cam: f32,
    height: u64,
    run_stars: u64,
    total_stars: u64,
    best: u64,
    frames: u64,
}

const W: f32 = 360.0;
const H: f32 = 560.0;

impl Hopper {
    fn new() -> Self {
        Self { state: State::Title, x: W / 2.0, y: H - 80.0, vx: 0.0, vy: 0.0, face: 1.0, clouds: vec![], stars: vec![], cam: 0.0, height: 0, run_stars: 0, total_stars: load_num("sky-stars"), best: load_num("sky-best"), frames: 0 }
    }
    fn start(&mut self, ach: &mut Achievements) {
        self.x = W / 2.0;
        self.y = H - 80.0;
        self.vx = 0.0;
        self.vy = -11.0;
        self.cam = 0.0;
        self.height = 0;
        self.run_stars = 0;
        self.frames = 0;
        self.stars.clear();
        self.clouds = vec![Cloud { x: W / 2.0 - 40.0, y: H - 40.0, w: 80.0, kind: Kind::Plain, dx: 0.0, gone: false }];
        let mut y = H - 120.0;
        while y > -H {
            self.add_cloud(y);
            y -= 70.0;
        }
        self.state = State::Play;
        ach.unlock("first_flight");
    }
    fn add_cloud(&mut self, y: f32) {
        let level = (-y / 2000.0).max(0.0);
        let r = gen_range(0.0, 1.0);
        let kind = if r < 0.12 + level * 0.05 {
            Kind::Moving
        } else if r < 0.2 + level * 0.06 {
            Kind::Puff
        } else if r < 0.25 {
            Kind::Spring
        } else {
            Kind::Plain
        };
        let w = (80.0 - level * 6.0).max(48.0);
        let dx = if kind == Kind::Moving { if gen_range(0, 2) == 0 { -1.2 } else { 1.2 } } else { 0.0 };
        self.clouds.push(Cloud { x: gen_range(0.0, W - w), y, w, kind, dx, gone: false });
        if gen_range(0.0, 1.0) < 0.35 {
            self.stars.push(Star { x: gen_range(20.0, W - 20.0), y: y - 30.0 - gen_range(0.0, 20.0), got: false, spin: gen_range(0.0, 6.0) });
        }
    }
}

impl Game for Hopper {
    const W: f32 = W;
    const H: f32 = H;

    fn update(&mut self, i: &Input, ach: &mut Achievements) {
        if self.state != State::Play {
            if i.action || i.clicked {
                self.start(ach);
            }
            return;
        }
        self.frames += 1;
        let mut dir = (i.right as i32 - i.left as i32) as f32;
        if i.pointer_down && !i.left && !i.right {
            dir = if i.pointer.x < W / 2.0 { -1.0 } else { 1.0 };
        }
        self.vx = (self.vx + dir * 0.7) * 0.88;
        if dir != 0.0 {
            self.face = dir;
        }
        self.x += self.vx;
        if self.x < -12.0 {
            self.x = W + 12.0;
        }
        if self.x > W + 12.0 {
            self.x = -12.0;
        }
        self.vy += 0.42;
        self.y += self.vy;
        for c in &mut self.clouds {
            if c.kind == Kind::Moving {
                c.x += c.dx;
                if c.x < 0.0 || c.x + c.w > W {
                    c.dx = -c.dx;
                }
            }
            if !c.gone && self.vy > 0.0 && self.x > c.x - 8.0 && self.x < c.x + c.w + 8.0 && self.y + 14.0 > c.y && self.y + 14.0 < c.y + 16.0 {
                self.vy = if c.kind == Kind::Spring { -18.0 } else { -11.0 };
                if c.kind == Kind::Spring {
                    ach.unlock("super_bounce");
                }
                if c.kind == Kind::Puff {
                    c.gone = true;
                }
            }
        }
        if self.y < self.cam + H * 0.4 {
            self.cam = self.y - H * 0.4;
        }
        self.height = self.height.max(((H - 80.0 - self.y) / 10.0).max(0.0) as u64);
        for (m, id) in [(100, "height_100"), (500, "height_500"), (1500, "height_1500")] {
            if self.height >= m {
                ach.unlock(id);
            }
        }
        let top = self.clouds.iter().map(|c| c.y).fold(f32::MAX, f32::min);
        if top > self.cam - 80.0 {
            let gap = 60.0 + gen_range(0.0, 30.0) + (self.height as f32 / 40.0).min(40.0);
            self.add_cloud(top - gap);
        }
        let bottom = self.cam + H + 40.0;
        self.clouds.retain(|c| c.y < bottom);
        for s in &mut self.stars {
            if !s.got && (s.x - self.x).hypot(s.y - self.y) < 22.0 {
                s.got = true;
                self.run_stars += 1;
                self.total_stars += 1;
                save_num("sky-stars", self.total_stars);
                if self.run_stars >= 10 {
                    ach.unlock("stars_10");
                }
                if self.total_stars >= 100 {
                    ach.unlock("stars_100");
                }
            }
            s.spin += 0.05;
        }
        self.stars.retain(|s| s.y < bottom);
        if self.y > self.cam + H + 30.0 {
            self.state = State::Over;
            if self.height > self.best {
                self.best = self.height;
                save_num("sky-best", self.best);
            }
            if self.frames >= 120 * 60 {
                ach.unlock("marathon");
            }
        }
    }

    fn draw(&self) {
        let depth = (self.height as f32 / 1500.0).min(1.0);
        let top = Color::new((20.0 - depth * 15.0) / 255.0, (60.0 - depth * 45.0) / 255.0, (120.0 - depth * 60.0) / 255.0, 1.0);
        let low = Color::new((90.0 - depth * 60.0) / 255.0, (160.0 - depth * 100.0) / 255.0, (220.0 - depth * 100.0) / 255.0, 1.0);
        for b in 0..28 {
            let t = b as f32 / 27.0;
            let c = Color::new(top.r + (low.r - top.r) * t, top.g + (low.g - top.g) * t, top.b + (low.b - top.b) * t, 1.0);
            draw_rectangle(0.0, b as f32 * H / 28.0, W, H / 28.0 + 1.0, c);
        }
        if self.state != State::Title {
            let cy = |y: f32| y - self.cam;
            for c in self.clouds.iter().filter(|c| !c.gone) {
                let col = match c.kind {
                    Kind::Puff => Color::new(1.0, 1.0, 1.0, 0.55),
                    Kind::Spring => Color::from_rgba(255, 226, 122, 255),
                    Kind::Moving => Color::from_rgba(207, 232, 255, 255),
                    Kind::Plain => WHITE,
                };
                let y = cy(c.y);
                draw_ellipse(c.x + c.w / 2.0, y + 6.0, c.w / 2.0, 9.0, 0.0, col);
                draw_ellipse(c.x + c.w * 0.3, y, c.w * 0.22, 10.0, 0.0, col);
                draw_ellipse(c.x + c.w * 0.65, y - 2.0, c.w * 0.25, 12.0, 0.0, col);
            }
            for s in self.stars.iter().filter(|s| !s.got) {
                draw_poly(s.x, cy(s.y) + s.spin.sin() * 3.0, 5, 9.0, s.spin * 20.0, Color::from_rgba(255, 210, 63, 255));
            }
            let (x, y) = (self.x, cy(self.y));
            draw_circle(x, y, 14.0, Color::from_rgba(255, 122, 89, 255));
            draw_circle(x + self.face * 5.0, y - 4.0, 5.0, WHITE);
            draw_circle(x + self.face * 6.5, y - 4.0, 2.4, Color::from_rgba(34, 34, 34, 255));
            draw_triangle(vec2(x + self.face * 13.0, y), vec2(x + self.face * 20.0, y + 3.0), vec2(x + self.face * 12.0, y + 6.0), Color::from_rgba(255, 201, 60, 255));
        }
        match self.state {
            State::Play => {
                draw_text(&format!("{} m", self.height), 12.0, 28.0, 24.0, WHITE);
                draw_text(&format!("* {}", self.run_stars), W - 70.0, 28.0, 24.0, Color::from_rgba(255, 210, 63, 255));
            }
            State::Title => {
                center("Sky Hopper", W / 2.0, 200.0, 54.0, WHITE);
                center("Bounce up the clouds. Grab the stars.", W / 2.0, 240.0, 20.0, WHITE);
                center("Arrows or A/D, or tap left/right", W / 2.0, 266.0, 20.0, WHITE);
                center("Yellow clouds bounce extra high.", W / 2.0, 292.0, 20.0, WHITE);
                center("Press Space or click to start", W / 2.0, 360.0, 26.0, Color::from_rgba(95, 227, 154, 255));
                center(&format!("Best: {} m   Stars: {}", self.best, self.total_stars), W / 2.0, 400.0, 20.0, WHITE);
            }
            State::Over => {
                draw_rectangle(0.0, 0.0, W, H, Color::new(0.0, 0.0, 0.0, 0.45));
                center("You fell!", W / 2.0, 220.0, 46.0, WHITE);
                center(&format!("{} m   * {}", self.height, self.run_stars), W / 2.0, 260.0, 24.0, WHITE);
                center(&format!("Best: {} m", self.best), W / 2.0, 288.0, 24.0, WHITE);
                center("Space or click to hop again", W / 2.0, 350.0, 26.0, Color::from_rgba(95, 227, 154, 255));
            }
        }
    }
}

fn conf() -> Conf {
    window("Sky Hopper", 540, 840)
}

#[macroquad::main(conf)]
async fn main() {
    run(Hopper::new()).await;
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn plays_and_unlocks() {
        std::env::set_var("JACE_NO_SAVE", "1");
        let mut g = Hopper::new();
        let mut a = Achievements::offline();
        g.update(&Input { action: true, ..Default::default() }, &mut a);
        assert!(a.has("first_flight"));
        for f in 0..20_000 {
            let i = Input { left: f % 300 < 150, right: f % 300 >= 150, ..Default::default() };
            g.update(&i, &mut a);
            if g.state == State::Over {
                g.update(&Input { action: true, ..Default::default() }, &mut a);
            }
        }
    }
}
