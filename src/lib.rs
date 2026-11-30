#![doc = include_str!("../README.md")]
//
// only enables the `doc_cfg` feature when
// the `docsrs` configuration attribute is defined
#![cfg_attr(docsrs, feature(doc_cfg))]

use bevy_app::{App, Plugin, PostUpdate};
#[cfg(any(feature = "rendered", feature = "atlas_sprites"))]
use bevy_asset::Assets;
use bevy_asset::{Asset, AssetApp as _, AssetEvent, AssetEventSystems, AssetId, Handle};
use bevy_derive::{Deref, DerefMut};
use bevy_ecs::{
    change_detection::DetectChangesMut as _,
    component::Component,
    message::MessageReader,
    reflect::ReflectComponent,
    schedule::{IntoScheduleConfigs as _, SystemSet},
    system::{Local, Query},
};
use bevy_image::{Image, ImageSampler, TextureAtlasLayout};
use bevy_math::{URect, UVec2, Vec2};
use bevy_platform::collections::{HashMap, HashSet};
use bevy_reflect::{Reflect, prelude::ReflectDefault};
use derive_setters::Setters;
use serde::{Deserialize, Serialize};

mod letter_spacing;
mod long_word_wrap;
#[cfg(any(feature = "rendered", feature = "atlas_sprites"))]
mod render_context;
mod scaling_mode;
mod text_justify;
#[cfg(any(feature = "rendered", feature = "atlas_sprites"))]
mod text_measure;
mod vertical_anchor;

pub use letter_spacing::*;
pub use long_word_wrap::*;
pub use scaling_mode::*;
pub use text_justify::*;
#[cfg(any(feature = "rendered", feature = "atlas_sprites"))]
pub use text_measure::*;
pub use vertical_anchor::*;

pub mod loader;

#[cfg(feature = "rendered")]
pub mod rendered;

#[cfg(feature = "atlas_sprites")]
pub mod atlas_sprites;

/// A Bevy plugin for rendering image-based fonts.
///
/// This plugin enables support for fonts stored as single images (e.g., PNG),
/// where each glyph is represented by a section of the image. It handles:
///
/// - Loading `ImageFont` assets, which describe the glyph layout.
/// - Registering the `ImageFont` and `ImageFontText` types for use in your app.
/// - Marking updated fonts as dirty, ensuring proper re-rendering.
///
/// ### Features
/// The plugin conditionally includes additional functionality based on enabled
/// features:
/// - `rendered`: Enables support for rendering image fonts.
/// - `atlas_sprites`: Enables support for more advanced atlas-based sprite
///   functionality.
/// - `ui`: Enables UI text for the other features it is enabled with: text
///   drawn as one UI `ImageNode` per glyph with `ImageFontUiText`, with
///   `atlas_sprites`, and text rendered onto a UI `ImageNode` with
///   `ImageFontPreRenderedUiText`, with `rendered`.
/// - `gizmos`: Draws debug gizmos for `ImageFontSpriteText`. It enables
///   `atlas_sprites`.
/// - `bmf`: Registers the loader for `BMFont` fonts.
/// - `bmf_charsets`: Lets the `BMFont` loader load fonts whose character ids
///   are in a Windows code page instead of Unicode. It enables `bmf`.
///
/// ### Usage
/// To use this plugin, add it to your Bevy app:
/// ```rust,no_run
/// use bevy::prelude::*;
/// use bevy_image_font::ImageFontPlugin;
///
/// App::new()
///     .add_plugins(DefaultPlugins)
///     .add_plugins(ImageFontPlugin)
///     .run();
/// ```
///
/// Ensure that `ImageFont` assets are properly loaded and configured using the
/// asset system, and consider the relevant examples in the documentation for
/// advanced use cases.

#[derive(Debug, Default)]
pub struct ImageFontPlugin;

impl Plugin for ImageFontPlugin {
    fn build(&self, app: &mut App) {
        app.init_asset::<ImageFont>()
            .init_asset_loader::<loader::ImageFontLoader>()
            .register_type::<ImageFont>()
            .register_type::<ImageFontText>()
            .add_systems(
                PostUpdate,
                sync_texts_with_font_changes
                    .before(AssetEventSystems)
                    .in_set(ImageFontSystems),
            );

        #[cfg(any(feature = "atlas_sprites", feature = "rendered"))]
        app.init_resource::<ReportedMissingCharacters>();

        #[cfg(feature = "rendered")]
        app.add_plugins(rendered::RenderedPlugin);

        #[cfg(feature = "bmf")]
        app.init_asset_loader::<loader::BmFontLoader>();

        #[cfg(feature = "atlas_sprites")]
        app.add_plugins(atlas_sprites::AtlasSpritesPlugin);
    }
}

/// A system set containing all systems related to the [`ImageFontPlugin`].
///
/// This can be used to group, disable, or reorder systems provided by
/// the plugin.
#[derive(Copy, Clone, Debug, Hash, PartialEq, Eq, SystemSet)]
pub struct ImageFontSystems;

/// An image font as well as the mapping of characters to regions inside it.
#[derive(Debug, Clone, Reflect, Asset, Default)]
#[reflect(opaque)]
#[non_exhaustive]
pub struct ImageFont {
    /// The layouts of the texture atlases describing the positioning and sizes
    /// of glyphs within the image font. This layout is used to map characters
    /// to regions within the texture.
    pub atlas_layouts: Vec<Handle<TextureAtlasLayout>>,
    /// The images that contain the font glyphs. Each glyph is a section of one
    /// of these textures, as defined by the `atlas_layout` and
    /// `atlas_character_map` fields.
    pub textures: Vec<Handle<Image>>,
    /// The information required to render the character `c` in
    /// `atlas_character_map[c]` is stored here.
    pub atlas_character_map: HashMap<char, ImageFontCharacter>,
    /// The [`ImageSampler`] the font's text is scaled with. The default is
    /// `nearest`, which scales an image without blurring, keeping the text
    /// crisp and pixellated.
    ///
    /// Pre-rendered text images get this sampler, and the glyphs of
    /// pre-rendered text scaled by [`ImageFontText::font_height`] are sampled
    /// from the font's textures with its filters. Sprite glyphs are sampled
    /// from the font's textures, which the loaders give this sampler.
    pub image_sampler: ImageSampler,
    /// The height of a line of text at the font's native size, in pixels, and
    /// the distance between the lines of multi-line text. Glyph vertical
    /// offsets are relative to the top of this line, and
    /// [`ImageFontText::font_height`] scales text relative to it.
    ///
    /// When `None`, the height of the tallest glyph in the rendered text is
    /// used instead.
    pub line_height: Option<u32>,
    /// The distance from the top of a line of text to its baseline, the line
    /// the glyphs sit on, at the font's native size, in pixels. Text whose
    /// [`ImageFontText::vertical_anchor`] is [`VerticalAnchor::Baseline`] is
    /// anchored on its first line's baseline.
    ///
    /// When `None`, the baseline is the bottom of the line (see
    /// [`Self::line_height`]).
    pub baseline: Option<u32>,
    /// The outline and glyph layers of each texture in `textures` that holds
    /// an outline around its glyphs, at the same index as the texture. These
    /// let the outline and the inside of the glyphs be drawn in different
    /// colors. A missing or `None` entry means the texture has no outline.
    pub outline_layers: Vec<Option<ImageFontOutlineLayers>>,
    /// The character drawn in place of characters the font has no glyph for,
    /// in texts without a [`ImageFontText::fallback_character`] of their own.
    /// It must be a character in `atlas_character_map`; otherwise it is
    /// ignored.
    ///
    /// When `None`, characters the font has no glyph for are left out of the
    /// text. Either way, a warning is logged the first time each such
    /// character is drawn with the font.
    pub fallback_character: Option<char>,
    /// Runs of characters drawn as one glyph, keyed by the run, e.g. `"fi"`
    /// drawn as `'ﬁ'`. Where several runs start at the same character, the
    /// longest one is drawn. A run whose glyph is not in
    /// `atlas_character_map` is ignored.
    ///
    /// These apply before [`Self::forms`] and before the built-in Arabic
    /// forms and lam-alef ligatures, and the characters of a run are not given
    /// forms.
    pub ligatures: HashMap<String, char>,
    /// The glyphs a joining letter is drawn with depending on whether it
    /// joins the letters next to it, as Unicode's joining types decide for
    /// Arabic, Syriac, N'Ko, Mongolian and other joining scripts. A form
    /// that is `None` or not in `atlas_character_map` is drawn with the
    /// built-in Arabic presentation form if the font has it, and otherwise
    /// with the letter itself. See [`ImageFontForms`].
    pub forms: HashMap<char, ImageFontForms>,
}

/// The glyphs a joining letter of an [`ImageFont`] is drawn with, by whether
/// it joins the letters before and after it in text order. Each is a
/// character of the font, such as a character in the Arabic Presentation
/// Forms blocks or in a Private Use Area.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
#[non_exhaustive]
pub struct ImageFontForms {
    /// The glyph of the letter when it joins neither neighbor.
    pub isolated: Option<char>,
    /// The glyph of the letter when it joins only the letter after it.
    pub initial: Option<char>,
    /// The glyph of the letter when it joins the letters before and after it.
    pub medial: Option<char>,
    /// The glyph of the letter when it joins only the letter before it.
    #[serde(rename = "final")]
    pub final_form: Option<char>,
}

impl ImageFontForms {
    /// Creates forms with the given glyphs, in the order isolated, initial,
    /// medial and final.
    #[must_use]
    pub fn new(
        isolated: Option<char>,
        initial: Option<char>,
        medial: Option<char>,
        final_form: Option<char>,
    ) -> Self {
        Self {
            isolated,
            initial,
            medial,
            final_form,
        }
    }
}

/// A font texture split into an outline layer and a glyph layer, so the
/// outline can be drawn in a different color than the inside of the glyphs.
/// Both layers have the same size and atlas layout as the texture they are
/// split from.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct ImageFontOutlineLayers {
    /// A white image whose alpha is the coverage of the outline and the glyph
    /// together.
    pub outline: Handle<Image>,
    /// A white image whose alpha is the coverage of the glyph.
    pub glyph: Handle<Image>,
}

impl ImageFont {
    /// Creates a character map and a texture atlas layout from a map of
    /// character rectangles.
    ///
    /// This method processes a map of characters to their bounding rectangles
    /// within a texture and generates both:
    /// 1. A character map (`atlas_character_map`) that maps each character to
    ///    its index in the texture atlas.
    /// 2. A texture atlas layout (`TextureAtlasLayout`) containing the bounding
    ///    rectangles of all characters.
    ///
    /// # Parameters
    /// - `size`: The size of the texture (width and height in pixels).
    /// - `char_rect_map`: A map of characters to their corresponding bounding
    ///   rectangles in the texture.
    ///
    /// # Returns
    /// A tuple containing:
    /// - `HashMap<char, ImageFontCharacter>`: A map of characters to their
    ///   atlas placement, including texture page index and character index.
    /// - `TextureAtlasLayout`: The texture atlas layout with the bounding
    ///   rectangles.
    fn mapped_atlas_layout_from_char_map(
        page: usize,
        size: UVec2,
        char_rect_mapping: impl Iterator<Item = (char, URect)>,
    ) -> (HashMap<char, ImageFontCharacter>, TextureAtlasLayout) {
        let mut atlas_character_map = HashMap::new();
        let mut atlas_layout = TextureAtlasLayout::new_empty(size);
        for (character, rect) in char_rect_mapping {
            atlas_character_map.insert(
                character,
                ImageFontCharacter {
                    page_index: page,
                    character_index: atlas_layout.add_texture(rect),
                    ..Default::default()
                },
            );
        }

        (atlas_character_map, atlas_layout)
    }

    /// Constructs an `ImageFont` instance from a precomputed atlas layout and
    /// character map.
    ///
    /// This function creates an `ImageFont` by combining the texture containing
    /// the font, a character map that maps characters to indices, a precomputed
    /// texture atlas layout, and an image sampler for scaling behavior.
    ///
    /// # Parameters
    /// - `texture`: A handle to the texture containing the font glyphs.
    /// - `atlas_character_map`: A map of characters to their indices in the
    ///   texture atlas.
    /// - `atlas_layout`: A handle to the texture atlas layout describing the
    ///   glyph bounds.
    /// - `image_sampler`: The image sampler used for scaling during rendering.
    ///
    /// # Returns
    /// An `ImageFont` instance ready to be used for rendering text.
    fn new(
        texture: Vec<Handle<Image>>,
        atlas_character_map: HashMap<char, ImageFontCharacter>,
        atlas_layout: Vec<Handle<TextureAtlasLayout>>,
        image_sampler: ImageSampler,
    ) -> Self {
        Self {
            atlas_layouts: atlas_layout,
            textures: texture,
            atlas_character_map,
            image_sampler,
            line_height: None,
            baseline: None,
            outline_layers: Vec::new(),
            fallback_character: None,
            ligatures: HashMap::new(),
            forms: HashMap::new(),
        }
    }

    /// Measures the size of `image_font_text` drawn with this font: the width
    /// of its widest line by its number of lines times the line height (see
    /// [`ImageFont::line_height`]), after wrapping at
    /// [`ImageFontText::max_width`] and with [`ImageFontText::font_height`]
    /// applied. This is the box the text is anchored, justified and wrapped
    /// in; glyphs drawn past their advance or their line extend past it.
    ///
    /// The size is in world units for sprite text and in pixels of the image
    /// for pre-rendered text. `settings` are the settings of the component
    /// the text is drawn with, such as an
    /// [`ImageFontSpriteText`](atlas_sprites::ImageFontSpriteText) or an
    /// [`ImageFontPreRenderedText`](rendered::ImageFontPreRenderedText).
    ///
    /// The text is measured with this font, whatever its
    /// [`ImageFontText::font`] is. Text with no characters the font can draw
    /// is zero wide.
    ///
    /// # Returns
    /// The text's size, or `None` if any of the font's texture atlas layouts
    /// is not in `texture_atlas_layouts`.
    #[cfg(any(feature = "rendered", feature = "atlas_sprites"))]
    #[must_use]
    pub fn measure(
        &self,
        image_font_text: &ImageFontText,
        settings: impl Into<TextMeasureSettings>,
        texture_atlas_layouts: &Assets<TextureAtlasLayout>,
    ) -> Option<Vec2> {
        let settings = settings.into();
        let render_config = render_context::RenderConfig {
            letter_spacing: settings.letter_spacing.to_f32(),
            apply_scaling: settings.scaling_mode.is_some(),
            scaling_mode: settings.scaling_mode.unwrap_or_default(),
            ..render_context::RenderConfig::default()
        };
        let render_context = render_context::RenderContext::new(
            self,
            image_font_text,
            render_config,
            texture_atlas_layouts,
        )?;
        Some(render_context.line_box_size())
    }

    /// The outline and glyph layers of the texture at `page_index`, if it
    /// holds an outline.
    #[cfg(any(feature = "rendered", feature = "atlas_sprites"))]
    fn page_outline_layers(&self, page_index: usize) -> Option<&ImageFontOutlineLayers> {
        self.outline_layers.get(page_index)?.as_ref()
    }

    /// Retrieves references to the font's textures.
    ///
    /// # Parameters
    /// - `image_assets`: The asset storage for images.
    ///
    /// # Returns
    /// A vector of references to the images in use by this font.
    ///
    /// # Errors
    /// Returns [`rendered::ImageFontRenderError::MissingTextureAsset`] if any
    /// of the font's textures is not in `image_assets`.
    #[cfg(feature = "rendered")]
    fn textures<'assets>(
        &self,
        image_assets: &'assets Assets<Image>,
    ) -> Result<Vec<&'assets Image>, rendered::ImageFontRenderError> {
        self.textures
            .iter()
            .map(|handle| {
                image_assets
                    .get(handle)
                    .ok_or(rendered::ImageFontRenderError::MissingTextureAsset)
            })
            .collect()
    }
}

/// Represents a character in an [`ImageFont`], storing metadata required for
/// rendering.
///
/// This struct contains information about a specific character in the font:
/// its location in the texture atlas and how it is placed and spaced in a line
/// of text.
///
/// # Fields
/// - `character_index`: The index of the character's glyph in the texture
///   atlas.
/// - `page_index`: The index of the texture atlas page where this character's
///   glyph is stored.
/// - `offsets`: Where the glyph is drawn relative to the pen position.
/// - `x_advance`: How far the pen moves after the character.
/// - `kernings`: Spacing adjustments between this character and the ones that
///   follow it.
///
/// # Future Considerations
/// This struct is designed to be extensible. In the future, it may include:
/// - **Stylistic Variants:** Alternative representations of characters.
#[derive(Clone, Debug, Default, Reflect)]
#[non_exhaustive]
pub struct ImageFontCharacter {
    /// The index of this character's glyph in the texture atlas given by
    /// `atlas_page`.
    ///
    /// This value corresponds to an entry in the [`TextureAtlasLayout`],
    /// determining the region of the texture where this character's glyph
    /// is located.
    pub character_index: usize,

    /// The index of the texture atlas page where this character's glyph is
    /// stored.
    ///
    /// When a font spans multiple textures, this field identifies which
    /// specific texture contains the glyph.
    pub page_index: usize,

    /// Where the glyph's top-left corner is drawn relative to the pen position
    /// at the top of the line, with y pointing up.
    pub offsets: Vec2,

    /// How much to advance the x position after rendering the character. `None`
    /// means use character width.
    pub x_advance: Option<f32>,

    /// Kerning information for this character. This is a map of following
    /// characters and the amount of kerning to apply between them.
    pub kernings: HashMap<char, f32>,
}

/// Text rendered using an [`ImageFont`].
#[derive(Debug, Clone, Reflect, Default, Component, Setters)]
#[reflect(Component, Default, Debug)]
#[setters(into)]
#[non_exhaustive]
pub struct ImageFontText {
    /// The string of text to be rendered. Each character in the string is
    /// mapped to a corresponding glyph in the associated [`ImageFont`].
    ///
    /// Each `\n` (or `\r\n`) starts a new line one line height (see
    /// [`ImageFont::line_height`]) below the previous line, as does each wrap
    /// at [`Self::max_width`]. [`Self::justify`] decides where each line
    /// starts, and the text's anchor positions the block of lines as a whole.
    pub text: String,
    /// The handle to the [`ImageFont`] used to render this text. The font's
    /// texture and atlas mapping determine how characters are displayed.
    pub font: Handle<ImageFont>,
    /// If set, overrides the height the font is rendered at. This should be an
    /// integer multiple of the 'native' height if you want pixel accuracy,
    /// but we allow float values for things like animations.
    ///
    /// Pre-rendered text is not rendered when this is not a finite number
    /// greater than zero.
    #[doc(alias = "line_height")]
    pub font_height: Option<f32>,
    /// The character drawn in place of characters the font has no glyph for.
    /// When `None`, or when the font has no glyph for this character either,
    /// the font's [`ImageFont::fallback_character`] is used.
    pub fallback_character: Option<char>,
    /// If set, lines wider than this are wrapped: each line is broken at the
    /// last whitespace before the word that would make it wider, and that
    /// word starts the next line. The whitespace at a wrap is left out.
    /// Words that are wider than this on a line of their own are handled as
    /// [`Self::long_word_wrap`] says.
    ///
    /// The width is that of the text as drawn, with [`Self::font_height`]
    /// applied: world units for sprite text and pixels of the image for
    /// pre-rendered text. A line's width is the sum of its characters'
    /// advances, so a glyph that extends past its advance can extend past
    /// the maximum width.
    ///
    /// When `None`, lines are only broken at newlines.
    pub max_width: Option<f32>,
    /// What happens to a word that is wider than [`Self::max_width`] on a
    /// line of its own. Without a `max_width`, this has no effect.
    ///
    /// The default value is [`LongWordWrap::Break`].
    pub long_word_wrap: LongWordWrap,
    /// How the lines are placed within the width of the widest line: from its
    /// left edge, centered, against its right edge, or from the edge the
    /// text's direction starts or ends at.
    ///
    /// The default value is [`TextJustify::Left`].
    pub justify: TextJustify,
    /// What the text's anchor positions vertically: the box of its lines, or
    /// its first line's baseline. UI text has no anchor and ignores this.
    ///
    /// The default value is [`VerticalAnchor::LineBox`].
    pub vertical_anchor: VerticalAnchor,
}

/// Marks any text where the underlying [`ImageFont`] asset has changed as
/// changed, which will cause it to be re-rendered.
///
/// It runs before [`AssetEventSystems`], so a font change made in one frame
/// re-renders its texts in the next.
#[expect(
    private_interfaces,
    reason = "Systems are only `pub` for the sake of allowing dependent crates to use them for ordering"
)]
pub fn sync_texts_with_font_changes(
    mut events: MessageReader<AssetEvent<ImageFont>>,
    mut query: Query<&mut ImageFontText>,
    mut changed_fonts: Local<CachedHashSet>,
) {
    // Extract relevant IDs from events
    for id in events.read().filter_map(extract_asset_id) {
        bevy_log::info!("Image font {id} finished loading; marking as dirty");
        changed_fonts.insert(id);
    }

    if changed_fonts.is_empty() {
        return;
    }

    // Update query for affected fonts
    for mut image_font_text in &mut query {
        if changed_fonts.contains(&image_font_text.font.id()) {
            image_font_text.set_changed();
        }
    }

    // Reset the local state
    changed_fonts.clear();
}

/// Logs, at debug level, that `image_font_text` can't be rendered yet because
/// its font is not in `Assets<ImageFont>`. The text is rendered once the font
/// loads, through [`sync_texts_with_font_changes`]; a font that fails to load is
/// reported by the asset server.
#[cfg(any(feature = "atlas_sprites", feature = "rendered"))]
fn log_font_not_loaded(image_font_text: &ImageFontText) {
    let font = &image_font_text.font;
    if let Some(path) = font.path() {
        bevy_log::debug!(
            "Image font {path} is not loaded yet; rendering [{}] once it is",
            image_font_text.text
        );
    } else {
        bevy_log::debug!(
            "Image font {} is not loaded yet; rendering [{}] once it is",
            font.id(),
            image_font_text.text
        );
    }
}

/// The characters a warning has been logged for by
/// [`report_missing_characters`], with the font that has no glyph for them.
#[cfg(any(feature = "atlas_sprites", feature = "rendered"))]
#[derive(bevy_ecs::resource::Resource, Debug, Default)]
pub(crate) struct ReportedMissingCharacters(HashSet<(AssetId<ImageFont>, char)>);

/// Logs a warning for each character of `image_font_text`, and for its
/// [`ImageFontText::fallback_character`], that `image_font` has no glyph for.
/// Each character is warned about once per font, as recorded in `reported`.
#[cfg(any(feature = "atlas_sprites", feature = "rendered"))]
fn report_missing_characters(
    image_font_text: &ImageFontText,
    image_font: &ImageFont,
    reported: &mut ReportedMissingCharacters,
) {
    let font_id = image_font_text.font.id();
    let font_name = || {
        image_font_text
            .font
            .path()
            .map_or_else(|| font_id.to_string(), ToString::to_string)
    };

    if let Some(character) = image_font_text.fallback_character
        && !image_font.atlas_character_map.contains_key(&character)
        && reported.0.insert((font_id, character))
    {
        bevy_log::warn!(
            "Image font {} has no glyph for {character:?}, the fallback character of text [{}]",
            font_name(),
            image_font_text.text
        );
    }

    let fallback_character = image_font.fallback_character_for(image_font_text);
    for line in image_font.filter_lines(image_font_text) {
        for character in line.missing_chars() {
            if !reported.0.insert((font_id, character)) {
                continue;
            }
            if let Some(fallback_character) = fallback_character {
                bevy_log::warn!(
                    "Image font {} has no glyph for {character:?} in text [{}]; drawing \
                     {fallback_character:?} in its place",
                    font_name(),
                    image_font_text.text
                );
            } else {
                bevy_log::warn!(
                    "Image font {} has no glyph for {character:?} in text [{}]; leaving it out",
                    font_name(),
                    image_font_text.text
                );
            }
        }
    }
}

/// Extracts the asset ID from an [`AssetEvent`] for an [`ImageFont`] asset.
///
/// This helper function processes asset events and retrieves the relevant
/// asset ID if the event indicates that the asset was either modified or
/// loaded. Other event types are ignored.
///
/// # Parameters
/// - `event`: An [`AssetEvent`] for an [`ImageFont`] asset. This event
///   represents changes to assets, such as when they are modified or loaded.
///
/// # Returns
/// An [`Option`] containing the asset ID if the event type is `Modified` or
/// `LoadedWithDependencies`; otherwise, `None`.
///
/// # Notes
/// - This function is used to track changes to `ImageFont` assets in order to
///   trigger updates in dependent components or systems.
/// - The other events are irrelevant to our needs.
#[inline]
fn extract_asset_id(event: &AssetEvent<ImageFont>) -> Option<AssetId<ImageFont>> {
    match *event {
        AssetEvent::Modified { id } | AssetEvent::LoadedWithDependencies { id } => Some(id),
        AssetEvent::Added { .. } | AssetEvent::Removed { .. } | AssetEvent::Unused { .. } => None,
    }
}

/// A cached set of asset IDs used for tracking changes to [`ImageFont`] assets.
///
/// This struct wraps a [`HashSet`] of asset IDs and is used  to temporarily
/// store and manage asset IDs during a single update cycle. It serves as a way
/// to avoid having to re-allocate a `HashSet` each time he sync function runs.
///
/// The cache is cleared at the end of each update cycle to ensure it does not
/// persist between runs.
///
/// # Notes
/// - This struct is primarily used in the [`sync_texts_with_font_changes`]
///   system to keep track of `ImageFont` assets that have been modified or
///   loaded.
#[derive(Default, Deref, DerefMut)]
struct CachedHashSet(HashSet<AssetId<ImageFont>>);

#[cfg(test)]
mod tests;
