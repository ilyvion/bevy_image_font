//! Stress test for pre-rendered text that changes every frame.
//!
//! Spawns a grid of `ImageFontPreRenderedText` counters and changes every one
//! of them each frame. Once a second it logs the frame time and FPS, and how
//! many image assets were added, modified and removed in that second.
//!
//! Run it in release mode, with the number of texts as the argument (1000 by
//! default):
//!
//! ```sh
//! cargo run --release --example stress_rendered --features rendered -- 5000
//! ```
//!
//! With `--new-image-each-frame`, every text is rendered into a new image each
//! frame instead of overwriting the one it shows, for comparison: the example
//! clears each sprite's image before the text is rendered, so the old image is
//! dropped and a new one is added.
//!
//! Vsync is off, so the frame time isn't capped by the display's refresh rate.

#![expect(
    clippy::mod_module_files,
    reason = "if present as common.rs, cargo thinks it's an example binary"
)]
#![expect(
    clippy::expect_used,
    reason = "a bad command-line argument should stop the example, and writing to a String \
    can't fail"
)]

use core::fmt::Write as _;
use core::time::Duration;
use std::env;

use bevy::diagnostic::{FrameTimeDiagnosticsPlugin, LogDiagnosticsPlugin};
use bevy::prelude::*;
use bevy::window::PresentMode;
use bevy_asset_loader::prelude::AssetCollectionWorld as _;
use bevy_image_font::rendered::ImageFontPreRenderedText;
use bevy_image_font::{ImageFontPlugin, ImageFontText};

use crate::common::DemoAssets;

mod common;

/// The number of texts spawned when no count is given on the command line.
const DEFAULT_TEXT_COUNT: u32 = 1000;

/// The number of texts per row of the grid.
const COLUMNS: u32 = 40;

/// The distance between the texts of the grid, in pixels.
const CELL_SIZE: Vec2 = Vec2::new(40.0, 16.0);

/// The number of texts to spawn.
#[derive(Resource)]
struct TextCount(u32);

/// A counter text, which shows the frame count plus its offset.
#[derive(Component)]
struct Counter(u32);

/// The image asset events counted since the last report.
#[derive(Resource)]
struct ImageEventCounts {
    /// When to report the counts next.
    timer: Timer,
    /// The number of images added.
    added: usize,
    /// The number of images modified.
    modified: usize,
    /// The number of images removed.
    removed: usize,
}

/// The flag that makes every text render into a new image each frame.
const NEW_IMAGE_EACH_FRAME: &str = "--new-image-each-frame";

fn main() {
    let mut text_count = DEFAULT_TEXT_COUNT;
    let mut new_image_each_frame = false;
    for argument in env::args().skip(1) {
        if argument == NEW_IMAGE_EACH_FRAME {
            new_image_each_frame = true;
        } else {
            text_count = argument.parse().expect(
                "each argument should be the number of texts to spawn or --new-image-each-frame",
            );
        }
    }

    let mut app = App::new();
    if new_image_each_frame {
        app.add_systems(Update, clear_counter_images);
    }
    app.add_plugins((
        DefaultPlugins.set(WindowPlugin {
            primary_window: Some(Window {
                title: format!(
                    "{text_count} pre-rendered texts{}",
                    if new_image_each_frame {
                        ", new image each frame"
                    } else {
                        ""
                    }
                ),
                present_mode: PresentMode::AutoNoVsync,
                ..default()
            }),
            ..default()
        }),
        ImageFontPlugin,
        FrameTimeDiagnosticsPlugin::default(),
        LogDiagnosticsPlugin::default(),
    ));
    app.world_mut().init_collection::<DemoAssets>();
    app.insert_resource(TextCount(text_count))
        .insert_resource(ImageEventCounts {
            timer: Timer::new(Duration::from_secs(1), TimerMode::Repeating),
            added: 0,
            modified: 0,
            removed: 0,
        })
        .insert_resource(ClearColor(Color::srgb(0.2, 0.2, 0.2)))
        .add_systems(Startup, spawn_texts)
        .add_systems(Update, (update_counters, report_image_events))
        .run();
}

/// Spawns the camera, zoomed out to fit the whole grid, and the counter texts.
fn spawn_texts(mut commands: Commands, assets: Res<DemoAssets>, text_count: Res<TextCount>) {
    let rows = text_count.0.div_ceil(COLUMNS);
    #[expect(
        clippy::cast_precision_loss,
        reason = "the magnitude of the numbers we're working on here are too small to lose \
        anything"
    )]
    let grid_size = Vec2::new(COLUMNS as f32, rows as f32) * CELL_SIZE;

    commands.spawn((
        Camera2d,
        Projection::Orthographic(OrthographicProjection {
            scale: (grid_size.y / 700.0).max(1.0),
            ..OrthographicProjection::default_2d()
        }),
    ));

    for index in 0..text_count.0 {
        #[expect(
            clippy::cast_precision_loss,
            reason = "the magnitude of the numbers we're working on here are too small to lose \
            anything"
        )]
        let position = Vec2::new((index % COLUMNS) as f32, -((index / COLUMNS) as f32)) * CELL_SIZE
            - Vec2::new(grid_size.x, -grid_size.y) / 2.0;
        commands.spawn((
            Counter(index),
            ImageFontPreRenderedText::default(),
            ImageFontText::default().font(assets.example.clone()),
            Transform::from_translation(position.round().extend(0.0)),
        ));
    }
}

/// Changes the text of every counter to the frame count plus its offset.
fn update_counters(mut counters: Query<(&Counter, &mut ImageFontText)>, mut frame: Local<u32>) {
    *frame = frame.wrapping_add(1);
    for (counter, mut text) in &mut counters {
        text.text.clear();
        write!(text.text, "{}", frame.wrapping_add(counter.0) % 100_000)
            .expect("writing to a String can't fail");
    }
}

/// Clears the image of every counter's sprite, so its text is rendered into a
/// new image instead of overwriting the one it showed.
fn clear_counter_images(mut sprites: Query<&mut Sprite, With<Counter>>) {
    for mut sprite in &mut sprites {
        sprite.image = Handle::default();
    }
}

/// Counts image asset events, and logs the counts once a second.
fn report_image_events(
    mut events: MessageReader<AssetEvent<Image>>,
    mut counts: ResMut<ImageEventCounts>,
    images: Res<Assets<Image>>,
    time: Res<Time>,
) {
    for event in events.read() {
        match *event {
            AssetEvent::Added { .. } => counts.added += 1,
            AssetEvent::Modified { .. } => counts.modified += 1,
            AssetEvent::Removed { .. } => counts.removed += 1,
            AssetEvent::Unused { .. } | AssetEvent::LoadedWithDependencies { .. } => {}
        }
    }

    if counts.timer.tick(time.delta()).just_finished() {
        info!(
            "images: {} added, {} modified, {} removed in the last second; {} in total",
            counts.added,
            counts.modified,
            counts.removed,
            images.len()
        );
        counts.added = 0;
        counts.modified = 0;
        counts.removed = 0;
    }
}
