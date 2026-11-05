# Player Animations Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Animate the player with a 2-frame GB-style walk cycle per facing and a color-albedo firing flash, on one spritesheet (`player.png`) animated by atlas index.

**Architecture:** `player.aseprite` becomes a 96×16 horizontal strip (down×2, up×2, side×2, 16×16 cells). `PlayerSprites` becomes `PlayerSheet` (atlas image handle + cell size); `update_facing` maps facing → index base (down 0, up 2, side 4). A new `player::animate` system walks frames on a timer while movement keys are held; a `player::FireFlash` timer component, set by `shoot` when a bullet spawns, tints the sprite bright then restores it.

**Tech Stack:** Rust + Bevy 0.20 (bevy_sprite atlas features), aseprite MCP tools.

**Spec:** docs/superpowers/specs/2026-10-27-player-animations-design.md

## Global Constraints

- 16×16 cells, ×6 on-screen scale; full sheet 96×16, horizontal order down×2, up×2, side×2.
- Palette = the existing 7-color gritty set (`O,H,B,C,L,S,F` hex values in `player.aseprite`); near-black outline, no dithering.
- Consts at module top, headless `World` tests via `Schedule`; no abstractions beyond the slice.
- Collision consts (`player::RADIUS`, `enemies::RADIUS`, `enemies::CONTACT_SPEED`) unchanged.
- Exact Bevy 0.20 atlas API types must come from the v0.20.0 examples (atlas-related names shifted across minors — verify at https://github.com/bevyengine/bevy/tree/v0.20.0/examples, `sprite` animated example, not from older blog posts).
- All aseprite calls use absolute paths; source sheet lives at `assets/sprites/player.aseprite`, exported `player.png` beside it.

## Review Focus

1. Walk animation must be keyed to *movement keys held*, not to aim/cursor — mouse-only rotation of facing while stopped must not animate. Test: `stops_animating_when_keys_released` in Task 3.
2. At time 0 (fresh spawn) the sprite must show frame 0, not panic on a zero timer. Test: `fresh_player_shows_frame_zero` in Task 3.
3. Flash must restore the sprite's base color after expiry, even while still moving (walk + flash overlap). Test: `flash_clears_while_walking` in Task 3.
4. Aim handoff: `PlayerFacing::aim` still drives bullets; flash wiring must not change shoot's direction or cooldown logic. Existing `shoot` tests pin this — they must stay green unmodified except the fixture gaining `FireFlash`.
5. Side facings share one cell pair; flip_x must survive frame swaps while walking left. Test: `flip_x_survives_frame_swap` in Task 3.

---

### Task 1: Six-frame sheet art

**Files:**
- Modify: `assets/sprites/player.aseprite` (add frames 4-6; second frame per facing)
- Create: `assets/sprites/player.png` (96×16 strip)
- Delete: `assets/sprites/player_down.png`, `player_up.png`, `player_side.png`

**Interfaces:**
- Produces: `assets/sprites/player.png`, 96×16, cells in order down0, down1, up0, up1, side0, side1.

- [ ] **Step 1: Add three frames** to the aseprite file and redraw each facing's second frame: same body, legs offset (front/back foot swap or leg together vs apart), body bobbed 1px down on the pass frame. Feet stay on the bottom row; ground line unchanged.
- [ ] **Step 2: Verify** each new frame with `view_sprite`, `lint_sprite` (per frame), `get_color_stats` (no strays). Fix flagged pixels.
- [ ] **Step 3: Export** `export_frame`/`export_spritesheet` to `assets/sprites/player.png` at 1×; confirm the file is 96×16 on disk; delete the three old `player_*.png` singles.

### Task 2: Atlas migration (TDD)

**Files:**
- Modify: `src/player.rs` (`PlayerSprites` → `PlayerSheet`; `update_facing` atlas indices)
- Modify: `src/main.rs` (`setup` loads the sheet, spawns player with atlas fraction)

**Interfaces:**
- Produces: `#[derive(Resource)] pub struct PlayerSheet { pub image: Handle<Image>, pub tile: Vec2 }` (tile = `Vec2::splat(16.0)`); `update_facing` keeps its signature and now sets the sprite's atlas index inside `offset` of `(facing, left)`: Down→0, Up→2, Side→4 (flip_x left): exact mapping helper `pub fn base_index(facing: Facing) -> usize`. Enums/component names unchanged.
- Consumes: Task 1's sheet.

- [ ] **Step 1: Update tests** — the four sprite-swap tests in `player.rs` now assert atlas index (e.g. `sprite.texture_atlas.unwrap().index == base_index(...)`) with `PlayerSheet` built from one dummy handle; flip tests unchanged in intent.
- [ ] **Step 2: Run** `cargo test player` → FAIL (PlayerSheet not defined).
- [ ] **Step 3: Implement** `PlayerSheet`, `base_index`, `update_facing` index write; rework `setup` to load `sprites/player.png` with tile 16 and spawn the player with atlas index 0 + `FireFlash { remaining: 0.0 }` (component added in this task so Task 3's tests exist-on-ready).
- [ ] **Step 4: Run** `cargo test player` → PASS; **Step 5:** full `cargo test` green.
- [ ] **Step 6: Commit** `git commit -m "feat: player spritesheet atlas migration"`.

### Task 3: Walk cycle + firing flash (TDD)

**Files:**
- Modify: `src/player.rs` (`animate` system, `FireFlash` decay, consts `WALK_FRAME_SECS: f32 = 0.2`, `FLASH_SECS: f32 = 0.1`)
- Modify: `src/shoot.rs` (`shoot`: set the player's `FireFlash.remaining = FLASH_SECS` on spawn of a bullet)

**Interfaces:**
- Produces: system `pub fn animate(time: Res<Time>, keys: Res<ButtonInput<KeyCode>>, mut player: Single<(&PlayerFacing, &FireFlash, &mut Sprite), With<Player>>, sheet: Option<Res<PlayerSheet>>)` — walks the atlas index between `base` and `base+1` on the walk period while a movement key is held AND `facing.facing` picks the base (index writes: `base + (walk_clock / WALK_FRAME_SECS) as usize % 2`), idle writes `base`. Restores base color after flash expiry; while flashing, sprite color = bright tint.
- Consumes: Task 2's `PlayerSheet`/`FireFlash`.

- [ ] **Step 1: Write failing tests** (fixtures: reuse `aim_world` + `insert_sprites` style, `advance_by` for timers): `walk_frames_alternate_while_moving` (advance 0.2s → index base+1; again → base+2 == alternation asserts index after wrap), `stops_animating_when_keys_released`, `fresh_player_shows_frame_zero`, `firing_starts_the_flash` (shoot sets `remaining == FLASH_SECS`), `flash_clears_while_walking`, `flip_x_survives_frame_swap`.
- [ ] **Step 2: Run** `cargo test` → FAIL for the 6 new ones.
- [ ] **Step 3: Implement** `animate` + flash decay (decay lives in `animate`'s first query slot: decrement `FireFlash` by delta, clamp 0; tint bright when remaining > 0, else base).
- [ ] **Step 4: Run** `cargo test` → PASS all.
- [ ] **Step 5: Register** `player::animate` in `main.rs` after `player::update_facing`; manual smoke `cargo run`: walking legs shuffle, stop freezes to facing frame, firing flashes. Post beads if wrong.
- [ ] **Step 6: Full `cargo test`** green; **Step 7: Commit** `git commit -m "feat: player walk cycle and firing flash"`.

---

## Self-Review notes

- Spec coverage: sheet asset ✅ (Task 1), atlas storage/animation ✅ (Tasks 2-3), walk conditions + period ✅ (Task 3), flash ✅ (Task 3), shoot trigger ✅ (Task 3), consts unchanged ✅ (global constraint, reviewers check).
- Names pinned: `PlayerSheet`, `FireFlash`, `animate`, `base_index`, `WALK_FRAME_SECS`, `FLASH_SECS`, `player.png`.
- Proportion: plan ≈ spec size; art body left to aseprite workflow quality guidance.
