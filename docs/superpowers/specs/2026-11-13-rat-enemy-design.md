# Rat enemy — design (revision)

Date: 2026-11-13 · Supersedes: 2026-11-05-rat-enemy-design.md · Bead: aftermath-ceg · Branch: TBD at plan time

## Intent

Replace the placeholder red-square enemy with the rat: the game's weak,
low enemy. This revision drops the 2026-11-05 dart-burst movement (Josh:
"remove the dart") and swaps the draw-it-ourselves art plan for the
charset Josh supplied — three prior art beads (top-down restyle, 3/4
view, reference styling) produced it.

## Goals

- Rat becomes the only enemy the spawner produces; the square is gone.
- Rat art: the provided 16-frame charset (front / side-left / side-right
  / back, 4 frames each), imported as-is at ×1 scale.
- Straight-line chase at one constant speed toward the player; the
  animation carries the rat's identity now that the dart is gone.

## Non-goals

- HP/damage: bullets still one-shot everything.
- Enemy-type enum/dispatch: lands with the thug slice (aftermath-8d1).
- Separation/avoidance between rats.
- Player-side changes (Josh: handled in a later pass).

## Constraints

- Headless tests via `World` + `Schedule` (repo convention).
- Sheet facts (measured): 284×232 PNG, 4×4 grid of 71×58 cells. Rows:
  front-facing, side-left, side-right, back-facing. The two side rows
  are pixel-identical mirrors of each other per frame — 3 unique
  facings. Side art ~68×25, front/back ~23×50, drawn chunky-pixel
  native (no upscaling needed).
- Sprites: `assets/sprites/rat.png` from the provided sheet, with an
  image-only `rat.aseprite` source beside it per repo convention.
- Module consts at the top of `src/enemies.rs`.

## Approaches

1. **Darting bursts** (chosen in 2026-11-05): dropped by Josh this
   revision. Its child bead closed without landing; `chase` never
   gained the burst state, so removal aligns spec with code.
2. **Straight-line chase at one speed** (rejected then, chosen now):
   the smallest movement code — `chase` stays, retuned. The old
   objection ("reads as a recolored square") is answered by the real
   art and its 4-frame lope, not by movement complexity.
3. Zigzag/serpentine: out of scope with the dart gone; no longer
   considered.

## Decisions (settled with Josh / my calls)

- Dart removed; straight chase at one constant speed (Josh).
- Facing: rat faces its direction of travel by dominant axis, mirroring
  the player's `Facing` pattern with a small per-rat component. Right
  motion shows the side-right row, left the side-left row — no
  `flip_x` needed, the sheet pre-draws both.
- Animation: each facing loops its 4-frame cycle at one fixed pace
  (~8 fps, my call — tune by feel). No per-state speed: there are no
  states.
- My call — scale ×1: the side rat reads ~68 px long against the
  player's 96 px height; a smaller, low quarry.
- My call — hitbox `RADIUS ≈ 15.0`, from the actual body (was 30.0 for
  the square, 18.0 in the old spec's 16×16 plan). Contact shove and
  bullet-hit checks both consume `enemies::RADIUS` today.
- My call — `RAT_SPEED ≈ 100.0` px/s (slower than the player's 300 so
  it reads as quarry, not pursuer; tune at implementation).
- Sprite wiring follows the player pattern: setup loads `rat.png` into
  a small `RatSheet` resource with its atlas layout; `spawn_enemies`
  stamps it at scale 1.0.

## Left to the builder

- Whether `chase` keeps its name (fine as-is).
- Frame-pace const name/placement; exact fps at tuning.
- The per-rat facing component's shape (expect a mirror of
  `PlayerFacing`, minus aim).
- Import mechanics: place the provided PNG at `assets/sprites/rat.png`
  and create the matching image-only `.aseprite` source.
