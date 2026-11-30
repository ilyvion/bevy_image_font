//! [`RenderContext`] methods for wrapping lines at the text's
//! [`ImageFontText::max_width`](crate::ImageFontText::max_width).

use std::mem;

use unicode_bidi::BidiInfo;

use super::RenderContext;
use super::filtered_string::FilteredString;
use crate::LongWordWrap;

/// A line of text, filtered to the characters the font supports.
type Line<'assets> = FilteredString<'assets, &'assets str>;

impl<'assets> RenderContext<'assets> {
    /// Replaces the lines of the text with the lines they wrap into at the
    /// text's maximum width, if it has one.
    ///
    /// The line height is computed from the lines before they are wrapped, so
    /// wrapping doesn't change it. Each wrapped line is measured in the order
    /// its glyphs are drawn in, which `bidi_info`, computed for the text,
    /// decides.
    pub(super) fn wrap_lines(&mut self, bidi_info: &BidiInfo<'_>) {
        let Some(max_width) = self.image_font_text.max_width else {
            return;
        };
        // Caches the line height while the lines are still unwrapped, and
        // before they are taken away to measure them.
        self.max_height();
        let scale = self.advance_scale();
        let lines = mem::take(&mut self.lines);
        let wrapped_lines = lines
            .iter()
            .flat_map(|line| self.wrap_line(bidi_info, line, max_width, scale))
            .collect();
        self.lines = wrapped_lines;
    }

    /// The factor that turns the sum of [`Self::character_advance`]s into the
    /// width of the text as drawn: the text's font height over its line
    /// height when the advances are not scaled already, and `1` otherwise.
    #[expect(
        clippy::cast_precision_loss,
        reason = "`max_height` won't ever be particularly large"
    )]
    pub(super) fn advance_scale(&self) -> f32 {
        match self.image_font_text.font_height {
            Some(font_height) if !self.render_config.apply_scaling => {
                font_height / self.max_height() as f32
            }
            _ => 1.0,
        }
    }

    /// Splits `line` into the lines it wraps into at `max_width`, where the
    /// width of a line is the sum of its advances in the order they are drawn
    /// in times `scale`.
    fn wrap_line(
        &self,
        bidi_info: &BidiInfo<'_>,
        line: &Line<'assets>,
        max_width: f32,
        scale: f32,
    ) -> Vec<Line<'assets>> {
        let reorders = self.may_reorder(bidi_info, line);
        let mut lines = Vec::new();
        let mut start = 0;
        loop {
            let (end, next_start) =
                self.fit_line(bidi_info, line, reorders, start, max_width, scale);
            lines.push(line.substring(start..end));
            let Some(next_start) = next_start else {
                return lines;
            };
            start = next_start;
        }
    }

    /// Finds how much of `line`, from the byte index `start`, fits in
    /// `max_width`. If `reorders`, a wrapped line is reordered for display
    /// with `bidi_info` to measure it, as its glyphs can be drawn in another
    /// order than text order, which changes which glyphs are kerned.
    ///
    /// # Returns
    /// The byte index the wrapped line ends at, and the byte index the next
    /// wrapped line starts at, or `None` if the rest of `line` fits.
    fn fit_line(
        &self,
        bidi_info: &BidiInfo<'_>,
        line: &Line<'assets>,
        reorders: bool,
        start: usize,
        max_width: f32,
        scale: f32,
    ) -> (usize, Option<usize>) {
        let text = line.as_str();
        let mut width = LineWidth::new(self);
        let mut has_word = false;
        let mut whitespace_start = None;
        let mut last_break = None;

        for (offset, character) in text[start..].char_indices() {
            let index = start + offset;
            let filtered_character = line.filter_at(index, character);

            if character.is_whitespace() {
                if has_word && whitespace_start.is_none() {
                    whitespace_start = Some(index);
                }
                width.push(filtered_character);
                continue;
            }

            if let Some(whitespace_start) = whitespace_start.take() {
                last_break = Some((whitespace_start, index));
            }
            if has_word {
                let candidate_width = if reorders {
                    let candidate = line.substring(start..index + character.len_utf8());
                    self.glyphs_width(&self.order_line(bidi_info, &candidate))
                } else {
                    width.with(filtered_character)
                };
                if candidate_width * scale > max_width {
                    if let Some((end, next_start)) = last_break {
                        return (end, Some(next_start));
                    }
                    if self.image_font_text.long_word_wrap == LongWordWrap::Break {
                        return (index, Some(index));
                    }
                }
            }
            width.push(filtered_character);
            // Only drawn characters make a word, so a line is never broken off
            // after nothing but undrawn characters.
            has_word |= filtered_character.is_some();
        }

        (text.len(), None)
    }
}

/// The sum of the advances of a line's characters, measured one character at
/// a time in text order, each kerned towards the character after it.
struct LineWidth<'context, 'assets> {
    /// The context the advances are computed with.
    render_context: &'context RenderContext<'assets>,
    /// The sum of the advances of the characters before the last one, each
    /// with its kerning towards the character after it.
    width: f32,
    /// The last character, whose advance depends on the character after it.
    last_character: Option<char>,
}

impl<'context, 'assets> LineWidth<'context, 'assets> {
    /// Starts measuring an empty line.
    fn new(render_context: &'context RenderContext<'assets>) -> Self {
        Self {
            render_context,
            width: 0.0,
            last_character: None,
        }
    }

    /// The width of the line with `next_character` added to it. `None` adds
    /// nothing, as a character the font can't draw takes up no space.
    fn with(&self, next_character: Option<char>) -> f32 {
        let advance = |character, next_character| {
            self.render_context
                .character_advance(character, next_character)
        };
        let last_advance = self.last_character.map_or(0.0, |last_character| {
            advance(last_character, next_character)
        });
        let next_advance =
            next_character.map_or(0.0, |next_character| advance(next_character, None));
        self.width + last_advance + next_advance
    }

    /// Adds `next_character` to the line. `None` adds nothing.
    fn push(&mut self, next_character: Option<char>) {
        let Some(next_character) = next_character else {
            return;
        };
        if let Some(last_character) = self.last_character {
            self.width += self
                .render_context
                .character_advance(last_character, Some(next_character));
        }
        self.last_character = Some(next_character);
    }
}
