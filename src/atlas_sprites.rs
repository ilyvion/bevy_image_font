//! This module provides functionality for rendering text as individual sprites
//! using the Bevy engine, utilizing custom image fonts.
//!
//! It breaks down text into individual characters and represents them as
//! sprites in the game world. This approach allows precise positioning and
//! styling of text at the character level, suitable for scenarios where text
//! needs to be rendered dynamically or interactively.
//!
//! Key Features:
//! - `ImageFontSpriteText` component: Allows customization of text rendering,
//!   such as color and anchor point.
//! - Systems for rendering text to sprite entities and updating their
//!   configuration when text changes.
//! - Optional gizmo rendering for debugging purposes, available with the
//!   "gizmos" feature flag.
//!
//! This module is intended for advanced text rendering use cases, offering
//! fine-grained control over how text is displayed in the game world.

#[cfg(feature = "gizmos")]
pub mod gizmos;

use bevy_app::{App, Last, Plugin, PostUpdate};
use bevy_asset::Assets;
use bevy_camera::visibility::Visibility;
use bevy_color::Color;
use bevy_ecs::change_detection::DetectChangesMut as _;
use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::hierarchy::ChildOf;
use bevy_ecs::lifecycle::Remove;
use bevy_ecs::observer::On;
use bevy_ecs::query::{Changed, Or};
use bevy_ecs::reflect::ReflectComponent;
use bevy_ecs::resource::Resource;
use bevy_ecs::schedule::IntoScheduleConfigs as _;
use bevy_ecs::system::{Commands, Query, Res, ResMut};
use bevy_image::TextureAtlasLayout;
use bevy_math::Vec3;
use bevy_reflect::{Reflect, prelude::ReflectDefault};
use bevy_sprite::{Anchor, Sprite};
use bevy_transform::TransformSystems;
use bevy_transform::components::Transform;
use derive_setters::Setters;

#[cfg(feature = "gizmos")]
use crate::atlas_sprites::gizmos::ImageFontTextGizmoData;
use crate::render_context::{RenderConfig, RenderContext};
use crate::{
    ImageFont, ImageFontScalingMode, ImageFontSystems, ImageFontText, LetterSpacing,
    ReportedMissingCharacters, log_font_not_loaded, report_missing_characters,
    sync_texts_with_font_changes,
};

/// Internal plugin for conveniently organizing the code related to this
/// module's feature.
#[derive(Default)]
pub(crate) struct AtlasSpritesPlugin;

impl Plugin for AtlasSpritesPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<ExcessSprites>()
            .register_type::<ImageFontSpriteText>()
            .register_type::<ImageFontGlyph>()
            .register_type::<ImageFontGlyphOutline>()
            .add_systems(
                PostUpdate,
                set_up_sprites
                    .after(sync_texts_with_font_changes)
                    .before(TransformSystems::Propagate)
                    .in_set(ImageFontSystems),
            )
            .add_systems(Last, despawn_excess_sprites.in_set(ImageFontSystems))
            .add_observer(remove_sprites_of_removed_text);

        #[cfg(feature = "gizmos")]
        {
            gizmos::build(app);
        }
    }
}

/// Text rendered using an [`ImageFont`] as individual sprites.
///
/// This struct provides fields for customizing text rendering, such as
/// alignment, color, and scaling behavior.
///
/// - `anchor`: Specifies the alignment point of the text relative to its
///   position.
/// - `color`: Uniform tint applied to all glyphs.
/// - `scaling_mode`: Controls how scaling is applied to glyph dimensions.
#[derive(Debug, Clone, Reflect, Default, Component, Setters)]
#[reflect(Component, Default, Debug)]
#[setters(into)]
#[require(ImageFontText, Transform, Visibility)]
#[non_exhaustive]
pub struct ImageFontSpriteText {
    /// The alignment point of the text relative to its position. For example,
    /// `Anchor::TopLeft` aligns the text's top-left corner to its position.
    pub anchor: Anchor,

    /// The color applied to the rendered text. This color affects all glyphs
    /// equally, allowing you to tint the text uniformly.
    pub color: Color,

    /// The color of the outline, for fonts whose textures hold an outline
    /// around their glyphs (see [`ImageFont::outline_layers`]).
    ///
    /// When `None`, the outline keeps the color it has in the font texture,
    /// tinted by `color` like the rest of the glyph. When set, each glyph is
    /// drawn as two sprites: the outline in this color, and the inside of the
    /// glyph in `color` on top of it. Every outline sprite is placed slightly
    /// behind the glyph sprites, so outlines never cover neighboring glyphs.
    /// Fonts without an outline ignore this setting.
    ///
    /// The default value is `None`.
    pub outline_color: Option<Color>,

    /// Determines how scaling is applied to the glyph dimensions when adjusting
    /// them to match the desired font height.
    ///
    /// This field allows control over how fractional scaling values are
    /// handled, using the [`ImageFontScalingMode`] enum. It provides options to
    /// truncate, round, or retain precise fractional values, depending on
    /// your rendering requirements.
    ///
    /// The default value is `ImageFontScalingMode::Rounded`.
    pub scaling_mode: ImageFontScalingMode,

    /// Determines a constant kerning between characters. The spacing is given
    /// at the font's native height and is scaled proportionally based on the
    /// current font height.
    pub letter_spacing: LetterSpacing,
}

/// The glyph a child sprite of an [`ImageFontSpriteText`] draws, for effects
/// that style or move glyphs one at a time, such as typewriters, waves or
/// per-character colors.
///
/// Every glyph sprite of the text has one, and so does every outline sprite,
/// which also has [`ImageFontGlyphOutline`]; a glyph's outline sprite has the
/// same `index` as its glyph sprite.
///
/// The text sets each sprite's [`Sprite`], [`Transform`] and
/// `ImageFontGlyph` when its [`ImageFontText`] or [`ImageFontSpriteText`]
/// changes, and leaves them alone otherwise. It never changes a sprite's
/// [`Visibility`]. An effect that changes the sprites should run after
/// [`set_up_sprites`] in [`PostUpdate`], e.g. `.after(ImageFontSystems)`,
/// so the text's changes don't overwrite it for a frame; to move a glyph, set
/// its translation to [`Self::translation`] plus an offset.
///
/// [`ImageFontSystems`]: crate::ImageFontSystems
#[derive(Debug, Clone, Copy, PartialEq, Reflect, Component)]
#[reflect(Component, Debug, PartialEq)]
#[non_exhaustive]
pub struct ImageFontGlyph {
    /// The glyph's position among the glyphs of the text, counted from 0 in
    /// text order across all lines. Characters that aren't drawn, such as
    /// newlines, characters the font has no glyph for and no fallback
    /// character, or the whitespace a line wraps at, aren't counted.
    pub index: usize,

    /// The character the glyph draws. This is the fallback character for a
    /// character the font has no glyph for.
    pub character: char,

    /// The line the glyph is on, counted from 0, after splitting the text at
    /// newlines and wrapping it at [`ImageFontText::max_width`].
    pub line: usize,

    /// The glyph's position among the glyphs of its line, counted from 0.
    pub column: usize,

    /// The translation the text gives the sprite, relative to the text
    /// entity.
    pub translation: Vec3,
}

/// Marks the child sprites of an [`ImageFontSpriteText`] that draw a glyph's
/// outline in [`ImageFontSpriteText::outline_color`]. They also have the
/// [`ImageFontGlyph`] of the glyph they outline.
#[derive(Debug, Clone, Copy, Default, Reflect, Component)]
#[reflect(Component, Default, Debug)]
pub struct ImageFontGlyphOutline;

/// Stores a mapping between characters and their corresponding sprite entities.
/// This is used to manage text rendering at the entity level.
#[derive(Debug, Clone, Default, Component)]
struct ImageFontTextData {
    /// Basically a map between character index and character sprite
    sprites: Vec<Entity>,

    /// The outline sprites of the characters drawn with an outline color, in
    /// text order.
    outline_sprites: Vec<Entity>,

    /// Stores debugging information for visualizing `ImageFontSpriteText` in
    /// the scene.
    ///
    /// This field is only available when the `gizmos` feature is enabled. It
    /// tracks glyph dimensions and other relevant data used for rendering
    /// debug gizmos, such as bounding boxes and anchor points.
    #[cfg(feature = "gizmos")]
    gizmo_data: ImageFontTextGizmoData,
}

/// System that renders each [`ImageFontText`] as child [`Sprite`] entities,
/// where each sprite represents a character in the text. Each sprite is
/// positioned based on its order in the text, accounting for letter spacing,
/// scaling mode, and anchor alignment. This system only runs when the
/// `ImageFontText` or [`ImageFontSpriteText`] changes.
#[expect(
    private_interfaces,
    reason = "Systems are only `pub` for the sake of allowing dependent crates to use them for ordering"
)]
pub fn set_up_sprites(
    mut commands: Commands,
    mut query: Query<
        (
            Entity,
            &ImageFontText,
            &ImageFontSpriteText,
            Option<&mut ImageFontTextData>,
        ),
        Or<(Changed<ImageFontText>, Changed<ImageFontSpriteText>)>,
    >,
    mut child_query: Query<ChildSprite>,
    mut excess_sprites: ResMut<ExcessSprites>,
    image_fonts: Res<Assets<ImageFont>>,
    texture_atlas_layouts: Res<Assets<TextureAtlasLayout>>,
    mut reported_missing_characters: ResMut<ReportedMissingCharacters>,
) {
    for (entity, image_font_text, image_font_sprite_text, mut image_font_text_data) in &mut query {
        let mut maybe_new_image_font_text_data = None;
        let image_font_text_data = if let Some(image_font_text_data) = image_font_text_data.as_mut()
        {
            &mut *image_font_text_data
        } else {
            maybe_new_image_font_text_data.insert(ImageFontTextData::default())
        };

        let render_config = RenderConfig {
            letter_spacing: image_font_sprite_text.letter_spacing.to_f32(),
            offset_characters: true,
            apply_scaling: true,
            scaling_mode: image_font_sprite_text.scaling_mode,
            color: image_font_sprite_text.color,
            outline_color: image_font_sprite_text.outline_color,
            text_anchor: image_font_sprite_text.anchor,
        };

        let Some(image_font) = image_fonts.get(&image_font_text.font) else {
            log_font_not_loaded(image_font_text);
            maybe_insert_new_image_font_text_data(
                &mut commands,
                entity,
                maybe_new_image_font_text_data,
            );
            continue;
        };
        report_missing_characters(
            image_font_text,
            image_font,
            &mut reported_missing_characters,
        );

        let Some(render_context) = RenderContext::new(
            image_font,
            image_font_text,
            render_config,
            &texture_atlas_layouts,
        ) else {
            maybe_insert_new_image_font_text_data(
                &mut commands,
                entity,
                maybe_new_image_font_text_data,
            );
            continue;
        };

        let (glyph_sprites, outline_sprites) = text_sprites(&render_context, image_font_text_data);

        let mut sprite_sync = SpriteSync {
            commands: &mut commands,
            parent: entity,
            child_query: &mut child_query,
            excess_sprites: &mut excess_sprites.0,
        };
        sprite_sync.sync(&mut image_font_text_data.sprites, glyph_sprites, false);
        sprite_sync.sync(
            &mut image_font_text_data.outline_sprites,
            outline_sprites,
            true,
        );

        maybe_insert_new_image_font_text_data(
            &mut commands,
            entity,
            maybe_new_image_font_text_data,
        );
    }
}

/// Inserts a newly created `ImageFontTextData` component into an entity if one
/// was generated.
///
/// This function takes an `Option<ImageFontTextData>`, which may contain a
/// newly created instance. If it is `Some`, the function inserts the
/// `ImageFontTextData` into the provided entity. If it is `None`, no action is
/// taken.
///
/// # Parameters
/// - `commands`: A command buffer used to insert the component if
///   `maybe_new_image_font_text_data` is `Some`.
/// - `entity`: The entity that will receive the `ImageFontTextData`.
/// - `maybe_new_image_font_text_data`: An `Option<ImageFontTextData>` that
///   contains a newly created instance if one was generated earlier.
///
/// # Notes
/// - This function does not check whether the entity already has an
///   `ImageFontTextData` component; it simply inserts the given value if it
///   exists.
/// - If a new component is inserted, a debug message is logged.
fn maybe_insert_new_image_font_text_data(
    commands: &mut Commands,
    entity: Entity,
    maybe_new_image_font_text_data: Option<ImageFontTextData>,
) {
    if let Some(new_image_font_text_data) = maybe_new_image_font_text_data {
        bevy_log::debug!("Inserted new ImageFontTextData for entity {:?}", entity);
        commands.entity(entity).insert(new_image_font_text_data);
    }
}

/// How far behind the first glyph sprite the outline sprites are placed, so
/// that every outline is drawn before every glyph.
const OUTLINE_DEPTH: f32 = 0.001;

/// How far in front of each glyph sprite the next one is placed, so that
/// where glyphs overlap, the later glyph is drawn on top.
const GLYPH_DEPTH: f32 = 0.000_01;

/// Computes the sprites that draw the filtered text: one glyph sprite per
/// character, each [`GLYPH_DEPTH`] in front of the one before it, and one
/// outline sprite per character drawn with an outline color, placed
/// [`OUTLINE_DEPTH`] behind the first glyph sprite.
///
/// # Returns
/// The glyph sprites and the outline sprites, in text order.
fn text_sprites(
    render_context: &RenderContext,
    #[cfg_attr(
        not(feature = "gizmos"),
        expect(unused_variables, reason = "gizmos only")
    )]
    image_font_text_data: &mut ImageFontTextData,
) -> (Vec<GlyphSprite>, Vec<GlyphSprite>) {
    let mut glyph_sprites = Vec::new();
    let mut outline_sprites = Vec::new();
    #[cfg(feature = "gizmos")]
    image_font_text_data.gizmo_data.clear();

    let mut glyph_depth = 0.0;
    let mut index = 0;
    for (line_index, line) in render_context.lines().iter().enumerate() {
        let mut x_pos = render_context.line_start(line_index);
        let mut characters = line.filtered_chars().enumerate().peekable();
        while let Some((column, character)) = characters.next() {
            let transform = render_context.sprite_transform(
                line_index,
                &mut x_pos,
                character,
                characters.peek().map(|&(_, next_character)| next_character),
            );
            let glyph = |transform: Transform| ImageFontGlyph {
                index,
                character,
                line: line_index,
                column,
                translation: transform.translation,
            };

            if let Some(outline_sprite) = render_context.outline_sprite(character) {
                let mut outline_transform = transform;
                outline_transform.translation.z -= OUTLINE_DEPTH;
                outline_sprites.push(GlyphSprite {
                    sprite: outline_sprite,
                    transform: outline_transform,
                    glyph: glyph(outline_transform),
                });
            }
            let mut glyph_transform = transform;
            glyph_transform.translation.z += glyph_depth;
            glyph_depth += GLYPH_DEPTH;
            glyph_sprites.push(GlyphSprite {
                sprite: render_context.glyph_sprite(character),
                transform: glyph_transform,
                glyph: glyph(glyph_transform),
            });
            index += 1;

            #[cfg(feature = "gizmos")]
            gizmos::record_character_dimensions(
                render_context,
                character,
                &mut image_font_text_data.gizmo_data,
            );
        }
    }

    (glyph_sprites, outline_sprites)
}

/// A sprite that draws a glyph or a glyph's outline, as laid out by the text.
#[derive(Debug)]
struct GlyphSprite {
    /// The sprite drawing the glyph or outline.
    sprite: Sprite,
    /// Where the sprite is placed, relative to the text entity.
    transform: Transform,
    /// The glyph the sprite draws.
    glyph: ImageFontGlyph,
}

/// The components of a text entity's child sprite that are kept in sync with
/// its text.
type ChildSprite = (
    &'static mut Sprite,
    &'static mut Transform,
    Option<&'static mut ImageFontGlyph>,
);

/// Sprites no longer used by their text, despawned by
/// [`despawn_excess_sprites`].
///
/// They are despawned in [`Last`] because other `PostUpdate` systems, such as
/// Bevy's sprite rendering, may queue commands for them that panic if they are
/// applied after the sprite is despawned.
#[derive(Debug, Default, Resource)]
struct ExcessSprites(Vec<Entity>);

/// Despawns the sprites in [`ExcessSprites`].
fn despawn_excess_sprites(mut commands: Commands, mut excess_sprites: ResMut<ExcessSprites>) {
    for entity in excess_sprites.0.drain(..) {
        // The text entity may have been despawned along with its sprites.
        commands.entity(entity).try_despawn();
    }
}

/// Queues the sprites of a text whose [`ImageFontSpriteText`] is removed in
/// [`ExcessSprites`], and removes its [`ImageFontTextData`], so the text is no
/// longer drawn.
fn remove_sprites_of_removed_text(
    remove: On<Remove<ImageFontSpriteText>>,
    mut commands: Commands,
    mut texts: Query<&mut ImageFontTextData>,
    mut excess_sprites: ResMut<ExcessSprites>,
) {
    let entity = remove.entity;
    let Ok(mut image_font_text_data) = texts.get_mut(entity) else {
        return;
    };
    let image_font_text_data = &mut *image_font_text_data;
    excess_sprites.0.extend(
        image_font_text_data
            .sprites
            .drain(..)
            .chain(image_font_text_data.outline_sprites.drain(..)),
    );
    // The text entity may be being despawned.
    commands.entity(entity).try_remove::<ImageFontTextData>();
}

/// Keeps a text entity's child sprites in sync with the sprites its text
/// should be drawn with.
struct SpriteSync<'borrow, 'world, 'state, 'query_world, 'query_state> {
    /// Command buffer for spawning sprites.
    commands: &'borrow mut Commands<'world, 'state>,
    /// The text entity the sprites are children of.
    parent: Entity,
    /// Query for updating existing child sprites.
    child_query: &'borrow mut Query<'query_world, 'query_state, ChildSprite>,
    /// Where sprites that are no longer needed are collected for despawning.
    excess_sprites: &'borrow mut Vec<Entity>,
}

impl SpriteSync<'_, '_, '_, '_, '_> {
    /// Makes `entities` draw `sprites`: existing entities are updated in
    /// order, missing ones are spawned as children of the text entity, and
    /// excess ones are queued in [`ExcessSprites`] for despawning. An entity
    /// that is no longer a sprite, such as one that was despawned, is replaced
    /// in place by a newly spawned child sprite and queued for despawning.
    /// Spawned sprites get [`ImageFontGlyphOutline`] when `outline` is set.
    fn sync(&mut self, entities: &mut Vec<Entity>, sprites: Vec<GlyphSprite>, outline: bool) {
        self.excess_sprites
            .extend(entities.drain(sprites.len().min(entities.len())..));

        let mut sprites = sprites.into_iter();
        for (entity, new_sprite) in entities.iter_mut().zip(sprites.by_ref()) {
            if let Ok((mut sprite, mut transform, glyph)) = self.child_query.get_mut(*entity) {
                sprite.image = new_sprite.sprite.image;
                sprite.texture_atlas = new_sprite.sprite.texture_atlas;
                sprite.color = new_sprite.sprite.color;
                *transform = new_sprite.transform;
                if let Some(mut glyph) = glyph {
                    glyph.set_if_neq(new_sprite.glyph);
                } else {
                    self.commands.entity(*entity).insert(new_sprite.glyph);
                }
            } else {
                bevy_log::debug!(
                    "Replacing missing sprite {entity} of ImageFontSpriteText {}",
                    self.parent
                );
                self.excess_sprites.push(*entity);
                *entity = self.spawn(new_sprite, outline);
            }
        }

        for sprite in sprites {
            entities.push(self.spawn(sprite, outline));
        }
    }

    /// Spawns a child sprite of the text entity drawing `sprite`, marked with
    /// [`ImageFontGlyphOutline`] when `outline` is set.
    fn spawn(&mut self, sprite: GlyphSprite, outline: bool) -> Entity {
        let components = (
            sprite.sprite,
            sprite.transform,
            sprite.glyph,
            ChildOf(self.parent),
        );
        if outline {
            self.commands
                .spawn((components, ImageFontGlyphOutline))
                .id()
        } else {
            self.commands.spawn(components).id()
        }
    }
}

#[cfg(all(test, feature = "bmf"))]
mod tests;
