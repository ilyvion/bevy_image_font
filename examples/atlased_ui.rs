//! Shows atlased UI text, which draws each glyph as its own UI node:
//! - The texts are laid out by `bevy_ui` in a column of nodes. Each text node
//!   is the size of its text, as the background and padding of the boxes show.
//! - The title is drawn with an outline color.
//! - The counter's glyphs bounce one at a time through their `UiTransform`,
//!   which the text never changes. The counter goes up when SPACE is pressed.

#![expect(
    clippy::mod_module_files,
    reason = "if present as common.rs, cargo thinks it's an example binary"
)]
#![expect(clippy::expect_used, reason = "only used when panics can't happen")]

use bevy::color::palettes::tailwind;
use bevy::input::common_conditions::input_just_pressed;
use bevy::prelude::*;
use bevy_asset_loader::prelude::AssetCollectionWorld as _;
use bevy_image_font::atlas_sprites::{ImageFontGlyph, ImageFontUiText};
use bevy_image_font::{ImageFontPlugin, ImageFontSystems, ImageFontText, TextJustify};

use crate::common::{DemoAssets, TEXT, asset_plugin};

mod common;

/// Tracks the number of vows judged during the application runtime.
///
/// This resource is updated when the user presses the SPACE key.
#[derive(Default, Debug, Resource)]
struct VowsJudged(u32);

pub(crate) fn main() {
    let mut app = App::new();
    app.add_plugins((
        DefaultPlugins
            .set(ImagePlugin::default_nearest())
            .set(asset_plugin()),
        ImageFontPlugin,
    ));
    app.world_mut().init_collection::<DemoAssets>();
    app.insert_resource(ClearColor(Color::srgb(0.2, 0.2, 0.2)))
        .init_resource::<VowsJudged>()
        .add_systems(Startup, spawn_ui)
        .add_systems(
            Update,
            (
                judge.run_if(input_just_pressed(KeyCode::Space)),
                update_vows_text,
            )
                .chain(),
        )
        .add_systems(PostUpdate, bounce_glyphs.after(ImageFontSystems))
        .run();
}

/// Marks the text that shows the number of vows judged, whose glyphs bounce.
#[derive(Component)]
struct VowsText;

/// Spawns a column of boxes, each holding a text.
fn spawn_ui(mut commands: Commands, assets: Res<DemoAssets>) {
    commands.spawn(Camera2d);

    let text_box = || {
        (
            Node {
                padding: UiRect::all(Val::Px(12.0)),
                ..default()
            },
            BackgroundColor(tailwind::SLATE_700.into()),
        )
    };

    commands
        .spawn(Node {
            width: Val::Percent(100.0),
            height: Val::Percent(100.0),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            row_gap: Val::Px(24.0),
            ..default()
        })
        .with_children(|root| {
            root.spawn(text_box()).with_child((
                ImageFontUiText::default()
                    .color(tailwind::AMBER_200)
                    .outline_color(Color::from(tailwind::GRAY_900)),
                ImageFontText::default()
                    .text("Atlased UI text")
                    .font(assets.bmf_packed_outline.clone())
                    .font_height(72.0),
            ));

            root.spawn(text_box()).with_child((
                ImageFontUiText::default(),
                ImageFontText::default()
                    .text(TEXT)
                    .font(assets.example.clone())
                    .font_height(24.0)
                    .max_width(300.0)
                    .justify(TextJustify::Center),
            ));

            root.spawn(text_box()).with_child((
                VowsText,
                ImageFontUiText::default().color(tailwind::SKY_300),
                ImageFontText::default()
                    .text("Press SPACE to judge!")
                    .font(assets.bmf_txt.clone()),
            ));
        });
}

/// Increments the number of vows judged.
fn judge(mut vows: ResMut<VowsJudged>) {
    vows.0 += 1;
}

/// Updates the text of the vows text when the number of vows judged changes.
fn update_vows_text(vows: Res<VowsJudged>, mut text: Query<&mut ImageFontText, With<VowsText>>) {
    if vows.is_changed() && vows.0 > 0 {
        text.single_mut().expect("there is one VowsText").text = format!("Vows judged: {}", vows.0);
    }
}

/// How many glyphs per second the bounce moves along the text.
const BOUNCE_GLYPHS_PER_SECOND: f32 = 12.0;

/// How many glyphs apart the bounces are.
const BOUNCE_SPACING: f32 = 24.0;

/// How high a glyph bounces, in logical pixels.
const BOUNCE_HEIGHT: f32 = 10.0;

/// Bounces the glyphs of the [`VowsText`] one at a time. A glyph node is a
/// child of its text's line box, which is a child of the text node.
#[expect(
    clippy::cast_precision_loss,
    reason = "texts don't have enough glyphs to lose precision"
)]
fn bounce_glyphs(
    time: Res<Time>,
    mut glyphs: Query<(&ImageFontGlyph, &ChildOf, &mut UiTransform)>,
    parents: Query<&ChildOf>,
    vows_texts: Query<(), With<VowsText>>,
) {
    let position = (time.elapsed_secs() * BOUNCE_GLYPHS_PER_SECOND) % BOUNCE_SPACING;
    for (glyph, line_box, mut transform) in &mut glyphs {
        let Ok(text) = parents.get(line_box.parent()) else {
            continue;
        };
        if !vows_texts.contains(text.parent()) {
            continue;
        }

        let distance = (glyph.index as f32 % BOUNCE_SPACING - position).abs();
        let lift = (1.0 - distance).max(0.0);
        transform.translation = Val2::px(0.0, -BOUNCE_HEIGHT * lift);
    }
}
