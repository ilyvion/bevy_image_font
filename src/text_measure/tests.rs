#![allow(clippy::unwrap_used, reason = "test code panics to indicate errors")]

use bevy_app::App;
#[cfg(feature = "bmf")]
use bevy_asset::AssetServer;
use bevy_asset::{Assets, Handle};
use bevy_image::TextureAtlasLayout;
use bevy_math::Vec2;

use super::*;
#[cfg(feature = "bmf")]
use crate::tests::utils::wait_until_loaded;
use crate::tests::utils::{ExampleFont, initialize_app_with_loaded_example_font};
use crate::{ImageFont, ImageFontText};

/// Measures `image_font_text` with its font, which must be loaded in `app`.
fn measure(app: &App, image_font_text: &ImageFontText, settings: TextMeasureSettings) -> Vec2 {
    let world = app.world();
    let image_font = world
        .resource::<Assets<ImageFont>>()
        .get(&image_font_text.font)
        .unwrap();
    image_font
        .measure(
            image_font_text,
            settings,
            world.resource::<Assets<TextureAtlasLayout>>(),
        )
        .unwrap()
}

/// Loads the monospace example font, whose glyphs are 5 by 12 pixels.
fn monospace() -> (App, Handle<ImageFont>) {
    initialize_app_with_loaded_example_font(ExampleFont::Monospace)
}

#[test]
fn measures_the_widest_line_by_the_line_count_times_the_line_height() {
    let (app, font) = monospace();

    let size = measure(
        &app,
        &ImageFontText::default().text("aaaa\naa\n").font(font),
        TextMeasureSettings::default(),
    );

    assert_eq!(size, Vec2::new(20.0, 36.0));
}

#[test]
fn font_height_scales_the_size() {
    let (app, font) = monospace();

    let size = measure(
        &app,
        &ImageFontText::default()
            .text("aaaa\naa")
            .font(font)
            .font_height(36.0),
        TextMeasureSettings::default(),
    );

    assert_eq!(size, Vec2::new(60.0, 72.0));
}

#[test]
fn letter_spacing_is_added_to_every_advance() {
    let (app, font) = monospace();
    let text = ImageFontText::default().text("aaa").font(font);

    let pixel = measure(
        &app,
        &text,
        TextMeasureSettings::default().letter_spacing(LetterSpacing::Pixel(2)),
    );
    let scaled = measure(
        &app,
        &text.clone().font_height(24.0),
        TextMeasureSettings::default().letter_spacing(LetterSpacing::Floating(0.5)),
    );

    assert_eq!(pixel, Vec2::new(21.0, 12.0));
    assert_eq!(scaled, Vec2::new(33.0, 24.0));
}

#[test]
fn lines_wrapped_at_the_max_width_are_measured_as_lines() {
    let (app, font) = monospace();

    let size = measure(
        &app,
        &ImageFontText::default()
            .text("aa bb")
            .font(font)
            .font_height(24.0)
            .max_width(25.0),
        TextMeasureSettings::default(),
    );

    assert_eq!(size, Vec2::new(20.0, 48.0));
}

#[test]
fn scaling_mode_applies_to_each_advance() {
    let (app, font) = monospace();
    // The glyphs advance 5 pixels, scaled by 1.5 to 7.5.
    let text = ImageFontText::default()
        .text("aa")
        .font(font)
        .font_height(18.0);

    let width = |scaling_mode| {
        let settings = TextMeasureSettings::default().scaling_mode(scaling_mode);
        measure(&app, &text, settings).x
    };

    assert_eq!(width(None), 15.0);
    assert_eq!(width(Some(ImageFontScalingMode::Smooth)), 15.0);
    assert_eq!(width(Some(ImageFontScalingMode::Rounded)), 16.0);
    assert_eq!(width(Some(ImageFontScalingMode::Truncated)), 14.0);
}

#[cfg(feature = "bmf")]
#[test]
fn text_without_characters_is_zero_wide() {
    let (app, font) = initialize_app_with_loaded_example_font(ExampleFont::BmFont);

    let size = measure(
        &app,
        &ImageFontText::default().text("").font(font),
        TextMeasureSettings::default(),
    );

    assert_eq!(size, Vec2::new(0.0, 36.0));
}

#[cfg(feature = "bmf")]
#[test]
fn text_is_measured_with_the_font_it_is_measured_with() {
    let (mut app, monospace_font) = monospace();
    let bmfont: Handle<ImageFont> = app.world().resource::<AssetServer>().load("bmf.txt.fnt");
    wait_until_loaded(&mut app, &bmfont);
    let world = app.world();
    let fonts = world.resource::<Assets<ImageFont>>();
    let layouts = world.resource::<Assets<TextureAtlasLayout>>();

    let size = fonts
        .get(&bmfont)
        .unwrap()
        .measure(
            &ImageFontText::default().text("").font(monospace_font),
            TextMeasureSettings::default(),
            layouts,
        )
        .unwrap();

    assert_eq!(size, Vec2::new(0.0, 36.0));
}

#[test]
fn font_with_a_missing_atlas_layout_measures_nothing() {
    let (mut app, font) = monospace();
    let layout = app
        .world()
        .resource::<Assets<ImageFont>>()
        .get(&font)
        .unwrap()
        .atlas_layouts[0]
        .clone();
    app.world_mut()
        .resource_mut::<Assets<TextureAtlasLayout>>()
        .remove(&layout);
    let world = app.world();

    let size = world
        .resource::<Assets<ImageFont>>()
        .get(&font)
        .unwrap()
        .measure(
            &ImageFontText::default().text("a").font(font.clone()),
            TextMeasureSettings::default(),
            world.resource::<Assets<TextureAtlasLayout>>(),
        );

    assert_eq!(size, None);
}

#[cfg(feature = "atlas_sprites")]
#[test]
fn sprite_text_is_measured_with_its_scaling_mode_and_letter_spacing() {
    let sprite_text = ImageFontSpriteText::default()
        .scaling_mode(ImageFontScalingMode::Truncated)
        .letter_spacing(LetterSpacing::Pixel(3));

    assert_eq!(
        TextMeasureSettings::from(&sprite_text),
        TextMeasureSettings::default()
            .letter_spacing(LetterSpacing::Pixel(3))
            .scaling_mode(ImageFontScalingMode::Truncated)
    );
}

#[cfg(all(feature = "atlas_sprites", feature = "ui"))]
#[test]
fn ui_text_is_measured_with_its_scaling_mode_and_letter_spacing() {
    let ui_text = ImageFontUiText::default()
        .scaling_mode(ImageFontScalingMode::Truncated)
        .letter_spacing(LetterSpacing::Pixel(3));

    assert_eq!(
        TextMeasureSettings::from(&ui_text),
        TextMeasureSettings::default()
            .letter_spacing(LetterSpacing::Pixel(3))
            .scaling_mode(ImageFontScalingMode::Truncated)
    );
}

#[cfg(feature = "rendered")]
#[test]
fn pre_rendered_text_is_measured_with_its_scaling_mode_and_letter_spacing() {
    let pre_rendered_text = ImageFontPreRenderedText::default()
        .scaling_mode(ImageFontScalingMode::Truncated)
        .letter_spacing(LetterSpacing::Pixel(3));

    assert_eq!(
        TextMeasureSettings::from(&pre_rendered_text),
        TextMeasureSettings::default()
            .letter_spacing(LetterSpacing::Pixel(3))
            .scaling_mode(ImageFontScalingMode::Truncated)
    );
}

#[cfg(all(feature = "rendered", feature = "ui"))]
#[test]
fn pre_rendered_ui_text_is_measured_with_its_scaling_mode_and_letter_spacing() {
    let pre_rendered_ui_text = ImageFontPreRenderedUiText::default()
        .scaling_mode(ImageFontScalingMode::Truncated)
        .letter_spacing(LetterSpacing::Pixel(3));

    assert_eq!(
        TextMeasureSettings::from(&pre_rendered_ui_text),
        TextMeasureSettings::default()
            .letter_spacing(LetterSpacing::Pixel(3))
            .scaling_mode(ImageFontScalingMode::Truncated)
    );
}
