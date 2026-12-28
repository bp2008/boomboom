//! What nobody should have to look for on the co-op levels: light that rises around the way out, and above whatever can
//! bring somebody back to life.

use super::{fx::Fx, stage::Stage};
use crate::round::Round;
use bevy::{asset::RenderAssetUsages, light::{NotShadowCaster, NotShadowReceiver}, mesh::{Indices, PrimitiveTopology}, prelude::*};
use boomboom_rules::{Area, ItemKind, Pos, Tile, World as Rules};
use std::{collections::HashMap, f32::consts::TAU};

/// How high the light goes around the way out, and above an item.
const CURTAIN: f32 = 0.95;
const BEAM: f32 = 4.6;
/// How thick the line on the ground is, half of it.
const LINE: f32 = 0.045;
/// Green for the way out, and gold for a second life.
pub const WAY_OUT: Vec3 = Vec3::new(0.16, 1.0, 0.34);
pub const NEW_LIFE: Vec3 = Vec3::new(1.0, 0.80, 0.34);

/// Is there a way out that one can use now? It is marked before that as well, but does not shine yet.
pub fn is_open(rules: &Rules) -> bool {
    rules.coop.as_ref().is_some_and(|c| c.opened.is_some() || c.lift.is_some())
}
/// Where somebody can be brought back to life from.
pub fn lives(rules: &Rules) -> impl Iterator<Item = Pos> + '_ {
    rules.squares().filter(|(_, s)| s.item.kind == ItemKind::Resurrection && s.tile == Tile::Empty).map(|(pos, _)| pos)
}

/// A mesh that is only light, brighter or darker at each of its points.
#[derive(Default)]
struct Light {
    points: Vec<[f32; 3]>,
    colours: Vec<[f32; 4]>,
    corners: Vec<u32>,
}
impl Light {
    fn side(&mut self, points: [Vec3; 4], alphas: [f32; 4]) {
        let first = self.points.len() as u32;
        self.points.extend(points.map(|p| p.to_array()));
        self.colours.extend(alphas.map(|a| [1.0, 1.0, 1.0, a]));
        self.corners.extend([0, 1, 2, 0, 2, 3].map(|k| first + k));
    }
    fn mesh(self) -> Mesh {
        let up = vec![[0.0, 1.0, 0.0]; self.points.len()];
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.points)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, up)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.colours)
            .with_inserted_indices(Indices::U32(self.corners))
    }
}

/// The corners of an area on the ground, one after the other around it.
fn corners(area: Area, place: impl Fn(Pos) -> Vec3) -> [Vec3; 4] {
    let (from, to) = (place(area.from), place(area.to));
    [Vec3::new(from.x - 0.5, from.y, from.z + 0.5), Vec3::new(to.x + 0.5, from.y, from.z + 0.5), Vec3::new(to.x + 0.5, from.y, to.z - 0.5), Vec3::new(from.x - 0.5, from.y, to.z - 0.5)]
}

/// A line on the ground around an area.
fn line(corners: &[Vec3; 4]) -> Mesh {
    let mut light = Light::default();
    let middle = (corners[0] + corners[2]) / 2.0;
    for k in 0..4 {
        let (a, b) = (corners[k], corners[(k + 1) % 4]);
        let out = |p: Vec3, by: f32| p + Vec3::new((p.x - middle.x).signum() * by, 0.035, (p.z - middle.z).signum() * by);
        light.side([out(a, LINE), out(b, LINE), out(b, -LINE), out(a, -LINE)], [1.0; 4]);
        // And a shine to both sides of it.
        light.side([out(a, LINE), out(b, LINE), out(b, -0.42), out(a, -0.42)], [0.55, 0.55, 0.0, 0.0]);
    }
    light.mesh()
}
/// Light that rises from that line, and fades on its way.
fn curtain(corners: &[Vec3; 4]) -> Mesh {
    let mut light = Light::default();
    for k in 0..4 {
        let (a, b) = (corners[k], corners[(k + 1) % 4]);
        // In two steps, so that it is brightest close to the ground.
        for (low, high, from, to) in [(0.03, 0.30, 0.62, 0.24), (0.30, 1.0, 0.24, 0.0)] {
            light.side([a + Vec3::Y * low * CURTAIN, b + Vec3::Y * low * CURTAIN, b + Vec3::Y * high * CURTAIN, a + Vec3::Y * high * CURTAIN], [from, from, to, to]);
        }
    }
    light.mesh()
}
/// A pillar of light, one tile wide and one high, and brightest in its middle: a few sheets through the same line.
fn pillar() -> Mesh {
    let mut light = Light::default();
    for k in 0..6 {
        let aside = Quat::from_rotation_y(TAU * k as f32 / 6.0) * Vec3::X * 0.5;
        for (low, high, from, to) in [(0.0, 0.35, 0.34, 0.20), (0.35, 1.0, 0.20, 0.0)] {
            light.side([Vec3::Y * low, aside + Vec3::Y * low, aside + Vec3::Y * high, Vec3::Y * high], [from, 0.0, 0.0, to]);
        }
    }
    light.mesh()
}

/// For films: shows which tiles nobody can walk on, in red, and the edges of all others, to compare that with the looks.
#[cfg(feature = "capture")]
pub static SHOWS_TILES: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

#[cfg(feature = "capture")]
pub fn show_tiles(
    mut commands: Commands,
    mut shown: Local<Option<Entity>>,
    stage: Res<Stage>,
    round: Res<Round>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut paints: ResMut<Assets<StandardMaterial>>,
) {
    let (Some(rules), Some(root)) = (&round.rules, stage.root) else { return };
    if !SHOWS_TILES.load(std::sync::atomic::Ordering::Relaxed) || *shown == stage.root {
        return;
    }
    *shown = stage.root;
    let (mut open, mut shut) = (Light::default(), Light::default());
    for (pos, square) in rules.squares() {
        let c = corners(Area { from: pos, to: pos }, |p| stage.middle(p)).map(|p| p + Vec3::Y * 0.03);
        let middle = (c[0] + c[2]) / 2.0;
        if square.tile == Tile::Barrier {
            shut.side(c.map(|p| p.lerp(middle, 0.06)), [0.55; 4]);
        } else {
            (0..4).for_each(|k| open.side([c[k], c[(k + 1) % 4], c[(k + 1) % 4].lerp(middle, 0.09), c[k].lerp(middle, 0.09)], [1.0; 4]));
        }
    }
    for (light, colour) in [(open, Color::srgb(0.1, 1.0, 0.3)), (shut, Color::srgb(1.0, 0.05, 0.05))] {
        let paint = paints.add(StandardMaterial { base_color: colour, unlit: true, cull_mode: None, alpha_mode: AlphaMode::Blend, ..default() });
        commands.spawn((Mesh3d(meshes.add(light.mesh())), MeshMaterial3d(paint), NotShadowCaster, NotShadowReceiver, ChildOf(root)));
    }
}

struct Looks {
    pillar: Handle<Mesh>,
    life: Handle<StandardMaterial>,
    /// Of a way out that is open, and of one that is not.
    out: [Handle<StandardMaterial>; 2],
}

#[derive(Default)]
pub struct Shown {
    root: Option<Entity>,
    looks: Option<Looks>,
    exit: Option<(Area, bool)>,
    parts: Vec<Entity>,
    beams: HashMap<Pos, Entity>,
}

pub fn follow(
    mut commands: Commands,
    mut shown: Local<Shown>,
    stage: Res<Stage>,
    mut fx: ResMut<Fx>,
    round: Res<Round>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut paints: ResMut<Assets<StandardMaterial>>,
    mut places: Query<&mut Transform, With<Beacon>>,
) {
    let shown = &mut *shown;
    if shown.root != stage.root {
        // They went with the last stage.
        *shown = Shown { root: stage.root, looks: shown.looks.take(), ..default() };
    }
    let (Some(rules), Some(root)) = (&round.rules, stage.root) else { return };
    let looks = shown.looks.get_or_insert_with(|| {
        let mut light = |colour: Vec3, strength: f32| {
            let c = colour * strength;
            paints.add(StandardMaterial { base_color: Color::linear_rgb(c.x, c.y, c.z), unlit: true, fog_enabled: false, cull_mode: None, alpha_mode: AlphaMode::Add, ..default() })
        };
        Looks { life: light(NEW_LIFE, 2.6), out: [light(WAY_OUT, 1.5), light(WAY_OUT, 0.35)], pillar: meshes.add(pillar()) }
    });
    let mut put = |mesh: &Handle<Mesh>, paint: &Handle<StandardMaterial>, place: Transform| {
        commands.spawn((Beacon, Mesh3d(mesh.clone()), MeshMaterial3d(paint.clone()), place, NotShadowCaster, NotShadowReceiver, ChildOf(root))).id()
    };

    // --- The way out ---
    let exit = rules.coop.as_ref().and_then(|c| c.exit()).map(|e| (e, is_open(rules)));
    let mut gone = vec![];
    if exit != shown.exit {
        gone.append(&mut shown.parts);
        if let Some((area, is_open)) = exit {
            let corners = corners(area, |p| stage.middle(p));
            let paint = &looks.out[usize::from(!is_open)];
            shown.parts.push(put(&meshes.add(line(&corners)), paint, Transform::default()));
            if is_open {
                shown.parts.push(put(&meshes.add(curtain(&corners)), paint, Transform::default()));
            }
        }
        shown.exit = exit;
    }
    if let Some((area, true)) = exit {
        let corners = corners(area, |p| stage.middle(p));
        // The light breathes.
        if let Some(mut place) = shown.parts.get(1).and_then(|e| places.get_mut(*e).ok()) {
            let ground = corners[0].y;
            let high = 1.0 + 0.16 * (stage.clock * 2.6).sin();
            *place = Transform::from_xyz(0.0, ground * (1.0 - high), 0.0).with_scale(Vec3::new(1.0, high, 1.0));
        }
        for k in 0..4 {
            let (a, b) = (corners[k], corners[(k + 1) % 4]);
            if fx.chance.unit() < stage.dt * 3.0 * a.distance(b) {
                let at = a.lerp(b, fx.chance.unit());
                let speed = fx.chance.range(1.9, 3.4);
                fx.spark(at + Vec3::Y * 0.05, Vec3::Y * speed, 0.6, 0.022, WAY_OUT * 14.0);
            }
        }
    }

    // --- New lives ---
    let lives: Vec<Pos> = if rules.coop.is_some() { lives(rules).collect() } else { vec![] };
    shown.beams.retain(|pos, beam| lives.contains(pos) || {
        gone.push(*beam);
        false
    });
    for pos in lives {
        let at = stage.middle(pos);
        let beam = *shown.beams.entry(pos).or_insert_with(|| put(&looks.pillar, &looks.life, Transform::from_scale(Vec3::ZERO)));
        if let Ok(mut place) = places.get_mut(beam) {
            let wide = 1.05 + 0.14 * (stage.clock * 3.4).sin();
            *place = Transform::from_translation(at + Vec3::Y * 0.03).with_rotation(Quat::from_rotation_y(stage.clock * 0.8)).with_scale(Vec3::new(wide, BEAM, wide));
        }
        if fx.chance.unit() < stage.dt * 16.0 {
            let away = Quat::from_rotation_y(fx.chance.range(0.0, TAU)) * Vec3::X * 0.32;
            fx.spark(at + away, Vec3::Y * 4.6, 0.8, 0.028, NEW_LIFE * 16.0);
        }
    }
    gone.into_iter().for_each(|e| commands.entity(e).despawn());
}

#[derive(Component)]
pub struct Beacon;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_way_out_is_marked_along_the_edges_of_its_tiles() {
        let area = Area { from: Pos::new(3, 1), to: Pos::new(4, 3) };
        let around = corners(area, |p| Vec3::new(p.x as f32, 0.2, -p.y as f32));
        assert_eq!(around, [Vec3::new(2.5, 0.2, -0.5), Vec3::new(4.5, 0.2, -0.5), Vec3::new(4.5, 0.2, -3.5), Vec3::new(2.5, 0.2, -3.5)]);
    }
}
