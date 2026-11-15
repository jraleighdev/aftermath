# Feature-flag config — design (short)

Date: 2026-11-14 · Status: awaiting approval

## Intent

While testing (manually or headless) it should be possible to turn individual
game features on and off without touching code — e.g. test shooting with no
rats spawning, or watch rat behavior with the gun disabled.

## Approach (picked: config file at startup)

A config file read once at startup; edit + `cargo run` to change. No in-game
toggling UI (not asked for; can be added later on top of the same struct).

- **File**: `assets/config.ron` (RON — Bevy's native serialization format,
  already a transitive dependency via Bevy).
- **Struct**: `Config { spawn_enemies: bool, shooting: bool }` in a new
  `src/config.rs` following the module conventions (component/resource +
  tests at the bottom).
- **Loading**: a `Startup` system reads the file with `std::fs`, parses with
  serde, inserts `Config` as a resource. A missing or unparsable file falls
  back to all-features-on defaults (the game must never fail to boot over a
  config typo).
- **Gating**: systems are skipped with Bevy `run_if` conditions reading
  `Res<Config>` — `enemies::spawn_enemies` gated on `spawn_enemies`,
  `shoot::shoot` gated on `shooting`. Other systems (movement, chase, bullets
  already in flight) keep running.
- **Tests**: headless tests build a `World` and insert a `Config` they
  construct directly — no file involved. New tests cover: gated-off system
  does nothing, gated-on behaves as before, parsing a valid RON string, and
  the fallback default.

## Goals / non-goals

- Goals: two toggles that make slice-testing practical; config pattern that
  later flags (e.g. per-enemy types, tuning values) can extend without
  redesign.
- Non-goals: no live hotkeys/menu, no per-enemy-type config yet, no tuning
  values (speeds stay as consts) unless a slice asks for them.

## Left to the builder

Exact RON key names, whether the file ships with a commented example or is
simply absent (defaults apply) — absent, keeping the repo lean.
