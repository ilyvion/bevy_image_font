//! Shaping: choosing the glyph each character of a line is drawn with from
//! the characters around it. A font's ligatures draw runs of characters as
//! one glyph, and joining letters, such as Arabic letters, are drawn with the
//! form for whether they join the letters next to them.

mod arabic;

use icu_properties::props::JoiningType;
use icu_properties::{CodePointMapData, CodePointMapDataBorrowed};

use crate::{ImageFont, ImageFontForms};

/// What shaping draws a character of a line as, when it isn't drawn as
/// itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Shaped {
    /// The character is drawn with this glyph: one of its forms, or the
    /// glyph of a ligature that starts with it.
    Glyph(char),
    /// The character is part of a ligature drawn with the glyph of the
    /// ligature's first character, and isn't drawn itself.
    Hidden,
}

/// The form of a joining letter, by whether it joins the letters before and
/// after it in text order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Form {
    /// Joins neither neighbor.
    Isolated,
    /// Joins only the letter after it.
    Initial,
    /// Joins the letters before and after it.
    Medial,
    /// Joins only the letter before it.
    Final,
}

impl Form {
    /// The form of a letter that joins the letter before it if
    /// `joins_before`, and the letter after it if `joins_after`.
    fn new(joins_before: bool, joins_after: bool) -> Self {
        match (joins_before, joins_after) {
            (false, false) => Self::Isolated,
            (false, true) => Self::Initial,
            (true, true) => Self::Medial,
            (true, false) => Self::Final,
        }
    }

    /// The glyph `forms` give this form.
    fn of(self, forms: &ImageFontForms) -> Option<char> {
        match self {
            Self::Isolated => forms.isolated,
            Self::Initial => forms.initial,
            Self::Medial => forms.medial,
            Self::Final => forms.final_form,
        }
    }

    /// This form of `letter` in Unicode's Arabic Presentation Forms blocks,
    /// if it has one there.
    fn arabic_presentation_form(self, letter: char) -> Option<char> {
        let index = arabic::FORMS
            .binary_search_by_key(&letter, |&(letter, _)| letter)
            .ok()?;
        let forms = arabic::FORMS[index].1;
        match self {
            Self::Isolated => forms[0],
            Self::Initial => forms[1],
            Self::Medial => forms[2],
            Self::Final => forms[3],
        }
    }
}

/// The Arabic letter lam, which forms a ligature with an alef after it.
const LAM: char = '\u{0644}';

/// Shapes `line`: decides which of its characters are drawn as something
/// other than themselves with `image_font`.
///
/// First, the font's [`ImageFont::ligatures`] replace runs of characters,
/// longest run first. Then a lam followed by an alef is drawn as their
/// lam-alef ligature, isolated or final, if the font has it and has no
/// [`ImageFont::forms`] for either letter. Then every other character is
/// drawn with its form, from the font's `forms` or else from the Arabic
/// Presentation Forms blocks, if the font has that glyph. Which letters join
/// is decided by Unicode's joining types, skipping transparent characters
/// such as Arabic vowel marks.
///
/// # Returns
/// The characters that aren't drawn as themselves, by their byte offset in
/// `line`, sorted by offset.
pub(crate) fn shape_line(image_font: &ImageFont, line: &str) -> Vec<(usize, Shaped)> {
    let joining_types = CodePointMapData::<JoiningType>::new();
    let is_plain = |character: char| {
        matches!(
            joining_types.get(character),
            JoiningType::NonJoining | JoiningType::Transparent
        ) && !image_font.forms.contains_key(&character)
    };
    if image_font.ligatures.is_empty() && line.chars().all(is_plain) {
        return Vec::new();
    }

    let characters: Vec<(usize, char)> = line.char_indices().collect();
    let mut shaped = vec![None; characters.len()];
    apply_ligatures(image_font, &characters, &mut shaped);
    let joins = joins(&characters, joining_types);
    apply_lam_alef(image_font, &characters, &joins, &mut shaped);
    apply_forms(image_font, &characters, &joins, &mut shaped);

    characters
        .iter()
        .zip(shaped)
        .filter_map(|(&(offset, _), shaped)| Some((offset, shaped?)))
        .collect()
}

/// Shapes the runs of `characters` that are keys of the font's
/// [`ImageFont::ligatures`] whose glyph the font has, taking the longest run
/// that starts at each character.
fn apply_ligatures(
    image_font: &ImageFont,
    characters: &[(usize, char)],
    shaped: &mut [Option<Shaped>],
) {
    let Some(longest) = image_font
        .ligatures
        .keys()
        .map(|run| run.chars().count())
        .max()
    else {
        return;
    };
    let mut run = String::new();
    let mut index = 0;
    while index < characters.len() {
        let mut matched = 1;
        for length in (1..=longest.min(characters.len() - index)).rev() {
            run.clear();
            run.extend(
                characters[index..index + length]
                    .iter()
                    .map(|&(_, character)| character),
            );
            if let Some(&glyph) = image_font.ligatures.get(run.as_str())
                && image_font.atlas_character_map.contains_key(&glyph)
            {
                shaped[index] = Some(Shaped::Glyph(glyph));
                shaped[index + 1..index + length].fill(Some(Shaped::Hidden));
                matched = length;
                break;
            }
        }
        index += matched;
    }
}

/// Whether each of `characters` joins the character before it and the
/// character after it, by Unicode's joining types. Transparent characters
/// join neither and are skipped when finding a character's neighbors.
fn joins(
    characters: &[(usize, char)],
    joining_types: CodePointMapDataBorrowed<'static, JoiningType>,
) -> Vec<(bool, bool)> {
    let types: Vec<_> = characters
        .iter()
        .map(|&(_, character)| joining_types.get(character))
        .collect();
    let joins_before = |joining_type| {
        matches!(
            joining_type,
            JoiningType::RightJoining | JoiningType::DualJoining | JoiningType::JoinCausing
        )
    };
    let joins_after = |joining_type| {
        matches!(
            joining_type,
            JoiningType::LeftJoining | JoiningType::DualJoining | JoiningType::JoinCausing
        )
    };

    let mut joins = vec![(false, false); types.len()];
    let mut previous = None;
    for (index, &joining_type) in types.iter().enumerate() {
        if joining_type == JoiningType::Transparent {
            continue;
        }
        joins[index].0 = joins_before(joining_type) && previous.is_some_and(joins_after);
        previous = Some(joining_type);
    }
    let mut next = None;
    for (index, &joining_type) in types.iter().enumerate().rev() {
        if joining_type == JoiningType::Transparent {
            continue;
        }
        joins[index].1 = joins_after(joining_type) && next.is_some_and(joins_before);
        next = Some(joining_type);
    }
    joins
}

/// Shapes each lam directly followed by an alef, both not shaped yet, as
/// their lam-alef ligature: final if the lam joins the letter before it, and
/// isolated otherwise. Only if the font has the ligature's glyph and has no
/// [`ImageFont::forms`] for either letter.
fn apply_lam_alef(
    image_font: &ImageFont,
    characters: &[(usize, char)],
    joins: &[(bool, bool)],
    shaped: &mut [Option<Shaped>],
) {
    for index in 1..characters.len() {
        let lam = index - 1;
        let (_, alef) = characters[index];
        if characters[lam].1 != LAM
            || shaped[lam].is_some()
            || shaped[index].is_some()
            || image_font.forms.contains_key(&LAM)
            || image_font.forms.contains_key(&alef)
        {
            continue;
        }
        let Some(&(_, isolated, final_form)) = arabic::LAM_ALEF
            .iter()
            .find(|&&(ligature_alef, ..)| ligature_alef == alef)
        else {
            continue;
        };
        let glyph = if joins[lam].0 { final_form } else { isolated };
        if image_font.atlas_character_map.contains_key(&glyph) {
            shaped[lam] = Some(Shaped::Glyph(glyph));
            shaped[index] = Some(Shaped::Hidden);
        }
    }
}

/// Shapes each of `characters` not shaped yet with its form, from the font's
/// [`ImageFont::forms`] if it has that glyph, and otherwise from the Arabic
/// Presentation Forms blocks if the font has that glyph.
fn apply_forms(
    image_font: &ImageFont,
    characters: &[(usize, char)],
    joins: &[(bool, bool)],
    shaped: &mut [Option<Shaped>],
) {
    let has_glyph = |glyph: &char| image_font.atlas_character_map.contains_key(glyph);
    for ((&(_, character), &(joins_before, joins_after)), shaped) in
        characters.iter().zip(joins).zip(shaped)
    {
        if shaped.is_some() {
            continue;
        }
        let form = Form::new(joins_before, joins_after);
        let glyph = image_font
            .forms
            .get(&character)
            .and_then(|forms| form.of(forms))
            .filter(has_glyph)
            .or_else(|| form.arabic_presentation_form(character).filter(has_glyph));
        if let Some(glyph) = glyph
            && glyph != character
        {
            *shaped = Some(Shaped::Glyph(glyph));
        }
    }
}
