use bevy::prelude::*;

/// Marker for the player entity.
#[derive(Component)]
pub struct Player;

/// Movement speed in pixels per second.
pub const SPEED: f32 = 300.0;

/// Collision radius: half the player sprite's size.
pub const RADIUS: f32 = 50.0;

/// Moves every `Player` with WASD or the arrow keys, normalized so
/// diagonals aren't faster. With a loaded arena map, movement is
/// wall-aware: each axis stops at solid tiles and slides along walls.
pub fn movement(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    grid: Option<Res<crate::world::CollisionGrid>>,
    mut players: Query<&mut Transform, With<Player>>,
) {
    let mut dir = Vec2::ZERO;
    if keys.pressed(KeyCode::KeyA) || keys.pressed(KeyCode::ArrowLeft) {
        dir.x -= 1.0;
    }
    if keys.pressed(KeyCode::KeyD) || keys.pressed(KeyCode::ArrowRight) {
        dir.x += 1.0;
    }
    if keys.pressed(KeyCode::KeyW) || keys.pressed(KeyCode::ArrowUp) {
        dir.y += 1.0;
    }
    if keys.pressed(KeyCode::KeyS) || keys.pressed(KeyCode::ArrowDown) {
        dir.y -= 1.0;
    }
    let step = dir.normalize_or_zero() * SPEED * time.delta_secs();
    for mut transform in &mut players {
        if let Some(grid) = &grid {
            // X then Y independently: blocked on one axis never stops
            // the other, so the player slides along walls.
            crate::world::move_axis(grid, &mut transform.translation, step.x, RADIUS, true);
            crate::world::move_axis(grid, &mut transform.translation, step.y, RADIUS, false);
        } else {
            transform.translation += step.extend(0.0);
        }
    }
}

/// Marks which way the player sprite faces; the side-right image is
/// mirrored in code for left.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Facing {
    #[default]
    Down,
    Up,
    Side,
}

/// Seconds each walk frame shows.
pub const WALK_FRAME_SECS: f32 = 0.2;

/// Seconds the firing flash stays bright.
pub const FLASH_SECS: f32 = 0.1;

/// Bright multiplicative tint while firing (above 1.0 brightens the dark art).
pub const FLASH_TINT: Color = Color::srgb(2.0, 2.0, 1.7);

/// Repeats every walk frame; ticked only while moving.
#[derive(Component, Deref, DerefMut)]
pub struct WalkTimer(pub Timer);

/// Walk-cycle frame selection + firing-flash rendering + flash decay.
pub fn animate(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    player: Single<(&PlayerFacing, &mut FireFlash, &mut Sprite, &mut WalkTimer), With<Player>>,
) {
    // Deref through `into_inner`: `&mut*` copy-out is a move error.
    let (facing, mut flash, mut sprite, mut walk_timer) = player.into_inner();

    flash.remaining = (flash.remaining - time.delta_secs()).max(0.0);
    sprite.color = if flash.remaining > 0.0 {
        FLASH_TINT
    } else {
        Color::WHITE
    };

    let Some(atlas) = &mut sprite.texture_atlas else {
        return;
    };
    let base = base_index(facing.facing);
    if MOVEMENT_KEYS.iter().any(|k| keys.pressed(*k)) {
        walk_timer.tick(time.delta());
        let just_walked = walk_timer.just_finished();
        atlas.index = if just_walked && atlas.index == base {
            base + 1
        } else if just_walked {
            base
        } else {
            atlas.index
        };
    } else {
        atlas.index = base;
    }
}

/// Every key `movement` moves with; shared so walking animates iff it moves.
const MOVEMENT_KEYS: [KeyCode; 8] = [
    KeyCode::KeyA,
    KeyCode::ArrowLeft,
    KeyCode::KeyD,
    KeyCode::ArrowRight,
    KeyCode::KeyW,
    KeyCode::ArrowUp,
    KeyCode::KeyS,
    KeyCode::ArrowDown,
];

/// Component holding the player's current facing and world-space aim
/// direction (toward the cursor), kept for shooting.
#[derive(Component, Default)]
pub struct PlayerFacing {
    pub facing: Facing,
    pub aim: Vec2,
}

/// Per-player remaining firing-flash time; set by `shoot`, decayed during play.
#[derive(Component, Default)]
pub struct FireFlash {
    pub remaining: f32,
}

/// The player's spritesheet image; walk pairs at cells via `base_index`.
#[derive(Resource)]
pub struct PlayerSheet {
    pub image: Handle<Image>,
}

/// First cell of a facing's 2-frame walk pair on the sheet.
pub fn base_index(facing: Facing) -> usize {
    match facing {
        Facing::Down => 0,
        Facing::Up => 2,
        Facing::Side => 4,
    }
}

/// Quantizes mouse aim to a facing: the dominant axis of the
/// cursor→player vector wins (screen Y grows downward). Also keeps the
/// aim direction and swaps the player's sprite/flip to match.
pub fn update_facing(
    mut player: Single<(&mut PlayerFacing, &Transform, &mut Sprite), With<Player>>,
    sprites: Option<Res<PlayerSheet>>,
    camera: Single<(&Camera, &GlobalTransform)>,
    window: Single<&Window>,
) {
    let (camera, camera_transform) = *camera;
    let Some(cursor_pos) = window.cursor_position() else {
        return;
    };
    let Ok(cursor_world) = camera.viewport_to_world_2d(camera_transform, cursor_pos) else {
        return;
    };
    let offset = cursor_world - player.1.translation.xy();
    let prev_facing = player.0.facing;
    // Viewport Y grows downward but world Y grows upward.
    player.0.facing = if offset.abs().y >= offset.abs().x {
        if offset.y < 0.0 {
            Facing::Down
        } else {
            Facing::Up
        }
    } else {
        Facing::Side
    };
    player.0.aim = offset.normalize_or_zero();
    if let Some(sheet) = sprites {
        let base = base_index(player.0.facing);
        let flipped = matches!(player.0.facing, Facing::Side) && offset.x < 0.0;
        // Only touch the sprite when the facing pair changed: `animate`
        // owns the walk frame's parity between toggles.
        let pair_changed = player.0.facing != prev_facing
            || player.2.flip_x != flipped;
        if pair_changed {
            player.2.image = sheet.image.clone();
            player.2.flip_x = flipped;
            if let Some(atlas) = &mut player.2.texture_atlas {
                atlas.index = base;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::camera::RenderTargetInfo;
    use bevy::window::WindowResolution;
    use std::time::Duration;

    /// World with a 1s-old clock, the given keys held, and one player at the origin.
    fn test_world(pressed_keys: &[KeyCode]) -> (World, Entity) {
        let mut world = World::default();

        let mut time = Time::<()>::default();
        time.advance_by(Duration::from_secs(1));
        world.insert_resource(time);

        let mut keys = ButtonInput::<KeyCode>::default();
        for key in pressed_keys {
            keys.press(*key);
        }
        world.insert_resource(keys);

        let player = world.spawn((Player, Transform::default())).id();
        (world, player)
    }

    fn run_movement(world: &mut World) {
        let mut schedule = Schedule::default();
        schedule.add_systems(movement);
        schedule.run(world);
    }

    /// A 4×4 wall ring (like `world::tests::border_grid`): walls on every
    /// edge, a 2×2-tile interior. The player starts dead center.
    fn walled_world(pressed_keys: &[KeyCode]) -> (World, Entity) {
        let (mut world, player) = test_world(pressed_keys);
        let (w, h) = (4u32, 4u32);
        let ring: Vec<(u32, u32)> = (0..w)
            .flat_map(|c| [(c, 0), (c, h - 1)])
            .chain((1..h - 1).flat_map(|r| [(0, r), (w - 1, r)]))
            .collect();
        world.insert_resource(crate::world::CollisionGrid::new(w, h, ring));
        (world, player)
    }

    /// World with an 800x600 window, an identity camera, a cursor at the
    /// given logical position, and one player at the origin.
    fn aim_world(cursor_pos: Option<Vec2>) -> (World, Entity) {
        let mut world = World::default();
        world.init_resource::<Time>();

        let mut window = Window {
            resolution: WindowResolution::new(800, 600),
            ..default()
        };
        window.set_cursor_position(cursor_pos);
        world.spawn(window);

        // Fake what `camera_update` normally does per frame: register the
        // render target so `viewport_to_world_2d` resolves headlessly.
        let camera = world
            .spawn((Camera2d, GlobalTransform::default()))
            .id();
        world.get_mut::<Camera>(camera).unwrap().computed.target_info =
            Some(RenderTargetInfo {
                physical_size: UVec2::new(800, 600),
                scale_factor: 1.0,
            });
        world.init_resource::<ButtonInput<KeyCode>>();
        let player = world
            .spawn((
                Player,
                PlayerFacing::default(),
                Transform::default(),
                Sprite::from_atlas_image(
                    Handle::<Image>::default(),
                    TextureAtlas { layout: Handle::default(), index: 0 },
                ),
            ))
            .id();
        (world, player)
    }

    fn run_aim(world: &mut World) {
        let mut schedule = Schedule::default();
        schedule.add_systems(update_facing);
        schedule.run(world);
    }

    #[test]
    fn cursor_below_faces_down() {
        let (mut world, player) = aim_world(Some(Vec2::new(400.0, 500.0)));
        run_aim(&mut world);
        assert_eq!(world.get::<PlayerFacing>(player).unwrap().facing, Facing::Down);
    }

    #[test]
    fn cursor_above_faces_up() {
        let (mut world, player) = aim_world(Some(Vec2::new(400.0, 100.0)));
        run_aim(&mut world);
        assert_eq!(world.get::<PlayerFacing>(player).unwrap().facing, Facing::Up);
    }

    #[test]
    fn cursor_right_faces_side() {
        let (mut world, player) = aim_world(Some(Vec2::new(600.0, 300.0)));
        run_aim(&mut world);
        assert_eq!(world.get::<PlayerFacing>(player).unwrap().facing, Facing::Side);
    }

    #[test]
    fn cursor_left_faces_side() {
        let (mut world, player) = aim_world(Some(Vec2::new(200.0, 300.0)));
        run_aim(&mut world);
        assert_eq!(world.get::<PlayerFacing>(player).unwrap().facing, Facing::Side);
    }

    #[test]
    fn upper_right_diagonal_never_faces_down() {
        // Near-45° top-right cursor: vertical tie-break must pick Up.
        let (mut world, player) = aim_world(Some(Vec2::new(500.0, 150.0)));
        run_aim(&mut world);
        assert_eq!(world.get::<PlayerFacing>(player).unwrap().facing, Facing::Up);
    }

    #[test]
    fn exact_diagonal_tie_breaks_to_vertical() {
        // World offset (100, 100): exact tie, vertical branch wins.
        let (mut world, player) = aim_world(Some(Vec2::new(500.0, 200.0)));
        run_aim(&mut world);
        assert_eq!(world.get::<PlayerFacing>(player).unwrap().facing, Facing::Up);
    }

    #[test]
    fn no_cursor_keeps_facing() {
        let (mut world, player) = aim_world(None);
        world.get_mut::<PlayerFacing>(player).unwrap().facing = Facing::Up;
        run_aim(&mut world);
        assert_eq!(world.get::<PlayerFacing>(player).unwrap().facing, Facing::Up);
    }

    /// Distinct dummy atlas handles for sprite-swap assertions.
    fn insert_sprites(world: &mut World) {
        world.init_resource::<Assets<Image>>();
        world.init_resource::<Assets<TextureAtlasLayout>>();
        let sheet = {
            let mut images = world.resource_mut::<Assets<Image>>();
            PlayerSheet { image: images.add(Image::default()) }
        };
        world.insert_resource(sheet);
    }

    #[test]
    fn cursor_left_flips_the_side_sprite() {
        let (mut world, player) = aim_world(Some(Vec2::new(200.0, 300.0)));
        insert_sprites(&mut world);
        run_aim(&mut world);
        let sprite = world.get::<Sprite>(player).unwrap();
        assert!(sprite.flip_x);
    }

    #[test]
    fn cursor_right_keeps_side_sprite_unflipped() {
        let (mut world, player) = aim_world(Some(Vec2::new(600.0, 300.0)));
        insert_sprites(&mut world);
        run_aim(&mut world);
        let sprite = world.get::<Sprite>(player).unwrap();
        assert!(!sprite.flip_x);
    }

    #[test]
    fn cursor_up_swaps_to_the_up_image() {
        let (mut world, player) = aim_world(Some(Vec2::new(400.0, 100.0)));
        insert_sprites(&mut world);
        run_aim(&mut world);
        let sprite = world.get::<Sprite>(player).unwrap();
        assert_eq!(sprite.texture_atlas.as_ref().unwrap().index, base_index(Facing::Up));
    }

    #[test]
    fn cursor_below_swaps_to_the_down_image() {
        let (mut world, player) = aim_world(Some(Vec2::new(400.0, 500.0)));
        insert_sprites(&mut world);
        run_aim(&mut world);
        let sprite = world.get::<Sprite>(player).unwrap();
        assert_eq!(sprite.texture_atlas.as_ref().unwrap().index, base_index(Facing::Down));
    }

    #[test]
    fn base_index_maps_facings_to_sheet_cells() {
        assert_eq!(base_index(Facing::Down), 0);
        assert_eq!(base_index(Facing::Up), 2);
        assert_eq!(base_index(Facing::Side), 4);
    }

    /// World with a stopped clock, the given keys held, and one player at
    /// the origin facing Down with `WalkTimer`/`FireFlash` ready.
    fn animate_world(pressed_keys: &[KeyCode]) -> (World, Entity) {
        let mut world = World::default();
        world.insert_resource(Time::<()>::default());

        let mut keys = ButtonInput::<KeyCode>::default();
        for key in pressed_keys {
            keys.press(*key);
        }
        world.insert_resource(keys);

        let player = world
            .spawn((
                Player,
                PlayerFacing::default(),
                FireFlash::default(),
                WalkTimer(Timer::from_seconds(WALK_FRAME_SECS, TimerMode::Repeating)),
                Sprite::from_atlas_image(
                    Handle::<Image>::default(),
                    TextureAtlas { layout: Handle::default(), index: 0 },
                ),
            ))
            .id();
        (world, player)
    }

    fn run_animate(world: &mut World) {
        let mut schedule = Schedule::default();
        schedule.add_systems(animate);
        schedule.run(world);
    }

    fn atlas_index(world: &World, player: Entity) -> usize {
        world.get::<Sprite>(player).unwrap().texture_atlas.as_ref().unwrap().index
    }

    #[test]
    fn fresh_player_shows_frame_zero() {
        let (mut world, player) = animate_world(&[]);
        run_animate(&mut world);
        assert_eq!(atlas_index(&world, player), base_index(Facing::Down));
    }

    #[test]
    fn walk_frames_alternate_while_moving() {
        let (mut world, player) = animate_world(&[KeyCode::KeyD]);
        world
            .resource_mut::<Time<()>>()
            .advance_by(Duration::from_secs_f32(WALK_FRAME_SECS));
        run_animate(&mut world);
        assert_eq!(atlas_index(&world, player), base_index(Facing::Down) + 1);

        world
            .resource_mut::<Time<()>>()
            .advance_by(Duration::from_secs_f32(WALK_FRAME_SECS));
        run_animate(&mut world);
        assert_eq!(atlas_index(&world, player), base_index(Facing::Down));
    }

    #[test]
    fn stops_animating_when_keys_released() {
        let (mut world, player) = animate_world(&[KeyCode::KeyD]);
        world
            .resource_mut::<Time<()>>()
            .advance_by(Duration::from_secs_f32(WALK_FRAME_SECS));
        run_animate(&mut world);
        assert_eq!(atlas_index(&world, player), base_index(Facing::Down) + 1);

        world.resource_mut::<ButtonInput<KeyCode>>().release(KeyCode::KeyD);
        run_animate(&mut world);
        assert_eq!(atlas_index(&world, player), base_index(Facing::Down));
    }

    #[test]
    fn flash_secs_is_shorter_than_a_walk_frame() {
        // Real flash behavior asserted in shoot.rs `firing_starts_the_flash`.
        assert!(FLASH_SECS < WALK_FRAME_SECS && FLASH_SECS > 0.0);
    }

    #[test]
    fn flash_clears_while_walking() {
        let (mut world, player) = animate_world(&[KeyCode::KeyD]);
        world.get_mut::<FireFlash>(player).unwrap().remaining = FLASH_SECS;

        world
            .resource_mut::<Time<()>>()
            .advance_by(Duration::from_secs_f32(WALK_FRAME_SECS));
        run_animate(&mut world);

        let sprite = world.get::<Sprite>(player).unwrap();
        assert_eq!(sprite.color, Color::WHITE);
        assert_eq!(atlas_index(&world, player), base_index(Facing::Down) + 1);
    }

    #[test]
    fn flashing_tints_the_sprite() {
        let (mut world, player) = animate_world(&[]);
        world.get_mut::<FireFlash>(player).unwrap().remaining = FLASH_SECS;
        run_animate(&mut world);
        assert_ne!(world.get::<Sprite>(player).unwrap().color, Color::WHITE);
    }

    #[test]
    fn walk_survives_facing_updates() {
        // Steady state, ~12 frames at 60fps: update_facing runs every
        // frame; only the walk toggle may change the frame.
        let (mut world, player) = aim_world(Some(Vec2::new(400.0, 500.0)));
        insert_sprites(&mut world);
        world
            .entity_mut(player)
            .insert((
                FireFlash::default(),
                WalkTimer(Timer::from_seconds(WALK_FRAME_SECS, TimerMode::Repeating)),
            ));
        world.resource_mut::<ButtonInput<KeyCode>>().press(KeyCode::KeyD);

        let mut schedule = Schedule::default();
        schedule.add_systems((update_facing, animate).chain());
        for _ in 0..13 {
            world
                .resource_mut::<Time<()>>()
                .advance_by(Duration::from_secs_f32(1.0 / 60.0));
            schedule.run(&mut world);
        }
        assert_eq!(atlas_index(&world, player), base_index(Facing::Down) + 1);
    }

    #[test]
    fn flip_x_survives_frame_swap() {
        let (mut world, player) = aim_world(Some(Vec2::new(200.0, 300.0)));
        insert_sprites(&mut world);
        world
            .entity_mut(player)
            .insert((
                FireFlash::default(),
                WalkTimer(Timer::from_seconds(WALK_FRAME_SECS, TimerMode::Repeating)),
            ));
        world.resource_mut::<ButtonInput<KeyCode>>().press(KeyCode::KeyD);

        // Real chain: facing update first, then the walk tick.
        let mut schedule = Schedule::default();
        schedule.add_systems((update_facing, animate).chain());
        world
            .resource_mut::<Time<()>>()
            .advance_by(Duration::from_secs_f32(WALK_FRAME_SECS));
        schedule.run(&mut world);

        let sprite = world.get::<Sprite>(player).unwrap();
        assert!(sprite.flip_x);
        assert_eq!(atlas_index(&world, player), base_index(Facing::Side) + 1);
    }

    #[test]
    fn moves_right_one_speed_per_second_when_d_pressed() {
        let (mut world, player) = test_world(&[KeyCode::KeyD]);
        run_movement(&mut world);
        assert_eq!(world.get::<Transform>(player).unwrap().translation.x, SPEED);
    }

    #[test]
    fn stays_put_with_no_input() {
        let (mut world, player) = test_world(&[]);
        run_movement(&mut world);
        assert_eq!(
            world.get::<Transform>(player).unwrap().translation,
            Vec3::ZERO
        );
    }

    /// The inner wall face is one tile (96 px) from the center; the
    /// player's edge stops just shy of face - RADIUS.
    fn wall_face_x() -> f32 {
        crate::world::TILE_WORLD - RADIUS
    }

    #[test]
    fn player_stops_at_the_wall() {
        let (mut world, player) = walled_world(&[KeyCode::KeyD]);
        for _ in 0..30 {
            run_movement(&mut world);
        }
        let x = world.get::<Transform>(player).unwrap().translation.x;
        // Stops at the face, never past it, within the 1 px step
        // granularity of wall sliding.
        assert!(x <= wall_face_x() + 0.01 && x >= wall_face_x() - 1.0, "x was {x}");
    }

    #[test]
    fn player_slides_along_the_wall_diagonally() {
        let (mut world, player) = walled_world(&[KeyCode::KeyD, KeyCode::KeyW]);
        for _ in 0..30 {
            run_movement(&mut world);
        }
        let t = world.get::<Transform>(player).unwrap().translation;
        assert!(
            t.x <= wall_face_x() + 0.01 && t.x >= wall_face_x() - 1.0,
            "x was {}",
            t.x
        );
        assert!(
            t.y <= wall_face_x() + 0.01 && t.y >= wall_face_x() - 1.0,
            "y should also reach the top wall face, was {}",
            t.y
        );
    }

    #[test]
    fn player_moves_when_no_map_is_loaded() {
        // No CollisionGrid resource: behavior unchanged from before maps.
        let (mut world, player) = test_world(&[KeyCode::KeyD]);
        run_movement(&mut world);
        assert_eq!(world.get::<Transform>(player).unwrap().translation.x, SPEED);
    }
}
