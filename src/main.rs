use bevy::{
    dev_tools::fps_overlay::{FpsOverlayConfig, FpsOverlayPlugin, FrameTimeGraphConfig},
    gltf::Gltf,
    prelude::*,
    text::FontSize,
    window::PresentMode,
};

#[derive(Component, Clone, Default, Reflect)]
#[reflect(Component)]
struct MyModel;

#[derive(Component)]
struct PendingGltf(Handle<Gltf>);

fn main() {
    App::new()
        .add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                present_mode: PresentMode::AutoNoVsync,
                ..default()
            }),
            ..default()
        }))
        .add_plugins(FpsOverlayPlugin {
            config: FpsOverlayConfig {
                text_config: TextFont {
                    font_size: FontSize::Px(10.0),
                    ..default()
                },
                text_color: Color::srgb(0.0, 1.0, 0.0),
                refresh_interval: std::time::Duration::from_millis(100),
                enabled: true,
                frame_time_graph_config: FrameTimeGraphConfig {
                    enabled: true,
                    min_fps: 30.0,
                    target_fps: 144.0,
                },
            },
        })
        .register_type::<MyModel>()
        .add_systems(Startup, (setup_environment, spawn_model))
        .add_systems(Update, resolve_gltf)
        .run();
}

fn setup_environment(mut commands: Commands) {
    commands.spawn((
        Camera3d::default(),
        Transform::from_xyz(4.0, 3.0, 6.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));

    commands.spawn(AmbientLight {
        color: Color::srgb(0.1, 0.1, 0.1),
        brightness: 300.0,
        affects_lightmapped_meshes: true,
    });

    commands.spawn((
        DirectionalLight {
            illuminance: 15000.0,
            shadow_maps_enabled: true,
            ..default()
        },
        Transform::from_xyz(2.0, 5.0, 3.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
}

fn spawn_model(mut commands: Commands, asset_server: Res<AssetServer>) {
    commands.spawn((
        MyModel,
        PendingGltf(asset_server.load("platform.glb")),
        Transform::from_xyz(0.0, 0.0, 0.0),
        Visibility::default(),
    ));
}

fn resolve_gltf(
    mut commands: Commands,
    query: Query<(Entity, &PendingGltf)>,
    gltf_assets: Res<Assets<Gltf>>,
) {
    for (entity, pending) in &query {
        let Some(gltf) = gltf_assets.get(&pending.0) else {
            continue;
        };
        let Some(world_handle) = gltf.scenes.first() else {
            continue;
        };

        commands
            .entity(entity)
            .remove::<PendingGltf>()
            .insert(WorldAssetRoot(world_handle.clone()));
    }
}
