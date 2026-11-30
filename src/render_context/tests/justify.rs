//! Tests for placing lines within the text's width by
//! [`ImageFontText::justify`]. The monospace font's characters, including the
//! space, all advance [`MONOSPACE_FONT_WIDTH`] (5) pixels.

use super::*;
use crate::TextJustify;
use crate::tests::utils::MONOSPACE_FONT_WIDTH;

/// The start of each line of `text`, laid out with the monospace font and
/// justified by `justify`, with `modify` applied to the tester first.
#[track_caller]
fn line_starts_with(
    text: &str,
    justify: TextJustify,
    modify: impl FnOnce(&mut RenderContextTester<'_>),
) -> Vec<f32> {
    let (app, handle) = initialize_app_with_loaded_example_font(ExampleFont::Monospace);
    let mut line_starts = Vec::new();
    RenderContextTester::new(&app, handle).modify_and_then_test_with(
        |tester| {
            tester.image_font_text.text = String::from(text);
            tester.image_font_text.justify = justify;
            modify(tester);
        },
        |render_context| {
            let render_context = render_context.unwrap();
            line_starts = (0..render_context.lines().len())
                .map(|line_index| render_context.line_start(line_index))
                .collect();
        },
    );
    line_starts
}

/// The start of each line of `text`, laid out with the monospace font and
/// justified by `justify`.
#[track_caller]
fn line_starts(text: &str, justify: TextJustify) -> Vec<f32> {
    line_starts_with(text, justify, |_| {})
}

/// The width of `characters` monospace characters at the font's native size.
#[expect(
    clippy::cast_precision_loss,
    reason = "the magnitude of the numbers we're working on here are too small to lose anything"
)]
fn characters(characters: u32) -> f32 {
    (characters * MONOSPACE_FONT_WIDTH) as f32
}

#[test]
fn left_justified_lines_start_at_the_left_edge() {
    assert_eq!(
        line_starts("aaaa\naa\n", TextJustify::Left),
        [0.0, 0.0, 0.0]
    );
}

#[test]
fn left_is_the_default_justification() {
    assert_eq!(ImageFontText::default().justify, TextJustify::Left);
}

#[test]
fn centered_lines_start_after_half_the_space_they_leave() {
    assert_eq!(
        line_starts("aaaa\naa\n", TextJustify::Center),
        [0.0, characters(1), characters(2)]
    );
}

#[test]
fn right_justified_lines_end_at_the_right_edge() {
    assert_eq!(
        line_starts("aaaa\naa\n", TextJustify::Right),
        [0.0, characters(2), characters(4)]
    );
}

#[test]
fn whitespace_counts_towards_the_width_of_a_line() {
    assert_eq!(line_starts("aaaa\naa  ", TextJustify::Right), [0.0, 0.0]);
}

#[test]
fn wrapped_lines_are_justified_within_the_widest_line_not_the_max_width() {
    assert_eq!(
        line_starts_with("aaaa aa bbbbbbbb", TextJustify::Right, |tester| {
            tester.image_font_text.max_width = Some(characters(10));
        }),
        [characters(1), 0.0]
    );
}

#[test]
fn line_starts_are_in_the_units_of_the_advances() {
    // Sprite text: the advances are scaled by the font height.
    assert_eq!(
        line_starts_with("aaaa\naa", TextJustify::Right, |tester| {
            tester.image_font_text.font_height = Some(2.0 * 12.0);
            tester.render_config.apply_scaling = true;
        }),
        [0.0, 2.0 * characters(2)]
    );
    // Pre-rendered text: the advances are at the font's native size.
    assert_eq!(
        line_starts_with("aaaa\naa", TextJustify::Right, |tester| {
            tester.image_font_text.font_height = Some(2.0 * 12.0);
        }),
        [0.0, characters(2)]
    );
}

#[test]
fn letter_spacing_counts_towards_the_width_of_a_line() {
    assert_eq!(
        line_starts_with("aaaa\naa", TextJustify::Right, |tester| {
            tester.render_config.letter_spacing = 1.0;
        }),
        [0.0, characters(2) + 2.0]
    );
}
