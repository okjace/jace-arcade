#![cfg_attr(not(test), windows_subsystem = "windows")]
//! Maze Dash: reach the glowing door. Every maze is new, and they keep growing. Gems are a bonus.

use jace_play::{center, load_num, run, save_num, window, Achievements, Game, Input};
use macroquad::prelude::*;
use macroquad::rand::gen_range;
use std::collections::HashSet;

const W: f32 = 520.0;
const H: f32 = 600.0;
const TOP: f32 = 80.0;

#[derive(Clone, Copy)]
struct Cell {
    right: bool,
    bottom: bool,
}
#[derive(PartialEq)]
enum State {
    Title,
    Play,
    Over,
}

pub struct Maze {
    state: State,
    level: u64,
    n: usize,
    walls: Vec<Vec<Cell>>,
    x: usize,
    y: usize,
    trail: HashSet<(usize, usize)>,
    gems: Vec<(usize, usize, bool)>,
    frames: u64,
    best: u64,
    glow: f32,
}

/// A perfect maze (one path between any two cells), carved with a random walk.
fn make_maze(n: usize) -> Vec<Vec<Cell>> {
    let mut w = vec![vec![Cell { right: true, bottom: true }; n]; n];
    let mut seen = vec![vec![false; n]; n];
    let mut stack = vec![(0usize, 0usize)];
    seen[0][0] = true;
    while let Some(&(x, y)) = stack.last() {
        let mut next = vec![];
        if x + 1 < n && !seen[y][x + 1] {
            next.push((x + 1, y));
        }
        if x > 0 && !seen[y][x - 1] {
            next.push((x - 1, y));
        }
        if y + 1 < n && !seen[y + 1][x] {
            next.push((x, y + 1));
        }
        if y > 0 && !seen[y - 1][x] {
            next.push((x, y - 1));
        }
        if next.is_empty() {
            stack.pop();
            continue;
        }
        let (nx, ny) = next[gen_range(0, next.len())];
        if nx > x {
            w[y][x].right = false;
        } else if nx < x {
            w[ny][nx].right = false;
        } else if ny > y {
            w[y][x].bottom = false;
        } else {
            w[ny][nx].bottom = false;
        }
        seen[ny][nx] = true;
        stack.push((nx, ny));
    }
    w
}

impl Maze {
    fn new() -> Self {
        Self { state: State::Title, level: 1, n: 5, walls: vec![], x: 0, y: 0, trail: HashSet::new(), gems: vec![], frames: 0, best: load_num("maze-best"), glow: 0.0 }
    }
    fn new_level(&mut self) {
        self.n = (5 + self.level as usize * 2).min(24);
        self.walls = make_maze(self.n);
        self.x = 0;
        self.y = 0;
        self.trail = HashSet::from([(0, 0)]);
        self.frames = 0;
        self.gems.clear();
        let count = (1 + self.level as usize / 2).min(6);
        while self.gems.len() < count {
            let (gx, gy) = (gen_range(0, self.n), gen_range(0, self.n));
            if (gx, gy) != (0, 0) && (gx, gy) != (self.n - 1, self.n - 1) && !self.gems.iter().any(|g| (g.0, g.1) == (gx, gy)) {
                self.gems.push((gx, gy, false));
            }
        }
    }
    fn start(&mut self) {
        self.level = 1;
        self.state = State::Play;
        self.new_level();
    }
    fn can_move(&self, dx: i32, dy: i32) -> bool {
        let (x, y, n) = (self.x, self.y, self.n);
        match (dx, dy) {
            (1, 0) => x + 1 < n && !self.walls[y][x].right,
            (-1, 0) => x > 0 && !self.walls[y][x - 1].right,
            (0, 1) => y + 1 < n && !self.walls[y][x].bottom,
            (0, -1) => y > 0 && !self.walls[y - 1][x].bottom,
            _ => false,
        }
    }
    fn step(&mut self, dx: i32, dy: i32, ach: &mut Achievements) {
        if !self.can_move(dx, dy) {
            return;
        }
        self.x = (self.x as i32 + dx) as usize;
        self.y = (self.y as i32 + dy) as usize;
        self.trail.insert((self.x, self.y));
        for g in &mut self.gems {
            if (g.0, g.1) == (self.x, self.y) {
                g.2 = true;
            }
        }
        if (self.x, self.y) == (self.n - 1, self.n - 1) {
            self.finish(ach);
        }
    }
    fn finish(&mut self, ach: &mut Achievements) {
        ach.unlock("first_escape");
        if self.gems.iter().all(|g| g.2) {
            ach.unlock("all_gems");
        }
        if self.frames < 8 * 60 && self.level >= 3 {
            ach.unlock("speedy");
        }
        for (l, id) in [(5, "level_5"), (10, "level_10"), (15, "level_15")] {
            if self.level >= l {
                ach.unlock(id);
            }
        }
        if self.level > self.best {
            self.best = self.level;
            save_num("maze-best", self.best);
        }
        self.level += 1;
        self.new_level();
    }
}

impl Game for Maze {
    const W: f32 = W;
    const H: f32 = H;

    fn update(&mut self, i: &Input, ach: &mut Achievements) {
        self.glow += 1.0 / 60.0;
        if self.state != State::Play {
            if i.action || i.clicked {
                self.start();
            }
            return;
        }
        if i.back {
            self.state = State::Over;
            return;
        }
        self.frames += 1;
        if i.right_pressed {
            self.step(1, 0, ach);
        } else if i.left_pressed {
            self.step(-1, 0, ach);
        } else if i.down_pressed {
            self.step(0, 1, ach);
        } else if i.up_pressed {
            self.step(0, -1, ach);
        } else if i.clicked {
            // Click or tap next to you to move that way.
            let size = (W - 40.0).min(H - TOP - 20.0);
            let cell = size / self.n as f32;
            let (ox, oy) = ((W - size) / 2.0, TOP);
            let me = vec2(ox + (self.x as f32 + 0.5) * cell, oy + (self.y as f32 + 0.5) * cell);
            let d = i.pointer - me;
            if d.x.abs() > cell * 0.4 || d.y.abs() > cell * 0.4 {
                if d.x.abs() > d.y.abs() {
                    self.step(d.x.signum() as i32, 0, ach);
                } else {
                    self.step(0, d.y.signum() as i32, ach);
                }
            }
        }
    }

    fn draw(&self) {
        clear_background(Color::from_rgba(22, 18, 43, 255));
        let yellow = Color::from_rgba(255, 210, 63, 255);
        match self.state {
            State::Title => {
                center("Maze Dash", W / 2.0, 220.0, 64.0, WHITE);
                for (k, l) in ["Reach the glowing door. Every maze is new.", "Arrow keys or WASD, or click next to you", "Grab the gems for a bonus achievement."].iter().enumerate() {
                    center(l, W / 2.0, 268.0 + k as f32 * 30.0, 22.0, WHITE);
                }
                center("Press Space or click to start", W / 2.0, 400.0, 28.0, yellow);
                center(&format!("Best: level {}", self.best), W / 2.0, 440.0, 22.0, LIGHTGRAY);
                return;
            }
            State::Over => {
                center(&format!("You reached level {}", self.level), W / 2.0, 250.0, 46.0, WHITE);
                center(&format!("Best: level {}", self.best), W / 2.0, 290.0, 24.0, WHITE);
                center("Space or click to play again", W / 2.0, 350.0, 28.0, yellow);
                return;
            }
            State::Play => {}
        }
        draw_text(&format!("Level {}", self.level), 16.0, 34.0, 28.0, WHITE);
        let got = self.gems.iter().filter(|g| g.2).count();
        draw_text(&format!("{:.1} s   gems {}/{}", self.frames as f32 / 60.0, got, self.gems.len()), 16.0, 60.0, 22.0, LIGHTGRAY);
        let m = measure_text("Esc to stop", None, 22, 1.0);
        draw_text("Esc to stop", W - 16.0 - m.width, 34.0, 22.0, LIGHTGRAY);
        let size = (W - 40.0).min(H - TOP - 20.0);
        let n = self.n as f32;
        let cell = size / n;
        let (ox, oy) = ((W - size) / 2.0, TOP);
        for &(x, y) in &self.trail {
            draw_rectangle(ox + x as f32 * cell + 1.0, oy + y as f32 * cell + 1.0, cell - 2.0, cell - 2.0, Color::from_rgba(143, 123, 255, 46));
        }
        let glow = 0.6 + (self.glow * 5.0).sin() * 0.4;
        draw_rectangle(ox + (n - 1.0) * cell + cell * 0.2, oy + (n - 1.0) * cell + cell * 0.15, cell * 0.6, cell * 0.7, Color::new(1.0, 0.82, 0.25, glow));
        for g in self.gems.iter().filter(|g| !g.2) {
            draw_poly(ox + (g.0 as f32 + 0.5) * cell, oy + (g.1 as f32 + 0.5) * cell, 4, cell * 0.22, 0.0, Color::from_rgba(95, 227, 214, 255));
        }
        let wall = Color::from_rgba(143, 123, 255, 255);
        let t = (cell / 9.0).max(2.0);
        draw_rectangle_lines(ox, oy, size, size, t * 2.0, wall);
        for y in 0..self.n {
            for x in 0..self.n {
                let c = self.walls[y][x];
                let (fx, fy) = (ox + x as f32 * cell, oy + y as f32 * cell);
                if c.right && x + 1 < self.n {
                    draw_line(fx + cell, fy, fx + cell, fy + cell, t, wall);
                }
                if c.bottom && y + 1 < self.n {
                    draw_line(fx, fy + cell, fx + cell, fy + cell, t, wall);
                }
            }
        }
        draw_circle(ox + (self.x as f32 + 0.5) * cell, oy + (self.y as f32 + 0.5) * cell, cell * 0.3, Color::from_rgba(255, 107, 139, 255));
    }
}

fn conf() -> Conf {
    window("Maze Dash", 650, 750)
}

#[macroquad::main(conf)]
async fn main() {
    run(Maze::new()).await;
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Follows the right-hand wall (solves any perfect maze).
    #[test]
    fn solves_levels_and_unlocks() {
        std::env::set_var("JACE_NO_SAVE", "1");
        let mut g = Maze::new();
        let mut a = Achievements::offline();
        g.update(&Input { action: true, ..Default::default() }, &mut a);
        let dirs = [(1, 0), (0, 1), (-1, 0), (0, -1)];
        let mut facing = 0usize;
        for _ in 0..200_000 {
            if g.level > 6 {
                break;
            }
            for turn in [1usize, 0, 3, 2] {
                let d = (facing + turn) % 4;
                if g.can_move(dirs[d].0, dirs[d].1) {
                    facing = d;
                    let before = g.level;
                    g.step(dirs[d].0, dirs[d].1, &mut a);
                    if g.level != before {
                        facing = 0;
                    }
                    break;
                }
            }
        }
        assert!(g.level > 6, "stuck at level {}", g.level);
        assert!(a.has("first_escape") && a.has("level_5"));
    }
}
