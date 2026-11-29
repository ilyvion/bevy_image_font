use super::*;

#[test]
fn validation_accepts_valid_descriptor() {
    let valid_descriptor = ImageFontDescriptor::new(
        Utf8PathBuf::from("some/path"),
        ImageFontLayout::Automatic(String::from("A")),
    );

    assert!(valid_descriptor.is_ok());

    // For the sake of coverage
    println!("{:?}", valid_descriptor.unwrap().layout());
}

#[test]
fn validation_rejects_empty_path() {
    let invalid_descriptor = ImageFontDescriptor::new(
        Utf8PathBuf::from(""),
        ImageFontLayout::Automatic(String::from("A")),
    );

    assert!(matches!(
        invalid_descriptor,
        Err(ImageFontDescriptorValidationError::EmptyImagePath)
    ));
}

#[test]
fn validation_rejects_empty_automatic_layout() {
    let invalid_descriptor = ImageFontDescriptor::new(
        Utf8PathBuf::from("some/path"),
        ImageFontLayout::Automatic(String::new()),
    );

    assert!(matches!(
        invalid_descriptor,
        Err(ImageFontDescriptorValidationError::EmptyLayoutString)
    ));
}

/// Reads a `GridPadding` from RON.
fn padding(ron: &str) -> Result<GridPadding, SpannedError> {
    ron::from_str(ron)
}

/// Reads a `GridSpacing` from RON.
fn spacing(ron: &str) -> Result<GridSpacing, SpannedError> {
    ron::from_str(ron)
}

#[test]
fn grid_padding_reads_css_like_forms() {
    let sides = |left, top, right, bottom| GridPadding {
        left,
        top,
        right,
        bottom,
    };

    assert_eq!(padding("2").unwrap(), sides(2, 2, 2, 2));
    // top/bottom, then left/right
    assert_eq!(padding("(1, 2)").unwrap(), sides(2, 1, 2, 1));
    // top, right, bottom, left
    assert_eq!(padding("(1, 2, 3, 4)").unwrap(), sides(4, 1, 2, 3));
    assert_eq!(padding("(left: 1, bottom: 5)").unwrap(), sides(1, 0, 0, 5));
    assert_eq!(
        padding("(left: 1, top: 2, right: 3, bottom: 4)").unwrap(),
        sides(1, 2, 3, 4)
    );
}

#[test]
fn grid_padding_rejects_other_forms() {
    for ron in [
        "(1, 2, 3)",
        "(1)",
        "(1, 2, 3, 4, 5)",
        "-1",
        "(middle: 1)",
        "4294967296",
    ] {
        assert!(padding(ron).is_err(), "{ron}");
    }
}

#[test]
fn grid_padding_round_trips_through_ron() {
    let value = GridPadding {
        left: 1,
        top: 2,
        right: 3,
        bottom: 4,
    };

    assert_eq!(padding(&ron::to_string(&value).unwrap()).unwrap(), value);
}

#[test]
fn grid_spacing_reads_number_or_axes() {
    assert_eq!(spacing("2").unwrap(), GridSpacing { x: 2, y: 2 });
    assert_eq!(spacing("(2, 1)").unwrap(), GridSpacing { x: 2, y: 1 });
    assert_eq!(spacing("(x: 2, y: 1)").unwrap(), GridSpacing { x: 2, y: 1 });
}

#[test]
fn grid_spacing_rejects_other_forms() {
    for ron in ["(1, 2, 3)", "(1)", "-1", "(x: 1)", "(x: 1, y: 1, z: 1)"] {
        assert!(spacing(ron).is_err(), "{ron}");
    }
}

#[test]
fn grid_spacing_round_trips_through_ron() {
    let value = GridSpacing { x: 3, y: 4 };

    assert_eq!(spacing(&ron::to_string(&value).unwrap()).unwrap(), value);
}
