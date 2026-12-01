//! Runs any of the `bevy_image_font` examples by name, in a web browser or
//! natively.
//!
//! On the web, the example is named by the page's `example` query parameter,
//! e.g. `?example=bmf`. Natively, it's the first argument, e.g.
//! `BEVY_ASSET_ROOT=. cargo run -p example_runner -- bmf` from the crate's
//! directory, which has the `assets` directory.
//!
//! The examples in [`EXAMPLES`](examples::EXAMPLES) are listed for the
//! gallery page in `gallery/examples.json`.

#![expect(
    clippy::duplicate_mod,
    reason = "each example declares the `common` module it imports from the crate root"
)]

#[cfg(target_arch = "wasm32")]
use std::panic;
#[cfg(not(target_arch = "wasm32"))]
use std::{env, process};

use crate::examples::EXAMPLES;

#[path = "../../examples/common/mod.rs"]
mod common;

/// The examples, which are each a binary of their own in the `bevy_image_font`
/// crate.
#[cfg_attr(
    not(test),
    expect(
        clippy::missing_docs_in_private_items,
        reason = "each example's module documentation describes what its `main` runs"
    )
)]
#[path = "../../examples"]
mod examples {
    // A module loaded by a `path` attribute looks for its submodules next to
    // its file, so the examples' `mod common;` finds `examples/common/mod.rs`.
    #[path = "atlased_sprite.rs"]
    pub(crate) mod atlased_sprite;
    #[path = "atlased_ui.rs"]
    pub(crate) mod atlased_ui;
    #[path = "baseline.rs"]
    pub(crate) mod baseline;
    #[path = "bidi.rs"]
    pub(crate) mod bidi;
    #[path = "bidi_compare.rs"]
    pub(crate) mod bidi_compare;
    #[path = "bmf.rs"]
    pub(crate) mod bmf;
    #[path = "bmf_charsets.rs"]
    pub(crate) mod bmf_charsets;
    #[path = "bmf_packed.rs"]
    pub(crate) mod bmf_packed;
    #[path = "glyph_effects.rs"]
    pub(crate) mod glyph_effects;
    #[path = "justify.rs"]
    pub(crate) mod justify;
    #[path = "newlines.rs"]
    pub(crate) mod newlines;
    #[path = "rendered_sprite.rs"]
    pub(crate) mod rendered_sprite;
    #[path = "rendered_ui.rs"]
    pub(crate) mod rendered_ui;
    #[path = "samplers.rs"]
    pub(crate) mod samplers;
    #[path = "transformed_sprite.rs"]
    pub(crate) mod transformed_sprite;
    #[path = "wrapping.rs"]
    pub(crate) mod wrapping;

    /// The examples that can be run, by name, in the order the gallery lists
    /// them.
    pub(crate) const EXAMPLES: &[(&str, fn())] = &[
        ("rendered_sprite", rendered_sprite::main),
        ("rendered_ui", rendered_ui::main),
        ("atlased_sprite", atlased_sprite::main),
        ("atlased_ui", atlased_ui::main),
        ("transformed_sprite", transformed_sprite::main),
        ("samplers", samplers::main),
        ("bmf", bmf::main),
        ("newlines", newlines::main),
        ("wrapping", wrapping::main),
        ("justify", justify::main),
        ("bidi", bidi::main),
        ("bidi_compare", bidi_compare::main),
        ("baseline", baseline::main),
        ("glyph_effects", glyph_effects::main),
        ("bmf_packed", bmf_packed::main),
        ("bmf_charsets", bmf_charsets::main),
    ];
}

/// Runs the requested example.
fn main() {
    #[cfg(target_arch = "wasm32")]
    panic::set_hook(Box::new(|info| {
        console_error_panic_hook::hook(info);
        report_error(&format!("The example crashed: {info}"));
    }));

    let Some(name) = requested_example() else {
        report_error(&format!(
            "No example was requested. The examples are: {}",
            example_names()
        ));
        return;
    };
    match EXAMPLES.iter().find(|&&(example, _)| example == name) {
        Some(&(_, run)) => run(),
        None => report_error(&format!(
            "There is no example named `{name}`. The examples are: {}",
            example_names()
        )),
    }
}

/// The names of the examples, separated by commas.
fn example_names() -> String {
    EXAMPLES
        .iter()
        .map(|&(name, _)| name)
        .collect::<Vec<_>>()
        .join(", ")
}

/// The example named by the page's `example` query parameter.
#[cfg(target_arch = "wasm32")]
fn requested_example() -> Option<String> {
    let search = web_sys::window()?.location().search().ok()?;
    web_sys::UrlSearchParams::new_with_str(&search)
        .ok()?
        .get("example")
}

/// The example named by the first command-line argument.
#[cfg(not(target_arch = "wasm32"))]
fn requested_example() -> Option<String> {
    env::args().nth(1)
}

/// Shows `message` in the page's `status` element.
#[cfg(target_arch = "wasm32")]
fn report_error(message: &str) {
    let status = web_sys::window()
        .and_then(|window| window.document())
        .and_then(|document| document.get_element_by_id("status"));
    if let Some(status) = status {
        status.set_text_content(Some(message));
        status.set_class_name("error");
    }
}

/// Prints `message` and exits with an error.
#[cfg(not(target_arch = "wasm32"))]
fn report_error(message: &str) {
    eprintln!("{message}");
    process::exit(1);
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::error::Error;
    use std::fs;
    use std::path::Path;

    use super::EXAMPLES;
    use crate::common::ASSETS_WITH_META;

    /// The examples that aren't run on the web.
    const NOT_ON_WEB: &[&str] = &["stress_rendered"];

    /// The directory of the `bevy_image_font` crate.
    fn crate_dir() -> &'static Path {
        Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/.."))
    }

    /// The names of the runner's examples, in order.
    fn runner_names() -> Vec<&'static str> {
        EXAMPLES.iter().map(|&(name, _)| name).collect()
    }

    #[test]
    fn runs_every_example_of_the_crate() -> Result<(), Box<dyn Error>> {
        let mut crate_examples = BTreeSet::new();
        for entry in fs::read_dir(crate_dir().join("examples"))? {
            let path = entry?.path();
            if path.extension().is_some_and(|extension| extension == "rs")
                && let Some(name) = path.file_stem().and_then(|stem| stem.to_str())
                && !NOT_ON_WEB.contains(&name)
            {
                crate_examples.insert(name.to_owned());
            }
        }

        let runner_examples: BTreeSet<_> = runner_names().into_iter().map(str::to_owned).collect();
        assert_eq!(runner_examples, crate_examples);
        assert_eq!(runner_examples.len(), EXAMPLES.len(), "duplicate examples");
        Ok(())
    }

    /// The gallery page's list of examples, `gallery/examples.json`.
    fn gallery_manifest() -> Result<serde_json::Value, Box<dyn Error>> {
        Ok(serde_json::from_str(&fs::read_to_string(
            Path::new(env!("CARGO_MANIFEST_DIR")).join("gallery/examples.json"),
        )?)?)
    }

    #[test]
    fn gallery_lists_the_examples_in_order() -> Result<(), Box<dyn Error>> {
        let manifest = gallery_manifest()?;
        let gallery_names: Vec<_> = manifest
            .as_array()
            .ok_or("examples.json isn't an array")?
            .iter()
            .map(|example| example["name"].as_str())
            .collect::<Option<_>>()
            .ok_or("an example in examples.json has no name")?;

        assert_eq!(gallery_names, runner_names());
        Ok(())
    }

    #[test]
    fn thumbnail_crops_are_16_by_9_parts_of_the_page() -> Result<(), Box<dyn Error>> {
        for example in gallery_manifest()?
            .as_array()
            .ok_or("examples.json isn't an array")?
        {
            let Some(crop) = example.get("thumbnail_crop") else {
                continue;
            };
            let size = crop
                .as_array()
                .and_then(|size| {
                    size.iter()
                        .map(serde_json::Value::as_u64)
                        .collect::<Option<Vec<_>>>()
                })
                .ok_or("a thumbnail_crop isn't an array of numbers")?;
            assert!(
                matches!(
                    size[..],
                    [x, y, width, height]
                        if width * 9 == height * 16 && x + width <= 1280 && y + height <= 720
                ),
                "the `{}` example's thumbnail_crop {size:?} isn't a 16:9 part of the 1280x720 page",
                example["name"].as_str().unwrap_or_default()
            );
        }
        Ok(())
    }

    #[test]
    fn looks_for_the_meta_files_that_exist() -> Result<(), Box<dyn Error>> {
        let assets = crate_dir().join("assets");
        let mut meta_files = BTreeSet::new();
        for entry in fs::read_dir(&assets)? {
            let path = entry?.path();
            if path
                .extension()
                .is_some_and(|extension| extension == "meta")
            {
                let asset = path.file_stem().and_then(|stem| stem.to_str());
                meta_files.insert(asset.ok_or("a .meta file name isn't UTF-8")?.to_owned());
            }
        }

        let listed: BTreeSet<_> = ASSETS_WITH_META.into_iter().map(str::to_owned).collect();
        assert_eq!(listed, meta_files);
        Ok(())
    }

    #[test]
    fn readme_links_every_example() -> Result<(), Box<dyn Error>> {
        let readme = fs::read_to_string(crate_dir().join("README.md"))?;
        for name in runner_names() {
            assert!(
                readme.contains(&format!("/examples/?example={name}\"")),
                "the README doesn't link the `{name}` example's live page"
            );
            assert!(
                readme.contains(&format!("/examples/thumbnails/{name}.png\"")),
                "the README doesn't show the `{name}` example's thumbnail"
            );
        }
        Ok(())
    }
}
