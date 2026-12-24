//! Shows one of everything behind the menu, where nobody sees it. The graphics card's programs are
//! made when something is first drawn, which would otherwise leave the first round black for a while.

use super::{
    Belongs, creatures, make, moon,
    kit::{Kit, Metal},
    scenery,
    stage::solid,
    tracks,
};
use crate::settings::{Quality, Settings};
use bevy::{
    light::NotShadowCaster,
    prelude::*,
    render::{Render, RenderApp, RenderSystems, render_resource::PipelineCache},
};
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

/// How many programs are still being made.
#[derive(Resource, Clone, Default)]
pub struct Pending(Arc<AtomicUsize>);

#[derive(Resource, Default)]
pub struct Warm {
    /// Ready to be shown with these settings.
    done: Option<Quality>,
    samples: Option<Entity>,
    /// Frames in a row in which there was nothing left to make.
    quiet: u32,
}

impl Warm {
    #[cfg(test)]
    pub fn already(quality: Quality) -> Self {
        Warm { done: Some(quality), ..default() }
    }
    pub fn is_ready(&self, settings: &Settings) -> bool {
        self.done == Some(settings.quality)
    }
}

pub fn build(app: &mut App) {
    let pending = Pending::default();
    app.init_resource::<Warm>().insert_resource(pending.clone());
    if let Some(render) = app.get_sub_app_mut(RenderApp) {
        render.insert_resource(pending).add_systems(
            Render,
            (|cache: Res<PipelineCache>, pending: Res<Pending>| {
                pending.0.store(cache.waiting_pipelines().count(), Ordering::Relaxed);
            })
            .in_set(RenderSystems::Cleanup),
        );
    }
}

pub fn warm_up(
    mut commands: Commands,
    mut warm: ResMut<Warm>,
    pending: Res<Pending>,
    settings: Res<Settings>,
    kit: Option<Res<Kit>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut skies: ResMut<Assets<moon::NightSky>>,
) {
    let Some(kit) = kit.filter(|_| settings.scene && !warm.is_ready(&settings)) else {
        if let Some(samples) = warm.samples.take() {
            commands.entity(samples).despawn();
        }
        return;
    };
    if warm.samples.is_none() {
        warm.quiet = 0;
        let root = commands.spawn((Belongs, Transform::from_xyz(0.0, 0.0, -8.0))).id();
        warm.samples = Some(root);
        let mut put = |mesh: &Handle<Mesh>, material: &Metal| {
            commands.spawn((solid(mesh, material, Transform::default()), ChildOf(root)));
        };
        let (ball, chunk) = (&kit.ball, &kit.chunk);
        for (mesh, material) in [
            (&kit.kerb, &kit.pale),
            (&kit.bowl, &kit.gold),
            (&kit.bowl, &kit.marble),
            (ball, &kit.gold),
            (ball, &kit.iron),
            (ball, &kit.eyes),
            (&kit.ring, &kit.halo_gold),
            (&kit.rod, &kit.beam),
            (ball, &kit.ember),
            (&kit.hull, &kit.steel),
            (chunk, &kit.ice),
            (&kit.items[0], &kit.art_lit),
            (&kit.peel, &kit.art),
        ] {
            put(mesh, material);
        }
        for (mesh, material) in creatures::samples(&kit) {
            commands.spawn((solid(&mesh, &material, Transform::default()), ChildOf(root)));
        }
        commands.spawn((Mesh3d(meshes.add(moon::dome())), MeshMaterial3d(skies.add(moon::sky(Vec4::ZERO))), NotShadowCaster, ChildOf(root)));
        commands.spawn((Transform::default(), Visibility::Inherited, ChildOf(root))).with_children(|p| kit.pelt.trophy(p));
        let print = meshes.add(tracks::mesh(&[(Vec3::ZERO, 0.0, 1.0)]));
        commands.spawn((solid(&print, &kit.track, Transform::from_rotation(Quat::from_rotation_x(0.8))), NotShadowCaster, ChildOf(root)));
        let ground = meshes.add(make::ground(Vec2::ONE, 4.0));
        for theme in &kit.themes {
            for model in [&theme.blocks[0], &theme.barriers[0], &theme.hammered] {
                scenery::put(&mut commands, root, model, Transform::default(), false, true);
            }
            if let Some(s) = &theme.scenery {
                for model in s.border.iter().take(1).chain(s.lamp.iter().map(|l| &l.model)).chain(s.back.iter().take(1)) {
                    scenery::put(&mut commands, root, model, Transform::default(), false, true);
                }
            }
            for water in [&theme.floor, &theme.ground] {
                commands.spawn((
                    Mesh3d(ground.clone()),
                    MeshMaterial3d(water.clone()),
                    Transform::from_rotation(Quat::from_rotation_x(0.8)),
                    ChildOf(root),
                ));
            }
            for rubble in &theme.rubble {
                commands.spawn((solid(chunk, &rubble.skins[0], Transform::default()), NotShadowCaster, ChildOf(root)));
            }
        }
        for (shadow_maps_enabled, x) in [(false, 0.0), (true, 1.0)] {
            let light = PointLight { shadow_maps_enabled, ..default() };
            commands.spawn((light, Transform::from_xyz(x, 1.0, 1.0), ChildOf(root)));
        }
        return;
    }
    warm.quiet = if pending.0.load(Ordering::Relaxed) == 0 { warm.quiet + 1 } else { 0 };
    // Making some of them can turn up more, and it takes a few frames until the first are asked for.
    if warm.quiet > 20 {
        warm.done = Some(settings.quality);
        info!("The 3D look is ready");
    }
}
