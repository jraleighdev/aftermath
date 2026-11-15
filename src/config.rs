//! Feature-flag config, read once at startup.
//!
//! `assets/config.ron` (optional): `(spawn_enemies: bool, shooting: bool)`.
//! A missing or unparsable file falls back to all-features-on, so a config
//! typo can never keep the game from booting.

use bevy::prelude::*;
use serde::Deserialize;

/// Where the config file is read from; absent means defaults.
pub const CONFIG_PATH: &str = "assets/config.ron";

/// Feature flags. Both default to on.
#[derive(Resource, Deserialize, Debug, PartialEq)]
pub struct Config {
    pub spawn_enemies: bool,
    pub shooting: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            spawn_enemies: true,
            shooting: true,
        }
    }
}

/// Parses a config, falling back to the default on any parse error —
/// including partial files, which must never half-apply.
pub fn parse(text: &str) -> Config {
    ron::from_str(text).unwrap_or_default()
}

/// Reads `path`; unreadable means the default, not a crash.
pub fn load(path: &str) -> Config {
    match std::fs::read_to_string(path) {
        Ok(text) => parse(&text),
        Err(_) => Config::default(),
    }
}

/// Gate for `enemies::spawn_enemies`.
pub fn when_spawn_enemies(config: Res<Config>) -> bool {
    config.spawn_enemies
}

/// Gate for `shoot::shoot`.
pub fn when_shooting(config: Res<Config>) -> bool {
    config.shooting
}

/// Startup: load the config file once into a resource.
pub fn startup(mut commands: Commands) {
    commands.insert_resource(load(CONFIG_PATH));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::enemies::{self, Enemy};
    use crate::player::Player;
    use std::time::Duration;

    #[test]
    fn parse_reads_both_flags() {
        let c = parse("(spawn_enemies: false, shooting: true)");
        assert!(!c.spawn_enemies && c.shooting);
    }

    #[test]
    fn unparsable_text_falls_back_to_default() {
        assert_eq!(parse("not ron at all"), Config::default());
    }

    #[test]
    fn partial_config_falls_back_to_default() {
        // One field alone must not half-apply; serde errors -> default.
        assert_eq!(parse("(spawn_enemies: false)"), Config::default());
    }

    #[test]
    fn missing_file_loads_the_default() {
        assert_eq!(load("assets/does-not-exist.ron"), Config::default());
    }

    /// World with a 3s-old clock (past `SPAWN_INTERVAL`), one player, and
    /// the given spawn flag.
    fn gate_world(spawn_enemies: bool) -> World {
        let mut world = World::default();
        let mut time = Time::<()>::default();
        time.advance_by(std::time::Duration::from_secs(3));
        world.insert_resource(time);
        world.spawn((Player, Transform::default()));
        world.insert_resource(Config { spawn_enemies, ..Default::default() });
        world
    }

    #[test]
    fn spawn_gate_off_spawns_nothing() {
        let mut world = gate_world(false);
        let mut schedule = Schedule::default();
        schedule.add_systems(enemies::spawn_enemies.run_if(when_spawn_enemies));
        schedule.run(&mut world);
        assert_eq!(world.query::<&Enemy>().iter(&world).count(), 0);
    }

    #[test]
    fn spawn_gate_on_spawns_one() {
        let mut world = gate_world(true);
        let mut schedule = Schedule::default();
        schedule.add_systems(enemies::spawn_enemies.run_if(when_spawn_enemies));
        schedule.run(&mut world);
        assert_eq!(world.query::<&Enemy>().iter(&world).count(), 1);
    }
}
