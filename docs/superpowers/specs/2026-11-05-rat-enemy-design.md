# Rat enemy — design (slice)

> **Superseded** by `2026-11-13-rat-enemy-design.md` (dart removed, supplied charset adopted).

Date: 2026-11-05 · Bead: aftermath-ceg · Branch: TBD at plan time

## Intent

Replace the placeholder red-square enemy with the rat: the game's fast,
weak enemy. This closes out the placeholder now that sprite plumbing is
proven, and leaves the enemy module shaped for the club-thug when it
arrives (aftermath-8d1).

## Goals

- Rat becomes the only enemy the spawner produces; the square is gone.
- Rat art: gritty 16×16 GB-Zelda-style rat sprite, near-black outline,
  in the player sprite's palette family, with a rat-sized hitbox.
- Darting burst movement: the rat lopes slowly toward the player, then
  darts at high speed in short bursts — its identity over "just faster".

## Non-goals

- HP/damage: bullets still one-shot everything.
- Enemy-type enum/dispatch: only one type exists; it lands with the
  thug slice when a second variant needs it (upgrade trigger).
- Separation/avoidance between rats.

## Constraints

- Headless tests via `World` + `Schedule` (repo convention).
- Sprites: `assets/sprites/rat.aseprite` → exported `rat.png`; aseprite
  MCP tools only; ×6 scale like the player.
- Module consts at the top of `src/enemies.rs`.

## Approaches

1. **Straight-line chase, just faster** (rejected): smallest diff, but
   the rat reads as a recolored square; user chose bursts for identity.
2. **Darting bursts** (chosen): slow creep between timed bursts of high
   speed toward the player's current position. Small piece of state
   (a burst timer), fully headless-testable.
3. **Zigzag serpentine** (rejected): more code for a movement the
   bursts already foreground.

## Decisions (settled with Josh / my calls)

- Square removed; rat only (Josh).
- Darting bursts (Josh): `BURST_INTERVAL` pauses between `BURST_SECS`
  darts at `BURST_SPEED`; otherwise `CREEP_SPEED` toward the player so
  rats never fully freeze. Rough values: creep 40, burst 320 px/s,
  0.25 s burst / 0.8 s cycle — tune at implementation by feel.
- My call — no `EnemyType` component this slice: one type only would be
  dead structure. The thug slice adds it (bead cross-reference).
- My call — single-frame rat art: bursts carry the motion; a 2-frame
  walk/lope is an upgrade if playtesting says so.
- My call — rat hitbox `RADIUS = 18.0` (was 30.0 for the 60px square):
  contact shove and bullet-hit checks both consume it today via
  `enemies::RADIUS`.
- Sprite wiring follows the player pattern: setup loads `rat.png` into a
  small `RatSprite` resource; `spawn_enemies` stamps it with
  `Transform::from_scale(6)`.

## Left to the builder

- Exact rat pixel art (lone rat, small within its cell, ground shadow optional).
- The dartTimer shape (component vs `Local` — expect a component, one
  per rat, so tests are honest).
- Whether `chase` stays as a system name or the dart cycle absorbs it.
