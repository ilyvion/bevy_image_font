//! Compares the order this crate draws right-to-left and mixed-direction text
//! in with the order `bevy_text` draws it in.
//!
//! The left column draws each text as `ImageFontSpriteText` with a `BMFont`
//! font, made from Noto Sans Arabic for the Arabic text, and the right column
//! as `Text2d` with Noto Sans, falling back to Noto Sans Hebrew and Noto Sans
//! Arabic. Both justify their lines to the start of the text's direction.
//! Each row reads the same in both columns, apart from the shapes of the
//! glyphs. Both join the Arabic letters.

#![expect(
    clippy::mod_module_files,
    reason = "if present as common.rs, cargo thinks it's an example binary"
)]

use bevy::prelude::*;
use bevy::sprite::Anchor;
use bevy::text::{FontSize, FontSource, Justify};
use bevy_asset_loader::prelude::AssetCollectionWorld as _;
use bevy_image_font::atlas_sprites::ImageFontSpriteText;
use bevy_image_font::{ImageFontPlugin, ImageFontText, TextJustify};

use crate::common::{BMF_ARABIC_LINE_HEIGHT, BMF_LINE_HEIGHT, DemoAssets, asset_plugin, is_arabic};

mod common;

/// The texts compared, one per row.
const TEXTS: &[&str] = &[
    "The word שלום means peace.\nIt has 4 letters (ש, ל, ו, ם).",
    "שלום עולם! Hello (world) 2026\nאבג (abc) 123\nמה שלומך?",
    "אב(c)",
    "א(ב)",
    "א a(b)",
    "א 12",
    "12 (א) ab",
    "אב\nab!",
    "مرحبا بالعالم! سلام 123.",
];

/// The height the texts are drawn at.
const FONT_HEIGHT: f32 = 24.0;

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

/// Spawns each of [`TEXTS`] drawn by both crates, side by side.
fn setup(mut commands: Commands, assets: Res<DemoAssets>, asset_server: Res<AssetServer>) {
    commands.spawn(Camera2d);

    let noto_sans = FontSource::list([
        asset_server.load::<Font>("NotoSans.ttf"),
        asset_server.load::<Font>("NotoSansHebrew.ttf"),
        asset_server.load::<Font>("NotoSansArabic.ttf"),
    ]);

    for (x, name) in [(-300.0, "bevy_image_font"), (300.0, "bevy_text")] {
        commands.spawn((
            ImageFontSpriteText::default().anchor(Anchor::TOP_CENTER),
            ImageFontText::default()
                .text(name)
                .font(assets.example.clone())
                .font_height(FONT_HEIGHT),
            Transform::from_translation(Vec3::new(x, 350.0, 0.0)),
        ));
    }

    let mut y = 300.0;
    for &text in TEXTS {
        // The Arabic font's lines are taller for letters of the same size, so
        // its font height is scaled up to give its letters the size of the
        // others, as `bevy_text` sizes them.
        let (font, font_height) = if is_arabic(text) {
            (
                assets.bmf_arabic.clone(),
                FONT_HEIGHT * BMF_ARABIC_LINE_HEIGHT / BMF_LINE_HEIGHT,
            )
        } else {
            (assets.bmf_txt.clone(), FONT_HEIGHT)
        };
        commands.spawn((
            ImageFontSpriteText::default().anchor(Anchor::TOP_CENTER),
            ImageFontText::default()
                .text(text)
                .font(font)
                .font_height(font_height)
                .justify(TextJustify::Start),
            Transform::from_translation(Vec3::new(-300.0, y, 0.0)),
        ));
        commands.spawn((
            Text2d::new(text),
            TextFont {
                font: noto_sans.clone(),
                font_size: FontSize::Px(FONT_HEIGHT),
                ..default()
            },
            TextLayout::justify(Justify::Start),
            Anchor::TOP_CENTER,
            Transform::from_translation(Vec3::new(300.0, y, 0.0)),
        ));

        #[expect(clippy::cast_precision_loss, reason = "line counts are tiny")]
        let lines = text.lines().count() as f32;
        y -= lines * FONT_HEIGHT * 1.2 + 12.0;
    }
}
