//! Code for parsing an [`ImageFont`] off of an on-disk representation.

#![expect(clippy::absolute_paths, reason = "false positives")]

use std::io::Error as IoError;
use std::mem;

use bevy_asset::{AssetLoader, LoadContext, LoadDirectError, ParseAssetPathError, io::Reader};
use bevy_image::{Image, ImageSampler, ImageSamplerDescriptor, TextureAtlasLayout};
use bevy_math::{URect, UVec2, Vec2};
use bevy_platform::collections::HashMap;
use bevy_reflect::TypePath;
use camino::{Utf8Path, Utf8PathBuf};
use ron::de::SpannedError;
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::{ImageFont, ImageFontCharacter, ImageFontForms};

#[cfg(feature = "bmf")]
mod bmf;
#[cfg(feature = "bmf")]
pub use bmf::*;

mod grid;
use grid::LayoutGrid;
pub use grid::{GridPadding, GridSpacing};

/// Human-readable way to specify where the characters in an image font are.
#[derive(Debug, Serialize, Deserialize)]
#[non_exhaustive]
pub enum ImageFontLayout {
    /// Interprets the string as a "grid" and slices up the input image
    /// accordingly. Leading and trailing newlines are stripped, but spaces
    /// are not, since a space is a valid character in the font.
    ///
    /// ```rust
    /// # use bevy_image_font::loader::*;
    /// // note that we have a raw string *inside* a raw string here...
    /// let s = r###"
    ///
    /// // this bit is the actual RON syntax
    /// Automatic(r##"
    ///  !"#$%&'()*+,-./0123
    /// 456789:;<=>?@ABCDEFG
    /// HIJKLMNOPQRSTUVWXYZ[
    /// \]^_`abcdefghijklmno
    /// pqrstuvwxyz{|}~
    /// "##)
    ///
    /// "###;
    /// let layout = ron::from_str::<ImageFontLayout>(s).unwrap();
    /// ```
    ///
    /// The descriptor's `padding` and `spacing` leave a margin around the grid
    /// and gaps between its cells. The image size, less the padding and the
    /// spacing, must then divide evenly into the cells.
    Automatic(String),

    /// Manually specifies the top-left position of each character, where each
    /// character has the same size. When writing this in RON, the syntax
    /// will look like
    ///
    /// ```rust
    /// # use bevy_image_font::loader::*;
    /// let s = r#"
    /// ManualMonospace(
    ///   size: (4, 8),
    ///   coords: {
    ///      'a': (0, 0),
    ///      'b': (10, 0)
    ///   }
    /// )
    /// "#;
    /// ron::from_str::<ImageFontLayout>(s).unwrap();
    /// ```
    ///
    /// When the descriptor sets `padding` or `spacing`, even to 0, `coords`
    /// are no longer pixel positions but the column and row of each
    /// character's cell in a grid of `size` cells, counted from 0. The cell in
    /// column `c` and row `r` then has its top-left corner at
    /// `(padding.left + c * (size.x + spacing.x), padding.top + r * (size.y +
    /// spacing.y))`. The right and bottom padding have no effect on these
    /// layouts.
    ///
    /// ```rust
    /// # use bevy_image_font::loader::*;
    /// let s = r#"
    /// (
    ///     image: "font.png",
    ///     layout: ManualMonospace(
    ///         size: (4, 8),
    ///         coords: {
    ///             'a': (0, 0), // cell at (1, 1) in the image
    ///             'b': (1, 0), // cell at (7, 1) in the image
    ///         },
    ///     ),
    ///     padding: 1,
    ///     spacing: 2,
    /// )
    /// "#;
    /// let options = ron::Options::default()
    ///     .with_default_extension(ron::extensions::Extensions::IMPLICIT_SOME);
    /// options.from_str::<ImageFontDescriptor>(s).unwrap();
    /// ```
    ManualMonospace {
        /// The size of each character, specified as a uniform width and height
        /// in pixels. All characters are assumed to have the same dimensions.
        size: UVec2,

        /// A mapping from characters to their top-left positions within the
        /// font image. Each position is given in pixel coordinates relative
        /// to the top-left corner of the image, or, when the descriptor sets
        /// `padding` or `spacing`, as the column and row of the character's
        /// cell.
        coords: HashMap<char, UVec2>,
    },

    /// Fully specifies the bounds of each character. The most general case.
    /// The descriptor can't set `padding` or `spacing` with this layout.
    ///
    /// ```rust
    /// # use bevy_image_font::loader::*;
    /// let s = r#"
    /// Manual({
    /// 'a': URect(min: (0, 0), max: (10, 20)),
    /// 'b': URect(min: (20, 20), max: (25, 25))
    /// })
    /// "#;
    /// ron::from_str::<ImageFontLayout>(s).unwrap();
    /// ```
    Manual(HashMap<char, URect>),
}

/// Errors that can show up during validation.
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum ImageFontLayoutValidationError {
    /// The image width does not evenly divide the character count per line.
    ///
    /// This error occurs when the width of the provided image is not a multiple
    /// of the number of characters per line specified in the layout.
    #[error(
        "Image width {width} is not an exact multiple of per-line character count \
    {per_line_character_count}."
    )]
    InvalidImageWidth {
        /// The width of the image being validated.
        width: u32,
        /// The number of characters per line in the layout.
        per_line_character_count: u32,
    },

    /// The image height does not evenly divide the number of lines.
    ///
    /// This error occurs when the height of the provided image is not a
    /// multiple of the number of lines in the layout.
    #[error("Image height {height} is not an exact multiple of line count {line_count}.")]
    InvalidImageHeight {
        /// The height of the image being validated.
        height: u32,
        /// The number of lines in the layout.
        line_count: u32,
    },

    /// The image width left for cells after the padding and spacing does not
    /// divide evenly into the characters per line.
    #[error(
        "The {cell_area_width} pixels of image width {width} left for cells after padding and \
        spacing are not an exact multiple of per-line character count \
        {per_line_character_count}."
    )]
    InvalidGridWidth {
        /// The width of the image being validated.
        width: u32,
        /// The width left for cells after the padding and spacing.
        cell_area_width: u32,
        /// The number of characters per line in the layout.
        per_line_character_count: u32,
    },

    /// The image height left for cells after the padding and spacing does not
    /// divide evenly into the lines.
    #[error(
        "The {cell_area_height} pixels of image height {height} left for cells after padding \
        and spacing are not an exact multiple of line count {line_count}."
    )]
    InvalidGridHeight {
        /// The height of the image being validated.
        height: u32,
        /// The height left for cells after the padding and spacing.
        cell_area_height: u32,
        /// The number of lines in the layout.
        line_count: u32,
    },

    /// The padding and spacing of an `Automatic` layout's grid take up more
    /// than the whole font image.
    #[error(
        "The grid's padding and spacing don't fit in the {}x{} font image.",
        image_size.x, image_size.y
    )]
    GridLargerThanImage {
        /// The size of the font image.
        image_size: UVec2,
    },

    /// A repeated character was found in an `Automatic` layout string.
    ///
    /// This error occurs when the same character appears multiple times in the
    /// layout string, leading to conflicting placement definitions.
    #[error(
        "The character '{character}' appears more than once. The second appearance is in the \
        layout string at row {row}, column {column}."
    )]
    AutomaticRepeatedCharacter {
        /// The row in the layout string where the repeated character is
        /// located.
        row: usize,
        /// The column in the layout string where the repeated character is
        /// located.
        column: usize,
        /// The character that was repeated in the layout string.
        character: char,
    },

    /// A character's rectangle has a `min` corner that is right of or below
    /// its `max` corner.
    #[error(
        "The rectangle {rect:?} of character '{character}' has its min corner past its max corner."
    )]
    InvertedCharacterRect {
        /// The character whose rectangle is inverted.
        character: char,
        /// The inverted rectangle.
        rect: URect,
    },

    /// A character's rectangle extends past the edges of the font image.
    #[error(
        "The rectangle {rect:?} of character '{character}' does not fit inside the {}x{} font \
        image.", image_size.x, image_size.y
    )]
    CharacterRectOutOfBounds {
        /// The character whose rectangle is out of bounds.
        character: char,
        /// The out-of-bounds rectangle.
        rect: URect,
        /// The size of the font image.
        image_size: UVec2,
    },
}

impl ImageFontLayout {
    /// Given the image size, returns a map from each codepoint to its location.
    ///
    /// `grid` is the descriptor's padding and spacing, or `None` if it sets
    /// neither. Every rectangle is checked to have its `min` corner at or
    /// above-left of its `max` corner and to fit inside the image.
    fn into_character_rect_map(
        self,
        size: UVec2,
        grid: Option<LayoutGrid>,
    ) -> Result<HashMap<char, URect>, ImageFontLayoutValidationError> {
        let rect_map = self.into_unchecked_character_rect_map(size, grid)?;
        for (&character, &rect) in &rect_map {
            if rect.min.cmpgt(rect.max).any() {
                return Err(ImageFontLayoutValidationError::InvertedCharacterRect {
                    character,
                    rect,
                });
            }
            if rect.max.cmpgt(size).any() {
                return Err(ImageFontLayoutValidationError::CharacterRectOutOfBounds {
                    character,
                    rect,
                    image_size: size,
                });
            }
        }
        Ok(rect_map)
    }

    /// Given the image size, returns a map from each codepoint to its location,
    /// without checking the locations against the image.
    #[expect(
        clippy::cast_possible_truncation,
        reason = "while usize can hold more data than u32, we're working on a number here that \
        should be substantially smaller than even u32's capacity"
    )]
    fn into_unchecked_character_rect_map(
        self,
        size: UVec2,
        grid: Option<LayoutGrid>,
    ) -> Result<HashMap<char, URect>, ImageFontLayoutValidationError> {
        match self {
            ImageFontLayout::Automatic(str) => {
                // trim() removes whitespace, which is not what we want!
                let str = str
                    .trim_start_matches(['\r', '\n'])
                    .trim_end_matches(['\r', '\n']);
                #[expect(
                    clippy::expect_used,
                    reason = "this intentionally panics on an empty string. Should never happen as \
                    the ImageFontLayout should always have been validated before this method gets \
                    called"
                )]
                let max_chars_per_line = str
                    .lines()
                    // important: *not* l.len()
                    .map(|line| line.chars().count())
                    .max()
                    .expect("can't create character map from an empty string")
                    as u32;
                let line_count = str.lines().count() as u32;

                let cell_size =
                    automatic_cell_size(size, grid, UVec2::new(max_chars_per_line, line_count))?;
                let grid = grid.unwrap_or_default();

                let mut rect_map =
                    HashMap::with_capacity((max_chars_per_line * line_count) as usize);

                for (row, line) in str.lines().enumerate() {
                    for (column, character) in line.chars().enumerate() {
                        let top_left =
                            grid.cell_top_left(cell_size, UVec2::new(column as u32, row as u32));
                        let rect = URect::from_corners(top_left, top_left + cell_size);
                        if rect_map.insert(character, rect).is_some() {
                            return Err(
                                ImageFontLayoutValidationError::AutomaticRepeatedCharacter {
                                    row,
                                    column,
                                    character,
                                },
                            );
                        }
                    }
                }

                Ok(rect_map)
            }
            ImageFontLayout::ManualMonospace { size, coords } => Ok(coords
                .into_iter()
                .map(|(character, coord)| {
                    let top_left = match grid {
                        Some(grid) => grid.cell_top_left(size, coord),
                        None => coord,
                    };
                    (
                        character,
                        URect::from_corners(top_left, top_left.saturating_add(size)),
                    )
                })
                .collect()),
            ImageFontLayout::Manual(urect_map) => Ok(urect_map),
        }
    }
}

/// The size of each cell of an `Automatic` layout of `cell_counts` columns and
/// rows in an image of `image_size`, with the padding and spacing of `grid`.
///
/// # Errors
/// Fails if the padding and spacing don't fit in the image, or the rest of the
/// image doesn't divide evenly into the cells.
fn automatic_cell_size(
    image_size: UVec2,
    grid: Option<LayoutGrid>,
    cell_counts: UVec2,
) -> Result<UVec2, ImageFontLayoutValidationError> {
    let Some(grid) = grid else {
        if !image_size.x.is_multiple_of(cell_counts.x) {
            return Err(ImageFontLayoutValidationError::InvalidImageWidth {
                width: image_size.x,
                per_line_character_count: cell_counts.x,
            });
        }
        if !image_size.y.is_multiple_of(cell_counts.y) {
            return Err(ImageFontLayoutValidationError::InvalidImageHeight {
                height: image_size.y,
                line_count: cell_counts.y,
            });
        }
        return Ok(image_size / cell_counts);
    };

    let cell_area = grid
        .cell_area(image_size, cell_counts)
        .ok_or(ImageFontLayoutValidationError::GridLargerThanImage { image_size })?;
    if !cell_area.x.is_multiple_of(cell_counts.x) {
        return Err(ImageFontLayoutValidationError::InvalidGridWidth {
            width: image_size.x,
            cell_area_width: cell_area.x,
            per_line_character_count: cell_counts.x,
        });
    }
    if !cell_area.y.is_multiple_of(cell_counts.y) {
        return Err(ImageFontLayoutValidationError::InvalidGridHeight {
            height: image_size.y,
            cell_area_height: cell_area.y,
            line_count: cell_counts.y,
        });
    }
    Ok(cell_area / cell_counts)
}

/// On-disk representation of an [`ImageFont`], optimized to make it easy for
/// humans to write these. See the docs for [`ImageFontLayout`]'s variants for
/// information on how to write the syntax, or [the example font's RON asset].
///
/// Only `image` and `layout` are required. The other fields set the font's
/// line height and baseline, how characters are placed and spaced, and the
/// character drawn in place of characters the font has no glyph for:
///
/// ```rust
/// # use bevy_image_font::loader::*;
/// let s = r#"
/// (
///     image: "font.png",
///     layout: Automatic("ABgi?"),
///     fallback_character: '?',
///     line_height: 10,
///     baseline: 8,
///     x_advance: 6,
///     characters: {
///         'i': (x_advance: 3),
///         'g': (offsets: (0, -2)),
///     },
///     kernings: {
///         ('A', 'B'): -1,
///     },
/// )
/// "#;
/// let options = ron::Options::default()
///     .with_default_extension(ron::extensions::Extensions::IMPLICIT_SOME);
/// options.from_str::<ImageFontDescriptor>(s).unwrap();
/// ```
///
/// Optional values can be written without `Some(...)`, as above.
///
/// `ligatures` draws runs of characters as one glyph, and `forms` draws a
/// joining letter, such as an Arabic or Syriac letter, with a different glyph
/// depending on whether it joins the letters before and after it. Any of a
/// letter's `isolated`, `initial`, `medial` and `final` forms can be left out.
/// Every glyph they name must be in the layout. See [`ImageFont::ligatures`]
/// and [`ImageFont::forms`]:
///
/// ```rust
/// # use bevy_image_font::loader::*;
/// let s = r#"
/// (
///     image: "font.png",
///     layout: Automatic("fi\u{FB01}\u{0712}\u{E000}\u{E001}\u{E002}\u{E003}"),
///     ligatures: {
///         "fi": '\u{FB01}',
///     },
///     forms: {
///         '\u{0712}': (isolated: '\u{E000}', initial: '\u{E001}', medial: '\u{E002}', final: '\u{E003}'),
///     },
/// )
/// "#;
/// let options = ron::Options::default()
///     .with_default_extension(ron::extensions::Extensions::IMPLICIT_SOME);
/// options.from_str::<ImageFontDescriptor>(s).unwrap();
/// ```
///
/// For a font image whose grid of characters has a margin around it or gaps
/// between its cells, `padding` and `spacing` describe these, in pixels, for
/// `Automatic` and `ManualMonospace` layouts. See [`GridPadding`] and
/// [`GridSpacing`] for the forms they can be written in, and
/// [`ImageFontLayout::ManualMonospace`] for how they change its `coords`:
///
/// ```rust
/// # use bevy_image_font::loader::*;
/// let s = r#"
/// (
///     image: "font.png",
///     layout: Automatic("ABCD"),
///     padding: (2, 1), // 2 pixels above and below, 1 left and right
///     spacing: 1,      // 1 pixel between cells
/// )
/// "#;
/// let options = ron::Options::default()
///     .with_default_extension(ron::extensions::Extensions::IMPLICIT_SOME);
/// options.from_str::<ImageFontDescriptor>(s).unwrap();
/// ```
///
/// [the example font's RON asset](https://github.com/ilyvion/bevy_image_font/blob/main/assets/example_font.image_font.ron)
#[derive(Debug, Serialize, Deserialize)]
pub struct ImageFontDescriptor {
    /// The path to the image file containing the font glyphs, relative to the
    /// RON file. This should be a valid path to a texture file that can be
    /// loaded by the asset system.
    image: Utf8PathBuf,

    /// The layout description of the font, specifying how characters map to
    /// regions within the image. This can use any of the variants provided
    /// by [`ImageFontLayout`], allowing flexible configuration.
    layout: ImageFontLayout,

    /// The margin between the edges of the image and the layout's grid of
    /// cells.
    #[serde(default)]
    padding: Option<GridPadding>,

    /// The gap between neighboring cells of the layout's grid.
    #[serde(default)]
    spacing: Option<GridSpacing>,

    /// The font's [`ImageFont::line_height`].
    #[serde(default)]
    line_height: Option<u32>,

    /// The font's [`ImageFont::baseline`].
    #[serde(default)]
    baseline: Option<u32>,

    /// How far the pen moves after each character that has no `x_advance` of
    /// its own in `characters`. When `None`, the pen moves by the width of
    /// the character's glyph.
    #[serde(default)]
    x_advance: Option<f32>,

    /// Placement and spacing of individual characters.
    #[serde(default)]
    characters: HashMap<char, ImageFontCharacterMetrics>,

    /// Spacing adjustments, in pixels, between pairs of characters, keyed by
    /// the character and the character following it. Negative values move
    /// the characters closer together.
    #[serde(default)]
    kernings: HashMap<(char, char), f32>,

    /// The font's [`ImageFont::fallback_character`]. It must be in the
    /// layout. [`ImageFontLoaderSettings::fallback_character`] overrides it.
    #[serde(default)]
    fallback_character: Option<char>,

    /// The font's [`ImageFont::ligatures`]: runs of characters drawn as one
    /// glyph, which must be in the layout.
    #[serde(default)]
    ligatures: HashMap<String, char>,

    /// The font's [`ImageFont::forms`]: the glyphs joining letters are drawn
    /// with by whether they join their neighbors, which must be in the
    /// layout.
    #[serde(default)]
    forms: HashMap<char, ImageFontForms>,
}

/// The placement and spacing of one character of an [`ImageFontDescriptor`].
#[derive(Debug, Default, Clone, Serialize, Deserialize)]
#[serde(default)]
#[non_exhaustive]
pub struct ImageFontCharacterMetrics {
    /// The character's [`ImageFontCharacter::offsets`]: where its glyph's
    /// top-left corner is drawn relative to the pen position at the top of
    /// the line, with y pointing up.
    pub offsets: Vec2,

    /// How far the pen moves after the character. Overrides the descriptor's
    /// `x_advance`.
    pub x_advance: Option<f32>,
}

/// Errors that can show up during validation.
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum ImageFontDescriptorValidationError {
    /// The image path provided is empty.
    #[error("Image path is empty.")]
    EmptyImagePath,

    /// The layout string used for automatic character placement is empty.
    /// This error occurs when no characters are defined in the automatic layout
    /// string.
    #[error("Automatic layout string is empty.")]
    EmptyLayoutString,

    /// A character in `characters` or `kernings`, or a glyph in `ligatures`
    /// or `forms`, is not in the layout.
    #[error(
        "The character '{character}' has metrics or kerning, or is a ligature or form glyph, but \
         is not in the layout."
    )]
    UnknownCharacter {
        /// The character that is not in the layout.
        character: char,
    },

    /// `padding` or `spacing` is set for a `Manual` layout, which has no grid
    /// of cells.
    #[error("Padding and spacing can't be used with a Manual layout.")]
    GridOnManualLayout,

    /// A key of `ligatures` is empty.
    #[error("A ligature can't be drawn in place of no characters.")]
    EmptyLigature,
}

impl ImageFontDescriptor {
    /// Creates a new `ImageFontDescriptor` instance with the provided image
    /// path and font layout, performing validation to ensure the descriptor
    /// is valid.
    ///
    /// # Parameters
    /// - `image`: The path to the image file containing the font glyphs,
    ///   relative to the RON file that described the font. This should be a
    ///   valid path to a texture file that can be loaded by the asset system.
    /// - `layout`: The layout description of the font, specifying how
    ///   characters map to regions within the image. See [`ImageFontLayout`]
    ///   for more details about the available layout configurations.
    ///
    /// # Returns
    /// A new `ImageFontDescriptor` instance if validation succeeds.
    ///
    /// # Errors
    /// Returns an [`ImageFontDescriptorValidationError`] if the provided values
    /// do not pass validation.
    pub fn new(
        image: Utf8PathBuf,
        layout: ImageFontLayout,
    ) -> Result<Self, ImageFontDescriptorValidationError> {
        let value = Self {
            image,
            layout,
            padding: None,
            spacing: None,
            line_height: None,
            baseline: None,
            x_advance: None,
            characters: HashMap::default(),
            kernings: HashMap::default(),
            fallback_character: None,
            ligatures: HashMap::default(),
            forms: HashMap::default(),
        };
        value.validate()?;
        Ok(value)
    }

    /// Validates the `ImageFontDescriptor` struct to ensure all required fields
    /// are populated.
    ///
    /// # Errors
    ///   - [`ImageFontDescriptorValidationError::EmptyImagePath`] if the
    ///     `image` path is empty.
    ///   - [`ImageFontDescriptorValidationError::EmptyLayoutString`] if the
    ///     `layout` string for
    ///     `Automatic` is empty.
    ///   - [`ImageFontDescriptorValidationError::GridOnManualLayout`] if
    ///     `padding` or `spacing` is set for a `Manual` layout.
    ///   - [`ImageFontDescriptorValidationError::EmptyLigature`] if a key of
    ///     `ligatures` is empty.
    fn validate(&self) -> Result<(), ImageFontDescriptorValidationError> {
        if self.image.as_str().trim().is_empty() {
            return Err(ImageFontDescriptorValidationError::EmptyImagePath);
        }
        if matches!(self.layout, ImageFontLayout::Automatic(ref layout) if layout.trim().is_empty())
        {
            return Err(ImageFontDescriptorValidationError::EmptyLayoutString);
        }
        if matches!(self.layout, ImageFontLayout::Manual(_)) && self.grid().is_some() {
            return Err(ImageFontDescriptorValidationError::GridOnManualLayout);
        }
        if self.ligatures.contains_key("") {
            return Err(ImageFontDescriptorValidationError::EmptyLigature);
        }
        Ok(())
    }

    /// The padding and spacing of the layout's grid, or `None` if neither is
    /// set.
    fn grid(&self) -> Option<LayoutGrid> {
        (self.padding.is_some() || self.spacing.is_some()).then(|| LayoutGrid {
            padding: self.padding.unwrap_or_default(),
            spacing: self.spacing.unwrap_or_default(),
        })
    }

    /// Gets the path to the image file containing the font glyphs.
    ///
    /// This is the value of the `image` field. The path is relative to the
    /// RON file and should point to a valid texture file.
    ///
    /// # Returns
    /// A reference to the `Utf8PathBuf` containing the image file path.
    #[must_use]
    pub fn image(&self) -> &Utf8Path {
        &self.image
    }

    /// Gets the layout description of the font.
    ///
    /// This is the value of the `layout` field, which specifies how characters
    /// map to regions within the image. See [`ImageFontLayout`] for details
    /// about the available variants.
    ///
    /// # Returns
    /// A reference to the `ImageFontLayout` describing the font layout.
    #[must_use]
    pub fn layout(&self) -> &ImageFontLayout {
        &self.layout
    }

    /// Gets the margin around the layout's grid of cells, the value of the
    /// `padding` field.
    #[must_use]
    pub fn padding(&self) -> Option<GridPadding> {
        self.padding
    }

    /// Gets the gap between the cells of the layout's grid, the value of the
    /// `spacing` field.
    #[must_use]
    pub fn spacing(&self) -> Option<GridSpacing> {
        self.spacing
    }

    /// Gets the font's line height, the value of the `line_height` field.
    #[must_use]
    pub fn line_height(&self) -> Option<u32> {
        self.line_height
    }

    /// Gets the distance from the top of a line to the font's baseline, the
    /// value of the `baseline` field.
    #[must_use]
    pub fn baseline(&self) -> Option<u32> {
        self.baseline
    }

    /// Gets the pen advance of characters without one of their own, the value
    /// of the `x_advance` field.
    #[must_use]
    pub fn x_advance(&self) -> Option<f32> {
        self.x_advance
    }

    /// Gets the placement and spacing of individual characters, the value of
    /// the `characters` field.
    #[must_use]
    pub fn characters(&self) -> &HashMap<char, ImageFontCharacterMetrics> {
        &self.characters
    }

    /// Gets the spacing adjustments between pairs of characters, the value of
    /// the `kernings` field.
    #[must_use]
    pub fn kernings(&self) -> &HashMap<(char, char), f32> {
        &self.kernings
    }

    /// Gets the character drawn in place of characters the font has no glyph
    /// for, the value of the `fallback_character` field.
    #[must_use]
    pub fn fallback_character(&self) -> Option<char> {
        self.fallback_character
    }

    /// Gets the runs of characters drawn as one glyph, the value of the
    /// `ligatures` field.
    #[must_use]
    pub fn ligatures(&self) -> &HashMap<String, char> {
        &self.ligatures
    }

    /// Gets the glyphs joining letters are drawn with by whether they join
    /// their neighbors, the value of the `forms` field.
    #[must_use]
    pub fn forms(&self) -> &HashMap<char, ImageFontForms> {
        &self.forms
    }
}

/// Loader for [`ImageFont`]s.
#[derive(Debug, Default, TypePath)]
pub struct ImageFontLoader;

/// Errors that can show up during font loading.
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum ImageFontLoadError {
    /// Parsing the on-disk representation of the font failed. This typically
    /// indicates a syntax or formatting error in the RON file.
    #[error("couldn't parse on-disk representation: {0}")]
    ParseFailure(#[from] SpannedError),

    /// A validation error occurred on the `ImageFontDescriptor`. Inspect the
    /// value of the inner error for details.
    #[error("Font descriptor is invalid: {0}")]
    DescriptorValidationError(#[from] ImageFontDescriptorValidationError),

    /// A validation error occurred on the `ImageFontLayout`. Inspect the
    /// value of the inner error for details.
    #[error("Font layout is invalid: {0}")]
    LayoutValidationError(#[from] ImageFontLayoutValidationError),

    /// An I/O error occurred while loading the image font. This might happen
    /// if the file cannot be accessed, is missing, or is corrupted.
    #[error("i/o error when loading image font: {0}")]
    Io(#[from] IoError),

    /// Failed to load an asset directly. This is usually caused by an error
    /// in the asset pipeline or a missing dependency.
    #[error("failed to load asset: {0}")]
    LoadDirect(Box<LoadDirectError>),

    /// The path provided for the font's image was not parsed properly by Bevy.
    /// See `ParseAssetPathError` for details.
    #[error("failed to parse path for font's image: {0}")]
    ParseAssetPathError(#[from] ParseAssetPathError),

    /// The font's fallback character, from the font file or
    /// [`ImageFontLoaderSettings::fallback_character`], is not a character
    /// the font has a glyph for.
    #[error("the fallback character '{0}' is not in the font")]
    UnknownFallbackCharacter(char),
}

impl From<LoadDirectError> for ImageFontLoadError {
    #[inline]
    fn from(value: LoadDirectError) -> Self {
        Self::LoadDirect(Box::new(value))
    }
}

/// Configuration settings for the `ImageFontLoader`.
///
/// Every field is optional in a `.meta` file; a field that is left out gets
/// its default.
#[derive(Debug, serde::Deserialize, serde::Serialize)]
#[serde(default)]
#[non_exhaustive]
pub struct ImageFontLoaderSettings {
    /// The [`ImageSampler`] to use during font image rendering. Determines
    /// how the font's texture is sampled when scaling or transforming it.
    ///
    /// The default is `nearest`, which scales the image without blurring,
    /// preserving a crisp, pixelated appearance. This is usually ideal for
    /// pixel-art fonts.
    pub image_sampler: ImageSampler,

    /// The Windows code page that the character ids of non-Unicode `BMFont`
    /// fonts with the `ANSI` or `DEFAULT` charset are in. These charsets
    /// stand for the ANSI code page of the system the font was exported on.
    ///
    /// The default is 1252 (Western European).
    #[cfg(feature = "bmf_charsets")]
    pub bmf_ansi_code_page: u16,

    /// The Windows code page that the character ids of non-Unicode `BMFont`
    /// fonts with the `OEM` charset are in. This charset stands for the OEM
    /// code page of the system the font was exported on.
    ///
    /// The default is 437 (US).
    #[cfg(feature = "bmf_charsets")]
    pub bmf_oem_code_page: u16,

    /// The font's [`ImageFont::fallback_character`]. When set, it overrides
    /// the `fallback_character` of a RON font. It must be a character the
    /// font has a glyph for, or the font fails to load.
    ///
    /// The default is `None`.
    pub fallback_character: Option<char>,
}

impl Default for ImageFontLoaderSettings {
    fn default() -> Self {
        Self {
            image_sampler: ImageSampler::Descriptor(ImageSamplerDescriptor::nearest()),
            fallback_character: None,
            #[cfg(feature = "bmf_charsets")]
            bmf_ansi_code_page: 1252,
            #[cfg(feature = "bmf_charsets")]
            bmf_oem_code_page: 437,
        }
    }
}

impl AssetLoader for ImageFontLoader {
    type Asset = ImageFont;

    type Settings = ImageFontLoaderSettings;

    type Error = ImageFontLoadError;

    // NOTE: Until I or someone else thinks of a way to reliably run `AssetLoaders`
    //       in a unit test, parts of this method will unfortunately remain
    //       uncovered by tests.
    async fn load(
        &self,
        reader: &mut dyn Reader,
        settings: &Self::Settings,
        load_context: &mut LoadContext<'_>,
    ) -> Result<Self::Asset, Self::Error> {
        let mut font_descriptor = read_and_validate_font_descriptor(reader).await?;

        // need the image loaded immediately because we need its size
        let image_path = load_context
            .path()
            .resolve_embed_str(font_descriptor.image().as_str())?;
        let mut image: Image = load_context
            .load_builder()
            .load_value(image_path.clone())
            .await?
            .take();

        image.sampler = settings.image_sampler.clone();
        let size = image.size();

        let line_height = font_descriptor.line_height;
        let baseline = font_descriptor.baseline;
        let fallback_character = settings
            .fallback_character
            .or(font_descriptor.fallback_character);
        let ligatures = mem::take(&mut font_descriptor.ligatures);
        let forms = mem::take(&mut font_descriptor.forms);
        let (atlas_character_map, layout) =
            descriptor_to_character_map_and_layout(font_descriptor, size)?;
        check_contextual_glyphs(&atlas_character_map, &ligatures, &forms)?;

        let image_handle = load_context.add_labeled_asset(String::from("texture"), image);
        let layout_handle = load_context.add_labeled_asset(String::from("layout"), layout);

        let mut image_font = ImageFont::new(
            vec![image_handle],
            atlas_character_map,
            vec![layout_handle],
            settings.image_sampler.clone(),
        );
        image_font.line_height = line_height;
        image_font.baseline = baseline;
        image_font.ligatures = ligatures;
        image_font.forms = forms;
        set_fallback_character(&mut image_font, fallback_character)?;
        Ok(image_font)
    }

    fn extensions(&self) -> &[&str] {
        &["image_font.ron"]
    }
}

/// Sets the [`ImageFont::fallback_character`] of `image_font` to
/// `fallback_character`.
///
/// # Errors
/// Returns [`ImageFontLoadError::UnknownFallbackCharacter`] if the font has no
/// glyph for `fallback_character`.
fn set_fallback_character(
    image_font: &mut ImageFont,
    fallback_character: Option<char>,
) -> Result<(), ImageFontLoadError> {
    if let Some(character) = fallback_character
        && !image_font.atlas_character_map.contains_key(&character)
    {
        return Err(ImageFontLoadError::UnknownFallbackCharacter(character));
    }
    image_font.fallback_character = fallback_character;
    Ok(())
}

/// Reads and validates an `ImageFontDescriptor` from a reader.
///
/// This function reads the entirety of the data provided by the `reader`,
/// deserializes it into an `ImageFontDescriptor`, and performs validation
/// to ensure the descriptor is valid.
///
/// # Parameters
/// - `reader`: A mutable reference to an object implementing the [`Reader`]
///   trait. This reader provides the serialized data for the font descriptor.
///
/// # Returns
/// A `Result` containing either a valid `ImageFontDescriptor` or an error if
/// reading, deserialization, or validation fails.
///
/// # Errors
/// Returns an error in the following cases:
/// - If reading from the `reader` fails.
/// - If the data cannot be deserialized into an `ImageFontDescriptor`.
/// - If the resulting `ImageFontDescriptor` does not pass validation.
async fn read_and_validate_font_descriptor(
    reader: &mut dyn Reader,
) -> Result<ImageFontDescriptor, ImageFontLoadError> {
    // Read data
    let mut data = Vec::new();
    reader.read_to_end(&mut data).await?;

    // Deserialize into ImageFontDescriptor and validate
    let font_descriptor: ImageFontDescriptor = ron::Options::default()
        .with_default_extension(ron::extensions::Extensions::IMPLICIT_SOME)
        .from_bytes(&data)?;
    font_descriptor.validate()?;

    Ok(font_descriptor)
}

/// Converts an `ImageFontDescriptor` into a character map and texture atlas
/// layout.
///
/// This function processes the given `ImageFontDescriptor` to generate a
/// character map and a [`TextureAtlasLayout`], based on the provided
/// image size. It uses the descriptor's layout information to map characters to
/// specific regions within the texture atlas.
///
/// # Parameters
/// - `font_descriptor`: The `ImageFontDescriptor` containing the layout.
/// - `image_size`: A [`UVec2`] representing the dimensions of the image
///   containing the font glyphs.
///
/// # Returns
/// A tuple where
/// - the first element is a `HashMap<char, ImageFontCharacter>` mapping
///   characters to their [`ImageFontCharacter`] entries, which hold each
///   glyph's index in the texture atlas and the descriptor's offsets,
///   advances and kernings.
/// - the second element is a [`TextureAtlasLayout`] describing the texture
///   atlas layout.
///
/// # Errors
/// This function will return an [`ImageFontLoadError`] in the following cases:
/// - If there are any validation errors in the layout. See
///   [`ImageFontLayoutValidationError`] for details.
/// - If `characters` or `kernings` name a character that is not in the layout
///   ([`ImageFontDescriptorValidationError::UnknownCharacter`]).
fn descriptor_to_character_map_and_layout(
    font_descriptor: ImageFontDescriptor,
    image_size: UVec2,
) -> Result<(HashMap<char, ImageFontCharacter>, TextureAtlasLayout), ImageFontLoadError> {
    let grid = font_descriptor.grid();
    let ImageFontDescriptor {
        layout,
        x_advance,
        characters,
        kernings,
        ..
    } = font_descriptor;

    let rect_character_map = layout.into_character_rect_map(image_size, grid)?;
    let (mut atlas_character_map, layout) =
        ImageFont::mapped_atlas_layout_from_char_map(0, image_size, rect_character_map.into_iter());

    for character in atlas_character_map.values_mut() {
        character.x_advance = x_advance;
    }
    for (character, metrics) in characters {
        let entry = atlas_character_map
            .get_mut(&character)
            .ok_or(ImageFontDescriptorValidationError::UnknownCharacter { character })?;
        entry.offsets = metrics.offsets;
        entry.x_advance = metrics.x_advance.or(x_advance);
    }
    for ((character, next_character), kerning) in kernings {
        if !atlas_character_map.contains_key(&next_character) {
            return Err(ImageFontDescriptorValidationError::UnknownCharacter {
                character: next_character,
            }
            .into());
        }
        atlas_character_map
            .get_mut(&character)
            .ok_or(ImageFontDescriptorValidationError::UnknownCharacter { character })?
            .kernings
            .insert(next_character, kerning);
    }

    Ok((atlas_character_map, layout))
}

/// Checks that every glyph of `ligatures` and `forms` is in
/// `atlas_character_map`.
///
/// # Errors
/// Returns [`ImageFontDescriptorValidationError::UnknownCharacter`] for a
/// glyph that is not.
fn check_contextual_glyphs(
    atlas_character_map: &HashMap<char, ImageFontCharacter>,
    ligatures: &HashMap<String, char>,
    forms: &HashMap<char, ImageFontForms>,
) -> Result<(), ImageFontDescriptorValidationError> {
    let form_glyphs = forms.values().flat_map(|forms| {
        [
            forms.isolated,
            forms.initial,
            forms.medial,
            forms.final_form,
        ]
        .into_iter()
        .flatten()
    });
    match ligatures
        .values()
        .copied()
        .chain(form_glyphs)
        .find(|glyph| !atlas_character_map.contains_key(glyph))
    {
        Some(character) => Err(ImageFontDescriptorValidationError::UnknownCharacter { character }),
        None => Ok(()),
    }
}

#[cfg(test)]
mod tests;
