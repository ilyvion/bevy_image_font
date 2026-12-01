//! Demonstrates justification: `ImageFontText::justify` places each line of a
//! multi-line text against the left edge of its widest line, centered within
//! it, or against its right edge.
//!
//! Each column justifies its texts one way, named above it, and anchors them by
//! their top center, so the anchor centers each block of lines while
//! justification places the lines within it:
//! - Sprite text (`ImageFontSpriteText`) with the example image font, split
//!   into lines by newlines.
//! - Pre-rendered text (`ImageFontPreRenderedText`) with the example image
//!   font, split into lines by newlines.
//! - Sprite text with a `BMFont` font, wrapped at a `max_width`. Its lines are
//!   justified within the widest wrapped line.

#![expect(
    clippy::mod_module_files,
    reason = "if present as common.rs, cargo thinks it's an example binary"
)]

use bevy::prelude::*;
use bevy::sprite::Anchor;
use bevy_asset_loader::prelude::AssetCollectionWorld as _;
use bevy_image_font::atlas_sprites::ImageFontSpriteText;
use bevy_image_font::rendered::ImageFontPreRenderedText;
use bevy_image_font::{ImageFontPlugin, ImageFontText, TextJustify};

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

/// The text split into lines by newlines.
const LINES: &str = "Sphinx of\nblack quartz,\njudge my vow!";

/// The text wrapped at [`MAX_WIDTH`].
const PARAGRAPH: &str = "The five boxing wizards jump quickly. How vexingly quick daft \
                         zebras jump!";

/// The `max_width` of the wrapped text.
const MAX_WIDTH: f32 = 300.0;

/// The distance between the centers of the columns.
const COLUMN_SPACING: f32 = 400.0;

/// Spawns one column of texts for each justification, each column headed by
/// its name.
fn setup(mut commands: Commands, assets: Res<DemoAssets>) {
    commands.spawn(Camera2d);

    let justifications = [
        ("TextJustify::Left", TextJustify::Left),
        ("TextJustify::Center", TextJustify::Center),
        ("TextJustify::Right", TextJustify::Right),
    ];

    for (column, (name, justify)) in justifications.into_iter().enumerate() {
        #[expect(clippy::cast_precision_loss, reason = "the column index is tiny")]
        let x = (column as f32 - 1.0) * COLUMN_SPACING;

        commands.spawn((
            ImageFontSpriteText::default()
                .anchor(Anchor::TOP_CENTER)
                .color(Color::WHITE),
            ImageFontText::default()
                .text(name)
                .font(assets.example.clone())
                .font_height(24.0),
            Transform::from_translation(Vec3::new(x, 320.0, 0.0)),
        ));

        commands.spawn((
            ImageFontSpriteText::default()
                .anchor(Anchor::TOP_CENTER)
                .color(RAINBOW[0]),
            ImageFontText::default()
                .text(LINES)
                .font(assets.example.clone())
                .font_height(24.0)
                .justify(justify),
            Transform::from_translation(Vec3::new(x, 250.0, 0.0)),
        ));

        commands.spawn((
            ImageFontPreRenderedText::default().color(RAINBOW[3]),
            ImageFontText::default()
                .text(LINES)
                .font(assets.example.clone())
                .font_height(24.0)
                .justify(justify),
            Anchor::TOP_CENTER,
            Transform::from_translation(Vec3::new(x, 140.0, 0.0)),
        ));

        commands.spawn((
            ImageFontSpriteText::default()
                .anchor(Anchor::TOP_CENTER)
                .color(RAINBOW[4]),
            ImageFontText::default()
                .text(PARAGRAPH)
                .font(assets.bmf_txt.clone())
                .max_width(MAX_WIDTH)
                .justify(justify),
            Transform::from_translation(Vec3::new(x, 20.0, 0.0)),
        ));
    }
}
