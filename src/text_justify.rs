//! This module defines the [`TextJustify`] enum, which decides where each line
//! of a multi-line text starts.

use bevy_reflect::{Reflect, prelude::ReflectDefault};

/// How the lines of a text are placed within the width of its widest line.
///
/// Each line is shifted by the difference between the width of the widest
/// line and its own width, times `0` for [`Self::Left`], `0.5` for
/// [`Self::Center`] and `1` for [`Self::Right`]. [`Self::Start`] and
/// [`Self::End`] are [`Self::Left`] and [`Self::Right`] in a text whose base
/// direction is left-to-right, and the other way around in a right-to-left
/// one. A text's base direction is right-to-left if its first character with
/// a strong direction, such as a Hebrew or Arabic letter, is right-to-left.
/// A line's width is the sum of its characters' advances, including any
/// whitespace it starts or ends with. The text's anchor positions the block
/// of lines as a whole either way.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Reflect, Default)]
#[reflect(Default, Debug, PartialEq, Hash)]
pub enum TextJustify {
    /// Every line starts at the left edge of the text.
    ///
    /// This is the default.
    #[default]
    Left,

    /// Every line is centered within the width of the widest line.
    Center,

    /// Every line ends at the right edge of the text.
    Right,

    /// Every line starts at the edge of the text its base direction starts
    /// at: the left edge for left-to-right text, and the right edge for
    /// right-to-left text.
    Start,

    /// Every line ends at the edge of the text its base direction ends at:
    /// the right edge for left-to-right text, and the left edge for
    /// right-to-left text.
    End,
}

impl TextJustify {
    /// The fraction of the space a line leaves in the width of the widest line
    /// that goes before the line, in a text whose base direction is
    /// right-to-left if `right_to_left` is set.
    #[must_use]
    pub const fn factor(self, right_to_left: bool) -> f32 {
        match (self, right_to_left) {
            (Self::Left, _) | (Self::Start, false) | (Self::End, true) => 0.0,
            (Self::Center, _) => 0.5,
            (Self::Right, _) | (Self::Start, true) | (Self::End, false) => 1.0,
        }
    }
}
