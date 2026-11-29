//! [`RenderContext`] methods for placing and scaling each glyph of the text,
//! shared by text drawn as individual glyphs and pre-rendered text.

use bevy_transform::components::Transform;

use super::RenderContext;
use super::anchors::{self, AnchorOffsets, ComputeTransformParams};

impl RenderContext<'_> {
    /// Computes the uniform scaling factor for text glyphs.
    ///
    /// Determines the scaling factor to apply to glyph dimensions based on
    /// the specified font height and the maximum glyph height.
    ///
    /// # Returns
    /// An `f32` representing the uniform scaling factor for text sprites.
    #[expect(
        clippy::cast_precision_loss,
        reason = "`max_height` won't ever be particularly large"
    )]
    #[inline]
    pub(crate) fn scale(&self) -> f32 {
        let max_height = self.max_height();
        self.image_font_text
            .font_height
            .map_or(1.0, |font_height| font_height / max_height as f32)
    }

    /// Computes the dimensions of a glyph for a given character, applying
    /// scaling if a specific font height is provided.
    ///
    /// The dimensions are determined using the character's bounding rectangle
    /// in the texture atlas and the selected `ScalingMode`; letter spacing
    /// only affects the character's advance. Additionally, if
    /// `RenderConfig::apply_scaling` is `true`, width scaling is
    /// applied before rounding or truncation, ensuring consistent proportions
    /// in certain scaling modes.
    ///
    /// # Parameters
    /// - `character`: The character whose dimensions are being computed.
    ///
    /// # Returns
    /// A tuple `(width, height)` representing the computed dimensions of the
    /// glyph, where width scaling behavior depends on
    /// `RenderConfig::apply_scaling`.
    #[expect(
        clippy::cast_precision_loss,
        reason = "the magnitude of the numbers we're working on here are too small to lose anything"
    )]
    pub(crate) fn character_dimensions(&self, character: char) -> (f32, f32) {
        let rect = self.glyph_rect(character);
        let width = rect.width() as f32;
        let height = rect.height() as f32;
        let max_height = self.max_height() as f32;

        if let Some(font_height) = self.image_font_text.font_height
            && self.render_config().apply_scaling
        {
            let scaling_mode = self.render_config().scaling_mode;
            let scale_factor = font_height / max_height;
            return (
                scaling_mode.apply_scale(width, scale_factor),
                scaling_mode.apply_scale(height, scale_factor),
            );
        }

        (width, height)
    }

    /// Computes the transform for positioning and scaling a text sprite, with
    /// the text aligned by `anchor_offsets`.
    ///
    /// # Parameters
    /// - `anchor_offsets`: The offsets aligning the text and its glyphs.
    /// - `line_index`: The index of the line the character is on.
    /// - `x_pos`: A mutable reference to the current x-position of the sprite
    ///   within its line. This value is updated to reflect the position of the
    ///   next sprite.
    /// - `character`: The character associated with the sprite.
    /// - `next_character`: The character following this one on the same line,
    ///   used for kerning.
    ///
    /// # Returns
    /// A [`Transform`] representing the position and scale of the sprite.
    #[expect(
        clippy::cast_precision_loss,
        reason = "the magnitude of the numbers we're working on here are too small to lose anything"
    )]
    pub(super) fn transform_with_offsets(
        &self,
        anchor_offsets: AnchorOffsets,
        line_index: usize,
        x_pos: &mut f32,
        character: char,
        next_character: Option<char>,
    ) -> Transform {
        let x = *x_pos;
        let (width, height) = self.character_dimensions(character);
        *x_pos += self.character_advance(character, next_character);
        let scale = self.scale();

        let params = ComputeTransformParams {
            x_pos: x,
            y_pos: -(line_index as f32 * self.max_height() as f32 * scale),
            scaled_text_width: self.text_width(),
            scaled_width: width,
            scaled_height: height,
            text_height: self.text_height(),
            character_offsets: self.character_offsets(character),
            scale,
        };
        anchor_offsets.compute_transform(params)
    }

    /// Computes the transform for a glyph sprite, like
    /// [`Self::transform_with_offsets`], with the glyph's edges snapped to
    /// whole units.
    ///
    /// A glyph edge on a half unit makes each pixel sample exactly between two
    /// texels, where the renderer may pick either one per pixel, producing gaps,
    /// stretching, and bleeding from neighboring atlas glyphs.
    pub(super) fn snapped_transform(
        &self,
        anchor_offsets: AnchorOffsets,
        line_index: usize,
        x_pos: &mut f32,
        character: char,
        next_character: Option<char>,
    ) -> Transform {
        let transform = self.transform_with_offsets(
            anchor_offsets,
            line_index,
            x_pos,
            character,
            next_character,
        );
        let glyph_size = self.glyph_rect(character).size().as_vec2();

        anchors::snap_to_whole_units(transform, glyph_size * transform.scale.truncate())
    }

    /// The point of the line box that lies at `anchor`, moved to the nearest
    /// whole unit, with its origin at the top-left corner of the box and y
    /// pointing down. A point halfway between two units moves toward the top
    /// right, as a pixel-snapped pre-rendered image moves its anchor.
    #[cfg(any(feature = "ui", feature = "rendered"))]
    pub(crate) fn snapped_anchor_point(&self, anchor: bevy_sprite::Anchor) -> bevy_math::Vec2 {
        let size = self.line_box_size();
        let point = bevy_math::Vec2::new((anchor.x + 0.5) * size.x, (0.5 - anchor.y) * size.y);
        bevy_math::Vec2::new((point.x + 0.5).floor(), (point.y - 0.5).ceil())
    }

    /// Computes the rectangle a glyph is drawn in within the text's line box,
    /// with its origin at the top-left corner of the box and y pointing down,
    /// as UI nodes are placed. The glyph's edges are snapped to whole units as
    /// sprite text anchored at `anchor` snaps them, relative to the
    /// [`snapped_anchor_point`](Self::snapped_anchor_point), so its left and
    /// bottom edges lie on whole units.
    ///
    /// # Parameters
    /// - `anchor`: The anchor of the line box the glyph is snapped by.
    /// - `line_index`: The index of the line the character is on.
    /// - `x_pos`: A mutable reference to the current x-position of the glyph
    ///   within its line. This value is updated to reflect the position of the
    ///   next glyph.
    /// - `character`: The character drawn.
    /// - `next_character`: The character following this one on the same line,
    ///   used for kerning.
    #[cfg(any(feature = "ui", feature = "rendered"))]
    pub(crate) fn line_box_glyph_rect(
        &self,
        anchor: bevy_sprite::Anchor,
        line_index: usize,
        x_pos: &mut f32,
        character: char,
        next_character: Option<char>,
    ) -> bevy_math::Rect {
        use super::anchors::AnchorExt as _;

        let anchor_offsets = anchor.to_anchor_offsets(self.render_config().offset_characters);
        let transform =
            self.snapped_transform(anchor_offsets, line_index, x_pos, character, next_character);
        let anchor_point = self.snapped_anchor_point(anchor);
        let center = bevy_math::Vec2::new(
            anchor_point.x + transform.translation.x,
            anchor_point.y - transform.translation.y,
        );
        let size = self.glyph_rect(character).size().as_vec2() * transform.scale.truncate();
        bevy_math::Rect::from_center_size(center, size)
    }
}
