//! Tests for wrapping lines at [`ImageFontText::max_width`]. The monospace
//! font's characters, including the space, all advance
//! [`MONOSPACE_FONT_WIDTH`] (5) pixels.

use super::*;
use crate::LongWordWrap;
use crate::tests::utils::MONOSPACE_FONT_WIDTH;

/// The lines `text` is laid out in with the monospace font, wrapped at
/// `max_width`, with `modify` applied to the tester first.
#[track_caller]
fn wrapped_lines_with(
    text: &str,
    max_width: f32,
    modify: impl FnOnce(&mut RenderContextTester<'_>),
) -> Vec<String> {
    let (app, handle) = initialize_app_with_loaded_example_font(ExampleFont::Monospace);
    let mut lines = Vec::new();
    RenderContextTester::new(&app, handle).modify_and_then_test_with(
        |tester| {
            tester.image_font_text.text = String::from(text);
            tester.image_font_text.max_width = Some(max_width);
            modify(tester);
        },
        |render_context| {
            let render_context = render_context.unwrap();
            assert_eq!(render_context.max_height(), MONOSPACE_FONT_HEIGHT);
            lines = render_context
                .lines()
                .iter()
                .map(ToString::to_string)
                .collect();
        },
    );
    lines
}

/// The lines `text` is laid out in with the monospace font, wrapped at
/// `max_width`.
#[track_caller]
fn wrapped_lines(text: &str, max_width: f32) -> Vec<String> {
    wrapped_lines_with(text, max_width, |_| {})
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
fn lines_wrap_at_the_last_whitespace_that_fits() {
    assert_eq!(
        wrapped_lines("aa bb cc dd", characters(6)),
        ["aa bb", "cc dd"]
    );
}

#[test]
fn line_exactly_as_wide_as_the_max_width_is_not_wrapped() {
    assert_eq!(wrapped_lines("aa bb cc", characters(8)), ["aa bb cc"]);
}

#[test]
fn line_one_character_wider_than_the_max_width_is_wrapped() {
    assert_eq!(
        wrapped_lines("aa bb cc", characters(8) - 0.5),
        ["aa bb", "cc"]
    );
}

#[test]
fn whitespace_at_a_wrap_is_left_out() {
    assert_eq!(wrapped_lines("aa  \t bb", characters(4)), ["aa", "bb"]);
}

#[test]
fn whitespace_at_the_start_of_a_line_is_kept() {
    assert_eq!(wrapped_lines("  aa bb", characters(5)), ["  aa", "bb"]);
}

#[test]
fn each_line_of_a_multi_line_text_is_wrapped_on_its_own() {
    let (app, handle) = initialize_app_with_loaded_example_font(ExampleFont::Monospace);
    RenderContextTester::new(&app, handle).modify_and_then_test_with(
        |tester| {
            tester.image_font_text.text = String::from("aa bb\r\ncc\ndd ee");
            tester.image_font_text.max_width = Some(characters(3));
        },
        |render_context| {
            let render_context = render_context.unwrap();
            let lines: Vec<_> = render_context
                .lines()
                .iter()
                .map(ToString::to_string)
                .collect();
            assert_eq!(lines, ["aa", "bb", "cc", "dd", "ee"]);
            assert_eq!(render_context.text_height(), 5 * MONOSPACE_FONT_HEIGHT);
        },
    );
}

#[test]
fn long_words_are_broken_between_characters_by_default() {
    assert_eq!(
        wrapped_lines("ab cdefghi j", characters(3)),
        ["ab", "cde", "fgh", "i j"]
    );
}

#[test]
fn long_words_overflow_with_long_word_wrap_overflow() {
    assert_eq!(
        wrapped_lines_with("ab cdefghi j", characters(3), |tester| {
            tester.image_font_text.long_word_wrap = LongWordWrap::Overflow;
        }),
        ["ab", "cdefghi", "j"]
    );
}

#[test]
fn a_line_keeps_its_first_character_when_it_is_wider_than_the_max_width() {
    assert_eq!(wrapped_lines("ab c", 1.0), ["a", "b", "c"]);
    assert_eq!(
        wrapped_lines_with("ab c", 1.0, |tester| {
            tester.image_font_text.long_word_wrap = LongWordWrap::Overflow;
        }),
        ["ab", "c"]
    );
}

#[test]
fn a_line_keeps_its_first_drawn_character_after_undrawn_characters() {
    // `U+200F` RLM is never drawn, and the font has no glyph for `é` and no
    // fallback character.
    assert_eq!(wrapped_lines("\u{200F}ab", 1.0), ["a", "b"]);
    assert_eq!(wrapped_lines("éab", 1.0), ["a", "b"]);
}

#[test]
fn whitespace_after_undrawn_characters_at_the_start_of_a_line_is_not_a_wrap() {
    assert_eq!(wrapped_lines(" abc", characters(2)), [" a", "bc"]);
    assert_eq!(wrapped_lines("\u{200F} abc", characters(2)), [" a", "bc"]);
    assert_eq!(wrapped_lines("é abc", characters(2)), [" a", "bc"]);
}

#[test]
fn characters_the_font_has_no_glyph_for_take_up_no_width() {
    assert_eq!(wrapped_lines("aé\u{1F600}a b", characters(4)), ["aa b"]);
}

#[test]
fn max_width_is_the_width_of_text_scaled_by_its_font_height() {
    let double_height = |tester: &mut RenderContextTester<'_>| {
        tester.image_font_text.font_height = Some(2.0 * 12.0);
    };

    // Pre-rendered text: the advances are at the font's native size.
    assert_eq!(
        wrapped_lines_with("aa bb", characters(5), double_height),
        ["aa", "bb"]
    );
    // Sprite text: the advances are scaled already.
    assert_eq!(
        wrapped_lines_with("aa bb", characters(5), |tester| {
            double_height(tester);
            tester.render_config.apply_scaling = true;
        }),
        ["aa", "bb"]
    );
    assert_eq!(
        wrapped_lines_with("aa bb", characters(10), |tester| {
            double_height(tester);
            tester.render_config.apply_scaling = true;
        }),
        ["aa bb"]
    );
}

#[test]
fn letter_spacing_counts_towards_the_width() {
    assert_eq!(
        wrapped_lines_with("aa bb", characters(5), |tester| {
            tester.render_config.letter_spacing = 1.0;
        }),
        ["aa", "bb"]
    );
}

#[test]
fn text_without_max_width_is_not_wrapped() {
    let (app, handle) = initialize_app_with_loaded_example_font(ExampleFont::Monospace);
    RenderContextTester::new(&app, handle).modify_and_then_test_with(
        |tester| {
            tester.image_font_text.text = String::from("aa bb cc dd ee ff gg hh");
        },
        |render_context| {
            assert_eq!(render_context.unwrap().lines().len(), 1);
        },
    );
}
