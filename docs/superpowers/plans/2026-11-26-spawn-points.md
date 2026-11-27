# Tiled Spawn Points Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Author the player start and rat spawn sources as Tiled objects (class `spawn_point` with a `rat_count` budget property), read into the game on map load, replacing the ring spawner and the hardcoded origin start.

**Architecture:** `world.rs` grows a `SpawnPoints` resource built from the raw rs-tiled map data in the existing map-load observer (renamed `on_map_loaded`), which also places the player at the map's `player_spawn`. `enemies::spawn_enemies` keeps its 2-second timer but draws each rat from the next spawn point with budget left (round-robin); with no spawn data at all it falls back to today's golden-angle ring.

**Tech Stack:** Bevy 0.20, bevy_ecs_tiled 0.15.1 (rs-tiled 0.16 underneath), Tiled 1.12 (objects + classes), tiled-mcp for authoring.

**Spec:** `docs/superpowers/specs/2026-11-26-spawn-points-design.md`

## Global Constraints

- Work happens in a dedicated worktree on its own branch (created via the harness's `worktree_create`, as with the tilemap-arena slice).
- Bevy pinned at `0.20`; no new dependencies — everything needed is in `bevy_ecs_tiled`'s re-exports (`bevy_ecs_tiled::prelude::tiled`).
- rs-tiled 0.16 facts (verified against crate source): `Properties = HashMap<String, PropertyValue>`; `ObjectData` has `name: String`, `user_type: String` (the Tiled class), `x: f32`, `y: f32` (map pixels, origin top-left), `shape: ObjectShape`; object layers come through `LayerType::Objects(layer)` with `layer.objects()`; point objects use `ObjectShape::Point` and read their position from `x`/`y`, not the (deprecated) shape fields.
- Object position → world: `Vec2((x - map_px_width / 2.0) * SCALE, (map_px_height / 2.0 - y) * SCALE)` — same Y-flip as tiles (Tiled Y grows down, world Y grows up); `SCALE = 6.0`.
- Code conventions unchanged: `src/main.rs` wiring only; per-domain modules; consts at module top; headless `World`/`Schedule` tests; TDD — every test watched failing first.
- tiled-mcp edits are one undo step inside Tiled and are **not** saved until `save_map`; save before committing.

## Review Focus

- **A `spawn_point` object missing the `rat_count` property** (hand-made or older map): the point must still work with the default budget of 3 — a missing property must never panic or silently drop the point.
- **A `spawn_point` with `rat_count: 0`**: never spawns, never blocks other points from spawning.
- **An unrelated object on the `spawns` layer** (wrong class, or a rectangle decoration): ignored — it must not consume budget, spawn rats, or become the player start.
- **No `spawns` object layer at all** (current arena until Task 1 lands, or any old map): rat spawning falls back to the golden-angle ring around the player, unchanged; player starts at the origin.
- **Y-axis flip on object positions** (asymmetric map): a point placed near the Tiled top edge must appear near the world's top; the shipped symmetric arena cannot catch this error.

Each line's pinning test is listed in the task that owns the code.

---

### Task 1: Author the class and objects in Tiled

**Files:**
- Modify: `assets/tiled/aftermath.tiled-project` (add the `spawn_point` class)
- Modify: `assets/maps/arena.tmx` (add object layer + objects)

**Interfaces:**
- Consumes: nothing.
- Produces: a Tiled class **`spawn_point`** with an int property **`rat_count`** (default 3); an object layer named exactly **`spawns`** on `arena.tmx` containing at least two point objects of class `spawn_point` (each with `rat_count`, at least one differing from the default so Task 2's round-trip test can tell them apart) and one point object named exactly **`player_spawn`**. Task 2's extraction and round-trip test read these names/properties verbatim.

- [ ] **Step 1: Check the Tiled connection** — via Code Mode, `tools["tiled-mcp"].list_open_maps()`. If Tiled is running with the extension connected, author through tiled-mcp (Steps 2–4). If not, author by editing the two files directly (same content), then skip to Step 5.
- [ ] **Step 2: Add the class** — inspect the project's classes with `list_property_types`; add a class `spawn_point` (members: int `rat_count`, default 3) using the tiled-mcp class-editing tool found via `tools.search({ query: "class property tiled", namespace: "tiled-mcp" })`.
- [ ] **Step 3: Add the object layer** — `add_layer({ name: "spawns", type: "object" })` on `arena.tmx`.
- [ ] **Step 4: Add the objects** — `add_object` three times on layer `spawns`: two points with class `spawn_point` and `rat_count` values `3` and `5` at free interior positions (avoid walls — keep them in the 20×15 interior, e.g. map px (192,160) and (320,160)); one point named `player_spawn` near the arena center (e.g. (192, 120)).
- [ ] **Step 5: Save and verify** — `save_map` (tiled-mcp) or the file is already written; then verify by parsing: the tmx has an `objectgroup` named `spawns` whose objects carry `type="spawn_point"` (class), `rat_count` property values 3 and 5, and one object named `player_spawn`. Also run `cargo run` briefly (map hot-reloads) and confirm no load errors in the log.
- [ ] **Step 6: Commit**

```bash
git add assets/maps/arena.tmx assets/tiled/aftermath.tiled-project
git commit -m "assets: spawn point objects + class in the arena map"
```

### Task 2: `SpawnPoints` resource + map-load extraction + player start

**Files:**
- Modify: `src/world.rs` (resource, extraction fn, observer rename + player placement)
- Modify: `src/main.rs` (observer rename in wiring)
- Test: `src/world.rs` `#[cfg(test)] mod tests`

**Interfaces:**
- Consumes: Task 1's map objects (`spawns` layer, `spawn_point` class, `rat_count`, `player_spawn`).
- Produces (used by Task 3): `world::SpawnPoints` (Resource) with fields `rat_spawns: Vec<RatSpawn>` and `player_start: Option<Vec2>`; `world::RatSpawn` with fields `pos: Vec2` and `remaining: u32`; `world::DEFAULT_RAT_COUNT: u32 = 3`; `world::spawn_points_from(map: &tiled::Map) -> SpawnPoints` (pure). Module consts `SPAWNS_LAYER = "spawns"`, `SPAWN_CLASS = "spawn_point"`, `PLAYER_SPAWN_NAME = "player_spawn"`, `RAT_COUNT_PROP = "rat_count"`. The observer `world::setup_collision` is renamed to `world::on_map_loaded` (main.rs wiring updated); it now also inserts the `SpawnPoints` resource and, when `player_start` is `Some`, moves the `Player` entity there (observer takes `Query<&mut Transform, With<Player>>`).

- [ ] **Step 1: Write the failing extraction tests** (in `world.rs` tests, reusing the temp-dir fixture pattern from `tiled_rows_flip_to_world_rows` — write a tmx + copy `tileset.png` into the temp dir):

```rust
#[test]
fn spawn_points_read_objects_from_the_map() {
    // Fixture 3x2 map (24x16 px): object layer "spawns" with
    //  - point object, class spawn_point, rat_count 5, at (24, 8)
    //  - point object, class spawn_point, no rat_count, at (8, 8)
    //  - point object, no class, named "other", at (8, 24)  -> ignored
    //  - point object named player_spawn at (40, 24)
    // Map px size 24x16, SCALE 6: world = ((x - 12) * 6, (8 - y) * 6).
    let (map, _) = load_fixture(SPAWNS_FIXTURE_TMX);
    let sp = spawn_points_from(&map);
    assert_eq!(sp.rat_spawns.len(), 2);
    assert_eq!(sp.rat_spawns[0].pos, Vec2::new(72.0, 0.0));
    assert_eq!(sp.rat_spawns[0].remaining, 5);
    assert_eq!(sp.rat_spawns[1].remaining, DEFAULT_RAT_COUNT, "missing property falls back to the default");
    assert_ne!(sp.rat_spawns[1].pos, Vec2::new(72.0, 0.0), "asymmetric fixture must pin the y flip");
    assert!(sp.player_start.is_some());
}

#[test]
fn first_player_spawn_wins() {
    // Fixture with two objects named player_spawn: the earlier one (lower
    // object id) is kept.
}

#[test]
fn arena_spawn_points_round_trip() {
    // Load assets/maps/arena.tmx (relative to the crate root) and assert
    // rat_spawns.len() == 2, the two budget values are {3, 5}, and
    // player_start is Some — pins the authored map to the reader.
}
```

  The exact fixture TMX content: `<objectgroup id="3" name="spawns">` with four `<object>` elements (shape point via `<point/>`), first `type="spawn_point"` with `<properties><property name="rat_count" type="int" value="5"/></properties>`, etc. Assert the exact `Vec2` values from the conversion formula in Global Constraints; choose one asymmetric position (e.g. (24,8) → (72,0) vs (8,8) → (-24,0)) so a wrong y-flip cannot pass.
- [ ] **Step 2: Run them to verify they fail** — `cargo test world::` → FAIL (`spawn_points_from` not defined).
- [ ] **Step 3: Implement** — consts + `RatSpawn` + `SpawnPoints` (Resource, Debug) + `spawn_points_from`: iterate layers named `SPAWNS_LAYER` → `LayerType::Objects` → `layer.objects()`; skip objects whose `user_type != SPAWN_CLASS`; first object named `PLAYER_SPAWN_NAME` sets `player_start`; remaining become `RatSpawn { pos: world_pos(map, x, y), remaining: rat_count or DEFAULT_RAT_COUNT }`. `rat_count` read from `obj.properties.get(RAT_COUNT_PROP)` matching `PropertyValue::IntValue(v)` (also accept `FloatValue` by casting; anything else → default).
- [ ] **Step 4: Rename the observer** — `setup_collision` → `on_map_loaded`; it now also does `commands.insert_resource(spawn_points_from(map))` and, via the `Query`, moves the player entity to `player_start` when present. Update `main.rs` wiring.
- [ ] **Step 5: Run all tests to verify they pass** — `cargo test` → PASS (existing tests unaffected; the observer rename is wiring-only).
- [ ] **Step 6: Run the game** — `cargo run`: player starts at the `player_spawn` point; no load errors.
- [ ] **Step 7: Commit**

```bash
git add src/world.rs src/main.rs
git commit -m "feat: read spawn points and player start from the map"
```

### Task 3: Budgeted spawning from map points

**Files:**
- Modify: `src/enemies.rs` (`spawn_enemies`)
- Test: `src/enemies.rs` tests

**Interfaces:**
- Consumes: `world::SpawnPoints`, `world::RatSpawn` (Task 2).
- Produces: nothing new.

- [ ] **Step 1: Write the failing tests** (in `enemies.rs` tests):

```rust
#[test]
fn rats_spawn_from_map_points_until_budgets_run_out() {
    // SpawnPoints with two points: A(100,100) budget 2, B(300,100) budget 1.
    // Run spawn_enemies with the 2s timer 4 times (1s delta each, past
    // SPAWN_INTERVAL): first two spawns at A and B (round-robin), third
    // at A (budget exhausted), fourth spawns nothing. Assert exact
    // positions and total rat count 3.
}

#[test]
fn empty_budgets_spawn_nothing() {
    // SpawnPoints with one point, budget 0: repeated runs spawn nothing
    // (Review Focus: rat_count 0 must never spawn nor block others).
}

#[test]
fn no_spawn_resource_falls_back_to_the_ring() {
    // No SpawnPoints resource: existing ring behavior (one spawn per
    // interval at SPAWN_DISTANCE from the player) — pins the fallback.
}
```

- [ ] **Step 2: Run them to verify they fail** — `cargo test enemies::` → FAIL.
- [ ] **Step 3: Implement** — `spawn_enemies` gains `points: Option<Res<world::SpawnPoints>>` before `sprites`; when `Some` with a non-empty `rat_spawns` list, replace the golden-angle offset with: round-robin from the existing `Local<u32>` index, skipping points with `remaining == 0`, spawning at the point's `pos` and decrementing `remaining`; if every point is exhausted, spawn nothing this tick (keep the accumulator semantics). The ring branch stays for the `None` case exactly as today.
- [ ] **Step 4: Run all tests to verify they pass** — `cargo test` → PASS.
- [ ] **Step 5: Run the game** — `cargo run`: rats appear at the authored points and stop once budgets drain; moving the player no longer steers new spawn locations.
- [ ] **Step 6: Commit**

```bash
git add src/enemies.rs
git commit -m "feat: rats spawn from map spawn points with budgets"
```
