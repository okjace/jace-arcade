# Jace Arcade

Three small, free games by Jace, made with Rust and [macroquad](https://macroquad.rs):

- **Sky Hopper**: bounce up through the clouds and grab every star.
- **Bubble Garden**: pop the bubbles before they float away; same colors in a row make combos.
- **Maze Dash**: race through mazes that grow every level.

Get them in the [Jace Games Launcher](https://github.com/okjace/jace-games-launcher) store. They earn Jace Games
achievements when the launcher starts them (it passes `JACE_PLAY_TOKEN`); see `jace-play/src/lib.rs`.

Controls: F switches full screen. `cargo run -p sky-hopper` (or `bubble-garden`, `maze-dash`) to play from source.
Releases are built for Windows, Mac and Linux by `.github/workflows/release.yml` when a `v*` tag is pushed.
