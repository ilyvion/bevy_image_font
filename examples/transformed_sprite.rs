//! Demonstrates texture atlas-based image font text that rotates and scales
//! through its `Transform`. With the `gizmos` feature, the character bounding
//! boxes and anchor points follow the text.
//!
//! Press `Space` to pause and resume the animation. With the `gizmos` feature,
//! `G`, `A`, `B` and `T` toggle the gizmos.

#![expect(
    clippy::mod_module_files,
    reason = "if present as common.rs, cargo thinks it's an example binary"
)]

use bevy::color::palettes::tailwind;
use bevy::prelude::*;
use bevy_asset_loader::prelude::AssetCollectionWorld as _;
#[cfg(feature = "gizmos")]
use bevy_gizmos::config::GizmoConfigStore;
use bevy_image_font::atlas_sprites::ImageFontSpriteText;
use bevy_image_font::{ImageFontPlugin, ImageFontText};

use crate::common::{DemoAssets, asset_plugin};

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
    app.init_resource::<AnimationClock>()
        .add_systems(Startup, setup)
        .add_systems(
            Update,
            (
                toggle_pause,
                animate_transforms,
                #[cfg(feature = "gizmos")]
                common::gizmos::toggle_gizmos,
            )
                .chain(),
        )
        .insert_resource(ClearColor(Color::srgb(0.2, 0.2, 0.2)))
        .run();
}

/// The time the animation has run for, which stands still while it's paused.
#[derive(Debug, Default, Resource)]
struct AnimationClock {
    /// Seconds of animation shown so far.
    elapsed: f32,
    /// Whether the animation is paused.
    paused: bool,
}

/// Animates a text entity's `Transform` around its starting translation.
#[derive(Component)]
struct Animate {
    /// Rotation speed, in radians per second.
    rotation_speed: f32,
    /// How far the scale swings away from `base_scale` in each axis.
    scale_swing: Vec2,
    /// The scale the text swings around.
    base_scale: Vec2,
}

/// Spawns the text entities for the example and configures gizmo defaults.
fn setup(
    mut commands: Commands,
    assets: Res<DemoAssets>,
    #[cfg(feature = "gizmos")] store: ResMut<GizmoConfigStore>,
) {
    #[cfg(feature = "gizmos")]
    common::gizmos::configure_gizmo_defaults(store);

    commands.spawn(Camera2d);

    // Rotates at its native size.
    commands.spawn((
        Animate {
            rotation_speed: 0.5,
            scale_swing: Vec2::ZERO,
            base_scale: Vec2::splat(4.),
        },
        ImageFontSpriteText::default(),
        ImageFontText::default()
            .text("Rotating")
            .font(assets.example.clone()),
        Transform::from_xyz(-250., 150., 0.),
    ));

    // Grows and shrinks evenly without rotating.
    commands.spawn((
        Animate {
            rotation_speed: 0.,
            scale_swing: Vec2::splat(2.),
            base_scale: Vec2::splat(4.),
        },
        ImageFontSpriteText::default().color(tailwind::AMBER_500),
        ImageFontText::default()
            .text("Scaling")
            .font(assets.example.clone()),
        Transform::from_xyz(250., 150., 0.),
    ));

    // Stretches differently in each axis without rotating. The variable width
    // font only has uppercase letters.
    commands.spawn((
        Animate {
            rotation_speed: 0.,
            scale_swing: Vec2::new(2., -1.5),
            base_scale: Vec2::new(4., 3.),
        },
        ImageFontSpriteText::default().color(tailwind::SKY_400),
        ImageFontText::default()
            .text("STRETCHING")
            .font(assets.variable_width.clone()),
        Transform::from_xyz(-250., -150., 0.),
    ));

    // Rotates and stretches with a `font_height`, which scales the glyph
    // sprites on top of the text's own scale.
    commands.spawn((
        Animate {
            rotation_speed: -0.3,
            scale_swing: Vec2::new(0.5, 0.25),
            base_scale: Vec2::new(1., 1.25),
        },
        ImageFontSpriteText::default().color(tailwind::EMERALD_400),
        ImageFontText::default()
            .text("All at once")
            .font(assets.example.clone())
            .font_height(36.0),
        Transform::from_xyz(250., -150., 0.),
    ));
}

/// Pauses and resumes the animation when `Space` is pressed, and advances the
/// animation clock while it isn't paused.
fn toggle_pause(
    input: Res<ButtonInput<KeyCode>>,
    time: Res<Time>,
    mut clock: ResMut<AnimationClock>,
) {
    if input.just_pressed(KeyCode::Space) {
        clock.paused = !clock.paused;
        println!("Animation paused: {}", clock.paused);
    }
    if !clock.paused {
        clock.elapsed += time.delta_secs();
    }
}

/// Rotates and scales the text entities with the `Animate` component.
fn animate_transforms(clock: Res<AnimationClock>, mut query: Query<(&Animate, &mut Transform)>) {
    for (animate, mut transform) in &mut query {
        transform.rotation = Quat::from_rotation_z(animate.rotation_speed * clock.elapsed);
        let scale = animate.base_scale + animate.scale_swing * clock.elapsed.sin();
        transform.scale = scale.extend(1.);
    }
}
