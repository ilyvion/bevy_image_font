#![allow(
    dead_code,
    reason = "private utility code that, depending on the activated feature set, will sometimes be missing uses"
)]
//! A module for filtering strings based on a character map.
//!
//! This module provides the [`FilteredString`] type, which offers a reusable
//! and efficient abstraction for working with strings filtered according to a
//! predefined character map. This is particularly useful in scenarios where
//! only a subset of characters are supported, such as rendering text with an
//! `ImageFont`. Unsupported characters are left out, or replaced with a
//! fallback character, and characters can be shaped into other glyphs, such
//! as the forms of Arabic letters and ligatures.
//!
//! # Key Features
//! - **Efficient Filtering:** Filters strings without unnecessary allocations,
//!   making it suitable for performance-sensitive contexts.
//! - **Iterator Support:** Allows iteration over filtered characters for
//!   further processing.
//! - **Display Implementation:** Can be directly converted to a string
//!   representation of the filtered content.
//!
//! # Usage
//! This module is typically used in conjunction with image font rendering
//! systems, where only characters supported by the font's atlas are allowed. It
//! ensures unsupported characters are ignored or replaced while preserving the
//! order of the valid characters.

use std::fmt;
use std::ops::Range;
use std::sync::Arc;

use bevy_platform::collections::HashMap;

use super::shaping::{Shaped, shape_line};
use crate::{ImageFont, ImageFontCharacter, ImageFontText};

/// A wrapper type for filtering characters from a string based on a character
/// map.
///
/// This type allows you to filter out characters from a string that do not
/// exist in the given `atlas_character_map`, or replace them with a fallback
/// character. It provides a reusable abstraction for working with filtered
/// strings efficiently, avoiding unnecessary allocations.
#[derive(Debug)]
pub(crate) struct FilteredString<'map, S: AsRef<str>> {
    /// The input string to be filtered.
    ///
    /// This string serves as the source for filtering operations. Characters
    /// in this string are compared against the characters in
    /// `atlas_character_map`.
    string: S,

    /// A reference to a map of characters to their indices in a texture atlas.
    ///
    /// This map determines which characters from `string` are retained during
    /// filtering. Only characters present as keys in this map will be included
    /// in the filtered output.
    atlas_character_map: &'map HashMap<char, ImageFontCharacter>,

    /// The character that replaces each character of `string` that is not in
    /// `atlas_character_map`. When `None`, those characters are left out.
    fallback_character: Option<char>,

    /// The characters of the shaped line that `string` is a part of that are
    /// drawn as something other than themselves, by their byte offset in that
    /// line, sorted by offset. See [`shape_line`].
    shaping: Arc<[(usize, Shaped)]>,

    /// The byte offset of `string` in the shaped line it is a part of.
    shaping_offset: usize,
}

impl<'map, S: AsRef<str>> FilteredString<'map, S> {
    /// Creates a new `FilteredString` instance.
    ///
    /// # Parameters
    /// - `string`: The input string to be filtered.
    /// - `atlas_character_map`: A reference to a character map that determines
    ///   which characters are retained.
    /// - `fallback_character`: The character that replaces characters not in
    ///   `atlas_character_map`, or `None` to leave them out.
    ///
    /// # Returns
    /// A `FilteredString` instance that can produce iterators over the filtered
    /// characters.
    pub(crate) fn new(
        string: S,
        atlas_character_map: &'map HashMap<char, ImageFontCharacter>,
        fallback_character: Option<char>,
    ) -> Self {
        Self {
            string,
            atlas_character_map,
            fallback_character,
            shaping: Arc::new([]),
            shaping_offset: 0,
        }
    }

    /// Shapes the string with `image_font`, whose `atlas_character_map` this
    /// string is filtered with. See [`shape_line`].
    pub(crate) fn shaped(mut self, image_font: &ImageFont) -> Self {
        self.shaping = shape_line(image_font, self.string.as_ref()).into();
        self.shaping_offset = 0;
        self
    }

    /// What shaping draws the character at byte `offset` in the string as,
    /// or `None` if it is drawn as itself.
    fn shaped_at(&self, offset: usize) -> Option<Shaped> {
        let offset = self.shaping_offset + offset;
        let index = self
            .shaping
            .binary_search_by_key(&offset, |&(offset, _)| offset)
            .ok()?;
        Some(self.shaping[index].1)
    }

    /// Whether shaping draws the character at byte `offset` in the string as
    /// something other than itself.
    pub(crate) fn is_shaped_at(&self, offset: usize) -> bool {
        self.shaped_at(offset).is_some()
    }

    /// Returns an iterator over the filtered characters.
    ///
    /// This method yields the glyph drawn for each character of the input
    /// string (see [`Self::filter_at`]), leaving out characters that aren't
    /// drawn.
    ///
    /// # Returns
    /// An iterator that yields characters retained by the filter.
    pub(crate) fn filtered_chars(&self) -> impl Iterator<Item = char> + '_ {
        self.string
            .as_ref()
            .char_indices()
            .filter_map(|(offset, character)| self.filter_at(offset, character))
    }

    /// Returns the glyph drawn for `character`, the character at byte
    /// `offset` in the string: the glyph shaping chose for it, or else
    /// `character` if it is in the `atlas_character_map`, and otherwise the
    /// fallback character, if any. Bidi control characters and characters
    /// drawn as part of a ligature before them are never drawn, so they
    /// return `None`.
    pub(crate) fn filter_at(&self, offset: usize, character: char) -> Option<char> {
        match self.shaped_at(offset) {
            Some(Shaped::Glyph(glyph)) => Some(glyph),
            Some(Shaped::Hidden) => None,
            None if is_bidi_control(character) => None,
            None if self.atlas_character_map.contains_key(&character) => Some(character),
            None => self.fallback_character,
        }
    }

    /// Returns an iterator over the characters of the input string that are
    /// not in the `atlas_character_map` and that shaping doesn't draw as
    /// something else, in string order, leaving out bidi control characters.
    pub(crate) fn missing_chars(&self) -> impl Iterator<Item = char> + '_ {
        self.string
            .as_ref()
            .char_indices()
            .filter(|&(offset, character)| {
                !is_bidi_control(character)
                    && !self.atlas_character_map.contains_key(&character)
                    && !self.is_shaped_at(offset)
            })
            .map(|(_, character)| character)
    }

    /// Checks if the filtered string is empty.
    ///
    /// # Returns
    /// `true` if there are no characters in the filtered string; otherwise,
    /// `false`.
    #[inline]
    pub(crate) fn is_empty(&self) -> bool {
        self.filtered_chars().next().is_none()
    }
}

impl<'text> FilteredString<'_, &'text str> {
    /// Returns the input string.
    pub(crate) fn as_str(&self) -> &'text str {
        self.string
    }

    /// Returns the part of the input string in the byte `range`, filtered the
    /// same way.
    pub(crate) fn substring(&self, range: Range<usize>) -> Self {
        Self {
            string: &self.string[range.clone()],
            atlas_character_map: self.atlas_character_map,
            fallback_character: self.fallback_character,
            shaping: Arc::clone(&self.shaping),
            shaping_offset: self.shaping_offset + range.start,
        }
    }
}

/// Whether `character` is one of the directional marks, embeddings, overrides
/// and isolates that steer the Unicode Bidirectional Algorithm. They are read
/// from the unfiltered text by the bidi algorithm and have no glyph.
fn is_bidi_control(character: char) -> bool {
    use unicode_bidi::format_chars::{ALM, FSI, LRE, LRI, LRM, LRO, PDF, PDI, RLE, RLI, RLM, RLO};

    matches!(
        character,
        ALM | LRM | RLM | LRE | RLE | PDF | LRO | RLO | LRI | RLI | FSI | PDI
    )
}

impl<S: AsRef<str>> fmt::Display for FilteredString<'_, S> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        for character in self.filtered_chars() {
            write!(formatter, "{character}")?;
        }
        Ok(())
    }
}

impl ImageFont {
    /// Splits the text of `image_font_text` into lines and filters each line
    /// to the characters the font supports.
    ///
    /// The text is split at every `\n`, and a `\r` directly before it is
    /// dropped. Each line is shaped (see [`shape_line`]), and characters the
    /// font doesn't support are replaced with [`Self::fallback_character_for`]
    /// the text, or left out if there is none.
    ///
    /// # Notes
    /// This function requires either the `rendered` or `atlas_sprites` feature
    /// to be enabled.
    pub(crate) fn filter_lines<'text>(
        &'text self,
        image_font_text: &'text ImageFontText,
    ) -> impl Iterator<Item = FilteredString<'text, &'text str>> {
        let fallback_character = self.fallback_character_for(image_font_text);
        image_font_text.text.split('\n').map(move |line| {
            FilteredString::new(
                line.strip_suffix('\r').unwrap_or(line),
                &self.atlas_character_map,
                fallback_character,
            )
            .shaped(self)
        })
    }

    /// Returns the character drawn in place of characters of `image_font_text`
    /// that the font doesn't support: the text's
    /// [`ImageFontText::fallback_character`] if the font has it, and otherwise
    /// the font's [`ImageFont::fallback_character`] if the font has it.
    pub(crate) fn fallback_character_for(&self, image_font_text: &ImageFontText) -> Option<char> {
        [image_font_text.fallback_character, self.fallback_character]
            .into_iter()
            .flatten()
            .find(|character| self.atlas_character_map.contains_key(character))
    }
}

#[cfg(test)]
mod tests;
