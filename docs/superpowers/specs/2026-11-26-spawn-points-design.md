# Tiled Spawn Points — design (short)

Date: 2026-11-26

## Intent

Level design moves into Tiled: where the player starts and where rats come
from are authored as objects on the map, not hardcoded in the spawner.

## Goals

- A Tiled class **`spawn_point`** (point objects) with an integer property
  **`rat_count`** (default 3): how many rats this point emits.
- A point object named **`player_spawn`**: where the player starts.
- Game reads both from the raw Tiled map data on map load (same pattern as
  the collision grid) into a `SpawnPoints` resource: world-space positions
  (map px × 6 scale) plus budgets.
- `spawn_enemies` keeps the global 2-second timer but spawns from the next
  spawn point with budget left (round-robin, skipping exhausted points);
  each spawn decrements that point's budget. When all budgets are spent,
  spawning stops.
- The player spawns at `player_spawn`; camera follows as today.

## Non-goals

- Per-point spawn rates or intervals (global 2s stays).
- Other object types (no props, exits, triggers).
- Enemy types from the map (everything is a rat).

## Approaches considered

1. **Read properties raw from map data** ✅ — mirrors `solid_coords`; thin,
   testable, no extra crate machinery.
2. bevy_ecs_tiled `user_properties` auto-components — more machinery than
   two numbers need. Rejected for now.
3. Tiled class with defaults ✅ — authoring sugar on top of 1: pick the
   class in Tiled, get `rat_count` pre-filled.

## Decisions

- Approaches 1 + 3, chosen together with Josh.
- Budget semantics: `rat_count` is a per-point exhaustible budget; total
  rats in a run = sum of budgets.

## Fallbacks (builder's calls, stated)

- No `spawns` object layer / no `spawn_point` objects → the old
  golden-angle ring behavior stays (keeps headless tests and the current
  game working with the existing map until points are added).
- No `player_spawn` object → player starts at the origin (today's
  behavior).

## Left to the builder

- Exact property/class setup in Tiled (class created once in the Tiled
  project; objects placed on arena.tmx — via tiled-mcp or in the editor).
- Resource shape and system signatures; headless tests per repo
  conventions.
- Object position → world conversion (map pixels × SCALE = 6).
