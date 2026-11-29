//! This module defines [`TextMeasureSettings`], the settings
//! [`ImageFont::measure`](crate::ImageFont::measure) measures text with.

use derive_setters::Setters;

#[cfg(feature = "atlas_sprites")]
use crate::atlas_sprites::ImageFontSpriteText;
#[cfg(all(feature = "atlas_sprites", feature = "ui"))]
use crate::atlas_sprites::ImageFontUiText;
#[cfg(feature = "rendered")]
use crate::rendered::ImageFontPreRenderedText;
#[cfg(all(feature = "rendered", feature = "ui"))]
use crate::rendered::ImageFontPreRenderedUiText;
use crate::{ImageFontScalingMode, LetterSpacing};

/// The settings of a text component that change the size of its text, which
/// [`ImageFont::measure`](crate::ImageFont::measure) measures the text with.
///
/// It can be made from the component the text is drawn with, so the text is
/// measured the way that component draws it:
/// [`ImageFontSpriteText`](crate::atlas_sprites::ImageFontSpriteText),
/// [`ImageFontUiText`](crate::atlas_sprites::ImageFontUiText),
/// [`ImageFontPreRenderedText`](crate::rendered::ImageFontPreRenderedText) or
/// [`ImageFontPreRenderedUiText`](crate::rendered::ImageFontPreRenderedUiText).
#[derive(Debug, Clone, Copy, PartialEq, Default, Setters)]
#[setters(into)]
#[non_exhaustive]
pub struct TextMeasureSettings {
    /// The spacing added to every character's advance, at the font's native
    /// height.
    ///
    /// The default value is `LetterSpacing::Pixel(0)`.
    pub letter_spacing: LetterSpacing,
    /// How [`ImageFontText::font_height`](crate::ImageFontText::font_height)
    /// scales the text. When `Some`, each character's advance is scaled and
    /// then truncated, rounded or kept as it is by this mode, as every text
    /// component does. When `None`, the text is measured at the font's native
    /// height and scaled as a whole.
    ///
    /// The default value is `None`.
    pub scaling_mode: Option<ImageFontScalingMode>,
}

#[cfg(feature = "atlas_sprites")]
impl From<&ImageFontSpriteText> for TextMeasureSettings {
    fn from(text: &ImageFontSpriteText) -> Self {
        Self {
            letter_spacing: text.letter_spacing,
            scaling_mode: Some(text.scaling_mode),
        }
    }
}

#[cfg(all(feature = "atlas_sprites", feature = "ui"))]
impl From<&ImageFontUiText> for TextMeasureSettings {
    fn from(text: &ImageFontUiText) -> Self {
        Self {
            letter_spacing: text.letter_spacing,
            scaling_mode: Some(text.scaling_mode),
        }
    }
}

#[cfg(feature = "rendered")]
impl From<&ImageFontPreRenderedText> for TextMeasureSettings {
    fn from(text: &ImageFontPreRenderedText) -> Self {
        Self {
            letter_spacing: text.letter_spacing,
            scaling_mode: Some(text.scaling_mode),
        }
    }
}

#[cfg(all(feature = "rendered", feature = "ui"))]
impl From<&ImageFontPreRenderedUiText> for TextMeasureSettings {
    fn from(text: &ImageFontPreRenderedUiText) -> Self {
        Self {
            letter_spacing: text.letter_spacing,
            scaling_mode: Some(text.scaling_mode),
        }
    }
}

#[cfg(test)]
mod tests;
