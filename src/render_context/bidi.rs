//! [`RenderContext`] methods for putting the glyphs of each line in the order
//! they are drawn in, left to right, with the Unicode Bidirectional Algorithm.

use std::ops::Range;

use icu_properties::CodePointMapData;
use icu_properties::props::{BidiClass, BidiMirroringGlyph};
use unicode_bidi::{BidiInfo, Direction, LTR_LEVEL, Level, RTL_LEVEL};

use super::RenderContext;
use super::filtered_string::FilteredString;

/// A glyph drawn on a line of the text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct LineGlyph {
    /// The character whose glyph is drawn: the text's character, the glyph
    /// shaping chose for it, such as an Arabic letter's form or a ligature,
    /// the fallback character for one the font has no glyph for, or the
    /// mirrored form of a character such as a bracket in a right-to-left run,
    /// if the font has it.
    pub(crate) character: char,
    /// The glyph's position among the glyphs of its line in text order,
    /// counted from 0.
    pub(crate) column: usize,
}

/// A character of a line that is drawn, in text order.
struct LogicalGlyph {
    /// The byte index of the character in the text.
    index: usize,
    /// The character in the text.
    original: char,
    /// The character drawn for it when it isn't mirrored.
    filtered: char,
    /// Whether it is drawn mirrored in a right-to-left run, if it has a
    /// mirrored form: it is not when shaping draws it as another glyph.
    mirrorable: bool,
}

impl<'assets> RenderContext<'assets> {
    /// Decides the text's base direction and runs the Unicode Bidirectional
    /// Algorithm on the text.
    ///
    /// The base direction is right-to-left if the text's first character with
    /// a strong direction, such as a Hebrew or Arabic letter, is
    /// right-to-left, and left-to-right otherwise. It applies to every line of
    /// the text.
    pub(super) fn resolve_bidi(&mut self) -> BidiInfo<'assets> {
        let text = self.image_font_text.text.as_str();
        let bidi_classes = CodePointMapData::<BidiClass>::new();
        self.right_to_left =
            unicode_bidi::get_base_direction_full_with_data_source(&bidi_classes, text)
                == Direction::Rtl;
        let base_level = if self.right_to_left {
            RTL_LEVEL
        } else {
            LTR_LEVEL
        };
        BidiInfo::new_with_data_source(&bidi_classes, text, Some(base_level))
    }

    /// Computes the glyphs of each line in the order they are drawn in, left
    /// to right.
    pub(super) fn order_lines(&mut self, bidi_info: &BidiInfo<'_>) {
        self.line_glyphs = self
            .lines
            .iter()
            .map(|line| self.order_line(bidi_info, line))
            .collect();
    }

    /// Checks whether the glyphs of `line`, a part of the text `bidi_info` was
    /// computed for, can be drawn in another order than text order: whether
    /// the text is right-to-left or `line` has a right-to-left character.
    pub(super) fn may_reorder(
        &self,
        bidi_info: &BidiInfo<'_>,
        line: &FilteredString<'assets, &'assets str>,
    ) -> bool {
        self.right_to_left
            || bidi_info.levels[Self::text_range(bidi_info, line)]
                .iter()
                .any(Level::is_rtl)
    }

    /// The byte range of `line` in the text `bidi_info` was computed for, which
    /// `line` is a part of.
    fn text_range(
        bidi_info: &BidiInfo<'_>,
        line: &FilteredString<'assets, &'assets str>,
    ) -> Range<usize> {
        let line_text = line.as_str();
        let start = line_text.as_ptr().addr() - bidi_info.text.as_ptr().addr();
        start..start + line_text.len()
    }

    /// Computes the glyphs of `line`, a part of the text `bidi_info` was
    /// computed for, in the order they are drawn in, left to right.
    pub(super) fn order_line(
        &self,
        bidi_info: &BidiInfo<'_>,
        line: &FilteredString<'assets, &'assets str>,
    ) -> Vec<LineGlyph> {
        let line_text = line.as_str();
        let range = Self::text_range(bidi_info, line);
        let start = range.start;
        let logical_glyphs: Vec<_> = line_text
            .char_indices()
            .filter_map(|(offset, original)| {
                line.filter_at(offset, original)
                    .map(|filtered| LogicalGlyph {
                        index: start + offset,
                        original,
                        filtered,
                        mirrorable: !line.is_shaped_at(offset),
                    })
            })
            .collect();

        let in_text_order = || {
            logical_glyphs
                .iter()
                .enumerate()
                .map(|(column, glyph)| LineGlyph {
                    character: glyph.filtered,
                    column,
                })
                .collect()
        };
        if !self.may_reorder(bidi_info, line) {
            return in_text_order();
        }
        let Some(paragraph) = bidi_info.paragraphs.iter().find(|paragraph| {
            paragraph.range.start <= range.start && range.end <= paragraph.range.end
        }) else {
            return in_text_order();
        };

        let (levels, runs) = bidi_info.visual_runs(paragraph, range);
        let mirroring = CodePointMapData::<BidiMirroringGlyph>::new();
        let mut line_glyphs = Vec::with_capacity(logical_glyphs.len());
        for run in runs {
            let first = logical_glyphs.partition_point(|glyph| glyph.index < run.start);
            let end = logical_glyphs.partition_point(|glyph| glyph.index < run.end);
            let run_glyphs = logical_glyphs[first..end]
                .iter()
                .enumerate()
                .map(|(offset, glyph)| (first + offset, glyph));

            if levels[run.start].is_rtl() {
                line_glyphs.extend(run_glyphs.rev().map(|(column, glyph)| {
                    LineGlyph {
                        character: glyph
                            .mirrorable
                            .then(|| mirroring.get(glyph.original).mirroring_glyph)
                            .flatten()
                            .filter(|mirrored| {
                                self.image_font.atlas_character_map.contains_key(mirrored)
                            })
                            .unwrap_or(glyph.filtered),
                        column,
                    }
                }));
            } else {
                line_glyphs.extend(run_glyphs.map(|(column, glyph)| LineGlyph {
                    character: glyph.filtered,
                    column,
                }));
            }
        }
        line_glyphs
    }
}
