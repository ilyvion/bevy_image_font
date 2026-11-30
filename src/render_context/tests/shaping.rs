//! Tests for shaping: drawing joining letters with their forms, and runs of
//! characters with ligatures.

use bevy_image::ImageSampler;
use bevy_math::{URect, UVec2};
use bevy_platform::collections::HashMap;

use super::*;
use crate::{ImageFontForms, LongWordWrap};

/// The Arabic letter beh, which joins both neighbors.
const BEH: char = '\u{0628}';
/// Beh's isolated, initial, medial and final forms.
const BEH_FORMS: [char; 4] = ['\u{FE8F}', '\u{FE91}', '\u{FE92}', '\u{FE90}'];
/// The Arabic letter dal, which only joins the letter before it.
const DAL: char = '\u{062F}';
/// Dal's final form.
const DAL_FINAL: char = '\u{FEAA}';
/// The Arabic letter lam.
const LAM: char = '\u{0644}';
/// Lam's initial form.
const LAM_INITIAL: char = '\u{FEDF}';
/// The Arabic letter alef, which only joins the letter before it.
const ALEF: char = '\u{0627}';
/// Alef's final form.
const ALEF_FINAL: char = '\u{FE8E}';
/// The isolated and final lam-alef ligature.
const LAM_ALEF: [char; 2] = ['\u{FEFB}', '\u{FEFC}'];
/// The Arabic vowel mark fatha, which is transparent to joining.
const FATHA: char = '\u{064E}';

/// Every character the Arabic tests use: the letters, their forms and the
/// lam-alef ligatures.
fn arabic() -> String {
    let mut characters = String::from(" ");
    characters.extend([
        BEH,
        DAL,
        DAL_FINAL,
        LAM,
        LAM_INITIAL,
        ALEF,
        ALEF_FINAL,
        FATHA,
    ]);
    characters.extend(BEH_FORMS);
    characters.extend(LAM_ALEF);
    characters
}

/// A font with a 10 pixel wide glyph for each of `characters`, except those
/// in `widths`, whose glyphs have that width.
fn font_with_widths(
    characters: &str,
    widths: &[(char, u32)],
    layouts: &mut Assets<TextureAtlasLayout>,
) -> ImageFont {
    let mut x = 0;
    let rects: Vec<_> = characters
        .chars()
        .map(|character| {
            let width = widths
                .iter()
                .find(|&&(other, _)| other == character)
                .map_or(10, |&(_, width)| width);
            let rect = URect::new(x, 0, x + width, 10);
            x += width;
            (character, rect)
        })
        .collect();
    let (atlas_character_map, layout) = ImageFont::mapped_atlas_layout_from_char_map(
        0,
        UVec2::new(x.max(1), 10),
        rects.into_iter(),
    );
    ImageFont::new(
        Vec::new(),
        atlas_character_map,
        vec![layouts.add(layout)],
        ImageSampler::default(),
    )
}

/// A font with a 10 pixel wide glyph for each of `characters`.
fn font(characters: &str, layouts: &mut Assets<TextureAtlasLayout>) -> ImageFont {
    font_with_widths(characters, &[], layouts)
}

/// The characters drawn on each line of `image_font_text` with
/// `image_font`, in text order.
fn drawn_with(
    image_font: &ImageFont,
    layouts: &Assets<TextureAtlasLayout>,
    image_font_text: &ImageFontText,
) -> Vec<Vec<char>> {
    let render_context = RenderContext::new(
        image_font,
        image_font_text,
        RenderConfig::default(),
        layouts,
    )
    .unwrap();
    render_context
        .line_glyphs()
        .iter()
        .map(|line| {
            let mut glyphs = line.clone();
            glyphs.sort_by_key(|glyph| glyph.column);
            glyphs.iter().map(|glyph| glyph.character).collect()
        })
        .collect()
}

/// The characters drawn for `text` with `image_font`, on one line, in text
/// order.
#[track_caller]
fn drawn(image_font: &ImageFont, layouts: &Assets<TextureAtlasLayout>, text: &str) -> Vec<char> {
    let mut lines = drawn_with(image_font, layouts, &ImageFontText::default().text(text));
    assert_eq!(lines.len(), 1);
    lines.remove(0)
}

/// `characters` as a string.
fn string(characters: &[char]) -> String {
    characters.iter().collect()
}

#[test]
fn joining_letters_are_drawn_with_their_arabic_presentation_forms() {
    let mut layouts = Assets::default();
    let image_font = font(&arabic(), &mut layouts);
    let [isolated, initial, medial, final_form] = BEH_FORMS;

    assert_eq!(drawn(&image_font, &layouts, &string(&[BEH])), [isolated]);
    assert_eq!(
        drawn(&image_font, &layouts, &string(&[BEH, BEH])),
        [initial, final_form]
    );
    assert_eq!(
        drawn(&image_font, &layouts, &string(&[BEH, BEH, BEH])),
        [initial, medial, final_form]
    );
}

#[test]
fn a_letter_that_only_joins_the_letter_before_it_ends_the_join() {
    let mut layouts = Assets::default();
    let image_font = font(&arabic(), &mut layouts);
    let [isolated, initial, ..] = BEH_FORMS;

    assert_eq!(
        drawn(&image_font, &layouts, &string(&[BEH, DAL, BEH])),
        [initial, DAL_FINAL, isolated]
    );
}

#[test]
fn letters_separated_by_a_space_do_not_join() {
    let mut layouts = Assets::default();
    let image_font = font(&arabic(), &mut layouts);
    let [isolated, ..] = BEH_FORMS;

    assert_eq!(
        drawn(&image_font, &layouts, &string(&[BEH, ' ', BEH])),
        [isolated, ' ', isolated]
    );
}

#[test]
fn vowel_marks_between_letters_do_not_break_the_join() {
    let mut layouts = Assets::default();
    let image_font = font(&arabic(), &mut layouts);
    let [_, initial, _, final_form] = BEH_FORMS;

    assert_eq!(
        drawn(&image_font, &layouts, &string(&[BEH, FATHA, BEH])),
        [initial, FATHA, final_form]
    );
}

#[test]
fn a_form_the_font_has_no_glyph_for_is_drawn_as_the_letter() {
    let mut layouts = Assets::default();
    let [_, initial, medial, final_form] = BEH_FORMS;
    let image_font = font(&arabic().replace(medial, ""), &mut layouts);

    assert_eq!(
        drawn(&image_font, &layouts, &string(&[BEH, BEH, BEH])),
        [initial, BEH, final_form]
    );
}

#[test]
fn a_letter_the_font_only_has_forms_of_is_drawn_and_not_missing() {
    let mut layouts = Assets::default();
    let [_, initial, _, final_form] = BEH_FORMS;
    let image_font = font(&arabic().replace(BEH, ""), &mut layouts);
    let text = string(&[BEH, BEH]);

    assert_eq!(drawn(&image_font, &layouts, &text), [initial, final_form]);
    let image_font_text = ImageFontText::default().text(text);
    let missing: Vec<_> = image_font
        .filter_lines(&image_font_text)
        .flat_map(|line| line.missing_chars().collect::<Vec<_>>())
        .collect();
    assert_eq!(missing, Vec::<char>::new());
}

#[test]
fn lam_followed_by_alef_is_drawn_as_one_ligature() {
    let mut layouts = Assets::default();
    let image_font = font(&arabic(), &mut layouts);
    let [isolated, final_form] = LAM_ALEF;
    let [_, beh_initial, ..] = BEH_FORMS;

    assert_eq!(
        drawn(&image_font, &layouts, &string(&[LAM, ALEF])),
        [isolated]
    );
    assert_eq!(
        drawn(&image_font, &layouts, &string(&[BEH, LAM, ALEF])),
        [beh_initial, final_form]
    );
}

#[test]
fn lam_and_alef_are_drawn_with_their_forms_without_a_ligature_glyph() {
    let mut layouts = Assets::default();
    let image_font = font(&arabic().replace(LAM_ALEF[0], ""), &mut layouts);

    assert_eq!(
        drawn(&image_font, &layouts, &string(&[LAM, ALEF])),
        [LAM_INITIAL, ALEF_FINAL]
    );
}

#[test]
fn font_ligatures_draw_the_longest_run_as_one_glyph() {
    let mut layouts = Assets::default();
    let mut image_font = font(" fi\u{FB01}\u{FB03}", &mut layouts);
    image_font.ligatures = HashMap::from([
        (String::from("fi"), '\u{FB01}'),
        (String::from("ffi"), '\u{FB03}'),
    ]);

    assert_eq!(
        drawn(&image_font, &layouts, "ffi fi f"),
        ['\u{FB03}', ' ', '\u{FB01}', ' ', 'f']
    );
}

#[test]
fn characters_of_a_font_ligature_are_not_missing() {
    let mut layouts = Assets::default();
    let mut image_font = font("f\u{FB01}", &mut layouts);
    image_font.ligatures = HashMap::from([(String::from("fi"), '\u{FB01}')]);
    let image_font_text = ImageFontText::default().text("fi");

    let missing: Vec<_> = image_font
        .filter_lines(&image_font_text)
        .flat_map(|line| line.missing_chars().collect::<Vec<_>>())
        .collect();
    assert_eq!(missing, Vec::<char>::new());
}

#[test]
fn a_font_ligature_without_its_glyph_is_ignored() {
    let mut layouts = Assets::default();
    let mut image_font = font("fi", &mut layouts);
    image_font.ligatures = HashMap::from([(String::from("fi"), '\u{FB01}')]);

    assert_eq!(drawn(&image_font, &layouts, "fi"), ['f', 'i']);
}

#[test]
fn font_forms_take_precedence_over_arabic_presentation_forms() {
    let mut layouts = Assets::default();
    let mut image_font = font(&format!("{}\u{E001}", arabic()), &mut layouts);
    image_font.forms =
        HashMap::from([(BEH, ImageFontForms::new(None, Some('\u{E001}'), None, None))]);
    let [.., final_form] = BEH_FORMS;

    // The font has no final form of its own, so the presentation form is
    // drawn.
    assert_eq!(
        drawn(&image_font, &layouts, &string(&[BEH, BEH])),
        ['\u{E001}', final_form]
    );
}

#[test]
fn font_forms_join_letters_of_other_joining_scripts() {
    // The Syriac letter beth joins both neighbors.
    let beth = '\u{0712}';
    let mut layouts = Assets::default();
    let mut image_font = font(
        &format!(" {beth}\u{E000}\u{E001}\u{E002}\u{E003}"),
        &mut layouts,
    );
    image_font.forms = HashMap::from([(
        beth,
        ImageFontForms::new(
            Some('\u{E000}'),
            Some('\u{E001}'),
            Some('\u{E002}'),
            Some('\u{E003}'),
        ),
    )]);

    assert_eq!(
        drawn(
            &image_font,
            &layouts,
            &string(&[beth, beth, beth, ' ', beth])
        ),
        ['\u{E001}', '\u{E002}', '\u{E003}', ' ', '\u{E000}']
    );
}

#[test]
fn font_forms_for_lam_replace_the_lam_alef_ligature() {
    let mut layouts = Assets::default();
    let mut image_font = font(&format!("{}\u{E001}", arabic()), &mut layouts);
    image_font.forms =
        HashMap::from([(LAM, ImageFontForms::new(None, Some('\u{E001}'), None, None))]);

    assert_eq!(
        drawn(&image_font, &layouts, &string(&[LAM, ALEF])),
        ['\u{E001}', ALEF_FINAL]
    );
}

#[test]
fn font_ligatures_take_precedence_over_forms() {
    let mut layouts = Assets::default();
    let mut image_font = font(&format!("{}\u{E000}", arabic()), &mut layouts);
    image_font.ligatures = HashMap::from([(string(&[LAM, ALEF]), '\u{E000}')]);
    let [_, beh_initial, ..] = BEH_FORMS;

    assert_eq!(
        drawn(&image_font, &layouts, &string(&[BEH, LAM, ALEF])),
        [beh_initial, '\u{E000}']
    );
}

#[test]
fn a_ligature_in_a_right_to_left_run_is_not_mirrored() {
    let mut layouts = Assets::default();
    let mut image_font = font("א<>-\u{2190}", &mut layouts);
    image_font.ligatures = HashMap::from([(String::from("<-"), '\u{2190}')]);

    // Without the ligature, the "<" is drawn mirrored.
    assert_eq!(drawn(&image_font, &layouts, "א<"), ['א', '>']);
    assert_eq!(drawn(&image_font, &layouts, "א<-"), ['א', '\u{2190}']);
}

#[test]
fn a_word_wrapped_across_lines_keeps_its_forms() {
    let mut layouts = Assets::default();
    let image_font = font(&arabic(), &mut layouts);
    let [_, initial, medial, final_form] = BEH_FORMS;
    let image_font_text = ImageFontText::default()
        .text(string(&[BEH, BEH, BEH]))
        // Fits two 10 pixel wide glyphs.
        .max_width(Some(25.0))
        .long_word_wrap(LongWordWrap::Break);

    assert_eq!(
        drawn_with(&image_font, &layouts, &image_font_text),
        [vec![initial, medial], vec![final_form]]
    );
}

#[test]
fn text_is_measured_with_the_forms_it_is_drawn_with() {
    let mut layouts = Assets::default();
    let [_, initial, ..] = BEH_FORMS;
    let image_font = font_with_widths(&arabic(), &[(initial, 4)], &mut layouts);
    let image_font_text = ImageFontText::default().text(string(&[BEH, BEH]));

    let render_context = RenderContext::new(
        &image_font,
        &image_font_text,
        RenderConfig::default(),
        &layouts,
    )
    .unwrap();
    assert_eq!(render_context.text_width(), 14.0);
}

#[test]
#[cfg(feature = "bmf")]
fn the_arabic_example_font_draws_joined_letters() {
    use crate::tests::utils::{ExampleFont, initialize_app_with_loaded_example_font};

    let (app, handle) = initialize_app_with_loaded_example_font(ExampleFont::BmFontArabic);
    let image_font = app
        .world()
        .resource::<Assets<ImageFont>>()
        .get(&handle)
        .unwrap();
    let layouts = app.world().resource::<Assets<TextureAtlasLayout>>();

    // Seen joins the lam-alef after it, and the alef ends the join, so meem
    // is isolated.
    assert_eq!(
        drawn(image_font, layouts, "سلام"),
        ['\u{FEB3}', LAM_ALEF[1], '\u{FEE1}']
    );
}
