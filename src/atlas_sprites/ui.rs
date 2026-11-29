//! UI text drawn as one [`ImageNode`] per glyph, laid out and kept in sync
//! with its text the same way as [`ImageFontSpriteText`] sprites.
//!
//! [`ImageFontSpriteText`]: super::ImageFontSpriteText

use bevy_app::{App, PostUpdate};
use bevy_color::Color;
use bevy_ecs::bundle::Bundle;
use bevy_ecs::change_detection::DetectChangesMut as _;
use bevy_ecs::component::Component;
use bevy_ecs::entity::Entity;
use bevy_ecs::hierarchy::{ChildOf, Children};
use bevy_ecs::query::{Changed, Or, QueryItem, With, Without};
use bevy_ecs::reflect::ReflectComponent;
use bevy_ecs::schedule::IntoScheduleConfigs as _;
use bevy_ecs::system::{Commands, Query, ResMut};
use bevy_ecs::world::EntityWorldMut;
use bevy_math::{Rect, Vec2, Vec3};
use bevy_reflect::{Reflect, prelude::ReflectDefault};
use bevy_sprite::{Anchor, Sprite};
use bevy_ui::widget::ImageNode;
use bevy_ui::{Node, PositionType, UiSystems, Val, ZIndex};
use derive_setters::Setters;

use super::{
    ExcessGlyphs, GlyphChildQuery, GlyphChildren, GlyphDrawing, GlyphSync, GlyphTextAssets,
    remove_glyphs_of_removed_text,
};
use crate::render_context::{RenderConfig, RenderContext};
use crate::{
    ImageFontScalingMode, ImageFontSystems, ImageFontText, LetterSpacing,
    sync_texts_with_font_changes,
};

/// Adds UI glyph text to `app`.
pub(super) fn build(app: &mut App) {
    app.register_type::<ImageFontUiText>()
        .add_systems(
            PostUpdate,
            set_up_ui_glyphs
                .after(sync_texts_with_font_changes)
                // Bevy doesn't order `UiSystems::Stack` after `Prepare`, and
                // glyph nodes missing from the stack aren't drawn.
                .before(UiSystems::Prepare)
                .before(UiSystems::Stack)
                .in_set(ImageFontSystems),
        )
        .add_observer(remove_glyphs_of_removed_text::<ImageFontUiText, ImageFontUiTextData>);
}

/// UI text rendered using an [`ImageFont`](crate::ImageFont) as one [`ImageNode`] per glyph.
///
/// The text node gets one child node, its line box, which is the size of the
/// text (see [`ImageFont::measure`](crate::ImageFont::measure)) and so sizes the text node like any other
/// content. Each glyph is drawn by a child node of the line box, which has an
/// [`ImageFontGlyph`](super::ImageFontGlyph) for effects that change glyphs
/// one at a time. Every outline is drawn below every glyph, and where glyphs
/// overlap, the later glyph is drawn on top.
///
/// The text is laid out as [`ImageFontSpriteText`](super::ImageFontSpriteText)
/// lays out text anchored at its top-left corner, with positions and sizes in
/// logical pixels, so it follows `UiScale` without being laid out again.
#[derive(Debug, Clone, Reflect, Default, Component, Setters)]
#[reflect(Component, Default, Debug)]
#[setters(into)]
#[require(ImageFontText, Node)]
#[non_exhaustive]
pub struct ImageFontUiText {
    /// The color applied to the rendered text. This color affects all glyphs
    /// equally, allowing you to tint the text uniformly.
    pub color: Color,

    /// The color of the outline, for fonts whose textures hold an outline
    /// around their glyphs (see
    /// [`ImageFont::outline_layers`](crate::ImageFont::outline_layers)).
    ///
    /// When `None`, the outline keeps the color it has in the font texture,
    /// tinted by `color` like the rest of the glyph. When set, each glyph is
    /// drawn as two nodes: the outline in this color, and the inside of the
    /// glyph in `color` on top of it. Fonts without an outline ignore this
    /// setting.
    ///
    /// The default value is `None`.
    pub outline_color: Option<Color>,

    /// How fractional glyph sizes and advances are handled when the text is
    /// scaled to [`ImageFontText::font_height`]. See
    /// [`ImageFontSpriteText::scaling_mode`](super::ImageFontSpriteText::scaling_mode).
    ///
    /// The default value is `ImageFontScalingMode::Rounded`.
    pub scaling_mode: ImageFontScalingMode,

    /// Determines a constant kerning between characters. The spacing is given
    /// at the font's native height and is scaled proportionally based on the
    /// current font height.
    pub letter_spacing: LetterSpacing,
}

/// The line box node of an [`ImageFontUiText`], which holds its glyph nodes.
#[derive(Debug, Clone, Copy, Default, Component)]
pub(crate) struct ImageFontUiLineBox;

/// The child entities an [`ImageFontUiText`] is drawn with.
#[derive(Debug, Clone, Component)]
pub(crate) struct ImageFontUiTextData {
    /// The text's line box node, the parent of its glyph nodes.
    line_box: Entity,
    /// The glyph nodes, in text order.
    glyphs: Vec<Entity>,
    /// The outline nodes of the characters drawn with an outline color, in
    /// text order.
    outlines: Vec<Entity>,
}

impl GlyphChildren for ImageFontUiTextData {
    fn drain_children(&mut self) -> impl Iterator<Item = Entity> {
        self.glyphs
            .drain(..)
            .chain(self.outlines.drain(..))
            .chain([self.line_box])
    }
}

/// The node of the line box of text whose line box is `size` large.
fn line_box_node(size: Vec2) -> Node {
    Node {
        width: Val::Px(size.x),
        height: Val::Px(size.y),
        flex_shrink: 0.0,
        ..Node::default()
    }
}

/// System that renders each [`ImageFontText`] with an [`ImageFontUiText`] as
/// glyph nodes in a line box node, as [`ImageFontUiText`] describes. This
/// system only runs when the `ImageFontText` or the `ImageFontUiText` changes.
#[expect(
    private_interfaces,
    reason = "Systems are only `pub` for the sake of allowing dependent crates to use them for ordering"
)]
pub fn set_up_ui_glyphs(
    mut commands: Commands,
    mut query: Query<
        (
            Entity,
            &ImageFontText,
            &ImageFontUiText,
            Option<&mut ImageFontUiTextData>,
        ),
        Or<(Changed<ImageFontText>, Changed<ImageFontUiText>)>,
    >,
    mut line_boxes: Query<&mut Node, (With<ImageFontUiLineBox>, Without<ImageNode>)>,
    mut child_query: GlyphChildQuery<UiGlyph>,
    mut excess_glyphs: ResMut<ExcessGlyphs>,
    mut assets: GlyphTextAssets,
) {
    for (entity, image_font_text, ui_text, mut data) in &mut query {
        let render_config = RenderConfig {
            letter_spacing: ui_text.letter_spacing.to_f32(),
            offset_characters: true,
            apply_scaling: true,
            scaling_mode: ui_text.scaling_mode,
            color: ui_text.color,
            outline_color: ui_text.outline_color,
            text_anchor: Anchor::TOP_LEFT,
        };
        let Some(render_context) = assets.render_context(image_font_text, render_config) else {
            continue;
        };
        let line_box = line_box_node(render_context.line_box_size());

        let mut new_data = None;
        let data = if let Some(data) = data.as_mut() {
            let data = &mut **data;
            if let Ok(mut node) = line_boxes.get_mut(data.line_box) {
                node.set_if_neq(line_box);
            } else {
                bevy_log::debug!("Replacing missing line box of ImageFontUiText {entity}");
                excess_glyphs.0.extend(data.drain_children());
                data.line_box = spawn_line_box(&mut commands, entity, line_box);
            }
            data
        } else {
            new_data.insert(ImageFontUiTextData {
                line_box: spawn_line_box(&mut commands, entity, line_box),
                glyphs: Vec::new(),
                outlines: Vec::new(),
            })
        };

        let replaced = GlyphSync::<UiGlyph> {
            commands: &mut commands,
            parent: data.line_box,
            child_query: &mut child_query,
            excess_glyphs: &mut excess_glyphs.0,
        }
        .sync_text(&render_context, &mut data.glyphs, &mut data.outlines);
        if replaced {
            sort_line_box_children(&mut commands, data);
        }

        if let Some(new_data) = new_data {
            commands.entity(entity).insert(new_data);
        }
    }
}

/// Spawns a line box node with `node` as a child of the text node `parent`.
fn spawn_line_box(commands: &mut Commands, parent: Entity, node: Node) -> Entity {
    commands
        .spawn((node, ImageFontUiLineBox, ChildOf(parent)))
        .id()
}

/// Sorts the children of the line box of `data` into text order, outlines
/// first, since glyph nodes with the same [`ZIndex`] are stacked in child
/// order.
fn sort_line_box_children(commands: &mut Commands, data: &ImageFontUiTextData) {
    let order: Vec<Entity> = data.outlines.iter().chain(&data.glyphs).copied().collect();
    commands
        .entity(data.line_box)
        .queue(move |mut line_box: EntityWorldMut<'_>| {
            if let Some(mut children) = line_box.get_mut::<Children>() {
                children.sort_by_key(|child| order.iter().position(|entity| entity == child));
            }
        });
}

/// The [`ZIndex`] of outline nodes among the glyph nodes of a line box, which
/// draws every outline below every glyph.
const OUTLINE_Z_INDEX: ZIndex = ZIndex(-1);

/// A glyph or a glyph's outline drawn as an image node in the text's line box.
#[derive(Debug)]
struct UiGlyph {
    /// The image node drawing the glyph or outline.
    image_node: ImageNode,
    /// Where the glyph is drawn in the line box, in logical pixels with y
    /// pointing down.
    rect: Rect,
    /// The stacking order of the node among the glyph nodes.
    z_index: ZIndex,
}

impl UiGlyph {
    /// The image node drawing what `sprite` draws.
    fn image_node(sprite: Sprite) -> ImageNode {
        ImageNode {
            image: sprite.image,
            texture_atlas: sprite.texture_atlas,
            color: sprite.color,
            ..ImageNode::default()
        }
    }

    /// The node placing the glyph at its rectangle in the line box.
    fn node(&self) -> Node {
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(self.rect.min.x),
            top: Val::Px(self.rect.min.y),
            width: Val::Px(self.rect.width()),
            height: Val::Px(self.rect.height()),
            ..Node::default()
        }
    }
}

impl GlyphDrawing for UiGlyph {
    type Placement = Rect;
    type Components = (&'static mut ImageNode, &'static mut Node);

    fn place(
        render_context: &RenderContext,
        line_index: usize,
        x_pos: &mut f32,
        character: char,
        next_character: Option<char>,
    ) -> Rect {
        render_context.line_box_glyph_rect(
            Anchor::TOP_LEFT,
            line_index,
            x_pos,
            character,
            next_character,
        )
    }

    fn glyph(sprite: Sprite, rect: Rect, _index: usize) -> Self {
        Self {
            image_node: Self::image_node(sprite),
            rect,
            z_index: ZIndex::default(),
        }
    }

    fn outline(sprite: Sprite, rect: Rect) -> Self {
        Self {
            image_node: Self::image_node(sprite),
            rect,
            z_index: OUTLINE_Z_INDEX,
        }
    }

    fn translation(&self) -> Vec3 {
        self.rect.min.extend(0.0)
    }

    fn update(self, (mut image_node, mut node): QueryItem<'_, '_, Self::Components>) {
        node.set_if_neq(self.node());
        image_node.image = self.image_node.image;
        image_node.texture_atlas = self.image_node.texture_atlas;
        image_node.color = self.image_node.color;
    }

    fn into_bundle(self) -> impl Bundle {
        (self.node(), self.image_node, self.z_index)
    }
}

#[cfg(all(test, feature = "bmf"))]
mod tests;
