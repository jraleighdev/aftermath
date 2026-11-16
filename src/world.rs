//! The tilemap world: arena map spawning, camera follow, and wall
//! collision. See `docs/superpowers/specs/2026-11-15-tilemap-arena-design.md`.

use bevy::prelude::*;

use crate::player::Player;

/// Tile pixel size as authored in Tiled.
pub const TILE_PX: u32 = 16;

/// Sprite scale the whole game renders at.
pub const SCALE: f32 = 6.0;

/// One tile's size in world pixels: `TILE_PX * SCALE`.
pub const TILE_WORLD: f32 = TILE_PX as f32 * SCALE;

/// Name of the Tiled layer whose tiles are solid.
pub const WALLS_LAYER: &str = "walls";

/// Path of the arena map, relative to the assets folder.
pub const MAP_PATH: &str = "maps/arena.tmx";

/// Startup: spawn the arena map centered on the origin, scaled to the
/// sprite scale and pushed one unit behind gameplay sprites.
pub fn setup(mut commands: Commands, asset_server: Res<AssetServer>) {
    let map_handle: Handle<bevy_ecs_tiled::prelude::TiledMapAsset> = asset_server.load(MAP_PATH);
    commands
        .spawn((
            bevy_ecs_tiled::prelude::TiledMap(map_handle),
            bevy_ecs_tilemap::anchor::TilemapAnchor::Center,
            Transform::from_translation(Vec3::new(0.0, 0.0, -1.0)).with_scale(Vec3::splat(SCALE)),
        ))
        .observe(setup_collision);
}

/// Update: park the camera on the player each frame.
pub fn follow_camera(
    mut camera: Single<&mut Transform, With<Camera2d>>,
    player: Single<&Transform, (With<Player>, Without<Camera2d>)>,
) {
    camera.translation = player.translation;
}

/// Solid tiles of the loaded map, in tile coordinates, with the arena
/// centered on the origin. Built once when the map finishes loading.
#[derive(Resource, Debug)]
pub struct CollisionGrid {
    width: u32,
    height: u32,
    /// Row-major solid flags, indexed `[row * width + col]`.
    solid: Vec<bool>,
}

impl CollisionGrid {
    /// Builds a grid from the `(col, row)` positions of solid tiles.
    pub fn new(width: u32, height: u32, solid: impl IntoIterator<Item = (u32, u32)>) -> Self {
        let mut grid = Self { width, height, solid: vec![false; (width * height) as usize] };
        for (col, row) in solid {
            if col < width && row < height {
                grid.solid[row as usize * width as usize + col as usize] = true;
            }
        }
        grid
    }

    /// Arena width in tiles.
    pub fn w(&self) -> u32 {
        self.width
    }

    /// Arena height in tiles.
    pub fn h(&self) -> u32 {
        self.height
    }

    /// World-space size of the arena, per axis.
    fn size_world(&self) -> Vec2 {
        Vec2::new(self.width as f32, self.height as f32) * TILE_WORLD
    }

    /// Whether the world-space box centered at `pos` with half-extent
    /// `half` overlaps any solid tile. Outside the arena counts as solid.
    pub fn blocked(&self, pos: Vec2, half: f32) -> bool {
        let size = self.size_world();
        let min = -size / 2.0;
        let max = size / 2.0;
        // Entirely outside the arena on some axis: beyond the border.
        if pos.x + half <= min.x
            || pos.x - half >= max.x
            || pos.y + half <= min.y
            || pos.y - half >= max.y
        {
            return true;
        }
        // The box is close enough that its tile range is a few cells wide;
        // any cell outside the grid it touches is past the border.
        let lo_x = ((pos.x - half - min.x) / TILE_WORLD).floor() as i64;
        let hi_x = ((pos.x + half - min.x) / TILE_WORLD).floor() as i64;
        let lo_y = ((pos.y - half - min.y) / TILE_WORLD).floor() as i64;
        let hi_y = ((pos.y + half - min.y) / TILE_WORLD).floor() as i64;
        for row in lo_y..=hi_y {
            for col in lo_x..=hi_x {
                if col < 0 || row < 0 || col >= self.width as i64 || row >= self.height as i64 {
                    return true;
                }
                if self.solid[row as usize * self.width as usize + col as usize] {
                    return true;
                }
            }
        }
        false
    }
}

/// Moves `pos` along one axis by `d`, stopping at the last free pixel
/// before a solid tile. Steps in 1 px chunks — small enough that a
/// frame's movement can never tunnel through a wall, and exact enough
/// that movers stop within a pixel of the wall face.
pub fn move_axis(grid: &CollisionGrid, pos: &mut Vec3, d: f32, half: f32, x_axis: bool) {
    // Already overlapping a wall (e.g. the map just finished loading):
    // move freely until out, so no mover can ever be frozen in place.
    let inside = grid.blocked(pos.truncate(), half);
    let mut remaining = d;
    while remaining != 0.0 {
        let chunk = remaining.signum() * remaining.abs().min(1.0);
        let mut candidate = *pos;
        if x_axis {
            candidate.x += chunk;
        } else {
            candidate.y += chunk;
        }
        if !inside && grid.blocked(candidate.truncate(), half) {
            break;
        }
        *pos = candidate;
        remaining -= chunk;
    }
}

/// The `(col, grid_row)` positions of every solid tile on the map's
/// `walls` layer. Grid rows count from the bottom (world Y grows up),
/// Tiled rows from the top.
fn solid_coords(map: &bevy_ecs_tiled::prelude::tiled::Map) -> Vec<(u32, u32)> {
    let (w, h) = (map.width, map.height);
    let mut coords: Vec<(u32, u32)> = Vec::new();
    for layer in map.layers().filter(|layer| layer.name == WALLS_LAYER) {
        let tiles = match layer.layer_type() {
            bevy_ecs_tiled::prelude::tiled::LayerType::Tiles(tiles) => tiles,
            _ => continue,
        };
        for y in 0..h as i32 {
            for x in 0..w as i32 {
                if tiles.get_tile(x, y).is_some() {
                    coords.push((x as u32, h - 1 - y as u32));
                }
            }
        }
    }
    coords
}

/// Map-loaded observer: builds the `CollisionGrid` from the map's
/// `walls` layer. Thin on purpose — the testable logic is in the grid
/// and `solid_coords`.
pub fn setup_collision(
    map_created: On<bevy_ecs_tiled::prelude::TiledEvent<bevy_ecs_tiled::prelude::MapCreated>>,
    assets: Res<Assets<bevy_ecs_tiled::prelude::TiledMapAsset>>,
    mut commands: Commands,
) {
    let Some(map) = map_created.event().map(&assets) else {
        return;
    };
    let coords = solid_coords(map);
    commands.insert_resource(CollisionGrid::new(map.width, map.height, coords));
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

    /// A 4×4 border ring: every edge tile solid, interior free. Spans
    /// 384×384 world px centered on the origin; the 2×2-tile interior is
    /// the smallest that fits a half-50 player box.
    fn border_grid() -> CollisionGrid {
        let (w, h) = (4, 4);
        let ring: Vec<(u32, u32)> = (0..w)
            .flat_map(|c| [(c, 0), (c, h - 1)])
            .chain((1..h - 1).flat_map(|r| [(0, r), (w - 1, r)]))
            .collect();
        CollisionGrid::new(w, h, ring)
    }

    #[test]
    fn border_ring_is_solid_interior_is_not() {
        let g = border_grid();
        let half = 50.0;
        // Left wall face sits at x = -192; a box reaching into it is blocked.
        assert!(g.blocked(Vec2::new(-192.0 + half - 1.0, 0.0), half));
        // Dead center: clear.
        assert!(!g.blocked(Vec2::ZERO, half));
        // Outside the arena counts as solid.
        assert!(g.blocked(Vec2::new(1_000_000.0, 0.0), half));
    }

    #[test]
    fn a_box_touching_one_corner_tile_is_blocked() {
        let g = border_grid();
        // The corner (0,0) spans [-192,-96)x[-192,-96); a box whose edge
        // just dips into it is blocked.
        assert!(g.blocked(Vec2::new(-96.0 - 49.9, -96.0 + 49.9), 50.0));
        // A box fully inside the interior ring gap is not.
        assert!(!g.blocked(Vec2::new(0.0, 0.0), 40.0));
    }

    #[test]
    fn axis_step_stops_at_the_wall_face() {
        let g = border_grid();
        // Wall face at x = 96 (column 2's right edge); half 50.
        let mut pos = Vec3::ZERO;
        move_axis(&g, &mut pos, 300.0, 50.0, true);
        // The box's right edge stops just shy of the face (within 1 px).
        let face = TILE_WORLD;
        let edge = pos.x + 50.0;
        assert!(edge <= face && edge >= face - 1.0, "edge was {edge}, face {face}, x {}, {}", pos.x, edge - (face - 1.0));
        assert_eq!(pos.y, 0.0);
    }

    #[test]
    fn axis_step_moves_freely_in_open_space() {
        let g = border_grid();
        let mut pos = Vec3::ZERO;
        move_axis(&g, &mut pos, -30.0, 40.0, false);
        assert_eq!(pos.y, -30.0);
    }

    #[test]
    fn a_mover_already_inside_a_wall_can_still_move() {
        // E.g. the map finished loading while the player was already
        // overlapping a wall: freezing forever would brick the game.
        let g = border_grid();
        let mut pos = Vec3::new(-150.0, 0.0, 0.0); // inside the left wall column
        assert!(g.blocked(pos.truncate(), 50.0));
        move_axis(&g, &mut pos, 300.0, 50.0, true);
        assert!(pos.x > -150.0, "stuck at x {}", pos.x);
    }

    #[test]
    fn tiled_rows_flip_to_world_rows() {
        // A 3x2 fixture map with wall tiles only at Tiled (0,0) (top-left)
        // and (2,1) (bottom-right). Tiled counts rows from the top; world
        // rows from the bottom — so the tiles must land at grid (0,1) and
        // (2,0). An asymmetric map is the only thing that can catch a
        // flipped conversion.
        let dir = std::env::temp_dir().join("aftermath_tilemap_test");
        std::fs::create_dir_all(dir.join("maps")).unwrap();
        std::fs::create_dir_all(dir.join("sprites")).unwrap();
        std::fs::copy("assets/sprites/tileset.png", dir.join("sprites/tileset.png")).unwrap();
        let tmx = r#"<?xml version="1.0" encoding="UTF-8"?>
<map version="1.10" orientation="orthogonal" width="3" height="2" tilewidth="16" tileheight="16" infinite="0" nextlayerid="2" nextobjectid="1">
 <tileset firstgid="1" name="tileset" tilewidth="16" tileheight="16" tilecount="2" columns="2">
  <image source="../sprites/tileset.png" width="32" height="16"/>
 </tileset>
 <layer id="1" name="walls" width="3" height="2">
  <data encoding="csv">2,0,0,0,0,2</data>
 </layer>
</map>
"#;
        let tmx_path = dir.join("maps/fixture.tmx");
        std::fs::write(&tmx_path, tmx).unwrap();

        let map = bevy_ecs_tiled::prelude::tiled::Loader::new()
            .load_tmx_map(&tmx_path)
            .unwrap();
        let coords = solid_coords(&map);
        assert_eq!(coords, vec![(0, 1), (2, 0)], "flipped rows wrong: {coords:?}");
    }
}
