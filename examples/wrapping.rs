//! Demonstrates word wrapping: lines wider than the text's `max_width` wrap
//! at the last whitespace that fits.
//!
//! The same text is drawn three times, each over a dark box as wide as its
//! `max_width`:
//! - As sprite text (`ImageFontSpriteText`) with the example image font. Its
//!   long word is broken between characters (`LongWordWrap::Break`, the
//!   default).
//! - As pre-rendered text (`ImageFontPreRenderedText`) with the example image
//!   font. Its long word is kept whole and extends past the box
//!   (`LongWordWrap::Overflow`).
//! - As sprite text with a `BMFont` font, whose `max_width` is that of the
//!   text at the font's own size.

#![expect(
    clippy::mod_module_files,
    reason = "if present as common.rs, cargo thinks it's an example binary"
)]

use bevy::prelude::*;
use bevy::sprite::Anchor;
use bevy_asset_loader::prelude::AssetCollectionWorld as _;
use bevy_image_font::atlas_sprites::ImageFontSpriteText;
use bevy_image_font::rendered::ImageFontPreRenderedText;
use bevy_image_font::{ImageFontPlugin, ImageFontText, LongWordWrap};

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

/// The text wrapped in each box. Its last word is wider than a box.
const TEXT: &str = "Sphinx of black quartz, judge my vow! The five boxing wizards jump \
                    quickly. Supercalifragilisticexpialidocious";

/// The `max_width` of each text, and the width of the box drawn behind it.
const MAX_WIDTH: f32 = 300.0;

/// The height of the box drawn behind each text.
const BOX_HEIGHT: f32 = 400.0;

/// The top of each text and its box.
const TOP: f32 = 200.0;

/// Spawns the three wrapped texts side by side, each anchored at its top-left
/// corner, over a box as wide as its `max_width`.
fn setup(mut commands: Commands, assets: Res<DemoAssets>) {
    commands.spawn(Camera2d);

    for left in [-600.0, -150.0, 300.0] {
        commands.spawn((
            Sprite::from_color(Color::srgb(0.1, 0.1, 0.1), Vec2::new(MAX_WIDTH, BOX_HEIGHT)),
            Anchor::TOP_LEFT,
            Transform::from_translation(Vec3::new(left, TOP, -1.0)),
        ));
    }

    commands.spawn((
        ImageFontSpriteText::default()
            .anchor(Anchor::TOP_LEFT)
            .color(RAINBOW[0]),
        ImageFontText::default()
            .text(format!("Atlased sprites, Break\n\n{TEXT}"))
            .font(assets.example.clone())
            .font_height(24.0)
            .max_width(MAX_WIDTH),
        Transform::from_translation(Vec3::new(-600., TOP, 0.)),
    ));

    commands.spawn((
        ImageFontPreRenderedText::default().color(RAINBOW[3]),
        ImageFontText::default()
            .text(format!("Rendered sprite, Overflow\n\n{TEXT}"))
            .font(assets.example.clone())
            .font_height(24.0)
            .max_width(MAX_WIDTH)
            .long_word_wrap(LongWordWrap::Overflow),
        Anchor::TOP_LEFT,
        Transform::from_translation(Vec3::new(-150., TOP, 0.)),
    ));

    commands.spawn((
        ImageFontSpriteText::default()
            .anchor(Anchor::TOP_LEFT)
            .color(RAINBOW[4]),
        ImageFontText::default()
            .text(format!("BMFont\n\n{TEXT}"))
            .font(assets.bmf_txt.clone())
            .max_width(MAX_WIDTH),
        Transform::from_translation(Vec3::new(300., TOP, 0.)),
    ));
}
