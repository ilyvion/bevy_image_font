#![allow(unused, reason = "not all items are used in every test case")]

use bevy::color::palettes::tailwind;
use bevy::prelude::*;
use bevy::sprite::Anchor;
use bevy_asset_loader::asset_collection::AssetCollection;
#[cfg(feature = "atlas_sprites")]
use bevy_image_font::atlas_sprites::ImageFontSpriteText;
#[cfg(all(feature = "atlas_sprites", feature = "ui"))]
use bevy_image_font::atlas_sprites::ImageFontUiText;
use bevy_image_font::rendered::ImageFontPreRenderedText;
#[cfg(feature = "ui")]
use bevy_image_font::rendered::ImageFontPreRenderedUiText;
use bevy_image_font::{ImageFont, ImageFontText, LetterSpacing, LongWordWrap, TextJustify};
use itertools::Itertools as _;

macro_rules! test_case {
    ($category:ident, $name:ident) => {
        paste::paste! {
            #[test]
            #[cfg_attr(tarpaulin, ignore = "The coverage is measured without the visual tests")]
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
            #[cfg_attr(tarpaulin, ignore = "The coverage is measured without the visual tests")]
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

/// What the texts of a test scene are drawn with.
#[derive(Clone, Copy)]
enum Renderer {
    /// `ImageFontPreRenderedText`.
    PreRendered,
    /// `ImageFontSpriteText`.
    #[cfg(feature = "atlas_sprites")]
    Sprites,
    /// `ImageFontUiText`.
    #[cfg(all(feature = "atlas_sprites", feature = "ui"))]
    Ui,
    /// `ImageFontPreRenderedUiText`.
    #[cfg(feature = "ui")]
    PreRenderedUi,
}

/// How a text entity in a test scene is drawn, independent of its renderer.
#[derive(Clone, Copy)]
struct Style {
    anchor: Anchor,
    color: Color,
    outline_color: Option<Color>,
    letter_spacing: LetterSpacing,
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
            letter_spacing: LetterSpacing::default(),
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

    fn letter_spacing(self, letter_spacing: LetterSpacing) -> Self {
        Self {
            letter_spacing,
            ..self
        }
    }
}

/// Spawns `text` drawn by `renderer` in `style`, with its anchor at
/// `position`, in world coordinates with the origin at the center of the
/// screen and y pointing up.
///
/// UI text has no anchor. It is placed in a node of zero size at `position`,
/// which aligns the text's matching edges with that point.
fn spawn_text(
    commands: &mut Commands,
    renderer: Renderer,
    style: Style,
    text: ImageFontText,
    position: Vec2,
) {
    let transform = Transform::from_translation(position.extend(0.));
    match renderer {
        Renderer::PreRendered => {
            commands.spawn((
                ImageFontPreRenderedText::default()
                    .color(style.color)
                    .outline_color(style.outline_color)
                    .letter_spacing(style.letter_spacing),
                style.anchor,
                text,
                transform,
            ));
        }
        #[cfg(feature = "atlas_sprites")]
        Renderer::Sprites => {
            commands.spawn((
                ImageFontSpriteText::default()
                    .anchor(style.anchor)
                    .color(style.color)
                    .outline_color(style.outline_color)
                    .letter_spacing(style.letter_spacing),
                text,
                transform,
            ));
        }
        #[cfg(all(feature = "atlas_sprites", feature = "ui"))]
        Renderer::Ui => {
            commands
                .spawn(ui_anchor_node(style.anchor, position))
                .with_child((
                    ImageFontUiText::default()
                        .color(style.color)
                        .outline_color(style.outline_color)
                        .letter_spacing(style.letter_spacing),
                    text,
                    ui_text_node(),
                ));
        }
        #[cfg(feature = "ui")]
        Renderer::PreRenderedUi => {
            commands
                .spawn(ui_anchor_node(style.anchor, position))
                .with_child((
                    ImageFontPreRenderedUiText::default()
                        .color(style.color)
                        .outline_color(style.outline_color)
                        .letter_spacing(style.letter_spacing),
                    text,
                    ui_text_node(),
                ));
        }
    }
}

/// A node of zero size at `position`, in world coordinates, that aligns its
/// child's edges with that point as `anchor` aligns a sprite's.
///
/// # Panics
///
/// Panics if `anchor` isn't one of the named anchors.
#[cfg(feature = "ui")]
#[expect(
    clippy::cast_precision_loss,
    reason = "the magnitude of the numbers we're working on here are too small to lose \
        anything"
)]
fn ui_anchor_node(anchor: Anchor, position: Vec2) -> Node {
    let anchor = anchor.as_vec();
    assert!(
        [anchor.x, anchor.y]
            .iter()
            .all(|coordinate| [-0.5, 0., 0.5].contains(coordinate)),
        "UI text can only be placed with a named anchor, not {anchor:?}"
    );

    let justify_content = if anchor.x < 0. {
        JustifyContent::FlexStart
    } else if anchor.x > 0. {
        JustifyContent::FlexEnd
    } else {
        JustifyContent::Center
    };
    let align_items = if anchor.y > 0. {
        AlignItems::FlexStart
    } else if anchor.y < 0. {
        AlignItems::FlexEnd
    } else {
        AlignItems::Center
    };

    Node {
        position_type: PositionType::Absolute,
        left: Val::Px(position.x + SCREENSHOT_WIDTH as f32 / 2.),
        top: Val::Px(SCREENSHOT_HEIGHT as f32 / 2. - position.y),
        width: Val::Px(0.),
        height: Val::Px(0.),
        justify_content,
        align_items,
        ..default()
    }
}

/// The node of a UI text in the zero-size node of `ui_anchor_node`, which
/// keeps its text's size there instead of shrinking to fit.
#[cfg(feature = "ui")]
fn ui_text_node() -> Node {
    Node {
        flex_shrink: 0.,
        ..default()
    }
}

pub(crate) fn setup_rendered_base_alignment(commands: Commands, assets: Res<TestAssets>) {
    setup_base_alignment(commands, assets, Renderer::PreRendered);
}

#[cfg(feature = "atlas_sprites")]
pub(crate) fn setup_sprites_base_alignment(commands: Commands, assets: Res<TestAssets>) {
    setup_base_alignment(commands, assets, Renderer::Sprites);
}

#[cfg(all(feature = "atlas_sprites", feature = "ui"))]
pub(crate) fn setup_ui_base_alignment(commands: Commands, assets: Res<TestAssets>) {
    setup_base_alignment(commands, assets, Renderer::Ui);
}

#[cfg(feature = "ui")]
pub(crate) fn setup_rendered_ui_base_alignment(commands: Commands, assets: Res<TestAssets>) {
    setup_base_alignment(commands, assets, Renderer::PreRenderedUi);
}

fn setup_base_alignment(mut commands: Commands, assets: Res<TestAssets>, renderer: Renderer) {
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
            renderer,
        );
    }
}

pub(crate) fn setup_rendered_custom_alignment(
    steps: In<i8>,
    commands: Commands,
    assets: Res<TestAssets>,
) {
    setup_custom_alignment(steps.0, commands, assets, Renderer::PreRendered);
}

#[cfg(feature = "atlas_sprites")]
pub(crate) fn setup_sprites_custom_alignment(
    steps: In<i8>,
    commands: Commands,
    assets: Res<TestAssets>,
) {
    setup_custom_alignment(steps.0, commands, assets, Renderer::Sprites);
}

fn setup_custom_alignment(
    steps: i8,
    mut commands: Commands,
    assets: Res<TestAssets>,
    renderer: Renderer,
) {
    for anchor in custom(steps) {
        setup_anchored_text(
            &mut commands,
            &assets,
            AnchorWithFormat::Custom(anchor),
            renderer,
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

enum AnchorWithFormat {
    Custom(Anchor),
    Named(Anchor),
}

impl AnchorWithFormat {
    fn anchor(&self) -> Anchor {
        #[expect(
            clippy::match_same_arms,
            reason = "the arms represent different types of anchors"
        )]
        match *self {
            AnchorWithFormat::Custom(anchor) => anchor,
            AnchorWithFormat::Named(anchor) => anchor,
        }
    }
}

/// Spawns a text naming `anchor`, anchored with it at the point of the screen
/// it names.
fn setup_anchored_text(
    commands: &mut Commands,
    assets: &TestAssets,
    anchor: AnchorWithFormat,
    renderer: Renderer,
) {
    let anchor_vec = anchor.anchor().as_vec();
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

    #[expect(
        clippy::cast_precision_loss,
        reason = "the magnitude of the numbers we're working on here are too small to lose \
            anything"
    )]
    let position = Vec2::new(
        (anchor_vec.x * SCREENSHOT_WIDTH as f32).round(),
        (anchor_vec.y * SCREENSHOT_HEIGHT as f32).round(),
    );

    spawn_text(
        commands,
        renderer,
        Style::anchored(anchor.anchor()),
        ImageFontText::default()
            .text(text)
            .font(assets.image_font.clone()),
        position,
    );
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

pub(crate) fn setup_rendered_sizes(commands: Commands, assets: Res<TestAssets>) {
    setup_sizes(commands, assets, Renderer::PreRendered);
}

#[cfg(feature = "atlas_sprites")]
pub(crate) fn setup_sprites_sizes(commands: Commands, assets: Res<TestAssets>) {
    setup_sizes(commands, assets, Renderer::Sprites);
}

#[cfg(all(feature = "atlas_sprites", feature = "ui"))]
pub(crate) fn setup_ui_sizes(commands: Commands, assets: Res<TestAssets>) {
    setup_sizes(commands, assets, Renderer::Ui);
}

#[cfg(feature = "ui")]
pub(crate) fn setup_rendered_ui_sizes(commands: Commands, assets: Res<TestAssets>) {
    setup_sizes(commands, assets, Renderer::PreRenderedUi);
}

/// Draws a line of text at each multiple of the font's height, one below the
/// other.
#[expect(
    clippy::cast_precision_loss,
    reason = "the magnitude of the numbers we're working on here are too small to lose \
        anything"
)]
fn setup_sizes(mut commands: Commands, assets: Res<TestAssets>, renderer: Renderer) {
    let mut y = 0.;
    for size_multiplier in 1..14 {
        let size = CHARACTER_HEIGHT * size_multiplier;
        let text = format!("This text is size {size}");

        spawn_text(
            &mut commands,
            renderer,
            Style::top_left(),
            ImageFontText::default()
                .text(text)
                .font(assets.image_font.clone())
                .font_height(size as f32),
            TOP_LEFT_ORIGIN + Vec2::new(0., -y),
        );

        y += size as f32 + 2.;
    }
}

pub(crate) fn setup_rendered_spacing(commands: Commands, assets: Res<TestAssets>) {
    setup_spacing(commands, assets, Renderer::PreRendered);
}

#[cfg(feature = "atlas_sprites")]
pub(crate) fn setup_sprites_spacing(commands: Commands, assets: Res<TestAssets>) {
    setup_spacing(commands, assets, Renderer::Sprites);
}

#[cfg(all(feature = "atlas_sprites", feature = "ui"))]
pub(crate) fn setup_ui_spacing(commands: Commands, assets: Res<TestAssets>) {
    setup_spacing(commands, assets, Renderer::Ui);
}

#[cfg(feature = "ui")]
pub(crate) fn setup_rendered_ui_spacing(commands: Commands, assets: Res<TestAssets>) {
    setup_spacing(commands, assets, Renderer::PreRenderedUi);
}

/// Draws a line of scaled-up text with each letter spacing from 0 to 15
/// pixels, one below the other.
#[expect(
    clippy::cast_precision_loss,
    reason = "the magnitude of the numbers we're working on here are too small to lose \
        anything"
)]
fn setup_spacing(mut commands: Commands, assets: Res<TestAssets>, renderer: Renderer) {
    let mut y = 0.;
    for spacing in 0..16 {
        let size = CHARACTER_HEIGHT * 4;
        let text = format!("This text has spacing {spacing}");

        spawn_text(
            &mut commands,
            renderer,
            Style::top_left().letter_spacing(LetterSpacing::Pixel(spacing)),
            ImageFontText::default()
                .text(text)
                .font(assets.image_font.clone())
                .font_height(size as f32),
            TOP_LEFT_ORIGIN + Vec2::new(0., -y),
        );

        y += size as f32 + 20.;
    }
}

#[cfg(feature = "bmf")]
pub(crate) fn setup_rendered_bmfont(commands: Commands, assets: Res<TestAssets>) {
    setup_bmfont(commands, assets, Renderer::PreRendered);
}

#[cfg(all(feature = "bmf", feature = "atlas_sprites"))]
pub(crate) fn setup_sprites_bmfont(commands: Commands, assets: Res<TestAssets>) {
    setup_bmfont(commands, assets, Renderer::Sprites);
}

/// Draws a `BMFont` font, whose glyphs have their own offsets and advances, are
/// spread over several texture pages and are kerned, at its native height and
/// scaled up.
#[cfg(feature = "bmf")]
fn setup_bmfont(mut commands: Commands, assets: Res<TestAssets>, renderer: Renderer) {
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

        spawn_text(
            &mut commands,
            renderer,
            Style::top_left(),
            font_text,
            TOP_LEFT_ORIGIN + Vec2::new(0., -y),
        );

        y += font_height.unwrap_or(NATIVE_HEIGHT) + 8.;
    }
}

#[cfg(feature = "bmf")]
pub(crate) fn setup_rendered_packed_channels(commands: Commands, assets: Res<TestAssets>) {
    setup_packed_channels(commands, assets, Renderer::PreRendered);
}

#[cfg(all(feature = "bmf", feature = "atlas_sprites"))]
pub(crate) fn setup_sprites_packed_channels(commands: Commands, assets: Res<TestAssets>) {
    setup_packed_channels(commands, assets, Renderer::Sprites);
}

/// Draws a `BMFont` font whose glyphs are packed into the four channels of its
/// texture, uncolored, in several colors and scaled up.
#[cfg(feature = "bmf")]
fn setup_packed_channels(commands: Commands, assets: Res<TestAssets>, renderer: Renderer) {
    let font = assets.bmf_packed.clone();
    setup_style_lines(
        commands,
        &font,
        renderer,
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
    setup_outline_colors(commands, assets, Renderer::PreRendered);
}

#[cfg(all(feature = "bmf", feature = "atlas_sprites"))]
pub(crate) fn setup_sprites_outline_colors(commands: Commands, assets: Res<TestAssets>) {
    setup_outline_colors(commands, assets, Renderer::Sprites);
}

#[cfg(all(feature = "bmf", feature = "atlas_sprites", feature = "ui"))]
pub(crate) fn setup_ui_outline_colors(commands: Commands, assets: Res<TestAssets>) {
    setup_outline_colors(commands, assets, Renderer::Ui);
}

#[cfg(all(feature = "bmf", feature = "ui"))]
pub(crate) fn setup_rendered_ui_outline_colors(commands: Commands, assets: Res<TestAssets>) {
    setup_outline_colors(commands, assets, Renderer::PreRenderedUi);
}

/// Draws a `BMFont` font whose texture channels each hold a glyph together with
/// its outline, with the outline in its texture color and in outline colors of
/// its own, at native height and scaled up.
#[cfg(feature = "bmf")]
fn setup_outline_colors(commands: Commands, assets: Res<TestAssets>, renderer: Renderer) {
    let font = assets.bmf_packed_outline.clone();
    setup_style_lines(
        commands,
        &font,
        renderer,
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
                Some(72.),
            ),
        ],
    );
}

/// Draws a pangram once per style, one line below the other, at the given font
/// height or the font's native height of 36 pixels.
#[cfg(feature = "bmf")]
fn setup_style_lines(
    mut commands: Commands,
    font: &Handle<ImageFont>,
    renderer: Renderer,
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

        spawn_text(
            &mut commands,
            renderer,
            style,
            font_text,
            TOP_LEFT_ORIGIN + Vec2::new(0., -y),
        );

        y += font_height.unwrap_or(NATIVE_HEIGHT) + 8.;
    }
}

#[cfg(feature = "bmf")]
pub(crate) fn setup_rendered_multi_line(commands: Commands, assets: Res<TestAssets>) {
    setup_multi_line(commands, assets, Renderer::PreRendered);
}

#[cfg(all(feature = "bmf", feature = "atlas_sprites"))]
pub(crate) fn setup_sprites_multi_line(commands: Commands, assets: Res<TestAssets>) {
    setup_multi_line(commands, assets, Renderer::Sprites);
}

#[cfg(all(feature = "bmf", feature = "atlas_sprites", feature = "ui"))]
pub(crate) fn setup_ui_multi_line(commands: Commands, assets: Res<TestAssets>) {
    setup_multi_line(commands, assets, Renderer::Ui);
}

#[cfg(all(feature = "bmf", feature = "ui"))]
pub(crate) fn setup_rendered_ui_multi_line(commands: Commands, assets: Res<TestAssets>) {
    setup_multi_line(commands, assets, Renderer::PreRenderedUi);
}

/// Draws text split over several lines, including an empty line and Windows
/// line endings, with several anchors that each position the whole block.
#[cfg(feature = "bmf")]
fn setup_multi_line(mut commands: Commands, assets: Res<TestAssets>, renderer: Renderer) {
    const TEXT: &str = "Sphinx of\nblack quartz,\n\njudge my vow!";

    let anchors = [Anchor::TOP_LEFT, Anchor::CENTER, Anchor::BOTTOM_RIGHT];

    let fonts = [
        (assets.image_font.clone(), Some(36.), 270.),
        (assets.bmf_txt.clone(), None, -270.),
    ];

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

            spawn_text(
                &mut commands,
                renderer,
                Style::anchored(anchor),
                font_text,
                Vec2::new(x, y),
            );
        }
    }
}

#[cfg(feature = "bmf")]
pub(crate) fn setup_rendered_justify(commands: Commands, assets: Res<TestAssets>) {
    setup_justify(commands, assets, Renderer::PreRendered);
}

#[cfg(all(feature = "bmf", feature = "atlas_sprites"))]
pub(crate) fn setup_sprites_justify(commands: Commands, assets: Res<TestAssets>) {
    setup_justify(commands, assets, Renderer::Sprites);
}

#[cfg(all(feature = "bmf", feature = "atlas_sprites", feature = "ui"))]
pub(crate) fn setup_ui_justify(commands: Commands, assets: Res<TestAssets>) {
    setup_justify(commands, assets, Renderer::Ui);
}

#[cfg(all(feature = "bmf", feature = "ui"))]
pub(crate) fn setup_rendered_ui_justify(commands: Commands, assets: Res<TestAssets>) {
    setup_justify(commands, assets, Renderer::PreRenderedUi);
}

/// Draws multi-line text left-justified, centered and right-justified, one
/// column each, with the `BMFont` font's text wrapped at a maximum width.
#[cfg(feature = "bmf")]
fn setup_justify(mut commands: Commands, assets: Res<TestAssets>, renderer: Renderer) {
    let justifications = [TextJustify::Left, TextJustify::Center, TextJustify::Right];

    let texts = [
        (
            ImageFontText::default()
                .text("Sphinx of\nblack quartz,\n\njudge my vow!")
                .font(assets.image_font.clone())
                .font_height(36.),
            270.,
        ),
        (
            ImageFontText::default()
                .text("Sphinx of black quartz, judge my vow! The five boxing wizards jump quickly.")
                .font(assets.bmf_txt.clone())
                .max_width(400.),
            -200.,
        ),
    ];

    for (font_text, y) in texts {
        for (column, justify) in justifications.into_iter().enumerate() {
            #[expect(
                clippy::cast_precision_loss,
                reason = "the magnitude of the numbers we're working on here are too small to \
                    lose anything"
            )]
            let x = (column as f32 - 1.) * 600.;

            spawn_text(
                &mut commands,
                renderer,
                Style::anchored(Anchor::CENTER),
                font_text.clone().justify(justify),
                Vec2::new(x, y),
            );
        }
    }
}

pub(crate) fn setup_rendered_wrapping(commands: Commands, assets: Res<TestAssets>) {
    setup_wrapping(commands, assets, Renderer::PreRendered);
}

#[cfg(feature = "atlas_sprites")]
pub(crate) fn setup_sprites_wrapping(commands: Commands, assets: Res<TestAssets>) {
    setup_wrapping(commands, assets, Renderer::Sprites);
}

/// Draws text wrapped at a maximum width, once with its long word broken
/// between characters and once with it kept whole, each over a box as wide as
/// that maximum width.
fn setup_wrapping(mut commands: Commands, assets: Res<TestAssets>, renderer: Renderer) {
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

        spawn_text(
            &mut commands,
            renderer,
            Style::top_left(),
            ImageFontText::default()
                .text(TEXT)
                .font(assets.image_font.clone())
                .font_height(24.)
                .max_width(MAX_WIDTH)
                .long_word_wrap(long_word_wrap),
            Vec2::new(left, TOP),
        );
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
