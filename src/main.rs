use bevy::{
    dev_tools::fps_overlay::{FpsOverlayConfig, FpsOverlayPlugin, FrameTimeGraphConfig},
    gltf::Gltf,
    input::{
        gamepad::{Gamepad, GamepadAxis, GamepadButton},
        mouse::AccumulatedMouseMotion,
    },
    prelude::*,
    text::FontSize,
    window::{CursorGrabMode, CursorOptions, PresentMode, PrimaryWindow},
};

#[derive(Component, Clone, Default, Reflect)]
#[reflect(Component)]
struct MyModel;

#[derive(Component)]
struct PendingGltf(Handle<Gltf>);

// ---------- Player / character state ----------

#[derive(Component)]
struct Player;

#[derive(Component)]
struct PlayerCamera;

#[derive(Component, Default)]
struct PlayerVelocity(Vec3);

#[derive(Component, Default)]
struct Grounded(bool);

#[derive(Component, Clone, Copy, PartialEq, Eq, Debug, Default)]
enum PlayerState {
    #[default]
    Idle,
    Walking,
    Running,
    Jumping,
    Falling,
}

#[derive(Resource, Default)]
struct MouseLook {
    yaw: f32,
    pitch: f32,
}

const MOVE_SPEED_WALK: f32 = 3.5;
const MOVE_SPEED_RUN: f32 = 7.0;
const JUMP_VELOCITY: f32 = 6.0;
const GRAVITY: f32 = -18.0;
const MOUSE_SENSITIVITY: f32 = 0.0025;
const GAMEPAD_LOOK_SPEED: f32 = 2.5; // radians/sec at full stick deflection
const GAMEPAD_DEADZONE: f32 = 0.15;
const EYE_HEIGHT: f32 = 1.7;
const GROUND_Y: f32 = 0.0;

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
                    font_size: FontSize::Px(32.0),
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
        .init_resource::<MouseLook>()
        .add_systems(Startup, (setup_environment, spawn_model, spawn_player, grab_cursor, spawn_debug_ui_text))
        .add_systems(
            Update,
            (
                resolve_gltf,
                toggle_cursor_grab,
                mouse_look,
                player_movement,
                update_player_state,
            )
                .chain(),
        )
        .run();
}

fn setup_environment(mut commands: Commands) {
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

// Player is a separate entity from the camera: the player entity holds
// position + yaw (turning left/right), the camera is a child that only
// handles pitch (looking up/down). This is the standard FPS setup.
fn spawn_player(mut commands: Commands) {
    commands
        .spawn((
            Player,
            PlayerState::default(),
            PlayerVelocity::default(),
            Grounded(true),
            Transform::from_xyz(0.0, GROUND_Y, 5.0),
            Visibility::default(),
        ))
        .with_children(|parent| {
            parent.spawn((
                PlayerCamera,
                Camera3d::default(),
                Transform::from_xyz(0.0, EYE_HEIGHT, 0.0),
            ));
        });
}

fn grab_cursor(mut cursor_options: Query<&mut CursorOptions, With<PrimaryWindow>>) {
    if let Ok(mut cursor) = cursor_options.single_mut() {
        cursor.grab_mode = CursorGrabMode::Locked;
        cursor.visible = false;
    }
}

// Temporary diagnostic: proves whether bevy_ui renders at all in this project,
// independent of FpsOverlayPlugin. Big red text, dead center, impossible to miss.
fn spawn_debug_ui_text(mut commands: Commands) {
    commands.spawn((
        Text::new("TEST UI"),
        TextFont {
            font_size: FontSize::Px(80.0),
            ..default()
        },
        TextColor(Color::srgb(1.0, 0.0, 0.0)),
        Node {
            position_type: PositionType::Absolute,
            top: Val::Px(200.0),
            left: Val::Px(200.0),
            ..default()
        },
        GlobalZIndex(i32::MAX),
    ));
}

fn toggle_cursor_grab(
    keys: Res<ButtonInput<KeyCode>>,
    mut cursor_options: Query<&mut CursorOptions, With<PrimaryWindow>>,
) {
    if keys.just_pressed(KeyCode::Escape) {
        if let Ok(mut cursor) = cursor_options.single_mut() {
            let locked = cursor.grab_mode == CursorGrabMode::Locked;
            cursor.grab_mode = if locked {
                CursorGrabMode::None
            } else {
                CursorGrabMode::Locked
            };
            cursor.visible = locked;
        }
    }
}

// Mouse X rotates the player body (yaw), mouse Y rotates only the camera (pitch).
fn mouse_look(
    mouse_motion: Res<AccumulatedMouseMotion>,
    time: Res<Time>,
    gamepads: Query<&Gamepad>,
    mut look: ResMut<MouseLook>,
    mut player_q: Query<&mut Transform, (With<Player>, Without<PlayerCamera>)>,
    mut camera_q: Query<&mut Transform, With<PlayerCamera>>,
    cursor_options: Query<&CursorOptions, With<PrimaryWindow>>,
) {
    // Mouse look only applies while the cursor is actually grabbed.
    if let Ok(cursor) = cursor_options.single() {
        if cursor.grab_mode != CursorGrabMode::None {
            let delta = mouse_motion.delta;
            look.yaw -= delta.x * MOUSE_SENSITIVITY;
            look.pitch -= delta.y * MOUSE_SENSITIVITY;
        }
    }

    // Gamepad right stick look, works regardless of cursor/mouse state.
    for gamepad in &gamepads {
        let x = gamepad.get(GamepadAxis::RightStickX).unwrap_or(0.0);
        let y = gamepad.get(GamepadAxis::RightStickY).unwrap_or(0.0);
        let x = if x.abs() > GAMEPAD_DEADZONE { x } else { 0.0 };
        let y = if y.abs() > GAMEPAD_DEADZONE { y } else { 0.0 };
        look.yaw -= x * GAMEPAD_LOOK_SPEED * time.delta_secs();
        look.pitch += y * GAMEPAD_LOOK_SPEED * time.delta_secs();
    }

    look.pitch = look.pitch.clamp(-1.54, 1.54); // ~88 degrees

    if let Ok(mut player_tf) = player_q.single_mut() {
        player_tf.rotation = Quat::from_rotation_y(look.yaw);
    }
    if let Ok(mut cam_tf) = camera_q.single_mut() {
        cam_tf.rotation = Quat::from_rotation_x(look.pitch);
    }
}

fn player_movement(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    gamepads: Query<&Gamepad>,
    mut query: Query<(&mut Transform, &mut PlayerVelocity, &mut Grounded), With<Player>>,
) {
    let Ok((mut transform, mut velocity, mut grounded)) = query.single_mut() else {
        return;
    };
    let dt = time.delta_secs();

    // Horizontal input relative to where the player is facing.
    let forward = transform.forward();
    let right = transform.right();
    let mut wish_dir = Vec3::ZERO;
    if keys.pressed(KeyCode::KeyW) {
        wish_dir += *forward;
    }
    if keys.pressed(KeyCode::KeyS) {
        wish_dir -= *forward;
    }
    if keys.pressed(KeyCode::KeyD) {
        wish_dir += *right;
    }
    if keys.pressed(KeyCode::KeyA) {
        wish_dir -= *right;
    }

    let mut running = keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight);
    let mut jump_pressed = keys.just_pressed(KeyCode::Space);

    // Gamepad: left stick for movement, South to jump, East to run.
    for gamepad in &gamepads {
        let x = gamepad.get(GamepadAxis::LeftStickX).unwrap_or(0.0);
        let y = gamepad.get(GamepadAxis::LeftStickY).unwrap_or(0.0);
        let x = if x.abs() > GAMEPAD_DEADZONE { x } else { 0.0 };
        let y = if y.abs() > GAMEPAD_DEADZONE { y } else { 0.0 };
        wish_dir += *forward * y;
        wish_dir += *right * x;

        if gamepad.pressed(GamepadButton::East) {
            running = true;
        }
        if gamepad.just_pressed(GamepadButton::South) {
            jump_pressed = true;
        }
    }

    wish_dir.y = 0.0;
    wish_dir = wish_dir.normalize_or_zero();

    let speed = if running { MOVE_SPEED_RUN } else { MOVE_SPEED_WALK };

    velocity.0.x = wish_dir.x * speed;
    velocity.0.z = wish_dir.z * speed;

    if grounded.0 && jump_pressed {
        velocity.0.y = JUMP_VELOCITY;
        grounded.0 = false;
    }

    // Simple gravity, no physics crate required.
    velocity.0.y += GRAVITY * dt;

    transform.translation += velocity.0 * dt;

    if transform.translation.y <= GROUND_Y {
        transform.translation.y = GROUND_Y;
        velocity.0.y = 0.0;
        grounded.0 = true;
    }
}

fn update_player_state(
    keys: Res<ButtonInput<KeyCode>>,
    gamepads: Query<&Gamepad>,
    mut query: Query<(&PlayerVelocity, &Grounded, &mut PlayerState), With<Player>>,
) {
    let Ok((velocity, grounded, mut state)) = query.single_mut() else {
        return;
    };
    let horizontal_speed = Vec2::new(velocity.0.x, velocity.0.z).length();
    let mut running = keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight);
    for gamepad in &gamepads {
        if gamepad.pressed(GamepadButton::East) {
            running = true;
        }
    }

    let new_state = if !grounded.0 {
        if velocity.0.y > 0.0 {
            PlayerState::Jumping
        } else {
            PlayerState::Falling
        }
    } else if horizontal_speed > 0.1 {
        if running {
            PlayerState::Running
        } else {
            PlayerState::Walking
        }
    } else {
        PlayerState::Idle
    };

    if *state != new_state {
        // This is where you'd swap animations / play sounds on transition.
        *state = new_state;
    }
}

// ---------- glTF model loading (fixed) ----------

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
        let Some(scene_handle) = gltf.scenes.first() else {
            continue;
        };

        commands
            .entity(entity)
            .remove::<PendingGltf>()
            .insert(WorldAssetRoot(scene_handle.clone()));
    }
}
