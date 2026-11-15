# Feature-Flag Config Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Let testing turn enemy spawning and shooting on/off via `assets/config.ron`, read once at startup.

**Architecture:** A `Config` resource parsed from RON at `Startup`, gated into `Update` systems with Bevy `run_if` conditions that live in `config.rs` so they're testable headlessly. Missing or unparsable file falls back to all-features-on.

**Tech Stack:** Rust + Bevy 0.20, `serde` (derive) + `ron` (versions already in `Cargo.lock` via Bevy).

**Spec:** `docs/superpowers/specs/2026-11-14-feature-config-design.md`

## Global Constraints

- Bevy pinned 0.20; `ImagePlugin::default_nearest()` stays; rustc 1.97.1+ (`rustup update stable` if a `rust-version` error appears).
- `src/config.rs` follows the module template: `src/player.rs` — consts at top, resource + functions, `#[cfg(test)] mod tests` at the bottom.
- Headless tests only: build a `World`, insert `Time`/`ButtonInput`/resources, run systems through a `Schedule`. No app, no window.
- No commit/push beyond what each task's commit step names (conservative profile).
- Config file is NOT shipped; absence = all-features-on default.

## Review Focus

- A RON file with unknown/misspelled keys, or a partial file with only one field → game boots with the full all-on default, never a partial config and never a crash. Pinned by `partial_config_falls_back_to_default` (Task 1).
- File missing entirely → all-on default, no panic. Pinned by `missing_file_loads_the_default` (Task 1).
- Valid file → both flags honored exactly as written. Pinned by `parse_reads_both_flags` (Task 1).
- `Update` systems running before/without `Config` in tests must be skipped by the gate, not panic — tests always insert `Config` first; the gate reads `Res<Config>` and Bevy skips conditions whose resources are absent.
- Disabling `shooting` stops new bullets but bullets already in flight keep flying (`move_bullets` stays ungated). Existing `shoot` tests cover in-flight motion; no new test.

---

### Task 1: `src/config.rs` — struct, parse, load, gate conditions

**Files:**
- Create: `src/config.rs`
- Modify: `src/main.rs` (add `mod config;` only)
- Modify: `Cargo.toml` (add serde + ron)

**Interfaces:**
- Produces (Task 2 consumes):
  - `pub struct Config { pub spawn_enemies: bool, pub shooting: bool }` — `Resource`, `Deserialize`, `Default` (both fields `true`)
  - `pub const CONFIG_PATH: &str = "assets/config.ron";`
  - `pub fn parse(text: &str) -> Config` — any parse error → `Config::default()`
  - `pub fn load(path: &str) -> Config` — unreadable file → `Config::default()`, else `parse`
  - `pub fn when_spawn_enemies(config: Res<Config>) -> bool`, `pub fn when_shooting(config: Res<Config>) -> bool` — Bevy condition fns
  - `pub fn startup(mut commands: Commands)` — `Startup` system: `commands.insert_resource(load(CONFIG_PATH))`

- [ ] **Step 1: Add dependencies**

```bash
cargo add serde --features derive && cargo add ron
```

Expected: `Cargo.toml` gains both; `cargo test` still passes (52 tests). If `cargo add ron` picks a version that conflicts with Bevy's, match the version already in `Cargo.lock` instead.

- [ ] **Step 2: Write the failing tests** — `#[cfg(test)] mod tests` in `src/config.rs`:

```rust
#[test] fn parse_reads_both_flags() {
    let c = parse("(spawn_enemies: false, shooting: true)");
    assert!(!c.spawn_enemies && c.shooting);
}
#[test] fn unparsable_text_falls_back_to_default() {
    assert_eq!(parse("not ron at all"), Config::default());
}
#[test] fn partial_config_falls_back_to_default() {
    // One field alone must not half-apply; serde errors -> default.
    assert_eq!(parse("(spawn_enemies: false)"), Config::default());
}
#[test] fn missing_file_loads_the_default() {
    assert_eq!(load("assets/does-not-exist.ron"), Config::default());
}
```

`Config` needs `PartialEq` for these asserts.

- [ ] **Step 3: Run tests to verify they fail**

Run: `cargo test config`
Expected: FAIL / compile error (module and functions don't exist yet).

- [ ] **Step 4: Implement** `src/config.rs` per the Interfaces block: `mod config;` in `main.rs`, consts at top, `parse` = `ron::from_str(text).unwrap_or_default()`, `load` = `std::fs::read_to_string(path)` → `parse` or default, the two one-line condition fns. Module doc comment lists the two RON keys.

- [ ] **Step 5: Run tests to verify they pass**

Run: `cargo test config`
Expected: PASS (4 new tests), full `cargo test` still 56 green.

- [ ] **Step 6: Commit**

```bash
git add src/config.rs src/main.rs Cargo.toml Cargo.lock
git commit -m "feat: config resource with spawn/shooting flags and safe fallback"
```

### Task 2: Wire gating into the app

**Files:**
- Modify: `src/main.rs` (Startup registration + `run_if` gates)

**Interfaces:**
- Consumes (from Task 1): `config::startup` system, `config::when_spawn_enemies`, `config::when_shooting`.

- [ ] **Step 1: Write the failing gating tests** — append to `src/config.rs` tests; they run the real systems through a `Schedule` with the real condition fns:

```rust
use crate::enemies;

#[test] fn spawn_gate_off_spawns_nothing() {
    // World: Time advanced 3s (>= SPAWN_INTERVAL), Player, Config { spawn_enemies: false, ..Default }.
    // Schedule: enemies::spawn_enemies.run_if(when_spawn_enemies). Run.
    // Assert: world.query::<&Enemy>().iter(&world).count() == 0
}
#[test] fn spawn_gate_on_spawns_one() {
    // Same world but spawn_enemies: true. Assert count == 1.
}
```

`shoot` gating needs window/camera setup for aim — skip a dedicated shoot-gate test: the condition fns are shared, and `when_shooting`'s falsy half is pinned by symmetry with `when_spawn_enemies`. (If the implementer prefers a shoot test mirroring `shoot::tests::shoots_nothing_without_input` with a `Config` inserted, that's acceptable too.)

- [ ] **Step 2: Run to verify failure**

Run: `cargo test config`
Expected: FAIL — gating tests fail (condition not yet enforced... they call the fns directly, so they may pass; the real check is Step 3's wiring compiling and the tests passing).

- [ ] **Step 3: Implement wiring in `main.rs`**

```rust
.add_systems(Startup, (setup, config::startup))
// spawn_enemies gated:
.add_systems(Update, enemies::spawn_enemies.run_if(config::when_spawn_enemies))
// shoot gated (cool_down keeps ticking; move_bullets/despawn/collide stay ungated):
.add_systems(Update, (shoot::cool_down, shoot::shoot.run_if(config::when_shooting)).chain())
```

- [ ] **Step 4: Run full tests**

Run: `cargo test`
Expected: PASS — 58 tests green.

- [ ] **Step 5: Manual smoke (optional but cheap)**

Run: `cargo run` with no config file → rats spawn, gun fires. Create `assets/config.ron` with `(spawn_enemies: false, shooting: true)` → restart → no rats, gun fires. Delete the file afterward.

- [ ] **Step 6: Commit**

```bash
git add src/main.rs src/config.rs
git commit -m "feat: gate enemy spawning and shooting behind config flags"
```
