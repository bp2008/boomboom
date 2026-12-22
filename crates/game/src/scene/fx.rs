//! Fire, smoke and sparks. Moved here and drawn as one mesh of squares that face the camera.

use super::Chance;
use bevy::{
    asset::RenderAssetUsages,
    camera::visibility::NoFrustumCulling,
    light::{NotShadowCaster, NotShadowReceiver},
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
    render::render_resource::AsBindGroup,
    shader::ShaderRef,
};

#[derive(Asset, AsBindGroup, TypePath, Debug, Clone)]
pub struct FxMaterial {
    /// Time and brightness of fire.
    #[uniform(0)]
    pub params: Vec4,
}

impl Material for FxMaterial {
    fn fragment_shader() -> ShaderRef {
        "embedded://boomboom/scene/shaders/fx.wesl".into()
    }
    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Premultiplied
    }
    fn enable_prepass() -> bool {
        false
    }
    fn enable_shadows() -> bool {
        false
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Smoke,
    Fire,
    /// The blue fire of angels.
    Holy,
    /// A streak of this colour.
    Spark(Vec3),
    /// Something light that falls: snow, or leaves, which tumble.
    Flake(Vec3, bool),
}

#[derive(Clone, Copy)]
struct Particle {
    kind: Kind,
    pos: Vec3,
    vel: Vec3,
    size: f32,
    growth: f32,
    /// Starts below zero for those that come later.
    age: f32,
    life: f32,
    seed: f32,
    roll: f32,
    heat: f32,
    drag: f32,
    lift: f32,
    opacity: f32,
}

const PUFF: Particle = Particle {
    kind: Kind::Smoke,
    pos: Vec3::ZERO,
    vel: Vec3::ZERO,
    size: 0.2,
    growth: 0.4,
    age: 0.0,
    life: 1.0,
    seed: 0.0,
    roll: 0.0,
    heat: 0.0,
    drag: 1.5,
    lift: 0.4,
    opacity: 0.5,
};

pub const EMBER: Vec3 = Vec3::new(30.0, 13.0, 3.0);
pub const FROST: Vec3 = Vec3::new(5.0, 14.0, 26.0);
pub const LASER: Vec3 = Vec3::new(3.0, 30.0, 6.0);
pub const PORTAL: Vec3 = Vec3::new(6.0, 16.0, 30.0);

/// More than this at once would slow things down without looking any fuller.
const MOST: usize = 2500;

#[derive(Resource, Default)]
pub struct Fx {
    live: Vec<Particle>,
    /// Where light comes from this frame, and how strong it is, for shading smoke.
    pub lights: Vec<(Vec3, f32)>,
    /// The light that reaches smoke from the sky.
    pub sky: Vec3,
    pub chance: Chance,
}

impl Fx {
    pub fn clear(&mut self) {
        self.live.clear();
    }

    fn add(&mut self, particle: Particle) {
        if self.live.len() < MOST {
            self.live.push(particle);
        }
    }
    /// How much of the usual amount to make. Less when there is a lot already.
    fn plenty(&self) -> f32 {
        1.0 - 0.75 * (self.live.len() as f32 / MOST as f32)
    }
    /// Whether something that happens `rate` times a second happens now.
    fn now(&mut self, rate: f32, dt: f32) -> bool {
        self.chance.unit() < rate * dt
    }

    pub fn spark(&mut self, pos: Vec3, vel: Vec3, life: f32, size: f32, colour: Vec3) {
        self.add(Particle { kind: Kind::Spark(colour), pos, vel, size, growth: 0.0, life, drag: 1.2, lift: -9.0, ..PUFF });
    }
    /// Sparks in all directions.
    pub fn burst(&mut self, at: Vec3, count: usize, speed: f32, colour: Vec3) {
        for _ in 0..count {
            let vel = (self.chance.direction() + Vec3::Y * 0.5) * self.chance.range(0.3, 1.0) * speed;
            let life = self.chance.range(0.25, 0.7);
            self.spark(at, vel, life, 0.022, colour);
        }
    }

    /// Fire that breaks out on a tile and burns for `seconds`.
    pub fn explosion(&mut self, at: Vec3, size: f32, seconds: f32, holy: bool) {
        let plenty = self.plenty();
        let many = |n: f32| (n * plenty).ceil() as usize;
        let kind = if holy { Kind::Holy } else { Kind::Fire };
        for _ in 0..many(8.0) {
            let c = &mut self.chance;
            let d = c.direction();
            let particle = Particle {
                kind,
                pos: at + d * size * 0.35,
                vel: d * c.range(0.6, 2.2) + Vec3::Y * if holy { 3.0 } else { 0.8 },
                size: size * c.range(0.7, 1.15),
                growth: 0.7,
                life: seconds + c.range(0.12, 0.34),
                seed: c.range(0.0, 60.0),
                roll: c.range(0.0, 6.28),
                heat: c.range(0.85, 1.0),
                drag: 3.2,
                lift: 1.6,
                opacity: 1.0,
                ..PUFF
            };
            self.add(particle);
        }
        // By day smoke is bright, and would hide more.
        let opacity = if self.sky.y > 0.2 { 0.27 } else { 0.42 };
        for _ in 0..many(if holy { 0.0 } else { 4.0 }) {
            let c = &mut self.chance;
            let d = c.direction();
            let particle = Particle {
                pos: at + d * size * 0.4 + Vec3::Y * 0.1,
                vel: d * c.range(0.2, 0.9) + Vec3::Y * c.range(0.5, 1.2),
                size: size * c.range(0.55, 0.85),
                growth: 0.5,
                // Appears as the fire dies.
                age: -(seconds + c.range(0.0, 0.15)),
                life: c.range(0.6, 1.3),
                seed: c.range(0.0, 60.0),
                roll: c.range(0.0, 6.28),
                opacity,
                ..PUFF
            };
            self.add(particle);
        }
        let colour = if holy { FROST } else { EMBER };
        self.burst(at, many(8.0), 9.0, colour);
    }

    pub fn fuse(&mut self, at: Vec3, dt: f32) {
        if self.now(90.0, dt) {
            let vel = (self.chance.direction() + Vec3::Y * 0.7) * self.chance.range(0.6, 2.2);
            let life = self.chance.range(0.1, 0.32);
            self.spark(at, vel, life, 0.014, EMBER);
        }
        if self.now(12.0, dt) {
            let seed = self.chance.range(0.0, 60.0);
            self.add(Particle { pos: at, vel: Vec3::Y * 0.5, size: 0.06, growth: 0.2, life: 0.7, seed, drag: 0.6, opacity: 0.3, ..PUFF });
        }
    }

    /// A steady flame, as in a brazier or behind a missile.
    pub fn flame(&mut self, at: Vec3, vel: Vec3, size: f32, dt: f32) {
        if self.now(34.0, dt) {
            let c = &mut self.chance;
            let off = Vec3::new(c.range(-0.6, 0.6), 0.0, c.range(-0.6, 0.6)) * size;
            let particle = Particle {
                kind: Kind::Fire,
                pos: at + off,
                vel: vel * c.range(0.8, 1.25) - off * 0.9,
                size: size * c.range(0.8, 1.2),
                growth: -size * 0.5,
                life: c.range(0.35, 0.65),
                seed: c.range(0.0, 60.0),
                roll: c.range(-0.3, 0.3),
                heat: c.range(0.75, 0.95),
                drag: 0.3,
                opacity: 0.9,
                ..PUFF
            };
            self.add(particle);
        }
        if self.now(2.5, dt) {
            let c = &mut self.chance;
            let up = Vec3::new(c.range(-0.4, 0.4), c.range(1.0, 2.0), c.range(-0.4, 0.4));
            let particle = Particle { kind: Kind::Spark(EMBER), pos: at, vel: up, size: 0.010, growth: 0.0, life: c.range(0.6, 1.4), drag: 0.4, lift: 0.3, ..PUFF };
            self.add(particle);
        }
    }

    /// Falls at a steady speed.
    pub fn flake(&mut self, pos: Vec3, vel: Vec3, size: f32, life: f32, colour: Vec3, tumbles: bool) {
        let roll = self.chance.range(0.0, 6.28);
        let kind = Kind::Flake(colour, tumbles);
        self.add(Particle { kind, pos, vel, size, growth: 0.0, life, roll, drag: 0.0, lift: 0.0, opacity: 1.0, ..PUFF });
    }

    /// Smoke or dust.
    pub fn puff(&mut self, at: Vec3, vel: Vec3, size: f32, life: f32, opacity: f32) {
        let (seed, roll) = (self.chance.range(0.0, 60.0), self.chance.range(0.0, 6.28));
        self.add(Particle { pos: at, vel, size, life, opacity, seed, roll, ..PUFF });
    }
}

#[derive(Component)]
pub struct FxMesh;

pub fn set_up(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<FxMaterial>>) {
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
    fill(&mut mesh, &Fx::default(), Vec3::X, Vec3::Y, Vec3::Z);
    commands.spawn((
        FxMesh,
        Mesh3d(meshes.add(mesh)),
        MeshMaterial3d(materials.add(FxMaterial { params: Vec4::ZERO })),
        NoFrustumCulling,
        NotShadowCaster,
        NotShadowReceiver,
        super::Belongs,
    ));
}

pub fn update(
    stage: Res<super::Stage>,
    mut fx: ResMut<Fx>,
    camera: Query<&Transform, With<Camera3d>>,
    drawn: Single<(&Mesh3d, &MeshMaterial3d<FxMaterial>), With<FxMesh>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<FxMaterial>>,
) {
    let dt = stage.dt;
    for p in &mut fx.live {
        p.age += dt;
        if p.age < 0.0 {
            continue;
        }
        p.vel.y += p.lift * dt;
        p.vel *= (-p.drag * dt).exp();
        p.pos += p.vel * dt;
        p.size = (p.size + p.growth * dt).max(0.01);
        if matches!(p.kind, Kind::Spark(_)) && p.pos.y < 0.02 && p.vel.y < 0.0 {
            p.vel.y *= -0.4;
        }
    }
    fx.live.retain(|p| p.age < p.life);

    let Ok(camera) = camera.single() else { return };
    let forward = *camera.forward();
    let fx = &mut *fx;
    fx.live.sort_unstable_by(|a, b| b.pos.dot(forward).total_cmp(&a.pos.dot(forward)));
    if let Some(mut mesh) = meshes.get_mut(&drawn.0.0) {
        fill(&mut mesh, fx, *camera.right(), *camera.up(), forward);
    }
    if let Some(mut m) = materials.get_mut(&drawn.1.0) {
        m.params = Vec4::new(stage.clock, 5.5, 0.0, 0.0);
    }
}

fn fill(mesh: &mut Mesh, fx: &Fx, right: Vec3, up: Vec3, forward: Vec3) {
    let Fx { live, lights, sky, .. } = fx;
    let n = live.len() * 4 + 4;
    let (mut pos, mut uv, mut uv1, mut col) =
        (Vec::with_capacity(n), Vec::with_capacity(n), Vec::with_capacity(n), Vec::with_capacity(n));
    let mut idx: Vec<u32> = Vec::with_capacity(n / 4 * 6);
    let mut quad = |c: Vec3, x: Vec3, y: Vec3, seed: f32, heat: f32, colour: [f32; 4]| {
        let b = pos.len() as u32;
        for (sx, sy) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            pos.push((c + x * sx + y * sy).to_array());
            uv.push([sx * 0.5 + 0.5, 0.5 - sy * 0.5]);
            uv1.push([seed, heat]);
            col.push(colour);
        }
        idx.extend([b, b + 1, b + 2, b, b + 2, b + 3]);
    };
    // A mesh may never be empty, so there is always one square of no size.
    quad(Vec3::ZERO, Vec3::ZERO, Vec3::ZERO, 0.0, 0.0, [0.0; 4]);
    for p in live.iter().filter(|p| p.age >= 0.0) {
        let k = p.age / p.life;
        if let Kind::Spark(colour) = p.kind {
            // Stretched along the way it moves on screen.
            let v = p.vel - forward * p.vel.dot(forward);
            let along = v.normalize_or(up);
            let side = along.cross(-forward).normalize_or(right);
            let c = colour * (1.0 - k);
            quad(p.pos, side * p.size, along * (p.size + v.length() * 0.012), 0.0, 2.0, [c.x, c.y, c.z, 1.0]);
            continue;
        }
        if let Kind::Flake(colour, tumbles) = p.kind {
            let (s, c) = (p.roll + p.age * 2.0).sin_cos();
            let (x, mut y) = ((right * c + up * s) * p.size, (up * c - right * s) * p.size);
            let mut shade = 1.0;
            if tumbles {
                let flip = (p.age * 4.0 + p.roll).cos();
                y *= 0.15 + 0.45 * flip.abs();
                shade = 0.75 + 0.25 * flip;
            }
            // Comes and goes gently.
            let a = (p.age * 3.0).min((p.life - p.age) * 3.0).clamp(0.0, 1.0);
            let colour = colour * shade;
            quad(p.pos, x, y, 0.0, 1.2, [colour.x, colour.y, colour.z, a]);
            continue;
        }
        let (s, c) = (p.roll + p.age * 0.35).sin_cos();
        let (x, y) = ((right * c + up * s) * p.size, (up * c - right * s) * p.size);
        let a = p.opacity * (1.0 - k).powf(0.7) * (p.age * 14.0).min(1.0);
        let colour = match p.kind {
            Kind::Holy => Vec3::Y,
            Kind::Fire => Vec3::X,
            _ => {
                // Lit by the sky and whatever burns nearby.
                lights.iter().fold(*sky, |lit, (at, strength)| {
                    lit + Vec3::new(1.0, 0.42, 0.13) * (0.055 * strength / (at.distance_squared(p.pos) + 0.6))
                })
            }
        };
        quad(p.pos, x, y, p.seed, p.heat * (1.0 - k * 0.55), [colour.x, colour.y, colour.z, a]);
    }
    let normals = vec![[0.0f32, 1.0, 0.0]; pos.len()];
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, pos);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uv);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_1, uv1);
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, col);
    mesh.insert_indices(Indices::U32(idx));
}
