//! This module provides functionality for rendering text as images in the Bevy
//! engine, utilizing custom image fonts. It includes components for
//! pre-rendering text for both in-world and UI contexts, as well as systems to
//! update and render the text when changes occur.
//!
//! Key Features:
//! - `ImageFontPreRenderedText` and `ImageFontPreRenderedUiText` components for
//!   in-world and UI text rendering, respectively.
//! - Systems for rendering text updates to `Sprite` or `ImageNode` components
//!   dynamically.
//! - Integrates with the `image` crate for low-level image manipulation.

use bevy_app::{App, Plugin, PostUpdate};
use bevy_asset::{AssetId, Assets, Handle, RenderAssetUsages};
use bevy_color::{Color, ColorToComponents as _, ColorToPacked as _, LinearRgba, Srgba};
use bevy_ecs::{
    change_detection::{DetectChanges as _, DetectChangesMut as _, Mut, Ref},
    component::Component,
    query::{Changed, Or},
    reflect::ReflectComponent,
    resource::Resource,
    schedule::IntoScheduleConfigs as _,
    system::{Query, Res, ResMut},
};
use bevy_image::{
    Image, ImageFilterMode, ImagePlugin, ImageSampler, ImageSamplerDescriptor, TextureAtlasLayout,
};
use bevy_math::{IRect, IVec2, Rect, URect, UVec2, Vec2};
use bevy_reflect::{Reflect, prelude::ReflectDefault};
use bevy_render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy_sprite::{Anchor, Sprite};
#[cfg(feature = "ui")]
use bevy_ui::widget::ImageNode;
use derive_setters::Setters;
use image::{ImageBuffer, Rgba};
use thiserror::Error;

use crate::render_context::{LineGlyph, RenderConfig, RenderContext};
use crate::{
    ImageFont, ImageFontScalingMode, ImageFontSystems, ImageFontText, LetterSpacing,
    ReportedMissingCharacters, log_font_not_loaded, report_missing_characters,
    sync_texts_with_font_changes,
};

/// Internal plugin for conveniently organizing the code related to this
/// module's feature.
#[derive(Default)]
pub(crate) struct RenderedPlugin;

impl Plugin for RenderedPlugin {
    fn build(&self, app: &mut App) {
        let default_sampler = app.get_added_plugins::<ImagePlugin>().first().map_or_else(
            || ImagePlugin::default().default_sampler,
            |image_plugin| image_plugin.default_sampler.clone(),
        );
        app.insert_resource(DefaultSampler(default_sampler))
            .register_type::<ImageFontPreRenderedText>();

        app.add_systems(
            PostUpdate,
            (render_text_to_sprite, anchor_line_boxes)
                .chain()
                .after(sync_texts_with_font_changes)
                .in_set(ImageFontSystems),
        );

        #[cfg(feature = "ui")]
        {
            use bevy_ui::widget::update_image_content_size_system;
            app.register_type::<ImageFontPreRenderedUiText>()
                .add_systems(
                    PostUpdate,
                    render_text_to_image_node
                        .in_set(ImageFontSystems)
                        .before(update_image_content_size_system)
                        .after(sync_texts_with_font_changes),
                );
        }
    }
}

/// The sampler that [`ImageSampler::Default`] stands for: the
/// [`ImagePlugin::default_sampler`] of the app, or Bevy's default when the
/// app has no `ImagePlugin` when [`RenderedPlugin`] is built.
#[derive(Resource, Debug, Clone)]
pub(crate) struct DefaultSampler(ImageSamplerDescriptor);

/// A component for displaying in-world text that has been pre-rendered using an
/// image font.
///
/// This component requires an `ImageFontText` component for determining its
/// font and text. It renders its text into an image and sets it as the texture
/// on its `Sprite` component. The `Sprite`'s color tints the whole image,
/// including any outline drawn in `outline_color`.
#[derive(Component, Debug, Clone, Reflect, Setters)]
#[reflect(Component, Default, Debug)]
#[setters(into)]
#[require(ImageFontText, Sprite, RenderedImage, LineBoxAnchor)]
#[non_exhaustive]
pub struct ImageFontPreRenderedText {
    /// The color the glyphs are drawn in, as a tint multiplied with the font
    /// texture.
    ///
    /// The default value is white, which draws the glyphs as they are in the
    /// font texture.
    pub color: Color,

    /// The color of the outline, for fonts whose textures hold an outline
    /// around their glyphs (see [`ImageFont::outline_layers`]).
    ///
    /// When `None`, the outline keeps the color it has in the font texture,
    /// tinted by `color` like the rest of the glyph. When set, every outline is
    /// drawn in this color first, then the inside of every glyph in `color` on
    /// top. Fonts without an outline ignore this setting.
    ///
    /// The default value is `None`.
    pub outline_color: Option<Color>,

    /// Determines a constant kerning between characters. The spacing is given
    /// at the font's native height and is scaled along with the rest of the
    /// text when [`ImageFontText::font_height`] is set.
    ///
    /// The default value is `LetterSpacing::Pixel(0)`.
    pub letter_spacing: LetterSpacing,

    /// Determines how fractional values are handled when the text is scaled
    /// to [`ImageFontText::font_height`]: each character's advance and glyph
    /// size are scaled and then truncated, rounded or kept as they are, and
    /// each glyph is drawn scaled at its place, as `ImageFontSpriteText` draws
    /// it.
    ///
    /// The default value is `ImageFontScalingMode::Rounded`.
    pub scaling_mode: ImageFontScalingMode,

    /// Whether the entity's [`Anchor`] is moved to the nearest whole pixel of
    /// the rendered image, so the image's edges lie on whole units whenever
    /// the entity's translation does. An image edge between two pixels makes
    /// the text render blurry. An anchor halfway between two pixels moves the
    /// image toward the bottom left, as `ImageFontSpriteText` glyphs do.
    ///
    /// The default value is `true`.
    pub pixel_snap: bool,
}

impl Default for ImageFontPreRenderedText {
    fn default() -> Self {
        Self {
            color: Color::WHITE,
            outline_color: None,
            letter_spacing: LetterSpacing::default(),
            scaling_mode: ImageFontScalingMode::default(),
            pixel_snap: true,
        }
    }
}

/// A component for displaying UI text that has been pre-rendered using an image
/// font.
///
/// This component requires an `ImageFontText` component for determining its
/// font and text. It renders its text into an image and sets it as the texture
/// on its `ImageNode` component. The `ImageNode`'s color tints the whole image,
/// including any outline drawn in `outline_color`.
#[derive(Component, Debug, Clone, Reflect, Setters)]
#[reflect(Component, Default, Debug)]
#[setters(into)]
#[cfg(feature = "ui")]
#[require(ImageFontText, ImageNode, RenderedImage)]
#[non_exhaustive]
pub struct ImageFontPreRenderedUiText {
    /// The color the glyphs are drawn in. See
    /// [`ImageFontPreRenderedText::color`].
    pub color: Color,

    /// The color of the outline of fonts that have one. See
    /// [`ImageFontPreRenderedText::outline_color`].
    pub outline_color: Option<Color>,

    /// The spacing between characters. See
    /// [`ImageFontPreRenderedText::letter_spacing`].
    pub letter_spacing: LetterSpacing,

    /// How the text is scaled to its font height. See
    /// [`ImageFontPreRenderedText::scaling_mode`].
    pub scaling_mode: ImageFontScalingMode,
}

#[cfg(feature = "ui")]
impl Default for ImageFontPreRenderedUiText {
    fn default() -> Self {
        Self {
            color: Color::WHITE,
            outline_color: None,
            letter_spacing: LetterSpacing::default(),
            scaling_mode: ImageFontScalingMode::default(),
        }
    }
}

/// The settings pre-rendered text is drawn with.
#[derive(Debug, Clone, Copy, PartialEq)]
struct TextStyle {
    /// The color the glyphs are tinted with.
    color: Color,
    /// The color of the outline of fonts that have one, if it is drawn in its
    /// own color.
    outline_color: Option<Color>,
    /// The spacing added to every character's advance, at the font's native
    /// size.
    letter_spacing: LetterSpacing,
    /// How fractional values are handled when the text is scaled to its font
    /// height.
    scaling_mode: ImageFontScalingMode,
}

impl Default for TextStyle {
    fn default() -> Self {
        Self {
            color: Color::WHITE,
            outline_color: None,
            letter_spacing: LetterSpacing::default(),
            scaling_mode: ImageFontScalingMode::default(),
        }
    }
}

impl From<&ImageFontPreRenderedText> for TextStyle {
    fn from(text: &ImageFontPreRenderedText) -> Self {
        Self {
            color: text.color,
            outline_color: text.outline_color,
            letter_spacing: text.letter_spacing,
            scaling_mode: text.scaling_mode,
        }
    }
}

#[cfg(feature = "ui")]
impl From<&ImageFontPreRenderedUiText> for TextStyle {
    fn from(text: &ImageFontPreRenderedUiText) -> Self {
        Self {
            color: text.color,
            outline_color: text.outline_color,
            letter_spacing: text.letter_spacing,
            scaling_mode: text.scaling_mode,
        }
    }
}

/// System that renders the [`ImageFontText`] of each entity with an
/// [`ImageFontPreRenderedText`] into its [`Sprite`], with the settings of its
/// `ImageFontPreRenderedText`. This system only runs when the `ImageFontText`
/// or the `ImageFontPreRenderedText` changes, or when the [`Anchor`] of the
/// text's line box changes, since the glyphs are snapped to whole pixels by it.
#[expect(
    private_interfaces,
    reason = "Systems are only `pub` for the sake of allowing dependent crates to use them for ordering"
)]
pub fn render_text_to_sprite(
    mut query: Query<
        (
            Ref<ImageFontText>,
            Ref<ImageFontPreRenderedText>,
            &mut Sprite,
            Option<&mut RenderedImage>,
            Mut<LineBoxAnchor>,
            &Anchor,
        ),
        Or<(
            Changed<ImageFontText>,
            Changed<ImageFontPreRenderedText>,
            Changed<Anchor>,
        )>,
    >,
    image_fonts: Res<Assets<ImageFont>>,
    mut images: ResMut<Assets<Image>>,
    layouts: Res<Assets<TextureAtlasLayout>>,
    default_sampler: Res<DefaultSampler>,
    mut reported_missing_characters: ResMut<ReportedMissingCharacters>,
) {
    render_text_to_image_holder(
        query.iter_mut().filter_map(
            |(image_font_text, pre_rendered, sprite, rendered_image, line_box_anchor, anchor)| {
                let line_box_anchor_value = line_box_anchor.line_box_anchor(*anchor);
                let rendered_for_anchor = line_box_anchor
                    .snapped_anchor_point
                    .is_some_and(|(anchor, _)| anchor == line_box_anchor_value);
                if !image_font_text.is_changed()
                    && !pre_rendered.is_changed()
                    && rendered_for_anchor
                {
                    return None;
                }
                Some((
                    image_font_text.into_inner(),
                    TextStyle::from(pre_rendered.into_inner()),
                    line_box_anchor_value,
                    sprite.into_inner(),
                    rendered_image.map(Mut::into_inner),
                    Some(line_box_anchor),
                ))
            },
        ),
        &image_fonts,
        &mut images,
        &layouts,
        &default_sampler.0,
        &mut reported_missing_characters,
    );
}

#[cfg(feature = "ui")]
/// System that renders the [`ImageFontText`] of each entity with an
/// [`ImageFontPreRenderedUiText`] into its [`ImageNode`], with the settings of
/// its `ImageFontPreRenderedUiText`. This system only runs when the
/// `ImageFontText` or the `ImageFontPreRenderedUiText` changes.
#[expect(
    private_interfaces,
    reason = "Systems are only `pub` for the sake of allowing dependent crates to use them for ordering"
)]
pub fn render_text_to_image_node(
    mut query: Query<
        (
            &ImageFontText,
            &ImageFontPreRenderedUiText,
            &mut ImageNode,
            Option<&mut RenderedImage>,
        ),
        Or<(Changed<ImageFontText>, Changed<ImageFontPreRenderedUiText>)>,
    >,
    image_fonts: Res<Assets<ImageFont>>,
    mut images: ResMut<Assets<Image>>,
    layouts: Res<Assets<TextureAtlasLayout>>,
    default_sampler: Res<DefaultSampler>,
    mut reported_missing_characters: ResMut<ReportedMissingCharacters>,
) {
    render_text_to_image_holder(
        query.iter_mut().map(
            |(image_font_text, pre_rendered, image_node, rendered_image)| {
                (
                    image_font_text,
                    TextStyle::from(pre_rendered),
                    Anchor::TOP_LEFT,
                    image_node.into_inner(),
                    rendered_image.map(Mut::into_inner),
                    None,
                )
            },
        ),
        &image_fonts,
        &mut images,
        &layouts,
        &default_sampler.0,
        &mut reported_missing_characters,
    );
}

/// Renders text into images and assigns the resulting image handles to their
/// holders.
///
/// This function is designed to work with any type that implements
/// [`ImageHandleHolder`], allowing it to be used with multiple components, such
/// as sprites and UI elements.
///
/// # Parameters
/// - `font_text_to_image_iter`: An iterator over each [`ImageFontText`], the
///   style to draw it with, the anchor of its line box that its glyphs are
///   snapped by, a mutable reference to the object implementing
///   [`ImageHandleHolder`] that receives the rendered image, the
///   [`RenderedImage`] of its entity, if it has one, and its
///   [`LineBoxAnchor`], if it has one.
/// - `image_fonts`: A reference to the font assets used for rendering.
/// - `images`: A mutable reference to the collection of image assets. This is
///   used to store the rendered images.
/// - `layouts`: A reference to the collection of texture atlas assets.
/// - `default_sampler`: The sampler that [`ImageSampler::Default`] stands for.
/// - `reported_missing_characters`: The characters already warned about as
///   missing from their font.
///
/// The function iterates over the provided items, renders the text for each
/// [`ImageFontText`], and stores the image with [`store_rendered_image`].
/// Characters the font has no glyph for are warned about once per font.
///
/// # Errors
/// If text rendering fails for an item, the corresponding holder is not
/// updated. A font that is not loaded yet is logged at debug level, since the
/// text is rendered again once it loads; every other failure is logged as an
/// error.
fn render_text_to_image_holder<'borrow>(
    font_text_to_image_iter: impl Iterator<
        Item = (
            &'borrow ImageFontText,
            TextStyle,
            Anchor,
            &'borrow mut (impl ImageHandleHolder + 'borrow),
            Option<&'borrow mut RenderedImage>,
            Option<Mut<'borrow, LineBoxAnchor>>,
        ),
    >,
    image_fonts: &Assets<ImageFont>,
    images: &mut Assets<Image>,
    layouts: &Assets<TextureAtlasLayout>,
    default_sampler: &ImageSamplerDescriptor,
    reported_missing_characters: &mut ReportedMissingCharacters,
) {
    for (image_font_text, style, anchor, image_handle_holder, rendered_image, line_box_anchor) in
        font_text_to_image_iter
    {
        bevy_log::debug!("Rendering [{}]", image_font_text.text);
        if let Some(image_font) = image_fonts.get(&image_font_text.font) {
            report_missing_characters(image_font_text, image_font, reported_missing_characters);
        }
        match render_text_to_image(
            image_font_text,
            style,
            anchor,
            image_fonts,
            images,
            layouts,
            default_sampler,
        ) {
            Ok(RenderedText {
                image,
                line_box,
                baseline_anchor_y,
                snapped_anchor_point,
            }) => {
                let image_size = image.size();
                store_rendered_image(image, image_handle_holder, rendered_image, images);
                if let Some(mut line_box_anchor) = line_box_anchor {
                    let snapped_anchor_point = Some((anchor, snapped_anchor_point));
                    if line_box_anchor.line_box != line_box
                        || line_box_anchor.image_size != image_size
                        || line_box_anchor.baseline_anchor_y != baseline_anchor_y
                        || line_box_anchor.snapped_anchor_point != snapped_anchor_point
                    {
                        line_box_anchor.line_box = line_box;
                        line_box_anchor.image_size = image_size;
                        line_box_anchor.baseline_anchor_y = baseline_anchor_y;
                        line_box_anchor.snapped_anchor_point = snapped_anchor_point;
                    }
                }
            }
            Err(ImageFontRenderError::MissingImageFontAsset) => {
                log_font_not_loaded(image_font_text);
            }
            Err(error) => {
                bevy_log::error!(
                    "Error when rendering image font text {:?}: {}",
                    image_font_text,
                    error
                );
            }
        }
    }
}

/// The anchor of a pre-rendered text's line box, and where that line box lies
/// in the text's image.
///
/// The image also holds any part of a glyph that extends past the line box, so
/// [`anchor_line_boxes`] sets the entity's [`Anchor`] to the point of the image
/// that lies at the line box's anchor. An `Anchor` that differs from the one
/// it last set is taken as the line box's new anchor.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
#[component(clone_behavior = Ignore)]
pub(crate) struct LineBoxAnchor {
    /// The line box, in fractions of the image's size from its top-left
    /// corner.
    line_box: Rect,
    /// The size of the image in pixels, or zero before the text is rendered.
    image_size: UVec2,
    /// The anchor y of the line box that lies at the text's first baseline,
    /// which replaces the vertical part of [`Self::anchor`], if the text is
    /// anchored on its baseline.
    baseline_anchor_y: Option<f32>,
    /// The anchor of the line box.
    anchor: Anchor,
    /// The anchor last set on the entity's [`Anchor`], if any.
    image_anchor: Option<Anchor>,
    /// The line box anchor the image's glyphs were snapped to whole pixels by,
    /// and the point of the image, in whole pixels from its top-left corner,
    /// that a pixel-snapped image places at that anchor. `None` before the
    /// text is rendered.
    snapped_anchor_point: Option<(Anchor, Vec2)>,
}

impl Default for LineBoxAnchor {
    fn default() -> Self {
        Self {
            line_box: UNIT_RECT,
            image_size: UVec2::ZERO,
            baseline_anchor_y: None,
            anchor: Anchor::default(),
            image_anchor: None,
            snapped_anchor_point: None,
        }
    }
}

impl LineBoxAnchor {
    /// The anchor of the line box when the entity's [`Anchor`] is `anchor`:
    /// `anchor` itself, unless it is the anchor [`anchor_line_boxes`] last set.
    fn line_box_anchor(&self, anchor: Anchor) -> Anchor {
        if self.image_anchor == Some(anchor) {
            self.anchor
        } else {
            anchor
        }
    }

    /// The point of the image that lies at the line box's anchor, as an
    /// anchor of the image. The anchor's vertical part is
    /// [`Self::baseline_anchor_y`] if it is set. An axis along which the line
    /// box spans the whole image keeps the line box's anchor unchanged.
    #[expect(
        clippy::float_cmp,
        reason = "only a line box that is exactly the whole image keeps the anchor unchanged"
    )]
    fn image_anchor(&self) -> Anchor {
        let Self {
            line_box,
            baseline_anchor_y,
            mut anchor,
            ..
        } = *self;
        if let Some(y) = baseline_anchor_y {
            anchor.0.y = y;
        }
        // Anchors point up and fractions of the image point down.
        let fraction = Vec2::new(anchor.x + 0.5, 0.5 - anchor.y);
        let point = line_box.min + fraction * line_box.size();
        let image_anchor = Vec2::new(point.x - 0.5, 0.5 - point.y);

        Anchor(Vec2::new(
            if line_box.min.x == 0.0 && line_box.max.x == 1.0 {
                anchor.x
            } else {
                image_anchor.x
            },
            if line_box.min.y == 0.0 && line_box.max.y == 1.0 {
                anchor.y
            } else {
                image_anchor.y
            },
        ))
    }

    /// The [`image_anchor`](Self::image_anchor) moved to the nearest whole
    /// pixel of the image. An anchor halfway between two pixels moves to the
    /// one toward the top right, which moves the image toward the bottom
    /// left. An axis along which the image has no pixels yet is left as is.
    ///
    /// When the image's glyphs were snapped by the line box's anchor, the
    /// anchor is the [`Self::snapped_anchor_point`] they were snapped to.
    fn snapped_image_anchor(&self) -> Anchor {
        if let Some((anchor, point)) = self.snapped_anchor_point
            && anchor == self.anchor
        {
            let size = self.image_size.as_vec2();
            return Anchor(Vec2::new(point.x / size.x - 0.5, 0.5 - point.y / size.y));
        }
        let anchor = self.image_anchor().0;
        let size = self.image_size.as_vec2();
        // Anchors are relative to the image's center, pixels to its bottom left.
        let snapped = ((anchor + 0.5) * size + 0.5).floor() / size - 0.5;

        Anchor(Vec2::new(
            if self.image_size.x == 0 {
                anchor.x
            } else {
                snapped.x
            },
            if self.image_size.y == 0 {
                anchor.y
            } else {
                snapped.y
            },
        ))
    }
}

/// System that sets the [`Anchor`] of each [`ImageFontPreRenderedText`] so its
/// line box, rather than its image, is anchored, snapped to a whole pixel of
/// the image when [`ImageFontPreRenderedText::pixel_snap`] is set.
#[expect(
    private_interfaces,
    reason = "Systems are only `pub` for the sake of allowing dependent crates to use them for ordering"
)]
pub fn anchor_line_boxes(
    mut query: Query<
        (&ImageFontPreRenderedText, &mut Anchor, &mut LineBoxAnchor),
        Or<(
            Changed<Anchor>,
            Changed<LineBoxAnchor>,
            Changed<ImageFontPreRenderedText>,
        )>,
    >,
) {
    for (pre_rendered_text, mut anchor, mut line_box_anchor) in &mut query {
        let line_box_anchor = line_box_anchor.bypass_change_detection();
        line_box_anchor.anchor = line_box_anchor.line_box_anchor(*anchor);
        let image_anchor = if pre_rendered_text.pixel_snap {
            line_box_anchor.snapped_image_anchor()
        } else {
            line_box_anchor.image_anchor()
        };
        line_box_anchor.image_anchor = Some(image_anchor);
        anchor.set_if_neq(image_anchor);
    }
}

/// The image an entity's text was last pre-rendered into.
#[derive(Component, Debug, Default)]
#[component(clone_behavior = Ignore)]
pub(crate) struct RenderedImage(Option<AssetId<Image>>);

/// Stores a rendered `image` and points `image_handle_holder` at it.
///
/// While the holder still shows the image recorded in `rendered_image`, and
/// that image has the same texture, view and sampler settings as `image`, it is
/// overwritten in place; otherwise `image` is added as a new asset and
/// recorded in `rendered_image`, if there is one.
///
/// Bevy's sprite materials keep drawing the GPU texture view and sampler an
/// image had when they were prepared, which the GPU image only keeps while
/// these settings are unchanged.
fn store_rendered_image(
    image: Image,
    image_handle_holder: &mut impl ImageHandleHolder,
    rendered_image: Option<&mut RenderedImage>,
    images: &mut Assets<Image>,
) {
    let holder_id = image_handle_holder.image_handle().id();
    let reusable_id = rendered_image
        .as_deref()
        .and_then(|rendered_image| rendered_image.0)
        .filter(|id| *id == holder_id)
        .filter(|id| {
            images.get(*id).is_some_and(|previous| {
                previous.texture_descriptor == image.texture_descriptor
                    && previous.texture_view_descriptor == image.texture_view_descriptor
                    && previous.sampler == image.sampler
            })
        });
    if let Some(mut reusable_image) = reusable_id.and_then(|id| images.get_mut(id)) {
        *reusable_image = image;
        return;
    }

    let handle = images.add(image);
    if let Some(rendered_image) = rendered_image {
        rendered_image.0 = Some(handle.id());
    }
    image_handle_holder.set_image_handle(handle);
}

/// Renders the text from an [`ImageFontText`] into a single image.
///
/// This function takes a reference to an [`ImageFontText`] component and
/// generates an image representation of the text. It applies font-specific
/// filtering, determines appropriate character placements, and composites the
/// final output.
///
/// # Parameters
/// - `image_font_text`: The text to render, along with its associated font.
/// - `style`: The colors, letter spacing and scaling mode to draw the text
///   with.
/// - `anchor`: The anchor of the text's line box, which the glyphs are snapped
///   to whole pixels by as sprite text with that anchor snaps them.
/// - `image_fonts`: The collection of available font assets.
/// - `images`: The collection of image assets used to retrieve font textures.
/// - `layouts`: The texture atlas layouts defining character positioning.
/// - `default_sampler`: The sampler that [`ImageSampler::Default`] stands for.
///
/// # Returns
/// The generated image and where its line box lies in it if successful, or an
/// error if rendering fails (e.g., due to missing assets).
///
/// # Behavior
/// - If the text is empty, a **1x1 transparent image** is returned to avoid
///   invalid texture sizes. Its line box is the whole image.
/// - A font height that is not a finite number greater than zero fails with
///   [`ImageFontRenderError::InvalidFontHeight`]. A font height small enough
///   to scale the image below 1 pixel gives an image at least 1 pixel wide and
///   tall.
/// - Text whose glyphs take up no space gives an image at least 1 pixel wide
///   and tall.
/// - Each glyph is placed and scaled to the text's font height as
///   `ImageFontSpriteText` places and scales it, and sampled from the font
///   texture in linear color with the filter of the font's
///   [`ImageFont::image_sampler`]: its magnification filter when the text
///   grows, and its minification filter when it shrinks.
/// - The image gets the font's [`ImageFont::image_sampler`].
/// - The function leverages [`RenderContext`] to compute character positions
///   and generate the image.
fn render_text_to_image(
    image_font_text: &ImageFontText,
    style: TextStyle,
    mut anchor: Anchor,
    image_fonts: &Assets<ImageFont>,
    images: &Assets<Image>,
    layouts: &Assets<TextureAtlasLayout>,
    default_sampler: &ImageSamplerDescriptor,
) -> Result<RenderedText, ImageFontRenderError> {
    if let Some(font_height) = image_font_text.font_height
        && !(font_height.is_finite() && font_height > 0.0)
    {
        return Err(ImageFontRenderError::InvalidFontHeight(font_height));
    }

    let (image_font, textures, render_context) =
        prepare_context(image_font_text, style, image_fonts, images, layouts)?;

    if let Some(y) = render_context.baseline_anchor_y() {
        anchor.0.y = y;
    }

    if render_context.is_empty() {
        // Can't make a 0x0 image, so make a 1x1 transparent black pixel
        return Ok(RenderedText {
            image: Image::new(
                Extent3d {
                    width: 1,
                    height: 1,
                    depth_or_array_layers: 1,
                },
                TextureDimension::D2,
                vec![0, 0, 0, 0],
                TextureFormat::Rgba8UnormSrgb,
                RenderAssetUsages::RENDER_WORLD,
            ),
            line_box: UNIT_RECT,
            baseline_anchor_y: render_context.baseline_anchor_y(),
            snapped_anchor_point: Vec2::new((anchor.x + 1.0).floor(), (-anchor.y).ceil()),
        });
    }

    let GlyphLayout {
        placements,
        size,
        line_box,
        snapped_anchor_point,
    } = layout_glyphs(&render_context, anchor);
    // A texture must be at least 1×1.
    let size = size.max(UVec2::ONE);
    let line_box = Rect {
        min: line_box.min / size.as_vec2(),
        max: line_box.max / size.as_vec2(),
    };
    let mut output_image = image::RgbaImage::new(size.x, size.y);
    let pages = page_buffers(image_font, &textures, images, style)?;
    let filter = sample_filter(
        &image_font.image_sampler,
        default_sampler,
        render_context.scale(),
    );

    render_glyphs_to_image(
        image_font,
        &placements,
        &mut output_image,
        &pages,
        style,
        filter,
    );

    let mut bevy_image = Image::new(
        Extent3d {
            width: output_image.width(),
            height: output_image.height(),
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        output_image.into_vec(),
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    );
    bevy_image.sampler = image_font.image_sampler.clone();

    Ok(RenderedText {
        image: bevy_image,
        line_box,
        baseline_anchor_y: render_context.baseline_anchor_y(),
        snapped_anchor_point,
    })
}

/// The rectangle from `(0, 0)` to `(1, 1)`.
const UNIT_RECT: Rect = Rect {
    min: Vec2::ZERO,
    max: Vec2::ONE,
};

/// Text rendered into an image.
#[derive(Debug)]
struct RenderedText {
    /// The image holding every glyph of the text.
    image: Image,
    /// The text's line box, in fractions of the image's size from its top-left
    /// corner. Glyphs that extend past the line box make the image larger than
    /// it.
    line_box: Rect,
    /// The anchor y of the line box that lies at the text's first baseline,
    /// if the text is anchored on its baseline (see
    /// [`RenderContext::baseline_anchor_y`]).
    baseline_anchor_y: Option<f32>,
    /// The point of the image, in whole pixels from its top-left corner, that
    /// a pixel-snapped image places at the anchor its glyphs were snapped by.
    snapped_anchor_point: Vec2,
}

/// The filter that samples a font texture scaled by `scale` the way `sampler`
/// filters a texture: its magnification filter when `scale` is above 1, and its
/// minification filter otherwise. [`ImageSampler::Default`] stands for
/// `default_sampler`.
fn sample_filter(
    sampler: &ImageSampler,
    default_sampler: &ImageSamplerDescriptor,
    scale: f32,
) -> ImageFilterMode {
    let descriptor = match *sampler {
        ImageSampler::Default => default_sampler,
        ImageSampler::Descriptor(ref descriptor) => descriptor,
    };
    if scale > 1.0 {
        descriptor.mag_filter
    } else {
        descriptor.min_filter
    }
}

/// Where a glyph is drawn in the rendered text image.
#[derive(Debug, Clone, Copy, PartialEq)]
struct GlyphPlacement {
    /// The character whose glyph is drawn.
    character: char,
    /// The glyph's region of its font texture.
    texture_rect: URect,
    /// The rectangle the glyph is drawn in, in pixels from the image's
    /// top-left corner.
    rect: Rect,
}

/// The glyphs of a text laid out at the text's font height.
#[derive(Debug, Clone, PartialEq)]
struct GlyphLayout {
    /// Where each glyph is drawn, in text order, so that where glyphs
    /// overlap, the later glyph is drawn on top, as in sprite text.
    placements: Vec<GlyphPlacement>,
    /// The size of the image that holds every glyph.
    size: UVec2,
    /// The line box, which spans the widest line's sum of advances by the line
    /// count times the line height, in pixels from the image's top-left
    /// corner.
    line_box: Rect,
    /// The point of the image that a pixel-snapped image places at the anchor
    /// the glyphs were snapped by, in whole pixels from its top-left corner.
    snapped_anchor_point: Vec2,
}

/// Positions every glyph of the filtered text, scaled to the text's font
/// height, where `ImageFontSpriteText` anchored at `anchor` places it relative
/// to its line box.
///
/// The image covers the line box as well as every pixel of any glyph that
/// extends past it, and its top-left corner lies on a whole pixel of the line
/// box's coordinates.
///
/// # Parameters
/// - `render_context`: The context providing the filtered text and font
///   metrics.
/// - `anchor`: The anchor of the line box, with the baseline applied, that the
///   glyphs are snapped to whole pixels by.
fn layout_glyphs(render_context: &RenderContext<'_>, anchor: Anchor) -> GlyphLayout {
    let mut placements = Vec::new();
    let line_box_size = render_context.line_box_size();
    let mut min = IVec2::ZERO;
    let mut max = line_box_size.ceil().as_ivec2();

    for (line_index, line) in render_context.line_glyphs().iter().enumerate() {
        let mut pen = render_context.line_start(line_index);

        let mut line_glyphs = line.iter().peekable();
        while let Some(&LineGlyph { character, column }) = line_glyphs.next() {
            let rect = render_context.line_box_glyph_rect(
                anchor,
                line_index,
                &mut pen,
                character,
                line_glyphs.peek().map(|next_glyph| next_glyph.character),
            );
            let pixels = covered_pixels(rect);
            if !pixels.is_empty() {
                min = min.min(pixels.min);
                max = max.max(pixels.max);
            }
            placements.push((
                (line_index, column),
                GlyphPlacement {
                    character,
                    texture_rect: render_context.glyph_rect(character),
                    rect,
                },
            ));
        }
    }
    placements.sort_by_key(|&(text_position, _)| text_position);

    let offset = -min.as_vec2();
    let placements = placements
        .into_iter()
        .map(|(_, placement)| GlyphPlacement {
            rect: Rect {
                min: placement.rect.min + offset,
                max: placement.rect.max + offset,
            },
            ..placement
        })
        .collect();

    GlyphLayout {
        placements,
        size: (max - min).as_uvec2(),
        line_box: Rect::from_corners(offset, offset + line_box_size),
        snapped_anchor_point: offset + render_context.snapped_anchor_point(anchor),
    }
}

/// The pixels whose centers lie in `rect`, which are the pixels the GPU draws
/// for a quad covering `rect`.
fn covered_pixels(rect: Rect) -> IRect {
    IRect {
        min: (rect.min - 0.5).ceil().as_ivec2(),
        max: (rect.max - 0.5).ceil().as_ivec2(),
    }
}

/// A font image's pixel data, borrowed from its [`Image`].
type ImageBufferRef<'image> = ImageBuffer<Rgba<u8>, &'image [u8]>;

/// Borrows the pixel data of an 8-bit RGBA image.
///
/// # Errors
/// Returns [`ImageFontRenderError::UnsupportedTextureFormat`] if the image is
/// not 8-bit RGBA, and [`ImageFontRenderError::MissingTextureData`] if it has
/// no data or too little of it.
fn image_buffer(image: &Image) -> Result<ImageBufferRef<'_>, ImageFontRenderError> {
    let format = image.texture_descriptor.format;
    if !matches!(
        format,
        TextureFormat::Rgba8Unorm | TextureFormat::Rgba8UnormSrgb
    ) {
        return Err(ImageFontRenderError::UnsupportedTextureFormat(format));
    }
    let data = image
        .data
        .as_ref()
        .ok_or(ImageFontRenderError::MissingTextureData)?;
    ImageBuffer::from_raw(image.width(), image.height(), data.as_slice())
        .ok_or(ImageFontRenderError::MissingTextureData)
}

/// Borrows the pixel data of each of the font's textures, along with their
/// outline layers when the text is drawn with an outline color.
fn page_buffers<'image>(
    image_font: &ImageFont,
    textures: &[&'image Image],
    images: &'image Assets<Image>,
    style: TextStyle,
) -> Result<Vec<PageBuffers<'image>>, ImageFontRenderError> {
    textures
        .iter()
        .enumerate()
        .map(|(page_index, texture)| {
            let texture = image_buffer(texture)?;
            let outline_layers = style
                .outline_color
                .and_then(|_| image_font.page_outline_layers(page_index))
                .map(|layers| {
                    let layer = |handle| {
                        let image = images
                            .get(handle)
                            .ok_or(ImageFontRenderError::MissingTextureAsset)?;
                        image_buffer(image)
                    };
                    Ok::<_, ImageFontRenderError>(OutlineLayerBuffers {
                        outline: layer(&layers.outline)?,
                        glyph: layer(&layers.glyph)?,
                    })
                })
                .transpose()?;
            Ok(PageBuffers {
                texture,
                outline_layers,
            })
        })
        .collect()
}

/// The images glyphs on one font texture are drawn from.
struct PageBuffers<'image> {
    /// The font texture.
    texture: ImageBufferRef<'image>,
    /// The texture's outline layers, when the text is drawn with an outline
    /// color and the texture has them.
    outline_layers: Option<OutlineLayerBuffers<'image>>,
}

/// The outline and glyph layers of a font texture. See
/// [`ImageFontOutlineLayers`](crate::ImageFontOutlineLayers).
struct OutlineLayerBuffers<'image> {
    /// The outline layer.
    outline: ImageBufferRef<'image>,
    /// The glyph layer.
    glyph: ImageBufferRef<'image>,
}

/// Draws each placed glyph into the output image buffer, blending it over the
/// glyphs drawn before it.
///
/// Glyphs are tinted with `style.color`. When the text has an outline color,
/// every outline is drawn first in that color, from the outline layers, and
/// then the inside of every glyph on top, from the glyph layers.
///
/// # Parameters
/// - `image_font`: The font asset containing glyph metadata and character maps.
/// - `placements`: Where to draw each glyph, from [`layout_glyphs`].
/// - `output_image`: The image buffer to which glyphs are rendered.
/// - `pages`: The images to draw from, one per font texture.
/// - `style`: The colors to draw the text in.
/// - `filter`: The filter the font textures are sampled with.
fn render_glyphs_to_image(
    image_font: &ImageFont,
    placements: &[GlyphPlacement],
    output_image: &mut ImageBuffer<Rgba<u8>, Vec<u8>>,
    pages: &[PageBuffers<'_>],
    style: TextStyle,
    filter: ImageFilterMode,
) {
    if let Some(outline_color) = style.outline_color {
        for placement in placements {
            let page_index = image_font.atlas_character_map[&placement.character].page_index;
            if let Some(ref layers) = pages[page_index].outline_layers {
                draw_glyph(
                    output_image,
                    &layers.outline,
                    placement,
                    outline_color,
                    filter,
                );
            }
        }
    }

    for placement in placements {
        let page_index = image_font.atlas_character_map[&placement.character].page_index;
        let page = &pages[page_index];
        let source = page
            .outline_layers
            .as_ref()
            .map_or(&page.texture, |layers| &layers.glyph);
        draw_glyph(output_image, source, placement, style.color, filter);
    }
}

/// Draws a placed glyph from `source`, tinted with `tint`, blending it over
/// the output image in linear color, the way sprites are blended over each
/// other. Each pixel whose center lies in the glyph's rectangle is sampled
/// from `source` with `filter`, as the GPU samples a sprite's texture. Pixels
/// outside the output image are skipped.
#[expect(
    clippy::cast_precision_loss,
    reason = "the magnitude of the numbers we're working on here are too small to lose anything"
)]
fn draw_glyph(
    output_image: &mut ImageBuffer<Rgba<u8>, Vec<u8>>,
    source: &ImageBufferRef<'_>,
    placement: &GlyphPlacement,
    tint: Color,
    filter: ImageFilterMode,
) {
    let tint = tint.to_linear();
    let texture_rect = placement.texture_rect.as_rect();
    let texels_per_pixel = texture_rect.size() / placement.rect.size();
    let pixels = covered_pixels(placement.rect);

    for y in pixels.min.y..pixels.max.y {
        for x in pixels.min.x..pixels.max.x {
            let (Ok(target_x), Ok(target_y)) = (u32::try_from(x), u32::try_from(y)) else {
                continue;
            };
            let Some(target) = output_image.get_pixel_mut_checked(target_x, target_y) else {
                continue;
            };
            let center = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
            let texel = texture_rect.min + (center - placement.rect.min) * texels_per_pixel;
            let sample = sample_texture(source, texel, filter);
            if sample.alpha <= 0.0 {
                continue;
            }
            *target = blend_over(*target, tint_color(sample, tint));
        }
    }
}

/// Samples `source` at `position`, in texels from its top-left corner, in
/// linear color without premultiplying alpha, as the GPU samples an sRGB
/// texture whose sampler clamps to its edges.
fn sample_texture(
    source: &ImageBufferRef<'_>,
    position: Vec2,
    filter: ImageFilterMode,
) -> LinearRgba {
    let clamp = |coordinate: i32, length: u32| {
        u32::try_from(coordinate)
            .unwrap_or(0)
            .min(length.saturating_sub(1))
    };
    let texel = |texel: IVec2| {
        to_linear(*source.get_pixel(
            clamp(texel.x, source.width()),
            clamp(texel.y, source.height()),
        ))
    };

    match filter {
        ImageFilterMode::Nearest => texel(position.floor().as_ivec2()),
        ImageFilterMode::Linear => {
            let position = position - 0.5;
            let top_left = position.floor();
            let weight = position - top_left;
            let top_left = top_left.as_ivec2();
            let mut sum = [0.0_f32; 4];
            for (offset, weight) in [
                (IVec2::new(0, 0), (1.0 - weight.x) * (1.0 - weight.y)),
                (IVec2::new(1, 0), weight.x * (1.0 - weight.y)),
                (IVec2::new(0, 1), (1.0 - weight.x) * weight.y),
                (IVec2::new(1, 1), weight.x * weight.y),
            ] {
                if weight <= 0.0 {
                    continue;
                }
                let color = texel(top_left + offset).to_f32_array();
                for (sum, channel) in sum.iter_mut().zip(color) {
                    *sum += channel * weight;
                }
            }
            LinearRgba::from_f32_array(sum)
        }
    }
}

/// Converts an sRGB pixel to linear color.
fn to_linear(pixel: Rgba<u8>) -> LinearRgba {
    let [red, green, blue, alpha] = pixel.0;
    LinearRgba::from(Srgba::rgba_u8(red, green, blue, alpha))
}

/// Multiplies a linear color by a tint, the way a sprite's color tints its
/// image.
fn tint_color(linear: LinearRgba, tint: LinearRgba) -> LinearRgba {
    LinearRgba::new(
        linear.red * tint.red,
        linear.green * tint.green,
        linear.blue * tint.blue,
        linear.alpha * tint.alpha,
    )
}

/// Blends `source` over the sRGB pixel `destination` in linear color with
/// premultiplied alpha, so that blending the result over a background gives
/// the same color as blending `destination` and then `source` over it.
fn blend_over(destination: Rgba<u8>, source: LinearRgba) -> Rgba<u8> {
    let destination = to_linear(destination);
    let source_alpha = source.alpha.clamp(0.0, 1.0);
    let destination_weight = destination.alpha * (1.0 - source_alpha);
    let alpha = source_alpha + destination_weight;
    if alpha <= 0.0 {
        return Rgba([0, 0, 0, 0]);
    }
    let channel = |source: f32, destination: f32| {
        (source * source_alpha + destination * destination_weight) / alpha
    };
    let blended = LinearRgba::new(
        channel(source.red, destination.red),
        channel(source.green, destination.green),
        channel(source.blue, destination.blue),
        alpha,
    );
    Rgba(Srgba::from(blended).to_u8_array())
}

/// Prepares the rendering context for image font text rendering.
///
/// This function retrieves the required font asset, associated textures, and
/// constructs a `RenderContext` for the given `ImageFontText`. It returns all
/// the necessary data to render the text as an image, including the font,
/// textures, and context with rendering configuration.
///
/// # Parameters
/// - `image_font_text`: The text and font information to render.
/// - `style`: The letter spacing and scaling mode the text is laid out with.
/// - `image_fonts`: The collection of available font assets.
/// - `images`: The collection of image assets used to retrieve font textures.
/// - `layouts`: The texture atlas layouts defining character positioning.
///
/// # Returns
/// A tuple containing:
/// - A reference to the `ImageFont` asset.
/// - A vector of references to the font's texture images.
/// - The constructed `RenderContext` for rendering.
///
/// # Errors
/// Returns an error if the font asset or required texture assets are missing.
fn prepare_context<'assets, 'image>(
    image_font_text: &'assets ImageFontText,
    style: TextStyle,
    image_fonts: &'assets Assets<ImageFont>,
    images: &'image Assets<Image>,
    layouts: &'assets Assets<TextureAtlasLayout>,
) -> Result<
    (
        &'assets ImageFont,
        Vec<&'image Image>,
        RenderContext<'assets>,
    ),
    ImageFontRenderError,
> {
    let image_font = image_fonts
        .get(&image_font_text.font)
        .ok_or(ImageFontRenderError::MissingImageFontAsset)?;
    let textures = image_font.textures(images)?;
    #[cfg_attr(
        not(feature = "atlas_sprites"),
        expect(
            clippy::needless_update,
            reason = "the update sets the fields only sprite text has"
        )
    )]
    let render_config = RenderConfig {
        letter_spacing: style.letter_spacing.to_f32(),
        offset_characters: true,
        apply_scaling: true,
        scaling_mode: style.scaling_mode,
        ..RenderConfig::default()
    };
    let render_context = RenderContext::new(image_font, image_font_text, render_config, layouts)
        .ok_or(ImageFontRenderError::MissingTextureAsset)?;
    Ok((image_font, textures, render_context))
}

/// Errors that can occur during the rendering of an `ImageFont`.
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum ImageFontRenderError {
    /// The `ImageFont` asset required for rendering was not loaded. Ensure
    /// that the font asset is correctly loaded into the Bevy app. This should
    /// happen automatically when using the `AssetLoader` to load the font
    /// asset.
    #[error("ImageFont asset not loaded")]
    MissingImageFontAsset,

    /// The texture asset associated with the `ImageFont` was not loaded. This
    /// could indicate an issue with the asset pipeline or a missing dependency.
    /// This should happen automatically when using the `AssetLoader` to
    /// load the font asset.
    #[error("Font texture asset not loaded")]
    MissingTextureAsset,

    /// A font texture has no CPU-side pixel data, or less than its size
    /// requires, such as a texture loaded with only
    /// [`RenderAssetUsages::RENDER_WORLD`](bevy_asset::RenderAssetUsages::RENDER_WORLD).
    #[error("font texture has no pixel data, or too little for its size")]
    MissingTextureData,

    /// The text's [`ImageFontText::font_height`] is not a finite number
    /// greater than zero.
    #[error("font height {0} is not a finite number greater than zero")]
    InvalidFontHeight(f32),

    /// A font texture is not in an 8-bit RGBA format, the only formats text
    /// can be pre-rendered from.
    #[error("font texture format {0:?} is not 8-bit RGBA")]
    UnsupportedTextureFormat(TextureFormat),
}

/// A helper trait that represents types that can hold an image handle.
///
/// This is used to abstract over different components (e.g., [`Sprite`] and
/// [`ImageNode`]) that need to store a handle to an image rendered from text.
trait ImageHandleHolder {
    /// The handle of the image that this holder shows.
    fn image_handle(&self) -> &Handle<Image>;

    /// Sets the handle for the image that this holder represents.
    ///
    /// This method is called after rendering text into an image
    /// to update the holder with the new image handle.
    ///
    /// # Parameters
    /// - `image`: The handle to the newly rendered image.
    fn set_image_handle(&mut self, image: Handle<Image>);
}

impl ImageHandleHolder for Sprite {
    fn image_handle(&self) -> &Handle<Image> {
        &self.image
    }

    fn set_image_handle(&mut self, image: Handle<Image>) {
        self.image = image;
    }
}

#[cfg(feature = "ui")]
impl ImageHandleHolder for ImageNode {
    fn image_handle(&self) -> &Handle<Image> {
        &self.image
    }

    fn set_image_handle(&mut self, image: Handle<Image>) {
        self.image = image;
    }
}

#[cfg(all(test, feature = "bmf"))]
mod tests {
    #![allow(clippy::unwrap_used, reason = "test code panics to indicate errors")]

    use core::iter;

    use bevy_app::App;
    use bevy_color::palettes::css;
    use bevy_ecs::{entity::Entity, system::RunSystemOnce as _};
    use bevy_log::Level;
    use image::{RgbaImage, imageops};

    use super::*;
    use crate::tests::utils::{
        BMFONT_BASELINE, BMFONT_LINE_HEIGHT, ExampleFont, initialize_app_with_font,
        initialize_app_with_loaded_example_font, levels_logged, wait_until_loaded,
    };
    use crate::{TextJustify, VerticalAnchor};

    fn render(
        app: &App,
        font: &Handle<ImageFont>,
        text: &str,
        font_height: Option<f32>,
    ) -> Result<RgbaImage, ImageFontRenderError> {
        render_with_style(app, font, text, font_height, TextStyle::default())
    }

    fn render_with_style(
        app: &App,
        font: &Handle<ImageFont>,
        text: &str,
        font_height: Option<f32>,
        style: TextStyle,
    ) -> Result<RgbaImage, ImageFontRenderError> {
        let image_font_text = ImageFontText {
            text: String::from(text),
            font: font.clone(),
            font_height,
            fallback_character: None,
            ..ImageFontText::default()
        };
        let image = render_bevy_image(app, &image_font_text, style)?;
        Ok(RgbaImage::from_raw(image.width(), image.height(), image.data.unwrap()).unwrap())
    }

    fn render_bevy_image(
        app: &App,
        image_font_text: &ImageFontText,
        style: TextStyle,
    ) -> Result<Image, ImageFontRenderError> {
        render_rendered_text(app, image_font_text, style).map(|rendered| rendered.image)
    }

    fn render_rendered_text(
        app: &App,
        image_font_text: &ImageFontText,
        style: TextStyle,
    ) -> Result<RenderedText, ImageFontRenderError> {
        let world = app.world();
        render_text_to_image(
            image_font_text,
            style,
            Anchor::TOP_LEFT,
            world.resource::<Assets<ImageFont>>(),
            world.resource::<Assets<Image>>(),
            world.resource::<Assets<TextureAtlasLayout>>(),
            &world.resource::<DefaultSampler>().0,
        )
    }

    fn set_font_sampler(app: &mut App, font: &Handle<ImageFont>, sampler: ImageSampler) {
        app.world_mut()
            .resource_mut::<Assets<ImageFont>>()
            .get_mut(font)
            .unwrap()
            .image_sampler = sampler;
    }

    /// Renders `text` with the font's sampler set to `sampler`.
    fn render_with_sampler(
        app: &mut App,
        font: &Handle<ImageFont>,
        text: &str,
        font_height: Option<f32>,
        sampler: ImageSampler,
    ) -> Image {
        set_font_sampler(app, font, sampler);
        let image_font_text = ImageFontText {
            text: String::from(text),
            font: font.clone(),
            font_height,
            fallback_character: None,
            ..ImageFontText::default()
        };
        render_bevy_image(app, &image_font_text, TextStyle::default()).unwrap()
    }

    /// Whether `image` has a pixel whose alpha is neither fully transparent
    /// nor fully opaque, which a linear filter produces at glyph edges and a
    /// nearest filter never does from a font without such pixels.
    fn has_blended_pixels(image: &Image) -> bool {
        image
            .data
            .as_ref()
            .unwrap()
            .as_chunks::<4>()
            .0
            .iter()
            .any(|&[_, _, _, alpha]| alpha != 0 && alpha != u8::MAX)
    }

    /// A sampler whose magnification and minification filters are `mag` and
    /// `min`.
    fn sampler_with(mag: ImageFilterMode, min: ImageFilterMode) -> ImageSampler {
        ImageSampler::Descriptor(ImageSamplerDescriptor {
            mag_filter: mag,
            min_filter: min,
            ..ImageSamplerDescriptor::default()
        })
    }

    #[test]
    fn rendered_image_gets_the_font_sampler() {
        let (mut app, font) = initialize_app_with_loaded_example_font(ExampleFont::Monospace);

        for sampler in [
            ImageSampler::linear(),
            ImageSampler::nearest(),
            ImageSampler::Default,
        ] {
            let image = render_with_sampler(&mut app, &font, "ABC", None, sampler.clone());
            assert_eq!(image.sampler, sampler);
            let image = render_with_sampler(&mut app, &font, "ABC", Some(30.0), sampler.clone());
            assert_eq!(image.sampler, sampler);
        }
    }

    #[test]
    fn font_height_samples_with_the_font_sampler_filters() {
        use ImageFilterMode::{Linear, Nearest};

        let (mut app, font) = initialize_app_with_loaded_example_font(ExampleFont::Monospace);
        let native = render_with_sampler(&mut app, &font, "ABC", None, ImageSampler::nearest());
        assert!(!has_blended_pixels(&native), "the font has blended pixels");
        let line_height = f32::from(u16::try_from(native.height()).unwrap());
        let grown = Some(line_height * 2.5);
        let shrunk = Some(line_height * 0.7);

        // Growing uses the magnification filter, shrinking the minification one.
        for (font_height, sampler, blended) in [
            (grown, sampler_with(Linear, Nearest), true),
            (grown, sampler_with(Nearest, Linear), false),
            (shrunk, sampler_with(Nearest, Linear), true),
            (shrunk, sampler_with(Linear, Nearest), false),
        ] {
            let image = render_with_sampler(&mut app, &font, "ABC", font_height, sampler.clone());
            assert_eq!(
                has_blended_pixels(&image),
                blended,
                "{font_height:?} {sampler:?}"
            );
        }
    }

    #[test]
    fn default_sampler_samples_with_the_image_plugin_default_sampler() {
        let (mut app, font) = initialize_app_with_loaded_example_font(ExampleFont::Monospace);
        let native = render(&app, &font, "ABC", None).unwrap();
        let line_height = f32::from(u16::try_from(native.height()).unwrap());
        let font_height = Some(line_height * 2.5);

        // Without an `ImagePlugin`, Bevy's default sampler is linear.
        let image = render_with_sampler(&mut app, &font, "ABC", font_height, ImageSampler::Default);
        assert!(has_blended_pixels(&image));

        app.insert_resource(DefaultSampler(ImageSamplerDescriptor::nearest()));
        let image = render_with_sampler(&mut app, &font, "ABC", font_height, ImageSampler::Default);
        assert!(!has_blended_pixels(&image));
    }

    /// A 2×1 texture of an opaque white texel and a transparent black one.
    fn white_and_transparent_texture() -> RgbaImage {
        RgbaImage::from_raw(2, 1, vec![255, 255, 255, 255, 0, 0, 0, 0]).unwrap()
    }

    fn sample(texture: &RgbaImage, position: Vec2, filter: ImageFilterMode) -> LinearRgba {
        let source = ImageBufferRef::from_raw(
            texture.width(),
            texture.height(),
            texture.as_raw().as_slice(),
        )
        .unwrap();
        sample_texture(&source, position, filter)
    }

    #[test]
    fn linear_sampling_filters_in_linear_color_without_premultiplied_alpha() {
        let texture = white_and_transparent_texture();

        // Halfway between the centers of the two texels.
        let sampled = sample(&texture, Vec2::new(1.0, 0.5), ImageFilterMode::Linear);

        assert_eq!(sampled, LinearRgba::new(0.5, 0.5, 0.5, 0.5));
    }

    #[test]
    fn linear_sampling_clamps_to_the_texture_edges() {
        let texture = white_and_transparent_texture();

        let left = sample(&texture, Vec2::new(0.2, 0.5), ImageFilterMode::Linear);
        let right = sample(&texture, Vec2::new(1.8, 0.5), ImageFilterMode::Linear);

        assert_eq!(left, LinearRgba::WHITE);
        assert_eq!(right, LinearRgba::NONE);
    }

    #[test]
    fn nearest_sampling_takes_the_texel_under_the_position() {
        let texture = white_and_transparent_texture();

        let left = sample(&texture, Vec2::new(0.9, 0.5), ImageFilterMode::Nearest);
        let right = sample(&texture, Vec2::new(1.1, 0.5), ImageFilterMode::Nearest);

        assert_eq!(left, LinearRgba::WHITE);
        assert_eq!(right, LinearRgba::NONE);
    }

    #[test]
    fn font_height_scales_each_advance_by_the_scaling_mode() {
        let (app, font) = initialize_app_with_loaded_example_font(ExampleFont::Monospace);
        let image_font_text = ImageFontText::default()
            .text("AAAA")
            .font(font.clone())
            .font_height(15.0);

        // The glyphs advance 5 pixels plus the spacing of 1, scaled by 1.25 to
        // 7.5, which is truncated to 7, rounded to 8 or kept as it is.
        for (scaling_mode, width) in [
            (ImageFontScalingMode::Truncated, 28),
            (ImageFontScalingMode::Rounded, 32),
            (ImageFontScalingMode::Smooth, 30),
        ] {
            let pre_rendered_text = ImageFontPreRenderedText::default()
                .letter_spacing(LetterSpacing::Pixel(1))
                .scaling_mode(scaling_mode);
            let image =
                render_bevy_image(&app, &image_font_text, TextStyle::from(&pre_rendered_text))
                    .unwrap();
            assert_eq!(image.size(), UVec2::new(width, 15), "{scaling_mode:?}");

            let world = app.world();
            let measured = world
                .resource::<Assets<ImageFont>>()
                .get(&font)
                .unwrap()
                .measure(
                    &image_font_text,
                    &pre_rendered_text,
                    world.resource::<Assets<TextureAtlasLayout>>(),
                )
                .unwrap();
            assert_eq!(measured, image.size().as_vec2(), "{scaling_mode:?}");
        }
    }

    /// Checks that each glyph of `image_font_text`, pre-rendered for a line
    /// box anchored at `anchor`, lies where sprite text anchored at `anchor`
    /// places it, relative to the point of the image that a pixel-snapped
    /// image places at the anchor.
    #[cfg(feature = "atlas_sprites")]
    fn assert_glyphs_placed_as_sprite_text(
        app: &App,
        image_font_text: &ImageFontText,
        style: TextStyle,
        anchor: Anchor,
    ) {
        let world = app.world();
        let image_fonts = world.resource::<Assets<ImageFont>>();
        let images = world.resource::<Assets<Image>>();
        let layouts = world.resource::<Assets<TextureAtlasLayout>>();

        let (_, _, rendered_context) =
            prepare_context(image_font_text, style, image_fonts, images, layouts).unwrap();
        let mut snapped_anchor = anchor;
        if let Some(y) = rendered_context.baseline_anchor_y() {
            snapped_anchor.0.y = y;
        }
        let layout = layout_glyphs(&rendered_context, snapped_anchor);

        let image_font = image_fonts.get(&image_font_text.font).unwrap();
        let sprite_context = RenderContext::new(
            image_font,
            image_font_text,
            RenderConfig {
                text_anchor: anchor,
                offset_characters: true,
                apply_scaling: true,
                scaling_mode: style.scaling_mode,
                letter_spacing: style.letter_spacing.to_f32(),
                ..RenderConfig::default()
            },
            layouts,
        )
        .unwrap();

        let mut sprite_glyphs = Vec::new();
        for (line_index, line) in sprite_context.line_glyphs().iter().enumerate() {
            let mut x_pos = sprite_context.line_start(line_index);
            let mut line_glyphs = line.iter().peekable();
            while let Some(&LineGlyph { character, column }) = line_glyphs.next() {
                let transform = sprite_context.sprite_transform(
                    line_index,
                    &mut x_pos,
                    character,
                    line_glyphs.peek().map(|next_glyph| next_glyph.character),
                );
                let size = sprite_context.glyph_rect(character).size().as_vec2()
                    * transform.scale.truncate();
                let sprite_bottom_left = transform.translation.truncate() - size / 2.0;
                sprite_glyphs.push(((line_index, column), character, sprite_bottom_left));
            }
        }
        // The placements are in text order.
        sprite_glyphs.sort_by_key(|&(text_position, _, _)| text_position);

        assert_eq!(layout.placements.len(), sprite_glyphs.len());
        for (placement, (_, character, sprite_bottom_left)) in
            layout.placements.iter().zip(sprite_glyphs)
        {
            let rect = placement.rect;
            let rendered_bottom_left = Vec2::new(
                rect.min.x - layout.snapped_anchor_point.x,
                layout.snapped_anchor_point.y - rect.max.y,
            );
            assert_eq!(placement.character, character);
            assert!(
                rendered_bottom_left.abs_diff_eq(sprite_bottom_left, 1e-4),
                "{character:?} of {:?} at {:?} anchored at {anchor:?} with {:?}: \
                 {rendered_bottom_left} != {sprite_bottom_left}",
                image_font_text.text,
                image_font_text.font_height,
                style.scaling_mode,
            );
        }
    }

    #[test]
    #[cfg(feature = "atlas_sprites")]
    fn glyphs_are_snapped_where_sprite_text_with_the_same_anchor_snaps_them() {
        let (app, font) = initialize_app_with_loaded_example_font(ExampleFont::BmFont);

        for text in ["Hello", "Sphinx of\nblack quartz,", "שלום (Hello) 12\nאבג"] {
            for font_height in [None, Some(45.0), Some(50.0)] {
                for scaling_mode in [ImageFontScalingMode::Rounded, ImageFontScalingMode::Smooth] {
                    for anchor in [
                        Anchor::CENTER,
                        Anchor::TOP_LEFT,
                        Anchor::BOTTOM_RIGHT,
                        Anchor::TOP_CENTER,
                        Anchor::CENTER_RIGHT,
                    ] {
                        let mut image_font_text = ImageFontText::default()
                            .text(text)
                            .font(font.clone())
                            .justify(TextJustify::Center);
                        image_font_text.font_height = font_height;
                        let style = TextStyle {
                            scaling_mode,
                            ..TextStyle::default()
                        };
                        assert_glyphs_placed_as_sprite_text(&app, &image_font_text, style, anchor);
                    }
                }
            }
        }
    }

    #[test]
    #[cfg(feature = "atlas_sprites")]
    fn glyphs_of_baseline_anchored_text_are_snapped_by_the_baseline() {
        let (app, font) = initialize_app_with_loaded_example_font(ExampleFont::BmFont);
        let image_font_text = ImageFontText::default()
            .text("Hello")
            .font(font)
            .font_height(45.0)
            .vertical_anchor(VerticalAnchor::Baseline);

        assert_glyphs_placed_as_sprite_text(
            &app,
            &image_font_text,
            TextStyle::default(),
            Anchor::CENTER,
        );
    }

    #[test]
    fn changing_the_anchor_renders_the_glyphs_snapped_by_the_new_anchor() {
        let (mut app, entity) = spawn_bmfont_sprite_text_with(
            "Hello",
            Anchor::TOP_LEFT,
            ImageFontPreRenderedText::default().scaling_mode(ImageFontScalingMode::Smooth),
            Some(45.0),
        );

        *app.world_mut().get_mut::<Anchor>(entity).unwrap() = Anchor::CENTER;
        app.update();
        // A frame after the anchor is set, the anchor of the image is set.
        app.update();

        let world = app.world();
        let line_box_anchor = world.get::<LineBoxAnchor>(entity).unwrap();
        assert_eq!(line_box_anchor.anchor, Anchor::CENTER);
        assert_eq!(
            line_box_anchor
                .snapped_anchor_point
                .map(|(anchor, _)| anchor),
            Some(Anchor::CENTER)
        );

        let image_font_text = world.get::<ImageFontText>(entity).unwrap();
        let style = TextStyle::from(world.get::<ImageFontPreRenderedText>(entity).unwrap());
        let rendered = |anchor| {
            render_text_to_image(
                image_font_text,
                style,
                anchor,
                world.resource::<Assets<ImageFont>>(),
                world.resource::<Assets<Image>>(),
                world.resource::<Assets<TextureAtlasLayout>>(),
                &world.resource::<DefaultSampler>().0,
            )
            .unwrap()
            .image
            .data
        };
        assert_ne!(rendered(Anchor::CENTER), rendered(Anchor::TOP_LEFT));
        let image = &world.get::<Sprite>(entity).unwrap().image;
        let image = world.resource::<Assets<Image>>().get(image).unwrap();
        assert_eq!(image.data, rendered(Anchor::CENTER));
    }

    #[test]
    fn setting_the_anchor_of_the_image_does_not_render_the_text_again() {
        use bevy_asset::AssetEvent;
        use bevy_ecs::message::Messages;

        let (mut app, entity) = spawn_bmfont_sprite_text("Hello", Anchor::CENTER);
        let image = app.world().get::<Sprite>(entity).unwrap().image.id();

        for _ in 0..3 {
            let mut cursor = app
                .world()
                .resource::<Messages<AssetEvent<Image>>>()
                .get_cursor_current();
            app.update();
            let messages = app.world().resource::<Messages<AssetEvent<Image>>>();
            assert!(
                !cursor
                    .read(messages)
                    .any(|message| message.is_modified(image)),
                "the text was rendered again"
            );
        }
    }

    #[test]
    fn pixel_snapped_anchor_is_the_point_the_glyphs_were_snapped_by() {
        // "Hello" at a font height of 45 with smooth scaling has a line box
        // 88.75 pixels wide, whose center lies on a fraction of a pixel.
        let (app, entity) = spawn_bmfont_sprite_text_with(
            "Hello",
            Anchor::CENTER,
            ImageFontPreRenderedText::default().scaling_mode(ImageFontScalingMode::Smooth),
            Some(45.0),
        );

        let world = app.world();
        let line_box_anchor = world.get::<LineBoxAnchor>(entity).unwrap();
        let (_, point) = line_box_anchor.snapped_anchor_point.unwrap();
        let size = line_box_anchor.image_size.as_vec2();
        assert_eq!(
            anchor(&app, entity),
            Vec2::new(point.x / size.x - 0.5, 0.5 - point.y / size.y)
        );
    }

    #[test]
    fn default_sampler_comes_from_the_image_plugin() {
        let mut app = App::new();
        app.add_plugins((
            bevy_app::TaskPoolPlugin::default(),
            bevy_asset::AssetPlugin::default(),
            ImagePlugin::default_nearest(),
            crate::ImageFontPlugin,
        ));

        assert_eq!(
            app.world().resource::<DefaultSampler>().0,
            ImageSamplerDescriptor::nearest()
        );
    }

    #[test]
    fn changing_the_font_sampler_renders_the_text_again() {
        let (mut app, font) = initialize_app_with_loaded_example_font(ExampleFont::Monospace);
        let entity = app
            .world_mut()
            .spawn((
                ImageFontPreRenderedText::default(),
                ImageFontText::default().text("ABC").font(font.clone()),
            ))
            .id();
        app.update();

        set_font_sampler(&mut app, &font, ImageSampler::linear());
        // The font change re-renders the text in the frame after it is made.
        app.update();
        app.update();

        let world = app.world();
        let image = &world.get::<Sprite>(entity).unwrap().image;
        let image = world.resource::<Assets<Image>>().get(image).unwrap();
        assert_eq!(image.sampler, ImageSampler::linear());
    }

    fn glyph(app: &App, font: &Handle<ImageFont>, character: char) -> RgbaImage {
        let world = app.world();
        let image_font = world.resource::<Assets<ImageFont>>().get(font).unwrap();
        let image_font_character = &image_font.atlas_character_map[&character];
        let rect = world
            .resource::<Assets<TextureAtlasLayout>>()
            .get(&image_font.atlas_layouts[image_font_character.page_index])
            .unwrap()
            .textures[image_font_character.character_index];
        let texture = world
            .resource::<Assets<Image>>()
            .get(&image_font.textures[image_font_character.page_index])
            .unwrap();
        let texture = RgbaImage::from_raw(
            texture.width(),
            texture.height(),
            texture.data.clone().unwrap(),
        )
        .unwrap();
        imageops::crop_imm(
            &texture,
            rect.min.x,
            rect.min.y,
            rect.width(),
            rect.height(),
        )
        .to_image()
    }

    #[test]
    fn renders_text_whose_advances_exceed_glyph_widths() {
        let (app, font) = initialize_app_with_loaded_example_font(ExampleFont::BmFont);

        // The advances of "Hello" add up to 71, while its glyphs are only 63
        // wide in total.
        let image = render(&app, &font, "Hello", None).unwrap();

        assert_eq!(image.dimensions(), (71, 36));
    }

    fn render_with_spacing(
        app: &App,
        font: &Handle<ImageFont>,
        text: &str,
        font_height: Option<f32>,
        letter_spacing: LetterSpacing,
    ) -> RgbaImage {
        render_with_style(
            app,
            font,
            text,
            font_height,
            TextStyle {
                letter_spacing,
                ..TextStyle::default()
            },
        )
        .unwrap()
    }

    #[test]
    fn letter_spacing_is_added_to_every_advance() {
        let (app, font) = initialize_app_with_loaded_example_font(ExampleFont::BmFont);
        let glyph = glyph(&app, &font, '.');

        let image = render_with_spacing(&app, &font, "..", None, LetterSpacing::Pixel(4));

        // "." advances 9 plus the spacing of 4, and is offset by (2, 26).
        assert_eq!(image.dimensions(), (26, 36));
        for (x, y, &pixel) in image.enumerate_pixels() {
            let glyph_left = [2, 15]
                .into_iter()
                .find(|left| (*left..left + glyph.width()).contains(&x));
            let expected = match glyph_left {
                Some(left) if (26..26 + glyph.height()).contains(&y) => {
                    *glyph.get_pixel(x - left, y - 26)
                }
                _ => Rgba([0, 0, 0, 0]),
            };
            assert_eq!(pixel, expected, "pixel ({x}, {y})");
        }
    }

    #[test]
    fn floating_letter_spacing_is_added_to_every_advance() {
        let (app, font) = initialize_app_with_loaded_example_font(ExampleFont::BmFont);

        let image = render_with_spacing(&app, &font, "Hello", None, LetterSpacing::Floating(1.5));

        // The advances of "Hello" add up to 71, plus 5 × 1.5, rounded.
        assert_eq!(image.dimensions(), (79, 36));
    }

    #[test]
    fn negative_letter_spacing_narrows_the_text() {
        let (app, font) = initialize_app_with_loaded_example_font(ExampleFont::BmFont);

        let glyph = glyph(&app, &font, '.');

        let image = render_with_spacing(&app, &font, "..", None, LetterSpacing::Pixel(-2));

        // "." advances 9 minus 2, and the second "." is offset by 2 from 7.
        assert!(2 + 7 + glyph.width() <= 14, "{}", glyph.width());
        assert_eq!(image.dimensions(), (14, 36));
        for (x, y, &pixel) in glyph.enumerate_pixels() {
            assert_eq!(*image.get_pixel(9 + x, 26 + y), pixel, "({x}, {y})");
        }
    }

    #[test]
    fn letter_spacing_is_scaled_with_font_height() {
        let (app, font) = initialize_app_with_loaded_example_font(ExampleFont::BmFont);

        let image = render_with_spacing(&app, &font, "..", Some(72.0), LetterSpacing::Pixel(4));

        assert_eq!(image.dimensions(), (52, 72));
    }

    #[test]
    fn changing_the_letter_spacing_renders_the_text_again() {
        let (mut app, font) = initialize_app_with_loaded_example_font(ExampleFont::BmFont);
        let entity = app
            .world_mut()
            .spawn((
                ImageFontPreRenderedText::default(),
                ImageFontText::default().text("..").font(font),
            ))
            .id();
        app.update();

        app.world_mut()
            .get_mut::<ImageFontPreRenderedText>(entity)
            .unwrap()
            .letter_spacing = LetterSpacing::Pixel(4);
        app.update();

        let world = app.world();
        let image = &world.get::<Sprite>(entity).unwrap().image;
        let image = world.resource::<Assets<Image>>().get(image).unwrap();
        assert_eq!(image.size(), UVec2::new(26, 36));
    }

    #[cfg(feature = "ui")]
    #[test]
    fn ui_text_is_rendered_with_its_letter_spacing() {
        let (mut app, font) = initialize_app_with_loaded_example_font(ExampleFont::BmFont);
        let entity = app
            .world_mut()
            .spawn((
                ImageFontPreRenderedUiText::default().letter_spacing(LetterSpacing::Pixel(4)),
                ImageFontText::default().text("..").font(font),
            ))
            .id();
        app.update();

        let world = app.world();
        let image = &world.get::<ImageNode>(entity).unwrap().image;
        let image = world.resource::<Assets<Image>>().get(image).unwrap();
        assert_eq!(image.size(), UVec2::new(26, 36));
    }

    #[test]
    fn sprite_without_pre_rendered_text_is_not_rendered_onto() {
        let (mut app, font) = initialize_app_with_loaded_example_font(ExampleFont::BmFont);
        let entity = app
            .world_mut()
            .spawn((
                Sprite::default(),
                ImageFontText::default().text("..").font(font),
            ))
            .id();
        app.update();

        let world = app.world();
        assert_eq!(
            world.get::<Sprite>(entity).unwrap().image,
            Sprite::default().image
        );
    }

    #[cfg(feature = "ui")]
    #[test]
    fn image_node_without_pre_rendered_ui_text_is_not_rendered_onto() {
        let (mut app, font) = initialize_app_with_loaded_example_font(ExampleFont::BmFont);
        let entity = app
            .world_mut()
            .spawn((
                ImageNode::default(),
                ImageFontText::default().text("..").font(font),
            ))
            .id();
        app.update();

        let world = app.world();
        assert_eq!(
            world.get::<ImageNode>(entity).unwrap().image,
            ImageNode::default().image
        );
    }

    #[test]
    fn glyphs_are_drawn_at_their_offsets() {
        let (app, font) = initialize_app_with_loaded_example_font(ExampleFont::BmFont);
        let glyph = glyph(&app, &font, '.');
        assert!(glyph.pixels().any(|pixel| pixel[3] > 0));

        let image = render(&app, &font, ".", None).unwrap();

        // "." advances 9, the line is 36 tall, and the glyph is offset by (2, 26).
        assert_eq!(image.dimensions(), (9, 36));
        for (x, y, &pixel) in image.enumerate_pixels() {
            let expected =
                if (2..2 + glyph.width()).contains(&x) && (26..26 + glyph.height()).contains(&y) {
                    *glyph.get_pixel(x - 2, y - 26)
                } else {
                    Rgba([0, 0, 0, 0])
                };
            assert_eq!(pixel, expected, "pixel ({x}, {y})");
        }
    }

    fn render_line_box(text: &str, font_height: Option<f32>) -> (UVec2, Rect) {
        let (app, font) = initialize_app_with_loaded_example_font(ExampleFont::BmFont);
        let mut image_font_text = ImageFontText::default().text(text).font(font);
        image_font_text.font_height = font_height;
        let rendered = render_rendered_text(&app, &image_font_text, TextStyle::default()).unwrap();
        (rendered.image.size(), rendered.line_box)
    }

    #[test]
    fn line_box_leaves_out_glyphs_that_extend_past_it() {
        // "j" is offset by -2 and advances 7, so its 8 pixel wide glyph spans
        // x -2..6 and its line box x 0..7.
        let (size, line_box) = render_line_box("j", None);

        assert_eq!(size, UVec2::new(9, 36));
        assert_eq!(line_box, Rect::new(2. / 9., 0., 1., 1.));
    }

    #[test]
    fn line_box_keeps_its_place_in_scaled_text() {
        let (size, line_box) = render_line_box("j", Some(72.0));

        assert_eq!(size, UVec2::new(18, 72));
        assert_eq!(line_box, Rect::new(2. / 9., 0., 1., 1.));
    }

    #[test]
    fn measured_size_is_the_size_of_the_line_box_in_the_image() {
        let (app, font) = initialize_app_with_loaded_example_font(ExampleFont::BmFont);
        let pre_rendered_text =
            ImageFontPreRenderedText::default().letter_spacing(LetterSpacing::Pixel(2));
        // "j" extends past its line box, so the image is larger than it.
        let text = ImageFontText::default()
            .text("j.\nj")
            .font(font.clone())
            .font_height(72.0);

        let rendered =
            render_rendered_text(&app, &text, TextStyle::from(&pre_rendered_text)).unwrap();
        let world = app.world();
        let size = world
            .resource::<Assets<ImageFont>>()
            .get(&font)
            .unwrap()
            .measure(
                &text,
                &pre_rendered_text,
                world.resource::<Assets<TextureAtlasLayout>>(),
            )
            .unwrap();

        // "j" advances 7 and "." 9, each plus the spacing of 2, scaled by 2.
        assert_eq!(size, Vec2::new(40.0, 144.0));
        assert_eq!(
            rendered.line_box.size() * rendered.image.size().as_vec2(),
            size
        );
        assert_ne!(rendered.image.size().as_vec2(), size);
    }

    #[test]
    fn line_box_is_the_whole_image_when_no_glyph_extends_past_it() {
        let (_, line_box) = render_line_box(".", None);

        assert_eq!(line_box, UNIT_RECT);
    }

    #[test]
    fn image_anchor_is_the_point_of_the_image_at_the_line_box_anchor() {
        let image_anchor = |anchor| {
            LineBoxAnchor {
                line_box: Rect::new(0.25, 0.125, 0.75, 0.875),
                anchor,
                ..LineBoxAnchor::default()
            }
            .image_anchor()
        };

        assert_eq!(
            image_anchor(Anchor::TOP_LEFT),
            Anchor(Vec2::new(-0.25, 0.375))
        );
        assert_eq!(
            image_anchor(Anchor::BOTTOM_RIGHT),
            Anchor(Vec2::new(0.25, -0.375))
        );
        assert_eq!(image_anchor(Anchor::CENTER), Anchor::CENTER);
    }

    #[test]
    fn image_anchor_is_the_line_box_anchor_when_the_line_box_is_the_whole_image() {
        let anchor = Anchor(Vec2::new(1. / 6., -1. / 3.));
        let line_box_anchor = LineBoxAnchor {
            line_box: UNIT_RECT,
            anchor,
            ..LineBoxAnchor::default()
        };

        assert_eq!(line_box_anchor.image_anchor(), anchor);
    }

    fn snapped_image_anchor(image_size: UVec2, anchor: Anchor) -> Anchor {
        LineBoxAnchor {
            image_size,
            anchor,
            ..LineBoxAnchor::default()
        }
        .snapped_image_anchor()
    }

    #[test]
    fn snapped_image_anchor_moves_half_pixels_toward_the_top_right() {
        // The center of a 9×7 image is at pixel (4.5, 3.5), which snaps to (5, 4).
        assert_eq!(
            snapped_image_anchor(UVec2::new(9, 7), Anchor::CENTER),
            Anchor(Vec2::new(5. / 9. - 0.5, 4. / 7. - 0.5))
        );
    }

    #[test]
    fn snapped_image_anchor_rounds_to_the_nearest_pixel() {
        // Pixel (3.7, 7.2) of a 10×10 image snaps to (4, 7).
        let anchor = Anchor(Vec2::new(0.37 - 0.5, 0.72 - 0.5));
        let snapped = snapped_image_anchor(UVec2::new(10, 10), anchor);

        assert!(
            snapped.0.abs_diff_eq(Vec2::new(-0.1, 0.2), 1e-6),
            "{}",
            snapped.0
        );
    }

    #[test]
    fn snapped_image_anchor_keeps_anchors_on_whole_pixels() {
        let size = UVec2::new(10, 36);
        for anchor in [Anchor::CENTER, Anchor::TOP_LEFT, Anchor::BOTTOM_RIGHT] {
            assert_eq!(snapped_image_anchor(size, anchor), anchor);
        }
    }

    #[test]
    fn snapped_image_anchor_keeps_anchor_of_image_not_rendered_yet() {
        assert_eq!(
            snapped_image_anchor(UVec2::ZERO, Anchor::CENTER),
            Anchor::CENTER
        );
    }

    fn spawn_bmfont_sprite_text(text: &str, anchor: Anchor) -> (App, Entity) {
        spawn_bmfont_sprite_text_with(text, anchor, ImageFontPreRenderedText::default(), None)
    }

    fn spawn_bmfont_sprite_text_with(
        text: &str,
        anchor: Anchor,
        pre_rendered_text: ImageFontPreRenderedText,
        font_height: Option<f32>,
    ) -> (App, Entity) {
        let (mut app, font) = initialize_app_with_loaded_example_font(ExampleFont::BmFont);
        let mut image_font_text = ImageFontText::default().text(text).font(font);
        image_font_text.font_height = font_height;
        let entity = app
            .world_mut()
            .spawn((pre_rendered_text, image_font_text, anchor))
            .id();
        app.update();
        (app, entity)
    }

    #[test]
    fn pixel_snap_moves_a_centered_odd_sized_image_onto_whole_pixels() {
        // "." renders into a 9×36 image, whose center is half a pixel from a
        // whole one horizontally.
        let (app, entity) = spawn_bmfont_sprite_text(".", Anchor::CENTER);

        assert_eq!(anchor(&app, entity), Vec2::new(5. / 9. - 0.5, 0.));
    }

    #[test]
    fn pixel_snap_snaps_the_line_box_anchor_in_the_scaled_image() {
        // At a font height of 45, "j" is scaled by 1.25: its line box is 8.75
        // wide, and its glyph, snapped by the line box's top-right corner,
        // starts 2 pixels left of it. The image is 11 pixels wide, and the
        // right of the line box lies at 10.75 pixels, which snaps to 11.
        let (app, entity) = spawn_bmfont_sprite_text_with(
            "j",
            Anchor::TOP_RIGHT,
            ImageFontPreRenderedText::default().scaling_mode(ImageFontScalingMode::Smooth),
            Some(45.0),
        );
        let world = app.world();
        let image = &world.get::<Sprite>(entity).unwrap().image;
        let image = world.resource::<Assets<Image>>().get(image).unwrap();
        assert_eq!(image.size(), UVec2::new(11, 45));

        assert!(
            anchor(&app, entity).abs_diff_eq(Vec2::new(0.5, 0.5), 1e-6),
            "{}",
            anchor(&app, entity)
        );
    }

    #[test]
    fn disabled_pixel_snap_keeps_the_anchor_between_pixels() {
        let (app, entity) = spawn_bmfont_sprite_text_with(
            ".",
            Anchor::CENTER,
            ImageFontPreRenderedText::default().pixel_snap(false),
            None,
        );

        assert_eq!(anchor(&app, entity), Anchor::CENTER.0);
    }

    #[test]
    fn toggling_pixel_snap_anchors_the_text_again() {
        let (mut app, entity) = spawn_bmfont_sprite_text(".", Anchor::CENTER);

        app.world_mut()
            .get_mut::<ImageFontPreRenderedText>(entity)
            .unwrap()
            .pixel_snap = false;
        app.update();
        assert_eq!(anchor(&app, entity), Anchor::CENTER.0);

        app.world_mut()
            .get_mut::<ImageFontPreRenderedText>(entity)
            .unwrap()
            .pixel_snap = true;
        app.update();
        assert_eq!(anchor(&app, entity), Vec2::new(5. / 9. - 0.5, 0.));
    }

    fn anchor(app: &App, entity: Entity) -> Vec2 {
        app.world().get::<Anchor>(entity).unwrap().0
    }

    /// The anchor of the image of a "j" that lies at `line_box_anchor` of its
    /// line box, which spans x 2..9 of the 9 pixel wide image.
    fn j_image_anchor(line_box_anchor: Anchor) -> Vec2 {
        let x = 2. / 9. + (line_box_anchor.x + 0.5) * 7. / 9. - 0.5;
        Vec2::new(x, line_box_anchor.y)
    }

    #[test]
    fn anchor_of_text_with_glyphs_past_its_line_box_anchors_the_line_box() {
        let (app, entity) = spawn_bmfont_sprite_text("j", Anchor::TOP_LEFT);

        assert!(
            anchor(&app, entity).abs_diff_eq(j_image_anchor(Anchor::TOP_LEFT), 1e-6),
            "{}",
            anchor(&app, entity)
        );
    }

    #[test]
    fn anchor_of_text_without_glyphs_past_its_line_box_is_kept() {
        let (app, entity) = spawn_bmfont_sprite_text(".", Anchor::TOP_LEFT);

        assert_eq!(anchor(&app, entity), Anchor::TOP_LEFT.0);
    }

    #[test]
    fn line_box_anchor_is_not_applied_again_on_later_updates() {
        let (mut app, entity) = spawn_bmfont_sprite_text("j", Anchor::TOP_LEFT);
        let first = anchor(&app, entity);

        app.update();
        app.update();

        assert_eq!(anchor(&app, entity), first);
    }

    #[test]
    fn changed_anchor_becomes_the_new_line_box_anchor() {
        let (mut app, entity) = spawn_bmfont_sprite_text("j", Anchor::TOP_LEFT);

        *app.world_mut().get_mut::<Anchor>(entity).unwrap() = Anchor::BOTTOM_RIGHT;
        app.update();

        assert!(
            anchor(&app, entity).abs_diff_eq(j_image_anchor(Anchor::BOTTOM_RIGHT), 1e-6),
            "{}",
            anchor(&app, entity)
        );
    }

    #[test]
    fn line_box_anchor_is_kept_when_the_text_changes() {
        let (mut app, entity) = spawn_bmfont_sprite_text("j", Anchor::TOP_LEFT);

        set_text(&mut app, entity, ".");
        app.update();

        assert_eq!(anchor(&app, entity), Anchor::TOP_LEFT.0);
    }

    /// Spawns pre-rendered `BMFont` text anchored at `anchor` on its first
    /// baseline.
    fn spawn_baseline_anchored_text(
        text: &str,
        anchor: Anchor,
        font_height: Option<f32>,
    ) -> (App, Entity) {
        let (mut app, font) = initialize_app_with_loaded_example_font(ExampleFont::BmFont);
        let mut image_font_text = ImageFontText::default()
            .text(text)
            .font(font)
            .vertical_anchor(VerticalAnchor::Baseline);
        image_font_text.font_height = font_height;
        let entity = app
            .world_mut()
            .spawn((ImageFontPreRenderedText::default(), image_font_text, anchor))
            .id();
        app.update();
        (app, entity)
    }

    /// The anchor y of an image whose first line's baseline is at the image
    /// anchor, for text of `lines` lines whose line box is the image's height.
    #[expect(
        clippy::cast_precision_loss,
        reason = "the font metrics are small numbers"
    )]
    fn baseline_image_anchor_y(lines: u32) -> f32 {
        0.5 - BMFONT_BASELINE as f32 / (lines * BMFONT_LINE_HEIGHT) as f32
    }

    #[test]
    fn baseline_anchored_text_has_its_first_baseline_at_its_position() {
        // "." renders into an image as tall as its line box, at the font's
        // line height and at twice it.
        for font_height in [None, Some(72.0)] {
            for text_anchor in [Anchor::TOP_LEFT, Anchor::BOTTOM_LEFT] {
                let (app, entity) = spawn_baseline_anchored_text(".", text_anchor, font_height);

                assert!(
                    anchor(&app, entity)
                        .abs_diff_eq(Vec2::new(-0.5, baseline_image_anchor_y(1)), 1e-6),
                    "{font_height:?} {text_anchor:?}: {}",
                    anchor(&app, entity)
                );
            }
        }
    }

    #[test]
    fn baseline_anchored_multi_line_text_has_its_first_baseline_at_its_position() {
        let (app, entity) = spawn_baseline_anchored_text("A\nA", Anchor::TOP_LEFT, None);

        let anchor_y = anchor(&app, entity).y;
        assert!(
            (anchor_y - baseline_image_anchor_y(2)).abs() < 1e-6,
            "{anchor_y}"
        );
    }

    #[test]
    fn changing_the_vertical_anchor_anchors_the_text_again() {
        let (mut app, entity) = spawn_bmfont_sprite_text(".", Anchor::TOP_LEFT);
        let set_vertical_anchor = |app: &mut App, vertical_anchor| {
            app.world_mut()
                .get_mut::<ImageFontText>(entity)
                .unwrap()
                .vertical_anchor = vertical_anchor;
            app.update();
        };

        set_vertical_anchor(&mut app, VerticalAnchor::Baseline);
        assert!(
            anchor(&app, entity).abs_diff_eq(Vec2::new(-0.5, baseline_image_anchor_y(1)), 1e-6),
            "{}",
            anchor(&app, entity)
        );

        set_vertical_anchor(&mut app, VerticalAnchor::LineBox);
        assert_eq!(anchor(&app, entity), Anchor::TOP_LEFT.0);
    }

    /// Loads `tests/channels_outline.txt.fnt`, whose `A` is a 2×2 glyph made
    /// of an outline pixel, a glyph pixel, an empty pixel and a partly covered
    /// glyph pixel inside the outline, in that order.
    fn outline_font() -> (App, Handle<ImageFont>) {
        let (mut app, font) = initialize_app_with_font("tests/channels_outline.txt.fnt");
        wait_until_loaded(&mut app, &font);
        (app, font)
    }

    #[test]
    fn outline_color_draws_outline_and_glyph_in_their_own_colors() {
        let (app, font) = outline_font();

        let image = render_with_style(
            &app,
            &font,
            "A",
            None,
            TextStyle {
                color: css::BLUE.into(),
                outline_color: Some(css::RED.into()),
                ..TextStyle::default()
            },
        )
        .unwrap();

        assert_eq!(image.dimensions(), (2, 2));
        assert_eq!(*image.get_pixel(0, 0), Rgba([255, 0, 0, 255]));
        assert_eq!(*image.get_pixel(1, 0), Rgba([0, 0, 255, 255]));
        assert_eq!(*image.get_pixel(0, 1), Rgba([0, 0, 0, 0]));
        let partial = image.get_pixel(1, 1);
        assert!(
            partial[0] > 0 && partial[2] > 0 && partial[3] == 255,
            "{partial:?}"
        );
    }

    /// Blends `source` over `destination` in linear color the way the GPU
    /// blends a sprite over what is behind it.
    fn gpu_blend(destination: LinearRgba, source: LinearRgba) -> LinearRgba {
        let alpha = source.alpha;
        let mix = |source: f32, destination: f32| source * alpha + destination * (1.0 - alpha);
        LinearRgba::new(
            mix(source.red, destination.red),
            mix(source.green, destination.green),
            mix(source.blue, destination.blue),
            alpha + destination.alpha * (1.0 - alpha),
        )
    }

    /// Asserts that two colors are equal within 2/255 per sRGB channel.
    fn assert_close(actual: LinearRgba, expected: LinearRgba) {
        let actual = Srgba::from(actual).to_u8_array();
        let expected = Srgba::from(expected).to_u8_array();
        assert!(
            actual
                .iter()
                .zip(expected)
                .all(|(&actual, expected)| actual.abs_diff(expected) <= 2),
            "{actual:?} != {expected:?}"
        );
    }

    #[test]
    fn blending_layers_together_first_matches_blending_them_one_by_one() {
        let background = LinearRgba::from(Srgba::rgb_u8(40, 160, 90));
        let colors = [
            Srgba::rgba_u8(255, 0, 0, 100),
            Srgba::rgba_u8(0, 0, 255, 180),
            Srgba::rgba_u8(255, 255, 255, 30),
            Srgba::rgba_u8(20, 200, 120, 255),
            Srgba::rgba_u8(90, 90, 90, 0),
        ];
        for bottom in colors {
            for top in colors {
                let (bottom, top) = (LinearRgba::from(bottom), LinearRgba::from(top));
                let one_by_one = gpu_blend(gpu_blend(background, bottom), top);

                let together = blend_over(blend_over(Rgba([0, 0, 0, 0]), bottom), top);

                assert_close(gpu_blend(background, to_linear(together)), one_by_one);
            }
        }
    }

    #[test]
    fn outline_and_glyph_blend_over_a_background_like_their_sprites() {
        let (app, font) = outline_font();
        let (outline_color, color) = (
            LinearRgba::from(Srgba::new(1.0, 0.0, 0.0, 0.6)),
            LinearRgba::from(Srgba::new(0.0, 0.0, 1.0, 0.7)),
        );

        let image = render_with_style(
            &app,
            &font,
            "A",
            None,
            TextStyle {
                color: color.into(),
                outline_color: Some(outline_color.into()),
                ..TextStyle::default()
            },
        )
        .unwrap();

        let world = app.world();
        let layers = world
            .resource::<Assets<ImageFont>>()
            .get(&font)
            .unwrap()
            .page_outline_layers(0)
            .unwrap();
        let layer_pixel = |handle: &Handle<Image>, x, y| {
            let layer = world.resource::<Assets<Image>>().get(handle).unwrap();
            *image_buffer(layer).unwrap().get_pixel(x, y)
        };
        let background = LinearRgba::from(Srgba::rgb_u8(40, 160, 90));
        for (x, y) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
            let outline = tint_color(to_linear(layer_pixel(&layers.outline, x, y)), outline_color);
            let glyph = tint_color(to_linear(layer_pixel(&layers.glyph, x, y)), color);
            let sprites = gpu_blend(gpu_blend(background, outline), glyph);

            let rendered = gpu_blend(background, to_linear(*image.get_pixel(x, y)));

            assert_close(rendered, sprites);
        }
    }

    #[test]
    fn color_tints_glyph_and_keeps_outline_without_outline_color() {
        let (app, font) = outline_font();

        let image = render_with_style(
            &app,
            &font,
            "A",
            None,
            TextStyle {
                color: css::BLUE.into(),
                outline_color: None,
                ..TextStyle::default()
            },
        )
        .unwrap();

        assert_eq!(*image.get_pixel(0, 0), Rgba([0, 0, 0, 255]));
        assert_eq!(*image.get_pixel(1, 0), Rgba([0, 0, 255, 255]));
        assert_eq!(*image.get_pixel(0, 1), Rgba([0, 0, 0, 0]));
    }

    #[test]
    fn changing_the_outline_color_renders_the_text_again() {
        let (mut app, font) = outline_font();
        let entity = app
            .world_mut()
            .spawn((
                ImageFontPreRenderedText::default(),
                ImageFontText::default().text("A").font(font),
            ))
            .id();
        app.update();
        let first_pixel = |app: &App| {
            let world = app.world();
            let image = &world.get::<Sprite>(entity).unwrap().image;
            let image = world.resource::<Assets<Image>>().get(image).unwrap();
            <[u8; 4]>::try_from(&image.data.as_ref().unwrap()[..4]).unwrap()
        };
        assert_ne!(first_pixel(&app), [255, 0, 0, 255]);

        app.world_mut()
            .get_mut::<ImageFontPreRenderedText>(entity)
            .unwrap()
            .outline_color = Some(css::RED.into());
        app.update();

        assert_eq!(first_pixel(&app), [255, 0, 0, 255]);
    }

    /// A private-use character that the `BMFont` test font has no glyph for.
    const MISSING: char = '\u{E000}';

    /// Renders `image_font_text` in `font`.
    fn render_text(
        app: &App,
        font: &Handle<ImageFont>,
        image_font_text: ImageFontText,
    ) -> RgbaImage {
        let image = render_bevy_image(
            app,
            &image_font_text.font(font.clone()),
            TextStyle::default(),
        )
        .unwrap();
        RgbaImage::from_raw(image.width(), image.height(), image.data.unwrap()).unwrap()
    }

    #[test]
    fn characters_the_font_has_no_glyph_for_are_left_out() {
        let (app, font) = initialize_app_with_loaded_example_font(ExampleFont::BmFont);

        assert_eq!(
            render(&app, &font, &format!("A{MISSING}V"), None).unwrap(),
            render(&app, &font, "AV", None).unwrap()
        );
    }

    #[test]
    fn characters_the_font_has_no_glyph_for_are_drawn_as_the_text_fallback_character() {
        let (mut app, font) = initialize_app_with_loaded_example_font(ExampleFont::BmFont);
        set_font_fallback_character(&mut app, &font, Some('?'));

        assert_eq!(
            render_text(
                &app,
                &font,
                ImageFontText::default()
                    .text(format!("A{MISSING}V"))
                    .fallback_character('.')
            ),
            render(&app, &font, "A.V", None).unwrap()
        );
    }

    #[test]
    fn characters_the_font_has_no_glyph_for_are_drawn_as_the_font_fallback_character() {
        let (mut app, font) = initialize_app_with_loaded_example_font(ExampleFont::BmFont);
        set_font_fallback_character(&mut app, &font, Some('?'));
        let expected = render(&app, &font, "A?V", None).unwrap();

        assert_eq!(
            render(&app, &font, &format!("A{MISSING}V"), None).unwrap(),
            expected
        );
        assert_eq!(
            render_text(
                &app,
                &font,
                ImageFontText::default()
                    .text(format!("A{MISSING}V"))
                    .fallback_character(MISSING)
            ),
            expected
        );
    }

    #[test]
    fn text_of_only_missing_characters_is_drawn_as_fallback_characters() {
        let (mut app, font) = initialize_app_with_loaded_example_font(ExampleFont::BmFont);
        set_font_fallback_character(&mut app, &font, Some('?'));

        assert_eq!(
            render(&app, &font, &format!("{MISSING}{MISSING}"), None).unwrap(),
            render(&app, &font, "??", None).unwrap()
        );
    }

    fn set_font_fallback_character(
        app: &mut App,
        font: &Handle<ImageFont>,
        fallback_character: Option<char>,
    ) {
        app.world_mut()
            .resource_mut::<Assets<ImageFont>>()
            .get_mut(font)
            .unwrap()
            .fallback_character = fallback_character;
    }

    /// The number of warnings logged while [`render_text_to_sprite`] runs once
    /// on the current thread.
    fn warnings_rendering(app: &mut App) -> usize {
        levels_logged(|| {
            app.world_mut()
                .run_system_once(render_text_to_sprite)
                .unwrap();
        })
        .iter()
        .filter(|level| **level == Level::WARN)
        .count()
    }

    #[test]
    fn each_character_the_font_has_no_glyph_for_is_warned_about_once() {
        let (mut app, font) = initialize_app_with_loaded_example_font(ExampleFont::BmFont);
        let mut spawn = |text: ImageFontText| {
            app.world_mut()
                .spawn((text.font(font.clone()), ImageFontPreRenderedText::default()));
            warnings_rendering(&mut app)
        };

        assert_eq!(
            spawn(ImageFontText::default().text(format!("A{MISSING}V{MISSING}"))),
            1
        );
        assert_eq!(
            spawn(ImageFontText::default().text(format!("{MISSING}A"))),
            0
        );
        assert_eq!(
            spawn(ImageFontText::default().text(format!("A\u{E001}\n{MISSING}\u{E002}"))),
            2
        );
        assert_eq!(
            spawn(
                ImageFontText::default()
                    .text("AV")
                    .fallback_character('\u{E003}')
            ),
            1
        );
        assert_eq!(spawn(ImageFontText::default().text("AV")), 0);
    }

    #[test]
    fn font_height_scales_the_whole_line() {
        let (app, font) = initialize_app_with_loaded_example_font(ExampleFont::BmFont);

        let image = render(&app, &font, ".", Some(72.0)).unwrap();

        assert_eq!(image.dimensions(), (18, 72));
    }

    #[test]
    fn each_line_starts_at_the_left_edge_one_line_height_below_the_previous() {
        let (app, font) = initialize_app_with_loaded_example_font(ExampleFont::BmFont);
        let glyph = glyph(&app, &font, '.');

        let image = render(&app, &font, "Hello\n.", None).unwrap();

        // "Hello" advances 71; the second line starts 36 down, and "." is
        // offset by (2, 26) from it.
        assert_eq!(image.dimensions(), (71, 72));
        for (x, y, &pixel) in glyph.enumerate_pixels() {
            assert_eq!(*image.get_pixel(2 + x, 36 + 26 + y), pixel, "({x}, {y})");
        }
    }

    #[test]
    fn justified_lines_start_by_the_justify_factor_of_the_space_they_leave() {
        let (app, font) = initialize_app_with_loaded_example_font(ExampleFont::BmFont);
        let glyph = glyph(&app, &font, '.');

        // "Hello" advances 71 and "." advances 9, leaving 62; "." is offset by
        // (2, 26) from its pen position.
        for (justify, line_start) in [
            (TextJustify::Left, 0),
            (TextJustify::Center, 31),
            (TextJustify::Right, 62),
        ] {
            let image = render_text(
                &app,
                &font,
                ImageFontText::default().text("Hello\n.").justify(justify),
            );

            assert_eq!(image.dimensions(), (71, 72), "{justify:?}");
            for (x, y, &pixel) in glyph.enumerate_pixels() {
                assert_eq!(
                    *image.get_pixel(line_start + 2 + x, 36 + 26 + y),
                    pixel,
                    "{justify:?} ({x}, {y})"
                );
            }
        }
    }

    #[test]
    fn image_covers_glyphs_where_justification_places_them() {
        let (app, font) = initialize_app_with_loaded_example_font(ExampleFont::BmFont);
        let render_justified = |justify| {
            let image_font_text = ImageFontText::default()
                .text("j\n..")
                .font(font.clone())
                .justify(justify);
            let rendered =
                render_rendered_text(&app, &image_font_text, TextStyle::default()).unwrap();
            (rendered.image.size(), rendered.line_box)
        };

        // "j" is offset by -2 and advances 7, so at the start of a line its
        // glyph extends 2 pixels left of the line box, which ".." makes 18
        // wide.
        assert_eq!(
            render_justified(TextJustify::Left),
            (UVec2::new(20, 72), Rect::new(2. / 20., 0., 1., 1.))
        );
        // Right-justified, "j" starts at 11, so its glyph spans x 9..17.
        assert_eq!(
            render_justified(TextJustify::Right),
            (UVec2::new(18, 72), UNIT_RECT)
        );
    }

    #[test]
    fn crlf_breaks_lines_like_lf() {
        let (app, font) = initialize_app_with_loaded_example_font(ExampleFont::BmFont);

        let lf = render(&app, &font, "Hello\n.", None).unwrap();
        let crlf = render(&app, &font, "Hello\r\n.", None).unwrap();

        assert_eq!(crlf, lf);
    }

    #[test]
    fn empty_lines_take_up_a_line_height() {
        let (app, font) = initialize_app_with_loaded_example_font(ExampleFont::BmFont);

        assert_eq!(
            render(&app, &font, ".\n", None).unwrap().dimensions(),
            (9, 72)
        );
        assert_eq!(
            render(&app, &font, "\n\n.", None).unwrap().dimensions(),
            (9, 108)
        );
    }

    #[test]
    fn text_wider_than_its_max_width_wraps_onto_more_lines() {
        let (app, font) = initialize_app_with_loaded_example_font(ExampleFont::Monospace);
        let render_wrapped = |font_height, max_width| {
            let image_font_text = ImageFontText::default()
                .text("aa bb")
                .font(font.clone())
                .font_height(font_height)
                .max_width(max_width);
            let image = render_bevy_image(&app, &image_font_text, TextStyle::default()).unwrap();
            (image.width(), image.height())
        };

        assert_eq!(render_wrapped(None, None), (25, 12));
        assert_eq!(render_wrapped(None, Some(10.0)), (10, 24));
        // The max width is the width of the scaled text.
        assert_eq!(render_wrapped(Some(24.0), Some(25.0)), (20, 48));
        assert_eq!(render_wrapped(Some(24.0), Some(50.0)), (50, 24));
    }

    #[test]
    fn font_height_scales_every_line() {
        let (app, font) = initialize_app_with_loaded_example_font(ExampleFont::BmFont);

        let image = render(&app, &font, ".\n.", Some(72.0)).unwrap();

        assert_eq!(image.dimensions(), (18, 144));
    }

    #[test]
    fn tiny_font_height_renders_at_least_one_pixel() {
        let (app, font) = initialize_app_with_loaded_example_font(ExampleFont::BmFont);

        let image = render(&app, &font, ".", Some(1e-6)).unwrap();

        assert_eq!(image.dimensions(), (1, 1));
    }

    #[test]
    fn text_without_width_renders_at_least_one_pixel() {
        // `A` is 0 pixels wide and advances 0, in a font 2 pixels tall.
        let (mut app, font) = initialize_app_with_font("tests/zero_width.txt.fnt");
        wait_until_loaded(&mut app, &font);

        let image = render(&app, &font, "AA", None).unwrap();
        assert_eq!(image.dimensions(), (1, 2));
        assert!(image.pixels().all(|pixel| pixel[3] == 0), "{image:?}");

        let image = render(&app, &font, "AA", Some(4.0)).unwrap();
        assert_eq!(image.dimensions(), (1, 4));
    }

    #[test]
    fn invalid_font_height_fails_to_render() {
        let (app, font) = initialize_app_with_loaded_example_font(ExampleFont::BmFont);

        for font_height in [0.0, -0.0, -36.0, f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            for text in ["Hello", ""] {
                let result = render(&app, &font, text, Some(font_height));
                assert!(
                    matches!(
                        result,
                        Err(ImageFontRenderError::InvalidFontHeight(height))
                            if height.to_bits() == font_height.to_bits()
                    ),
                    "{font_height} {text:?}: {result:?}"
                );
            }
        }
    }

    #[test]
    fn missing_font_texture_fails_to_render() {
        let (mut app, font) = initialize_app_with_loaded_example_font(ExampleFont::BmFont);
        let texture = app
            .world()
            .resource::<Assets<ImageFont>>()
            .get(&font)
            .unwrap()
            .textures[0]
            .clone();
        app.world_mut()
            .resource_mut::<Assets<Image>>()
            .remove(&texture);

        let result = render(&app, &font, "Hello", None);

        assert!(
            matches!(result, Err(ImageFontRenderError::MissingTextureAsset)),
            "{result:?}"
        );
    }

    #[test]
    fn empty_text_renders_one_transparent_pixel() {
        let (app, font) = initialize_app_with_loaded_example_font(ExampleFont::BmFont);

        let image = render(&app, &font, "", None).unwrap();

        assert_eq!(image.dimensions(), (1, 1));
        assert_eq!(image.get_pixel(0, 0).0, [0, 0, 0, 0]);
    }

    #[test]
    fn missing_font_atlas_layout_fails_to_render() {
        let (mut app, font) = initialize_app_with_loaded_example_font(ExampleFont::BmFont);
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

        let result = render(&app, &font, "Hello", None);

        assert!(
            matches!(result, Err(ImageFontRenderError::MissingTextureAsset)),
            "{result:?}"
        );
    }

    /// Converts the image behind `handle` to 16-bit RGBA, with each 8-bit
    /// value `v` stored as `v * 257`.
    fn convert_to_16_bit(app: &mut App, handle: &Handle<Image>) {
        let mut images = app.world_mut().resource_mut::<Assets<Image>>();
        let mut image = images.get_mut(handle).unwrap();
        let data = image.data.as_mut().unwrap();
        *data = data.iter().flat_map(|&value| [value, value]).collect();
        image.texture_descriptor.format = TextureFormat::Rgba16Unorm;
    }

    #[test]
    fn non_8_bit_rgba_font_texture_fails_to_render() {
        let (mut app, font) = initialize_app_with_loaded_example_font(ExampleFont::BmFont);
        let texture = app
            .world()
            .resource::<Assets<ImageFont>>()
            .get(&font)
            .unwrap()
            .textures[0]
            .clone();
        convert_to_16_bit(&mut app, &texture);

        let result = render(&app, &font, "Hello", None);

        assert!(
            matches!(
                result,
                Err(ImageFontRenderError::UnsupportedTextureFormat(
                    TextureFormat::Rgba16Unorm
                ))
            ),
            "{result:?}"
        );
    }

    #[test]
    fn non_8_bit_rgba_outline_layer_fails_to_render() {
        let (mut app, font) = outline_font();
        let outline = app
            .world()
            .resource::<Assets<ImageFont>>()
            .get(&font)
            .unwrap()
            .page_outline_layers(0)
            .unwrap()
            .outline
            .clone();
        convert_to_16_bit(&mut app, &outline);

        let result = render_with_style(
            &app,
            &font,
            "A",
            None,
            TextStyle {
                color: css::BLUE.into(),
                outline_color: Some(css::RED.into()),
                ..TextStyle::default()
            },
        );

        assert!(
            matches!(
                result,
                Err(ImageFontRenderError::UnsupportedTextureFormat(
                    TextureFormat::Rgba16Unorm
                ))
            ),
            "{result:?}"
        );
    }

    #[test]
    fn font_texture_without_data_fails_to_render() {
        let (mut app, font) = initialize_app_with_loaded_example_font(ExampleFont::BmFont);
        let texture = app
            .world()
            .resource::<Assets<ImageFont>>()
            .get(&font)
            .unwrap()
            .textures[0]
            .clone();
        app.world_mut()
            .resource_mut::<Assets<Image>>()
            .get_mut(&texture)
            .unwrap()
            .data = None;

        let result = render(&app, &font, "Hello", None);

        assert!(
            matches!(result, Err(ImageFontRenderError::MissingTextureData)),
            "{result:?}"
        );
    }

    #[test]
    fn font_texture_with_too_little_data_fails_to_render() {
        let (mut app, font) = initialize_app_with_loaded_example_font(ExampleFont::BmFont);
        let texture = app
            .world()
            .resource::<Assets<ImageFont>>()
            .get(&font)
            .unwrap()
            .textures[0]
            .clone();
        app.world_mut()
            .resource_mut::<Assets<Image>>()
            .get_mut(&texture)
            .unwrap()
            .data
            .as_mut()
            .unwrap()
            .truncate(4);

        let result = render(&app, &font, "Hello", None);

        assert!(
            matches!(result, Err(ImageFontRenderError::MissingTextureData)),
            "{result:?}"
        );
    }

    #[test]
    fn invalid_font_height_keeps_the_previous_image() {
        let (mut app, font) = initialize_app_with_loaded_example_font(ExampleFont::BmFont);
        let entity = app
            .world_mut()
            .spawn((
                ImageFontPreRenderedText::default(),
                ImageFontText::default().text("Hello").font(font),
            ))
            .id();
        app.update();
        let image_data = |app: &App| {
            let world = app.world();
            let image = &world.get::<Sprite>(entity).unwrap().image;
            let image = world.resource::<Assets<Image>>().get(image).unwrap();
            (image.size(), image.data.clone().unwrap())
        };
        let first_image = app.world().get::<Sprite>(entity).unwrap().image.clone();
        let first_data = image_data(&app);

        app.world_mut()
            .get_mut::<ImageFontText>(entity)
            .unwrap()
            .font_height = Some(0.0);
        app.update();

        assert_eq!(
            app.world().get::<Sprite>(entity).unwrap().image,
            first_image
        );
        assert_eq!(image_data(&app), first_data);
    }

    fn set_text(app: &mut App, entity: Entity, text: &str) {
        app.world_mut()
            .get_mut::<ImageFontText>(entity)
            .unwrap()
            .text = String::from(text);
    }

    fn image_size(app: &App, handle: &Handle<Image>) -> UVec2 {
        app.world()
            .resource::<Assets<Image>>()
            .get(handle)
            .unwrap()
            .size()
    }

    fn image_pixels(app: &App, handle: &Handle<Image>) -> Vec<u8> {
        app.world()
            .resource::<Assets<Image>>()
            .get(handle)
            .unwrap()
            .data
            .clone()
            .unwrap()
    }

    /// Spawns monospace sprite text showing `text`, and returns the entity
    /// and the image it is rendered into.
    fn spawn_monospace_sprite_text(text: &str) -> (App, Entity, Handle<Image>) {
        let (mut app, font) = initialize_app_with_loaded_example_font(ExampleFont::Monospace);
        let entity = app
            .world_mut()
            .spawn((
                ImageFontPreRenderedText::default(),
                ImageFontText::default().text(text).font(font),
            ))
            .id();
        app.update();
        let image = app.world().get::<Sprite>(entity).unwrap().image.clone();
        (app, entity, image)
    }

    #[test]
    fn rendering_sprite_text_of_the_same_size_again_overwrites_its_image() {
        let (mut app, entity, first_image) = spawn_monospace_sprite_text("AB");
        let first_pixels = image_pixels(&app, &first_image);

        set_text(&mut app, entity, "CD");
        app.update();

        let image = &app.world().get::<Sprite>(entity).unwrap().image;
        assert_eq!(image.id(), first_image.id());
        assert_ne!(image_pixels(&app, image), first_pixels);
    }

    #[cfg(feature = "ui")]
    #[test]
    fn rendering_ui_text_of_the_same_size_again_overwrites_its_image() {
        let (mut app, font) = initialize_app_with_loaded_example_font(ExampleFont::Monospace);
        let entity = app
            .world_mut()
            .spawn((
                ImageFontPreRenderedUiText::default(),
                ImageFontText::default().text("AB").font(font),
            ))
            .id();
        app.update();
        let first_image = app.world().get::<ImageNode>(entity).unwrap().image.clone();
        let first_pixels = image_pixels(&app, &first_image);

        set_text(&mut app, entity, "CD");
        app.update();

        let image = &app.world().get::<ImageNode>(entity).unwrap().image;
        assert_eq!(image.id(), first_image.id());
        assert_ne!(image_pixels(&app, image), first_pixels);
    }

    #[test]
    fn rendering_text_of_another_size_renders_into_a_new_image() {
        let (mut app, entity, first_image) = spawn_monospace_sprite_text("AB");
        let first_size = image_size(&app, &first_image);
        let first_pixels = image_pixels(&app, &first_image);

        set_text(&mut app, entity, "ABC");
        app.update();

        let image = &app.world().get::<Sprite>(entity).unwrap().image;
        assert_ne!(image.id(), first_image.id());
        assert_ne!(image_size(&app, image), first_size);
        assert_eq!(image_pixels(&app, &first_image), first_pixels);

        // The new image is overwritten in place by the next text of its size.
        let second_image = image.clone();
        set_text(&mut app, entity, "DEF");
        app.update();
        let image = &app.world().get::<Sprite>(entity).unwrap().image;
        assert_eq!(image.id(), second_image.id());
    }

    #[test]
    fn rendering_text_with_another_sampler_renders_into_a_new_image() {
        let (mut app, entity, first_image) = spawn_monospace_sprite_text("AB");
        let font = app
            .world()
            .get::<ImageFontText>(entity)
            .unwrap()
            .font
            .clone();
        let first_sampler = app
            .world()
            .resource::<Assets<Image>>()
            .get(&first_image)
            .unwrap()
            .sampler
            .clone();
        assert_ne!(first_sampler, ImageSampler::linear());

        set_font_sampler(&mut app, &font, ImageSampler::linear());
        // The font change re-renders the text in the frame after it is made.
        app.update();
        app.update();

        let image = &app.world().get::<Sprite>(entity).unwrap().image;
        assert_ne!(image.id(), first_image.id());
        let images = app.world().resource::<Assets<Image>>();
        assert_eq!(images.get(image).unwrap().sampler, ImageSampler::linear());
        assert_eq!(images.get(&first_image).unwrap().sampler, first_sampler);
    }

    #[test]
    fn rendering_again_leaves_an_image_the_sprite_was_given_alone() {
        let (mut app, font) = initialize_app_with_loaded_example_font(ExampleFont::BmFont);
        let entity = app
            .world_mut()
            .spawn((
                ImageFontPreRenderedText::default(),
                ImageFontText::default().text(".").font(font),
            ))
            .id();
        app.update();
        let own_image = app
            .world_mut()
            .resource_mut::<Assets<Image>>()
            .add(Image::default());
        let own_size = image_size(&app, &own_image);
        app.world_mut().get_mut::<Sprite>(entity).unwrap().image = own_image.clone();

        set_text(&mut app, entity, "..");
        app.update();

        assert_eq!(image_size(&app, &own_image), own_size);
        let image = &app.world().get::<Sprite>(entity).unwrap().image;
        assert_ne!(image.id(), own_image.id());
        assert_eq!(image_size(&app, image), UVec2::new(18, 36));
    }

    #[test]
    fn cloned_texts_render_into_their_own_images() {
        let (mut app, font) = initialize_app_with_loaded_example_font(ExampleFont::BmFont);
        let entity = app
            .world_mut()
            .spawn((
                ImageFontPreRenderedText::default(),
                ImageFontText::default().text(".").font(font),
            ))
            .id();
        app.update();
        let clone = app.world_mut().entity_mut(entity).clone_and_spawn();

        set_text(&mut app, entity, "..");
        set_text(&mut app, clone, "...");
        app.update();

        let image = &app.world().get::<Sprite>(entity).unwrap().image;
        let clone_image = &app.world().get::<Sprite>(clone).unwrap().image;
        assert_ne!(image.id(), clone_image.id());
        assert_eq!(image_size(&app, image), UVec2::new(18, 36));
        assert_eq!(image_size(&app, clone_image), UVec2::new(27, 36));
    }

    /// Runs [`render_text_to_image_holder`] on `image_font_text` with no
    /// fonts loaded, and returns the levels of the events it logs.
    fn levels_logged_rendering_without_fonts(image_font_text: &ImageFontText) -> Vec<Level> {
        let mut sprite = Sprite::default();
        let levels = levels_logged(|| {
            render_text_to_image_holder(
                iter::once((
                    image_font_text,
                    TextStyle::default(),
                    Anchor::default(),
                    &mut sprite,
                    None,
                    None,
                )),
                &Assets::default(),
                &mut Assets::default(),
                &Assets::default(),
                &ImageSamplerDescriptor::default(),
                &mut ReportedMissingCharacters::default(),
            );
        });
        assert_eq!(sprite.image, Handle::default());
        levels
    }

    #[test]
    fn font_that_is_not_loaded_yet_is_not_logged_as_an_error() {
        let levels = levels_logged_rendering_without_fonts(&ImageFontText::default().text("Hello"));

        assert!(levels.contains(&Level::DEBUG), "{levels:?}");
        assert!(
            levels.iter().all(|level| *level > Level::WARN),
            "{levels:?}"
        );
    }

    #[test]
    fn render_failure_other_than_a_loading_font_is_logged_as_an_error() {
        let levels = levels_logged_rendering_without_fonts(
            &ImageFontText::default().text("Hello").font_height(0.0),
        );

        assert!(levels.contains(&Level::ERROR), "{levels:?}");
    }

    #[test]
    fn overlapping_glyphs_do_not_erase_each_other() {
        let (app, font) = initialize_app_with_loaded_example_font(ExampleFont::BmFont);
        let glyph_a = glyph(&app, &font, 'A');
        let glyph_v = glyph(&app, &font, 'V');

        let image = render(&app, &font, "AV", None).unwrap();

        // A's x offset of -1 widens the image to the left. V starts at
        // A's advance (21) plus the kerning (-2), so its rectangle overlaps A's.
        assert_eq!(image.dimensions(), (42, 36));
        for (glyph, left) in [(&glyph_a, 0), (&glyph_v, 20)] {
            for (x, y, pixel) in glyph.enumerate_pixels() {
                if pixel[3] == u8::MAX {
                    assert_eq!(
                        image.get_pixel(left + x, 6 + y)[3],
                        u8::MAX,
                        "glyph pixel ({x}, {y})"
                    );
                }
            }
        }
    }
}
