use super::*;

/// Test `ImageFontLayout::Automatic` creates the correct character map.
#[test]
fn layout_automatic() {
    let layout = ImageFontLayout::Automatic("ABCD\nEFGH\nIJKL".to_string());

    // Each char is 100x100
    let image_size = UVec2::new(400, 300); // 4 characters wide, 3 rows
    let char_map = layout
        .into_character_rect_map(image_size, None)
        .expect("valid layout");

    assert_eq!(char_map.len(), 12);
    assert!(('A'..'L').all(|character| char_map.contains_key(&character)));
    assert_eq!(
        char_map[&'A'],
        // A is at 0 right, 0 down
        URect::new(0, 0, 100, 100),
        "Character 'A' has incorrect bounds."
    );
    assert_eq!(
        char_map[&'H'],
        // H is at 3 right, 1 down
        URect::new(300, 100, 400, 200),
        "Character 'H' has incorrect bounds."
    );
    assert_eq!(
        char_map[&'J'],
        // H is at 1 right, 2 down
        URect::new(100, 200, 200, 300),
        "Character 'J' has incorrect bounds."
    );
}

#[test]
fn layout_automatic_invalid_image_width() {
    let layout = ImageFontLayout::Automatic("AB\nCD".to_string());
    let image_size = UVec2::new(301, 200); // 301 / 2 is not a whole number
    let result = layout.into_character_rect_map(image_size, None);

    assert!(matches!(
        result,
        Err(ImageFontLayoutValidationError::InvalidImageWidth {
            width: 301,
            per_line_character_count: 2
        })
    ));
}

#[test]
fn layout_automatic_invalid_image_height() {
    let layout = ImageFontLayout::Automatic("AB\nCD".to_string());
    let image_size = UVec2::new(300, 201); // 201 / 2 is not a whole number
    let result = layout.into_character_rect_map(image_size, None);

    assert!(matches!(
        result,
        Err(ImageFontLayoutValidationError::InvalidImageHeight {
            height: 201,
            line_count: 2
        })
    ));
}

#[test]
fn layout_automatic_repeated_characters_error() {
    // Define a layout string with repeated characters
    let layout = ImageFontLayout::Automatic("AB\nAC".to_string());

    let image_size = UVec2::new(200, 100); // Each cell is 100x100 pixels
    let result = layout.into_character_rect_map(image_size, None);

    // Verify that an error is returned due to repeated characters
    assert!(
        matches!(
            result,
            Err(ImageFontLayoutValidationError::AutomaticRepeatedCharacter {
                row: 1,
                column: 0,
                character: 'A'
            })
        ),
        "{result:?}"
    );
}

#[test]
fn layout_manual_monospace() {
    let layout = ImageFontLayout::ManualMonospace {
        size: UVec2::new(10, 20),
        coords: HashMap::from([('a', UVec2::new(0, 0)), ('b', UVec2::new(10, 0))]),
    };

    let image_size = UVec2::new(100, 50);
    let char_map = layout
        .into_character_rect_map(image_size, None)
        .expect("valid layout");

    assert_eq!(char_map.len(), 2);
    assert_eq!(char_map[&'a'], URect::new(0, 0, 10, 20));
    assert_eq!(char_map[&'b'], URect::new(10, 0, 20, 20));
}

#[test]
fn test_image_font_layout_manual() {
    let layout = ImageFontLayout::Manual(HashMap::from([
        ('x', URect::new(0, 0, 5, 5)),
        ('y', URect::new(5, 5, 15, 15)),
    ]));

    let image_size = UVec2::new(100, 100);
    let char_map = layout
        .into_character_rect_map(image_size, None)
        .expect("valid layout");

    assert_eq!(char_map.len(), 2);
    assert_eq!(char_map[&'x'], URect::new(0, 0, 5, 5));
    assert_eq!(char_map[&'y'], URect::new(5, 5, 15, 15));
}

#[test]
fn layout_manual_accepts_rect_touching_image_edges() {
    let layout = ImageFontLayout::Manual(HashMap::from([('x', URect::new(0, 0, 10, 20))]));

    let char_map = layout
        .into_character_rect_map(UVec2::new(10, 20), None)
        .expect("valid layout");

    assert_eq!(char_map[&'x'], URect::new(0, 0, 10, 20));
}

#[test]
fn layout_manual_rect_past_image_edge_is_an_error() {
    for rect in [URect::new(5, 0, 11, 20), URect::new(0, 5, 10, 21)] {
        let layout = ImageFontLayout::Manual(HashMap::from([('x', rect)]));

        let result = layout.into_character_rect_map(UVec2::new(10, 20), None);

        assert!(
            matches!(
                result,
                Err(ImageFontLayoutValidationError::CharacterRectOutOfBounds {
                    character: 'x',
                    rect: error_rect,
                    image_size: UVec2 { x: 10, y: 20 },
                }) if error_rect == rect
            ),
            "{rect:?}: {result:?}"
        );
    }
}

#[test]
fn layout_manual_inverted_rect_is_an_error() {
    // `URect::new` would normalize the corners.
    let rect = URect {
        min: UVec2::new(5, 0),
        max: UVec2::new(4, 10),
    };
    let layout = ImageFontLayout::Manual(HashMap::from([('x', rect)]));

    let result = layout.into_character_rect_map(UVec2::new(10, 10), None);

    assert!(
        matches!(
            result,
            Err(ImageFontLayoutValidationError::InvertedCharacterRect {
                character: 'x',
                rect: error_rect,
            }) if error_rect == rect
        ),
        "{result:?}"
    );
}

#[test]
fn layout_manual_monospace_rect_past_image_edge_is_an_error() {
    let layout = ImageFontLayout::ManualMonospace {
        size: UVec2::new(10, 20),
        coords: HashMap::from([('a', UVec2::new(0, 0)), ('b', UVec2::new(95, 0))]),
    };

    let result = layout.into_character_rect_map(UVec2::new(100, 50), None);

    assert!(
        matches!(
            result,
            Err(ImageFontLayoutValidationError::CharacterRectOutOfBounds {
                character: 'b',
                rect: URect {
                    min: UVec2 { x: 95, y: 0 },
                    max: UVec2 { x: 105, y: 20 }
                },
                image_size: UVec2 { x: 100, y: 50 },
            })
        ),
        "{result:?}"
    );
}

#[test]
fn layout_manual_monospace_rect_past_u32_max_is_an_error() {
    let layout = ImageFontLayout::ManualMonospace {
        size: UVec2::new(10, 20),
        coords: HashMap::from([('a', UVec2::new(u32::MAX - 5, 0))]),
    };

    let result = layout.into_character_rect_map(UVec2::new(100, 50), None);

    assert!(
        matches!(
            result,
            Err(ImageFontLayoutValidationError::CharacterRectOutOfBounds { character: 'a', .. })
        ),
        "{result:?}"
    );
}

#[test]
fn layout_manual_empty_map() {
    let layout = ImageFontLayout::Manual(HashMap::new());
    let image_size = UVec2::new(100, 100);
    let char_map = layout
        .into_character_rect_map(image_size, None)
        .expect("valid layout");

    assert!(
        char_map.is_empty(),
        "Expected empty char map for empty input."
    );
}

/// A grid with `padding` and `spacing`.
fn grid(padding: GridPadding, spacing: GridSpacing) -> LayoutGrid {
    LayoutGrid { padding, spacing }
}

#[test]
fn layout_automatic_skips_padding_and_spacing() {
    let layout = ImageFontLayout::Automatic("ABC\nDEF".to_string());
    let padding = GridPadding {
        left: 1,
        top: 2,
        right: 3,
        bottom: 4,
    };
    let spacing = GridSpacing { x: 2, y: 1 };
    // 3 columns of 10 pixels and 2 rows of 20 pixels
    let image_size = UVec2::new(1 + 3 * 10 + 2 * 2 + 3, 2 + 2 * 20 + 1 + 4);

    let char_map = layout
        .into_character_rect_map(image_size, Some(grid(padding, spacing)))
        .expect("valid layout");

    assert_eq!(char_map[&'A'], URect::new(1, 2, 11, 22));
    assert_eq!(char_map[&'B'], URect::new(13, 2, 23, 22));
    assert_eq!(char_map[&'C'], URect::new(25, 2, 35, 22));
    assert_eq!(char_map[&'D'], URect::new(1, 23, 11, 43));
    assert_eq!(char_map[&'F'], URect::new(25, 23, 35, 43));
}

#[test]
fn layout_automatic_with_zero_grid_matches_no_grid() {
    let image_size = UVec2::new(40, 20);
    let with_grid = ImageFontLayout::Automatic("AB\nCD".to_string())
        .into_character_rect_map(image_size, Some(LayoutGrid::default()))
        .expect("valid layout");
    let without_grid = ImageFontLayout::Automatic("AB\nCD".to_string())
        .into_character_rect_map(image_size, None)
        .expect("valid layout");

    assert_eq!(with_grid, without_grid);
}

#[test]
fn layout_automatic_grid_that_does_not_divide_evenly_is_an_error() {
    let spacing = GridSpacing { x: 1, y: 1 };

    // 21 - 1 = 20 is even, but 22 - 1 = 21 isn't
    let result = ImageFontLayout::Automatic("AB\nCD".to_string()).into_character_rect_map(
        UVec2::new(22, 21),
        Some(grid(GridPadding::default(), spacing)),
    );
    assert!(
        matches!(
            result,
            Err(ImageFontLayoutValidationError::InvalidGridWidth {
                width: 22,
                cell_area_width: 21,
                per_line_character_count: 2,
            })
        ),
        "{result:?}"
    );

    let result = ImageFontLayout::Automatic("AB\nCD".to_string()).into_character_rect_map(
        UVec2::new(21, 22),
        Some(grid(GridPadding::default(), spacing)),
    );
    assert!(
        matches!(
            result,
            Err(ImageFontLayoutValidationError::InvalidGridHeight {
                height: 22,
                cell_area_height: 21,
                line_count: 2,
            })
        ),
        "{result:?}"
    );
}

#[test]
fn layout_automatic_grid_larger_than_image_is_an_error() {
    let padding = GridPadding {
        left: 6,
        top: 0,
        right: 5,
        bottom: 0,
    };

    let result = ImageFontLayout::Automatic("AB".to_string()).into_character_rect_map(
        UVec2::new(10, 10),
        Some(grid(padding, GridSpacing::default())),
    );

    assert!(
        matches!(
            result,
            Err(ImageFontLayoutValidationError::GridLargerThanImage {
                image_size: UVec2 { x: 10, y: 10 }
            })
        ),
        "{result:?}"
    );
}

#[test]
fn layout_manual_monospace_with_grid_reads_coords_as_cells() {
    let layout = ImageFontLayout::ManualMonospace {
        size: UVec2::new(10, 20),
        coords: HashMap::from([
            ('a', UVec2::new(0, 0)),
            ('b', UVec2::new(1, 0)),
            ('c', UVec2::new(2, 1)),
        ]),
    };
    let padding = GridPadding {
        left: 1,
        top: 2,
        right: 0,
        bottom: 0,
    };
    let spacing = GridSpacing { x: 3, y: 4 };

    let char_map = layout
        .into_character_rect_map(UVec2::new(100, 50), Some(grid(padding, spacing)))
        .expect("valid layout");

    assert_eq!(char_map[&'a'], URect::new(1, 2, 11, 22));
    assert_eq!(char_map[&'b'], URect::new(14, 2, 24, 22));
    assert_eq!(char_map[&'c'], URect::new(27, 26, 37, 46));
}

#[test]
fn layout_manual_monospace_cell_past_image_edge_is_an_error() {
    let layout = ImageFontLayout::ManualMonospace {
        size: UVec2::new(10, 20),
        coords: HashMap::from([('a', UVec2::new(u32::MAX, 0))]),
    };

    let result = layout.into_character_rect_map(UVec2::new(100, 50), Some(LayoutGrid::default()));

    assert!(
        matches!(
            result,
            Err(ImageFontLayoutValidationError::CharacterRectOutOfBounds { character: 'a', .. })
        ),
        "{result:?}"
    );
}
