#![allow(clippy::unwrap_used, reason = "test code panics to indicate errors")]

use bevy::asset::Handle;
use bevy_app::App;

use super::*;
use crate::tests::utils::{
    ExampleFont, MONOSPACE_FONT_HEIGHT, initialize_app_with_loaded_example_font,
};

#[cfg(feature = "bmf")]
mod bidi;
mod justify;
mod shaping;
#[cfg(feature = "atlas_sprites")]
mod sprites;
mod wrapping;

#[test]
fn render_context_creation() {
    let (app, handle) = initialize_app_with_loaded_example_font(ExampleFont::Monospace);
    let render_context_tester = RenderContextTester::new(&app, handle);

    // Test valid creation
    render_context_tester.modify_and_then_test_with(
        |_| {},
        |render_context| {
            assert!(render_context.is_some());
        },
    );
}

#[test]
fn max_height() {
    let (app, handle) = initialize_app_with_loaded_example_font(ExampleFont::Monospace);
    let render_context_tester = RenderContextTester::new(&app, handle);

    render_context_tester.test_with_defaults(|render_context| {
        // Calculate max height
        let max_height = render_context.max_height();
        assert_eq!(max_height, MONOSPACE_FONT_HEIGHT);

        // Ensure the same (cached) value is returned on subsequent calls
        assert_eq!(render_context.max_height(), max_height);
    });
}

#[test]
fn empty_text() {
    let (app, handle) = initialize_app_with_loaded_example_font(ExampleFont::Monospace);
    let render_context_tester = RenderContextTester::new(&app, handle);

    render_context_tester.modify_and_then_test_with(
        |tester| {
            tester.image_font_text.text = String::new();
        },
        |render_context| {
            let render_context = render_context.unwrap();

            // Default min height
            assert_eq!(render_context.max_height(), 1);
        },
    );
}

#[test]
fn text_is_split_into_lines_at_newlines() {
    let (app, handle) = initialize_app_with_loaded_example_font(ExampleFont::Monospace);
    let render_context_tester = RenderContextTester::new(&app, handle);

    render_context_tester.modify_and_then_test_with(
        |tester| {
            tester.image_font_text.text = String::from("Te\r\nst\n");
        },
        |render_context| {
            let render_context = render_context.unwrap();

            let lines: Vec<_> = render_context
                .lines()
                .iter()
                .map(ToString::to_string)
                .collect();
            assert_eq!(lines, ["Te", "st", ""]);
            assert_eq!(render_context.text_height(), 3 * MONOSPACE_FONT_HEIGHT);
            #[cfg(feature = "rendered")]
            assert!(!render_context.is_empty());
        },
    );
}

#[test]
#[cfg(feature = "rendered")]
fn text_of_only_newlines_is_empty() {
    let (app, handle) = initialize_app_with_loaded_example_font(ExampleFont::Monospace);
    let render_context_tester = RenderContextTester::new(&app, handle);

    render_context_tester.modify_and_then_test_with(
        |tester| {
            tester.image_font_text.text = String::from("\n\n");
        },
        |render_context| {
            assert!(render_context.unwrap().is_empty());
        },
    );
}

#[test]
fn text_anchored_on_its_line_box_has_no_baseline_anchor() {
    let (app, handle) = initialize_app_with_loaded_example_font(ExampleFont::Monospace);
    let render_context_tester = RenderContextTester::new(&app, handle);

    render_context_tester.test_with_defaults(|render_context| {
        assert_eq!(render_context.baseline_anchor_y(), None);
    });
}

#[test]
fn baseline_of_a_font_without_one_is_the_bottom_of_the_first_line() {
    let (app, handle) = initialize_app_with_loaded_example_font(ExampleFont::Monospace);
    let render_context_tester = RenderContextTester::new(&app, handle);

    render_context_tester.modify_and_then_test_with(
        |tester| {
            tester.image_font_text.text = String::from("ab\ncd");
            tester.image_font_text.vertical_anchor = VerticalAnchor::Baseline;
        },
        |render_context| {
            // The bottom of the first of two lines is the middle of the text.
            assert_eq!(render_context.unwrap().baseline_anchor_y(), Some(0.0));
        },
    );
}

#[cfg(feature = "bmf")]
mod bmfont {
    use super::*;
    use crate::tests::utils::{BMFONT_BASELINE, BMFONT_LINE_HEIGHT};

    #[test]
    #[expect(
        clippy::cast_precision_loss,
        reason = "the font metrics are small numbers"
    )]
    fn baseline_anchor_lies_at_the_font_baseline_of_the_first_line() {
        let (app, handle) = initialize_app_with_loaded_example_font(ExampleFont::BmFont);
        let baseline = BMFONT_BASELINE as f32;
        let line_height = BMFONT_LINE_HEIGHT as f32;

        for (text, text_height) in [("Ag", line_height), ("Ag\nAg", 2.0 * line_height)] {
            let mut tester = tester(&app, handle.clone(), text);
            tester.image_font_text.vertical_anchor = VerticalAnchor::Baseline;
            tester.test_with_defaults(|render_context| {
                let anchor_y = render_context.baseline_anchor_y().unwrap();
                assert!(
                    (anchor_y - (0.5 - baseline / text_height)).abs() < 1e-6,
                    "{text}: {anchor_y}"
                );
            });
        }
    }

    pub(super) fn tester<'app>(
        app: &'app App,
        handle: Handle<ImageFont>,
        text: &str,
    ) -> RenderContextTester<'app> {
        let mut tester = RenderContextTester::new(app, handle);
        tester.image_font_text.text = String::from(text);
        tester
    }

    #[test]
    fn line_height_does_not_depend_on_text() {
        let (app, handle) = initialize_app_with_loaded_example_font(ExampleFont::BmFont);

        // "aaa" has no glyph as tall as the "g" in "Ag".
        for text in ["aaa", "Ag"] {
            tester(&app, handle.clone(), text).test_with_defaults(|render_context| {
                assert_eq!(render_context.max_height(), BMFONT_LINE_HEIGHT, "{text}");
            });
        }
    }
}

#[derive(Clone)]
struct RenderContextTester<'app> {
    image_font_text: ImageFontText,
    image_font_assets: &'app Assets<ImageFont>,
    atlas_layout_assets: &'app Assets<TextureAtlasLayout>,
    render_config: RenderConfig,
}

impl<'app> RenderContextTester<'app> {
    fn new(app: &'app App, handle: Handle<ImageFont>) -> Self {
        let image_font_text = ImageFontText {
            text: String::from("Test"),
            font: handle.clone(),
            font_height: None,
            fallback_character: None,
            ..ImageFontText::default()
        };

        let image_font_assets = app.world().resource::<Assets<ImageFont>>();

        let atlas_layout_assets = app.world().resource::<Assets<TextureAtlasLayout>>();

        Self {
            image_font_text,
            render_config: RenderConfig::default(),
            image_font_assets,
            atlas_layout_assets,
        }
    }

    fn test_with_defaults(&self, test_func: impl FnOnce(RenderContext<'_>)) {
        let font_handle = &self.image_font_text.font;
        let image_font = self.image_font_assets.get(font_handle).unwrap();

        let render_context = RenderContext::new(
            image_font,
            &self.image_font_text,
            self.render_config,
            self.atlas_layout_assets,
        )
        .unwrap();

        test_func(render_context);
    }

    #[track_caller]
    fn modify_and_then_test_with(
        &self,
        modify_func: impl FnOnce(&mut Self),
        test_func: impl FnOnce(Option<RenderContext<'_>>),
    ) {
        let mut modified_clone = self.clone();
        modify_func(&mut modified_clone);

        let font_handle = &modified_clone.image_font_text.font;
        let image_font = modified_clone.image_font_assets.get(font_handle).unwrap();

        let render_context = RenderContext::new(
            image_font,
            &modified_clone.image_font_text,
            modified_clone.render_config,
            modified_clone.atlas_layout_assets,
        );

        test_func(render_context);
    }
}
