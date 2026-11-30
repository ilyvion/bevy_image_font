use bevy::asset::io::VecReader;

use super::*;
use crate::tests::utils::{
    initialize_app_with_font, initialize_app_with_font_and_settings, wait_until_failed,
    wait_until_loaded,
};

#[test]
fn test_image_font_loader_extensions() {
    let loader = ImageFontLoader;
    assert_eq!(loader.extensions(), &["image_font.ron"]);
}

#[tokio::test]
async fn image_font_loader_read_and_validate_font_descriptor_works() {
    let data = std::fs::read("assets/example_font.image_font.ron").unwrap();
    let mut reader = VecReader::new(data);

    read_and_validate_font_descriptor(&mut reader)
        .await
        .unwrap();
}

#[tokio::test]
async fn image_font_loader_read_and_validate_font_descriptor_fails_on_invalid_ron_data() {
    let mut reader = VecReader::new(Vec::new());

    let result = read_and_validate_font_descriptor(&mut reader).await;

    assert!(
        matches!(result, Err(ImageFontLoadError::ParseFailure(_))),
        "{result:?}"
    );
}

#[tokio::test]
async fn image_font_loader_read_and_validate_font_descriptor_fails_on_invalid_descriptor() {
    let mut reader = VecReader::new(Vec::from("(layout: Automatic(\"\"), image: \"\")"));

    let result = read_and_validate_font_descriptor(&mut reader).await;

    assert!(
        matches!(
            result,
            Err(ImageFontLoadError::DescriptorValidationError(_))
        ),
        "{result:?}"
    );
}

#[test]
fn descriptor_to_character_map_and_layout_succeeds_on_valid_descriptor() {
    let font_descriptor = ImageFontDescriptor::new(
        Utf8PathBuf::from("path/to/image.png"),
        ImageFontLayout::Automatic(String::from("ABCD")),
    )
    .expect("valid descriptor");
    let image_size = UVec2::new(100, 50);

    let result = descriptor_to_character_map_and_layout(font_descriptor, image_size);

    assert!(result.is_ok());
}

#[test]
fn descriptor_to_character_map_and_layout_fails_on_invalid_layout() {
    let font_descriptor = ImageFontDescriptor::new(
        Utf8PathBuf::from("path/to/image.png"),
        ImageFontLayout::Automatic(String::from("ABCD")),
    )
    .expect("valid descriptor");
    let invalid_image_size = UVec2::new(101, 50); // Invalid dimensions

    let result = descriptor_to_character_map_and_layout(font_descriptor, invalid_image_size);

    assert!(
        matches!(result, Err(ImageFontLoadError::LayoutValidationError(_))),
        "{result:?}"
    );
}

#[test]
fn font_with_missing_image_fails_to_load() {
    let (mut app, handle): (bevy_app::App, bevy_asset::Handle<ImageFont>) =
        initialize_app_with_font("tests/missing_image.image_font.ron");

    let error = wait_until_failed(&mut app, &handle);

    let bevy_asset::AssetLoadError::AssetLoaderError(ref loader_error) = error else {
        panic!("expected a loader error, got {error}");
    };
    let load_error = loader_error
        .error()
        .downcast_ref::<ImageFontLoadError>()
        .expect("the loader error is an ImageFontLoadError");
    assert!(
        matches!(*load_error, ImageFontLoadError::LoadDirect(_)),
        "{load_error:?}"
    );
}

/// Reads a descriptor from RON the way the loader does.
async fn read_descriptor(ron: &str) -> Result<ImageFontDescriptor, ImageFontLoadError> {
    let mut reader = VecReader::new(Vec::from(ron));
    read_and_validate_font_descriptor(&mut reader).await
}

#[tokio::test]
async fn read_font_descriptor_reads_metrics_without_some() {
    let descriptor = read_descriptor(
        r#"(
            image: "font.png",
            layout: Automatic("AVgi"),
            line_height: 13,
            baseline: 10,
            x_advance: 6,
            characters: {
                'i': (x_advance: 3),
                'g': (offsets: (1, -2)),
            },
            kernings: {
                ('A', 'V'): -1,
            },
        )"#,
    )
    .await
    .unwrap();

    assert_eq!(descriptor.line_height(), Some(13));
    assert_eq!(descriptor.baseline(), Some(10));
    assert_eq!(descriptor.x_advance(), Some(6.0));
    assert_eq!(descriptor.characters()[&'i'].x_advance, Some(3.0));
    assert_eq!(descriptor.characters()[&'i'].offsets, Vec2::ZERO);
    assert_eq!(descriptor.characters()[&'g'].x_advance, None);
    assert_eq!(descriptor.characters()[&'g'].offsets, Vec2::new(1.0, -2.0));
    assert_eq!(descriptor.kernings()[&('A', 'V')], -1.0);
}

#[tokio::test]
async fn read_font_descriptor_reads_metrics_with_some() {
    let descriptor = read_descriptor(
        r#"(
            image: "font.png",
            layout: Automatic("AV"),
            line_height: Some(13),
            baseline: Some(10),
            x_advance: Some(6),
            characters: { 'A': (x_advance: Some(3)) },
        )"#,
    )
    .await
    .unwrap();

    assert_eq!(descriptor.line_height(), Some(13));
    assert_eq!(descriptor.baseline(), Some(10));
    assert_eq!(descriptor.x_advance(), Some(6.0));
    assert_eq!(descriptor.characters()[&'A'].x_advance, Some(3.0));
}

#[tokio::test]
async fn read_font_descriptor_defaults_missing_metrics() {
    let descriptor = read_descriptor(r#"(image: "font.png", layout: Automatic("AV"))"#)
        .await
        .unwrap();

    assert_eq!(descriptor.line_height(), None);
    assert_eq!(descriptor.baseline(), None);
    assert_eq!(descriptor.x_advance(), None);
    assert!(descriptor.characters().is_empty());
    assert!(descriptor.kernings().is_empty());
}

/// Converts the descriptor in `ron` for a 40x10 image.
async fn character_map(ron: &str) -> Result<HashMap<char, ImageFontCharacter>, ImageFontLoadError> {
    let descriptor = read_descriptor(ron).await?;
    descriptor_to_character_map_and_layout(descriptor, UVec2::new(40, 10))
        .map(|(character_map, _)| character_map)
}

#[tokio::test]
async fn descriptor_metrics_are_applied_to_characters() {
    let character_map = character_map(
        r#"(
            image: "font.png",
            layout: Automatic("AVgi"),
            x_advance: 6,
            characters: {
                'i': (x_advance: 3),
                'g': (offsets: (1, -2)),
            },
            kernings: {
                ('A', 'V'): -1.5,
                ('A', 'g'): 2,
            },
        )"#,
    )
    .await
    .unwrap();

    let char_a = &character_map[&'A'];
    assert_eq!(char_a.x_advance, Some(6.0));
    assert_eq!(char_a.offsets, Vec2::ZERO);
    assert_eq!(char_a.kernings.len(), 2);
    assert_eq!(char_a.kernings[&'V'], -1.5);
    assert_eq!(char_a.kernings[&'g'], 2.0);

    let char_v = &character_map[&'V'];
    assert_eq!(char_v.x_advance, Some(6.0));
    assert!(char_v.kernings.is_empty());

    let char_g = &character_map[&'g'];
    assert_eq!(char_g.x_advance, Some(6.0));
    assert_eq!(char_g.offsets, Vec2::new(1.0, -2.0));

    let char_i = &character_map[&'i'];
    assert_eq!(char_i.x_advance, Some(3.0));
    assert_eq!(char_i.offsets, Vec2::ZERO);
}

#[tokio::test]
async fn characters_without_any_advance_use_their_glyph_width() {
    let character_map = character_map(
        r#"(
            image: "font.png",
            layout: Automatic("AV"),
            characters: { 'A': (offsets: (0, 1)) },
        )"#,
    )
    .await
    .unwrap();

    assert_eq!(character_map[&'A'].x_advance, None);
    assert_eq!(character_map[&'V'].x_advance, None);
}

#[tokio::test]
async fn descriptor_metrics_reject_characters_not_in_the_layout() {
    for ron in [
        r#"(image: "font.png", layout: Automatic("AV"), characters: { 'X': (x_advance: 1) })"#,
        r#"(image: "font.png", layout: Automatic("AV"), kernings: { ('X', 'V'): 1 })"#,
        r#"(image: "font.png", layout: Automatic("AV"), kernings: { ('A', 'X'): 1 })"#,
    ] {
        let result = character_map(ron).await;

        assert!(
            matches!(
                result,
                Err(ImageFontLoadError::DescriptorValidationError(
                    ImageFontDescriptorValidationError::UnknownCharacter { character: 'X' }
                ))
            ),
            "{ron}: {result:?}"
        );
    }
}

#[test]
fn font_metrics_are_loaded_from_ron() {
    let (mut app, handle): (bevy_app::App, bevy_asset::Handle<ImageFont>) =
        initialize_app_with_font("tests/metrics.image_font.ron");

    wait_until_loaded(&mut app, &handle);

    let fonts = app.world().resource::<bevy_asset::Assets<ImageFont>>();
    let font = fonts.get(&handle).expect("the font is loaded");
    assert_eq!(font.line_height, Some(13));
    assert_eq!(font.baseline, Some(10));
    assert_eq!(font.atlas_character_map[&'A'].x_advance, Some(6.0));
    assert_eq!(font.atlas_character_map[&'A'].kernings[&'V'], -1.0);
    assert_eq!(font.atlas_character_map[&'i'].x_advance, Some(3.0));
    assert_eq!(font.atlas_character_map[&'g'].offsets, Vec2::new(0.0, -2.0));
}

#[test]
fn loader_settings_without_fields_use_the_defaults() {
    let settings: ImageFontLoaderSettings = ron::from_str("()").unwrap();

    assert_eq!(
        settings.image_sampler,
        ImageSampler::Descriptor(ImageSamplerDescriptor::nearest())
    );
    assert_eq!(settings.fallback_character, None);
    #[cfg(feature = "bmf_charsets")]
    {
        assert_eq!(settings.bmf_ansi_code_page, 1252);
        assert_eq!(settings.bmf_oem_code_page, 437);
    }
}

#[cfg(feature = "bmf_charsets")]
#[test]
fn loader_settings_with_only_a_code_page_use_the_default_image_sampler() {
    let settings: ImageFontLoaderSettings = ron::from_str("(bmf_ansi_code_page: 1251)").unwrap();

    assert_eq!(
        settings.image_sampler,
        ImageSampler::Descriptor(ImageSamplerDescriptor::nearest())
    );
    assert_eq!(settings.bmf_ansi_code_page, 1251);
    assert_eq!(settings.bmf_oem_code_page, 437);
}

#[tokio::test]
async fn read_font_descriptor_reads_the_fallback_character() {
    let descriptor = read_descriptor(
        r#"(image: "font.png", layout: Automatic("AV?"), fallback_character: '?')"#,
    )
    .await
    .unwrap();

    assert_eq!(descriptor.fallback_character(), Some('?'));
}

#[tokio::test]
async fn read_font_descriptor_defaults_to_no_fallback_character() {
    let descriptor = read_descriptor(r#"(image: "font.png", layout: Automatic("AV"))"#)
        .await
        .unwrap();

    assert_eq!(descriptor.fallback_character(), None);
}

/// Loads `path` with `fallback_character` in the loader settings and returns
/// the loaded font's fallback character.
fn loaded_fallback_character(path: &str, fallback_character: Option<char>) -> Option<char> {
    let (mut app, handle): (bevy_app::App, bevy_asset::Handle<ImageFont>) =
        initialize_app_with_font_and_settings(path, move |settings| {
            settings.fallback_character = fallback_character;
        });

    wait_until_loaded(&mut app, &handle);

    app.world()
        .resource::<bevy_asset::Assets<ImageFont>>()
        .get(&handle)
        .expect("the font is loaded")
        .fallback_character
}

#[test]
fn fallback_character_is_loaded_from_ron() {
    assert_eq!(
        loaded_fallback_character("tests/fallback.image_font.ron", None),
        Some('?')
    );
}

#[test]
fn fallback_character_from_loader_settings_overrides_the_ron_fallback_character() {
    assert_eq!(
        loaded_fallback_character("tests/fallback.image_font.ron", Some('#')),
        Some('#')
    );
    assert_eq!(
        loaded_fallback_character("example_font.image_font.ron", Some('#')),
        Some('#')
    );
}

#[test]
fn fallback_character_the_font_has_no_glyph_for_fails_to_load() {
    let (mut app, handle): (bevy_app::App, bevy_asset::Handle<ImageFont>) =
        initialize_app_with_font_and_settings("example_font.image_font.ron", |settings| {
            settings.fallback_character = Some('\u{E000}');
        });

    let error = wait_until_failed(&mut app, &handle);

    let bevy_asset::AssetLoadError::AssetLoaderError(ref loader_error) = error else {
        panic!("expected a loader error, got {error}");
    };
    let load_error = loader_error
        .error()
        .downcast_ref::<ImageFontLoadError>()
        .expect("the loader error is an ImageFontLoadError");
    assert!(
        matches!(
            *load_error,
            ImageFontLoadError::UnknownFallbackCharacter('\u{E000}')
        ),
        "{load_error:?}"
    );
}

#[test]
fn image_sampler_from_meta_file_is_given_to_the_font_and_its_texture() {
    let (mut app, handle): (bevy_app::App, bevy_asset::Handle<ImageFont>) =
        initialize_app_with_font("example_font_linear.image_font.ron");

    wait_until_loaded(&mut app, &handle);

    let world = app.world();
    let font = world
        .resource::<bevy_asset::Assets<ImageFont>>()
        .get(&handle)
        .expect("the font is loaded");
    assert_eq!(font.image_sampler, ImageSampler::linear());
    let texture = world
        .resource::<bevy_asset::Assets<Image>>()
        .get(&font.textures[0])
        .expect("the texture is loaded");
    assert_eq!(texture.sampler, ImageSampler::linear());
}

#[tokio::test]
async fn read_font_descriptor_reads_padding_and_spacing() {
    let descriptor = read_descriptor(
        r#"(image: "font.png", layout: Automatic("AV"), padding: (1, 2), spacing: Some(3))"#,
    )
    .await
    .unwrap();

    assert_eq!(
        descriptor.padding(),
        Some(GridPadding {
            left: 2,
            top: 1,
            right: 2,
            bottom: 1
        })
    );
    assert_eq!(descriptor.spacing(), Some(GridSpacing { x: 3, y: 3 }));
}

#[tokio::test]
async fn read_font_descriptor_defaults_to_no_padding_or_spacing() {
    let descriptor = read_descriptor(r#"(image: "font.png", layout: Automatic("AV"))"#)
        .await
        .unwrap();

    assert_eq!(descriptor.padding(), None);
    assert_eq!(descriptor.spacing(), None);
}

#[tokio::test]
async fn padding_or_spacing_on_a_manual_layout_is_an_error() {
    for grid in ["padding: 1", "spacing: 1", "padding: 0"] {
        let result = read_descriptor(&format!(
            r#"(image: "font.png", layout: Manual({{ 'A': URect(min: (0, 0), max: (1, 1)) }}), {grid})"#
        ))
        .await;

        assert!(
            matches!(
                result,
                Err(ImageFontLoadError::DescriptorValidationError(
                    ImageFontDescriptorValidationError::GridOnManualLayout
                ))
            ),
            "{grid}: {result:?}"
        );
    }
}

#[tokio::test]
async fn descriptor_padding_and_spacing_place_the_glyphs() {
    // A 40x10 image: 1 pixel of padding, 2 cells of 18x8 and 2 pixels between
    // them.
    let descriptor = read_descriptor(
        r#"(image: "font.png", layout: Automatic("AV"), padding: 1, spacing: (2, 0))"#,
    )
    .await
    .unwrap();

    let (character_map, layout) =
        descriptor_to_character_map_and_layout(descriptor, UVec2::new(40, 10)).unwrap();

    assert_eq!(
        layout.textures[character_map[&'A'].character_index],
        URect::new(1, 1, 19, 9)
    );
    assert_eq!(
        layout.textures[character_map[&'V'].character_index],
        URect::new(21, 1, 39, 9)
    );
}

#[tokio::test]
async fn descriptor_spacing_makes_manual_monospace_coords_cells() {
    let descriptor = read_descriptor(
        r#"(
            image: "font.png",
            layout: ManualMonospace(size: (4, 8), coords: { 'A': (0, 0), 'V': (1, 0) }),
            spacing: 2,
        )"#,
    )
    .await
    .unwrap();

    let (character_map, layout) =
        descriptor_to_character_map_and_layout(descriptor, UVec2::new(40, 10)).unwrap();

    assert_eq!(
        layout.textures[character_map[&'V'].character_index],
        URect::new(6, 0, 10, 8)
    );
}

#[tokio::test]
async fn read_font_descriptor_reads_ligatures_and_forms() {
    let descriptor = read_descriptor(
        r#"(
            image: "font.png",
            layout: Automatic("fiFab"),
            ligatures: { "fi": 'F' },
            forms: {
                'a': (isolated: 'a', initial: Some('b'), final: 'F'),
            },
        )"#,
    )
    .await
    .unwrap();

    assert_eq!(descriptor.ligatures()["fi"], 'F');
    assert_eq!(
        descriptor.forms()[&'a'],
        ImageFontForms::new(Some('a'), Some('b'), None, Some('F'))
    );
}

#[tokio::test]
async fn read_font_descriptor_defaults_to_no_ligatures_or_forms() {
    let descriptor = read_descriptor(r#"(image: "font.png", layout: Automatic("AV"))"#)
        .await
        .unwrap();

    assert!(descriptor.ligatures().is_empty());
    assert!(descriptor.forms().is_empty());
}

#[tokio::test]
async fn an_empty_ligature_is_an_error() {
    let result =
        read_descriptor(r#"(image: "font.png", layout: Automatic("AV"), ligatures: { "": 'A' })"#)
            .await;

    assert!(
        matches!(
            result,
            Err(ImageFontLoadError::DescriptorValidationError(
                ImageFontDescriptorValidationError::EmptyLigature
            ))
        ),
        "{result:?}"
    );
}

#[test]
fn ligature_and_form_glyphs_must_be_in_the_layout() {
    let atlas_character_map: HashMap<_, _> = ['a', 'b']
        .into_iter()
        .map(|character| (character, ImageFontCharacter::default()))
        .collect();
    let ligature = |glyph| HashMap::from([(String::from("ab"), glyph)]);
    let forms = |glyph| HashMap::from([('a', ImageFontForms::new(None, None, None, Some(glyph)))]);
    let unknown_character = |result| {
        matches!(
            result,
            Err(ImageFontDescriptorValidationError::UnknownCharacter { character: 'X' })
        )
    };

    assert!(check_contextual_glyphs(&atlas_character_map, &ligature('b'), &forms('b')).is_ok());
    assert!(unknown_character(check_contextual_glyphs(
        &atlas_character_map,
        &ligature('X'),
        &forms('b')
    )));
    assert!(unknown_character(check_contextual_glyphs(
        &atlas_character_map,
        &ligature('b'),
        &forms('X')
    )));
}

#[test]
fn ligatures_and_forms_are_loaded_from_ron() {
    let (mut app, handle): (bevy_app::App, bevy_asset::Handle<ImageFont>) =
        initialize_app_with_font("tests/contextual.image_font.ron");

    wait_until_loaded(&mut app, &handle);

    let font = app
        .world()
        .resource::<bevy_asset::Assets<ImageFont>>()
        .get(&handle)
        .expect("the font is loaded");
    assert_eq!(
        font.ligatures,
        HashMap::from([(String::from("fi"), '|'), (String::from("<-"), '{')])
    );
    assert_eq!(
        font.forms,
        HashMap::from([('a', ImageFontForms::new(None, Some('A'), None, Some('Z')))])
    );
}

#[test]
fn a_form_glyph_the_font_has_no_glyph_for_fails_to_load() {
    let (mut app, handle): (bevy_app::App, bevy_asset::Handle<ImageFont>) =
        initialize_app_with_font("tests/contextual_unknown_glyph.image_font.ron");

    let error = wait_until_failed(&mut app, &handle);

    let bevy_asset::AssetLoadError::AssetLoaderError(ref loader_error) = error else {
        panic!("expected a loader error, got {error}");
    };
    let load_error = loader_error
        .error()
        .downcast_ref::<ImageFontLoadError>()
        .expect("the loader error is an ImageFontLoadError");
    assert!(
        matches!(
            *load_error,
            ImageFontLoadError::DescriptorValidationError(
                ImageFontDescriptorValidationError::UnknownCharacter {
                    character: '\u{E000}'
                }
            )
        ),
        "{load_error:?}"
    );
}
