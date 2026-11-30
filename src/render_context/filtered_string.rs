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
//! fallback character.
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

use bevy_platform::collections::HashMap;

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
        }
    }

    /// Returns an iterator over the filtered characters.
    ///
    /// This method yields the characters of the input string that exist in the
    /// `atlas_character_map`, with the fallback character, if any, in place of
    /// each character that doesn't.
    ///
    /// # Returns
    /// An iterator that yields characters retained by the filter.
    pub(crate) fn filtered_chars(&self) -> impl Iterator<Item = char> + '_ {
        self.string
            .as_ref()
            .chars()
            .filter_map(|character| self.filter(character))
    }

    /// Returns `character` if it is in the `atlas_character_map`, and
    /// otherwise the fallback character, if any. Bidi control characters are
    /// never drawn, so they return `None`.
    pub(crate) fn filter(&self, character: char) -> Option<char> {
        if is_bidi_control(character) {
            None
        } else if self.atlas_character_map.contains_key(&character) {
            Some(character)
        } else {
            self.fallback_character
        }
    }

    /// Returns an iterator over the characters of the input string that are
    /// not in the `atlas_character_map`, in string order, leaving out bidi
    /// control characters.
    pub(crate) fn missing_chars(&self) -> impl Iterator<Item = char> + '_ {
        self.string.as_ref().chars().filter(|character| {
            !is_bidi_control(*character) && !self.atlas_character_map.contains_key(character)
        })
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
        Self::new(
            &self.string[range],
            self.atlas_character_map,
            self.fallback_character,
        )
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
    /// dropped. Characters the font doesn't support are replaced with
    /// [`Self::fallback_character_for`] the text, or left out if there is
    /// none.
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
