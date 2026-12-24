//! The howl: the camera looks up into the clouds over the spooky woods, and for a moment there is the
//! full moon.

use super::{Belongs, Stage};
use crate::round::Round;
use bevy::{
    camera::visibility::NoFrustumCulling,
    light::{NotShadowCaster, NotShadowReceiver},
    prelude::*,
    render::render_resource::AsBindGroup,
    shader::ShaderRef,
};
use boomboom_rules::Werewolf;

/// See shaders/moon.wesl.
#[derive(Asset, AsBindGroup, TypePath, Debug, Clone)]
pub struct NightSky {
    /// Time, how much of the moon is uncovered, and how light the day is.
    #[uniform(0)]
    pub params: Vec4,
    /// Where the moon is, as slopes to the right and up, and how large.
    #[uniform(1)]
    pub moon: Vec4,
}

impl Material for NightSky {
    fn fragment_shader() -> ShaderRef {
        "embedded://boomboom/scene/shaders/moon.wesl".into()
    }
    fn enable_shadows() -> bool {
        false
    }
}

/// How far up the camera looks, in degrees over the horizon.
pub const LOOKS_UP: f32 = 23.0;
const MOON: Vec3 = Vec3::new(0.10, 0.49, 0.058);
/// How far away the sky is.
pub const FAR: f32 = 220.0;

/// The sky, which is only there while somebody looks at it.
#[derive(Component)]
pub struct Heavens;

fn smooth(from: f32, to: f32, x: f32) -> f32 {
    let t = ((x - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// How far the camera is on its way up, from 0 to 1, given how long the howl has lasted.
fn tilt(age: f32) -> f32 {
    let end = Werewolf::HOWL_MS as f32;
    smooth(0.0, 950.0, age) * (1.0 - smooth(end - 850.0, end, age))
}

/// How much of the moon is seen. It comes out when the howl begins.
fn uncovered(age: f32) -> f32 {
    smooth(900.0, 1900.0, age) * (1.0 - smooth(2550.0, 3350.0, age))
}

fn howled_for(round: &Round) -> Option<f32> {
    let rules = round.rules.as_ref()?;
    rules.is_howling().then(|| rules.wolf.as_ref().map_or(0.0, |w| (rules.now - w.since) as f32))
}

/// How far the camera looks up right now.
pub fn tilted(round: &Round) -> f32 {
    howled_for(round).map_or(0.0, tilt)
}

pub fn sky(params: Vec4) -> NightSky {
    NightSky { params, moon: MOON.extend(0.0) }
}

/// Large enough for any window.
pub fn dome() -> Rectangle {
    Rectangle::new(1600.0, 440.0)
}

pub fn rise(
    mut commands: Commands,
    stage: Res<Stage>,
    round: Res<Round>,
    camera: Query<&Transform, (With<Camera3d>, Without<Heavens>)>,
    mut there: Query<(Entity, &mut Transform, &MeshMaterial3d<NightSky>), With<Heavens>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut skies: ResMut<Assets<NightSky>>,
) {
    let (age, Ok(camera)) = (howled_for(&round).filter(|_| stage.is_shown()), camera.single()) else { return };
    let Some(age) = age else {
        there.iter().for_each(|(entity, ..)| commands.entity(entity).despawn());
        return;
    };
    let params = Vec4::new(stage.clock, uncovered(age), stage.mood.daylight, 0.0);
    let place = Transform::from_translation(camera.translation + Vec3::new(0.0, 110.0, -FAR));
    if let Ok((_, mut at, material)) = there.single_mut() {
        *at = place;
        if let Some(mut sky) = skies.get_mut(&material.0) {
            sky.params = params;
        }
    } else {
        let sky = MeshMaterial3d(skies.add(sky(params)));
        commands.spawn((Heavens, Belongs, Mesh3d(meshes.add(dome())), sky, place, NoFrustumCulling, NotShadowCaster, NotShadowReceiver));
    }
}

/// It goes with the look it belongs to.
pub fn set(mut commands: Commands, there: Query<Entity, With<Heavens>>) {
    there.iter().for_each(|entity| commands.entity(entity).despawn());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_moon_is_out_while_the_camera_looks_up() {
        let end = Werewolf::HOWL_MS as f32;
        assert_eq!((tilt(0.0), tilt(end), uncovered(0.0), uncovered(end)), (0.0, 0.0, 0.0, 0.0));
        assert!((0..end as i32).map(|t| t as f32).all(|t| uncovered(t) == 0.0 || tilt(t) > 0.7));
        assert!(uncovered(2200.0) == 1.0 && tilt(2200.0) == 1.0);
        // It is somewhere the camera can see it.
        let up = LOOKS_UP.to_radians().tan();
        assert!((MOON.y - up).abs() < 0.2);
    }
}
