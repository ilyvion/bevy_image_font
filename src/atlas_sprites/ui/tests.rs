#![allow(clippy::unwrap_used, reason = "test code panics to indicate errors")]

use bevy_app::App;
use bevy_asset::{Assets, Handle};
use bevy_color::palettes::css;
use bevy_ecs::hierarchy::Children;
use bevy_image::{Image, TextureAtlas, TextureAtlasLayout};
use bevy_math::Rot2;
use bevy_transform::components::Transform;
use bevy_ui::{ComputedNode, UiScale, UiStack, UiTransform, Val2};

use super::super::{ImageFontGlyph, ImageFontGlyphOutline, ImageFontSpriteText};
use super::*;
use crate::tests::utils::{
    BMFONT_LINE_HEIGHT, add_ui_layout, assert_in_image_font_set, initialize_app_with_font,
    wait_until_loaded,
};
use crate::{ImageFont, TextJustify, TextMeasureSettings};

/// Loads the font at `path` and waits until it is loaded.
fn app_with_font(path: &str) -> (App, Handle<ImageFont>) {
    let (mut app, font) = initialize_app_with_font(path);
    wait_until_loaded(&mut app, &font);
    (app, font)
}

/// Spawns UI text drawing `image_font_text` with `ui_text`, and updates `app`
/// once so it is drawn.
fn spawn_ui_text(
    app: &mut App,
    image_font_text: ImageFontText,
    ui_text: ImageFontUiText,
) -> Entity {
    let entity = app.world_mut().spawn((image_font_text, ui_text)).id();
    app.update();
    entity
}

/// The child entities the UI text `entity` is drawn with.
fn data(app: &App, entity: Entity) -> &ImageFontUiTextData {
    app.world().get::<ImageFontUiTextData>(entity).unwrap()
}

/// The size in logical pixels of `val`, which must be in pixels.
fn px(val: Val) -> f32 {
    let Val::Px(px) = val else {
        panic!("expected a size in pixels, got {val:?}");
    };
    px
}

/// The rectangle the node of `entity` is placed at within its parent.
fn node_rect(app: &App, entity: Entity) -> Rect {
    let node = app.world().get::<Node>(entity).unwrap();
    assert_eq!(node.position_type, PositionType::Absolute);
    let min = Vec2::new(px(node.left), px(node.top));
    Rect::from_corners(min, min + Vec2::new(px(node.width), px(node.height)))
}

/// The image node of `entity`.
fn image_node(app: &App, entity: Entity) -> &ImageNode {
    app.world().get::<ImageNode>(entity).unwrap()
}

/// The size of the glyph `texture_atlas` points to, in its texture.
fn atlas_rect_size(app: &App, texture_atlas: &TextureAtlas) -> Vec2 {
    let layouts = app.world().resource::<Assets<TextureAtlasLayout>>();
    layouts.get(&texture_atlas.layout).unwrap().textures[texture_atlas.index]
        .size()
        .as_vec2()
}

/// The font the text `entity` is drawn with.
fn text_font(app: &App, entity: Entity) -> &ImageFont {
    let world = app.world();
    let handle = &world.get::<ImageFontText>(entity).unwrap().font;
    world.resource::<Assets<ImageFont>>().get(handle).unwrap()
}

#[test]
fn a_glyph_node_is_placed_at_its_glyph_offset_from_the_top_left_of_the_line_box() {
    let (mut app, font) = app_with_font("bmf.txt.fnt");
    let entity = spawn_ui_text(
        &mut app,
        ImageFontText::default().text("A").font(font),
        ImageFontUiText::default(),
    );

    // `A` is 23 by 23, drawn 1 to the left of the pen and 6 below the top of
    // its line.
    let glyphs = &data(&app, entity).glyphs;
    assert_eq!(glyphs.len(), 1);
    assert_eq!(node_rect(&app, glyphs[0]), Rect::new(-1.0, 6.0, 22.0, 29.0));
}

#[test]
fn glyph_nodes_are_placed_where_sprite_text_anchored_at_its_top_left_places_its_sprites() {
    let (mut app, font) = app_with_font("bmf.txt.fnt");
    let image_font_text = ImageFontText::default()
        .text("AV\n.a")
        .font(font)
        .font_height(72.0)
        .justify(TextJustify::Center);
    let sprite_entity = app
        .world_mut()
        .spawn((
            image_font_text.clone(),
            ImageFontSpriteText::default().anchor(Anchor::TOP_LEFT),
        ))
        .id();
    let ui_entity = spawn_ui_text(&mut app, image_font_text, ImageFontUiText::default());

    let world = app.world();
    let sprites = &world
        .get::<super::super::ImageFontTextData>(sprite_entity)
        .unwrap()
        .sprites;
    let glyphs = &data(&app, ui_entity).glyphs;
    assert_eq!(glyphs.len(), 4);
    assert_eq!(sprites.len(), glyphs.len());
    for (&sprite_entity, &glyph) in sprites.iter().zip(glyphs) {
        let sprite = world.get::<Sprite>(sprite_entity).unwrap();
        let transform = world.get::<Transform>(sprite_entity).unwrap();
        let texture_atlas = sprite.texture_atlas.as_ref().unwrap();
        let size = atlas_rect_size(&app, texture_atlas) * transform.scale.truncate();
        let center = transform.translation.truncate() * Vec2::new(1.0, -1.0);

        assert_eq!(node_rect(&app, glyph), Rect::from_center_size(center, size));
        let image_node = image_node(&app, glyph);
        assert_eq!(image_node.image, sprite.image);
        assert_eq!(image_node.texture_atlas.as_ref(), Some(texture_atlas));
    }
}

#[test]
#[expect(
    clippy::cast_precision_loss,
    reason = "the font metrics are small numbers"
)]
fn the_line_box_is_the_measured_size_of_the_text_and_holds_the_glyph_nodes() {
    let (mut app, font) = app_with_font("bmf.txt.fnt");
    let image_font_text = ImageFontText::default()
        .text("AV\n.a")
        .font(font)
        .font_height(72.0);
    let ui_text = ImageFontUiText::default().letter_spacing(LetterSpacing::Pixel(2));
    let entity = spawn_ui_text(&mut app, image_font_text.clone(), ui_text.clone());

    let layouts = app.world().resource::<Assets<TextureAtlasLayout>>();
    let measured = text_font(&app, entity)
        .measure(&image_font_text, &ui_text, layouts)
        .unwrap();
    // Two lines at twice the font's line height.
    assert_eq!(measured.y, (4 * BMFONT_LINE_HEIGHT) as f32);

    let data = data(&app, entity);
    let world = app.world();
    let line_box = world.get::<Node>(data.line_box).unwrap();
    assert_eq!(Vec2::new(px(line_box.width), px(line_box.height)), measured);
    assert_eq!(
        world.get::<ChildOf>(data.line_box).unwrap().parent(),
        entity
    );
    for &glyph in &data.glyphs {
        assert_eq!(world.get::<ChildOf>(glyph).unwrap().parent(), data.line_box);
    }
}

#[test]
fn ui_text_is_measured_with_its_scaling_mode() {
    let (mut app, font) = app_with_font("bmf.txt.fnt");
    // Scaling by 1.5 makes advances fractional, which truncating changes.
    let image_font_text = ImageFontText::default()
        .text("AV.")
        .font(font)
        .font_height(54.0);
    let ui_text = ImageFontUiText::default().scaling_mode(ImageFontScalingMode::Truncated);
    let entity = spawn_ui_text(&mut app, image_font_text.clone(), ui_text.clone());

    let layouts = app.world().resource::<Assets<TextureAtlasLayout>>();
    let image_font = text_font(&app, entity);
    let measured = image_font
        .measure(
            &image_font_text,
            TextMeasureSettings::from(&ui_text),
            layouts,
        )
        .unwrap();
    let scaled_as_a_whole = image_font
        .measure(&image_font_text, TextMeasureSettings::default(), layouts)
        .unwrap();
    assert_ne!(measured, scaled_as_a_whole);

    let line_box = app
        .world()
        .get::<Node>(data(&app, entity).line_box)
        .unwrap();
    assert_eq!(px(line_box.width), measured.x);
}

#[test]
fn the_text_node_is_sized_by_its_line_box_and_follows_ui_scale_without_new_layout() {
    let (mut app, font) = app_with_font("bmf.txt.fnt");
    add_ui_layout(&mut app);
    let image_font_text = ImageFontText::default().text("AV\n.a").font(font);
    let entity = spawn_ui_text(
        &mut app,
        image_font_text.clone(),
        ImageFontUiText::default(),
    );

    let layouts = app.world().resource::<Assets<TextureAtlasLayout>>();
    let measured = text_font(&app, entity)
        .measure(&image_font_text, &ImageFontUiText::default(), layouts)
        .unwrap();
    assert_eq!(
        app.world().get::<ComputedNode>(entity).unwrap().size,
        measured
    );
    let glyph = data(&app, entity).glyphs[0];
    let glyph_node = app.world().get::<Node>(glyph).unwrap().clone();

    app.world_mut().resource_mut::<UiScale>().0 = 2.;
    app.update();

    assert_eq!(
        app.world().get::<ComputedNode>(entity).unwrap().size,
        measured * 2.,
        "the node's physical size should follow `UiScale`"
    );
    assert_eq!(
        app.world().get::<Node>(glyph).unwrap(),
        &glyph_node,
        "the glyph nodes are in logical pixels, which `UiScale` doesn't change"
    );
}

#[test]
fn outline_color_draws_outline_nodes_below_every_glyph_node() {
    let (mut app, font) = app_with_font("tests/channels_outline.txt.fnt");
    add_ui_layout(&mut app);
    let entity = spawn_ui_text(
        &mut app,
        ImageFontText::default().text("AB").font(font),
        ImageFontUiText::default()
            .color(css::BLUE)
            .outline_color(Color::from(css::RED)),
    );
    let layers = text_font(&app, entity).outline_layers[0].clone().unwrap();
    let data = data(&app, entity).clone();
    let world = app.world();

    assert_eq!(data.glyphs.len(), 2);
    assert_eq!(data.outlines.len(), 2);
    for (index, (&glyph, &outline)) in data.glyphs.iter().zip(&data.outlines).enumerate() {
        let glyph_image = image_node(&app, glyph);
        let outline_image = image_node(&app, outline);
        assert_eq!(glyph_image.image, layers.glyph);
        assert_eq!(glyph_image.color, Color::from(css::BLUE));
        assert_eq!(outline_image.image, layers.outline);
        assert_eq!(outline_image.color, Color::from(css::RED));
        assert_eq!(outline_image.texture_atlas, glyph_image.texture_atlas);
        assert_eq!(node_rect(&app, outline), node_rect(&app, glyph));

        assert!(world.get::<ImageFontGlyphOutline>(glyph).is_none());
        assert!(world.get::<ImageFontGlyphOutline>(outline).is_some());
        assert_eq!(world.get::<ImageFontGlyph>(glyph).unwrap().index, index);
        assert_eq!(world.get::<ImageFontGlyph>(outline).unwrap().index, index);
    }

    let stack = &world.resource::<UiStack>().uinodes;
    let position = |entity| stack.iter().position(|&node| node == entity).unwrap();
    let highest_outline = data.outlines.iter().copied().map(position).max().unwrap();
    let lowest_glyph = data.glyphs.iter().copied().map(position).min().unwrap();
    assert!(highest_outline < lowest_glyph);
    assert!(position(data.glyphs[0]) < position(data.glyphs[1]));
}

#[test]
fn a_replaced_glyph_node_is_stacked_in_text_order() {
    let (mut app, font) = app_with_font("tests/channels_outline.txt.fnt");
    add_ui_layout(&mut app);
    let entity = spawn_ui_text(
        &mut app,
        ImageFontText::default().text("ABA").font(font),
        ImageFontUiText::default().outline_color(Color::from(css::RED)),
    );
    let old_data = data(&app, entity).clone();
    app.world_mut().entity_mut(old_data.glyphs[1]).despawn();
    app.world_mut().entity_mut(old_data.outlines[1]).despawn();

    app.world_mut()
        .get_mut::<ImageFontUiText>(entity)
        .unwrap()
        .color = Color::from(css::BLUE);
    app.update();

    let data = data(&app, entity).clone();
    assert_ne!(data.glyphs[1], old_data.glyphs[1]);
    assert_ne!(data.outlines[1], old_data.outlines[1]);
    let world = app.world();
    let children = world.get::<Children>(data.line_box).unwrap();
    let text_order: Vec<_> = data.outlines.iter().chain(&data.glyphs).copied().collect();
    assert_eq!(**children, text_order);

    let stack = &world.resource::<UiStack>().uinodes;
    let position = |entity| stack.iter().position(|&node| node == entity).unwrap();
    let stack_order: Vec<_> = text_order.iter().copied().map(position).collect();
    assert!(stack_order.is_sorted(), "stack positions {stack_order:?}");
}

#[test]
fn each_glyph_node_has_the_glyph_it_draws() {
    let (mut app, font) = app_with_font("bmf.txt.fnt");
    let entity = spawn_ui_text(
        &mut app,
        ImageFontText::default().text("AV\n.a").font(font),
        ImageFontUiText::default(),
    );

    let glyphs: Vec<_> = data(&app, entity)
        .glyphs
        .iter()
        .map(|&glyph| {
            let component = *app.world().get::<ImageFontGlyph>(glyph).unwrap();
            assert_eq!(
                component.translation,
                node_rect(&app, glyph).min.extend(0.0)
            );
            (
                component.index,
                component.character,
                component.line,
                component.column,
            )
        })
        .collect();
    assert_eq!(
        glyphs,
        [
            (0, 'A', 0, 0),
            (1, 'V', 0, 1),
            (2, '.', 1, 0),
            (3, 'a', 1, 1)
        ]
    );
}

#[test]
fn changed_text_is_drawn_by_the_same_glyph_nodes_and_the_rest_are_despawned() {
    let (mut app, font) = app_with_font("bmf.txt.fnt");
    let entity = spawn_ui_text(
        &mut app,
        ImageFontText::default().text("AVa").font(font),
        ImageFontUiText::default(),
    );
    let old_glyphs = data(&app, entity).glyphs.clone();

    app.world_mut()
        .get_mut::<ImageFontText>(entity)
        .unwrap()
        .text = String::from("VA");
    app.update();

    let image_font = text_font(&app, entity);
    let glyphs = &data(&app, entity).glyphs;
    assert_eq!(glyphs, &old_glyphs[..2]);
    for (&glyph, character) in glyphs.iter().zip(['V', 'A']) {
        assert_eq!(
            image_node(&app, glyph)
                .texture_atlas
                .as_ref()
                .unwrap()
                .index,
            image_font.atlas_character_map[&character].character_index
        );
    }
    assert!(app.world().get_entity(old_glyphs[2]).is_err());
}

#[test]
fn removing_the_ui_text_despawns_its_line_box_and_glyph_nodes() {
    let (mut app, font) = app_with_font("bmf.txt.fnt");
    let entity = spawn_ui_text(
        &mut app,
        ImageFontText::default().text("AV").font(font),
        ImageFontUiText::default(),
    );
    let data = data(&app, entity).clone();

    app.world_mut()
        .entity_mut(entity)
        .remove::<ImageFontUiText>();
    app.update();

    assert!(app.world().get::<ImageFontUiTextData>(entity).is_none());
    for child in data.glyphs.iter().chain([&data.line_box]) {
        assert!(app.world().get_entity(*child).is_err());
    }
    assert!(app.world().get::<Children>(entity).is_none());

    app.world_mut()
        .entity_mut(entity)
        .insert(ImageFontUiText::default());
    app.update();

    assert_eq!(self::data(&app, entity).glyphs.len(), 2);
}

#[test]
fn a_despawned_line_box_is_replaced_on_the_next_setup() {
    let (mut app, font) = app_with_font("bmf.txt.fnt");
    let entity = spawn_ui_text(
        &mut app,
        ImageFontText::default().text("AV").font(font),
        ImageFontUiText::default(),
    );
    let old_line_box = data(&app, entity).line_box;
    app.world_mut().entity_mut(old_line_box).despawn();

    app.world_mut()
        .get_mut::<ImageFontText>(entity)
        .unwrap()
        .text = String::from("AVa");
    app.update();

    let data = data(&app, entity);
    assert_ne!(data.line_box, old_line_box);
    assert!(
        app.world()
            .get::<ImageFontUiLineBox>(data.line_box)
            .is_some()
    );
    assert_eq!(
        app.world().get::<ChildOf>(data.line_box).unwrap().parent(),
        entity
    );
    assert_eq!(data.glyphs.len(), 3);
    for &glyph in &data.glyphs {
        assert_eq!(
            app.world().get::<ChildOf>(glyph).unwrap().parent(),
            data.line_box
        );
    }
}

#[test]
fn text_changes_leave_the_ui_transform_of_glyph_nodes_alone() {
    let (mut app, font) = app_with_font("bmf.txt.fnt");
    let entity = spawn_ui_text(
        &mut app,
        ImageFontText::default().text("AV").font(font),
        ImageFontUiText::default(),
    );
    let glyph = data(&app, entity).glyphs[0];
    let effect = UiTransform {
        translation: Val2::px(3.0, -4.0),
        scale: Vec2::splat(2.0),
        rotation: Rot2::degrees(10.0),
    };
    app.world_mut().entity_mut(glyph).insert(effect);

    app.world_mut()
        .get_mut::<ImageFontUiText>(entity)
        .unwrap()
        .color = Color::from(css::RED);
    app.update();

    assert_eq!(image_node(&app, glyph).color, Color::from(css::RED));
    assert_eq!(app.world().get::<UiTransform>(glyph).unwrap(), &effect);
}

#[test]
fn ui_text_drawn_before_its_font_loads_is_drawn_once_it_loads() {
    let (mut app, font): (App, Handle<ImageFont>) = initialize_app_with_font("bmf.txt.fnt");
    let entity = app
        .world_mut()
        .spawn((
            ImageFontText::default().text("AV").font(font.clone()),
            ImageFontUiText::default(),
        ))
        .id();
    app.update();

    wait_until_loaded(&mut app, &font);
    // The texts of a font that loads are drawn in the frame after.
    app.update();

    assert_eq!(data(&app, entity).glyphs.len(), 2);
    let glyph = data(&app, entity).glyphs[0];
    let texture = &image_node(&app, glyph).image;
    assert!(app.world().resource::<Assets<Image>>().contains(texture));
}

#[test]
fn ui_glyph_systems_are_in_image_font_set() {
    let (mut app, _) = initialize_app_with_font("bmf.txt.fnt");

    assert_in_image_font_set(&mut app, PostUpdate, set_up_ui_glyphs);
}
