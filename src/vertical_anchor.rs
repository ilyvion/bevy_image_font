//! This module defines the [`VerticalAnchor`] enum, which decides what the
//! vertical part of a text's anchor positions.

use bevy_reflect::{Reflect, prelude::ReflectDefault};

/// What a text's anchor positions vertically: the box of its lines, or its
/// first line's baseline.
///
/// Texts anchored on their baseline at the same height share a baseline,
/// whatever their fonts or [`ImageFontText::font_height`]s, so their glyphs
/// sit on one line.
///
/// [`ImageFontText::font_height`]: crate::ImageFontText::font_height
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Reflect, Default)]
#[reflect(Default, Debug, PartialEq, Hash)]
pub enum VerticalAnchor {
    /// The anchor positions the box of the text's lines, from the top of its
    /// first line to the bottom of its last.
    ///
    /// This is the default.
    #[default]
    LineBox,

    /// The first line's baseline (see [`ImageFont::baseline`]) lies at the
    /// text's position, and the anchor only positions the text horizontally.
    ///
    /// [`ImageFont::baseline`]: crate::ImageFont::baseline
    Baseline,
}
