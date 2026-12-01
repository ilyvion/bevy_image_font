//! Demonstrates rendering image font text at both its 'native' height and a
//! scaled-up height.

#![expect(
    clippy::mod_module_files,
    reason = "if present as common.rs, cargo thinks it's an example binary"
)]

use bevy::prelude::*;
use bevy_asset_loader::prelude::AssetCollectionWorld as _;
use bevy_image_font::rendered::ImageFontPreRenderedText;
use bevy_image_font::{ImageFontPlugin, ImageFontText};

use crate::common::{DemoAssets, TEXT, asset_plugin};

mod common;

pub(crate) fn main() {
    let mut app = App::new();
    app.add_plugins((DefaultPlugins.set(asset_plugin()), ImageFontPlugin));
    app.world_mut().init_collection::<DemoAssets>();
    app.add_systems(Startup, spawn_text)
        .insert_resource(ClearColor(Color::srgb(0.2, 0.2, 0.2)))
        .run();
}

/// Spawns the text entities for the example.
///
/// This system creates two text entities:
/// 1. A text entity rendered at a scaled-up height for demonstration purposes.
/// 2. A text entity rendered at its native height.
///
/// Both are centered on whole pixels. An image an odd number of pixels wide or
/// tall has its center between two pixels, but
/// `ImageFontPreRenderedText::pixel_snap`, which is on by default, moves the
/// anchor onto a whole pixel so the text renders crisp and pixel-perfect.
fn spawn_text(mut commands: Commands, assets: Res<DemoAssets>) {
    commands.spawn(Camera2d);

    commands.spawn((
        ImageFontPreRenderedText::default(),
        ImageFontText::default()
            .text(TEXT)
            .font(assets.example.clone())
            .font_height(36.0),
    ));
    commands.spawn((
        ImageFontPreRenderedText::default(),
        ImageFontText::default()
            .text(TEXT)
            .font(assets.example.clone()),
        Transform::from_translation(Vec3::new(0., 40., 0.)),
    ));
}
