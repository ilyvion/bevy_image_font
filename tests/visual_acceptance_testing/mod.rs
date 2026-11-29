#![allow(unused, reason = "not all items are used in every test case")]

use bevy::color::palettes::tailwind;
use bevy::prelude::*;
use bevy::sprite::Anchor;
use bevy_asset_loader::asset_collection::AssetCollection;
#[cfg(feature = "atlas_sprites")]
use bevy_image_font::atlas_sprites::ImageFontSpriteText;
use bevy_image_font::rendered::ImageFontPreRenderedText;
use bevy_image_font::{ImageFont, ImageFontText, LetterSpacing, LongWordWrap, TextJustify};
use itertools::Itertools as _;

macro_rules! test_case {
    ($category:ident, $name:ident) => {
        paste::paste! {
            #[test]
            #[cfg_attr(ci, ignore = "Does not work when headless")]
            fn [< $category _ $name >]() {
                $crate::setup::prepare_app(
                    stringify!($category),
                    stringify!($name),
                    $crate::visual_acceptance_testing::[< setup _ $category _ $name >],
                );
            }
        }
    };
    ($category:ident, $name:ident:$custom_name:ident:$val:expr_2021) => {
        paste::paste! {
            #[test]
            #[cfg_attr(ci, ignore = "Does not work when headless")]
            fn [< $category _ $name >]() {
                use bevy_ecs::system::IntoSystem;
                $crate::setup::prepare_app(
                    stringify!($category),
                    stringify!($name),
                    (|| $val).pipe($crate::visual_acceptance_testing::[< setup _ $category _ $custom_name >]));
            }
        }
    };
}

enum AnchorWithFormat {
    Custom(Anchor),
    Named(Anchor),
}

impl AnchorWithFormat {
    fn as_vec(&self) -> Vec2 {
        #[expect(
            clippy::match_same_arms,
            reason = "the arms represent different types of anchors"
        )]
        match *self {
            AnchorWithFormat::Custom(anchor) => anchor.as_vec(),
            AnchorWithFormat::Named(anchor) => anchor.as_vec(),
        }
    }
}

pub(crate) fn setup_rendered_base_alignment(commands: Commands, assets: Res<TestAssets>) {
    setup_base_alignment(commands, assets, |anchor| {
        (
            ImageFontPreRenderedText::default(),
            anchor,
            Sprite::default(),
        )
    });
}

#[cfg(feature = "atlas_sprites")]
pub(crate) fn setup_sprites_base_alignment(commands: Commands, assets: Res<TestAssets>) {
    setup_base_alignment(commands, assets, |anchor| {
        ImageFontSpriteText::default().anchor(anchor)
    });
}

fn setup_base_alignment<B: Bundle>(
    mut commands: Commands,
    assets: Res<TestAssets>,
    mut setup_component: impl FnMut(Anchor) -> B,
) {
    for anchor in [
        Anchor::CENTER,
        Anchor::BOTTOM_LEFT,
        Anchor::BOTTOM_CENTER,
        Anchor::BOTTOM_RIGHT,
        Anchor::CENTER_LEFT,
        Anchor::CENTER_RIGHT,
        Anchor::TOP_LEFT,
        Anchor::TOP_CENTER,
        Anchor::TOP_RIGHT,
    ] {
        setup_anchored_text(
            &mut commands,
            &assets,
            AnchorWithFormat::Named(anchor),
            setup_component(anchor),
        );
    }
}

pub(crate) fn setup_rendered_custom_alignment(
    steps: In<i8>,
    commands: Commands,
    assets: Res<TestAssets>,
) {
    setup_custom_alignment(steps.0, commands, assets, |anchor| {
        (
            ImageFontPreRenderedText::default(),
            anchor,
            Sprite::default(),
        )
    });
}

#[cfg(feature = "atlas_sprites")]
pub(crate) fn setup_sprites_custom_alignment(
    steps: In<i8>,
    commands: Commands,
    assets: Res<TestAssets>,
) {
    setup_custom_alignment(steps.0, commands, assets, |anchor| {
        ImageFontSpriteText::default().anchor(anchor)
    });
}

fn setup_custom_alignment<B: Bundle>(
    steps: i8,
    mut commands: Commands,
    assets: Res<TestAssets>,
    setup_component: impl Fn(Anchor) -> B,
) {
    for anchor in custom(steps) {
        setup_anchored_text(
            &mut commands,
            &assets,
            AnchorWithFormat::Custom(anchor),
            setup_component(anchor),
        );
    }
}

fn custom(steps: i8) -> impl Iterator<Item = Anchor> {
    itertools::iproduct!(-steps..=steps, -steps..=steps).map(move |(x, y)| {
        Anchor(Vec2::new(
            f32::from(x) / f32::from(steps) / 2.,
            f32::from(y) / f32::from(steps) / 2.,
        ))
    })
}

fn setup_anchored_text(
    commands: &mut Commands,
    assets: &TestAssets,
    anchor: AnchorWithFormat,
    text_render_components: impl Bundle,
) {
    let anchor_vec = anchor.as_vec();
    let text = match anchor {
        AnchorWithFormat::Named(anchor) => match anchor {
            Anchor::CENTER => "Center".to_owned(),
            Anchor::BOTTOM_LEFT => "BottomLeft".to_owned(),
            Anchor::BOTTOM_CENTER => "BottomCenter".to_owned(),
            Anchor::BOTTOM_RIGHT => "BottomRight".to_owned(),
            Anchor::CENTER_LEFT => "CenterLeft".to_owned(),
            Anchor::CENTER_RIGHT => "CenterRight".to_owned(),
            Anchor::TOP_LEFT => "TopLeft".to_owned(),
            Anchor::TOP_CENTER => "TopCenter".to_owned(),
            Anchor::TOP_RIGHT => "TopRight".to_owned(),
            Anchor(anchor) => panic!("Non-named anchor passed as named: {anchor:?}"),
        },
        AnchorWithFormat::Custom(_anchor) => format!("({:.2}, {:.2})", anchor_vec.x, anchor_vec.y),
    };

    commands.spawn((
        text_render_components,
        ImageFontText::default()
            .text(text)
            .font(assets.image_font.clone()),
        #[expect(
            clippy::cast_precision_loss,
            reason = "the magnitude of the numbers we're working on here are too small to lose \
                anything"
        )]
        Transform::from_translation(Vec3::new(
            (anchor_vec.x * SCREENSHOT_WIDTH as f32).round(),
            (anchor_vec.y * SCREENSHOT_HEIGHT as f32).round(),
            0.0,
        )),
    ));
}

pub(crate) const SCREENSHOT_WIDTH: u32 = 1920;
pub(crate) const SCREENSHOT_HEIGHT: u32 = 1080;

const CHARACTER_WIDTH: u32 = 5;
const CHARACTER_HEIGHT: u32 = 12;

#[expect(
    clippy::cast_precision_loss,
    reason = "the magnitude of the numbers we're working on here are too small to lose \
        anything"
)]
const TOP_LEFT_ORIGIN: Vec2 = Vec2::new(
    -(SCREENSHOT_WIDTH as f32 / 2.),
    SCREENSHOT_HEIGHT as f32 / 2.,
);

const GRID_WIDTH: u32 = 71;
const GRID_HEIGHT: u32 = 90;
const PADDING: f32 = 2.0;

#[expect(
    clippy::cast_precision_loss,
    reason = "the magnitude of the numbers we're working on here are too small to lose \
        anything"
)]
pub(crate) fn setup_rendered_manual_positioning(mut commands: Commands, assets: Res<TestAssets>) {
    for (x, y) in (0..GRID_WIDTH).cartesian_product(0..GRID_HEIGHT) {
        let text = format!("{x:02}.{y:02}");
        let text_width = text.len() as f32 * CHARACTER_WIDTH as f32;
        commands.spawn((
            ImageFontPreRenderedText::default(),
            Anchor::TOP_LEFT,
            Sprite::default(),
            ImageFontText::default()
                .text(text)
                .font(assets.image_font.clone()),
            Transform::from_translation(
                (TOP_LEFT_ORIGIN
                    + Vec2::new(
                        x as f32 * (text_width + PADDING),
                        -(y as f32 * (CHARACTER_HEIGHT as f32) + PADDING),
                    ))
                .extend(0.),
            ),
        ));
    }
}

#[expect(
    clippy::cast_precision_loss,
    reason = "the magnitude of the numbers we're working on here are too small to lose \
        anything"
)]
#[cfg(feature = "atlas_sprites")]
pub(crate) fn setup_sprites_manual_positioning(mut commands: Commands, assets: Res<TestAssets>) {
    for (x, y) in (0..GRID_WIDTH).cartesian_product(0..GRID_HEIGHT) {
        let text = format!("{x:02}.{y:02}");
        let text_width = text.len() as f32 * CHARACTER_WIDTH as f32;
        commands.spawn((
            ImageFontSpriteText::default().anchor(Anchor::TOP_LEFT),
            ImageFontText::default()
                .text(text)
                .font(assets.image_font.clone()),
            Transform::from_translation(
                (TOP_LEFT_ORIGIN
                    + Vec2::new(
                        x as f32 * (text_width + PADDING),
                        -(y as f32 * (CHARACTER_HEIGHT as f32) + PADDING),
                    ))
                .extend(0.),
            ),
        ));
    }
}

#[expect(
    clippy::cast_precision_loss,
    reason = "the magnitude of the numbers we're working on here are too small to lose \
        anything"
)]
pub(crate) fn setup_rendered_sizes(mut commands: Commands, assets: Res<TestAssets>) {
    let mut y = 0.;
    for size_multiplier in 1..14 {
        let size = CHARACTER_HEIGHT * size_multiplier;
        let text = format!("This text is size {size}");

        commands.spawn((
            ImageFontPreRenderedText::default(),
            ImageFontText::default()
                .text(text)
                .font(assets.image_font.clone())
                .font_height(size as f32),
            Anchor::TOP_LEFT,
            Sprite::default(),
            Transform::from_translation((TOP_LEFT_ORIGIN + Vec2::new(0., -y)).extend(0.)),
        ));

        y += size as f32 + 2.;
    }
}

#[expect(
    clippy::cast_precision_loss,
    reason = "the magnitude of the numbers we're working on here are too small to lose \
        anything"
)]
#[cfg(feature = "atlas_sprites")]
pub(crate) fn setup_sprites_sizes(mut commands: Commands, assets: Res<TestAssets>) {
    let mut y = 0.;
    for size_multiplier in 1..14 {
        let size = CHARACTER_HEIGHT * size_multiplier;
        let text = format!("This text is size {size}");

        commands.spawn((
            ImageFontSpriteText::default().anchor(Anchor::TOP_LEFT),
            ImageFontText::default()
                .text(text)
                .font(assets.image_font.clone())
                .font_height(size as f32),
            Transform::from_translation((TOP_LEFT_ORIGIN + Vec2::new(0., -y)).extend(0.)),
        ));

        y += size as f32 + 2.;
    }
}

#[expect(
    clippy::cast_precision_loss,
    reason = "the magnitude of the numbers we're working on here are too small to lose \
        anything"
)]
pub(crate) fn setup_rendered_spacing(mut commands: Commands, assets: Res<TestAssets>) {
    let mut y = 0.;
    for spacing in 0..16 {
        let size = CHARACTER_HEIGHT * 4;
        let text = format!("This text has spacing {spacing}");

        commands.spawn((
            ImageFontPreRenderedText::default().letter_spacing(LetterSpacing::Pixel(spacing)),
            ImageFontText::default()
                .text(text)
                .font(assets.image_font.clone())
                .font_height(size as f32),
            Anchor::TOP_LEFT,
            Sprite::default(),
            Transform::from_translation((TOP_LEFT_ORIGIN + Vec2::new(0., -y)).extend(0.)),
        ));

        y += size as f32 + 20.;
    }
}

#[expect(
    clippy::cast_precision_loss,
    reason = "the magnitude of the numbers we're working on here are too small to lose \
        anything"
)]
#[cfg(feature = "atlas_sprites")]
pub(crate) fn setup_sprites_spacing(mut commands: Commands, assets: Res<TestAssets>) {
    let mut y = 0.;
    for spacing in 0..16 {
        let size = CHARACTER_HEIGHT * 4;
        let text = format!("This text has spacing {spacing}");

        commands.spawn((
            ImageFontSpriteText::default()
                .anchor(Anchor::TOP_LEFT)
                .letter_spacing(LetterSpacing::Pixel(spacing)),
            ImageFontText::default()
                .text(text)
                .font(assets.image_font.clone())
                .font_height(size as f32),
            Transform::from_translation((TOP_LEFT_ORIGIN + Vec2::new(0., -y)).extend(0.)),
        ));

        y += size as f32 + 20.;
    }
}

/// How a text entity in a test scene is drawn, independent of its render mode.
#[derive(Clone, Copy)]
struct Style {
    anchor: Anchor,
    color: Color,
    outline_color: Option<Color>,
}

impl Style {
    fn top_left() -> Self {
        Self::anchored(Anchor::TOP_LEFT)
    }

    fn anchored(anchor: Anchor) -> Self {
        Self {
            anchor,
            color: Color::WHITE,
            outline_color: None,
        }
    }

    fn color(self, color: impl Into<Color>) -> Self {
        Self {
            color: color.into(),
            ..self
        }
    }

    fn outline_color(self, outline_color: impl Into<Color>) -> Self {
        Self {
            outline_color: Some(outline_color.into()),
            ..self
        }
    }
}

fn rendered_components(style: Style) -> impl Bundle {
    (
        ImageFontPreRenderedText::default()
            .color(style.color)
            .outline_color(style.outline_color),
        style.anchor,
    )
}

#[cfg(feature = "atlas_sprites")]
fn sprite_components(style: Style) -> impl Bundle {
    ImageFontSpriteText::default()
        .anchor(style.anchor)
        .color(style.color)
        .outline_color(style.outline_color)
}

#[cfg(feature = "bmf")]
pub(crate) fn setup_rendered_bmfont(commands: Commands, assets: Res<TestAssets>) {
    setup_bmfont(commands, assets, rendered_components);
}

#[cfg(all(feature = "bmf", feature = "atlas_sprites"))]
pub(crate) fn setup_sprites_bmfont(commands: Commands, assets: Res<TestAssets>) {
    setup_bmfont(commands, assets, sprite_components);
}

/// Draws a `BMFont` font, whose glyphs have their own offsets and advances, are
/// spread over several texture pages and are kerned, at its native height and
/// scaled up.
#[cfg(feature = "bmf")]
fn setup_bmfont<B: Bundle>(
    mut commands: Commands,
    assets: Res<TestAssets>,
    setup_component: impl Fn(Style) -> B,
) {
    const NATIVE_HEIGHT: f32 = 36.;

    let lines = [
        ("The quick brown fox jumps over the lazy dog", None),
        (
            "Victor jagt zwölf Boxkämpfer quer über den großen Sylter Deich",
            None,
        ),
        ("Høj bly gom vandt fræk sexquiz på wc", None),
        ("Pchnąć w tę łódź jeża lub ośm skrzyń fig", None),
        (
            "Съешь же ещё этих мягких французских булок, да выпей чаю",
            None,
        ),
        (
            "Τάχιστη αλώπηξ βαφής ψημένη γη, δρασκελίζει υπέρ νωθρού κυνός",
            None,
        ),
        ("AVATAR LYNX WAVE F. Ta To Ty Yo", None),
        ("AVATAR LYNX WAVE F. Ta To Ty Yo", Some(NATIVE_HEIGHT * 2.)),
        ("jumpy quiz", Some(NATIVE_HEIGHT * 4.)),
    ];

    let mut y = 0.;
    for (text, font_height) in lines {
        let mut font_text = ImageFontText::default()
            .text(text)
            .font(assets.bmf_txt.clone());
        if let Some(font_height) = font_height {
            font_text = font_text.font_height(font_height);
        }

        commands.spawn((
            setup_component(Style::top_left()),
            font_text,
            Transform::from_translation((TOP_LEFT_ORIGIN + Vec2::new(0., -y)).extend(0.)),
        ));

        y += font_height.unwrap_or(NATIVE_HEIGHT) + 8.;
    }
}

#[cfg(feature = "bmf")]
pub(crate) fn setup_rendered_packed_channels(commands: Commands, assets: Res<TestAssets>) {
    setup_packed_channels(commands, assets, rendered_components);
}

#[cfg(all(feature = "bmf", feature = "atlas_sprites"))]
pub(crate) fn setup_sprites_packed_channels(commands: Commands, assets: Res<TestAssets>) {
    setup_packed_channels(commands, assets, sprite_components);
}

/// Draws a `BMFont` font whose glyphs are packed into the four channels of its
/// texture, uncolored, in several colors and scaled up.
#[cfg(feature = "bmf")]
fn setup_packed_channels<B: Bundle>(
    commands: Commands,
    assets: Res<TestAssets>,
    setup_component: impl Fn(Style) -> B,
) {
    let font = assets.bmf_packed.clone();
    setup_style_lines(
        commands,
        &font,
        setup_component,
        &[
            (Style::top_left(), None),
            (Style::top_left().color(tailwind::YELLOW_300), None),
            (Style::top_left().color(tailwind::SKY_300), None),
            (Style::top_left().color(tailwind::RED_500), Some(72.)),
        ],
    );
}

#[cfg(feature = "bmf")]
pub(crate) fn setup_rendered_outline_colors(commands: Commands, assets: Res<TestAssets>) {
    setup_outline_colors(commands, assets, rendered_components);
}

#[cfg(all(feature = "bmf", feature = "atlas_sprites"))]
pub(crate) fn setup_sprites_outline_colors(commands: Commands, assets: Res<TestAssets>) {
    setup_outline_colors(commands, assets, sprite_components);
}

/// Draws a `BMFont` font whose texture channels each hold a glyph together with
/// its outline, with the outline in its texture color and in outline colors of
/// its own, at native height and scaled up.
#[cfg(feature = "bmf")]
fn setup_outline_colors<B: Bundle>(
    commands: Commands,
    assets: Res<TestAssets>,
    setup_component: impl Fn(Style) -> B,
) {
    let font = assets.bmf_packed_outline.clone();
    setup_style_lines(
        commands,
        &font,
        setup_component,
        &[
            (Style::top_left(), None),
            (Style::top_left().color(tailwind::YELLOW_300), None),
            (
                Style::top_left()
                    .color(tailwind::YELLOW_300)
                    .outline_color(tailwind::RED_700),
                None,
            ),
            (
                Style::top_left()
                    .color(tailwind::SKY_300)
                    .outline_color(tailwind::INDIGO_900),
                None,
            ),
            (
                Style::top_left()
                    .color(Color::BLACK)
                    .outline_color(Color::WHITE),
                None,
            ),
            (
                Style::top_left()
                    .color(tailwind::GREEN_300)
                    .outline_color(tailwind::VIOLET_700),
                Some(90.),
            ),
        ],
    );
}

/// Draws a pangram once per style, one line below the other, at the given font
/// height or the font's native height of 36 pixels.
#[cfg(feature = "bmf")]
fn setup_style_lines<B: Bundle>(
    mut commands: Commands,
    font: &Handle<ImageFont>,
    setup_component: impl Fn(Style) -> B,
    lines: &[(Style, Option<f32>)],
) {
    const NATIVE_HEIGHT: f32 = 36.;

    let mut y = 0.;
    for &(style, font_height) in lines {
        let mut font_text = ImageFontText::default()
            .text("The quick brown fox jumps over the lazy dog")
            .font(font.clone());
        if let Some(font_height) = font_height {
            font_text = font_text.font_height(font_height);
        }

        commands.spawn((
            setup_component(style),
            font_text,
            Transform::from_translation((TOP_LEFT_ORIGIN + Vec2::new(0., -y)).extend(0.)),
        ));

        y += font_height.unwrap_or(NATIVE_HEIGHT) + 8.;
    }
}

pub(crate) fn setup_rendered_multi_line(commands: Commands, assets: Res<TestAssets>) {
    setup_multi_line(commands, assets, rendered_components);
}

#[cfg(feature = "atlas_sprites")]
pub(crate) fn setup_sprites_multi_line(commands: Commands, assets: Res<TestAssets>) {
    setup_multi_line(commands, assets, sprite_components);
}

/// Draws text split over several lines, including an empty line and Windows
/// line endings, with several anchors that each position the whole block.
fn setup_multi_line<B: Bundle>(
    mut commands: Commands,
    assets: Res<TestAssets>,
    setup_component: impl Fn(Style) -> B,
) {
    const TEXT: &str = "Sphinx of\nblack quartz,\n\njudge my vow!";

    let anchors = [Anchor::TOP_LEFT, Anchor::CENTER, Anchor::BOTTOM_RIGHT];

    let mut fonts = vec![(assets.image_font.clone(), Some(36.), 270.)];
    #[cfg(feature = "bmf")]
    fonts.push((assets.bmf_txt.clone(), None, -270.));

    for (font, font_height, y) in fonts {
        for (column, anchor) in anchors.into_iter().enumerate() {
            #[expect(
                clippy::cast_precision_loss,
                reason = "the magnitude of the numbers we're working on here are too small to \
                    lose anything"
            )]
            let x = (column as f32 - 1.) * 600.;

            let mut font_text = ImageFontText::default()
                .text(TEXT.replace('\n', if column == 1 { "\r\n" } else { "\n" }))
                .font(font.clone());
            if let Some(font_height) = font_height {
                font_text = font_text.font_height(font_height);
            }

            commands.spawn((
                setup_component(Style::anchored(anchor)),
                font_text,
                Transform::from_translation(Vec3::new(x, y, 0.)),
            ));
        }
    }
}

pub(crate) fn setup_rendered_justify(commands: Commands, assets: Res<TestAssets>) {
    setup_justify(commands, assets, rendered_components);
}

#[cfg(feature = "atlas_sprites")]
pub(crate) fn setup_sprites_justify(commands: Commands, assets: Res<TestAssets>) {
    setup_justify(commands, assets, sprite_components);
}

/// Draws multi-line text left-justified, centered and right-justified, one
/// column each, with the `BMFont` font's text wrapped at a maximum width.
fn setup_justify<B: Bundle>(
    mut commands: Commands,
    assets: Res<TestAssets>,
    setup_component: impl Fn(Style) -> B,
) {
    let justifications = [TextJustify::Left, TextJustify::Center, TextJustify::Right];

    let mut texts = vec![(
        ImageFontText::default()
            .text("Sphinx of\nblack quartz,\n\njudge my vow!")
            .font(assets.image_font.clone())
            .font_height(36.),
        270.,
    )];
    #[cfg(feature = "bmf")]
    texts.push((
        ImageFontText::default()
            .text("Sphinx of black quartz, judge my vow! The five boxing wizards jump quickly.")
            .font(assets.bmf_txt.clone())
            .max_width(400.),
        -200.,
    ));

    for (font_text, y) in texts {
        for (column, justify) in justifications.into_iter().enumerate() {
            #[expect(
                clippy::cast_precision_loss,
                reason = "the magnitude of the numbers we're working on here are too small to \
                    lose anything"
            )]
            let x = (column as f32 - 1.) * 600.;

            commands.spawn((
                setup_component(Style::anchored(Anchor::CENTER)),
                font_text.clone().justify(justify),
                Transform::from_translation(Vec3::new(x, y, 0.)),
            ));
        }
    }
}

pub(crate) fn setup_rendered_wrapping(commands: Commands, assets: Res<TestAssets>) {
    setup_wrapping(commands, assets, rendered_components);
}

#[cfg(feature = "atlas_sprites")]
pub(crate) fn setup_sprites_wrapping(commands: Commands, assets: Res<TestAssets>) {
    setup_wrapping(commands, assets, sprite_components);
}

/// Draws text wrapped at a maximum width, once with its long word broken
/// between characters and once with it kept whole, each over a box as wide as
/// that maximum width.
fn setup_wrapping<B: Bundle>(
    mut commands: Commands,
    assets: Res<TestAssets>,
    setup_component: impl Fn(Style) -> B,
) {
    const TEXT: &str = "Sphinx of black quartz, judge my vow! The five boxing wizards jump \
                        quickly. Supercalifragilisticexpialidocious";
    const MAX_WIDTH: f32 = 300.;
    const BOX_HEIGHT: f32 = 140.;
    const TOP: f32 = 200.;

    for (long_word_wrap, left) in [(LongWordWrap::Break, -500.), (LongWordWrap::Overflow, 100.)] {
        commands.spawn((
            Sprite::from_color(Color::srgb(0.1, 0.1, 0.1), Vec2::new(MAX_WIDTH, BOX_HEIGHT)),
            Anchor::TOP_LEFT,
            Transform::from_translation(Vec3::new(left, TOP, -1.)),
        ));

        commands.spawn((
            setup_component(Style::top_left()),
            ImageFontText::default()
                .text(TEXT)
                .font(assets.image_font.clone())
                .font_height(24.)
                .max_width(MAX_WIDTH)
                .long_word_wrap(long_word_wrap),
            Transform::from_translation(Vec3::new(left, TOP, 0.)),
        ));
    }
}

#[derive(AssetCollection, Resource)]
pub(crate) struct TestAssets {
    #[asset(path = "example_font.image_font.ron")]
    image_font: Handle<ImageFont>,
    #[cfg(feature = "bmf")]
    #[asset(path = "bmf.txt.fnt")]
    bmf_txt: Handle<ImageFont>,
    #[cfg(feature = "bmf")]
    #[asset(path = "bmf_packed.txt.fnt")]
    bmf_packed: Handle<ImageFont>,
    #[cfg(feature = "bmf")]
    #[asset(path = "bmf_packed_outline.txt.fnt")]
    bmf_packed_outline: Handle<ImageFont>,
}

impl TestAssets {
    /// Each font's asset path and handle.
    pub(crate) fn fonts(&self) -> Vec<(&'static str, &Handle<ImageFont>)> {
        vec![
            ("example_font.image_font.ron", &self.image_font),
            #[cfg(feature = "bmf")]
            ("bmf.txt.fnt", &self.bmf_txt),
            #[cfg(feature = "bmf")]
            ("bmf_packed.txt.fnt", &self.bmf_packed),
            #[cfg(feature = "bmf")]
            ("bmf_packed_outline.txt.fnt", &self.bmf_packed_outline),
        ]
    }
}
