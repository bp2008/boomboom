//! Draws what is thin and fast, such as rain, after the edges have been smoothed. Smoothing over time
//! mixes in only a little of every new picture where nothing solid moves, so a drop that is
//! somewhere else in the next one would hardly be seen at all.

use bevy::{
    anti_alias::taa::temporal_anti_alias,
    core_pipeline::{
        core_3d::{Transparent3d, main_transparent_pass_3d},
        schedule::{Core3d, Core3dSystems},
    },
    ecs::entity::EntityHashMap,
    platform::collections::HashMap,
    prelude::*,
    render::{
        Extract, ExtractSchedule, Render, RenderApp, RenderSystems,
        camera::ExtractedCamera,
        render_phase::{PhaseItem as _, PhaseItemExtraIndex, SortedRenderPhase, ViewSortedRenderPhases},
        render_resource::{RenderPassDescriptor, StoreOp},
        renderer::{RenderContext, ViewQuery},
        view::{ExtractedView, RetainedViewEntity, ViewDepthStencilTexture, ViewTarget},
    },
};

/// A transparent mesh that is drawn late. It must not share a batch with others ([`NoAutomaticBatching`]), because Bevy
/// makes those before it is taken out, and goes through the rest by counting how many are in each.
#[derive(Component)]
pub struct Late;

/// Which ones they are.
#[derive(Resource, Default)]
struct Chosen(EntityHashMap<()>);

/// What was taken out of the ordinary pass, for each camera.
#[derive(Resource, Default)]
struct Waiting(HashMap<RetainedViewEntity, SortedRenderPhase<Transparent3d>>);

pub fn build(app: &mut App) {
    let Some(render) = app.get_sub_app_mut(RenderApp) else { return };
    render
        .init_resource::<Chosen>()
        .init_resource::<Waiting>()
        .add_systems(ExtractSchedule, choose)
        .add_systems(Render, forget.after(RenderSystems::PhaseSort).before(RenderSystems::PrepareResourcesBatchPhases))
        .add_systems(Core3d, take_out.in_set(Core3dSystems::MainPass).before(main_transparent_pass_3d))
        .add_systems(Core3d, (draw, put_back).chain().in_set(Core3dSystems::EarlyPostProcess).after(temporal_anti_alias));
}

fn choose(late: Extract<Query<Entity, With<Late>>>, mut chosen: ResMut<Chosen>) {
    chosen.0.clear();
    chosen.0.extend(late.iter().map(|entity| (entity, ())));
}

/// Bevy keeps the items from one frame to the next, and with them which part of its lists they were drawn
/// from. One that is passed over this time would be drawn with what was true long ago, even beyond the end of
/// a list, which is an error that ends the game. Like this it is not drawn.
fn forget(mut phases: ResMut<ViewSortedRenderPhases<Transparent3d>>) {
    for item in phases.values_mut().flat_map(|phase| phase.items.values_mut()) {
        let (range, extra) = item.batch_range_and_extra_index_mut();
        if matches!(extra, PhaseItemExtraIndex::IndirectParametersIndex { .. }) {
            (*range, *extra) = (0..0, PhaseItemExtraIndex::None);
        }
    }
}

fn take_out(
    view: ViewQuery<&ExtractedView>,
    chosen: Res<Chosen>,
    mut phases: ResMut<ViewSortedRenderPhases<Transparent3d>>,
    mut waiting: ResMut<Waiting>,
) {
    let id = view.into_inner().retained_view_entity;
    let Some(phase) = phases.get_mut(&id) else { return };
    let keys: Vec<_> = phase.items.keys().filter(|(_, main)| chosen.0.contains_key(&**main)).copied().collect();
    let late = waiting.0.entry(id).or_default();
    for key in keys {
        late.items.extend(phase.items.shift_remove(&key).map(|item| (key, item)));
    }
}

fn draw(
    world: &World,
    view: ViewQuery<(&ExtractedCamera, &ExtractedView, &ViewTarget, &ViewDepthStencilTexture)>,
    waiting: Res<Waiting>,
    mut ctx: RenderContext,
) {
    let entity = view.entity();
    let (camera, extracted, target, depth) = view.into_inner();
    let Some(late) = waiting.0.get(&extracted.retained_view_entity).filter(|late| !late.items.is_empty()) else { return };
    let mut pass = ctx.begin_tracked_render_pass(RenderPassDescriptor {
        label: Some("late"),
        color_attachments: &[Some(target.get_color_attachment())],
        depth_stencil_attachment: Some(depth.get_attachment(StoreOp::Store)),
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    });
    if let Some(viewport) = &camera.viewport {
        pass.set_camera_viewport(viewport);
    }
    if let Err(problem) = late.render(&mut pass, world, entity) {
        error_once!("Drawing late: {problem:?}");
    }
}

/// Bevy keeps them from one frame to the next.
fn put_back(view: ViewQuery<&ExtractedView>, mut phases: ResMut<ViewSortedRenderPhases<Transparent3d>>, mut waiting: ResMut<Waiting>) {
    let id = view.into_inner().retained_view_entity;
    if let (Some(phase), Some(late)) = (phases.get_mut(&id), waiting.0.get_mut(&id)) {
        phase.items.extend(late.items.drain(..));
    }
}
