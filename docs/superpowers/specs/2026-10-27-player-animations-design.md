# Player animations: spritesheet walk cycle + firing flash (2026-10-27)

## Intent

The player renders as static facings; moving and firing give no feedback. This
slice animates walking (GB Zelda-style 2-frame cycle per facing) and adds a
firing flash so shots read. Frame assets move to a spritesheet now, since enemy
and world sprites are coming and the file-per-frame approach doesn't scale.

## Approach

- **Spritesheet + Bevy texture-atlas animation.** One
  `assets/sprites/player.png` (aseprite source `player.aseprite` with a
  horizontal frame strip: down x2, up x2, side x2 = 6 frames, 16x16 cells,
  tile size 16), animated by index in code. Full-size layout = 96x16.
- **Walk conditions:** while the movement keys are held, the facing's two
  frames alternate on a const walk period (start 0.2s per frame); idle shows
  the facing's first frame (same art as today except the neighboring-frame
  legs, redrawn for the second frame).
- **Firing flash: color-only.** When a bullet fires, the player sprite tints
  bright for a const flash time (start 0.1s) — a `FireFlash` timer component;
  no extra art. Tune in playtest; only escalate to real frame art if tint
  reads badly.
- Frame/flash systems extend `player.rs` per repo convention (component +
  systems + headless tests, consts at module top). The flash wire-out from
  `shoot.rs` reuses the existing `Bullet` spawn path; details below.

## Approaches considered

1. **File-per-frame + image swap** (current code extended) — simplest today,
   but every new frame costs a file + handle + match arm; would need the same
   refactor anyway once enemies/world art arrives. Rejected per user decision.
2. **Spritesheet + atlas animation** (chosen) — canonical Bevy, one asset per
   actor, index animation is trivial headless-testable math. Cost: atlas
   plumbing in setup, exact 0.20 API must come from the v0.20.0 examples
   (naming of atlas types shifted in recent minors — verify against the
   examples, not memory or older posts).
3. **AnimationClip/AnimationPlayer** — gltf-scale machinery for a 6-frame
   sprite walk. Overkill; rejected.

## Constraints

- Repo conventions: module-local consts, headless `World`-based tests, no
  abstractions beyond this slice.
- Sprite stays 16x16 cells at x6 scale; collision consts (player::RADIUS 50.0,
  enemies::RADIUS, CONTACT_SPEED) unchanged.
- Palette stays the 7-color gritty set from the player slice; near-black
  outline, no dithering.
- Bullet direction still reads `PlayerFacing::aim`; shoot behavior only gains
  the flash trigger.

## Non-goals

- No walk-in-place attack animation, no enemy hit flashes (enemy slice later),
  no footsteps/sound, no diagonal facings (aim stays 4-dir quantized).
- No general animation framework — the index timer is per-const in
  `player.rs`; generalize only when a second animated entity appears.

## Upgrade triggers (explicit)

- >~16 cells total on player.png → split by clip or reconsider lookup design.
- Flash tint unreadable in playtest → file a bead for recoil frame art.
- Second animated entity → extract the frame-timer pattern, not before.
