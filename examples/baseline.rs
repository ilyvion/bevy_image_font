//! Demonstrates baseline anchoring: with `ImageFontText::vertical_anchor` set
//! to `VerticalAnchor::Baseline`, a text's first baseline lies at its
//! position, so texts of different sizes placed at the same height sit on one
//! line.
//!
//! Each row shows a large and a small text in the same `BMFont` font, both
//! anchored on their baseline at the height of the gray line, the large text
//! ending and the small text starting at the middle of the window:
//! - Sprite text (`ImageFontSpriteText`).
//! - Pre-rendered text (`ImageFontPreRenderedText`).

#![expect(
    clippy::mod_module_files,
    reason = "if present as common.rs, cargo thinks it's an example binary"
)]

use bevy::prelude::*;
use bevy::sprite::Anchor;
use bevy_asset_loader::prelude::AssetCollectionWorld as _;
use bevy_image_font::atlas_sprites::ImageFontSpriteText;
use bevy_image_font::rendered::ImageFontPreRenderedText;
use bevy_image_font::{ImageFontPlugin, ImageFontText, VerticalAnchor};

use crate::common::{DemoAssets, RAINBOW, asset_plugin};

mod common;

pub(crate) fn main() {
    let mut app = App::new();
    app.add_plugins((
        DefaultPlugins
            .set(ImagePlugin::default_nearest())
            .set(asset_plugin()),
        ImageFontPlugin,
    ));
    app.world_mut().init_collection::<DemoAssets>();
    app.add_systems(Startup, setup)
        .insert_resource(ClearColor(Color::srgb(0.2, 0.2, 0.2)))
        .run();
}

/// The text drawn at [`LARGE_FONT_HEIGHT`].
const LARGE_TEXT: &str = "Big type, ";

/// The text drawn at [`SMALL_FONT_HEIGHT`].
const SMALL_TEXT: &str = "and small type, on one baseline.";

/// The font height of [`LARGE_TEXT`], twice the font's line height.
const LARGE_FONT_HEIGHT: f32 = 72.0;

/// The font height of [`SMALL_TEXT`], the font's line height.
const SMALL_FONT_HEIGHT: f32 = 36.0;

/// The height of the baseline of the sprite text row.
const SPRITE_ROW_BASELINE: f32 = 120.0;

/// The height of the baseline of the pre-rendered text row.
const PRE_RENDERED_ROW_BASELINE: f32 = -120.0;

/// Spawns a row of baseline-anchored sprite text and a row of
/// baseline-anchored pre-rendered text.
///
/// Only the horizontal part of the texts' anchors positions them; their
/// baselines lie at their translation.
fn setup(mut commands: Commands, assets: Res<DemoAssets>) {
    commands.spawn(Camera2d);

    let text = |text: &str, font_height: f32| {
        ImageFontText::default()
            .text(text)
            .font(assets.bmf_txt.clone())
            .font_height(font_height)
            .vertical_anchor(VerticalAnchor::Baseline)
    };
    let at_baseline = |y: f32| Transform::from_translation(Vec3::new(0.0, y, 0.0));

    spawn_row_decorations(
        &mut commands,
        &assets,
        "ImageFontSpriteText",
        SPRITE_ROW_BASELINE,
    );
    commands.spawn((
        text(LARGE_TEXT, LARGE_FONT_HEIGHT),
        ImageFontSpriteText::default()
            .anchor(Anchor::CENTER_RIGHT)
            .color(RAINBOW[0]),
        at_baseline(SPRITE_ROW_BASELINE),
    ));
    commands.spawn((
        text(SMALL_TEXT, SMALL_FONT_HEIGHT),
        ImageFontSpriteText::default()
            .anchor(Anchor::CENTER_LEFT)
            .color(RAINBOW[2]),
        at_baseline(SPRITE_ROW_BASELINE),
    ));

    spawn_row_decorations(
        &mut commands,
        &assets,
        "ImageFontPreRenderedText",
        PRE_RENDERED_ROW_BASELINE,
    );
    commands.spawn((
        text(LARGE_TEXT, LARGE_FONT_HEIGHT),
        ImageFontPreRenderedText::default().color(RAINBOW[3]),
        Anchor::CENTER_RIGHT,
        at_baseline(PRE_RENDERED_ROW_BASELINE),
    ));
    commands.spawn((
        text(SMALL_TEXT, SMALL_FONT_HEIGHT),
        ImageFontPreRenderedText::default().color(RAINBOW[5]),
        Anchor::CENTER_LEFT,
        at_baseline(PRE_RENDERED_ROW_BASELINE),
    ));
}

/// Spawns a row's heading, `name`, and a gray line just below its baseline at
/// `baseline_y`.
fn spawn_row_decorations(
    commands: &mut Commands,
    assets: &DemoAssets,
    name: &str,
    baseline_y: f32,
) {
    commands.spawn((
        ImageFontSpriteText::default()
            .anchor(Anchor::BOTTOM_CENTER)
            .color(Color::WHITE),
        ImageFontText::default()
            .text(name)
            .font(assets.example.clone())
            .font_height(24.0),
        Transform::from_translation(Vec3::new(0.0, baseline_y + 90.0, 0.0)),
    ));

    commands.spawn((
        Sprite::from_color(Color::srgb(0.5, 0.5, 0.5), Vec2::new(1000.0, 1.0)),
        Anchor::TOP_CENTER,
        Transform::from_translation(Vec3::new(0.0, baseline_y, -1.0)),
    ));
}
