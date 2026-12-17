use bevy::prelude::*;

use crate::player::{Player, RADIUS as PLAYER_RADIUS};
/// Marker for a hostile enemy.
#[derive(Component)]
pub struct Enemy;

/// The rat's chase speed in pixels per second.
pub const RAT_SPEED: f32 = 100.0;

/// Collision radius: half the rat's body width.
pub const RADIUS: f32 = 15.0;

/// Seconds between enemy spawns.
pub const SPAWN_INTERVAL: f32 = 2.0;

/// Seconds each lope frame shows.
pub const ANIM_FRAME_SECS: f32 = 0.125;

/// How far from the player new enemies appear.
pub const SPAWN_DISTANCE: f32 = 500.0;

/// Contact shove speed in pixels per second, applied per frame of contact.
pub const CONTACT_SPEED: f32 = 400.0;

/// Marks which way the rat sprite faces; the sheet pre-draws both side
/// rows, so left and right get their own variants (no flip_x).
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Facing {
    #[default]
    Down,
    Up,
    SideLeft,
    SideRight,
}

/// The rat's current facing, kept pointed along its direction of travel.
#[derive(Component, Default)]
pub struct RatFacing {
    pub facing: Facing,
}

/// First cell of a facing's 4-frame row on the sheet (4×4 grid, rows
/// top-to-bottom: front, side-left, side-right, back).
pub fn base_index(facing: Facing) -> usize {
    match facing {
        Facing::Down => 0,
        Facing::SideLeft => 4,
        Facing::SideRight => 8,
        Facing::Up => 12,
    }
}

/// The rat's spritesheet image and its 4×4 grid layout.
#[derive(Resource)]
pub struct RatSheet {
    pub image: Handle<Image>,
    pub layout: Handle<TextureAtlasLayout>,
}

/// Moves every `Enemy` toward the player at `RAT_SPEED`, keeping each
/// rat's facing pointed along its direction of travel (dominant axis;
/// vertical wins ties, matching the player's facing rule). With a loaded
/// arena map, rats stop at walls and slide along them.
pub fn chase(
    time: Res<Time>,
    grid: Option<Res<crate::world::CollisionGrid>>,
    player: Single<&Transform, (With<Player>, Without<Enemy>)>,
    mut enemies: Query<(&mut Transform, &mut RatFacing), With<Enemy>>,
) {
    let player_pos = player.translation;
    for (mut transform, mut facing) in &mut enemies {
        let offset = player_pos - transform.translation;
        let direction = offset.xy().normalize_or_zero();
        if let Some(grid) = &grid {
            crate::world::move_axis(grid, &mut transform.translation, direction.x * RAT_SPEED * time.delta_secs(), RADIUS, true);
            crate::world::move_axis(grid, &mut transform.translation, direction.y * RAT_SPEED * time.delta_secs(), RADIUS, false);
        } else {
            transform.translation += direction.extend(0.0) * RAT_SPEED * time.delta_secs();
        }
        if direction != Vec2::ZERO {
            facing.facing = if offset.y.abs() >= offset.x.abs() {
                if offset.y < 0.0 {
                    Facing::Down
                } else {
                    Facing::Up
                }
            } else if offset.x < 0.0 {
                Facing::SideLeft
            } else {
                Facing::SideRight
            };
        }
    }
}

/// Repeats over the rat's 4-frame lope cycle.
#[derive(Component, Deref, DerefMut)]
pub struct WalkTimer(pub Timer);

/// Ticks each rat's lope cycle and picks its atlas frame: the facing's
/// row plus the elapsed position in the cycle, recomputed every frame so
/// a facing swap keeps the cycle position and the index never leaves the
/// facing's row.
pub fn animate(
    time: Res<Time>,
    mut rats: Query<(&RatFacing, &mut WalkTimer, &mut Sprite), With<Enemy>>,
) {
    for (facing, mut timer, mut sprite) in &mut rats {
        timer.tick(time.delta());
        if let Some(atlas) = &mut sprite.texture_atlas {
            atlas.index = base_index(facing.facing)
                + (timer.elapsed_secs() / ANIM_FRAME_SECS) as usize % 4;
        }
    }
}

/// Shoves the player away from any enemy in contact with them, at
/// `CONTACT_SPEED` per frame of contact so overlap keeps resolving.
/// With a loaded arena map, the shove cannot push the player into walls.
pub fn shove_player(
    time: Res<Time>,
    grid: Option<Res<crate::world::CollisionGrid>>,
    mut player: Single<&mut Transform, (With<Player>, Without<Enemy>)>,
    enemies: Query<&Transform, With<Enemy>>,
) {
    for enemy_pos in &enemies {
        let offset = player.translation.xy() - enemy_pos.translation.xy();
        if offset.length() < PLAYER_RADIUS + RADIUS {
            let direction = offset.normalize_or_zero();
            if let Some(grid) = &grid {
                crate::world::move_axis(
                    grid,
                    &mut player.translation,
                    direction.x * CONTACT_SPEED * time.delta_secs(),
                    PLAYER_RADIUS,
                    true,
                );
                crate::world::move_axis(
                    grid,
                    &mut player.translation,
                    direction.y * CONTACT_SPEED * time.delta_secs(),
                    PLAYER_RADIUS,
                    false,
                );
            } else {
                player.translation += direction.extend(0.0) * CONTACT_SPEED * time.delta_secs();
            }
        }
    }
}

/// Spawns one enemy every `SPAWN_INTERVAL` at `SPAWN_DISTANCE` from the
/// player, ring-style so spawn points vary without an RNG dependency.
/// The golden-angle ring offset around the player, pulled out of walls
/// when a collision grid is loaded. Bounded: even a degenerate all-solid
/// map (bad tmx) must not hang the spawn system.
fn ring_offset(player_pos: Vec2, grid: Option<&crate::world::CollisionGrid>, spawn_index: &mut u32) -> Vec2 {
    // Golden-angle ring keeps consecutive spawns spread apart.
    let angle = (*spawn_index % 64) as f32 * 2.399963;
    *spawn_index += 1;
    let mut offset = Vec2::from_angle(angle) * SPAWN_DISTANCE;
    if let Some(grid) = grid {
        let mut point = player_pos + offset;
        // The cap covers walking every tile once.
        let cap = (grid.w() + grid.h()) as usize;
        for _ in 0..=cap {
            if !grid.blocked(point, RADIUS) || point == player_pos {
                break;
            }
            point -= (point - player_pos).normalize_or_zero() * crate::world::TILE_WORLD;
        }
        offset = point - player_pos;
    }
    offset
}

pub fn spawn_enemies(
    time: Res<Time>,
    mut points: Option<ResMut<crate::world::SpawnPoints>>,
    grid: Option<Res<crate::world::CollisionGrid>>,
    player: Single<&Transform, With<Player>>,
    sprites: Option<Res<RatSheet>>,
    mut commands: Commands,
    mut accumulator: Local<f32>,
    mut spawn_index: Local<u32>,
) {
    *accumulator += time.delta_secs();
    if *accumulator < SPAWN_INTERVAL {
        return;
    }
    *accumulator -= SPAWN_INTERVAL;

    // With map spawn points, round-robin through them and decrement the
    // chosen point's budget; all budgets spent means no spawn. Without
    // them, the golden-angle ring around the player stays.
    let spawn_pos: Vec2 = if let Some(points) = points.as_mut() {
        if points.spawns.is_empty() {
            player.translation.xy() + ring_offset(player.translation.xy(), grid.as_deref(), &mut spawn_index)
        } else {
        let n = points.spawns.len() as u32;
        let mut chosen = None;
        for step in 0..n {
            let i = (*spawn_index + step) % n;
            if points.spawns[i as usize].remaining > 0 {
                chosen = Some(i);
                break;
            }
        }
        let Some(i) = chosen else {
            return;
        };
        *spawn_index = (i + 1) % n;
        let point = &mut points.spawns[i as usize];
        point.remaining -= 1;
        point.pos
        }
    } else {
        player.translation.xy() + ring_offset(player.translation.xy(), grid.as_deref(), &mut spawn_index)
    };
    let entity = commands
        .spawn((
            Enemy,
            RatFacing::default(),
            WalkTimer(Timer::from_seconds(ANIM_FRAME_SECS * 4.0, TimerMode::Repeating)),
            Transform::from_translation(spawn_pos.extend(0.0)),
        ))
        .id();
    // A missing sheet (no asset yet) spawns an invisible rat rather than
    // panicking; the sheet-less headless tests rely on that.
    if let Some(sheet) = sprites {
        commands.entity(entity).insert(Sprite::from_atlas_image(
            sheet.image.clone(),
            TextureAtlas {
                layout: sheet.layout.clone(),
                index: 0,
            },
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    /// World with a 1s-old clock, one player at the origin, and one enemy
    /// at `pos`.
    fn chase_world(pos: Vec2) -> (World, Entity) {
        let mut world = World::default();

        let mut time = Time::<()>::default();
        time.advance_by(Duration::from_secs(1));
        world.insert_resource(time);

        world.spawn((Player, Transform::default()));
        let enemy = world
            .spawn((Enemy, RatFacing::default(), Transform::from_translation(pos.extend(0.0))))
            .id();
        (world, enemy)
    }

    fn run(world: &mut World, mark_from_schedule: fn(&mut Schedule)) {
        let mut schedule = Schedule::default();
        mark_from_schedule(&mut schedule);
        schedule.run(world);
    }

    fn add_chase(schedule: &mut Schedule) {
        schedule.add_systems(chase);
    }

    /// A 4×4 wall ring plus one interior solid tile at grid (1,2),
    /// which spans world x∈[-96,0), y∈[0,96).
    fn ring_grid() -> crate::world::CollisionGrid {
        let (w, h) = (4u32, 4u32);
        let ring: Vec<(u32, u32)> = (0..w)
            .flat_map(|c| [(c, 0), (c, h - 1)])
            .chain((1..h - 1).flat_map(|r| [(0, r), (w - 1, r)]))
            .collect();
        crate::world::CollisionGrid::new(w, h, ring.into_iter().chain([(1, 2)]))
    }

    #[test]
    fn chasing_rat_stops_at_the_wall() {
        let mut world = World::default();
        let mut time = Time::<()>::default();
        time.advance_by(Duration::from_secs_f32(1.0 / 60.0));
        world.insert_resource(time);
        world.insert_resource(ring_grid());
        // Player above the interior wall tile, rat below it: the straight
        // chase path is blocked by the tile's bottom face at y = 0.
        world.spawn((Player, Transform::from_translation(Vec3::new(-48.0, 48.0, 0.0))));
        let enemy = world
            .spawn((
                Enemy,
                RatFacing::default(),
                Transform::from_translation(Vec3::new(-48.0, -48.0, 0.0)),
            ))
            .id();

        let mut schedule = Schedule::default();
        schedule.add_systems(chase);
        for _ in 0..120 {
            schedule.run(&mut world);
        }

        let t = world.get::<Transform>(enemy).unwrap().translation;
        // Rat's top edge never crosses the wall face; x holds its line.
        assert!(t.y + RADIUS <= 0.01, "rat y was {}", t.y);
        assert!((t.x - -48.0).abs() < 0.01, "rat x drifted to {}", t.x);
    }

    #[test]
    fn rat_spawn_point_inside_a_wall_shifts_toward_the_player() {
        let mut world = World::default();
        let mut time = Time::<()>::default();
        time.advance_by(Duration::from_secs_f32(SPAWN_INTERVAL));
        world.insert_resource(time);
        world.insert_resource(crate::world::CollisionGrid::new(4, 4, ring_only()));
        world.spawn((Player, Transform::default()));

        let mut schedule = Schedule::default();
        schedule.add_systems(spawn_enemies);
        schedule.run(&mut world);

        // Every ring point (500 px out) is outside this tiny test arena;
        // the spawn must have been pulled toward the player to a free spot.
        let rat = world
            .query_filtered::<&Transform, With<Enemy>>()
            .single(&world)
            .unwrap()
            .translation;
        let grid = world.resource::<crate::world::CollisionGrid>();
        assert!(!grid.blocked(rat.truncate(), RADIUS), "rat spawned at {rat}");
        assert!(rat.x < SPAWN_DISTANCE, "spawn not pulled toward player: {rat}");
    }

    fn ring_only() -> Vec<(u32, u32)> {
        let (w, h) = (4u32, 4u32);
        (0..w)
            .flat_map(|c| [(c, 0), (c, h - 1)])
            .chain((1..h - 1).flat_map(|r| [(0, r), (w - 1, r)]))
            .collect()
    }

    #[test]
    fn shove_never_pushes_the_player_into_a_wall() {
        let mut world = World::default();
        world.insert_resource(Time::<()>::default());
        world.insert_resource(crate::world::CollisionGrid::new(4, 4, ring_only()));
        // Player beside the right wall face (96), rat overlapping from inside.
        world.spawn((Player, Transform::from_translation(Vec3::new(40.0, 0.0, 0.0))));
        world.spawn((Enemy, Transform::from_translation(Vec3::new(0.0, 0.0, 0.0))));

        let mut schedule = Schedule::default();
        schedule.add_systems(shove_player);
        schedule.run(&mut world);

        let translation = world
            .query_filtered::<&Transform, With<Player>>()
            .single(&world)
            .unwrap()
            .translation;
        // Shove direction is +X into the wall: the player must not move.
        assert!(translation.abs_diff_eq(Vec3::new(40.0, 0.0, 0.0), 0.01));
    }

    #[test]
    fn enemy_steps_enemy_speed_toward_player() {
        let (mut world, enemy) = chase_world(Vec2::new(400.0, 300.0));
        run(&mut world, add_chase);
        let direction = -Vec3::new(400.0, 300.0, 0.0).normalize();
        let expected = Vec3::new(400.0, 300.0, 0.0) + direction * RAT_SPEED;
        let translation = world.get::<Transform>(enemy).unwrap().translation;
        assert!(translation.abs_diff_eq(expected, 0.01));
    }

    #[test]
    fn enemies_stay_put_without_a_player() {
        let mut world = World::default();
        world.insert_resource(Time::<()>::default());
        let enemy = world
            .spawn((Enemy, Transform::from_translation(Vec3::X)))
            .id();

        run(&mut world, add_chase);
        assert_eq!(world.get::<Transform>(enemy).unwrap().translation, Vec3::X);
    }

    #[test]
    fn chase_left_of_player_faces_side_left() {
        // Direction (-400, -300): x dominant, x < 0 -> SideLeft.
        let (mut world, enemy) = chase_world(Vec2::new(400.0, 300.0));
        run(&mut world, add_chase);
        assert_eq!(world.get::<RatFacing>(enemy).unwrap().facing, Facing::SideLeft);
    }

    #[test]
    fn facing_tie_prefers_vertical() {
        // Exact (-300, -300) diagonal: vertical branch wins, like the player.
        let (mut world, enemy) = chase_world(Vec2::new(300.0, 300.0));
        run(&mut world, add_chase);
        assert_eq!(world.get::<RatFacing>(enemy).unwrap().facing, Facing::Down);
    }

    #[test]
    fn chase_up_faces_up() {
        // Direction (-100, 400): y dominant, y > 0 (world Y up) -> Up.
        let (mut world, enemy) = chase_world(Vec2::new(100.0, -400.0));
        run(&mut world, add_chase);
        assert_eq!(world.get::<RatFacing>(enemy).unwrap().facing, Facing::Up);
    }

    #[test]
    fn zero_direction_keeps_facing() {
        // Rat already on the player: no direction, facing untouched.
        let (mut world, enemy) = chase_world(Vec2::ZERO);
        world.get_mut::<RatFacing>(enemy).unwrap().facing = Facing::SideLeft;
        run(&mut world, add_chase);
        assert_eq!(world.get::<RatFacing>(enemy).unwrap().facing, Facing::SideLeft);
    }

    #[test]
    fn base_index_maps_facings_to_rows() {
        assert_eq!(base_index(Facing::Down), 0);
        assert_eq!(base_index(Facing::SideLeft), 4);
        assert_eq!(base_index(Facing::SideRight), 8);
        assert_eq!(base_index(Facing::Up), 12);
    }

    /// World with a stopped clock and one rat ready to animate.
    fn animate_world() -> (World, Entity) {
        let mut world = World::default();
        world.insert_resource(Time::<()>::default());
        let enemy = world
            .spawn((
                Enemy,
                RatFacing::default(),
                WalkTimer(Timer::from_seconds(ANIM_FRAME_SECS * 4.0, TimerMode::Repeating)),
                Sprite::from_atlas_image(
                    Handle::<Image>::default(),
                    TextureAtlas { layout: Handle::default(), index: 0 },
                ),
            ))
            .id();
        (world, enemy)
    }

    fn run_animate(world: &mut World) {
        let mut schedule = Schedule::default();
        schedule.add_systems(animate);
        schedule.run(world);
    }

    fn rat_atlas_index(world: &World, enemy: Entity) -> usize {
        world.get::<Sprite>(enemy).unwrap().texture_atlas.as_ref().unwrap().index
    }

    #[test]
    fn fresh_rat_shows_frame_zero() {
        let (mut world, enemy) = animate_world();
        run_animate(&mut world);
        assert_eq!(rat_atlas_index(&world, enemy), 0);
    }

    #[test]
    fn walk_frames_advance_and_wrap() {
        let (mut world, enemy) = animate_world();
        world
            .resource_mut::<Time<()>>()
            .advance_by(Duration::from_secs_f32(ANIM_FRAME_SECS));
        run_animate(&mut world);
        assert_eq!(rat_atlas_index(&world, enemy), base_index(Facing::Down) + 1);

        // ¾ cycle more lands exactly on the cycle boundary: frame 0.
        world
            .resource_mut::<Time<()>>()
            .advance_by(Duration::from_secs_f32(ANIM_FRAME_SECS * 3.0));
        run_animate(&mut world);
        assert_eq!(rat_atlas_index(&world, enemy), base_index(Facing::Down));
    }

    #[test]
    fn animation_wraps_within_the_row() {
        // 1.3s is 10+ frames: the index must stay inside the Down row.
        let (mut world, enemy) = animate_world();
        world
            .resource_mut::<Time<()>>()
            .advance_by(Duration::from_secs_f32(1.3));
        run_animate(&mut world);
        let index = rat_atlas_index(&world, enemy);
        assert!(index < 4, "index {index} left the Down row");
    }

    #[test]
    fn facing_change_keeps_cycle_position() {
        let (mut world, enemy) = animate_world();
        world
            .resource_mut::<Time<()>>()
            .advance_by(Duration::from_secs_f32(0.2));
        run_animate(&mut world); // 0.2 / 0.125 -> frame 1
        world.get_mut::<RatFacing>(enemy).unwrap().facing = Facing::Up;
        // Zero the delta so this run ticks the timer not at all: only the
        // facing changes.
        world.resource_mut::<Time<()>>().advance_by(Duration::ZERO);
        run_animate(&mut world);
        assert_eq!(rat_atlas_index(&world, enemy), base_index(Facing::Up) + 1);
    }

    #[test]
    fn rats_spawn_from_map_points_until_budgets_run_out() {
        let mut world = World::default();
        world.insert_resource(Time::<()>::default());
        world.spawn((Player, Transform::default()));
        world.insert_resource(crate::world::SpawnPoints {
            spawns: vec![
                crate::world::SpawnPoint { pos: Vec2::new(100.0, 100.0), kind: crate::world::SpawnKind::Rat, remaining: 2 },
                crate::world::SpawnPoint { pos: Vec2::new(300.0, 100.0), kind: crate::world::SpawnKind::Rat, remaining: 1 },
            ],
            player_start: None,
        });

        let mut schedule = Schedule::default();
        schedule.add_systems(spawn_enemies);
        // 2.5s per run: every run is past SPAWN_INTERVAL and spawns (if
        // budget remains). Round-robin: A, B, A, then nothing.
        for _ in 0..4 {
            world
                .resource_mut::<Time<()>>()
                .advance_by(Duration::from_secs_f32(2.5));
            schedule.run(&mut world);
        }

        let positions: Vec<Vec3> = world
            .query_filtered::<&Transform, With<Enemy>>()
            .iter(&world)
            .map(|t| t.translation)
            .collect();
        assert_eq!(positions.len(), 3, "budgets 2+1 must yield 3 rats: {positions:?}");
        assert_eq!(positions.iter().filter(|p| **p == Vec3::new(100.0, 100.0, 0.0)).count(), 2);
        assert_eq!(positions.iter().filter(|p| **p == Vec3::new(300.0, 100.0, 0.0)).count(), 1);
    }

    #[test]
    fn empty_budgets_spawn_nothing() {
        let mut world = World::default();
        world.insert_resource(Time::<()>::default());
        world
            .resource_mut::<Time<()>>()
            .advance_by(Duration::from_secs_f32(SPAWN_INTERVAL));
        world.spawn((Player, Transform::default()));
        world.insert_resource(crate::world::SpawnPoints {
            spawns: vec![crate::world::SpawnPoint {
                pos: Vec2::new(100.0, 100.0),
                kind: crate::world::SpawnKind::Rat,
                remaining: 0,
            }],
            player_start: None,
        });

        let mut schedule = Schedule::default();
        schedule.add_systems(spawn_enemies);
        schedule.run(&mut world);
        assert_eq!(world.query::<&Enemy>().iter(&world).count(), 0);
    }

    #[test]
    fn no_spawn_resource_falls_back_to_the_ring() {
        let mut world = World::default();
        world.insert_resource(Time::<()>::default());
        world
            .resource_mut::<Time<()>>()
            .advance_by(Duration::from_secs_f32(SPAWN_INTERVAL));
        world.spawn((Player, Transform::default()));

        let mut schedule = Schedule::default();
        schedule.add_systems(spawn_enemies);
        schedule.run(&mut world);

        let count = world.query::<&Enemy>().iter(&world).count();
        assert_eq!(count, 1, "fallback ring must keep spawning");
        let pos = world
            .query_filtered::<&Transform, With<Enemy>>()
            .single(&world)
            .unwrap()
            .translation;
        // Golden-angle ring, first spawn at angle 0: SPAWN_DISTANCE on +X.
        assert_eq!(pos, Vec3::new(SPAWN_DISTANCE, 0.0, 0.0));
    }

    #[test]
    fn spawn_points_resource_with_no_points_falls_back_to_the_ring() {
        let mut world = World::default();
        world.insert_resource(Time::<()>::default());
        world
            .resource_mut::<Time<()>>()
            .advance_by(Duration::from_secs_f32(SPAWN_INTERVAL));
        world.spawn((Player, Transform::default()));
        world.insert_resource(crate::world::SpawnPoints {
            spawns: Vec::new(),
            player_start: None,
        });

        let mut schedule = Schedule::default();
        schedule.add_systems(spawn_enemies);
        schedule.run(&mut world);

        // Review Focus: a map without spawn objects must keep the ring.
        let pos = world
            .query_filtered::<&Transform, With<Enemy>>()
            .single(&world)
            .unwrap()
            .translation;
        assert_eq!(pos, Vec3::new(SPAWN_DISTANCE, 0.0, 0.0));
    }

    #[test]
    fn contact_shoves_the_player_away() {
        let mut world = World::default();
        world.insert_resource(Time::<()>::default());
        world
            .resource_mut::<Time<()>>()
            .advance_by(Duration::from_secs(1));
        world.spawn((Player, Transform::default()));
        // 60px apart, within RADIUS_PLAYER + RADIUS_ENEMY = 65.
        world.spawn((Enemy, Transform::from_translation(Vec3::X * 60.0)));

        let mut schedule = Schedule::default();
        schedule.add_systems(shove_player);
        schedule.run(&mut world);

        let translation = world
            .query_filtered::<&Transform, With<Player>>()
            .single(&world)
            .unwrap()
            .translation;
        assert!(translation.abs_diff_eq(Vec3::NEG_X * CONTACT_SPEED, 0.01));
    }

    #[test]
    fn no_contact_leaves_the_player_alone() {
        let mut world = World::default();
        world.insert_resource(Time::<()>::default());
        world
            .resource_mut::<Time<()>>()
            .advance_by(Duration::from_secs(1));
        world.spawn((Player, Transform::default()));
        // 200px apart, well outside the 65px contact sum.
        world.spawn((Enemy, Transform::from_translation(Vec3::X * 200.0)));

        let mut schedule = Schedule::default();
        schedule.add_systems(shove_player);
        schedule.run(&mut world);

        let translation = world
            .query_filtered::<&Transform, With<Player>>()
            .single(&world)
            .unwrap()
            .translation;
        assert_eq!(translation, Vec3::ZERO);
    }

    #[test]
    fn shove_direction_respects_geometry() {
        let mut world = World::default();
        world.insert_resource(Time::<()>::default());
        world
            .resource_mut::<Time<()>>()
            .advance_by(Duration::from_secs(1));
        world.spawn((Player, Transform::default()));
        // Enemy to the right -> player must move left, nowhere else.
        world.spawn((Enemy, Transform::from_translation(Vec3::X * 60.0)));

        let mut schedule = Schedule::default();
        schedule.add_systems(shove_player);
        schedule.run(&mut world);

        let translation = world
            .query_filtered::<&Transform, With<Player>>()
            .single(&world)
            .unwrap()
            .translation;
        assert!(translation.x < 0.0);
        assert_eq!(translation.y, 0.0);
    }

    /// A spawn accumulator ticks down and spawns one enemy per interval.
    #[test]
    fn spawns_an_enemy_after_the_interval() {
        let mut world = World::default();
        world.insert_resource(Time::<()>::default());
        world.spawn((Player, Transform::default()));
        let mut schedule = Schedule::default();
        schedule.add_systems(spawn_enemies);

        // 1s into the 2s interval -> nothing yet.
        world
            .resource_mut::<Time<()>>()
            .advance_by(Duration::from_secs(1));
        schedule.run(&mut world);
        assert_eq!(world.query::<&Enemy>().iter(&world).count(), 0);

        // 1.5s more -> crossed the interval -> one enemy.
        world
            .resource_mut::<Time<()>>()
            .advance_by(Duration::from_millis(1500));
        schedule.run(&mut world);
        assert_eq!(world.query::<&Enemy>().iter(&world).count(), 1);
    }

    #[test]
    fn spawned_enemy_starts_offscreen_around_the_player() {
        let mut world = World::default();
        world.insert_resource(Time::<()>::default());
        world.spawn((Player, Transform::default()));
        let mut schedule = Schedule::default();
        schedule.add_systems(spawn_enemies);
        world
            .resource_mut::<Time<()>>()
            .advance_by(Duration::from_millis((SPAWN_INTERVAL * 1000.0) as u64));
        schedule.run(&mut world);
        let pos = world
            .query::<(Entity, &Transform)>()
            .iter(&world)
            .map(|(_, t)| t.translation.xy())
            .find(|p| !p.abs_diff_eq(Vec2::ZERO, 0.01))
            .unwrap();
        assert!(pos.length() >= SPAWN_DISTANCE);
        assert!(pos.length() <= 800.0); // near the 800px screen half-diagonal
    }

    /// Dummy `RatSheet` so sprite-stamping assertions don't need real art.
    fn insert_rat_sheet(world: &mut World) {
        world.init_resource::<Assets<Image>>();
        world.init_resource::<Assets<TextureAtlasLayout>>();
        let image = world.resource_mut::<Assets<Image>>().add(Image::default());
        let layout = world
            .resource_mut::<Assets<TextureAtlasLayout>>()
            .add(TextureAtlasLayout::from_grid(
                UVec2::new(71, 58),
                4,
                4,
                None,
                None,
            ));
        world.insert_resource(RatSheet { image, layout });
    }

    #[test]
    fn spawned_rat_stamps_the_rat_sheet() {
        let mut world = World::default();
        world.insert_resource(Time::<()>::default());
        world.spawn((Player, Transform::default()));
        insert_rat_sheet(&mut world);
        let mut schedule = Schedule::default();
        schedule.add_systems(spawn_enemies);
        world
            .resource_mut::<Time<()>>()
            .advance_by(Duration::from_millis((SPAWN_INTERVAL * 1000.0) as u64));
        schedule.run(&mut world);

        let sheet_layout = world.resource::<RatSheet>().layout.clone();
        let sprite = world.query::<&Sprite>().single(&world).unwrap();
        let atlas = sprite.texture_atlas.as_ref().unwrap();
        assert_eq!(atlas.index, 0);
        assert_eq!(atlas.layout, sheet_layout);
    }
}
