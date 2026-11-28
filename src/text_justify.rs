//! This module defines the [`TextJustify`] enum, which decides where each line
//! of a multi-line text starts.

use bevy_reflect::{Reflect, prelude::ReflectDefault};

/// How the lines of a text are placed within the width of its widest line.
///
/// Each line is shifted by the difference between the width of the widest
/// line and its own width, times `0` for [`Self::Left`], `0.5` for
/// [`Self::Center`] and `1` for [`Self::Right`]. A line's width is the sum of
/// its characters' advances, including any whitespace it starts or ends with.
/// The text's anchor positions the block of lines as a whole either way.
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
}

impl TextJustify {
    /// The fraction of the space a line leaves in the width of the widest line
    /// that goes before the line.
    #[must_use]
    pub const fn factor(self) -> f32 {
        match self {
            Self::Left => 0.0,
            Self::Center => 0.5,
            Self::Right => 1.0,
        }
    }
}
