# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

- The examples run in your browser: the [example gallery](https://ilyvion.github.io/bevy_image_font/examples/) lets you switch between them and links to each one directly, and the README shows a screenshot of each example that opens it there.

## [0.14.0] - 2026-12-01

### Added

- `ImageFont::line_height`, the font's native line height. BMFont fonts set it from the font file's `lineHeight`.
- `.image_font.ron` fonts can set the font's line height, how far the pen moves after each character, where individual glyphs are drawn and kerning between pairs of characters, with the new optional `line_height`, `x_advance`, `characters` and `kernings` fields. See `ImageFontDescriptor`'s documentation for the syntax. Optional values can be written without `Some(...)`, e.g. `line_height: 12`. A `characters` or `kernings` entry for a character that isn't in the layout fails to load with the new `ImageFontDescriptorValidationError::UnknownCharacter` error.
- `.image_font.ron` fonts whose image has a margin around its grid of characters or gaps between the cells can describe these with the new optional `padding` and `spacing` fields, for `Automatic` and `ManualMonospace` layouts. `padding` is written like CSS padding: `padding: 2` for all sides, `(top/bottom, left/right)`, `(top, right, bottom, left)`, or named sides such as `(left: 1, top: 1)`. `spacing` is one number for both gaps, or `(between columns, between rows)`. With either field set, a `ManualMonospace` layout's `coords` are the column and row of each character's cell instead of pixel positions. See `GridPadding`, `GridSpacing` and `ImageFontLayout`'s documentation. Grids that don't fit the image fail to load with the new `ImageFontLayoutValidationError::InvalidGridWidth`, `InvalidGridHeight` or `GridLargerThanImage` errors, and setting either field with a `Manual` layout fails with the new `ImageFontDescriptorValidationError::GridOnManualLayout`.
- BMFont fonts with packed channels (`packed=1`, each glyph stored in one color channel of the texture) can now be loaded. See the `bmf_packed` example. ([#16])
- Two-colour outlines for BMFont fonts exported with an outline ([#16]):
  - `ImageFontSpriteText::outline_color` draws the outline in its own color, with the inside of the glyphs in `color`. Outlines are drawn behind all glyphs, so they don't cover neighboring characters.
  - `ImageFontPreRenderedText` and `ImageFontPreRenderedUiText` have new `color` and `outline_color` fields that do the same for pre-rendered text. `color` defaults to white, which leaves the text as before.
  - `ImageFont::outline_layers` holds the extra outline and glyph textures these fonts are split into when loaded.
- Non-Unicode BMFont fonts can be loaded with the new, non-default `bmf_charsets` feature. Character ids are read in the code page of the font's `charset`, so text is written in normal Unicode. See the `bmf_charsets` example. ([#16])
  - `ANSI`/`DEFAULT` fonts are read as code page 1252 and `OEM` fonts as code page 437 unless `ImageFontLoaderSettings::bmf_ansi_code_page` or `bmf_oem_code_page` says otherwise.
  - `SYMBOL` fonts put their glyphs at `U+F000` plus the character code, as Windows does, so the symbol at code `0x41` is drawn with `'\u{F041}'`.
  - `JOHAB` fonts are not supported. Fonts that can't be loaded fail with the new `BmFontLoadError::UnknownCharset` or `BmFontLoadError::CodePageUnsupported` errors.
- `ImageFontPreRenderedText` and `ImageFontPreRenderedUiText` have a new `letter_spacing` field, like `ImageFontSpriteText`. The spacing is given at the font's native size and scales with the text when `font_height` is set.
- Multi-line text: each `\n` (or `\r\n`) in an `ImageFontText` starts a new line at the left edge, one line height below the previous one. This works for sprite text and pre-rendered text, and the text's anchor positions all its lines as one block. BMFont fonts space lines by the font's `lineHeight`, and `.image_font.ron` fonts by their `line_height`; fonts without one space lines by their tallest glyph in the text. See the `newlines` example. ([#16])
- Word wrapping: set the new `ImageFontText::max_width` and lines wider than it wrap at the last whitespace that fits, for sprite text and pre-rendered text. The width is that of the text as drawn, after `font_height` scaling, and the whitespace where a line wraps is left out. The new `ImageFontText::long_word_wrap` decides what happens to a word too wide for a line of its own: `LongWordWrap::Break` (the default) splits it between characters, and `LongWordWrap::Overflow` keeps it whole so it extends past the maximum width. See the `wrapping` example.
- Justification of multi-line text: the new `ImageFontText::justify` places each line within the width of the text's widest line, with `TextJustify::Left` (the default), `TextJustify::Center` or `TextJustify::Right`, or with `TextJustify::Start` or `TextJustify::End`, which are left and right for left-to-right text and the other way around for right-to-left text. This works for sprite text and pre-rendered text, and for lines split by newlines or by wrapping. The text's anchor still positions the block of lines as a whole. See the `justify` example.
- Right-to-left and mixed-direction text: Hebrew, Arabic and other right-to-left text is drawn right to left, and a line mixing directions, such as Hebrew with a number or an English word, is ordered for display with the Unicode Bidirectional Algorithm, as `bevy_text` orders it. The text's first letter with a strong direction makes the whole text right-to-left or left-to-right. Brackets and other mirrored characters in right-to-left runs are drawn with their mirrored glyph, e.g. `(` as `)`, if the font has it. Directional marks, embeddings, overrides and isolates such as `U+200F` (right-to-left mark) steer the ordering but are never drawn, even if the font has a glyph for them, and aren't reported as missing characters. Lines wrap in text order before they are reordered. This works for sprite text, UI text and pre-rendered text. `ImageFontGlyph::index` and `column` count glyphs in text order, so right-to-left glyphs are counted from right to left on screen. See the `bidi` example, and the `bidi_compare` example, which draws the same texts with `bevy_text` next to them.
- Joined Arabic letters: each Arabic letter is drawn with the form that joins it to the letters next to it (isolated, initial, medial or final), and a lam followed by an alef with their lam-alef ligature, if the font has that glyph in Unicode's Arabic Presentation Forms-A or -B blocks (`U+FB50`–`U+FDFF`, `U+FE70`–`U+FEFF`). A letter whose form the font doesn't have is drawn as the letter itself, and a letter the font only has the forms of is drawn and not reported as missing. Vowel marks between letters don't break the join. A word wrapped across lines keeps the forms it has on one line. This works for sprite text, UI text and pre-rendered text, and `ImageFont::measure` measures the forms. A `BMFont` font exported with the presentation forms, or a `.image_font.ron` font that lists them, draws joined Arabic text; see the Arabic text of the `bidi` example, drawn with the `bmf_arabic` font made from Noto Sans Arabic.
- Ligatures and letter forms for `.image_font.ron` fonts, with the new optional `ligatures` and `forms` fields:
  - `ligatures: { "fi": 'ﬁ' }` draws a run of characters as one glyph. Where several runs start at the same character, the longest is drawn.
  - `forms: { 'ܒ': (isolated: '\u{E000}', initial: '\u{E001}', medial: '\u{E002}', final: '\u{E003}') }` draws a joining letter with its own glyph for each form; any form can be left out. Which letters join is decided by Unicode, so this works for Arabic, Syriac, N'Ko, Mongolian and other joining scripts, with glyphs anywhere in the font, such as a Private Use Area.
  - A font's `ligatures` apply first and its `forms` take precedence over the built-in Arabic forms; a font with `forms` for lam or alef doesn't get the built-in lam-alef ligature.
  - They are stored in the new `ImageFont::ligatures` and `ImageFont::forms` (with the new `ImageFontForms`), which fonts built in code can set too.
  - A ligature or form glyph that isn't in the layout fails to load with `ImageFontDescriptorValidationError::UnknownCharacter`, and an empty ligature with the new `ImageFontDescriptorValidationError::EmptyLigature`.
  - A ligature is one glyph: it has one `ImageFontGlyph`, whose `character` is the ligature's glyph. A letter drawn with a form has the form as its `character`.
- Baseline anchoring: set the new `ImageFontText::vertical_anchor` to `VerticalAnchor::Baseline` and the text's first line's baseline lies at its position, with the anchor positioning it only horizontally. Texts of different fonts or `font_height`s placed at the same height then sit on one line. This works for sprite text and pre-rendered sprite text. The baseline is the new `ImageFont::baseline`, which BMFont fonts set from the font file's `base`, and `.image_font.ron` fonts from the new optional `baseline` field, e.g. `baseline: 10`. Fonts without one are anchored on the bottom of their first line. See the `baseline` example.
- Measuring text without drawing it: the new `ImageFont::measure` returns the size an `ImageFontText` takes up with the font, after wrapping and with `font_height` applied, so you can size dialogue boxes, buttons or layouts before spawning the text. Pass the component the text is drawn with, e.g. `font.measure(&text, &sprite_text, &layouts)`, to measure it with that component's letter spacing and scaling mode, or build a `TextMeasureSettings` yourself. The size is the box the text is anchored in: the widest line by the line count times the line height, in world units for sprite text and in pixels of the image for pre-rendered text.
- Per-glyph access for sprite text, for effects such as typewriters, waves or per-character colors: each glyph sprite of an `ImageFontSpriteText` now has an `ImageFontGlyph` component with the glyph's `index` among the text's drawn glyphs, its `character`, its `line` and `column`, and the `translation` the text placed it at. Outline sprites have the `ImageFontGlyph` of the glyph they outline and the `ImageFontGlyphOutline` marker. The text only resets a glyph sprite's sprite and transform when the text or its settings change, and never changes its visibility, so run effects in `PostUpdate` after `ImageFontSystems` and set the translation to `ImageFontGlyph::translation` plus an offset. See the `glyph_effects` example.
- `ImageFontText`, `ImageFontSpriteText`, `ImageFontPreRenderedText`, `ImageFontPreRenderedUiText` and `ShowAtlasSpritesGizmos` are now reflected as components with defaults, so they can be used in scenes and edited in reflection-based inspectors.
- Font `.meta` files can leave out `image_sampler` in the loader settings; it then defaults to `nearest`, the same as without a `.meta` file.
- Fallback characters for characters a font has no glyph for, such as a typo, an unsupported accent or a character from the wrong code page. Text draws its fallback character in their place, and without one leaves them out as before. For sprite text and pre-rendered text:
  - Fonts get theirs from the new optional `fallback_character` field of `.image_font.ron` files, e.g. `fallback_character: '?'`, or from the new `ImageFontLoaderSettings::fallback_character` in a `.meta` file, which works for BMFont fonts and overrides a RON file's. It is stored in the new `ImageFont::fallback_character`. A fallback character the font has no glyph for fails to load with the new `ImageFontLoadError::UnknownFallbackCharacter` error.
  - The new `ImageFontText::fallback_character` sets a text's own fallback character, overriding the font's. A text fallback character the font has no glyph for is ignored, and the font's is used.
- A warning is logged the first time each character a font has no glyph for is drawn with that font, naming the font, the character and the text. Before, these characters disappeared from the text with no message.
- `ImageFontPreRenderedText` snaps to whole pixels, like `ImageFontSpriteText`: the new `pixel_snap` field, on by default, moves the entity's `Anchor` to the nearest whole pixel of the rendered image. Text at a whole-pixel position, such as odd-width text with a centered anchor, now renders crisp without shifting it by half a pixel yourself. Set `pixel_snap` to `false` to keep the anchor exactly where you put it.
- Atlas-based UI text: the new `ImageFontUiText` draws UI text with one `ImageNode` per glyph, taken from the font's atlas textures, so many UI texts share the font's images instead of each having its own. It is laid out exactly like `ImageFontSpriteText` and has the same `color`, `outline_color`, `scaling_mode` and `letter_spacing` settings, and multi-line text, wrapping, justification and fallback characters work the same way. The text node gets one child node the size of the text, which holds the glyph nodes, so `bevy_ui` lays the text out like any other content, and it follows `UiScale`. Each glyph node has an `ImageFontGlyph` for effects; move a glyph through its `UiTransform`, which the text never changes. `ImageFont::measure` accepts an `ImageFontUiText`. It needs the `atlas_sprites` and `ui` features, which are on by default. See the `atlased_ui` example.

### Changed

- The `ui` feature no longer enables `rendered`. It now adds UI text to the features it is enabled with: `ImageFontUiText` with `atlas_sprites`, and `ImageFontPreRenderedUiText` with `rendered`. With the default features nothing changes; if you choose the features yourself and use `ImageFontPreRenderedUiText`, enable `rendered` along with `ui`.
- `ImageFontPreRenderedText` whose anchor lies between two pixels of its image, such as a centered anchor on text an odd number of pixels wide or tall, is now drawn up to half a pixel further down and to the left, because of the new `pixel_snap`. If you shifted such text by half a pixel to make it render crisp, remove that shift, or set `pixel_snap` to `false`.
- `ImageFontPreRenderedText` and `ImageFontPreRenderedUiText` now draw changed text into the image they already show when the new text's image has the same size and sampler, instead of creating a new image every time the text changes. This makes text that changes often without changing size, such as a score or a timer, cheaper to update. Anything else that uses the same image handle, such as another sprite you gave a copy of it, now shows the new text too. If you set your own image on the `Sprite` or `ImageNode`, the next change to the text renders into a new image and leaves yours alone.
- Pre-rendered text (`ImageFontPreRenderedText`, `ImageFontPreRenderedUiText`) with a `font_height` is now laid out and drawn like `ImageFontSpriteText`, instead of being drawn at the font's native size and resized as one image. Each character's advance is scaled and then rounded, and each glyph is scaled and placed on whole pixels where sprite text places it, so scaled pre-rendered text is as wide as the same sprite text and its edges are no longer blurred or shifted. With a linear sampler, glyph edges blend as they do on the GPU. The new `scaling_mode` field of both components chooses whether scaled advances are truncated, rounded (the default) or kept as they are, like `ImageFontSpriteText::scaling_mode`. Scaled pre-rendered text can come out a few pixels wider or narrower than before, and with `max_width` set it can wrap at different places. Glyphs are snapped relative to the text's `Anchor`, as in sprite text, so changing the `Anchor` renders the text again.
- Text is only pre-rendered onto a `Sprite` or `ImageNode` whose entity has an `ImageFontPreRenderedText` or `ImageFontPreRenderedUiText`. An `ImageFontText` with just a `Sprite` or `ImageNode` was also pre-rendered, replacing that `Sprite`'s or `ImageNode`'s image, and an `ImageFontSpriteText` entity with a `Sprite` drew its text twice. If you relied on a bare `ImageFontText` being pre-rendered, add `ImageFontPreRenderedText` or `ImageFontPreRenderedUiText` to it.

### Fixed

- BMFont text layout ([#16]):
  - Pre-rendered text (`ImageFontPreRenderedText`, `ImageFontPreRenderedUiText`) now places glyphs at their offsets instead of aligning them all to the top, and no longer fails to render text whose character advances are wider than its glyphs. Overlapping glyphs no longer cut into each other.
  - `ImageFontSpriteText` with a `font_height` set now scales the spacing between characters along with the glyphs, so text no longer overlaps or spreads apart when scaled.
  - `letter_spacing` now affects BMFont text.
  - Text is sized and vertically anchored from the font's line height, so `font_height` gives the same size regardless of which characters the text contains, and top/bottom anchors line up with the line.
- `ImageFontSpriteText` with a centered or right-aligned anchor now lines text up with the anchor in fonts whose characters have an `x_advance`, including BMFont fonts and fonts built by hand. The text width is measured from character advances and kerning instead of glyph widths, so the text no longer drifts away from the anchor as it gets longer. ([#16], [#29])
- `ImageFontSpriteText` no longer draws the wrong glyphs after its text changes in fonts with more than one texture, when a character's glyph is on a different texture than the one it replaced.
- BMFont fonts exported with the alpha channel set to "one" or "zero" no longer draw as solid boxes or invisible text; the glyphs are read from the color channels instead. Fonts exported with "glyph + outline" in a single channel draw as a white glyph with a black outline. ([#16])
- BMFont fonts exported with 8-bit textures no longer draw as solid boxes; the grayscale texture is read as the glyph's alpha. ([#16])
- Shortening an `ImageFontSpriteText`'s text no longer sometimes crashes the app with an "Entity despawned" error. This could happen when the text got shorter within a frame or two of a character being added or changed, for example when the text changes on consecutive frames. Sprites for removed characters are now despawned in the `Last` schedule.
- Fonts whose glyph rectangles extend past the edge of the font image now fail to load instead of crashing the app when their text is pre-rendered. `.image_font.ron` fonts report the new `ImageFontLayoutValidationError::CharacterRectOutOfBounds` error, or `ImageFontLayoutValidationError::InvertedCharacterRect` for a `Manual` rectangle whose `min` corner is past its `max` corner. BMFont fonts report the new `BmFontLoadError::CharacterRectOutOfBounds` error.
- `ImageFontPlugin` with the default `ui` feature no longer crashes apps that don't add Bevy's `UiPlugin`, such as headless apps, apps using `MinimalPlugins` or apps with only sprite text, with a missing `UiScale` resource error.
- When one of an `ImageFontSpriteText`'s glyph sprites is despawned, the text now spawns a new sprite for that character the next time its text or settings change. Before, that character was never drawn again and an "An ImageFontSpriteText unexpectedly failed" error was logged on every change.
- Changing `UiScale` no longer renders all image font text again. Pre-rendered UI text still resizes with the UI scale.
- Pre-rendered text with a very small `font_height` now renders as an image at least 1 pixel wide and tall, instead of an empty image the GPU rejects. A `font_height` that is zero, negative, NaN or infinite is reported as the new `ImageFontRenderError::InvalidFontHeight` error and leaves the text's previous image in place, instead of producing an invalid image or using up memory on a huge one.
- BMFont fonts with a character on a page the font file doesn't list now fail to load with a `BmFontLoadError::BmFontError` error naming the character and page, instead of crashing the font loader. In builds with `panic = "abort"`, this used to abort the app.
- Pre-rendering text with a font whose texture isn't in `Assets<Image>`, such as a texture removed with `Assets::remove` or a hand-built `ImageFont` with a handle to an image that was never added, now logs an `ImageFontRenderError::MissingTextureAsset` error instead of crashing the app.
- With the `gizmos` feature, the character bounding boxes of `ImageFontSpriteText` are drawn at each character's own size, instead of all at the size of the text's last character.
- With the `gizmos` feature, the character bounding boxes of a rotated or scaled `ImageFontSpriteText` now rotate and scale with the text, so they line up with the characters.
- `ImageFontSpriteText` lays out long text much faster. The time to lay out a text grew with the square of its length; it now grows in step with it.
- BMFont fonts with many characters and kerning pairs load much faster. The time spent on kerning grew with the number of characters times the number of kerning pairs; it now grows in step with their sum.
- A BMFont file whose name doesn't end in `.txt.fnt`, `.xml.fnt` or `.bin.fnt`, but that is loaded with `BmFontLoader` anyway, for example through a `.meta` file, now fails to load with the new `BmFontLoadError::UnsupportedExtension` error instead of crashing the font loader.
- `ImageFontSpriteText` logs the "ImageFont asset … is not loaded" error once per text while its font is missing. A new text whose font was still loading used to log it again every time the text changed. If the text's font goes missing again after it has rendered, for example when the text switches to a font that isn't loaded yet, the error is logged again.
- Pre-rendered text (`ImageFontPreRenderedText`, `ImageFontPreRenderedUiText`) with a font whose texture isn't 8-bit RGBA, such as a 16-bit PNG, now logs the new `ImageFontRenderError::UnsupportedTextureFormat` error and keeps the text's previous image, instead of drawing garbled glyphs.
- `ImageFontSystems` now contains all of the plugin's systems, so configuring the set, such as disabling it with a run condition or ordering your systems around it, also applies to the system that updates texts when their font changes and to the `gizmos` feature's drawing systems.
- `ImageFontSpriteText` characters are drawn at their new position in the same frame the text is set up or changed. They used to sometimes show at their old position, or at the origin, for one frame.
- Pre-rendered text made only of characters with no width and no advance now renders as a transparent image at least 1 pixel wide, instead of an empty image the GPU rejects.
- `ImageFontSet` renamed to `ImageFontSystems` to match Bevy's convention ([#34])
- Removing `ImageFontSpriteText` from an entity now removes its character sprites. The text used to stay on screen after the component was removed.
- `ImageFontSpriteText` with `letter_spacing` now draws each character where its spacing places it, so the text lines up with its anchor and matches pre-rendered text with the same spacing. Each character used to be shifted right by half the letter spacing. With the `gizmos` feature, the character bounding boxes no longer include the letter spacing.
- Pre-rendering text with a font texture that has no pixel data in `Assets<Image>`, such as one loaded with only `RenderAssetUsages::RENDER_WORLD`, or less data than its size needs, now reports the new `ImageFontRenderError::MissingTextureData` error instead of `ImageFontRenderError::UnknownError`.
- Pre-rendered text (`ImageFontPreRenderedText`, `ImageFontPreRenderedUiText`) now uses the font's `image_sampler`, like sprite text already did. A font loaded with a linear sampler draws smooth pre-rendered text, both when the text is scaled by `font_height` and when the image is scaled or rotated on screen; before, pre-rendered text was always drawn with a nearest sampler. A font with `ImageSampler::Default` follows the default sampler of the app's `ImagePlugin`. See the new `samplers` example.
- Text spawned before its font has finished loading, such as text spawned in `Startup` with a font from `AssetServer::load`, no longer logs an error, for both sprite text and pre-rendered text. The font not being loaded yet is logged at debug level instead, and the text is rendered once the font loads, as before.
- `ImageFontSpriteText` now requires `Transform`, so text spawned without one, as in the README's example, gets a transform its characters follow. Its characters used to ignore the text's position, and Bevy warned about the text missing a `GlobalTransform` (B0004).
- The character sprites of `ImageFontSpriteText` now have a z scale of 1 instead of 0, so their `Transform` and `GlobalTransform` can be inverted. Inverting them, as when converting a point into a character's local space, gave NaN or infinite values.
- `ImageFontPreRenderedText` whose glyphs reach past the edges of the text, such as a `j` that hangs to the left or the outline of an outlined BMFont font, is now positioned by its `Anchor` the same way as `ImageFontSpriteText`. It used to be shifted by the overhanging part, a few pixels at native size and more when scaled by `font_height`. The plugin now updates the entity's `Anchor` to the matching point of the rendered image, so reading `Anchor` back gives that adjusted value; setting a new `Anchor` still anchors the text as usual.
- `ImageFontSpriteText` now draws each character in front of the ones before it, so where characters overlap, such as an outline reaching into the previous character, the later one is drawn on top, as in pre-rendered text. Which one ended up on top used to be unpredictable.
- Where the soft edges of characters overlap in `ImageFontPreRenderedText` and `ImageFontPreRenderedUiText`, such as kerned pairs or text with negative letter spacing, they now blend to the same colors as in `ImageFontSpriteText`. The same goes for the edges of outlines drawn with `outline_color`.
- The examples no longer sometimes show no text because a font never finishes loading, which happened mostly with multi-page BMFont fonts on a busy machine. They now set up their `bevy_asset_loader` asset collections with `app.world_mut().init_collection::<…>()` (from `AssetCollectionWorld`) instead of `App::init_collection`, which can cancel an asset's load. If you copied the examples' `App::init_collection` call, make the same change, or load the collection in a `bevy_asset_loader` loading state.

### Removed

- `BmFontLoadError::PackedUnsupported`, since packed BMFont fonts are now supported.
- `ImageFontRenderError::ImageConversion`, which was never returned.
- `ImageFontRenderError::CopyFailure`, which pre-rendering no longer returns, since drawing a glyph can no longer fail.
- `ImageFontRenderError::UnknownError`. The only error it was returned for is now reported as `ImageFontRenderError::MissingTextureData`.

[#16]: https://github.com/ilyvion/bevy_image_font/issues/16
[#29]: https://github.com/ilyvion/bevy_image_font/issues/29
[#34]: https://github.com/ilyvion/bevy_image_font/pull/34

## [0.13.0] - 2026-11-12

### Changed

- Crate updated to target Bevy 0.20.
  - On Bevy 0.20, scenes with thousands of `ImageFontPreRenderedText` entities render much more slowly than on Bevy 0.19, because each text has its own image. See "Known Limitations" in the README for workarounds.
- `ImageFontSpriteText` glyphs are now snapped to whole pixels. Text whose anchor would otherwise put glyph edges between pixels may be positioned up to one pixel differently than before.

### Fixed

- `ImageFontSpriteText` text placed on half-pixel positions (e.g. odd-width text with a centered anchor) no longer renders with gaps, stretched columns, or stray lines from neighboring glyphs.

## [0.12.0] - 2026-11-12

### Changed

- Crate updated to target Bevy 0.19.
- The `gizmos` feature now enables the `atlas_sprites` feature.
- Dependencies are now only pulled in by the features that need them, reducing the dependency tree when not all features are enabled. `bevy_sprite_render` and `bevy_ui_render` are no longer dependencies. (PR [#31], thank you [Thanos1716](https://github.com/Thanos1716)!)

[#31]: https://github.com/ilyvion/bevy_image_font/pull/31

## [0.11.0] - 2026-02-20

### Fixed

- Adjusted asset loaders to support non-default asset sources (e.g., `source://...` paths). ([#22]) (PR [#27], thank you [GiantBlargg](https://github.com/GiantBlargg)!)

### Changed

- Crate updated to target Bevy 0.18. ([#26]) (PR [#27], thank you [GiantBlargg](https://github.com/GiantBlargg)!)

[#22]: https://github.com/ilyvion/bevy_image_font/issues/22
[#26]: https://github.com/ilyvion/bevy_image_font/issues/26
[#27]: https://github.com/ilyvion/bevy_image_font/pull/27

## [0.10.0] - 2026-01-06

### Added

- **BMF kerning support:** Kerning pairs from BMF files are now parsed and applied during text rendering. This improves the visual appearance of text by adjusting spacing between specific character pairs according to the font's kerning data.
- The `ImageFontCharacter` struct now includes a `kernings` field, and the rendering pipeline (including both `atlas_sprites` and `rendered` modes) applies kerning adjustments between character pairs.

### Changed

- Crate updated to target Bevy 0.17.
- The text rendering logic in both sprite-based and pre-rendered modes now takes BMF kerning into account when positioning characters.

### Fixed

- Fixed a bug where text rendered with `bevy_image_font` would not update its size when `UiScale` changed, unless the text itself was also changed ([#17]). Now, all text is properly re-rendered when the UI scale changes.

[#17]: https://github.com/ilyvion/bevy_image_font/issues/17

## [0.9.0] - 2025-05-13

### Added

- `LetterSpacing` enum to allow customizable kerning between characters.
- `letter_spacing` field to `ImageFontSpriteText` for individual entity customization.
- Example in `atlased_sprite` to demonstrate `LetterSpacing` usage.
- Support for fonts that span multiple texture pages.
- `BmFontLoader` for loading bitmap font file formats (`txt.fnt`, `xml.fnt`, `bin.fnt`).
- Example (`bmf.rs`) for rendering bitmap fonts (`txt.fnt`, `xml.fnt`, `bin.fnt`). Uses multilingual pangrams to test font rendering in various scripts.
- Introduced `AtlasSpritesGizmoConfigGroup` for global configuration of debug rendering options.
- Gizmos can now be toggled per-entity via `ShowAtlasSpritesGizmos`.

### Changed

- Crate updated to target Bevy 0.16.
- Updated text rendering calculations to account for `letter_spacing`.
- No longer repeatedly prints error for missing font assets.
- `ImageFont` now supports multiple textures instead of a single one. (Currently only supported by `.fnt` definitions)
- Gizmos are now governed by settings in `AtlasSpritesGizmoConfigGroup`.

### Removed

- `ImageFntFontLoader` font loader, replaced by `BmFontLoader`.

### Breaking Changes

- `ImageFont` had two fields change name and type, `atlas_layout`→`atlas_layouts` and `texture`→`textures` and are now `Vec`s of their former type.
- Made most public types that are likely to be expanded with more values or variants in the near future `#[non_exhaustive]` to avoid that being a breaking change. These all implement `Default` and instances can thus still be created. Exact list of types changed below:
  - `atlas_sprites::ImageFontSpriteText`
  - `ImageFont`
  - `ImageFontText`
  - `loader::ImageFontLayout`
  - `loader::ImageFontLoaderSettings`
  - `rendered::ImageFontPreRenderedText`
  - `rendered::ImageFontPreRenderedUiText`
- Types have been moved:
  - `bevy_image_font::atlas_sprites::ScalingMode` to `bevy_image_font::ImageFontScalingMode`
  - `bevy_image_font::atlas_sprites::ImageFontGizmoData` to `bevy_image_font::atlas_sprites::gizmos::ImageFontGizmoData`
- `bevy_image_font::atlas_sprites::render_sprite_gizmos` is no longer part of the public API.

## [0.8.0] - 2025-01-24

### Added

- **Scaling Customization**:
  - Introduced the `ScalingMode` enum with options (`Truncated`, `Rounded`, `Smooth`) for controlling glyph scaling behavior in text rendering.
  - Enabled support for floating-point glyph dimensions to allow sub-pixel rendering.

### Changed

- **Rendering Precision**:
  - Replaced integer-based scaling (`u32`) with floating-point calculations (`f32`) to improve rendering precision.
  - Refactored text rendering logic to integrate the `ScalingMode` enum.

- **Code Cleanup**:
  - Removed all deprecated annotations and legacy comments associated with `ImageFontDescriptor`.

### Removed

- **Deprecated Fields and Types**:
  - Removed deprecated public fields `image` and `layout` from `ImageFontDescriptor`. Use accessor methods (`image`, `layout`) to retrieve their values.
  - Removed the deprecated type alias `ImageFontSettings`.
  - Removed unused error variants `EmptyImagePath` and `EmptyLayoutString`.

## [0.7.1] - 2025-01-24

### Added

- **Validation and Accessors**:
  - Introduced `ImageFontDescriptor::new` for creating validated instances.
  - Added accessor methods (`image`, `layout`) for retrieving the values of deprecated public fields.
  - Added `ValidationError` to `ImageFontLoadError` for encapsulating validation issues.

- **Core System Tests**:
  - Added tests for the `sync_texts_with_font_changes` system to validate:
    - Correct handling of `AssetEvent` variants.
    - Accurate change detection for `ImageFontText` components when their respective `ImageFont` is changed.

- **Component and Layout Tests**:
  - Introduced test modules for `ImageFontDescriptor` and `ImageFontLayout`:
    - Verified `ImageFontDescriptor::new` creation and validation logic.
    - Tested `ImageFontLayout`'s character map generation for all layout types (`Automatic`, `Manual`, `ManualMonospace`).
    - Added tests for edge cases like repeated characters and invalid image dimensions.

- **Loader Tests**:
  - Comprehensive coverage for `ImageFontLoader` functionality:
    - Validated `read_and_validate_font_descriptor` for proper descriptor parsing and validation.
    - Ensured `descriptor_to_character_map_and_layout` handles both valid and invalid inputs.

- **Integration Tests**:
  - Verified the behavior of `ImageFontPlugin` integration with the Bevy framework:
    - Tested asset loading setup.
    - Confirmed correct registration of `ImageFont` and `ImageFontText` types with the reflection system.
  - Ensured correctness of `ImageFont::filter_string` and its integration with layout character maps.

### Changed

- **Field Deprecation**:
  - Marked `ImageFontDescriptor` fields (`image` and `layout`) as deprecated, with a plan to make them private in version 8.0.
  - Updated documentation to guide users toward using `new`, `image`, and `layout` methods.

- **Gizmo Debugging**:
  - Added green cross markers to `render_sprite_gizmos` for enhanced visual debugging of sprite positions.

### Fixed

- Resolved an issue where incorrect width and anchor calculations caused text misalignment ([#10]).
- `ImageFontGizmoData` was not being updated in `update_existing_sprites`.

[#10]: https://github.com/ilyvion/bevy_image_font/issues/10

### Deprecated

- **Error Variants**:
  - Deprecated `ImageFontLoadError::EmptyImagePath` and `ImageFontLoadError::EmptyLayoutString` in favor of the `ValidationError` variant.

### Notes

- These changes improve the `ImageFontDescriptor` API by moving toward an encapsulated design while maintaining backward compatibility until version 8.0.

## [0.7.0] - 2025-01-01

### Added

#### Features

- Introduced the `rendered` feature for text rendering to `Sprite` and `ImageNode` components, using `ImageFontPreRenderedText` and `ImageFontPreRenderedUiText`.
- Added the **`atlas_sprites`** feature to enable text rendering with individual sprites for each character via a texture atlas. Includes:
  - `ImageFontSpriteText` component for sprite-based text rendering with configurable color and anchor.
  - Optional gizmo rendering via the `gizmos` feature.
- Introduced `ImageFontLoaderSettings` to allow custom `ImageSampler` specification for font asset loading.
- Added `ImageFontTextData` for tracking sprite-entity relationships and optimizing updates.
- Introduced a `validate` method to `ImageFontSettings` to ensure valid `image` paths and layout strings.

#### Documentation

- Enabled comprehensive documentation for all features on `docs.rs`, utilizing `doc_cfg` and `doc_auto_cfg` features.
- Expanded inline documentation for:
  - `ImageFont` and its fields (`atlas_layout`, `texture`, `atlas_character_map`).
  - `ImageFontLayout` variants and layout methods.
  - `ImageFontSettings`, detailing paths and layout mappings.
  - Error enums (`ImageFontLoadError` and `ImageFontRenderError`) with explanations of failure scenarios.
- Enhanced documentation for `ImageFontPlugin`, including usage examples and feature descriptions.

#### Tooling

- Added stricter linting rules in `Cargo.toml` to improve code quality.
- Added Rust lint configuration to `Cargo.toml`.
- Added the `camino` crate (version 1.1.9) with `serde1` feature for robust UTF-8 path handling.

### Changed

#### Core Library

- Removed `pub use` statements for `rendered` and `atlas_sprites` modules in `src/lib.rs`:
  - Users must now import items from these modules.

#### Examples

- Adjusted imports in `atlased_sprite.rs`, `rendered_sprite.rs`, and `rendered_ui.rs` to reflect the removal of `pub use` statements

#### Refactoring

- Refactored text rendering systems into the `rendered` module, conditional on the `rendered` feature.
- Renamed examples for clarity:
  - `sprite.rs` to `rendered_sprite.rs`.
  - `bevy_ui.rs` to `rendered_ui.rs`.

#### Features and APIs

- Made internal rendering text function private.
- Updated `Cargo.toml` to make the `image` dependency optional, activated only with the `rendered` feature.
- Replaced `PathBuf` with `Utf8PathBuf` in `ImageFontSettings` for stricter validation and compatibility with non-ASCII paths.
- Updated error messages in `ImageFontLoader` for better diagnostics.

### Fixed

- Resolved inconsistencies in type annotations, parameter naming, and error handling across core modules.
- Corrected link to `rendered_sprite.rs` in the "Note on Pixel Accuracy" section.

### Removed

- Removed redundant font setup logic from individual examples, consolidating it into a reusable `common` module.

### Breaking Changes

- Renamed `ImageFontSpriteText` to `ImageFontPreRenderedText` and `ImageFontUiText` to `ImageFontPreRenderedUiText`.
- Users of the library will need to update their import paths for components and related types from the `rendered` and `atlas_sprites` modules rather than from the root.

## [0.6.0] - 2024-12-31

### Added

- `ImageFontSpriteText` and `ImageFontUiText` were added as replacements for `ImageFontBundle` and `ImageFontUiBundle`. These now use Bevy 0.15's new required components to ensure that the entity has the components required to show the image font text.

### Changed

- Crate updated to target Bevy 0.14.

### Removed

- `ImageFontBundle` and `ImageFontUiBundle` have been removed.

## [0.5.1] - 2024-12-30

### Fixed

- Accidentally left behind some old repo links to the previous maintainer's repo.

## [0.5.0] - 2024-12-30

### Changed

- Crate renamed from `extol_image_font` to `bevy_image_font` and has a new maintainer.
- Crate updated to target Bevy 0.14.

### Fixed

- Only declare `ImageFontUiBundle` when feature `ui` is enabled, as it's useless otherwise and because `ImageBundle` is unavailable without `bevy`'s `bevy_ui` feature enabled.
- Clarify why text might sometimes render blurry in README. Update `sprite` example to illustrate work-arounds.

## [0.4.0] - 2024-04-04

- First public release; prior versions are not on Cargo.

[unreleased]: https://github.com/ilyvion/bevy_image_font/compare/v0.14.0...HEAD
[0.14.0]: https://github.com/ilyvion/bevy_image_font/compare/v0.13.0...v0.14.0
[0.13.0]: https://github.com/ilyvion/bevy_image_font/compare/v0.12.0...v0.13.0
[0.12.0]: https://github.com/ilyvion/bevy_image_font/compare/v0.11.0...v0.12.0
[0.11.0]: https://github.com/ilyvion/bevy_image_font/compare/v0.10.0...v0.11.0
[0.10.0]: https://github.com/ilyvion/bevy_image_font/compare/0.9.0...v0.10.0
[0.9.0]: https://github.com/ilyvion/bevy_image_font/compare/0.8.0...0.9.0
[0.8.0]: https://github.com/ilyvion/bevy_image_font/compare/0.7.1...0.8.0
[0.7.1]: https://github.com/ilyvion/bevy_image_font/compare/0.7.0...0.7.1
[0.7.0]: https://github.com/ilyvion/bevy_image_font/compare/0.6.0...0.7.0
[0.6.0]: https://github.com/ilyvion/bevy_image_font/compare/0.5.1...0.6.0
[0.5.1]: https://github.com/ilyvion/bevy_image_font/compare/0.5.0...0.5.1
[0.5.0]: https://github.com/ilyvion/bevy_image_font/compare/v0.4.0...0.5.0
[0.4.0]: https://github.com/ilyvion/bevy_image_font/releases/tag/v0.4.0
