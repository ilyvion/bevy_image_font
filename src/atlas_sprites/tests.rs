#![allow(clippy::unwrap_used, reason = "test code panics to indicate errors")]
#![allow(clippy::expect_used, reason = "test code panics to indicate errors")]

use bevy_app::App;
use bevy_asset::Handle;
use bevy_color::palettes::css;
use bevy_ecs::hierarchy::Children;
use bevy_ecs::query::Added;
use bevy_ecs::system::RunSystemOnce as _;
use bevy_image::Image;
use bevy_log::Level;
use bevy_math::{Vec2, Vec3};
use bevy_transform::components::GlobalTransform;

use super::*;
use crate::tests::utils::{
    BMFONT_BASELINE, BMFONT_LINE_HEIGHT, assert_in_image_font_set, initialize_app_with_font,
    levels_logged, wait_until_failed, wait_until_loaded,
};
use crate::{TextJustify, VerticalAnchor};

/// Loads the font at `path` and spawns sprite text using it.
fn spawn_text(path: &str, text: &str, sprite_text: ImageFontSpriteText) -> (App, Entity) {
    let (mut app, font): (App, Handle<ImageFont>) = initialize_app_with_font(path);
    wait_until_loaded(&mut app, &font);

    let entity = app
        .world_mut()
        .spawn((ImageFontText::default().text(text).font(font), sprite_text))
        .id();
    app.update();

    (app, entity)
}

/// The font used by the text entity.
fn font(app: &App, entity: Entity) -> &ImageFont {
    let world = app.world();
    let handle = &world.get::<ImageFontText>(entity).unwrap().font;
    world.resource::<Assets<ImageFont>>().get(handle).unwrap()
}

/// A child sprite of a text entity.
struct ChildSpriteData {
    /// The child's sprite.
    sprite: Sprite,
    /// The child's transform.
    transform: Transform,
}

/// The glyph sprites and the outline sprites of the text entity.
fn sprites(app: &App, entity: Entity) -> (Vec<ChildSpriteData>, Vec<ChildSpriteData>) {
    let world = app.world();
    let data = world.get::<ImageFontTextData>(entity).unwrap();
    let sprite = |&entity: &Entity| ChildSpriteData {
        sprite: world.get::<Sprite>(entity).unwrap().clone(),
        transform: *world.get::<Transform>(entity).unwrap(),
    };
    (
        data.sprites.iter().map(sprite).collect(),
        data.outline_sprites.iter().map(sprite).collect(),
    )
}

#[test]
fn outline_color_draws_outlines_below_glyphs() {
    let (app, entity) = spawn_text(
        "tests/channels_outline.txt.fnt",
        "AB",
        ImageFontSpriteText::default()
            .color(css::BLUE)
            .outline_color(Color::from(css::RED)),
    );
    let layers = font(&app, entity).outline_layers[0].clone().unwrap();

    let (glyph_sprites, outline_sprites) = sprites(&app, entity);

    assert_eq!(glyph_sprites.len(), 2);
    assert_eq!(outline_sprites.len(), 2);
    for (glyph, outline) in glyph_sprites.iter().zip(&outline_sprites) {
        assert_eq!(glyph.sprite.image, layers.glyph);
        assert_eq!(glyph.sprite.color, Color::from(css::BLUE));
        assert_eq!(outline.sprite.image, layers.outline);
        assert_eq!(outline.sprite.color, Color::from(css::RED));
        assert_eq!(outline.sprite.texture_atlas, glyph.sprite.texture_atlas);
        assert_eq!(
            outline.transform.translation.truncate(),
            glyph.transform.translation.truncate()
        );
        assert_eq!(outline.transform.scale, glyph.transform.scale);
    }
    let lowest_glyph = glyph_sprites
        .iter()
        .map(|glyph| glyph.transform.translation.z)
        .fold(f32::INFINITY, f32::min);
    for outline in &outline_sprites {
        assert!(outline.transform.translation.z < lowest_glyph);
    }
}

#[test]
fn text_wider_than_its_max_width_wraps_onto_more_lines() {
    let (mut app, font): (App, Handle<ImageFont>) =
        initialize_app_with_font("example_font.image_font.ron");
    wait_until_loaded(&mut app, &font);
    let entity = app
        .world_mut()
        .spawn((
            ImageFontText::default()
                .text("aa bb")
                .font(font)
                .font_height(24.0)
                .max_width(25.0),
            ImageFontSpriteText::default().anchor(Anchor::TOP_LEFT),
        ))
        .id();
    app.update();

    let (glyph_sprites, _) = sprites(&app, entity);
    let positions: Vec<_> = glyph_sprites
        .iter()
        .map(|glyph| glyph.transform.translation.truncate())
        .collect();

    // The monospace glyphs are 5 by 12 pixels, scaled to 10 by 24. The space
    // at the wrap is left out, and "bb" starts the second line.
    assert_eq!(positions.len(), 4);
    assert_eq!(positions[1] - positions[0], Vec2::new(10.0, 0.0));
    assert_eq!(positions[2] - positions[0], Vec2::new(0.0, -24.0));
    assert_eq!(positions[3] - positions[2], Vec2::new(10.0, 0.0));
}

#[test]
fn measured_size_is_the_box_the_text_is_anchored_in() {
    let (mut app, font): (App, Handle<ImageFont>) =
        initialize_app_with_font("example_font.image_font.ron");
    wait_until_loaded(&mut app, &font);
    // The monospace glyphs advance 5 pixels plus the spacing of 1, scaled by
    // 1.25 to 7.5 and truncated to 7, and are 12 tall, scaled to 15.
    let text = ImageFontText::default()
        .text("aaa\na")
        .font(font.clone())
        .font_height(15.0);
    let sprite_text = ImageFontSpriteText::default()
        .scaling_mode(ImageFontScalingMode::Truncated)
        .letter_spacing(LetterSpacing::Pixel(1));

    let mut first_glyph_position = |anchor| {
        let entity = app
            .world_mut()
            .spawn((text.clone(), sprite_text.clone().anchor(anchor)))
            .id();
        app.update();
        sprites(&app, entity).0[0].transform.translation.truncate()
    };
    let top_left = first_glyph_position(Anchor::TOP_LEFT);
    let bottom_right = first_glyph_position(Anchor::BOTTOM_RIGHT);

    let world = app.world();
    let size = world
        .resource::<Assets<ImageFont>>()
        .get(&font)
        .unwrap()
        .measure(
            &text,
            &sprite_text,
            world.resource::<Assets<TextureAtlasLayout>>(),
        )
        .unwrap();
    assert_eq!(size, Vec2::new(21.0, 30.0));
    assert_eq!(top_left - bottom_right, Vec2::new(size.x, -size.y));
}

#[test]
fn each_glyph_is_drawn_in_front_of_the_glyphs_before_it() {
    let (app, entity) = spawn_text("bmf.txt.fnt", "AVA\nAV", ImageFontSpriteText::default());

    let (glyph_sprites, _) = sprites(&app, entity);

    assert_eq!(glyph_sprites.len(), 5);
    for pair in glyph_sprites.windows(2) {
        assert!(
            pair[1].transform.translation.z > pair[0].transform.translation.z,
            "{} is not in front of {}",
            pair[1].transform.translation.z,
            pair[0].transform.translation.z
        );
    }
}

#[test]
fn every_outline_is_drawn_behind_every_glyph_in_long_text() {
    let text = "AB".repeat(500);
    let (app, entity) = spawn_text(
        "tests/channels_outline.txt.fnt",
        &text,
        ImageFontSpriteText::default().outline_color(Color::from(css::RED)),
    );

    let (glyph_sprites, outline_sprites) = sprites(&app, entity);

    let lowest_glyph = glyph_sprites
        .iter()
        .map(|glyph| glyph.transform.translation.z)
        .fold(f32::INFINITY, f32::min);
    let highest_outline = outline_sprites
        .iter()
        .map(|outline| outline.transform.translation.z)
        .fold(f32::NEG_INFINITY, f32::max);
    assert!(highest_outline < lowest_glyph);
}

#[test]
fn outline_sprites_follow_the_outline_color() {
    let (mut app, entity) = spawn_text(
        "tests/channels_outline.txt.fnt",
        "AB",
        ImageFontSpriteText::default(),
    );
    let texture = font(&app, entity).textures[0].clone();
    let layers = font(&app, entity).outline_layers[0].clone().unwrap();

    let (glyph_sprites, outline_sprites) = sprites(&app, entity);
    assert_eq!(outline_sprites.len(), 0);
    assert!(
        glyph_sprites
            .iter()
            .all(|glyph| glyph.sprite.image == texture)
    );

    app.world_mut()
        .get_mut::<ImageFontSpriteText>(entity)
        .unwrap()
        .outline_color = Some(css::RED.into());
    app.update();

    let (glyph_sprites, outline_sprites) = sprites(&app, entity);
    assert_eq!(outline_sprites.len(), 2);
    assert!(
        glyph_sprites
            .iter()
            .all(|glyph| glyph.sprite.image == layers.glyph)
    );

    let outline_entities = app
        .world()
        .get::<ImageFontTextData>(entity)
        .unwrap()
        .outline_sprites
        .clone();
    app.world_mut()
        .get_mut::<ImageFontSpriteText>(entity)
        .unwrap()
        .outline_color = None;
    app.update();

    let (glyph_sprites, outline_sprites) = sprites(&app, entity);
    assert_eq!(outline_sprites.len(), 0);
    assert!(
        glyph_sprites
            .iter()
            .all(|glyph| glyph.sprite.image == texture)
    );
    for outline_entity in outline_entities {
        assert!(app.world().get_entity(outline_entity).is_err());
    }
}

#[test]
fn sprites_switch_texture_when_their_character_moves_to_another_texture() {
    // `A` and `B` are packed into different channels, so they are drawn from
    // different textures.
    let (mut app, entity) = spawn_text(
        "tests/channels_packed.txt.fnt",
        "AB",
        ImageFontSpriteText::default(),
    );

    app.world_mut()
        .get_mut::<ImageFontText>(entity)
        .unwrap()
        .text = String::from("BA");
    app.update();

    let image_font = font(&app, entity);
    let (glyph_sprites, _) = sprites(&app, entity);
    for (glyph, character) in glyph_sprites.iter().zip(['B', 'A']) {
        let page_index = image_font.atlas_character_map[&character].page_index;
        assert_eq!(
            glyph.sprite.image, image_font.textures[page_index],
            "{character}"
        );
        assert_eq!(
            glyph.sprite.texture_atlas.as_ref().unwrap().layout,
            image_font.atlas_layouts[page_index],
            "{character}"
        );
    }
}

/// Marks a sprite that [`insert_marker_on_new_sprites`] saw.
#[derive(Component)]
struct SeenSprite;

/// Queues an `insert` on every newly added sprite, like Bevy's sprite
/// rendering does, running in `PostUpdate` alongside [`set_up_sprites`]
/// without seeing its commands applied.
fn insert_marker_on_new_sprites(mut commands: Commands, sprites: Query<Entity, Added<Sprite>>) {
    for entity in &sprites {
        commands.entity(entity).insert(SeenSprite);
    }
}

#[test]
fn removing_a_new_sprite_does_not_break_other_systems_inserting_on_it() {
    let (mut app, entity) = spawn_text("bmf.txt.fnt", "A", ImageFontSpriteText::default());
    app.add_systems(
        PostUpdate,
        insert_marker_on_new_sprites.after_ignore_deferred(set_up_sprites),
    );

    app.world_mut()
        .get_mut::<ImageFontText>(entity)
        .unwrap()
        .text = String::from("AV");
    app.update();
    let removed_sprite = app
        .world()
        .get::<ImageFontTextData>(entity)
        .unwrap()
        .sprites[1];

    app.world_mut()
        .get_mut::<ImageFontText>(entity)
        .unwrap()
        .text = String::from("A");
    app.update();

    assert!(app.world().get_entity(removed_sprite).is_err());
    let (glyph_sprites, _) = sprites(&app, entity);
    assert_eq!(glyph_sprites.len(), 1);
}

#[test]
fn text_with_a_missing_atlas_layout_gets_no_sprites() {
    let (mut app, font): (App, Handle<ImageFont>) = initialize_app_with_font("bmf.txt.fnt");
    wait_until_loaded(&mut app, &font);
    let layout = app
        .world()
        .resource::<Assets<ImageFont>>()
        .get(&font)
        .unwrap()
        .atlas_layouts[0]
        .clone();
    app.world_mut()
        .resource_mut::<Assets<TextureAtlasLayout>>()
        .remove(&layout);

    let entity = app
        .world_mut()
        .spawn((
            ImageFontText::default().text("AB").font(font),
            ImageFontSpriteText::default(),
        ))
        .id();
    app.update();

    let (glyph_sprites, outline_sprites) = sprites(&app, entity);
    assert!(glyph_sprites.is_empty());
    assert!(outline_sprites.is_empty());
    assert!(app.world().get::<Children>(entity).is_none());
}

#[test]
fn glyph_global_transforms_are_up_to_date_in_the_frame_they_are_set_up() {
    let (mut app, font): (App, Handle<ImageFont>) = initialize_app_with_font("bmf.txt.fnt");
    app.add_plugins(bevy_transform::TransformPlugin);
    wait_until_loaded(&mut app, &font);

    let parent_transform = Transform::from_xyz(100.0, 50.0, 0.0);
    let entity = app
        .world_mut()
        .spawn((
            ImageFontText::default().text("AV").font(font),
            ImageFontSpriteText::default(),
            parent_transform,
        ))
        .id();
    app.update();

    let world = app.world();
    let sprites = &world.get::<ImageFontTextData>(entity).unwrap().sprites;
    assert_eq!(sprites.len(), 2);
    for &sprite in sprites {
        let transform = world.get::<Transform>(sprite).unwrap();
        let global_transform = world.get::<GlobalTransform>(sprite).unwrap();
        assert_eq!(
            *global_transform,
            GlobalTransform::from(parent_transform) * *transform
        );
    }
}

#[test]
fn glyphs_of_text_spawned_without_a_transform_follow_the_text_transform() {
    let (mut app, font): (App, Handle<ImageFont>) = initialize_app_with_font("bmf.txt.fnt");
    app.add_plugins(bevy_transform::TransformPlugin);
    wait_until_loaded(&mut app, &font);

    let entity = app
        .world_mut()
        .spawn((
            ImageFontText::default().text("AV").font(font),
            ImageFontSpriteText::default(),
        ))
        .id();
    app.update();

    let parent_transform = Transform::from_xyz(100.0, 50.0, 0.0);
    *app.world_mut()
        .get_mut::<Transform>(entity)
        .expect("sprite text requires a Transform") = parent_transform;
    app.update();

    let world = app.world();
    let sprites = &world.get::<ImageFontTextData>(entity).unwrap().sprites;
    assert_eq!(sprites.len(), 2);
    for &sprite in sprites {
        let transform = world.get::<Transform>(sprite).unwrap();
        let global_transform = world.get::<GlobalTransform>(sprite).unwrap();
        assert_eq!(
            *global_transform,
            GlobalTransform::from(parent_transform) * *transform
        );
    }
}

#[test]
fn removing_the_sprite_text_despawns_its_sprites() {
    let (mut app, entity) = spawn_text(
        "tests/channels_outline.txt.fnt",
        "AB",
        ImageFontSpriteText::default().outline_color(Color::from(css::RED)),
    );
    let children = app.world().get::<Children>(entity).unwrap().to_vec();
    assert_eq!(children.len(), 4);

    app.world_mut()
        .entity_mut(entity)
        .remove::<ImageFontSpriteText>();
    app.update();

    for child in children {
        assert!(app.world().get_entity(child).is_err());
    }
    assert!(app.world().get::<ImageFontTextData>(entity).is_none());
    assert!(app.world().get::<ImageFontText>(entity).is_some());
}

#[test]
fn sprite_text_added_back_after_removal_is_drawn_again() {
    let (mut app, entity) = spawn_text("bmf.txt.fnt", "AV", ImageFontSpriteText::default());

    app.world_mut()
        .entity_mut(entity)
        .remove::<ImageFontSpriteText>();
    app.update();
    app.world_mut()
        .entity_mut(entity)
        .insert(ImageFontSpriteText::default());
    app.update();

    let (glyph_sprites, _) = sprites(&app, entity);
    assert_eq!(glyph_sprites.len(), 2);
    assert_eq!(app.world().get::<Children>(entity).unwrap().len(), 2);
}

#[test]
fn despawning_sprite_text_despawns_its_sprites() {
    let (mut app, entity) = spawn_text("bmf.txt.fnt", "AV", ImageFontSpriteText::default());
    let sprites = app
        .world()
        .get::<ImageFontTextData>(entity)
        .unwrap()
        .sprites
        .clone();

    app.world_mut().despawn(entity);
    app.update();

    for sprite in sprites {
        assert!(app.world().get_entity(sprite).is_err());
    }
}

#[test]
fn atlas_sprites_systems_are_in_image_font_set() {
    let (mut app, _) = initialize_app_with_font("bmf.txt.fnt");

    assert_in_image_font_set(&mut app, PostUpdate, set_up_sprites);
    assert_in_image_font_set(&mut app, Last, despawn_excess_glyphs);
}

#[cfg(feature = "gizmos")]
mod gizmos {
    use std::any::TypeId;

    use bevy_color::LinearRgba;
    use bevy_ecs::hierarchy::Children;
    use bevy_ecs::query::Without;
    use bevy_gizmos::config::GizmoConfigStore;
    use bevy_gizmos::{GizmoAsset, GizmoHandles};
    use bevy_math::{Isometry2d, Quat, Rot2, Vec2};
    use bevy_transform::components::GlobalTransform;

    use super::*;
    use crate::atlas_sprites::gizmos::{
        AtlasSpritesGizmoConfigGroup, ShowAtlasSpritesGizmos, glyph_boxes,
    };

    /// The position and rotation, and the size, of each glyph box the gizmos
    /// draw for the text entity, which is at the origin if it has no global
    /// transform.
    fn glyph_boxes_of(app: &mut App, entity: Entity) -> Vec<(Isometry2d, Vec2)> {
        app.world_mut()
            .run_system_once(
                move |texts: Query<(Option<&GlobalTransform>, &ImageFontTextData)>,
                      child_query: Query<&GlobalTransform, Without<ImageFontText>>| {
                    let (text_transform, data) = texts.get(entity).unwrap();
                    let text_transform = text_transform.copied().unwrap_or_default();
                    glyph_boxes(&text_transform, data, &child_query).collect::<Vec<_>>()
                },
            )
            .unwrap()
    }

    /// The sizes of the glyph boxes the gizmos draw for the text entity.
    fn glyph_box_sizes(app: &mut App, entity: Entity) -> Vec<Vec2> {
        glyph_boxes_of(app, entity)
            .into_iter()
            .map(|(_, size)| size)
            .collect()
    }

    #[test]
    fn each_glyph_box_has_the_size_of_its_own_character() {
        // `#` is 19×23 and `'` is 4×8 in this font.
        let (mut app, entity) = spawn_text("bmf.txt.fnt", "#'", ImageFontSpriteText::default());

        assert_eq!(
            glyph_box_sizes(&mut app, entity),
            [Vec2::new(19., 23.), Vec2::new(4., 8.)]
        );

        app.world_mut()
            .get_mut::<ImageFontText>(entity)
            .unwrap()
            .text = String::from("'");
        app.update();

        assert_eq!(glyph_box_sizes(&mut app, entity), [Vec2::new(4., 8.)]);
    }

    #[test]
    fn a_replaced_glyph_sprite_keeps_its_glyph_box() {
        // `#` is 19×23 and `'` is 4×8 in this font.
        let (mut app, entity) = spawn_text("bmf.txt.fnt", "#'", ImageFontSpriteText::default());
        let despawned_sprite = app
            .world()
            .get::<ImageFontTextData>(entity)
            .unwrap()
            .sprites[0];
        app.world_mut().despawn(despawned_sprite);

        app.world_mut()
            .get_mut::<ImageFontText>(entity)
            .unwrap()
            .text = String::from("'#");
        app.update();

        assert_eq!(
            glyph_box_sizes(&mut app, entity),
            [Vec2::new(4., 8.), Vec2::new(19., 23.)]
        );
    }

    #[test]
    fn outline_sprites_get_no_glyph_boxes() {
        let (mut app, entity) = spawn_text(
            "tests/channels_outline.txt.fnt",
            "AB",
            ImageFontSpriteText::default().outline_color(Color::from(css::RED)),
        );
        assert_eq!(app.world().get::<Children>(entity).unwrap().len(), 4);

        assert_eq!(glyph_boxes_of(&mut app, entity).len(), 2);
    }

    /// Loads the font at `path` in an app that propagates transforms.
    fn initialize_app_with_transforms(path: &str) -> (App, Handle<ImageFont>) {
        let (mut app, font): (App, Handle<ImageFont>) = initialize_app_with_font(path);
        app.add_plugins(bevy_transform::TransformPlugin);
        wait_until_loaded(&mut app, &font);
        (app, font)
    }

    /// The global configuration of the atlas sprites gizmos.
    fn gizmo_config(app: &mut App) -> &mut AtlasSpritesGizmoConfigGroup {
        app.world_mut()
            .resource_mut::<GizmoConfigStore>()
            .into_inner()
            .config_mut::<AtlasSpritesGizmoConfigGroup>()
            .1
    }

    /// The vertices of the lines the atlas sprites gizmos drew in the last
    /// frame, with the color of each vertex.
    fn drawn_vertices(app: &App) -> Vec<(Vec2, LinearRgba)> {
        let world = app.world();
        let Some(handle) = world
            .resource::<GizmoHandles>()
            .handles()
            .get(&TypeId::of::<AtlasSpritesGizmoConfigGroup>())
            .and_then(Option::as_ref)
        else {
            return Vec::new();
        };
        let buffer = world
            .resource::<Assets<GizmoAsset>>()
            .get(handle)
            .unwrap()
            .buffer();
        buffer
            .list_positions
            .iter()
            .zip(&buffer.list_colors)
            .chain(buffer.strip_positions.iter().zip(&buffer.strip_colors))
            .filter(|&(position, _)| !position.is_nan())
            .map(|(position, &color)| (position.truncate(), color))
            .collect()
    }

    /// Sorts the points and removes duplicates.
    fn point_set(points: impl IntoIterator<Item = Vec2>) -> Vec<Vec2> {
        let mut points: Vec<_> = points.into_iter().collect();
        points.sort_by(|left, right| left.x.total_cmp(&right.x).then(left.y.total_cmp(&right.y)));
        points.dedup();
        points
    }

    /// The distinct points of the lines the atlas sprites gizmos drew in
    /// `color` in the last frame.
    fn points_drawn_in(app: &App, color: impl Into<Color>) -> Vec<Vec2> {
        let color = LinearRgba::from(color.into());
        point_set(
            drawn_vertices(app)
                .into_iter()
                .filter(|&(_, vertex_color)| vertex_color == color)
                .map(|(position, _)| position),
        )
    }

    /// The end points of a cross gizmo.
    fn cross_points(center: Vec2, half_size: f32) -> [Vec2; 4] {
        [
            center + Vec2::new(half_size, 0.),
            center + Vec2::new(-half_size, 0.),
            center + Vec2::new(0., half_size),
            center + Vec2::new(0., -half_size),
        ]
    }

    /// The corners of a rectangle gizmo.
    fn rect_corners(isometry: Isometry2d, size: Vec2) -> [Vec2; 4] {
        let half = size / 2.;
        [
            Vec2::new(-half.x, half.y),
            Vec2::new(half.x, half.y),
            Vec2::new(half.x, -half.y),
            Vec2::new(-half.x, -half.y),
        ]
        .map(|corner| isometry * corner)
    }

    /// Asserts that `actual` and `expected` hold the same points, up to
    /// floating-point error.
    fn assert_same_points(actual: &[Vec2], expected: &[Vec2]) {
        assert_eq!(actual.len(), expected.len(), "{actual:?} != {expected:?}");
        for expected_point in expected {
            assert!(
                actual
                    .iter()
                    .any(|actual_point| actual_point.distance(*expected_point) < 1e-3),
                "{expected_point} is missing from {actual:?}"
            );
        }
    }

    #[test]
    fn glyph_boxes_follow_the_rotation_and_scale_of_the_text() {
        let (mut app, font) = initialize_app_with_transforms("bmf.txt.fnt");
        let reference = app
            .world_mut()
            .spawn((
                ImageFontText::default().text("#'").font(font.clone()),
                ImageFontSpriteText::default(),
                Transform::default(),
            ))
            .id();
        let translation = Vec2::new(100., 50.);
        let rotation = Rot2::degrees(90.);
        let scale = Vec2::new(2., 3.);
        let transformed = app
            .world_mut()
            .spawn((
                ImageFontText::default().text("#'").font(font),
                ImageFontSpriteText::default(),
                Transform::from_translation(translation.extend(0.))
                    .with_rotation(Quat::from_rotation_z(rotation.as_radians()))
                    .with_scale(scale.extend(1.)),
                ShowAtlasSpritesGizmos {
                    render_character_box: Some(true),
                    ..Default::default()
                },
            ))
            .id();
        app.update();
        app.update();

        // Each corner of a glyph box of the untransformed text, transformed
        // like the text.
        let reference_boxes = glyph_boxes_of(&mut app, reference);
        assert_eq!(reference_boxes.len(), 2);
        let expected_corners = point_set(reference_boxes.iter().flat_map(|&(isometry, size)| {
            rect_corners(isometry, size).map(|corner| translation + rotation * (corner * scale))
        }));

        assert_same_points(
            &glyph_box_sizes(&mut app, transformed),
            &reference_boxes
                .iter()
                .map(|&(_, size)| size * scale)
                .collect::<Vec<_>>(),
        );
        assert_same_points(&points_drawn_in(&app, css::PURPLE), &expected_corners);
    }

    #[test]
    fn gizmo_config_draws_glyph_boxes_and_anchor_points() {
        let (mut app, font) = initialize_app_with_transforms("bmf.txt.fnt");
        let entity = app
            .world_mut()
            .spawn((
                ImageFontText::default().text("#'").font(font),
                ImageFontSpriteText::default(),
                Transform::from_xyz(100., 50., 0.),
            ))
            .id();
        app.update();
        assert_eq!(drawn_vertices(&app), []);

        let config = gizmo_config(&mut app);
        config.render_text_anchor_point = true;
        config.render_character_anchor_point = true;
        config.render_character_box = true;
        app.update();

        let boxes = glyph_boxes_of(&mut app, entity);
        assert_eq!(boxes.len(), 2);
        assert_eq!(
            points_drawn_in(&app, css::PURPLE),
            point_set(
                boxes
                    .iter()
                    .flat_map(|&(isometry, size)| rect_corners(isometry, size))
            )
        );
        assert_eq!(
            points_drawn_in(&app, css::GREEN),
            point_set(
                boxes
                    .iter()
                    .flat_map(|&(isometry, _)| cross_points(isometry.translation, 5.))
            )
        );
        assert_eq!(
            points_drawn_in(&app, css::RED),
            point_set(cross_points(Vec2::new(100., 50.), 10.))
        );
    }

    #[test]
    fn show_atlas_sprites_gizmos_overrides_the_gizmo_config() {
        let (mut app, font) = initialize_app_with_transforms("bmf.txt.fnt");
        let config = gizmo_config(&mut app);
        config.render_text_anchor_point = true;
        config.render_character_box = true;

        let overridden = app
            .world_mut()
            .spawn((
                ImageFontText::default().text("#'").font(font.clone()),
                ImageFontSpriteText::default(),
                Transform::from_xyz(100., 50., 0.),
                ShowAtlasSpritesGizmos {
                    render_text_anchor_point: Some(false),
                    render_character_anchor_point: Some(true),
                    character_anchor_point_color: Some(css::YELLOW.into()),
                    ..Default::default()
                },
            ))
            .id();
        let configured = app
            .world_mut()
            .spawn((
                ImageFontText::default().text("'").font(font),
                ImageFontSpriteText::default(),
                Transform::from_xyz(-100., -50., 0.),
            ))
            .id();
        app.update();
        app.update();

        let overridden_boxes = glyph_boxes_of(&mut app, overridden);
        let configured_boxes = glyph_boxes_of(&mut app, configured);
        assert_eq!(overridden_boxes.len(), 2);
        assert_eq!(configured_boxes.len(), 1);
        assert_eq!(
            points_drawn_in(&app, css::RED),
            point_set(cross_points(Vec2::new(-100., -50.), 10.))
        );
        assert_eq!(
            points_drawn_in(&app, css::YELLOW),
            point_set(
                overridden_boxes
                    .iter()
                    .flat_map(|&(isometry, _)| cross_points(isometry.translation, 5.))
            )
        );
        assert_eq!(points_drawn_in(&app, css::GREEN), []);
        assert_eq!(
            points_drawn_in(&app, css::PURPLE),
            point_set(
                overridden_boxes
                    .iter()
                    .chain(&configured_boxes)
                    .flat_map(|&(isometry, size)| rect_corners(isometry, size))
            )
        );
    }
}

/// Runs [`set_up_sprites`] on the current thread and returns the levels of
/// the events it logs.
fn levels_logged_setting_up_sprites(app: &mut App) -> Vec<Level> {
    levels_logged(|| app.world_mut().run_system_once(set_up_sprites).unwrap())
}

/// Asserts that `levels` has a debug event and nothing logged as a warning or
/// an error.
fn assert_logged_only_at_debug_level(levels: &[Level]) {
    assert!(levels.contains(&Level::DEBUG), "{levels:?}");
    assert!(
        levels.iter().all(|level| *level > Level::WARN),
        "{levels:?}"
    );
}

#[test]
fn a_font_that_is_not_loaded_yet_is_logged_at_debug_level_whenever_the_text_changes() {
    let (mut app, font): (App, Handle<ImageFont>) = initialize_app_with_font("bmf.txt.fnt");
    let entity = app
        .world_mut()
        .spawn((
            ImageFontText::default().text("A").font(font),
            ImageFontSpriteText::default(),
        ))
        .id();
    assert_logged_only_at_debug_level(&levels_logged_setting_up_sprites(&mut app));

    app.world_mut()
        .get_mut::<ImageFontText>(entity)
        .unwrap()
        .text = String::from("B");
    assert_logged_only_at_debug_level(&levels_logged_setting_up_sprites(&mut app));
}

#[test]
fn a_font_that_failed_to_load_is_logged_at_debug_level() {
    let (mut app, missing_font): (App, Handle<ImageFont>) =
        initialize_app_with_font("does_not_exist.fnt");
    wait_until_failed(&mut app, &missing_font);
    assert!(missing_font.path().is_some());

    app.world_mut().spawn((
        ImageFontText::default().text("A").font(missing_font),
        ImageFontSpriteText::default(),
    ));

    assert_logged_only_at_debug_level(&levels_logged_setting_up_sprites(&mut app));
}

#[test]
fn a_despawned_glyph_sprite_does_not_stop_the_other_sprites_from_updating() {
    let (mut app, entity) = spawn_text("bmf.txt.fnt", "AV", ImageFontSpriteText::default());
    let despawned_sprite = app
        .world()
        .get::<ImageFontTextData>(entity)
        .unwrap()
        .sprites[0];
    app.world_mut().despawn(despawned_sprite);

    app.world_mut()
        .get_mut::<ImageFontText>(entity)
        .unwrap()
        .text = String::from("VA");
    app.update();

    let world = app.world();
    let remaining_sprite = world.get::<ImageFontTextData>(entity).unwrap().sprites[1];
    let character_index = font(&app, entity).atlas_character_map[&'A'].character_index;
    assert_eq!(
        world
            .get::<Sprite>(remaining_sprite)
            .unwrap()
            .texture_atlas
            .as_ref()
            .unwrap()
            .index,
        character_index
    );
}

#[test]
fn a_despawned_glyph_sprite_is_replaced_on_the_next_setup() {
    let (mut app, entity) = spawn_text("bmf.txt.fnt", "AV", ImageFontSpriteText::default());
    let despawned_sprite = app
        .world()
        .get::<ImageFontTextData>(entity)
        .unwrap()
        .sprites[0];
    app.world_mut().despawn(despawned_sprite);

    app.world_mut()
        .get_mut::<ImageFontText>(entity)
        .unwrap()
        .text = String::from("VA");
    app.update();

    let world = app.world();
    let data = world.get::<ImageFontTextData>(entity).unwrap();
    assert_eq!(data.sprites.len(), 2);
    assert!(!data.sprites.contains(&despawned_sprite));
    let children = world.get::<Children>(entity).unwrap();
    for (&sprite_entity, character) in data.sprites.iter().zip(['V', 'A']) {
        assert!(children.contains(&sprite_entity), "{character}");
        let sprite = world.get::<Sprite>(sprite_entity).unwrap();
        assert_eq!(
            sprite.texture_atlas.as_ref().unwrap().index,
            font(&app, entity).atlas_character_map[&character].character_index,
            "{character}"
        );
    }
}

#[test]
fn each_line_starts_at_the_left_edge_one_line_height_below_the_previous() {
    let (app, entity) = spawn_text(
        "bmf.txt.fnt",
        "AV\r\nA\nA",
        ImageFontSpriteText::default().anchor(Anchor::TOP_LEFT),
    );

    let (glyph_sprites, _) = sprites(&app, entity);

    assert_eq!(glyph_sprites.len(), 4);
    let first_line_a = glyph_sprites[0].transform.translation;
    for (line_index, glyph) in [(1.0, &glyph_sprites[2]), (2.0, &glyph_sprites[3])] {
        let translation = glyph.transform.translation;
        assert_eq!(translation.x, first_line_a.x, "line {line_index}");
        assert_eq!(
            translation.y,
            first_line_a.y - line_index * 36.0,
            "line {line_index}"
        );
    }
}

#[test]
fn justified_lines_start_by_the_justify_factor_of_the_space_they_leave() {
    let (mut app, font): (App, Handle<ImageFont>) =
        initialize_app_with_font("example_font.image_font.ron");
    wait_until_loaded(&mut app, &font);

    // The monospace glyphs advance 5 pixels, scaled to 10. "aa" leaves 20 of
    // the 40 that "aaaa" takes up.
    for (justify, line_start) in [
        (TextJustify::Left, 0.0),
        (TextJustify::Center, 10.0),
        (TextJustify::Right, 20.0),
    ] {
        let entity = app
            .world_mut()
            .spawn((
                ImageFontText::default()
                    .text("aaaa\naa")
                    .font(font.clone())
                    .font_height(24.0)
                    .justify(justify),
                ImageFontSpriteText::default().anchor(Anchor::TOP_LEFT),
            ))
            .id();
        app.update();

        let (glyph_sprites, _) = sprites(&app, entity);
        let positions: Vec<_> = glyph_sprites
            .iter()
            .map(|glyph| glyph.transform.translation.truncate())
            .collect();

        assert_eq!(positions.len(), 6, "{justify:?}");
        assert_eq!(
            positions[4] - positions[0],
            Vec2::new(line_start, -24.0),
            "{justify:?}"
        );
        assert_eq!(
            positions[5] - positions[4],
            Vec2::new(10.0, 0.0),
            "{justify:?}"
        );
    }
}

/// The translation of the first glyph sprite of `text` drawn with the font at
/// `path`, anchored at `anchor` on what `vertical_anchor` says.
fn first_glyph_translation(
    path: &str,
    text: ImageFontText,
    anchor: Anchor,
    vertical_anchor: VerticalAnchor,
) -> Vec2 {
    let (mut app, font): (App, Handle<ImageFont>) = initialize_app_with_font(path);
    wait_until_loaded(&mut app, &font);
    let entity = app
        .world_mut()
        .spawn((
            text.font(font).vertical_anchor(vertical_anchor),
            ImageFontSpriteText::default().anchor(anchor),
        ))
        .id();
    app.update();
    sprites(&app, entity).0[0].transform.translation.truncate()
}

#[test]
#[expect(
    clippy::cast_precision_loss,
    reason = "the font metrics are small numbers"
)]
fn baseline_anchored_text_has_its_first_baseline_at_its_position() {
    // The font's baseline is 29 below the top of its line, which is 58 at
    // twice the font's line height.
    for font_height in [None, Some(2.0 * BMFONT_LINE_HEIGHT as f32)] {
        let mut text = ImageFontText::default().text("Ag\nAg");
        text.font_height = font_height;
        let scale = font_height.map_or(1.0, |height| height / BMFONT_LINE_HEIGHT as f32);

        let top_anchored = first_glyph_translation(
            "bmf.txt.fnt",
            text.clone(),
            Anchor::TOP_LEFT,
            VerticalAnchor::LineBox,
        );
        // The vertical part of the anchor has no effect.
        for anchor in [Anchor::TOP_LEFT, Anchor::BOTTOM_LEFT] {
            let baseline_anchored = first_glyph_translation(
                "bmf.txt.fnt",
                text.clone(),
                anchor,
                VerticalAnchor::Baseline,
            );

            assert_eq!(
                baseline_anchored - top_anchored,
                Vec2::new(0.0, BMFONT_BASELINE as f32 * scale),
                "{font_height:?} {anchor:?}"
            );
        }
    }
}

#[test]
fn baseline_anchored_text_keeps_the_horizontal_part_of_its_anchor() {
    let text = ImageFontText::default().text("Ag");

    let line_box_anchored = first_glyph_translation(
        "bmf.txt.fnt",
        text.clone(),
        Anchor::TOP_RIGHT,
        VerticalAnchor::LineBox,
    );
    let baseline_anchored = first_glyph_translation(
        "bmf.txt.fnt",
        text,
        Anchor::TOP_RIGHT,
        VerticalAnchor::Baseline,
    );

    assert_eq!(baseline_anchored.x, line_box_anchored.x);
}

#[test]
fn baseline_anchored_text_without_a_font_baseline_is_anchored_on_its_first_line_bottom() {
    // In two lines, the bottom of the first line is the middle of the text.
    let text = ImageFontText::default().text("ab\ncd");

    let baseline_anchored = first_glyph_translation(
        "example_font.image_font.ron",
        text.clone(),
        Anchor::TOP_LEFT,
        VerticalAnchor::Baseline,
    );
    let center_anchored = first_glyph_translation(
        "example_font.image_font.ron",
        text,
        Anchor::CENTER_LEFT,
        VerticalAnchor::LineBox,
    );

    assert_eq!(baseline_anchored, center_anchored);
}

/// A private-use character that the `BMFont` test font has no glyph for.
const MISSING: char = '\u{E000}';

/// The image and atlas index of each glyph sprite of the text entity, along
/// with its translation.
fn glyphs(app: &App, entity: Entity) -> Vec<(Handle<Image>, usize, Vec3)> {
    sprites(app, entity)
        .0
        .into_iter()
        .map(|glyph| {
            (
                glyph.sprite.image,
                glyph.sprite.texture_atlas.unwrap().index,
                glyph.transform.translation,
            )
        })
        .collect()
}

/// Loads the `BMFont` test font, with `font_fallback_character` as the font's
/// fallback character, and spawns sprite text for each of `texts`.
fn spawn_texts_with_fallback(
    font_fallback_character: Option<char>,
    texts: &[ImageFontText],
) -> (App, Vec<Entity>) {
    let (mut app, font): (App, Handle<ImageFont>) = initialize_app_with_font("bmf.txt.fnt");
    wait_until_loaded(&mut app, &font);
    app.world_mut()
        .resource_mut::<Assets<ImageFont>>()
        .get_mut(&font)
        .unwrap()
        .fallback_character = font_fallback_character;

    let entities = texts
        .iter()
        .map(|text| {
            app.world_mut()
                .spawn((
                    text.clone().font(font.clone()),
                    ImageFontSpriteText::default(),
                ))
                .id()
        })
        .collect();
    app.update();

    (app, entities)
}

#[test]
fn characters_the_font_has_no_glyph_for_are_left_out() {
    let (app, entities) = spawn_texts_with_fallback(
        None,
        &[
            ImageFontText::default().text(format!("A{MISSING}V")),
            ImageFontText::default().text("AV"),
        ],
    );

    assert_eq!(glyphs(&app, entities[0]), glyphs(&app, entities[1]));
}

#[test]
fn characters_the_font_has_no_glyph_for_are_drawn_as_the_text_fallback_character() {
    let (app, entities) = spawn_texts_with_fallback(
        Some('?'),
        &[
            ImageFontText::default()
                .text(format!("A{MISSING}V"))
                .fallback_character('.'),
            ImageFontText::default().text("A.V"),
        ],
    );

    assert_eq!(glyphs(&app, entities[0]), glyphs(&app, entities[1]));
}

#[test]
fn characters_the_font_has_no_glyph_for_are_drawn_as_the_font_fallback_character() {
    let (app, entities) = spawn_texts_with_fallback(
        Some('?'),
        &[
            ImageFontText::default().text(format!("A{MISSING}V")),
            ImageFontText::default()
                .text(format!("A{MISSING}V"))
                .fallback_character(MISSING),
            ImageFontText::default().text("A?V"),
        ],
    );

    assert_eq!(glyphs(&app, entities[0]), glyphs(&app, entities[2]));
    assert_eq!(glyphs(&app, entities[1]), glyphs(&app, entities[2]));
}

/// The number of warnings in `levels`.
fn warnings(levels: &[Level]) -> usize {
    levels.iter().filter(|level| **level == Level::WARN).count()
}

#[test]
fn each_character_the_font_has_no_glyph_for_is_warned_about_once() {
    let (mut app, font): (App, Handle<ImageFont>) = initialize_app_with_font("bmf.txt.fnt");
    wait_until_loaded(&mut app, &font);
    let mut spawn = |text: String| {
        app.world_mut().spawn((
            ImageFontText::default().text(text).font(font.clone()),
            ImageFontSpriteText::default(),
        ));
        warnings(&levels_logged_setting_up_sprites(&mut app))
    };

    assert_eq!(spawn(format!("A{MISSING}V{MISSING}")), 1);
    assert_eq!(spawn(format!("{MISSING}A")), 0);
    assert_eq!(spawn(format!("A\u{E001}\n{MISSING}\u{E002}")), 2);
    assert_eq!(spawn(String::from("AV")), 0);
}

#[test]
fn a_text_fallback_character_the_font_has_no_glyph_for_is_warned_about() {
    let (mut app, font): (App, Handle<ImageFont>) = initialize_app_with_font("bmf.txt.fnt");
    wait_until_loaded(&mut app, &font);
    app.world_mut().spawn((
        ImageFontText::default()
            .text("AV")
            .font(font)
            .fallback_character(MISSING),
        ImageFontSpriteText::default(),
    ));

    assert_eq!(warnings(&levels_logged_setting_up_sprites(&mut app)), 1);
}

/// The [`ImageFontGlyph`] of each of `sprites`, and whether it is marked as an
/// outline.
fn glyph_components(app: &App, sprites: &[Entity]) -> Vec<(ImageFontGlyph, bool)> {
    let world = app.world();
    sprites
        .iter()
        .map(|&sprite| {
            (
                *world.get::<ImageFontGlyph>(sprite).unwrap(),
                world.get::<ImageFontGlyphOutline>(sprite).is_some(),
            )
        })
        .collect()
}

/// The glyph sprites and the outline sprites of the text entity.
fn sprite_entities(app: &App, entity: Entity) -> (Vec<Entity>, Vec<Entity>) {
    let data = app.world().get::<ImageFontTextData>(entity).unwrap();
    (data.sprites.clone(), data.outline_sprites.clone())
}

/// The index, character, line and column of each glyph sprite of the text
/// entity.
fn glyph_positions(app: &App, entity: Entity) -> Vec<(usize, char, usize, usize)> {
    glyph_components(app, &sprite_entities(app, entity).0)
        .into_iter()
        .map(|(glyph, _)| (glyph.index, glyph.character, glyph.line, glyph.column))
        .collect()
}

#[test]
fn each_glyph_sprite_has_the_glyph_it_draws() {
    let (mut app, font): (App, Handle<ImageFont>) =
        initialize_app_with_font("example_font.image_font.ron");
    wait_until_loaded(&mut app, &font);
    let entity = app
        .world_mut()
        .spawn((
            ImageFontText::default()
                .text(format!("aa bb\nc{MISSING}d"))
                .font(font)
                .font_height(24.0)
                .max_width(25.0),
            ImageFontSpriteText::default(),
        ))
        .id();
    app.update();

    // "aa bb" wraps at the space, which isn't drawn, and the missing character
    // is left out.
    assert_eq!(
        glyph_positions(&app, entity),
        [
            (0, 'a', 0, 0),
            (1, 'a', 0, 1),
            (2, 'b', 1, 0),
            (3, 'b', 1, 1),
            (4, 'c', 2, 0),
            (5, 'd', 2, 1),
        ]
    );
    let (glyph_sprites, _) = sprite_entities(&app, entity);
    for (sprite, (glyph, outline)) in glyph_sprites
        .iter()
        .zip(glyph_components(&app, &glyph_sprites))
    {
        assert!(!outline);
        assert_eq!(
            glyph.translation,
            app.world().get::<Transform>(*sprite).unwrap().translation
        );
    }
}

#[test]
fn glyphs_of_right_to_left_text_are_indexed_in_text_order_and_drawn_right_to_left() {
    let (app, entity) = spawn_text("bmf.txt.fnt", "אב(c)", ImageFontSpriteText::default());

    // The brackets take the direction of the right-to-left text around them,
    // so they are mirrored, and "(c)" reads the same on screen.
    assert_eq!(
        glyph_positions(&app, entity),
        [
            (0, 'א', 0, 0),
            (1, 'ב', 0, 1),
            (2, ')', 0, 2),
            (3, 'c', 0, 3),
            (4, '(', 0, 4),
        ]
    );
    let (glyph_sprites, _) = sprite_entities(&app, entity);
    let x: Vec<f32> = glyph_components(&app, &glyph_sprites)
        .iter()
        .map(|&(glyph, _)| glyph.translation.x)
        .collect();
    assert!(
        x[4] < x[3] && x[3] < x[2] && x[2] < x[1] && x[1] < x[0],
        "{x:?}"
    );
}

#[test]
fn mirrored_brackets_of_right_to_left_text_are_drawn_left_to_right() {
    let (app, entity) = spawn_text("bmf.txt.fnt", "א(ב)", ImageFontSpriteText::default());

    assert_eq!(
        glyph_positions(&app, entity),
        [
            (0, 'א', 0, 0),
            (1, ')', 0, 1),
            (2, 'ב', 0, 2),
            (3, '(', 0, 3),
        ]
    );
    let (glyph_sprites, _) = sprite_entities(&app, entity);
    let x: Vec<f32> = glyph_components(&app, &glyph_sprites)
        .iter()
        .map(|&(glyph, _)| glyph.translation.x)
        .collect();
    assert!(x[3] < x[2] && x[2] < x[1] && x[1] < x[0], "{x:?}");
}

#[test]
fn outline_sprites_have_the_glyph_they_outline() {
    let (app, entity) = spawn_text(
        "tests/channels_outline.txt.fnt",
        "AB",
        ImageFontSpriteText::default().outline_color(Color::from(css::RED)),
    );

    let (glyph_sprites, outline_sprites) = sprite_entities(&app, entity);
    let glyphs = glyph_components(&app, &glyph_sprites);
    let outlines = glyph_components(&app, &outline_sprites);

    assert_eq!(outlines.len(), 2);
    for ((sprite, (outline, is_outline)), (glyph, _)) in
        outline_sprites.iter().zip(outlines).zip(glyphs)
    {
        assert!(is_outline);
        assert_eq!(
            (
                outline.index,
                outline.character,
                outline.line,
                outline.column
            ),
            (glyph.index, glyph.character, glyph.line, glyph.column)
        );
        assert_eq!(
            outline.translation,
            app.world().get::<Transform>(*sprite).unwrap().translation
        );
        assert!(outline.translation.z < glyph.translation.z);
    }
}

#[test]
fn glyphs_follow_changes_to_the_text() {
    let (mut app, entity) = spawn_text("bmf.txt.fnt", "AV", ImageFontSpriteText::default());

    app.world_mut()
        .get_mut::<ImageFontText>(entity)
        .unwrap()
        .text = String::from("V\nAV");
    app.update();

    assert_eq!(
        glyph_positions(&app, entity),
        [(0, 'V', 0, 0), (1, 'A', 1, 0), (2, 'V', 1, 1)]
    );
    let (glyph_sprites, _) = sprite_entities(&app, entity);
    for (sprite, (glyph, _)) in glyph_sprites
        .iter()
        .zip(glyph_components(&app, &glyph_sprites))
    {
        assert_eq!(
            glyph.translation,
            app.world().get::<Transform>(*sprite).unwrap().translation
        );
    }
}

#[test]
fn a_removed_glyph_is_inserted_again_on_the_next_setup() {
    let (mut app, entity) = spawn_text("bmf.txt.fnt", "AV", ImageFontSpriteText::default());
    let sprite = sprite_entities(&app, entity).0[0];
    app.world_mut()
        .entity_mut(sprite)
        .remove::<ImageFontGlyph>();

    app.world_mut()
        .get_mut::<ImageFontText>(entity)
        .unwrap()
        .text = String::from("VA");
    app.update();

    assert_eq!(sprite_entities(&app, entity).0[0], sprite);
    assert_eq!(
        glyph_positions(&app, entity),
        [(0, 'V', 0, 0), (1, 'A', 0, 1)]
    );
}

#[test]
fn a_replaced_despawned_sprite_has_its_glyph() {
    let (mut app, entity) = spawn_text(
        "tests/channels_outline.txt.fnt",
        "AB",
        ImageFontSpriteText::default().outline_color(Color::from(css::RED)),
    );
    let (glyph_sprites, outline_sprites) = sprite_entities(&app, entity);
    app.world_mut().despawn(glyph_sprites[0]);
    app.world_mut().despawn(outline_sprites[0]);

    app.world_mut()
        .get_mut::<ImageFontText>(entity)
        .unwrap()
        .text = String::from("BA");
    app.update();

    let (glyph_sprites, outline_sprites) = sprite_entities(&app, entity);
    let (glyph, is_outline) = glyph_components(&app, &glyph_sprites)[0];
    assert_eq!((glyph.index, glyph.character, is_outline), (0, 'B', false));
    let (outline, is_outline) = glyph_components(&app, &outline_sprites)[0];
    assert_eq!(
        (outline.index, outline.character, is_outline),
        (0, 'B', true)
    );
}

#[test]
fn glyph_sprites_changed_by_an_effect_are_left_alone_until_the_text_changes() {
    let (mut app, entity) = spawn_text("bmf.txt.fnt", "AV", ImageFontSpriteText::default());
    let sprite = sprite_entities(&app, entity).0[0];
    let laid_out = *app.world().get::<ImageFontGlyph>(sprite).unwrap();
    let offset = Vec3::new(0.0, 3.0, 0.0);
    app.world_mut()
        .entity_mut(sprite)
        .insert(Visibility::Hidden)
        .get_mut::<Transform>()
        .unwrap()
        .translation += offset;

    app.update();
    assert_eq!(
        app.world().get::<Transform>(sprite).unwrap().translation,
        laid_out.translation + offset
    );

    app.world_mut()
        .get_mut::<ImageFontText>(entity)
        .unwrap()
        .text = String::from("AVA");
    app.update();
    let world = app.world();
    assert_eq!(
        world.get::<Transform>(sprite).unwrap().translation,
        world.get::<ImageFontGlyph>(sprite).unwrap().translation
    );
    assert_eq!(world.get::<Visibility>(sprite), Some(&Visibility::Hidden));
}

#[test]
fn an_unchanged_glyph_is_not_marked_changed_when_the_text_is_set_up_again() {
    let (mut app, entity) = spawn_text("bmf.txt.fnt", "AV", ImageFontSpriteText::default());
    let sprite = sprite_entities(&app, entity).0[0];
    let glyph_changed = |app: &App| {
        app.world()
            .entity(sprite)
            .get_change_ticks::<ImageFontGlyph>()
            .unwrap()
            .changed
    };
    let changed_before = glyph_changed(&app);

    app.world_mut()
        .get_mut::<ImageFontSpriteText>(entity)
        .unwrap()
        .color = Color::from(css::RED);
    app.update();

    assert_eq!(
        app.world().get::<Sprite>(sprite).unwrap().color,
        Color::from(css::RED)
    );
    assert_eq!(glyph_changed(&app), changed_before);
}
