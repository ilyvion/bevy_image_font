use bevy::color::palettes::css;
use bevy_color::Color;
use float_eq::assert_float_eq;

use super::*;
use crate::tests::utils::{
    COMPARISON_TOLERANCE, MONOSPACE_FONT_WIDTH, VARIABLE_WIDTH_FONT_CHARACTER_WIDTHS,
    VARIABLE_WIDTH_FONT_HEIGHT,
};

/// Creates a [`RenderContextTester`] that applies per-character offsets.
fn tester(app: &App, handle: Handle<ImageFont>) -> RenderContextTester<'_> {
    let mut tester = RenderContextTester::new(app, handle);
    tester.render_config.offset_characters = true;
    tester
}

#[test]
#[expect(
    clippy::cast_precision_loss,
    reason = "the magnitude of the numbers we're working on here are too small to lose \
        anything"
)]
fn scale() {
    let (app, handle) = initialize_app_with_loaded_example_font(ExampleFont::Monospace);
    let render_context_tester = tester(&app, handle);

    render_context_tester.modify_and_then_test_with(
        |tester| {
            tester.image_font_text.font_height = Some(100.0);
        },
        |render_context| {
            let render_context = render_context.unwrap();

            // Verify scale for valid font height
            let scale = render_context.scale();
            assert_float_eq!(
                scale,
                100.0 / render_context.max_height() as f32,
                abs <= COMPARISON_TOLERANCE
            );
        },
    );

    render_context_tester.modify_and_then_test_with(
        |tester| {
            tester.image_font_text.font_height = None;
        },
        |render_context| {
            let render_context = render_context.unwrap();

            // Verify scale defaults to 1.0 for no font height
            let scale = render_context.scale();
            assert_float_eq!(scale, 1.0, abs <= COMPARISON_TOLERANCE);
        },
    );
}

#[test]
#[expect(
    clippy::cast_precision_loss,
    reason = "the magnitude of the numbers we're working on here are too small to lose \
        anything"
)]
fn extreme_scale_works() {
    let (app, handle) = initialize_app_with_loaded_example_font(ExampleFont::Monospace);
    let render_context_tester = tester(&app, handle);

    render_context_tester.modify_and_then_test_with(
        |tester| {
            // Very small height
            tester.image_font_text.font_height = Some(1e-6);
        },
        |render_context| {
            let render_context = render_context.unwrap();
            let scale = render_context.scale();
            assert_float_eq!(
                scale,
                1e-6 / MONOSPACE_FONT_HEIGHT as f32,
                abs <= COMPARISON_TOLERANCE
            );
        },
    );

    render_context_tester.modify_and_then_test_with(
        |tester| {
            // Very large height
            tester.image_font_text.font_height = Some(1e6);
        },
        |render_context| {
            let render_context = render_context.unwrap();
            let scale = render_context.scale();
            assert_float_eq!(
                scale,
                1e6 / MONOSPACE_FONT_HEIGHT as f32,
                abs <= COMPARISON_TOLERANCE
            );
        },
    );
}

#[test]
#[expect(
    clippy::cast_precision_loss,
    reason = "the magnitude of the numbers we're working on here are too small to lose \
        anything"
)]
fn text_width() {
    let (app, handle) = initialize_app_with_loaded_example_font(ExampleFont::Monospace);
    let render_context_tester = tester(&app, handle);

    render_context_tester.test_with_defaults(|render_context| {
        let width = render_context.text_width();

        // Verify the total width is computed correctly
        assert_float_eq!(
            width,
            render_context.filtered_chars().count() as f32 * MONOSPACE_FONT_WIDTH as f32,
            abs <= COMPARISON_TOLERANCE
        );
    });
}

#[test]
fn text_width_is_computed_once() {
    let (app, handle) = initialize_app_with_loaded_example_font(ExampleFont::Monospace);
    let render_context_tester = tester(&app, handle);

    render_context_tester.test_with_defaults(|render_context| {
        assert!(render_context.text_width.0.get().is_none());
        let width = render_context.text_width();
        assert_eq!(render_context.text_width.0.get(), Some(width));
    });

    render_context_tester.test_with_defaults(|render_context| {
        let character = render_context.filtered_chars().next().unwrap();
        let computed_transform = render_context.transform(0, &mut 0.0, character, None);

        let sentinel = render_context.text_width() + 1000.0;
        render_context.text_width.0.set(Some(sentinel));
        assert_float_eq!(
            render_context.text_width(),
            sentinel,
            abs <= COMPARISON_TOLERANCE
        );

        let cached_transform = render_context.transform(0, &mut 0.0, character, None);
        assert_ne!(
            computed_transform.translation, cached_transform.translation,
            "transform() must lay out glyphs using the cached text width"
        );
    });
}

#[test]
#[expect(
    clippy::cast_precision_loss,
    reason = "the magnitude of the numbers we're working on here are too small to lose \
        anything"
)]
fn character_dimensions() {
    let (app, handle) = initialize_app_with_loaded_example_font(ExampleFont::Monospace);
    let render_context_tester = tester(&app, handle);

    render_context_tester.test_with_defaults(|render_context| {
        let (width, height) = render_context.character_dimensions('A');

        // Verify width and height are valid
        assert_float_eq!(
            width,
            MONOSPACE_FONT_WIDTH as f32,
            abs <= COMPARISON_TOLERANCE
        );
        assert_float_eq!(
            height,
            MONOSPACE_FONT_HEIGHT as f32,
            abs <= COMPARISON_TOLERANCE
        );
    });
}

#[test]
#[expect(
    clippy::cast_precision_loss,
    reason = "the magnitude of the numbers we're working on here are too small to lose \
        anything"
)]
fn character_dimensions_exclude_letter_spacing() {
    let (app, handle) = initialize_app_with_loaded_example_font(ExampleFont::Monospace);
    let render_context_tester = tester(&app, handle);

    render_context_tester.modify_and_then_test_with(
        |tester| tester.render_config.letter_spacing = 4.0,
        |render_context| {
            let (width, _) = render_context.unwrap().character_dimensions('A');
            assert_float_eq!(
                width,
                MONOSPACE_FONT_WIDTH as f32,
                abs <= COMPARISON_TOLERANCE
            );
        },
    );
}

#[test]
#[expect(
    clippy::cast_precision_loss,
    reason = "the magnitude of the numbers we're working on here are too small to lose \
        anything"
)]
fn letter_spacing_does_not_shift_glyphs_from_their_pen_position() {
    let (app, handle) = initialize_app_with_loaded_example_font(ExampleFont::Monospace);
    let render_context_tester = tester(&app, handle);
    let glyph_width = MONOSPACE_FONT_WIDTH as f32;

    render_context_tester.modify_and_then_test_with(
        |tester| {
            tester.image_font_text.text = String::from("AAA");
            tester.render_config.text_anchor = bevy_sprite::Anchor::TOP_LEFT;
            tester.render_config.letter_spacing = 4.0;
        },
        |render_context| {
            let render_context = render_context.unwrap();

            let mut x_pos = 0.0;
            for _ in 0..3 {
                let pen_position = x_pos;
                let transform = render_context.transform(0, &mut x_pos, 'A', Some('A'));
                assert_float_eq!(
                    transform.translation.x - glyph_width / 2.0,
                    pen_position,
                    abs <= COMPARISON_TOLERANCE
                );
            }
        },
    );
}

#[test]
#[expect(
    clippy::cast_precision_loss,
    reason = "the magnitude of the numbers we're working on here are too small to lose \
        anything"
)]
fn test_mixed_character_widths() {
    let (app, handle) = initialize_app_with_loaded_example_font(ExampleFont::VariableWidth);
    let render_context_tester = tester(&app, handle);

    render_context_tester.modify_and_then_test_with(
        |tester| {
            tester.image_font_text.text = String::from("IIMMII");
        },
        |render_context| {
            let render_context = render_context.unwrap();

            // Calculate total width
            let total_width = render_context.text_width();
            assert_float_eq!(
                total_width,
                4. * VARIABLE_WIDTH_FONT_CHARACTER_WIDTHS[&'I'] as f32
                    + 2. * VARIABLE_WIDTH_FONT_CHARACTER_WIDTHS[&'M'] as f32,
                abs <= COMPARISON_TOLERANCE
            );

            // Verify individual dimensions
            for character in render_context.filtered_chars() {
                let (width, height) = render_context.character_dimensions(character);
                assert_float_eq!(
                    width,
                    VARIABLE_WIDTH_FONT_CHARACTER_WIDTHS[&character] as f32,
                    abs <= COMPARISON_TOLERANCE
                );
                assert_float_eq!(
                    height,
                    VARIABLE_WIDTH_FONT_HEIGHT as f32,
                    abs <= COMPARISON_TOLERANCE
                );
            }
        },
    );
}

#[test]
fn anchor_offsets() {
    use crate::render_context::anchors::AnchorExt as _;

    let (app, handle) = initialize_app_with_loaded_example_font(ExampleFont::Monospace);
    let render_context_tester = tester(&app, handle);

    render_context_tester.test_with_defaults(|render_context| {
        let offsets = render_context.anchor_offsets();

        // Verify the offsets match expected values
        assert_eq!(
            offsets,
            render_context
                .render_config()
                .text_anchor
                .to_anchor_offsets(true)
        );
    });
}

#[test]
#[expect(
    clippy::cast_precision_loss,
    reason = "the magnitude of the numbers we're working on here are too small to lose \
        anything"
)]
fn transform() {
    let (app, handle) = initialize_app_with_loaded_example_font(ExampleFont::Monospace);
    let render_context_tester = tester(&app, handle);

    render_context_tester.test_with_defaults(|render_context| {
        let mut x_pos = 0.0;
        let transform = render_context.transform(
            0,
            &mut x_pos,
            render_context.filtered_chars().next().unwrap(),
            Some(render_context.filtered_chars().next().unwrap()),
        );

        // Verify the transform is calculated correctly
        assert_float_eq!(transform.translation.x, -7.5, abs <= COMPARISON_TOLERANCE);
        assert_float_eq!(transform.scale.x, 1.0, abs <= COMPARISON_TOLERANCE);

        // Verify x_pos is updated
        assert_float_eq!(
            x_pos,
            MONOSPACE_FONT_WIDTH as f32,
            abs <= COMPARISON_TOLERANCE
        );
    });
}

#[test]
fn sprite_transform_snaps_glyph_edges_to_whole_units() {
    let (app, handle) = initialize_app_with_loaded_example_font(ExampleFont::Monospace);
    let render_context_tester = tester(&app, handle);

    render_context_tester.modify_and_then_test_with(
        |tester| {
            // An odd number of glyphs centered on the origin puts glyph edges on half
            // units.
            tester.image_font_text.text = String::from("Tes");
        },
        |render_context| {
            let render_context = render_context.unwrap();
            let first_char = render_context.filtered_chars().next().unwrap();

            let unsnapped = render_context.transform(0, &mut 0.0, first_char, None);
            assert_float_eq!(unsnapped.translation.x, -5.0, abs <= COMPARISON_TOLERANCE);

            let mut x_pos = 0.0;
            let snapped = render_context.sprite_transform(0, &mut x_pos, first_char, None);

            // Left edge -7.5 snaps to -8.
            assert_float_eq!(snapped.translation.x, -5.5, abs <= COMPARISON_TOLERANCE);
            assert_float_eq!(snapped.translation.y, 0.0, abs <= COMPARISON_TOLERANCE);
            // Snapping only moves the glyph; the next glyph's position is unaffected.
            #[expect(
                clippy::cast_precision_loss,
                reason = "the magnitude of the numbers we're working on here are too small to \
                    lose anything"
            )]
            let expected_x_pos = MONOSPACE_FONT_WIDTH as f32;
            assert_float_eq!(x_pos, expected_x_pos, abs <= COMPARISON_TOLERANCE);
        },
    );
}

#[test]
fn glyph_sprite_draws_the_character_in_the_text_color() {
    let (app, handle) = initialize_app_with_loaded_example_font(ExampleFont::Monospace);
    let mut render_context_tester = tester(&app, handle);
    render_context_tester.render_config.color = css::AZURE.into();

    render_context_tester.test_with_defaults(|render_context| {
        let first_char = render_context.filtered_chars().next().unwrap();
        let image_font_character = &render_context.image_font.atlas_character_map[&first_char];

        let sprite = render_context.glyph_sprite(first_char);

        let texture_atlas = sprite.texture_atlas.unwrap();
        assert_eq!(texture_atlas.index, image_font_character.character_index);
        assert_eq!(
            texture_atlas.layout,
            render_context.image_font.atlas_layouts[image_font_character.page_index]
        );
        assert_eq!(
            sprite.image,
            render_context.image_font.textures[image_font_character.page_index]
        );
        assert_eq!(sprite.color, Color::from(css::AZURE));
    });
}

#[test]
fn font_without_outline_has_no_outline_sprite() {
    let (app, handle) = initialize_app_with_loaded_example_font(ExampleFont::Monospace);
    let mut render_context_tester = tester(&app, handle);
    render_context_tester.render_config.outline_color = Some(css::RED.into());

    render_context_tester.test_with_defaults(|render_context| {
        let first_char = render_context.filtered_chars().next().unwrap();
        let image_font_character = &render_context.image_font.atlas_character_map[&first_char];

        assert!(render_context.outline_sprite(first_char).is_none());
        assert_eq!(
            render_context.glyph_sprite(first_char).image,
            render_context.image_font.textures[image_font_character.page_index]
        );
    });
}

#[test]
fn empty_text_has_no_width() {
    let (app, handle) = initialize_app_with_loaded_example_font(ExampleFont::Monospace);
    let render_context_tester = tester(&app, handle);

    render_context_tester.modify_and_then_test_with(
        |tester| {
            tester.image_font_text.text = String::new();
        },
        |render_context| {
            let render_context = render_context.unwrap();

            assert_float_eq!(
                render_context.text_width(),
                0.0,
                abs <= COMPARISON_TOLERANCE
            );
        },
    );
}

#[test]
#[expect(
    clippy::cast_precision_loss,
    reason = "the magnitude of the numbers we're working on here are too small to lose \
        anything"
)]
fn large_text_block() {
    let (app, handle) = initialize_app_with_loaded_example_font(ExampleFont::Monospace);
    let render_context_tester = tester(&app, handle);

    render_context_tester.modify_and_then_test_with(
        |tester| {
            tester.image_font_text.text = "A".repeat(10_000); // Large text
        },
        |render_context| {
            let render_context = render_context.unwrap();

            // Verify width scales linearly with text length
            let width = render_context.text_width();
            assert_float_eq!(
                width,
                10_000.0 * MONOSPACE_FONT_WIDTH as f32,
                abs <= COMPARISON_TOLERANCE
            );
        },
    );
}

/// Right-anchored text in a font whose advances are narrower than its glyph
/// cells ends at the anchor, however long the text is ([#29]).
///
/// [#29]: https://github.com/ilyvion/bevy_image_font/issues/29
#[test]
fn right_anchored_text_ends_at_the_anchor_when_advances_are_narrower_than_glyphs() {
    use bevy::prelude::default;
    use bevy_math::UVec2;
    use bevy_sprite::Anchor;

    use crate::ImageFontCharacter;

    const GLYPH_WIDTH: f32 = 32.0;
    const TEXT: &str = "53,920,3511231";

    let (mut app, _) = initialize_app_with_loaded_example_font(ExampleFont::Monospace);

    let layout = app
        .world_mut()
        .resource_mut::<Assets<TextureAtlasLayout>>()
        .add(TextureAtlasLayout::from_grid(
            UVec2::splat(32),
            15,
            1,
            None,
            Some(UVec2::new(0, 288)),
        ));
    let mut font = ImageFont {
        atlas_layouts: vec![layout],
        ..default()
    };
    for (character_index, character) in "0123456789/.sx,".chars().enumerate() {
        let x_advance = if character_index <= 9 {
            24.0
        } else {
            [16.0, 8.0, 20.0, 21.0, 8.0][character_index - 10]
        };
        let offsets = if matches!(character, ',' | '.') {
            Vec2::new(0.0, -6.0)
        } else {
            Vec2::ZERO
        };
        font.atlas_character_map.insert(
            character,
            ImageFontCharacter {
                character_index,
                x_advance: Some(x_advance),
                offsets,
                ..default()
            },
        );
    }
    let handle = app
        .world_mut()
        .resource_mut::<Assets<ImageFont>>()
        .add(font);

    let mut render_context_tester = tester(&app, handle);
    render_context_tester.render_config.text_anchor = Anchor::CENTER_RIGHT;

    for length in 1..=TEXT.len() {
        let text = &TEXT[..length];
        render_context_tester.modify_and_then_test_with(
            |tester| tester.image_font_text.text = String::from(text),
            |render_context| {
                let render_context = render_context.unwrap();

                let mut x_pos = 0.0;
                let mut characters = text.chars().peekable();
                let mut last_glyph_left_edge = 0.0;
                while let Some(character) = characters.next() {
                    let transform = render_context.transform(
                        0,
                        &mut x_pos,
                        character,
                        characters.peek().copied(),
                    );
                    last_glyph_left_edge = transform.translation.x - GLYPH_WIDTH / 2.0;
                }

                let last_character = text.chars().last().unwrap();
                let last_advance = render_context.character_advance(last_character, None);
                assert_float_eq!(
                    last_glyph_left_edge + last_advance,
                    0.0,
                    abs <= COMPARISON_TOLERANCE,
                    "{text}"
                );
            },
        );
    }
}

#[cfg(feature = "bmf")]
mod bmfont {
    use bevy_sprite::Anchor;

    use super::*;

    /// Creates a [`RenderContextTester`] for `text` in
    /// [`ExampleFont::BmFont`] that applies per-character offsets.
    fn tester<'app>(
        app: &'app App,
        handle: Handle<ImageFont>,
        text: &str,
    ) -> RenderContextTester<'app> {
        let mut tester = super::super::bmfont::tester(app, handle, text);
        tester.render_config.offset_characters = true;
        tester
    }

    #[test]
    fn scale_is_relative_to_line_height() {
        let (app, handle) = initialize_app_with_loaded_example_font(ExampleFont::BmFont);

        // "aaa" has no glyph as tall as the "g" in "Ag".
        for text in ["aaa", "Ag"] {
            tester(&app, handle.clone(), text).modify_and_then_test_with(
                |tester| tester.image_font_text.font_height = Some(72.0),
                |render_context| {
                    let render_context = render_context.unwrap();
                    assert_float_eq!(render_context.scale(), 2.0, abs <= COMPARISON_TOLERANCE);
                },
            );
        }
    }

    #[test]
    fn text_width_sums_advances_and_kerning() {
        let (app, handle) = initialize_app_with_loaded_example_font(ExampleFont::BmFont);

        tester(&app, handle, "AV").test_with_defaults(|render_context| {
            // A advance 21, kerning -2, V advance 21.
            assert_float_eq!(
                render_context.text_width(),
                40.0,
                abs <= COMPARISON_TOLERANCE
            );
        });
    }

    #[test]
    fn advances_and_kerning_scale_with_font_height() {
        let (app, handle) = initialize_app_with_loaded_example_font(ExampleFont::BmFont);

        tester(&app, handle, "AV").modify_and_then_test_with(
            |tester| {
                tester.image_font_text.font_height = Some(72.0);
                tester.render_config.apply_scaling = true;
            },
            |render_context| {
                let render_context = render_context.unwrap();

                let mut x_pos = 0.0;
                render_context.transform(0, &mut x_pos, 'A', Some('V'));
                assert_float_eq!(x_pos, 38.0, abs <= COMPARISON_TOLERANCE);

                assert_float_eq!(
                    render_context.text_width(),
                    80.0,
                    abs <= COMPARISON_TOLERANCE
                );
            },
        );
    }

    #[test]
    fn letter_spacing_is_added_to_advances() {
        let (app, handle) = initialize_app_with_loaded_example_font(ExampleFont::BmFont);

        tester(&app, handle, "AV").modify_and_then_test_with(
            |tester| tester.render_config.letter_spacing = 2.0,
            |render_context| {
                let render_context = render_context.unwrap();

                let mut x_pos = 0.0;
                render_context.transform(0, &mut x_pos, 'A', Some('V'));
                assert_float_eq!(x_pos, 21.0, abs <= COMPARISON_TOLERANCE);

                assert_float_eq!(
                    render_context.text_width(),
                    44.0,
                    abs <= COMPARISON_TOLERANCE
                );
            },
        );
    }

    #[test]
    fn text_width_is_the_width_of_the_widest_line() {
        let (app, handle) = initialize_app_with_loaded_example_font(ExampleFont::BmFont);

        // A advance 21, kerning -2, V advance 21.
        for text in ["AV\nA", "A\nAV", "A\nV\nA"] {
            let expected = if text.contains("AV") { 40.0 } else { 21.0 };
            tester(&app, handle.clone(), text).test_with_defaults(|render_context| {
                assert_float_eq!(
                    render_context.text_width(),
                    expected,
                    abs <= COMPARISON_TOLERANCE
                );
            });
        }
    }

    #[test]
    fn anchor_positions_the_block_of_lines() {
        let (app, handle) = initialize_app_with_loaded_example_font(ExampleFont::BmFont);

        // The two lines span 72 pixels; A is 23 tall with a y offset of 6.
        for (anchor, first_line_top) in [
            (Anchor::BOTTOM_LEFT, 72.0),
            (Anchor::CENTER_LEFT, 36.0),
            (Anchor::TOP_LEFT, 0.0),
        ] {
            tester(&app, handle.clone(), "A\nA").modify_and_then_test_with(
                |tester| tester.render_config.text_anchor = anchor,
                |render_context| {
                    let render_context = render_context.unwrap();

                    for line_index in 0..2 {
                        let mut x_pos = 0.0;
                        let transform = render_context.transform(line_index, &mut x_pos, 'A', None);

                        #[expect(clippy::cast_precision_loss, reason = "the line index is tiny")]
                        let line_top = first_line_top - line_index as f32 * 36.0;
                        assert_float_eq!(
                            transform.translation.y + 23.0 / 2.0,
                            line_top - 6.0,
                            abs <= COMPARISON_TOLERANCE
                        );
                        assert_float_eq!(x_pos, 21.0, abs <= COMPARISON_TOLERANCE);
                    }
                },
            );
        }
    }

    #[test]
    fn line_spacing_scales_with_font_height() {
        let (app, handle) = initialize_app_with_loaded_example_font(ExampleFont::BmFont);

        tester(&app, handle, "A\nA").modify_and_then_test_with(
            |tester| {
                tester.image_font_text.font_height = Some(72.0);
                tester.render_config.apply_scaling = true;
                tester.render_config.text_anchor = Anchor::TOP_LEFT;
            },
            |render_context| {
                let render_context = render_context.unwrap();

                let first = render_context.transform(0, &mut 0.0, 'A', None);
                let second = render_context.transform(1, &mut 0.0, 'A', None);

                assert_float_eq!(
                    first.translation.y - second.translation.y,
                    72.0,
                    abs <= COMPARISON_TOLERANCE
                );
            },
        );
    }

    #[test]
    fn glyph_top_is_line_top_minus_y_offset() {
        let (app, handle) = initialize_app_with_loaded_example_font(ExampleFont::BmFont);

        tester(&app, handle, "A").modify_and_then_test_with(
            |tester| tester.render_config.text_anchor = Anchor::BOTTOM_LEFT,
            |render_context| {
                let render_context = render_context.unwrap();

                let transform = render_context.transform(0, &mut 0.0, 'A', None);

                // The line spans 0..36 above the anchor; A is 23 tall with a
                // y offset of 6, so its top is at 30.
                assert_float_eq!(
                    transform.translation.y + 23.0 / 2.0,
                    30.0,
                    abs <= COMPARISON_TOLERANCE
                );
            },
        );
    }
}
