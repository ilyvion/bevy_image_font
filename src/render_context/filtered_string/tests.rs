#![allow(clippy::unwrap_used, reason = "test code panics to indicate errors")]

use super::*;

/// A character map holding `characters`, each at its own index.
fn character_map(characters: &str) -> HashMap<char, ImageFontCharacter> {
    characters
        .chars()
        .enumerate()
        .map(|(character_index, character)| {
            (
                character,
                ImageFontCharacter {
                    page_index: 0,
                    character_index,
                    ..Default::default()
                },
            )
        })
        .collect()
}

#[test]
fn filters_chars() {
    let atlas_character_map = character_map("ab");

    let filtered_string = FilteredString::new("abcd", &atlas_character_map, None);
    let filtered_chars: Vec<_> = filtered_string.filtered_chars().collect();

    assert_eq!(filtered_chars, vec!['a', 'b']);
}

#[test]
fn replaces_missing_chars_with_the_fallback_character() {
    let atlas_character_map = character_map("ab?");

    let filtered_string = FilteredString::new("acbd", &atlas_character_map, Some('?'));
    let filtered_chars: Vec<_> = filtered_string.filtered_chars().collect();

    assert_eq!(filtered_chars, vec!['a', '?', 'b', '?']);
}

#[test]
fn missing_chars_are_the_chars_not_in_the_map() {
    let atlas_character_map = character_map("ab?");

    let filtered_string = FilteredString::new("acbdc", &atlas_character_map, Some('?'));
    let missing_chars: Vec<_> = filtered_string.missing_chars().collect();

    assert_eq!(missing_chars, vec!['c', 'd', 'c']);
}

#[test]
fn is_empty_when_no_characters_retained() {
    let atlas_character_map = character_map("xy");

    let filtered_string = FilteredString::new("abc", &atlas_character_map, None);

    assert!(filtered_string.is_empty());
}

#[test]
fn is_not_empty_when_characters_retained() {
    let atlas_character_map = character_map("a");

    let filtered_string = FilteredString::new("abc", &atlas_character_map, None);

    assert!(!filtered_string.is_empty());
}

#[test]
fn is_not_empty_when_missing_characters_are_replaced() {
    let atlas_character_map = character_map("?");

    let filtered_string = FilteredString::new("abc", &atlas_character_map, Some('?'));

    assert!(!filtered_string.is_empty());
}

#[test]
fn display_shows_filtered_text() {
    let atlas_character_map = character_map("ab");

    let filtered_string = FilteredString::new("abcd", &atlas_character_map, None);

    assert_eq!(filtered_string.to_string(), "ab");
}

mod image_font {
    use super::*;

    fn font(fallback_character: Option<char>) -> ImageFont {
        ImageFont {
            atlas_character_map: character_map("AB?!"),
            fallback_character,
            ..Default::default()
        }
    }

    fn text(text: &str, fallback_character: Option<char>) -> ImageFontText {
        ImageFontText {
            text: String::from(text),
            fallback_character,
            ..Default::default()
        }
    }

    fn filtered_lines(font: &ImageFont, text: &ImageFontText) -> Vec<String> {
        font.filter_lines(text)
            .map(|line| line.to_string())
            .collect()
    }

    #[test]
    fn filter_lines_splits_lines_and_leaves_out_missing_characters() {
        let font = font(None);

        let lines = filtered_lines(&font, &text("ABC\r\nCBA\nC", None));

        assert_eq!(lines, ["AB", "BA", ""]);
    }

    #[test]
    fn filter_lines_uses_the_font_fallback_character() {
        let font = font(Some('?'));

        let lines = filtered_lines(&font, &text("ACB\nC", None));

        assert_eq!(lines, ["A?B", "?"]);
    }

    #[test]
    fn text_fallback_character_overrides_the_font_fallback_character() {
        let font = font(Some('?'));

        assert_eq!(font.fallback_character_for(&text("", Some('!'))), Some('!'));
        assert_eq!(filtered_lines(&font, &text("AC", Some('!'))), ["A!"]);
    }

    #[test]
    fn text_fallback_character_without_a_glyph_falls_back_to_the_font_fallback_character() {
        let font = font(Some('?'));

        assert_eq!(font.fallback_character_for(&text("", Some('Z'))), Some('?'));
        assert_eq!(filtered_lines(&font, &text("AC", Some('Z'))), ["A?"]);
    }

    #[test]
    fn fallback_characters_without_a_glyph_are_ignored() {
        let font = font(Some('Z'));

        assert_eq!(font.fallback_character_for(&text("", None)), None);
        assert_eq!(font.fallback_character_for(&text("", Some('Y'))), None);
        assert_eq!(filtered_lines(&font, &text("AC", Some('Y'))), ["A"]);
    }
}
