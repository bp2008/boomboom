//! The camera, the moon, and fitting the picture to the display.

use super::{
    Belongs, Stage,
    kit::{Kit, MOON},
    moon,
    sky::{self, Mood},
    theme::{self, Theme},
    warm::Warm,
};
use crate::{
    canvas::{Canvas, HEIGHT, ToLight},
    classic::BAR,
    conditions::Conditions,
    eye::Eye,
    round::Round,
    settings::{Quality, Settings},
};
use bevy::{
    anti_alias::{fxaa::{Fxaa, fxaa}, taa::TemporalAntiAliasing},
    camera::{Exposure, Hdr},
    core_pipeline::{
        Core3dSystems,
        fullscreen_material::FullscreenMaterial,
        prepass::{DepthPrepass, MotionVectorPrepass, NormalPrepass},
        tonemapping::{DebandDither, Tonemapping, tonemapping},
    },
    ecs::{schedule::ScheduleConfigs, system::BoxedSystem},
    light::{CascadeShadowConfig, CascadeShadowConfigBuilder, ShadowFilteringMethod},
    pbr::{ScreenSpaceAmbientOcclusion, ScreenSpaceTransmission, ScreenSpaceTransmissionQuality},
    post_process::bloom::Bloom,
    prelude::*,
    render::{RenderApp, extract_component::ExtractComponent, render_resource::ShaderType},
    shader::ShaderRef,
    window::{DisplayTarget, WindowSurfaceColorSpaces},
};

/// Brightness of ordinary white, and the brightest a highlight may get, in HDR.
const PAPER_WHITE: f32 = 203.0;
const PEAK: f32 = 1000.0;
const FIELD_OF_VIEW: f32 = 28.0;
/// How steeply the camera looks down.
const PITCH: f32 = 60.0;
/// How much is seen around the board while something comes from there.
const SURROUNDINGS: Vec2 = Vec2::new(1.5, 1.3);
/// Of whoever stands in the last row.
const HEADROOM: f32 = 1.0;

/// Scene brightness to display brightness. See shaders/display.wesl.
#[derive(Component, ExtractComponent, Clone, Copy, ShaderType, Default)]
#[extract_app(RenderApp)]
pub struct DisplayMap {
    peak: f32,
    exposure: f32,
    saturation: f32,
    vignette: f32,
}

impl FullscreenMaterial for DisplayMap {
    fn fragment_shader() -> ShaderRef {
        "embedded://boomboom/scene/shaders/display.wesl".into()
    }
    fn schedule_configs(system: ScheduleConfigs<BoxedSystem>) -> ScheduleConfigs<BoxedSystem> {
        // Both this and FXAA swap the picture's two buffers. Without an order between them, some frames are black.
        system.in_set(Core3dSystems::PostProcess).after(tonemapping).before(fxaa)
    }
}

#[derive(Component)]
pub struct Moon;

pub fn set_up(mut commands: Commands) {
    commands.spawn((
        Moon,
        Belongs,
        DirectionalLight { color: Color::srgb(0.70, 0.80, 1.0), illuminance: 420.0, shadow_maps_enabled: true, ..default() },
        Transform::from_translation(MOON).looking_at(Vec3::ZERO, Vec3::Y),
    ));
}

/// Swaps the 3D camera in and out, and asks the window for HDR while it is in use.
#[allow(clippy::too_many_arguments)]
pub fn switch(
    mut commands: Commands,
    settings: Res<Settings>,
    round: Res<Round>,
    kit: Option<Res<Kit>>,
    warm: Res<Warm>,
    mut cameras: Query<(Entity, &mut DisplayMap), With<Camera3d>>,
    mut moon: Single<(&mut DirectionalLight, &mut Transform), With<Moon>>,
    flat: Single<(&mut Camera, &mut ToLight), Without<Camera3d>>,
    mut parts: Query<&mut Visibility, With<Belongs>>,
    window: Single<(&mut DisplayTarget, Option<&WindowSurfaceColorSpaces>), With<Window>>,
    mut images: ResMut<Assets<Image>>,
    mut built: Local<Option<(Quality, usize, Conditions)>>,
    mut told: Local<Option<bool>>,
) {
    let ready = warm.is_ready(&settings);
    let shown = settings.scene && round.rules.is_some() && ready;
    let drawn = shown || (settings.scene && kit.is_some() && !ready);
    // Behind the menu, any will do.
    let look = round.rules.as_ref().map_or(0, theme::look_of);
    let wanted = drawn.then_some((settings.quality, look, round.conditions));
    if *built != wanted {
        let same_camera = built.zip(wanted).is_some_and(|(old, new)| old.0 == new.0);
        *built = wanted;
        if !same_camera {
            cameras.iter().for_each(|(e, _)| commands.entity(e).despawn());
        }
        if let (Some((quality, look, conditions)), Some(kit)) = (wanted, &kit) {
            let theme = &kit.themes[look];
            let mood = round.rules.as_ref().map_or_else(|| sky::mood(&theme.air, theme.drift, boomboom_rules::Level::Temple, conditions), |rules| sky::mood_of(theme, rules, conditions));
            let shine = daylight(kit, theme, &mood, &mut images);
            let (light, place) = &mut *moon;
            let c = mood.air.sunlight;
            light.color = Color::srgb(c.x, c.y, c.z);
            light.illuminance = mood.air.lux;
            light.shadow_maps_enabled = mood.air.lux > 0.0;
            **place = Transform::from_translation(mood.air.sun).looking_at(Vec3::ZERO, Vec3::Y);
            if same_camera {
                for (camera, mut map) in &mut cameras {
                    commands.entity(camera).insert(shine.clone());
                    *map = display(&mood);
                }
            } else {
                spawn_camera(&mut commands, quality, &mood, shine);
            }
        }
    }
    // The bar and the menus are drawn on top, and see-through where there is nothing.
    let (mut flat, mut to_light) = flat.into_inner();
    flat.clear_color = ClearColorConfig::Custom(if shown { Color::NONE } else { Color::BLACK });
    for mut visibility in &mut parts {
        visibility.set_if_neq(if drawn { Visibility::Inherited } else { Visibility::Hidden });
    }

    let (mut target, got) = window.into_inner();
    // In the menus too, so that nothing changes when a round starts.
    let hdr = settings.scene && settings.hdr;
    target.set_if_neq(DisplayTarget {
        hdr,
        paper_white_nits: hdr.then_some(PAPER_WHITE),
        peak_luminance_nits: hdr.then_some(PEAK),
        ..default()
    });
    let is_hdr = hdr && got.is_some_and(|g| g.resolved.is_hdr());
    if told.replace(is_hdr) != Some(is_hdr) {
        info!("HDR is {}", if is_hdr { "on" } else { "off" });
    }
    to_light.hdr.x = if is_hdr { 1.0 } else { 0.0 };
    for (_, mut map) in &mut cameras {
        map.peak = if is_hdr { PEAK / PAPER_WHITE } else { 1.0 };
    }
}

/// What comes from the whole sky.
fn daylight(kit: &Kit, theme: &Theme, mood: &Mood, images: &mut Assets<Image>) -> EnvironmentMapLight {
    let air = &mood.air;
    let Some(sky) = mood.sky else { return theme.sky.clone().with_intensity(air.strength) };
    let [above, around, below] = [air.above, air.around, air.below].map(|c| Color::linear_rgb(c.x, c.y, c.z));
    let gradient = EnvironmentMapLight::hemispherical_gradient(images, above, around, below);
    EnvironmentMapLight { specular_map: kit.skies[sky].clone(), ..gradient.with_intensity(air.strength) }
}

fn display(mood: &Mood) -> DisplayMap {
    let air = &mood.air;
    DisplayMap { peak: 1.0, exposure: air.exposure, saturation: air.saturation, vignette: air.vignette }
}

fn spawn_camera(commands: &mut Commands, quality: Quality, mood: &Mood, shine: EnvironmentMapLight) {
    let mut camera = commands.spawn((
        Camera3d::default(),
        Camera { order: -1, ..default() },
        Projection::Perspective(PerspectiveProjection { fov: FIELD_OF_VIEW.to_radians(), ..default() }),
        Hdr,
        Msaa::Off,
        Exposure::INDOOR,
        (Tonemapping::None, DebandDither::Disabled),
        Bloom { intensity: 0.09, ..Bloom::NATURAL },
        display(mood),
        DepthPrepass,
        shine,
        // For ice. It costs nothing where there is none.
        ScreenSpaceTransmission { steps: 1, quality: if quality == Quality::High { ScreenSpaceTransmissionQuality::Medium } else { ScreenSpaceTransmissionQuality::Low } },
    ));
    match quality {
        Quality::Low => _ = camera.insert((Fxaa::default(), ShadowFilteringMethod::Hardware2x2)),
        Quality::High => {
            camera.insert((
                NormalPrepass,
                MotionVectorPrepass,
                TemporalAntiAliasing::default(),
                ScreenSpaceAmbientOcclusion::default(),
            ));
        }
    }
}

/// Where a camera has to be to see the whole board below the bar.
///
/// `half` is half the size of the board, `aspect` the shape of the window, `top` the highest point it
/// may reach on the screen (1 being the edge), `bottom` how far down the lowest one, and `edge` how close it may get
/// to the sides.
fn frame(half: Vec2, aspect: f32, top: f32, bottom: f32, edge: f32) -> (f32, f32) {
    let (up, back) = PITCH.to_radians().sin_cos();
    let scale = 1.0 / (FIELD_OF_VIEW.to_radians() / 2.0).tan();
    // On the screen, of a point on the floor, for a camera this far from a point `centre` in front of it.
    let project = |x: f32, z: f32, y: f32, distance: f32, centre: f32| {
        let z = z - centre;
        let depth = distance - y * up - z * back;
        (x * scale / aspect / depth, (y * back - z * up) * scale / depth)
    };
    let middle = (top - bottom) / 2.0;
    let place = |distance: f32| {
        // Move along until there is as much room above as below.
        let (mut low, mut high) = (-half.y * 4.0 - 5.0, half.y * 4.0 + 5.0);
        for _ in 0..40 {
            let centre = (low + high) / 2.0;
            let far = project(0.0, -half.y, HEADROOM, distance, centre).1;
            let near = project(0.0, half.y, 0.0, distance, centre).1;
            if (far + near) / 2.0 > middle { high = centre } else { low = centre }
        }
        (low + high) / 2.0
    };
    let (mut low, mut high) = (half.length() * 1.5, half.length() * 40.0 + 40.0);
    for _ in 0..40 {
        let distance = (low + high) / 2.0;
        let centre = place(distance);
        let far = project(half.x, -half.y, HEADROOM, distance, centre);
        let near = project(half.x, half.y, 0.0, distance, centre);
        let fits = far.1 <= top && near.1 >= -bottom && far.0.max(near.0) <= edge;
        if fits { high = distance } else { low = distance }
    }
    (high, place(high))
}

pub fn aim(
    stage: Res<Stage>,
    round: Res<Round>,
    eye: Res<Eye>,
    canvas: Res<Canvas>,
    window: Single<&Window>,
    camera: Single<(&mut Transform, &mut Projection), With<Camera3d>>,
    mut shadows: Query<&mut CascadeShadowConfig, With<Moon>>,
    mut last: Local<(Vec4, [(f32, f32); 2])>,
    mut smoothing: Query<&mut TemporalAntiAliasing>,
    mut display: Query<&mut DisplayMap>,
    mut drawn: Local<Option<(u32, usize)>>,
) {
    let Some(rules) = &round.rules else { return };
    let this = (round.number, stage.look);
    if drawn.replace(this) != Some(this) {
        // Nothing of the last round may show through, nor of the last stage.
        smoothing.iter_mut().for_each(|mut s| s.reset = true);
    }
    // The world goes pale when time stands still.
    for mut map in &mut display {
        let wanted = stage.mood.air.saturation * (1.0 - 0.82 * stage.still);
        if (map.saturation - wanted).abs() > 1e-3 {
            map.saturation = wanted;
        }
    }
    let aspect = window.physical_width().max(1) as f32 / window.physical_height().max(1) as f32;
    // Televisions that cut off the edges get a smaller picture.
    let edge = 1.0 / canvas.zoom_out;
    let bar = BAR / canvas.size.y.max(HEIGHT);
    // A little of what surrounds the board belongs in the picture.
    let (middle, half) = eye.on_floor(rules);
    let half = half + Vec2::new(0.35, 0.3);
    let foot = canvas.foot / canvas.size.y.max(HEIGHT);
    let key = Vec4::new(half.x, half.y, aspect, edge + bar * 8.0 + foot * 64.0);
    if last.0 != key {
        // By itself, and with some of what surrounds the board.
        let frames = [half, half + SURROUNDINGS].map(|half| frame(half, aspect, edge * (1.0 - 2.0 * bar) - 0.02, edge * (1.0 - 2.0 * foot) - 0.02, edge - 0.02));
        *last = (key, frames);
    }
    let [near, wide] = last.1;
    let share = stage.wide * stage.wide * (3.0 - 2.0 * stage.wide);
    let (distance, centre) = (near.0.lerp(wide.0, share), near.1.lerp(wide.1, share));
    let (up, back) = PITCH.to_radians().sin_cos();
    let look_at = Vec3::new(middle.x, 0.0, middle.y + centre);
    let (mut place, mut projection) = camera.into_inner();
    *place = Transform::from_translation(look_at + Vec3::new(0.0, up, back) * distance).looking_at(look_at, Vec3::Y);
    place.translation += stage.shake(distance);
    let tilt = moon::tilted(&round);
    if tilt > 0.0 {
        place.rotation = Quat::from_rotation_x((-PITCH).lerp(moon::LOOKS_UP, tilt).to_radians());
    }
    let reach = half.length() + 4.0;
    if let Projection::Perspective(p) = &mut *projection {
        p.near = ((distance - reach) * 0.5).max(0.1);
        p.far = (distance + reach * 6.0).max(if tilt > 0.0 { moon::FAR * 8.0 } else { 0.0 });
    }
    for mut config in &mut shadows {
        *config = CascadeShadowConfigBuilder {
            num_cascades: 1,
            minimum_distance: (distance - reach).max(0.1),
            maximum_distance: distance + reach,
            first_cascade_far_bound: distance + reach,
            ..default()
        }
        .build();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::camera::CameraProjection;

    #[test]
    fn the_whole_board_is_in_the_picture() {
        for size in [(21, 11), (5, 5), (13, 7), (99, 99), (99, 5), (5, 99)] {
            for aspect in [21.0 / 9.0, 16.0 / 9.0, 4.0 / 3.0, 0.6] {
                let half = Vec2::new(size.0 as f32, size.1 as f32) / 2.0;
                let (distance, centre) = frame(half, aspect, 0.85, 0.98, 0.98);
                let (up, back) = PITCH.to_radians().sin_cos();
                let look_at = Vec3::new(0.0, 0.0, centre);
                let camera = Transform::from_translation(look_at + Vec3::new(0.0, up, back) * distance).looking_at(look_at, Vec3::Y);
                let lens = PerspectiveProjection { fov: FIELD_OF_VIEW.to_radians(), aspect_ratio: aspect, ..default() };
                let clip = lens.get_clip_from_view() * camera.to_matrix().inverse();
                let mut most = Vec2::ZERO;
                for corner in [Vec2::new(-1.0, -1.0), Vec2::new(1.0, -1.0), Vec2::new(-1.0, 1.0), Vec2::new(1.0, 1.0)] {
                    let on = clip.project_point3(Vec3::new(corner.x * half.x, 0.0, corner.y * half.y));
                    assert!(on.x.abs() < 0.99 && on.y < 0.86 && on.y > -0.99, "{size:?} at {aspect}: {on}");
                    most = most.max(on.xy().abs());
                }
                // And no smaller than it has to be.
                assert!(most.x > 0.95 || most.y > 0.7, "{size:?} at {aspect}: {most}");
            }
        }
    }
}
