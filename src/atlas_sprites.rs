//! This module provides functionality for rendering text as one entity per
//! glyph using the Bevy engine, utilizing custom image fonts.
//!
//! It breaks down text into individual characters and draws each with its own
//! child entity: a sprite in the game world, or an image node in the UI. This
//! approach allows precise positioning and styling of text at the character
//! level, suitable for scenarios where text needs to be rendered dynamically
//! or interactively.
//!
//! Key Features:
//! - `ImageFontSpriteText` component: Draws text in the game world as
//!   sprites, with customization such as color and anchor point.
//! - `ImageFontUiText` component (with the `ui` feature): Draws text in the
//!   UI as image nodes, with the same customization except the anchor.
//! - Systems for rendering text to glyph entities and updating their
//!   configuration when text changes.
//! - Optional gizmo rendering of sprite text for debugging purposes, available
//!   with the "gizmos" feature flag.
//!
//! This module is intended for advanced text rendering use cases, offering
//! fine-grained control over how text is displayed.

#[cfg(feature = "gizmos")]
pub mod gizmos;
#[cfg(feature = "ui")]
mod ui;

use bevy_app::{App, Last, Plugin, PostUpdate};
use bevy_asset::Assets;
use bevy_camera::visibility::Visibility;
use bevy_color::Color;
use bevy_ecs::bundle::Bundle;
use bevy_ecs::change_detection::DetectChangesMut as _;
use bevy_ecs::component::{Component, Mutable};
use bevy_ecs::entity::Entity;
use bevy_ecs::hierarchy::ChildOf;
use bevy_ecs::lifecycle::Remove;
use bevy_ecs::observer::On;
use bevy_ecs::query::{Changed, Or, QueryData, QueryItem};
use bevy_ecs::reflect::ReflectComponent;
use bevy_ecs::resource::Resource;
use bevy_ecs::schedule::IntoScheduleConfigs as _;
use bevy_ecs::system::{Commands, Query, Res, ResMut, SystemParam};
use bevy_image::TextureAtlasLayout;
use bevy_math::Vec3;
use bevy_reflect::{Reflect, prelude::ReflectDefault};
use bevy_sprite::{Anchor, Sprite};
use bevy_transform::TransformSystems;
use bevy_transform::components::Transform;
use derive_setters::Setters;
#[cfg(feature = "ui")]
pub use ui::{ImageFontUiText, set_up_ui_glyphs};

#[cfg(feature = "gizmos")]
use crate::atlas_sprites::gizmos::ImageFontTextGizmoData;
use crate::render_context::{LineGlyph, RenderConfig, RenderContext};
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
        app.init_resource::<ExcessGlyphs>()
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
            .add_systems(Last, despawn_excess_glyphs.in_set(ImageFontSystems))
            .add_observer(remove_glyphs_of_removed_text::<ImageFontSpriteText, ImageFontTextData>);

        #[cfg(feature = "ui")]
        ui::build(app);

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

/// The glyph a child sprite of an [`ImageFontSpriteText`], or a glyph node of
/// an `ImageFontUiText`, draws, for effects that style or move glyphs one at
/// a time, such as typewriters, waves or per-character colors.
///
/// Every glyph sprite or node of the text has one, and so does every outline
/// sprite or node, which also has [`ImageFontGlyphOutline`]; a glyph's outline
/// has the same `index` as its glyph.
///
/// Sprite text sets each sprite's [`Sprite`], [`Transform`] and
/// `ImageFontGlyph` when its [`ImageFontText`] or [`ImageFontSpriteText`]
/// changes, and leaves them alone otherwise. UI text does the same with each
/// glyph node's `ImageNode`, `Node` and `ImageFontGlyph`, and never changes
/// its `UiTransform`. Neither changes a glyph's [`Visibility`]. An effect that
/// changes the glyphs should run after the text's system in [`PostUpdate`],
/// e.g. `.after(ImageFontSystems)`, so the text's changes don't overwrite it
/// for a frame. To move a sprite glyph, set its translation to
/// [`Self::translation`] plus an offset; to move a UI glyph, set its
/// `UiTransform` translation to the offset.
///
/// [`ImageFontSystems`]: crate::ImageFontSystems
#[derive(Debug, Clone, Copy, PartialEq, Reflect, Component)]
#[reflect(Component, Debug, PartialEq)]
#[non_exhaustive]
pub struct ImageFontGlyph {
    /// The glyph's position among the glyphs of the text, counted from 0 in
    /// text order across all lines. Characters that aren't drawn, such as
    /// newlines, characters the font has no glyph for and no fallback
    /// character, or the whitespace a line wraps at, aren't counted. In
    /// right-to-left text, text order runs from right to left on screen.
    pub index: usize,

    /// The character the glyph draws. This is the fallback character for a
    /// character the font has no glyph for, the mirrored form of a character
    /// such as a bracket in right-to-left text, e.g. `)` for `(`, if the font
    /// has it, and the form or ligature shaping drew a character with, such
    /// as the initial form `'\u{FE91}'` of the Arabic letter `'ب'`. A
    /// ligature is one glyph, with the `character` of its glyph.
    pub character: char,

    /// The line the glyph is on, counted from 0, after splitting the text at
    /// newlines and wrapping it at [`ImageFontText::max_width`].
    pub line: usize,

    /// The glyph's position among the glyphs of its line in text order,
    /// counted from 0.
    pub column: usize,

    /// For sprite text, the translation the text gives the sprite, relative
    /// to the text entity. For UI text, the position of the glyph node's
    /// top-left corner in the text's line box, in logical pixels with y
    /// pointing down; z is 0.
    pub translation: Vec3,
}

/// Marks the child sprites of an [`ImageFontSpriteText`], and the glyph nodes
/// of an `ImageFontUiText`, that draw a glyph's outline in the text's outline
/// color. They also have the [`ImageFontGlyph`] of the glyph they outline.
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
    mut child_query: GlyphChildQuery<SpriteGlyph>,
    mut excess_glyphs: ResMut<ExcessGlyphs>,
    mut assets: GlyphTextAssets,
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

        if let Some(render_context) = assets.render_context(image_font_text, render_config) {
            GlyphSync::<SpriteGlyph> {
                commands: &mut commands,
                parent: entity,
                child_query: &mut child_query,
                excess_glyphs: &mut excess_glyphs.0,
            }
            .sync_text(
                &render_context,
                &mut image_font_text_data.sprites,
                &mut image_font_text_data.outline_sprites,
            );

            #[cfg(feature = "gizmos")]
            {
                image_font_text_data.gizmo_data.clear();
                for character in render_context.drawn_chars_in_text_order() {
                    gizmos::record_character_dimensions(
                        &render_context,
                        character,
                        &mut image_font_text_data.gizmo_data,
                    );
                }
            }
        }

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

/// The assets and resources glyph text is laid out with.
#[derive(SystemParam)]
#[expect(
    clippy::single_char_lifetime_names,
    reason = "`SystemParam` requires the world lifetime to be named `'w`"
)]
struct GlyphTextAssets<'w> {
    /// The fonts texts are drawn with.
    image_fonts: Res<'w, Assets<ImageFont>>,
    /// The atlas layouts of the fonts' textures.
    texture_atlas_layouts: Res<'w, Assets<TextureAtlasLayout>>,
    /// The characters already warned about as missing from their font.
    reported_missing_characters: ResMut<'w, ReportedMissingCharacters>,
}

impl GlyphTextAssets<'_> {
    /// Creates the [`RenderContext`] that lays out `image_font_text` with
    /// `render_config`, after warning about the characters its font has no
    /// glyph for.
    ///
    /// # Returns
    /// The render context, or `None` if the text's font or one of its texture
    /// atlas layouts isn't loaded. A font that isn't loaded yet is logged at
    /// debug level.
    fn render_context<'text>(
        &'text mut self,
        image_font_text: &'text ImageFontText,
        render_config: RenderConfig,
    ) -> Option<RenderContext<'text>> {
        let Some(image_font) = self.image_fonts.get(&image_font_text.font) else {
            log_font_not_loaded(image_font_text);
            return None;
        };
        report_missing_characters(
            image_font_text,
            image_font,
            &mut self.reported_missing_characters,
        );

        RenderContext::new(
            image_font,
            image_font_text,
            render_config,
            &self.texture_atlas_layouts,
        )
    }
}

/// How far behind the first glyph sprite the outline sprites are placed, so
/// that every outline is drawn before every glyph.
const OUTLINE_DEPTH: f32 = 0.001;

/// How far in front of each glyph sprite the next one is placed, so that
/// where glyphs overlap, the later glyph is drawn on top.
const GLYPH_DEPTH: f32 = 0.000_01;

/// What a child entity of a text draws to show a glyph or a glyph's outline,
/// and where.
trait GlyphDrawing: Sized {
    /// Where a glyph and its outline are drawn.
    type Placement: Copy;

    /// The components of an existing child entity that are kept in sync with
    /// its text.
    type Components: QueryData + 'static;

    /// Computes where `character` is drawn on the line at `line_index`, and
    /// moves `x_pos` past it, accounting for kerning towards `next_character`.
    fn place(
        render_context: &RenderContext,
        line_index: usize,
        x_pos: &mut f32,
        character: char,
        next_character: Option<char>,
    ) -> Self::Placement;

    /// Draws the glyph at `index` in the text with `sprite`, at `placement`.
    fn glyph(sprite: Sprite, placement: Self::Placement, index: usize) -> Self;

    /// Draws a glyph's outline with `sprite`, at `placement`, below every
    /// glyph of the text.
    fn outline(sprite: Sprite, placement: Self::Placement) -> Self;

    /// The [`ImageFontGlyph::translation`] of the child drawing this.
    fn translation(&self) -> Vec3;

    /// Makes an existing child entity draw this.
    fn update(self, components: QueryItem<'_, '_, Self::Components>);

    /// The components a new child entity drawing this is spawned with.
    fn into_bundle(self) -> impl Bundle;
}

/// A child entity's drawing of a glyph or a glyph's outline, as laid out by
/// its text.
struct GlyphChild<D> {
    /// What the child draws, and where.
    drawing: D,
    /// The glyph the child draws.
    glyph: ImageFontGlyph,
}

/// Computes the children that draw the text: one glyph child per character,
/// and one outline child per character drawn with an outline color.
///
/// # Returns
/// The glyph children and the outline children, in text order.
fn glyph_children<D: GlyphDrawing>(
    render_context: &RenderContext,
) -> (Vec<GlyphChild<D>>, Vec<GlyphChild<D>>) {
    let mut glyphs = Vec::new();
    let mut outlines = Vec::new();

    let mut line_first_index = 0;
    for (line_index, line) in render_context.line_glyphs().iter().enumerate() {
        let mut x_pos = render_context.line_start(line_index);
        let mut line_glyphs = line.iter().peekable();
        while let Some(&LineGlyph { character, column }) = line_glyphs.next() {
            let index = line_first_index + column;
            let placement = D::place(
                render_context,
                line_index,
                &mut x_pos,
                character,
                line_glyphs.peek().map(|next_glyph| next_glyph.character),
            );
            let child = |drawing: D| GlyphChild {
                glyph: ImageFontGlyph {
                    index,
                    character,
                    line: line_index,
                    column,
                    translation: drawing.translation(),
                },
                drawing,
            };

            if let Some(outline_sprite) = render_context.outline_sprite(character) {
                outlines.push(child(D::outline(outline_sprite, placement)));
            }
            glyphs.push(child(D::glyph(
                render_context.glyph_sprite(character),
                placement,
                index,
            )));
        }
        line_first_index += line.len();
    }

    // Lines are laid out left to right; the children are kept in text order.
    glyphs.sort_by_key(|child| child.glyph.index);
    outlines.sort_by_key(|child| child.glyph.index);
    (glyphs, outlines)
}

/// A glyph or a glyph's outline drawn as a sprite. Each glyph sprite is placed
/// [`GLYPH_DEPTH`] in front of the one before it, and each outline sprite
/// [`OUTLINE_DEPTH`] behind the first glyph sprite.
#[derive(Debug)]
struct SpriteGlyph {
    /// The sprite drawing the glyph or outline.
    sprite: Sprite,
    /// Where the sprite is placed, relative to the text entity.
    transform: Transform,
}

impl GlyphDrawing for SpriteGlyph {
    type Placement = Transform;
    type Components = (&'static mut Sprite, &'static mut Transform);

    fn place(
        render_context: &RenderContext,
        line_index: usize,
        x_pos: &mut f32,
        character: char,
        next_character: Option<char>,
    ) -> Transform {
        render_context.sprite_transform(line_index, x_pos, character, next_character)
    }

    #[expect(
        clippy::cast_precision_loss,
        reason = "texts don't have enough glyphs to lose precision"
    )]
    fn glyph(sprite: Sprite, mut transform: Transform, index: usize) -> Self {
        transform.translation.z += index as f32 * GLYPH_DEPTH;
        Self { sprite, transform }
    }

    fn outline(sprite: Sprite, mut transform: Transform) -> Self {
        transform.translation.z -= OUTLINE_DEPTH;
        Self { sprite, transform }
    }

    fn translation(&self) -> Vec3 {
        self.transform.translation
    }

    fn update(self, (mut sprite, mut transform): QueryItem<'_, '_, Self::Components>) {
        sprite.image = self.sprite.image;
        sprite.texture_atlas = self.sprite.texture_atlas;
        sprite.color = self.sprite.color;
        *transform = self.transform;
    }

    fn into_bundle(self) -> impl Bundle {
        (self.sprite, self.transform)
    }
}

/// The query for a text's existing child entities drawn as `D`.
type GlyphChildQuery<'world, 'state, D> = Query<
    'world,
    'state,
    (
        <D as GlyphDrawing>::Components,
        Option<&'static mut ImageFontGlyph>,
    ),
>;

/// Glyph children no longer used by their text, despawned by
/// [`despawn_excess_glyphs`].
///
/// They are despawned in [`Last`] because other `PostUpdate` systems, such as
/// Bevy's sprite rendering, may queue commands for them that panic if they are
/// applied after the child is despawned.
#[derive(Debug, Default, Resource)]
struct ExcessGlyphs(Vec<Entity>);

/// Despawns the entities in [`ExcessGlyphs`].
fn despawn_excess_glyphs(mut commands: Commands, mut excess_glyphs: ResMut<ExcessGlyphs>) {
    for entity in excess_glyphs.0.drain(..) {
        // The text entity may have been despawned along with its children.
        commands.entity(entity).try_despawn();
    }
}

/// The record of the child entities a text draws its glyphs with.
trait GlyphChildren: Component<Mutability = Mutable> {
    /// Removes the child entities from the record.
    fn drain_children(&mut self) -> impl Iterator<Item = Entity>;
}

impl GlyphChildren for ImageFontTextData {
    fn drain_children(&mut self) -> impl Iterator<Item = Entity> {
        self.sprites.drain(..).chain(self.outline_sprites.drain(..))
    }
}

/// Queues the children of a text whose text component `T` is removed in
/// [`ExcessGlyphs`], and removes its `Data`, so the text is no longer drawn.
fn remove_glyphs_of_removed_text<T: Component, Data: GlyphChildren>(
    remove: On<Remove<T>>,
    mut commands: Commands,
    mut texts: Query<&mut Data>,
    mut excess_glyphs: ResMut<ExcessGlyphs>,
) {
    let entity = remove.entity;
    let Ok(mut data) = texts.get_mut(entity) else {
        return;
    };
    excess_glyphs.0.extend(data.drain_children());
    // The text entity may be being despawned.
    commands.entity(entity).try_remove::<Data>();
}

/// Keeps a text's child entities in sync with the glyphs its text should be
/// drawn with.
struct GlyphSync<'borrow, 'world, 'state, 'query_world, 'query_state, D: GlyphDrawing> {
    /// Command buffer for spawning children.
    commands: &'borrow mut Commands<'world, 'state>,
    /// The entity the children are children of.
    parent: Entity,
    /// Query for updating existing children.
    child_query: &'borrow mut GlyphChildQuery<'query_world, 'query_state, D>,
    /// Where children that are no longer needed are collected for despawning.
    excess_glyphs: &'borrow mut Vec<Entity>,
}

impl<D: GlyphDrawing> GlyphSync<'_, '_, '_, '_, '_, D> {
    /// Makes `glyphs` and `outlines` draw the glyphs and outlines of the text
    /// laid out by `render_context`.
    ///
    /// # Returns
    /// Whether an entity was replaced, which leaves its replacement after the
    /// parent's other children.
    fn sync_text(
        &mut self,
        render_context: &RenderContext,
        glyphs: &mut Vec<Entity>,
        outlines: &mut Vec<Entity>,
    ) -> bool {
        let (glyph_children, outline_children) = glyph_children::<D>(render_context);
        let replaced_glyph = self.sync(glyphs, glyph_children, false);
        let replaced_outline = self.sync(outlines, outline_children, true);
        replaced_glyph || replaced_outline
    }

    /// Makes `entities` draw `children`: existing entities are updated in
    /// order, missing ones are spawned as children of the parent, and excess
    /// ones are queued in [`ExcessGlyphs`] for despawning. An entity that no
    /// longer has the components of a glyph child, such as one that was
    /// despawned, is replaced in place by a newly spawned child and queued
    /// for despawning. Spawned children get [`ImageFontGlyphOutline`] when
    /// `outline` is set.
    ///
    /// # Returns
    /// Whether an entity was replaced.
    fn sync(
        &mut self,
        entities: &mut Vec<Entity>,
        children: Vec<GlyphChild<D>>,
        outline: bool,
    ) -> bool {
        self.excess_glyphs
            .extend(entities.drain(children.len().min(entities.len())..));

        let mut replaced = false;
        let mut children = children.into_iter();
        for (entity, new_child) in entities.iter_mut().zip(children.by_ref()) {
            if let Ok((components, glyph)) = self.child_query.get_mut(*entity) {
                new_child.drawing.update(components);
                if let Some(mut glyph) = glyph {
                    glyph.set_if_neq(new_child.glyph);
                } else {
                    self.commands.entity(*entity).insert(new_child.glyph);
                }
            } else {
                bevy_log::debug!(
                    "Replacing missing glyph {entity} of image font text {}",
                    self.parent
                );
                self.excess_glyphs.push(*entity);
                *entity = self.spawn(new_child, outline);
                replaced = true;
            }
        }

        for child in children {
            entities.push(self.spawn(child, outline));
        }
        replaced
    }

    /// Spawns a child of the parent drawing `child`, marked with
    /// [`ImageFontGlyphOutline`] when `outline` is set.
    fn spawn(&mut self, child: GlyphChild<D>, outline: bool) -> Entity {
        let components = (
            child.drawing.into_bundle(),
            child.glyph,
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
