# Tilemap Arena Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Replace the empty background with a Tiled-authored arena (floor + wall border) that confines the player and rats, with the camera following the player.

**Architecture:** Maps are `.tmx` files loaded by `bevy_ecs_tiled` on top of `bevy_ecs_tilemap` rendering. A new `src/world.rs` module owns map spawning, a `CollisionGrid` resource built from the map's `walls` layer, wall-collision helpers, and camera follow. `player::movement` and `enemies::chase`/`shove_player` consult the grid and move axis-separated so entities slide along walls.

**Tech Stack:** Bevy 0.20, `bevy_ecs_tiled` 0.15.1 (pulls `bevy_ecs_tilemap` 0.20), Tiled `.tmx`, Aseprite for the tileset art.

**Spec:** `docs/superpowers/specs/2026-11-15-tilemap-arena-design.md`

## Global Constraints

- **Work happens in a dedicated worktree on its own branch** (created via the harness's `worktree_create` before Task 1), so the main checkout stays untouched until the whole slice is reviewed.

- Bevy pinned at `0.20`; use `bevy_ecs_tiled = "0.15.1"` (bevy ^0.20, bevy_ecs_tilemap ^0.20) and add `bevy_ecs_tilemap = "0.20.0"` as a direct dep (we use its `TilemapAnchor` type).
- Tiles are authored at 16 px in Tiled; everything renders at the existing sprite scale of 6.0. `TILE_WORLD = 16 * 6 = 96` px per tile in world space.
- Visual art is drawn with the Aseprite MCP tools; source at `assets/sprites/<name>.aseprite`, exported PNG beside it.
- Code conventions: `src/main.rs` stays wiring only; each domain is a module with tuning consts at the top and a `#[cfg(test)] mod tests` bottom; systems are tested headlessly through a `Schedule` over a `World` (see `src/player.rs` tests for the pattern).
- The crate's physics integration (avian/rapier) is NOT used — collision is our own grid math.

## Review Focus

- **Entity exactly in a wall corner** (two solid tiles meeting diagonally): axis-separated movement must block each axis independently, and the entity must still slide along whichever axis is free — never freeze in place.
- **Map not loaded yet** (async asset load, or `walls` layer missing from a bad map): `Option<Res<CollisionGrid>>` is `None` or the grid is empty, so movement must stay unrestricted — a slow disk must never freeze the player.
- **Rat spawn ring lands on a wall tile** (`SPAWN_DISTANCE = 500` from a player near a border): the spawn point must be shifted toward the player until it is free, so no rat is born stuck inside a wall.
- **`shove_player` pushing the player through a wall** during contact: the shove must not move the player into solid tiles.
- **World position outside the arena bounds**: treated as solid, so nothing can leave the map even at the corners.

Each line's pinning test is listed in the task that owns the code.

---

### Task 1: Tileset art + arena map assets

**Files:**
- Create: `assets/sprites/tileset.aseprite` (Aseprite source, via aseprite MCP tools)
- Create: `assets/sprites/tileset.png` (exported, 32×16)
- Create: `assets/maps/arena.tmx`

**Interfaces:**
- Consumes: nothing.
- Produces: a tileset PNG with exactly 2 tiles in a horizontal row — tile index 0 = floor, index 1 = wall; a `.tmx` referencing `../sprites/tileset.png` with two tile layers named exactly `floor` and `walls`. Task 2 loads this map; Task 3's collision builder reads the layer named `walls`.

- [ ] **Step 1: Draw the tileset** — 32×16 canvas, 2 tiles of 16×16, 1–2 px margin not needed (tiles butt edge-to-edge):
  - Tile 0 (floor): dark, unobtrusive — muted ground tone with a few darker speckle pixels; the player and rats must read against it.
  - Tile 1 (wall): clearly lighter/blocked-looking stone block — bordering top-left highlight and bottom-right shadow so the border reads as raised.
  - Palette: one `generate_color_ramp` (3 steps) per material, ≤ 6 colors total; clean pixel edges per the aseprite server guidance.
- [ ] **Step 2: Verify and export** — `view_sprite` on each tile region and `get_color_stats` (no stray colors beyond the ramp); then `export_sprite` to `assets/sprites/tileset.png`.
- [ ] **Step 3: Write `assets/maps/arena.tmx`** — orthogonal, finite, tile size 16×16, map 20×15 tiles, CSV encoding, tileset embedded with image source `../sprites/tileset.png` (32×16 px, tile count 2; tile GID 1 = floor, GID 2 = wall):
  - Layer `floor` (bottom): every cell = 1 (CSV: 15 rows of 20 comma-separated `1`s).
  - Layer `walls` (above): 0 everywhere except the outer ring of cells = 2. Generate the CSV rows programmatically (border → 2, interior → 0) rather than hand-counting.
  - Map first-gid for the tileset = 1; background color irrelevant (floor layer covers all).
- [ ] **Step 4: Verify** — PNG is exactly 32×16 px; `.tmx` parses as XML (e.g. `python3 -c "import xml.etree.ElementTree as ET; ET.parse('assets/maps/arena.tmx')"`) and contains both layer names verbatim.
- [ ] **Step 5: Commit**

```bash
git add assets/sprites/tileset.aseprite assets/sprites/tileset.png assets/maps/arena.tmx
git commit -m "assets: tileset + arena map for world slice"
```

### Task 2: Load the arena map + camera follow

**Files:**
- Modify: `Cargo.toml` (add `bevy_ecs_tiled = "0.15.1"`, `bevy_ecs_tilemap = "0.20.0"`)
- Create: `src/world.rs`
- Modify: `src/main.rs` (wire the plugin, module, startup system, follow system)

**Interfaces:**
- Consumes: Task 1's `assets/maps/arena.tmx`.
- Produces: `world::setup` (Startup), `world::follow_camera` (Update), module consts `TILE_PX: u32 = 16`, `SCALE: f32 = 6.0`, `TILE_WORLD: f32 = 96.0`, `WALLS_LAYER: &str = "walls"`, `MAP_PATH: &str = "maps/arena.tmx"`. Task 3 consumes the consts; the `CollisionGrid` resource comes in Task 3.

- [ ] **Step 1: Write the failing camera-follow test** (in `src/world.rs` `#[cfg(test)] mod tests`, following the headless pattern: build a `World` with a camera entity and a player entity, run `follow_camera` through a `Schedule`, assert the camera's `Transform.translation` equals the player's):

```rust
#[test]
fn camera_sits_on_the_player() {
    let mut world = World::default();
    world.spawn(Camera2d);
    let player = world.spawn((Player, Transform::from_xyz(100.0, 40.0, 0.0))).id();
    run_follow(&mut world);
    assert_eq!(world.get::<Transform>(player).unwrap().translation,
               world.get::<Transform>(world.query::<&Camera2d>().iter(&world).next().unwrap()).unwrap().translation);
}
```

  (Query the camera by `With<Camera2d>` + `Transform`, not by entity id, so the test doesn't need to store it.)
- [ ] **Step 2: Run it to verify it fails** — `cargo test world::` → FAIL (module/system not defined).
- [ ] **Step 3: Implement `src/world.rs`** — signatures:

```rust
pub const TILE_PX: u32 = 16;
pub const SCALE: f32 = 6.0;
pub const TILE_WORLD: f32 = TILE_PX as f32 * SCALE; // 96.0
pub const WALLS_LAYER: &str = "walls";
pub const MAP_PATH: &str = "maps/arena.tmx";

/// Startup: spawn the arena map centered on the origin, scaled to the
/// sprite scale and pushed one unit behind gameplay sprites.
pub fn setup(commands: Commands, asset_server: Res<AssetServer>) {
    // commands.spawn((TiledMap(asset_server.load(MAP_PATH)), TilemapAnchor::Center,
    //                 Transform::from_translation(Vec3::new(0.0, 0.0, -1.0))
    //                     .with_scale(Vec3::splat(SCALE))));
}

/// Update: park the camera on the player each frame.
pub fn follow_camera(
    mut camera: Single<&mut Transform, With<Camera2d>>,
    player: Single<&Transform, (With<Player>, Without<Camera2d>)>,
) { /* copy player translation into camera, preserving camera z */ }
```

  Map entity transform: translation z = -1.0, scale `Vec3::splat(SCALE)`; `TilemapAnchor::Center` so the arena is centered on the origin where the player spawns.
- [ ] **Step 4: Wire it up in `src/main.rs`** — add `mod world;`, `.add_plugins(bevy_ecs_tiled::TiledPlugin::default())`, `.add_systems(Startup, (setup, config::startup, world::setup).chain())` (map spawns after the player exists so `follow_camera`'s first frame has a target; order within Startup matters), and `world::follow_camera` in the `Update` schedule.
- [ ] **Step 5: Run the test to verify it passes** — `cargo test world::` → PASS.
- [ ] **Step 6: Run the game** — `cargo run`: the arena renders (floor + wall border), centered, at the same visual scale as the player; the camera follows the player and the player can still walk over walls (collision is Task 3) but nothing renders behind it except void. Map load errors (missing tileset image path) show in the log — fix the `.tmx` if so.
- [ ] **Step 7: Commit**

```bash
git add Cargo.toml Cargo.lock src/world.rs src/main.rs
git commit -m "feat: load arena tilemap, camera follows player"
```

### Task 3: Collision grid + player wall collision

**Files:**
- Modify: `src/world.rs` (grid resource, builder, `blocked`, collision-setup observer)
- Modify: `src/player.rs` (`movement` consults the grid)
- Modify: `src/main.rs` (attach the observer at map spawn)

**Interfaces:**
- Consumes: Task 2's `world::setup` (the observer attaches to the map entity it spawns), `TILE_WORLD`, `WALLS_LAYER`.
- Produces: `world::CollisionGrid` (Resource), `world::CollisionGrid::new(width: u32, height: u32, solid: impl IntoIterator<Item = (u32, u32)>)`, `world::CollisionGrid::blocked(&self, pos: Vec2, half: f32) -> bool`, `world::setup_collision` (observer fn, attach via `.observe(world::setup_collision)` on the map entity). Task 4 consumes `blocked`.

- [ ] **Step 1: Write the failing grid tests** (in `src/world.rs` tests):

```rust
#[test]
fn border_ring_is_solid_interior_is_not() {
    let g = CollisionGrid::new(4, 3, [(0,0),(1,0),(2,0),(3,0),(0,1),(3,1),(0,2),(1,2),(2,2),(3,2)]);
    // Arena spans w*96 x h*96 centered on the origin.
    assert!(g.blocked(Vec2::new(-g.w() as f32 * TILE_WORLD / 2.0 + 48.0, 0.0), 50.0)); // left wall
    assert!(!g.blocked(Vec2::ZERO, 50.0));                                          // interior
    assert!(g.blocked(Vec2::new(1_000_000.0, 0.0), 50.0)); // outside arena = solid
}

#[test]
fn axis_separated_slide_not_freeze() { /* pinned in player.rs test below — this test only asserts blocked() corner behavior:
    a point whose AABB overlaps exactly one corner tile reports blocked, and a point in the gap between two wall tiles does not */ }
```

  Semantics: coordinates are world-space with the arena centered on the origin; `blocked` returns true if any solid tile overlaps the axis-aligned box `pos ± half`; out-of-bounds counts as solid.
- [ ] **Step 2: Run them to verify they fail** — `cargo test world::` → FAIL.
- [ ] **Step 3: Implement the grid** — Resource with `width: u32, height: u32, solid: Vec<bool>` (row-major), the `new` constructor, a `w()`/`h()` accessor pair, and `blocked(&self, pos: Vec2, half: f32) -> bool` computed by flooring `(pos ± half - arena_min) / TILE_WORLD` into tile ranges (`arena_min = -Vec2::splat(size * TILE_WORLD / 2.0)`), returning true when any covered tile is solid or any range is out of bounds.
- [ ] **Step 4: Implement the extraction observer** — `pub fn setup_collision(map_created: On<TiledEvent<MapCreated>>, assets: Res<Assets<TiledMapAsset>>, mut commands: Commands)`: get the raw map via `map_created.event().map(&assets)` (rs-tiled `tiled::Map`), find the tile layer named `WALLS_LAYER`, collect the `(col, row)` of every non-empty tile, and `commands.insert_resource(CollisionGrid::new(map.width, map.height, coords))`. Keep this function thin — the testable logic is all in `CollisionGrid`.
- [ ] **Step 5: Write the failing player tests** (in `src/player.rs` tests; a test-world helper that also inserts a `CollisionGrid` built from a 4×3 border ring — tile 192×144 world px — plus a player at the interior center):

```rust
#[test]
fn player_stops_at_the_wall() { /* KeyD held, run movement until x reaches the wall face minus RADIUS; assert x clamps there and never exceeds it over repeated runs */ }

#[test]
fn player_slides_along_the_wall_diagonally() { /* KeyD + KeyW held at the left wall; assert x is blocked but y advances */ }

#[test]
fn player_moves_when_no_map_is_loaded() { /* test_world WITHOUT a grid; D held for 1s; assert x == SPEED (unchanged behavior) */ }
```

- [ ] **Step 6: Run them to verify they fail** — `cargo test player::` → FAIL.
- [ ] **Step 7: Implement wall-aware movement** — change `player::movement`'s signature to take `grid: Option<Res<world::CollisionGrid>>` and move axis-separated: compute the full step from input, then for x and y independently, apply that axis only if `!grid.blocked(candidate, RADIUS)`. No grid resource → behave exactly as today (the `Option` covers map-not-loaded).
- [ ] **Step 8: Run all tests to verify they pass** — `cargo test` → PASS (existing player tests are unaffected because their worlds hold no grid).
- [ ] **Step 9: Run the game** — `cargo run`: the player is confined by the wall border and slides along walls instead of sticking.
- [ ] **Step 10: Commit**

```bash
git add src/world.rs src/player.rs src/main.rs
git commit -m "feat: wall collision for the player from the arena map"
```

### Task 4: Rats respect walls

**Files:**
- Modify: `src/enemies.rs` (`chase`, `shove_player`, `spawn_enemies` consult the grid)

**Interfaces:**
- Consumes: `world::CollisionGrid::blocked` from Task 3.
- Produces: nothing new.

- [ ] **Step 1: Write the failing rat tests** (in `src/enemies.rs` tests; helper world with a `CollisionGrid` border ring as in Task 3, a player at the interior center, and rats):

```rust
#[test]
fn chasing_rat_stops_at_the_wall() { /* rat between player and wall; run chase until the rat's edge reaches the wall face minus RADIUS; assert it clamps and keeps pathing (facing unchanged where sensible) */ }

#[test]
fn rat_spawn_point_inside_a_wall_shifts_toward_the_player() { /* player near a border so the golden-angle ring lands on the wall tile; run spawn_enemies; assert the spawned rat's position is not blocked */ }

#[test]
fn shove_never_pushes_the_player_into_a_wall() { /* player at the wall face, rat overlapping from the interior side; run shove_player; assert the player stays inside */ }
```

- [ ] **Step 2: Run them to verify they fail** — `cargo test enemies::` → FAIL.
- [ ] **Step 3: Implement** — same axis-separated pattern as Task 3:
  - `chase` gains `grid: Option<Res<world::CollisionGrid>>` and applies the candidate step per axis, skipping an axis when `blocked` with the rat's `RADIUS`.
  - `shove_player` gains the same `Option<Res>` and applies its push only if the destination is not blocked.
  - `spawn_enemies` gains the same `Option<Res>` and, when the ring point is blocked, steps it along the direction toward the player (in `TILE_WORLD`-sized increments) until a free spot is found; leaves it alone when no grid is loaded.
- [ ] **Step 4: Run all tests to verify they pass** — `cargo test` → PASS.
- [ ] **Step 5: Run the game** — `cargo run`: rats path to the player, slide along walls, never tunnel through the border, and no rat spawns stuck in a wall even when the player hugs the border.
- [ ] **Step 6: Commit**

```bash
git add src/enemies.rs
git commit -m "feat: rats respect arena walls"
```
