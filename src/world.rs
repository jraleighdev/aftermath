//! The tilemap world: arena map spawning, camera follow, and (later) wall
//! collision. See `docs/superpowers/specs/2026-11-15-tilemap-arena-design.md`.

use bevy::prelude::*;

use crate::player::Player;

/// Tile pixel size as authored in Tiled.
// allow(dead_code): consumed by Task 3's collision grid.
#[allow(dead_code)]
pub const TILE_PX: u32 = 16;

/// Sprite scale the whole game renders at.
pub const SCALE: f32 = 6.0;

/// One tile's size in world pixels: `TILE_PX * SCALE`.
// allow(dead_code): consumed by Task 3's collision grid.
#[allow(dead_code)]
pub const TILE_WORLD: f32 = TILE_PX as f32 * SCALE;

/// Name of the Tiled layer whose tiles are solid.
// allow(dead_code): consumed by Task 3's collision setup.
#[allow(dead_code)]
pub const WALLS_LAYER: &str = "walls";

/// Path of the arena map, relative to the assets folder.
pub const MAP_PATH: &str = "maps/arena.tmx";

/// Startup: spawn the arena map centered on the origin, scaled to the
/// sprite scale and pushed one unit behind gameplay sprites.
pub fn setup(mut commands: Commands, asset_server: Res<AssetServer>) {
    let map_handle: Handle<bevy_ecs_tiled::prelude::TiledMapAsset> = asset_server.load(MAP_PATH);
    commands.spawn((
        bevy_ecs_tiled::prelude::TiledMap(map_handle),
        bevy_ecs_tilemap::anchor::TilemapAnchor::Center,
        Transform::from_translation(Vec3::new(0.0, 0.0, -1.0)).with_scale(Vec3::splat(SCALE)),
    ));
}

/// Update: park the camera on the player each frame.
pub fn follow_camera(
    mut camera: Single<&mut Transform, With<Camera2d>>,
    player: Single<&Transform, (With<Player>, Without<Camera2d>)>,
) {
    camera.translation = player.translation;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run_follow(world: &mut World) {
        let mut schedule = Schedule::default();
        schedule.add_systems(follow_camera);
        schedule.run(world);
    }

    #[test]
    fn camera_sits_on_the_player() {
        let mut world = World::default();
        let camera = world.spawn(Camera2d).id();
        world.spawn((Player, Transform::from_xyz(100.0, 40.0, 0.0)));
        run_follow(&mut world);
        assert_eq!(
            world.get::<Transform>(camera).unwrap().translation,
            Vec3::new(100.0, 40.0, 0.0)
        );
    }
}
