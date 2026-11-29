//! The padding and spacing of the cell grid of `Automatic` and
//! `ManualMonospace` layouts.

use core::fmt::{Formatter, Result as FmtResult};

use bevy_math::UVec2;
use serde::{
    Deserialize, Deserializer, Serialize,
    de::{Error as DeError, MapAccess, SeqAccess, Visitor, value::MapAccessDeserializer},
};

/// The margin, in pixels, between the edges of the font image and its grid of
/// character cells.
///
/// In RON, it is written like CSS padding:
///
/// ```rust
/// # use bevy_image_font::loader::*;
/// let all_sides: GridPadding = ron::from_str("2").unwrap();
/// // top and bottom, then left and right
/// let vertical_horizontal: GridPadding = ron::from_str("(1, 2)").unwrap();
/// // top, right, bottom, left
/// let each_side: GridPadding = ron::from_str("(1, 3, 2, 1)").unwrap();
/// // sides that are left out are 0
/// let named: GridPadding = ron::from_str("(left: 1, top: 1)").unwrap();
///
/// assert_eq!(all_sides, GridPadding { left: 2, top: 2, right: 2, bottom: 2 });
/// assert_eq!(vertical_horizontal, GridPadding { left: 2, top: 1, right: 2, bottom: 1 });
/// assert_eq!(each_side, GridPadding { left: 1, top: 1, right: 3, bottom: 2 });
/// assert_eq!(named, GridPadding { left: 1, top: 1, right: 0, bottom: 0 });
/// ```
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct GridPadding {
    /// The margin left of the grid.
    pub left: u32,
    /// The margin above the grid.
    pub top: u32,
    /// The margin right of the grid.
    pub right: u32,
    /// The margin below the grid.
    pub bottom: u32,
}

impl GridPadding {
    /// The position of the grid's top-left corner in the image.
    fn top_left(self) -> UVec2 {
        UVec2::new(self.left, self.top)
    }

    /// The padding on both sides of each axis, added together.
    fn total(self) -> UVec2 {
        UVec2::new(
            self.left.saturating_add(self.right),
            self.top.saturating_add(self.bottom),
        )
    }
}

/// The named-sides form of a [`GridPadding`].
#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct PaddingSides {
    /// The margin left of the grid.
    left: u32,
    /// The margin above the grid.
    top: u32,
    /// The margin right of the grid.
    right: u32,
    /// The margin below the grid.
    bottom: u32,
}

/// Reads the CSS-like forms of a [`GridPadding`].
struct GridPaddingVisitor;

impl<'de> Visitor<'de> for GridPaddingVisitor {
    type Value = GridPadding;

    fn expecting(&self, formatter: &mut Formatter<'_>) -> FmtResult {
        formatter.write_str(
            "a number, a tuple of 2 or 4 numbers, or a struct with left, top, right and bottom",
        )
    }

    fn visit_u64<E: DeError>(self, value: u64) -> Result<Self::Value, E> {
        let value = u32_from_u64(value)?;
        Ok(GridPadding {
            left: value,
            top: value,
            right: value,
            bottom: value,
        })
    }

    fn visit_i64<E: DeError>(self, value: i64) -> Result<Self::Value, E> {
        self.visit_u64(u64_from_i64(value)?)
    }

    fn visit_seq<A: SeqAccess<'de>>(self, seq: A) -> Result<Self::Value, A::Error> {
        match *read_numbers::<A, 4>(seq, &"a tuple of 2 or 4 numbers")?.as_slice() {
            [vertical, horizontal] => Ok(GridPadding {
                left: horizontal,
                top: vertical,
                right: horizontal,
                bottom: vertical,
            }),
            [top, right, bottom, left] => Ok(GridPadding {
                left,
                top,
                right,
                bottom,
            }),
            ref numbers => Err(DeError::invalid_length(
                numbers.len(),
                &"a tuple of 2 or 4 numbers",
            )),
        }
    }

    fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<Self::Value, A::Error> {
        let PaddingSides {
            left,
            top,
            right,
            bottom,
        } = PaddingSides::deserialize(MapAccessDeserializer::new(map))?;
        Ok(GridPadding {
            left,
            top,
            right,
            bottom,
        })
    }
}

impl<'de> Deserialize<'de> for GridPadding {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_any(GridPaddingVisitor)
    }
}

/// The gap, in pixels, between neighboring character cells of the grid.
///
/// In RON, it is written as one number for both gaps, or as the gap between
/// columns and the gap between rows:
///
/// ```rust
/// # use bevy_image_font::loader::*;
/// let both: GridSpacing = ron::from_str("2").unwrap();
/// let columns_rows: GridSpacing = ron::from_str("(2, 1)").unwrap();
/// let named: GridSpacing = ron::from_str("(x: 2, y: 1)").unwrap();
///
/// assert_eq!(both, GridSpacing { x: 2, y: 2 });
/// assert_eq!(columns_rows, GridSpacing { x: 2, y: 1 });
/// assert_eq!(named, GridSpacing { x: 2, y: 1 });
/// ```
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct GridSpacing {
    /// The gap between neighboring columns.
    pub x: u32,
    /// The gap between neighboring rows.
    pub y: u32,
}

impl GridSpacing {
    /// The spacing as a vector.
    fn as_uvec2(self) -> UVec2 {
        UVec2::new(self.x, self.y)
    }
}

/// The named form of a [`GridSpacing`].
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SpacingAxes {
    /// The gap between neighboring columns.
    x: u32,
    /// The gap between neighboring rows.
    y: u32,
}

/// Reads the forms of a [`GridSpacing`].
struct GridSpacingVisitor;

impl<'de> Visitor<'de> for GridSpacingVisitor {
    type Value = GridSpacing;

    fn expecting(&self, formatter: &mut Formatter<'_>) -> FmtResult {
        formatter.write_str("a number, a tuple of 2 numbers, or a struct with x and y")
    }

    fn visit_u64<E: DeError>(self, value: u64) -> Result<Self::Value, E> {
        let value = u32_from_u64(value)?;
        Ok(GridSpacing { x: value, y: value })
    }

    fn visit_i64<E: DeError>(self, value: i64) -> Result<Self::Value, E> {
        self.visit_u64(u64_from_i64(value)?)
    }

    fn visit_seq<A: SeqAccess<'de>>(self, seq: A) -> Result<Self::Value, A::Error> {
        match *read_numbers::<A, 2>(seq, &"a tuple of 2 numbers")?.as_slice() {
            [x, y] => Ok(GridSpacing { x, y }),
            ref numbers => Err(DeError::invalid_length(
                numbers.len(),
                &"a tuple of 2 numbers",
            )),
        }
    }

    fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<Self::Value, A::Error> {
        let SpacingAxes { x, y } = SpacingAxes::deserialize(MapAccessDeserializer::new(map))?;
        Ok(GridSpacing { x, y })
    }
}

impl<'de> Deserialize<'de> for GridSpacing {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_any(GridSpacingVisitor)
    }
}

/// Reads the numbers of a tuple that has at most `MAX` of them.
///
/// # Errors
/// Fails if the tuple has more than `MAX` numbers, or an element isn't a
/// number that fits in a `u32`.
fn read_numbers<'de, A: SeqAccess<'de>, const MAX: usize>(
    mut seq: A,
    expected: &dyn serde::de::Expected,
) -> Result<Vec<u32>, A::Error> {
    let mut numbers = Vec::with_capacity(MAX);
    while let Some(number) = seq.next_element::<u32>()? {
        if numbers.len() == MAX {
            return Err(DeError::invalid_length(MAX + 1, expected));
        }
        numbers.push(number);
    }
    Ok(numbers)
}

/// Converts a deserialized number to a `u32`.
fn u32_from_u64<E: DeError>(value: u64) -> Result<u32, E> {
    u32::try_from(value).map_err(|_| {
        DeError::invalid_value(
            serde::de::Unexpected::Unsigned(value),
            &"a number up to u32::MAX",
        )
    })
}

/// Converts a deserialized signed number to a `u64`.
fn u64_from_i64<E: DeError>(value: i64) -> Result<u64, E> {
    u64::try_from(value).map_err(|_| {
        DeError::invalid_value(
            serde::de::Unexpected::Signed(value),
            &"a non-negative number",
        )
    })
}

/// The padding and spacing of a layout's cell grid.
#[derive(Debug, Default, Clone, Copy)]
pub(super) struct LayoutGrid {
    /// The margin around the grid.
    pub(super) padding: GridPadding,
    /// The gap between neighboring cells.
    pub(super) spacing: GridSpacing,
}

impl LayoutGrid {
    /// The size of the part of an image of `image_size` that `cell_counts`
    /// columns and rows of cells take up, without the padding and the spacing
    /// between them, or `None` if the padding and spacing don't fit in the
    /// image.
    pub(super) fn cell_area(self, image_size: UVec2, cell_counts: UVec2) -> Option<UVec2> {
        let gaps = self
            .spacing
            .as_uvec2()
            .saturating_mul(cell_counts.saturating_sub(UVec2::ONE));
        let taken = self.padding.total().saturating_add(gaps);
        image_size.checked_sub(taken)
    }

    /// The top-left corner of the cell in `column` and `row` of a grid of
    /// cells of `cell_size`.
    pub(super) fn cell_top_left(self, cell_size: UVec2, column_row: UVec2) -> UVec2 {
        self.padding.top_left().saturating_add(
            column_row.saturating_mul(cell_size.saturating_add(self.spacing.as_uvec2())),
        )
    }
}
