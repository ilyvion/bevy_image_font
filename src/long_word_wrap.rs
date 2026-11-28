//! This module defines the [`LongWordWrap`] enum, which decides what happens
//! to a word wider than an [`ImageFontText::max_width`](crate::ImageFontText::max_width).

use bevy_reflect::{Reflect, prelude::ReflectDefault};

/// What happens to a word that is wider than its text's
/// [`ImageFontText::max_width`](crate::ImageFontText::max_width) on a line of
/// its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Reflect, Default)]
#[reflect(Default, Debug, PartialEq, Hash)]
pub enum LongWordWrap {
    /// The word is split between the characters where it reaches the maximum
    /// width, and the rest of it continues on the next line. A line only
    /// grows wider than the maximum width when its first character alone is.
    ///
    /// This is the default.
    #[default]
    Break,

    /// The word is kept whole on a line of its own, extending past the
    /// maximum width.
    Overflow,
}
