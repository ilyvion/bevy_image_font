//! Demonstrates how a font's image sampler affects scaled text, for both
//! pre-rendered and atlas-based sprite text. Press Space to switch between
//! the nearest and the linear sampler.
//!
//! A font's sampler is set by the `image_sampler` loader setting. The linear
//! font is a copy of the example font whose `.meta` file sets a linear
//! sampler; it is a separate file because Bevy loads a path only once, with
//! the settings of its first load.

#![expect(
    clippy::mod_module_files,
    reason = "if present as common.rs, cargo thinks it's an example binary"
)]

use bevy::prelude::*;
use bevy_asset_loader::prelude::AssetCollectionWorld as _;
use bevy_image_font::atlas_sprites::ImageFontSpriteText;
use bevy_image_font::rendered::ImageFontPreRenderedText;
use bevy_image_font::{ImageFont, ImageFontPlugin, ImageFontText};

use crate::common::{DemoAssets, TEXT, asset_plugin};

mod common;

pub(crate) fn main() {
    let mut app = App::new();
    app.add_plugins((DefaultPlugins.set(asset_plugin()), ImageFontPlugin));
    app.world_mut().init_collection::<DemoAssets>();
    app.init_resource::<Sampler>()
        .add_systems(Startup, setup)
        .add_systems(Update, switch_sampler)
        .insert_resource(ClearColor(Color::srgb(0.2, 0.2, 0.2)))
        .run();
}

/// The sampler the [`SamplerDemo`] texts are currently drawn with.
#[derive(Resource, Default, Debug, Clone, Copy, PartialEq, Eq)]
enum Sampler {
    /// Scales without blurring, keeping the text crisp and pixelated.
    #[default]
    Nearest,
    /// Scales by blending neighboring pixels, giving smooth but blurry text.
    Linear,
}

impl Sampler {
    /// The other sampler.
    fn toggled(self) -> Self {
        match self {
            Self::Nearest => Self::Linear,
            Self::Linear => Self::Nearest,
        }
    }

    /// The example font loaded with this sampler.
    fn font(self, assets: &DemoAssets) -> Handle<ImageFont> {
        match self {
            Self::Nearest => assets.example.clone(),
            Self::Linear => assets.example_linear.clone(),
        }
    }

    /// The text of the label that shows this sampler.
    fn label(self) -> String {
        format!("Sampler: {self:?} (press Space to switch)")
    }
}

/// Marks a text whose font is switched along with the [`Sampler`].
#[derive(Component)]
struct SamplerDemo;

/// Marks the label that shows the current [`Sampler`].
#[derive(Component)]
struct SamplerLabel;

/// Spawns the label and the scaled texts the sampler is switched for.
fn setup(mut commands: Commands, assets: Res<DemoAssets>, sampler: Res<Sampler>) {
    commands.spawn(Camera2d);

    commands.spawn((
        SamplerLabel,
        ImageFontSpriteText::default(),
        ImageFontText::default()
            .text(sampler.label())
            .font(assets.example.clone())
            .font_height(24.0),
        Transform::from_translation(Vec3::new(0., 160., 0.)),
    ));

    let font = sampler.font(&assets);
    commands.spawn((
        SamplerDemo,
        ImageFontPreRenderedText::default(),
        ImageFontText::default()
            .text(format!("Pre-rendered: {TEXT}"))
            .font(font.clone())
            .font_height(36.0),
        Transform::from_translation(Vec3::new(0., 80., 0.)),
    ));
    commands.spawn((
        SamplerDemo,
        ImageFontSpriteText::default(),
        ImageFontText::default()
            .text(format!("Atlas sprites: {TEXT}"))
            .font(font.clone())
            .font_height(36.0),
        Transform::from_translation(Vec3::new(0., 0., 0.)),
    ));
    commands.spawn((
        SamplerDemo,
        ImageFontPreRenderedText::default(),
        ImageFontText::default()
            .text("Rotated pre-rendered")
            .font(font.clone())
            .font_height(36.0),
        Transform::from_translation(Vec3::new(-220., -110., 0.))
            .with_rotation(Quat::from_rotation_z(0.2)),
    ));
    commands.spawn((
        SamplerDemo,
        ImageFontSpriteText::default(),
        ImageFontText::default()
            .text("Rotated atlas sprites")
            .font(font)
            .font_height(36.0),
        Transform::from_translation(Vec3::new(220., -110., 0.))
            .with_rotation(Quat::from_rotation_z(-0.2)),
    ));
}

/// Switches the [`SamplerDemo`] texts to the font with the other sampler when
/// Space is pressed, and updates the [`SamplerLabel`].
fn switch_sampler(
    keyboard: Res<ButtonInput<KeyCode>>,
    assets: Res<DemoAssets>,
    mut sampler: ResMut<Sampler>,
    mut demo_texts: Query<&mut ImageFontText, (With<SamplerDemo>, Without<SamplerLabel>)>,
    mut labels: Query<&mut ImageFontText, (With<SamplerLabel>, Without<SamplerDemo>)>,
) {
    if !keyboard.just_pressed(KeyCode::Space) {
        return;
    }

    *sampler = sampler.toggled();
    let font = sampler.font(&assets);
    for mut text in &mut demo_texts {
        text.font = font.clone();
    }
    for mut label in &mut labels {
        label.text = sampler.label();
    }
}
