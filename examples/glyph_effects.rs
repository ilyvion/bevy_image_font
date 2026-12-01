//! Demonstrates effects that animate the glyphs of sprite text one at a time,
//! using the `ImageFontGlyph` each glyph sprite of an `ImageFontSpriteText`
//! has:
//! - A typewriter that reveals a text glyph by glyph, by hiding the glyph
//!   sprites whose `index` it hasn't reached yet, and then moves on to the next
//!   text.
//! - A wave that bobs each glyph up and down by its `index`, combined with a
//!   rainbow that colors each glyph by its `index`. The text has an outline
//!   color: the wave moves the outline sprites along with their glyphs, and the
//!   rainbow leaves them alone by skipping sprites with
//!   `ImageFontGlyphOutline`.
//! - A flag that ripples each line sideways by the glyphs' `line` and
//!   `column`.
//!
//! The effects set each glyph's translation to its laid-out
//! `ImageFontGlyph::translation` plus an offset, and run in `PostUpdate` after
//! `ImageFontSystems`, so they apply on the frame the text changes too.

#![expect(
    clippy::mod_module_files,
    reason = "if present as common.rs, cargo thinks it's an example binary"
)]

use std::f32::consts::TAU;

use bevy::color::palettes::tailwind;
use bevy::prelude::*;
use bevy::sprite::Anchor;
use bevy_asset_loader::prelude::AssetCollectionWorld as _;
use bevy_image_font::atlas_sprites::{ImageFontGlyph, ImageFontGlyphOutline, ImageFontSpriteText};
use bevy_image_font::{ImageFontPlugin, ImageFontSystems, ImageFontText, TextJustify};

use crate::common::{DemoAssets, PANGRAMS, RAINBOW, TEXT, asset_plugin};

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
        .add_systems(Update, advance_typewriter)
        .add_systems(
            PostUpdate,
            (reveal_typewriter_glyphs, wave_and_rainbow, ripple_flag)
                .after(ImageFontSystems)
                .before(TransformSystems::Propagate),
        )
        .insert_resource(ClearColor(Color::srgb(0.2, 0.2, 0.2)))
        .run();
}

/// Reveals its text glyph by glyph, then moves on to the next of
/// [`PANGRAMS`].
#[derive(Component)]
struct Typewriter {
    /// The index in [`PANGRAMS`] of the text being typed.
    text_index: usize,
    /// The seconds since the typewriter started typing its text.
    elapsed: f32,
}

/// How many glyphs the typewriter reveals per second.
const GLYPHS_PER_SECOND: f32 = 20.0;

/// How many seconds a fully typed text stays before the next one is typed.
const PAUSE_SECONDS: f32 = 1.5;

/// Bobs the glyphs of its text up and down in a wave and colors them in a
/// moving rainbow.
#[derive(Component)]
struct WaveAndRainbow;

/// Ripples each line of its text sideways like a flag.
#[derive(Component)]
struct Flag;

/// Spawns a label and a text for each effect.
fn setup(mut commands: Commands, assets: Res<DemoAssets>) {
    commands.spawn(Camera2d);

    let mut label = |text: &str, y: f32| {
        commands.spawn((
            ImageFontSpriteText::default()
                .anchor(Anchor::TOP_CENTER)
                .color(Color::WHITE),
            ImageFontText::default()
                .text(text)
                .font(assets.example.clone())
                .font_height(24.0),
            Transform::from_translation(Vec3::new(0.0, y, 0.0)),
        ));
    };
    label("Typewriter", 320.0);
    label("Wave and rainbow", 110.0);
    label("Flag", -90.0);

    commands.spawn((
        Typewriter {
            text_index: 0,
            elapsed: 0.0,
        },
        ImageFontSpriteText::default()
            .anchor(Anchor::TOP_CENTER)
            .color(RAINBOW[0]),
        ImageFontText::default()
            .text(PANGRAMS[0])
            .font(assets.bmf_txt.clone())
            .max_width(600.0)
            .justify(TextJustify::Center),
        Transform::from_translation(Vec3::new(0.0, 280.0, 0.0)),
    ));

    commands.spawn((
        WaveAndRainbow,
        ImageFontSpriteText::default()
            .anchor(Anchor::TOP_CENTER)
            .outline_color(Color::from(tailwind::GRAY_900)),
        ImageFontText::default()
            .text(TEXT)
            .font(assets.bmf_packed_outline.clone()),
        Transform::from_translation(Vec3::new(0.0, 50.0, 0.0)),
    ));

    commands.spawn((
        Flag,
        ImageFontSpriteText::default()
            .anchor(Anchor::TOP_CENTER)
            .color(RAINBOW[4]),
        ImageFontText::default()
            .text("Sphinx of\nblack quartz,\njudge my vow!")
            .font(assets.bmf_txt.clone())
            .justify(TextJustify::Center),
        Transform::from_translation(Vec3::new(0.0, -130.0, 0.0)),
    ));
}

/// Advances each typewriter, and once its text has been typed and shown for
/// [`PAUSE_SECONDS`], starts typing the next text.
fn advance_typewriter(
    time: Res<Time>,
    mut typewriters: Query<(&mut Typewriter, &mut ImageFontText)>,
) {
    for (mut typewriter, mut text) in &mut typewriters {
        typewriter.elapsed += time.delta_secs();
        #[expect(
            clippy::cast_precision_loss,
            reason = "the texts are far shorter than f32 can count exactly"
        )]
        let typing_seconds = text.text.chars().count() as f32 / GLYPHS_PER_SECOND;
        if typewriter.elapsed > typing_seconds + PAUSE_SECONDS {
            typewriter.elapsed = 0.0;
            typewriter.text_index = (typewriter.text_index + 1) % PANGRAMS.len();
            text.text = String::from(PANGRAMS[typewriter.text_index]);
        }
    }
}

/// Shows the glyphs each typewriter has typed so far and hides the rest.
///
/// It runs every frame, so glyph sprites spawned for a new text are hidden in
/// the frame they appear.
fn reveal_typewriter_glyphs(
    typewriters: Query<&Typewriter>,
    mut glyphs: Query<(&ImageFontGlyph, &ChildOf, &mut Visibility)>,
) {
    for (glyph, child_of, mut visibility) in &mut glyphs {
        let Ok(typewriter) = typewriters.get(child_of.parent()) else {
            continue;
        };
        #[expect(
            clippy::cast_precision_loss,
            reason = "the texts are far shorter than f32 can count exactly"
        )]
        let typed = (glyph.index as f32) < typewriter.elapsed * GLYPHS_PER_SECOND;
        visibility.set_if_neq(if typed {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
}

/// Bobs the glyph and outline sprites of [`WaveAndRainbow`] texts in a wave
/// running along the text, and colors the glyph sprites, but not the outline
/// sprites, in a rainbow moving the other way.
fn wave_and_rainbow(
    time: Res<Time>,
    texts: Query<(), With<WaveAndRainbow>>,
    mut glyphs: Query<(
        &ImageFontGlyph,
        &ChildOf,
        &mut Transform,
        &mut Sprite,
        Has<ImageFontGlyphOutline>,
    )>,
) {
    let seconds = time.elapsed_secs();
    for (glyph, child_of, mut transform, mut sprite, is_outline) in &mut glyphs {
        if !texts.contains(child_of.parent()) {
            continue;
        }
        #[expect(
            clippy::cast_precision_loss,
            reason = "the texts are far shorter than f32 can count exactly"
        )]
        let index = glyph.index as f32;

        let wave = (seconds * 4.0 - index * 0.5).sin() * 10.0;
        transform.translation = glyph.translation + Vec3::new(0.0, wave, 0.0);

        if !is_outline {
            let hue = (index * 20.0 + seconds * 120.0) % 360.0;
            sprite.color = Color::hsl(hue, 0.8, 0.7);
        }
    }
}

/// Ripples the lines of [`Flag`] texts sideways, each line a little behind the
/// one above it and each glyph a little behind the one before it.
fn ripple_flag(
    time: Res<Time>,
    texts: Query<(), With<Flag>>,
    mut glyphs: Query<(&ImageFontGlyph, &ChildOf, &mut Transform)>,
) {
    let seconds = time.elapsed_secs();
    for (glyph, child_of, mut transform) in &mut glyphs {
        if !texts.contains(child_of.parent()) {
            continue;
        }
        #[expect(
            clippy::cast_precision_loss,
            reason = "the texts are far shorter than f32 can count exactly"
        )]
        let phase = (glyph.line as f32 * 0.15 + glyph.column as f32 * 0.04) * TAU;

        let ripple = Vec3::new(
            (seconds * 2.0 - phase).sin() * 12.0,
            (seconds * 2.0 - phase).cos() * 3.0,
            0.0,
        );
        transform.translation = glyph.translation + ripple;
    }
}
