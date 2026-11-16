use bevy::prelude::*;
use bevy::window::WindowPlugin;
use bevy_ecs_tiled::prelude::*;

mod player;
mod shoot;
mod enemies;
mod config;
mod world;

fn main() {
    App::new()
        .add_plugins(DefaultPlugins.set(ImagePlugin::default_nearest()).set(WindowPlugin {
            primary_window: Some(Window {
                title: "Aftermath".into(),
                ..default()
            }),
            ..default()
        }))
        .add_plugins(TiledPlugin::default())
        .add_systems(Startup, (setup, config::startup, world::setup).chain())
        .add_systems(Update, (enemies::spawn_enemies.run_if(config::when_spawn_enemies), enemies::chase, enemies::shove_player, enemies::animate).chain())
        .add_systems(Update, (shoot::cool_down, shoot::shoot.run_if(config::when_shooting)).chain())
        .add_systems(Update, (shoot::move_bullets, shoot::despawn_offscreen, shoot::collide))
        .add_systems(Update, player::movement)
        .add_systems(Update, (player::update_facing, player::animate).chain())
        .add_systems(Update, world::follow_camera)
        .run();
}

fn setup(mut commands: Commands, assets: Res<AssetServer>, mut atlas_layouts: ResMut<Assets<TextureAtlasLayout>>) {
    let player_image = assets.load("sprites/robot.png");
    let player_layout =
        atlas_layouts.add(TextureAtlasLayout::from_grid(UVec2::splat(16), 6, 1, None, None));
    let rat_image = assets.load("sprites/rat.png");
    let rat_layout =
        atlas_layouts.add(TextureAtlasLayout::from_grid(UVec2::new(71, 58), 4, 4, None, None));
    commands.spawn(Camera2d);
    commands.insert_resource(player::PlayerSheet {
        image: player_image.clone(),
    });
    commands.insert_resource(enemies::RatSheet {
        image: rat_image.clone(),
        layout: rat_layout.clone(),
    });
    commands.spawn((
        player::Player,
        shoot::ShotCooldown { remaining: 0.0 },
        player::PlayerFacing::default(),
        player::FireFlash { remaining: 0.0 },
        player::WalkTimer(Timer::from_seconds(player::WALK_FRAME_SECS, TimerMode::Repeating)),
        Sprite::from_atlas_image(player_image, TextureAtlas { layout: player_layout, index: 0 }),
        Transform::from_scale(Vec3::splat(6.0)),
    ));
}
