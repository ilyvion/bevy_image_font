# `bevy_image_font`

[![Crates.io](https://img.shields.io/crates/v/bevy_image_font)](https://crates.io/crates/bevy_image_font)
[![Crates.io](https://img.shields.io/crates/l/bevy_image_font)](https://crates.io/crates/bevy_image_font)
[![Crates.io](https://img.shields.io/crates/d/bevy_image_font)](https://crates.io/crates/bevy_image_font)
[![Docs.rs](https://docs.rs/bevy_image_font/badge.svg)](https://docs.rs/bevy_image_font)
[![Docs main](https://img.shields.io/static/v1?label=docs&message=main&color=5479ab)](https://ilyvion.github.io/bevy_image_font/)
[![Build Status](https://github.com/ilyvion/bevy_image_font/actions/workflows/CI.yml/badge.svg)](https://github.com/ilyvion/bevy_image_font/actions/workflows/CI.yml)
[![codecov](https://codecov.io/gh/ilyvion/bevy_image_font/graph/badge.svg?token=52I416JLFZ)](https://codecov.io/gh/ilyvion/bevy_image_font)
[![dependency status](https://deps.rs/repo/github/ilyvion/bevy_image_font/status.svg)](https://deps.rs/repo/github/ilyvion/bevy_image_font)

`bevy_image_font` enables rendering fonts stored as single images (e.g., PNG), with each letter at a predefined position. This crate focuses specifically on image-based fonts, often called "pixel fonts," used in game development. The term "image font" was chosen for precision, as bitmap fonts in formats like OTB might also be referred to as "pixel fonts."

## Features

### Supported

- Unicode (single codepoints)
- Defining character coordinates via strings (see example asset)
- Manual specification of rectangles (including non-uniform sizes)
- Padding around a grid of characters and spacing between its cells (`padding` and `spacing` in the font's RON file)
- Line height, baseline, character advances, glyph offsets and kerning pairs (see `ImageFontDescriptor`)
- Inline newlines in strings (`\n` or `\r\n`)
- Word wrapping at a maximum width (`ImageFontText::max_width`), with words too long for a line either broken between characters or left to overflow (`ImageFontText::long_word_wrap`)
- Left-justified, centered or right-justified lines, or lines justified to the start or end of the text's direction (`ImageFontText::justify`)
- Right-to-left text, such as Hebrew or Arabic, and text mixing directions: each line is ordered for display with the Unicode Bidirectional Algorithm, and brackets in right-to-left runs are mirrored when the font has the mirrored glyph. Arabic letters are joined, with the lam-alef ligature, when the font has their Arabic Presentation Forms.
- Ligatures and contextual forms: `.image_font.ron` fonts can draw runs of characters as one glyph with `ligatures`, and draw the joining letters of scripts such as Syriac, N'Ko or Mongolian, or Arabic in a font without the presentation forms, with their own glyph for each form with `forms`.
- Anchoring text on its first line's baseline (`ImageFontText::vertical_anchor`), so texts of different fonts or sizes line up. `BMFont` fonts get their baseline from the font file and RON fonts from their `baseline` field.
- Measuring the size of text before drawing it (`ImageFont::measure`)
- A fallback character drawn in place of characters the font has no glyph for, set per font (`fallback_character` in the font's RON file or its `.meta` loader settings) or per text (`ImageFontText::fallback_character`). Without one, those characters are left out. Either way, a warning is logged the first time each one is drawn with the font.
- [`BMFont`](https://www.angelcode.com/products/bmfont/) fonts in text, XML or binary format (`.txt.fnt`, `.xml.fnt` or `.bin.fnt`), including kerning pairs, multiple texture pages, glyphs packed into a texture's color channels, and baked outlines that can be drawn in their own color with `outline_color`

### Out of Scope

- Rendering from operating-system bitmap font files, such as the `.fon` files of early Windows versions.

### Known Limitations

- Space characters require a blank texture region.
- On Bevy 0.20, thousands of `ImageFontPreRenderedText` entities on screen at once can take seconds per frame, because each text is a sprite with its own image and Bevy's bindless sprite materials scale poorly with many distinct images. Workarounds:
  - Use `ImageFontSpriteText`, whose glyphs share the font's atlas images.
  - Disable bindless materials by setting `disabled_features: Some(WgpuFeatures::TEXTURE_BINDING_ARRAY)` in the `WgpuSettings` of Bevy's `RenderPlugin`. This can make scenes with many sprites sharing a few images slower.

## Getting Started

Add the following to your `Cargo.toml`:

```toml
[dependencies]
bevy = "0.20"
bevy_image_font = "0.14"
```

### Usage

Add an `ImageFontText` component to an entity along with:

- A `Sprite` and a `ImageFontPreRenderedText` components to render the text onto the associated `Sprite`, or
- A `ImageNode` and `ImageFontPreRenderedUiText` components to render the text onto the associated `ImageNode`, or
- A `ImageFontSpriteText` component for atlas-based text rendering, or
- A `ImageFontUiText` component for atlas-based UI text rendering.

#### Minimal Example

Here's a minimal example of using `bevy_image_font` to render text.[^cfg] :

```rust,no_run
use bevy::prelude::*;
use bevy_image_font::{ImageFontPlugin, ImageFontText};
#[cfg(feature = "atlas_sprites")]
use bevy_image_font::atlas_sprites::ImageFontSpriteText;

fn main() {
    App::new()
        .add_plugins((DefaultPlugins, ImageFontPlugin))
        .add_systems(Startup, setup)
        .run();
}

fn setup(mut commands: Commands, asset_server: Res<AssetServer>) {
    let font_handle = asset_server.load("path/to/font_layout.image_font.ron");

    commands.spawn((
        #[cfg(feature = "atlas_sprites")]
        ImageFontSpriteText::default(),
        ImageFontText::default()
            .text("Hello, world!")
            .font(font_handle.clone()),
    ));
}
```

This example sets up a simple Bevy application with an `ImageFontText` component, rendering "Hello, world!" using a specified font image and layout.

See the examples for more details. They all run in your browser too: [try them in the example gallery](https://ilyvion.github.io/bevy_image_font/examples/), or select an example's screenshot to run it.

| Screenshot                                                                                                                                                                                                                                                   | Example                                                                                                                                                                                                                                                                                                                                                     |
| ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| <a href="https://ilyvion.github.io/bevy_image_font/examples/?example=rendered_sprite"><img src="https://ilyvion.github.io/bevy_image_font/examples/thumbnails/rendered_sprite.png" alt="Screenshot of the rendered sprite example" width="240"></a>          | [Rendered sprite example](https://github.com/ilyvion/bevy_image_font/blob/main/examples/rendered_sprite.rs): Using pixel fonts for in-world text like damage numbers.                                                                                                                                                                                       |
| <a href="https://ilyvion.github.io/bevy_image_font/examples/?example=rendered_ui"><img src="https://ilyvion.github.io/bevy_image_font/examples/thumbnails/rendered_ui.png" alt="Screenshot of the rendered UI example" width="240"></a>                      | [Rendered UI example](https://github.com/ilyvion/bevy_image_font/blob/main/examples/rendered_ui.rs): Using `bevy_asset_loader` for texture and font handling.                                                                                                                                                                                               |
| <a href="https://ilyvion.github.io/bevy_image_font/examples/?example=atlased_sprite"><img src="https://ilyvion.github.io/bevy_image_font/examples/thumbnails/atlased_sprite.png" alt="Screenshot of the atlased sprite example" width="240"></a>             | [Atlased Sprite Example](https://github.com/ilyvion/bevy_image_font/blob/main/examples/atlased_sprite.rs): Demonstrates rendering text with a texture atlas, including animations for dynamic text display and changing colors.                                                                                                                             |
| <a href="https://ilyvion.github.io/bevy_image_font/examples/?example=atlased_ui"><img src="https://ilyvion.github.io/bevy_image_font/examples/thumbnails/atlased_ui.png" alt="Screenshot of the atlased UI example" width="240"></a>                         | [Atlased UI example](https://github.com/ilyvion/bevy_image_font/blob/main/examples/atlased_ui.rs): Lays out atlased UI text in a column of nodes, with an outlined title and a counter whose glyphs bounce one at a time through their `UiTransform`.                                                                                                       |
| <a href="https://ilyvion.github.io/bevy_image_font/examples/?example=transformed_sprite"><img src="https://ilyvion.github.io/bevy_image_font/examples/thumbnails/transformed_sprite.png" alt="Screenshot of the transformed sprite example" width="240"></a> | [Transformed sprite example](https://github.com/ilyvion/bevy_image_font/blob/main/examples/transformed_sprite.rs): Rotates and scales atlased sprite text through its `Transform`; with the `gizmos` feature, the debug gizmos follow the text.                                                                                                             |
| <a href="https://ilyvion.github.io/bevy_image_font/examples/?example=samplers"><img src="https://ilyvion.github.io/bevy_image_font/examples/thumbnails/samplers.png" alt="Screenshot of the samplers example" width="240"></a>                               | [Samplers example](https://github.com/ilyvion/bevy_image_font/blob/main/examples/samplers.rs): Switches scaled pre-rendered and atlased sprite text between a font loaded with a nearest sampler and one loaded with a linear sampler (set in a `.meta` file) with a key press.                                                                             |
| <a href="https://ilyvion.github.io/bevy_image_font/examples/?example=bmf"><img src="https://ilyvion.github.io/bevy_image_font/examples/thumbnails/bmf.png" alt="Screenshot of the BMFont example" width="240"></a>                                           | [BMFont example](https://github.com/ilyvion/bevy_image_font/blob/main/examples/bmf.rs): Loads `BMFont` fonts in text, XML and binary format and draws pangrams in many scripts with them.                                                                                                                                                                   |
| <a href="https://ilyvion.github.io/bevy_image_font/examples/?example=newlines"><img src="https://ilyvion.github.io/bevy_image_font/examples/thumbnails/newlines.png" alt="Screenshot of the newlines example" width="240"></a>                               | [Newlines example](https://github.com/ilyvion/bevy_image_font/blob/main/examples/newlines.rs): Draws multi-line text as atlased sprites, as a pre-rendered sprite, and with a `BMFont` font.                                                                                                                                                                |
| <a href="https://ilyvion.github.io/bevy_image_font/examples/?example=wrapping"><img src="https://ilyvion.github.io/bevy_image_font/examples/thumbnails/wrapping.png" alt="Screenshot of the wrapping example" width="240"></a>                               | [Wrapping example](https://github.com/ilyvion/bevy_image_font/blob/main/examples/wrapping.rs): Wraps a paragraph at a maximum width as atlased sprites that break a long word, as a pre-rendered sprite that lets it overflow, and with a `BMFont` font.                                                                                                    |
| <a href="https://ilyvion.github.io/bevy_image_font/examples/?example=justify"><img src="https://ilyvion.github.io/bevy_image_font/examples/thumbnails/justify.png" alt="Screenshot of the justify example" width="240"></a>                                  | [Justify example](https://github.com/ilyvion/bevy_image_font/blob/main/examples/justify.rs): Draws multi-line text left-justified, centered and right-justified, as atlased sprites, as a pre-rendered sprite, and as a paragraph wrapped with a `BMFont` font.                                                                                             |
| <a href="https://ilyvion.github.io/bevy_image_font/examples/?example=bidi"><img src="https://ilyvion.github.io/bevy_image_font/examples/thumbnails/bidi.png" alt="Screenshot of the bidi example" width="240"></a>                                           | [Bidi example](https://github.com/ilyvion/bevy_image_font/blob/main/examples/bidi.rs): Draws Hebrew and Arabic text mixed with English words, numbers and brackets, justified with `TextJustify::Start` and `TextJustify::End`, as atlased sprites, wrapped at a maximum width, and as a pre-rendered sprite. The Arabic text is drawn with joined letters. |
| <a href="https://ilyvion.github.io/bevy_image_font/examples/?example=bidi_compare"><img src="https://ilyvion.github.io/bevy_image_font/examples/thumbnails/bidi_compare.png" alt="Screenshot of the bidi comparison example" width="240"></a>                | [Bidi comparison example](https://github.com/ilyvion/bevy_image_font/blob/main/examples/bidi_compare.rs): Draws right-to-left and mixed-direction texts next to the same texts drawn by `bevy_text`, to compare the order they are drawn in.                                                                                                                |
| <a href="https://ilyvion.github.io/bevy_image_font/examples/?example=baseline"><img src="https://ilyvion.github.io/bevy_image_font/examples/thumbnails/baseline.png" alt="Screenshot of the baseline example" width="240"></a>                               | [Baseline example](https://github.com/ilyvion/bevy_image_font/blob/main/examples/baseline.rs): Draws a large and a small text in one `BMFont` font on a shared baseline, as atlased sprites and as pre-rendered sprites.                                                                                                                                    |
| <a href="https://ilyvion.github.io/bevy_image_font/examples/?example=glyph_effects"><img src="https://ilyvion.github.io/bevy_image_font/examples/thumbnails/glyph_effects.png" alt="Screenshot of the glyph effects example" width="240"></a>                | [Glyph effects example](https://github.com/ilyvion/bevy_image_font/blob/main/examples/glyph_effects.rs): Animates atlased sprite text glyph by glyph through each glyph sprite's `ImageFontGlyph`: a typewriter, a wave with a rainbow on outlined text, and a rippling flag.                                                                               |
| <a href="https://ilyvion.github.io/bevy_image_font/examples/?example=bmf_packed"><img src="https://ilyvion.github.io/bevy_image_font/examples/thumbnails/bmf_packed.png" alt="Screenshot of the packed BMFont example" width="240"></a>                      | [Packed BMFont example](https://github.com/ilyvion/bevy_image_font/blob/main/examples/bmf_packed.rs): Loads `BMFont` fonts whose glyphs are packed into the texture's four color channels, including one with a baked outline, drawn both in the font's black and in an outline color of your choice.                                                       |
| <a href="https://ilyvion.github.io/bevy_image_font/examples/?example=bmf_charsets"><img src="https://ilyvion.github.io/bevy_image_font/examples/thumbnails/bmf_charsets.png" alt="Screenshot of the non-Unicode BMFont example" width="240"></a>             | [Non-Unicode BMFont example](https://github.com/ilyvion/bevy_image_font/blob/main/examples/bmf_charsets.rs): Loads a code page 437 `BMFont` font with the `bmf_charsets` feature and draws box-drawing, shading and Greek characters with it from ordinary Unicode text.                                                                                    |

#### Note on Pixel Accuracy

Text renders crisp when its edges lie on whole pixels. `ImageFontSpriteText` snaps its glyphs to whole pixels, and `ImageFontPreRenderedText` moves its `Anchor` to the nearest whole pixel of its image, unless its `pixel_snap` is turned off. Both assume the text entity itself is at a whole-pixel position and isn't scaled by its `Transform`. Refer to the [rendered sprite example](https://github.com/ilyvion/bevy_image_font/blob/main/examples/rendered_sprite.rs) for details.

### Optional Features

- You can disable the default `atlas_sprites` feature if you don't use `ImageFontSpriteText` or `ImageFontUiText`.
- You can disable the default `rendered` feature if you don't use `ImageFontPreRenderedText` or `ImageFontPreRenderedUiText`. This removes the dependency on the `image` crate.
- You can disable the default `ui` feature if you don't use `ImageFontUiText` or `ImageFontPreRenderedUiText` to remove a dependency on the `bevy/bevy_ui` feature. It adds UI text to the features you enable it with: `ImageFontUiText` with `atlas_sprites`, and `ImageFontPreRenderedUiText` with `rendered`; on its own, it adds nothing.
- You can disable the default `bmf` feature if you don't load `BMFont` fonts. This removes the `BMFont` loader and its dependencies.
- Enable the `gizmos` feature to draw debug gizmos for `ImageFontSpriteText`, showing the text's and each glyph's anchor and each glyph's bounding box. It enables `atlas_sprites`.
- Enable the `bmf_charsets` feature to load non-Unicode `BMFont` fonts, whose character ids are in a Windows code page such as Shift JIS or Windows-1251. The `ANSI` and `OEM` charsets depend on the system the font was exported on; set `bmf_ansi_code_page` and `bmf_oem_code_page` in the loader settings if yours weren't 1252 and 437.
- If your project depends on this crate and you need support for non-PNG formats, add your own dependency on the same version of `image` and enable the relevant features.

## Bevy Version Compatibility

| Bevy Version | Crate Version |
| ------------ | ------------- |
| 0.20         | 0.13, 0.14    |
| 0.19         | 0.12          |
| 0.18         | 0.11          |
| 0.17         | 0.10          |
| 0.16         | 0.9           |
| 0.15         | 0.6, 0.7, 0.8 |
| 0.14         | 0.5           |

## Changelog

For detailed changes across versions, see the [Changelog](CHANGELOG.md). Each GitHub Release which is created each time the crate is published also includes the relevant section of the changelog in its release notes for easy reference.

## Contributing

1. Configure Git hooks after cloning:
   ```bash
   git config --local core.hooksPath .githooks
   ```
2. Install required tools:
   ```bash
   cargo install cargo-hack --locked
   cargo install cargo-nextest --locked
   ```

PRs to support the latest Bevy releases are welcome!

## Credits

- [`example_font`](https://opengameart.org/content/bitmap-font-0) by gnsh.
- [`example_variable_width_font`](https://opengameart.org/content/boxy-bold-font) by [Clint Bellanger](http://clintbellanger.net).

## License

Licensed under either of

- Apache License, Version 2.0, ([LICENSE-APACHE](LICENSE-APACHE) or <http://www.apache.org/licenses/LICENSE-2.0>)
- MIT license ([LICENSE-MIT](LICENSE-MIT) or <http://opensource.org/licenses/MIT>)

at your option.

### Contribution

Unless you explicitly state otherwise, any contribution intentionally submitted
for inclusion in the work by you, as defined in the Apache-2.0 license, shall be
dual licensed as above, without any additional terms or conditions.

[^cfg]: Ignore the `#[cfg(feature = "...")]` lines in the example; they're only there to satisfy the compiler when running it as a doc test for this README.
