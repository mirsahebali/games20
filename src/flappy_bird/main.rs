#![allow(dead_code)]
#![allow(unused)]

use games20::multi_assets::{self, AssetBarrier, AsyncLoadingState};

use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use bevy::{
    image::{ImageAddressMode, ImageFormatSetting, ImageLoaderSettings, ImageSamplerDescriptor},
    math::Affine2,
    prelude::*,
    tasks::AsyncComputeTaskPool,
    window::CursorOptions,
};

const WINDOW_WIDTH: f32 = 400.0;
const ASPECT_RATIO: f32 = 9.0 / 16.0;
const WINDOW_HEIGHT: f32 = WINDOW_WIDTH * (1.0 / ASPECT_RATIO);
const FRAME_SPEED: f32 = 0.15;
const GRAVITY: f32 = -90.8;

#[derive(Debug, Component)]
struct Position {
    x: f32,
    y: f32,
}

impl Position {
    fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }
}

#[derive(Component)]
struct BackgroundBuildings;

#[derive(Resource)]
struct AssetHandles {
    background: Handle<Image>,
    pipe: Handle<Image>,
}

#[derive(Resource)]
struct BackgroundTextureLoaded(bool);

#[derive(Component)]
struct Bird;

#[derive(Component, Debug)]
struct BirdIndex(u8);

#[derive(Component)]
struct Pipe(u8, bool);

#[derive(Resource)]
struct CurrentBirdSequence(u8);

#[derive(Resource)]
struct CurrentFrameTimer(Duration);
fn main() {
    App::new().add_plugins(FlappyBirdPlugin).run();
}
fn load_assets(asset_server: Res<AssetServer>, mut commands: Commands) {
    let (barrier, guard) = multi_assets::AssetBarrier::new();

    let background_texture: Handle<Image> = asset_server.load_acquire(
        "flappy-bird-assets/sprites/background-night.png",
        guard.clone(),
    );

    let pipe_texture: Handle<Image> =
        asset_server.load_acquire("flappy-bird-assets/sprites/pipe-red.png", guard.clone());

    commands.insert_resource(AssetHandles {
        background: background_texture,
        pipe: pipe_texture,
    });

    let future = barrier.wait_async();

    commands.insert_resource(barrier);

    let loading_state = Arc::new(AtomicBool::new(false));

    commands.insert_resource(AsyncLoadingState(loading_state.clone()));

    AsyncComputeTaskPool::get()
        .spawn(async move {
            future.await;

            loading_state.store(true, Ordering::Release);
        })
        .detach();
}

fn setup_game(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    images: Res<Assets<Image>>,
    assets: Res<AssetHandles>,
) {
    let bird_texture_sequence: [Handle<Image>; 3] = [
        asset_server.load("flappy-bird-assets/sprites/redbird-upflap.png"),
        asset_server.load("flappy-bird-assets/sprites/redbird-midflap.png"),
        asset_server.load("flappy-bird-assets/sprites/redbird-downflap.png"),
    ];

    let bird_sprite_sequence: [Sprite; 3] = bird_texture_sequence.map(Sprite::from_image);

    commands.spawn((
        Camera2d,
        Transform::default().looking_at(Vec3::ZERO, Vec3::Y),
    ));

    let mut idx = 0;
    bird_sprite_sequence.map(|sprite| {
        let mut visible = if idx == 0 {
            Visibility::Visible
        } else {
            Visibility::Hidden
        };

        commands.spawn((
            Bird,
            sprite.clone(),
            BirdIndex(idx as u8),
            Visibility::Visible,
            Transform::from_xyz(-WINDOW_WIDTH / 4.0, 0.0, 0.0),
        ));

        idx += 1;
    });

    let bg_sprite = Sprite::from(assets.background.clone());

    commands.spawn((
        BackgroundBuildings,
        bg_sprite.clone(),
        Transform {
            translation: vec3(0.0, 0.0, -10.0),
            scale: vec3(0.0, 2.0, 0.0),
            ..Default::default()
        },
    ));

    let pipe_sprite =
        Sprite::from_image(asset_server.load("flappy-bird-assets/sprites/pipe-green.png"));

    let pipe_width = 10;

    for idx in (0..3) {
        commands.spawn((
            Pipe(idx, false),
            pipe_sprite.clone(),
            Transform::from_xyz(0.0, -WINDOW_HEIGHT / 2.0, 5.0),
        ));
    }
}

fn handle_input(
    mut commands: Commands,
    keys: Res<ButtonInput<KeyCode>>,
    mut exit: MessageWriter<AppExit>,
    query: Query<&mut Transform, With<Bird>>,
) {
    if keys.pressed(KeyCode::Escape) {
        exit.write(AppExit::Success);
        return;
    }

    if keys.just_pressed(KeyCode::Space) {
        for mut transform in query {
            *transform = Transform::from_translation(transform.translation + vec3(0.0, 20.0, 0.0));
        }
    }
}

fn animate_bird(
    time: Res<Time>,
    mut current_bird_sequence: ResMut<CurrentBirdSequence>,
    mut current_frame_timer: ResMut<CurrentFrameTimer>,
    query: Query<(&BirdIndex, &mut Visibility, &mut Transform), With<Bird>>,
) {
    let dt = time.delta();
    current_frame_timer.0 += dt;

    if current_frame_timer.0.as_secs_f32() > FRAME_SPEED {
        current_bird_sequence.0 = (current_bird_sequence.0 + 1) % 3;
        current_frame_timer.0 = Duration::ZERO;
    }

    for (bird_idx, mut visible, mut transform) in query {
        if current_bird_sequence.0 == bird_idx.0 {
            *visible = Visibility::Visible;
        } else {
            *visible = Visibility::Hidden;
        }

        transform.translation += vec3(0.0, dt.as_secs_f32() * GRAVITY, 0.0);
    }
}

fn check_and_load_second_background(
    time: Res<Time>,
    mut meshes: ResMut<Assets<Mesh>>,
    images: Res<Assets<Image>>,

    asset_handles: Res<AssetHandles>,
    mut background_texture_loaded: ResMut<BackgroundTextureLoaded>,

    query: Query<&mut Transform, With<BackgroundBuildings>>,
    mut commands: Commands,
) {
    let bg_width = get_image_width(&images, &asset_handles.background);
    let bg_height = get_image_height(&images, &asset_handles.background);

    let bg_sprite = Sprite::from(asset_handles.background.clone());

    if !background_texture_loaded.0 {
        commands.spawn((
            BackgroundBuildings,
            bg_sprite,
            Transform {
                translation: vec3(WINDOW_WIDTH, 0.0, -10.0),
                scale: vec3(
                    WINDOW_WIDTH / bg_width.unwrap() as f32,
                    WINDOW_HEIGHT / bg_height.unwrap() as f32,
                    1.0,
                ),
                ..Default::default()
            },
        ));
        background_texture_loaded.0 = true;
    }
}

fn animate_bg(
    time: Res<Time>,
    images: Res<Assets<Image>>,
    asset_handles: Res<AssetHandles>,
    query: Query<&mut Transform, With<BackgroundBuildings>>,
) {
    let bg_width = get_image_width(&images, &asset_handles.background);
    let bg_height = get_image_height(&images, &asset_handles.background);
    for mut transform in query {
        if transform.translation.x <= -WINDOW_WIDTH {
            *transform = Transform {
                translation: vec3(WINDOW_WIDTH - 1.0, 0.0, -10.0),
                scale: vec3(
                    WINDOW_WIDTH / bg_width.unwrap() as f32,
                    WINDOW_HEIGHT / bg_height.unwrap() as f32,
                    1.0,
                ),
                ..Default::default()
            };
        }
        *transform = Transform {
            translation: transform.translation - vec3(time.delta_secs() + 1.0, 0.0, 0.0),
            scale: vec3(
                WINDOW_WIDTH / bg_width.unwrap() as f32,
                WINDOW_HEIGHT / bg_height.unwrap() as f32,
                1.0,
            ),
            ..Default::default()
        };
    }
}

pub struct FlappyBirdPlugin;

impl Plugin for FlappyBirdPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: "flappy_bird".to_string(),
                resolution: (WINDOW_WIDTH as u32, WINDOW_HEIGHT as u32).into(),
                ..Default::default()
            }),
            primary_cursor_options: Some(CursorOptions::default()),
            exit_condition: bevy::window::ExitCondition::OnPrimaryClosed,
            close_when_requested: true,
        }))
        .insert_resource(CurrentBirdSequence(0))
        .insert_resource(CurrentFrameTimer(Duration::ZERO))
        .insert_resource(BackgroundTextureLoaded(false))
        .add_systems(PreStartup, load_assets)
        .add_systems(Startup, setup_game)
        .add_systems(
            Update,
            (
                handle_input,
                check_and_load_second_background,
                animate_bg,
                animate_bird,
            )
                .chain(),
        );
    }
}

fn get_image_width(images: &Res<Assets<Image>>, image_handle: &Handle<Image>) -> Option<u32> {
    let img_handle = images.get(image_handle);
    img_handle.map(|img_handle1| img_handle.unwrap().width())
}

fn get_image_height(images: &Res<Assets<Image>>, image_handle: &Handle<Image>) -> Option<u32> {
    let img_handle = images.get(image_handle);
    img_handle.map(|img_handle1| img_handle.unwrap().height())
}
