#![allow(missing_docs, reason = "tests don't need docs")]
#![recursion_limit = "256"]

mod setup;

#[macro_use]
mod visual_acceptance_testing;

test_case!(rendered, base_alignment);
test_case!(rendered, thirds_alignment:custom_alignment:3);
test_case!(rendered, quarters_alignment:custom_alignment:4);
test_case!(rendered, fifths_alignment:custom_alignment:5);
test_case!(rendered, manual_positioning);
test_case!(rendered, sizes);
test_case!(rendered, spacing);
test_case!(rendered, wrapping);

#[cfg(feature = "bmf")]
mod rendered_bmf {
    test_case!(rendered, multi_line);
    test_case!(rendered, justify);
    test_case!(rendered, bmfont);
    test_case!(rendered, packed_channels);
    test_case!(rendered, outline_colors);
}

#[cfg(all(feature = "atlas_sprites", feature = "bmf"))]
mod sprites_bmf {
    test_case!(sprites, multi_line);
    test_case!(sprites, justify);
    test_case!(sprites, bmfont);
    test_case!(sprites, packed_channels);
    test_case!(sprites, outline_colors);
}

#[cfg(feature = "atlas_sprites")]
mod sprites {
    test_case!(sprites, base_alignment);
    test_case!(sprites, thirds_alignment:custom_alignment:3);
    test_case!(sprites, quarters_alignment:custom_alignment:4);
    test_case!(sprites, fifths_alignment:custom_alignment:5);
    test_case!(sprites, manual_positioning);
    test_case!(sprites, sizes);
    test_case!(sprites, spacing);
    test_case!(sprites, wrapping);
}

#[cfg(all(feature = "atlas_sprites", feature = "ui"))]
mod ui {
    test_case!(ui, base_alignment);
    test_case!(ui, sizes);
    test_case!(ui, spacing);
}

#[cfg(all(feature = "atlas_sprites", feature = "ui", feature = "bmf"))]
mod ui_bmf {
    test_case!(ui, multi_line);
    test_case!(ui, justify);
    test_case!(ui, outline_colors);
}

#[cfg(feature = "ui")]
mod rendered_ui {
    test_case!(rendered_ui, base_alignment);
    test_case!(rendered_ui, sizes);
    test_case!(rendered_ui, spacing);
}

#[cfg(all(feature = "ui", feature = "bmf"))]
mod rendered_ui_bmf {
    test_case!(rendered_ui, multi_line);
    test_case!(rendered_ui, justify);
    test_case!(rendered_ui, outline_colors);
}
