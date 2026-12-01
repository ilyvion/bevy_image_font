//! Demonstrates right-to-left and mixed-direction text. Each line is ordered
//! for display with the Unicode Bidirectional Algorithm: Hebrew and Arabic
//! runs are drawn right to left, while English words and numbers inside them
//! stay left to right, and brackets in right-to-left runs are mirrored.
//!
//! The text's first letter with a strong direction decides its direction for
//! all of its lines. The left column justifies the texts with
//! `TextJustify::Start` and the right column with `TextJustify::End`, which
//! put the lines of left-to-right text against the left and right edge, and
//! the lines of right-to-left text against the right and left edge. Each row,
//! drawn with a `BMFont` font, shows:
//! - Left-to-right sprite text with a Hebrew word in it.
//! - Right-to-left sprite text with English words, brackets and a number in
//!   it, over several lines.
//! - Right-to-left sprite text wrapped at a `max_width`. Lines wrap in text
//!   order, so the first line holds the start of the text, at its right.
//! - The same multi-line right-to-left text, pre-rendered.
//! - Arabic text with a number, drawn with a `BMFont` font that has the
//!   Arabic Presentation Forms: each letter is drawn with the form that joins
//!   it to the letters next to it, and the lam and alef of "سلام" with their
//!   lam-alef ligature.

#![expect(
    clippy::mod_module_files,
    reason = "if present as common.rs, cargo thinks it's an example binary"
)]

use bevy::prelude::*;
use bevy::sprite::Anchor;
use bevy_asset_loader::prelude::AssetCollectionWorld as _;
use bevy_image_font::atlas_sprites::ImageFontSpriteText;
use bevy_image_font::rendered::ImageFontPreRenderedText;
use bevy_image_font::{ImageFont, ImageFontPlugin, ImageFontText, TextJustify};

use crate::common::{BMF_ARABIC_LINE_HEIGHT, BMF_LINE_HEIGHT, DemoAssets, RAINBOW, asset_plugin};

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

/// Left-to-right text with a Hebrew word in it.
const LEFT_TO_RIGHT: &str = "The word שלום means peace.\nIt has 4 letters (ש, ל, ו, ם).";

/// Right-to-left text with English words, brackets and a number in it.
const RIGHT_TO_LEFT: &str = "שלום עולם! Hello (world) 2026\nאבג (abc) 123\nמה שלומך?";

/// Right-to-left text wrapped at [`MAX_WIDTH`].
const PARAGRAPH: &str = "זהו משפט ארוך שעובר לשורה הבאה כאשר הוא רחב מדי, with English \
                         words inside.";

/// Arabic text with a number.
const ARABIC: &str = "مرحبا بالعالم! سلام 123.";

/// The `max_width` of the wrapped text.
const MAX_WIDTH: f32 = 300.0;

/// The height the texts are drawn at.
const FONT_HEIGHT: f32 = 24.0;

/// The height the Arabic text is drawn at. The Arabic font's lines are taller
/// for letters of the same size, so this gives its letters the size of the
/// other texts' letters.
const ARABIC_FONT_HEIGHT: f32 = FONT_HEIGHT * BMF_ARABIC_LINE_HEIGHT / BMF_LINE_HEIGHT;

/// The distance between the centers of the columns.
const COLUMN_SPACING: f32 = 600.0;

/// Spawns one column of texts for each of `TextJustify::Start` and
/// `TextJustify::End`, each column headed by its name.
fn setup(mut commands: Commands, assets: Res<DemoAssets>) {
    commands.spawn(Camera2d);

    let justifications = [
        ("TextJustify::Start", TextJustify::Start),
        ("TextJustify::End", TextJustify::End),
    ];

    for (column, (name, justify)) in justifications.into_iter().enumerate() {
        #[expect(clippy::cast_precision_loss, reason = "the column index is tiny")]
        let x = (column as f32 - 0.5) * COLUMN_SPACING;

        commands.spawn((
            ImageFontSpriteText::default()
                .anchor(Anchor::TOP_CENTER)
                .color(Color::WHITE),
            ImageFontText::default()
                .text(name)
                .font(assets.example.clone())
                .font_height(FONT_HEIGHT),
            Transform::from_translation(Vec3::new(x, 330.0, 0.0)),
        ));

        let text_in = |font: &Handle<ImageFont>, font_height: f32, text: &str| {
            ImageFontText::default()
                .text(text)
                .font(font.clone())
                .font_height(font_height)
                .justify(justify)
        };
        let text = |text: &str| text_in(&assets.bmf_txt, FONT_HEIGHT, text);
        let sprite_text = |color: Srgba| {
            ImageFontSpriteText::default()
                .anchor(Anchor::TOP_CENTER)
                .color(color)
        };

        commands.spawn((
            sprite_text(RAINBOW[0]),
            text(LEFT_TO_RIGHT),
            Transform::from_translation(Vec3::new(x, 280.0, 0.0)),
        ));

        commands.spawn((
            sprite_text(RAINBOW[2]),
            text(RIGHT_TO_LEFT),
            Transform::from_translation(Vec3::new(x, 200.0, 0.0)),
        ));

        commands.spawn((
            sprite_text(RAINBOW[3]),
            text(PARAGRAPH).max_width(MAX_WIDTH),
            Transform::from_translation(Vec3::new(x, 90.0, 0.0)),
        ));

        commands.spawn((
            ImageFontPreRenderedText::default().color(RAINBOW[4]),
            text(RIGHT_TO_LEFT),
            Anchor::TOP_CENTER,
            Transform::from_translation(Vec3::new(x, -40.0, 0.0)),
        ));

        commands.spawn((
            sprite_text(RAINBOW[5]),
            text_in(&assets.bmf_arabic, ARABIC_FONT_HEIGHT, ARABIC),
            Transform::from_translation(Vec3::new(x, -160.0, 0.0)),
        ));
    }
}
