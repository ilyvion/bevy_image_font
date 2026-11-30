//! Tests for ordering the glyphs of each line for display with the Unicode
//! Bidirectional Algorithm, and for justifying lines by the text's base
//! direction.

use bevy_image::ImageSampler;
use bevy_math::{URect, UVec2};

use super::*;
use crate::TextJustify;

/// The characters drawn on each line of `text`, laid out with the
/// [`ExampleFont::BmFont`] font with `modify` applied to the tester first, left to right, each with its
/// column, and whether the text is right-to-left.
#[track_caller]
fn line_glyphs_with(
    text: &str,
    modify: impl FnOnce(&mut RenderContextTester<'_>),
) -> (Vec<Vec<(char, usize)>>, bool) {
    let (app, handle) = initialize_app_with_loaded_example_font(ExampleFont::BmFont);
    let mut result = (Vec::new(), false);
    RenderContextTester::new(&app, handle).modify_and_then_test_with(
        |tester| {
            tester.image_font_text.text = String::from(text);
            modify(tester);
        },
        |render_context| {
            let render_context = render_context.unwrap();
            result = (glyphs(&render_context), render_context.is_right_to_left());
        },
    );
    result
}

/// The characters drawn on each line of `text`, laid out with the
/// [`ExampleFont::BmFont`] font, left to right, each with its column, and whether the text is
/// right-to-left.
#[track_caller]
fn line_glyphs(text: &str) -> (Vec<Vec<(char, usize)>>, bool) {
    line_glyphs_with(text, |_| {})
}

/// The characters drawn on each line of the render context, left to right,
/// each with its column.
fn glyphs(render_context: &RenderContext<'_>) -> Vec<Vec<(char, usize)>> {
    render_context
        .line_glyphs()
        .iter()
        .map(|line| {
            line.iter()
                .map(|glyph| (glyph.character, glyph.column))
                .collect()
        })
        .collect()
}

#[test]
fn left_to_right_text_is_drawn_in_text_order() {
    assert_eq!(
        line_glyphs("ab c"),
        (vec![vec![('a', 0), ('b', 1), (' ', 2), ('c', 3)]], false)
    );
}

#[test]
fn a_right_to_left_word_in_left_to_right_text_is_drawn_right_to_left() {
    assert_eq!(
        line_glyphs("ab אבג"),
        (
            vec![vec![
                ('a', 0),
                ('b', 1),
                (' ', 2),
                ('ג', 5),
                ('ב', 4),
                ('א', 3)
            ]],
            false
        )
    );
}

#[test]
fn text_starting_with_a_right_to_left_letter_is_right_to_left() {
    // The English word is a left-to-right run in a right-to-left line, so it
    // is drawn left of the Hebrew word it follows.
    assert_eq!(
        line_glyphs("אבג ab"),
        (
            vec![vec![
                ('a', 4),
                ('b', 5),
                (' ', 3),
                ('ג', 2),
                ('ב', 1),
                ('א', 0)
            ]],
            true
        )
    );
}

#[test]
fn arabic_text_is_right_to_left() {
    assert_eq!(line_glyphs("اب"), (vec![vec![('ب', 1), ('ا', 0)]], true));
}

#[test]
fn the_first_strong_character_decides_the_direction_past_neutral_ones() {
    let (_, right_to_left) = line_glyphs("12 (א) ab");
    assert!(right_to_left);
    let (_, right_to_left) = line_glyphs("12 (a) אב");
    assert!(!right_to_left);
}

#[test]
fn text_without_a_strong_character_is_left_to_right() {
    assert_eq!(
        line_glyphs("12 ("),
        (vec![vec![('1', 0), ('2', 1), (' ', 2), ('(', 3)]], false)
    );
}

#[test]
fn numbers_in_right_to_left_text_are_drawn_left_to_right() {
    assert_eq!(
        line_glyphs("א 12"),
        (vec![vec![('1', 2), ('2', 3), (' ', 1), ('א', 0)]], true)
    );
}

#[test]
fn brackets_in_right_to_left_runs_are_mirrored() {
    assert_eq!(
        line_glyphs("א(ב)"),
        (vec![vec![('(', 3), ('ב', 2), (')', 1), ('א', 0)]], true)
    );
}

#[test]
fn brackets_in_left_to_right_runs_are_not_mirrored() {
    assert_eq!(
        line_glyphs("א a(b)"),
        (
            vec![vec![
                ('a', 2),
                ('(', 3),
                ('b', 4),
                (')', 5),
                (' ', 1),
                ('א', 0)
            ]],
            true
        )
    );
}

#[test]
fn the_text_direction_applies_to_every_line() {
    // The second line has only left-to-right letters, but the text is
    // right-to-left, so the neutral "!" after them goes to their left.
    assert_eq!(
        line_glyphs("אב\nab!"),
        (
            vec![vec![('ב', 1), ('א', 0)], vec![('!', 2), ('a', 0), ('b', 1)]],
            true
        )
    );
}

#[test]
fn lines_wrap_in_text_order_before_they_are_reordered() {
    let (lines, _) = line_glyphs_with("אב גד", |tester| {
        // Fits one of the two words, but not both.
        tester.image_font_text.max_width = Some(60.0);
    });
    assert_eq!(lines, [vec![('ב', 1), ('א', 0)], vec![('ד', 1), ('ג', 0)]]);
}

/// The lines `text` wraps into with the [`ExampleFont::BmFont`] font at the
/// width it has on one line, and at 1 pixel less.
#[track_caller]
fn lines_at_and_below_one_line_width(text: &str) -> (Vec<Vec<char>>, Vec<Vec<char>>) {
    let (app, handle) = initialize_app_with_loaded_example_font(ExampleFont::BmFont);
    let tester = RenderContextTester::new(&app, handle);
    let mut one_line_width = 0.0;
    tester.modify_and_then_test_with(
        |tester| tester.image_font_text.text = String::from(text),
        |render_context| {
            let render_context = render_context.unwrap();
            // The test texts rely on the font kerning a space after "L", but
            // not "L" after a space.
            assert!(
                render_context.character_advance('L', Some(' '))
                    < render_context.character_advance('L', None)
            );
            assert_eq!(render_context.character_kerning(' ', 'L'), None);
            one_line_width = render_context.text_width();
        },
    );
    let lines_at = |max_width: f32| {
        let mut lines = Vec::new();
        tester.modify_and_then_test_with(
            |tester| {
                tester.image_font_text.text = String::from(text);
                tester.image_font_text.max_width = Some(max_width);
            },
            |render_context| {
                lines = glyphs(&render_context.unwrap())
                    .into_iter()
                    .map(|line| line.into_iter().map(|(character, _)| character).collect())
                    .collect();
            },
        );
        lines
    };
    (lines_at(one_line_width), lines_at(one_line_width - 1.0))
}

#[test]
fn wrapping_measures_a_line_with_kerning_that_only_display_order_has() {
    // The space is before "L" in the text, but drawn right of it, so the line
    // is drawn with the kerning and fits in its own width.
    let (at, below) = lines_at_and_below_one_line_width("א L");
    assert_eq!(at, [vec!['L', ' ', 'א']]);
    assert_eq!(below, [vec!['א'], vec!['L']]);
}

#[test]
fn wrapping_measures_a_line_without_kerning_that_only_text_order_has() {
    // The space is after "L" in the text, but drawn left of it, so the line is
    // drawn without the kerning and is too wide for 1 pixel less.
    let (at, below) = lines_at_and_below_one_line_width("בL א");
    assert_eq!(at, [vec!['א', ' ', 'L', 'ב']]);
    assert_eq!(below, [vec!['L', 'ב'], vec!['א']]);
}

#[test]
fn fallback_characters_are_drawn_in_place_of_missing_ones_in_right_to_left_text() {
    let (lines, _) = line_glyphs_with("א\u{E000}ב", |tester| {
        tester.image_font_text.fallback_character = Some('?');
    });
    assert_eq!(lines, [vec![('ב', 2), ('?', 1), ('א', 0)]]);
}

#[test]
fn a_directional_mark_orders_the_text_without_being_drawn() {
    // The font has a glyph for LRM. In this right-to-left text, the "!" after
    // "ab" goes to their left, unless an LRM after it makes it left-to-right.
    assert_eq!(
        line_glyphs("א ab!"),
        (
            vec![vec![('!', 4), ('a', 2), ('b', 3), (' ', 1), ('א', 0)]],
            true
        )
    );
    assert_eq!(
        line_glyphs("א ab!\u{200E}"),
        (
            vec![vec![('a', 2), ('b', 3), ('!', 4), (' ', 1), ('א', 0)]],
            true
        )
    );
}

#[test]
fn a_bracket_is_not_mirrored_if_the_font_has_no_mirrored_form() {
    let mut layouts = Assets::<TextureAtlasLayout>::default();
    let (atlas_character_map, layout) = ImageFont::mapped_atlas_layout_from_char_map(
        0,
        UVec2::new(20, 10),
        [
            ('א', URect::new(0, 0, 10, 10)),
            ('(', URect::new(10, 0, 20, 10)),
        ]
        .into_iter(),
    );
    let image_font = ImageFont::new(
        Vec::new(),
        atlas_character_map,
        vec![layouts.add(layout)],
        ImageSampler::default(),
    );
    let image_font_text = ImageFontText::default().text("א(");

    let render_context = RenderContext::new(
        &image_font,
        &image_font_text,
        RenderConfig::default(),
        &layouts,
    )
    .unwrap();

    assert_eq!(glyphs(&render_context), [vec![('(', 1), ('א', 0)]]);
}

/// The start of each line of `text`, laid out with the
/// [`ExampleFont::BmFont`] font and justified by `justify`, and the width of each line subtracted from the
/// width of the text.
#[track_caller]
fn line_starts_and_spaces(text: &str, justify: TextJustify) -> (Vec<f32>, Vec<f32>) {
    let (app, handle) = initialize_app_with_loaded_example_font(ExampleFont::BmFont);
    let mut result = (Vec::new(), Vec::new());
    RenderContextTester::new(&app, handle).modify_and_then_test_with(
        |tester| {
            tester.image_font_text.text = String::from(text);
            tester.image_font_text.justify = justify;
        },
        |render_context| {
            let render_context = render_context.unwrap();
            let line_count = render_context.line_glyphs().len();
            result = (
                (0..line_count)
                    .map(|line_index| render_context.line_start(line_index))
                    .collect(),
                (0..line_count)
                    .map(|line_index| {
                        render_context.text_width() - render_context.line_width(line_index)
                    })
                    .collect(),
            );
        },
    );
    result
}

#[test]
fn start_and_end_justify_by_the_base_direction() {
    for (text, start_is_left) in [("ab\na", true), ("אב\nא", false)] {
        let (_, spaces) = line_starts_and_spaces(text, TextJustify::Left);
        assert_eq!(spaces[0], 0.0, "{text:?}");
        assert!(spaces[1] > 0.0, "{text:?}");
        let left = vec![0.0, 0.0];
        let right = spaces;

        let (start, _) = line_starts_and_spaces(text, TextJustify::Start);
        let (end, _) = line_starts_and_spaces(text, TextJustify::End);
        if start_is_left {
            assert_eq!((start, end), (left, right), "{text:?}");
        } else {
            assert_eq!((start, end), (right, left), "{text:?}");
        }
    }
}

#[test]
fn left_center_and_right_ignore_the_base_direction() {
    let (left, spaces) = line_starts_and_spaces("אב\nא", TextJustify::Left);
    assert_eq!(left, [0.0, 0.0]);
    let (center, _) = line_starts_and_spaces("אב\nא", TextJustify::Center);
    assert_eq!(center, [0.0, spaces[1] / 2.0]);
    let (right, _) = line_starts_and_spaces("אב\nא", TextJustify::Right);
    assert_eq!(right, spaces);
}

#[test]
fn kerning_applies_between_glyphs_drawn_next_to_each_other() {
    // Both texts are drawn as "L", space, "א", so both kern the space after
    // "L", although in the right-to-left text the space is before "L".
    let (app, handle) = initialize_app_with_loaded_example_font(ExampleFont::BmFont);
    let width = |text: &str| {
        let mut width = 0.0;
        RenderContextTester::new(&app, handle.clone()).modify_and_then_test_with(
            |tester| tester.image_font_text.text = String::from(text),
            |render_context| {
                let render_context = render_context.unwrap();
                // The texts rely on the font kerning a space after "L", but
                // not "L" after a space.
                assert!(
                    render_context.character_advance('L', Some(' '))
                        < render_context.character_advance('L', None)
                );
                assert_eq!(render_context.character_kerning(' ', 'L'), None);
                width = render_context.text_width();
            },
        );
        width
    };
    assert_eq!(width("א L"), width("L א"));
}
