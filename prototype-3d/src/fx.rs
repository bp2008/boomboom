//! Fire, smoke and sparks. Simulated on the CPU and drawn as one mesh of camera-facing quads.

use crate::world::Rng;
use bevy::{
    asset::RenderAssetUsages,
    camera::visibility::NoFrustumCulling,
    light::{NotShadowCaster, NotShadowReceiver},
    mesh::{Indices, MeshRaytracingFlags, PrimitiveTopology},
    prelude::*,
    render::render_resource::AsBindGroup,
    shader::ShaderRef,
};

#[derive(Asset, AsBindGroup, TypePath, Debug, Clone)]
pub struct FxMaterial {
    #[uniform(0)]
    pub params: Vec4,
}

impl Material for FxMaterial {
    fn fragment_shader() -> ShaderRef {
        "embedded://boomboom_prototype_3d/shaders/fx.wesl".into()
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

struct Particle {
    pos: Vec3,
    vel: Vec3,
    size: f32,
    growth: f32,
    age: f32,
    life: f32,
    seed: f32,
    roll: f32,
    heat: f32, // 0 smoke, 0..1 fire, 2 spark
    drag: f32,
    lift: f32,
    opacity: f32,
}

#[derive(Resource, Default)]
pub struct Fx {
    live: Vec<Particle>,
    pub lights: Vec<(Vec3, f32)>,
}

impl Fx {
    pub fn count(&self) -> usize {
        self.live.len()
    }

    fn spark(&mut self, at: Vec3, vel: Vec3, life: f32, size: f32) {
        self.live.push(Particle {
            pos: at, vel, size, growth: 0.0, age: 0.0, life, seed: 0.0, roll: 0.0, heat: 2.0, drag: 1.2, lift: -9.0, opacity: 1.0,
        });
    }

    pub fn explosion(&mut self, at: Vec3, size: f32, rng: &mut Rng) {
        for _ in 0..9 {
            let d = rng.dir();
            self.live.push(Particle {
                pos: at + d * size * 0.35,
                vel: d * rng.range(0.6, 2.2) + Vec3::Y * 0.8,
                size: size * rng.range(0.7, 1.15),
                growth: 0.9,
                age: 0.0,
                life: rng.range(0.32, 0.62),
                seed: rng.range(0.0, 60.0),
                roll: rng.range(0.0, 6.28),
                heat: rng.range(0.85, 1.0),
                drag: 3.2,
                lift: 1.6,
                opacity: 1.0,
            });
        }
        for _ in 0..6 {
            let d = rng.dir();
            self.live.push(Particle {
                pos: at + d * size * 0.4 + Vec3::Y * 0.1,
                vel: d * rng.range(0.2, 0.9) + Vec3::Y * rng.range(0.5, 1.2),
                size: size * rng.range(0.6, 0.95),
                growth: 0.55,
                age: -rng.range(0.10, 0.28), // appears as the fire dies
                life: rng.range(1.0, 2.0),
                seed: rng.range(0.0, 60.0),
                roll: rng.range(0.0, 6.28),
                heat: 0.0,
                drag: 1.6,
                lift: 0.5,
                opacity: 0.62,
            });
        }
        for _ in 0..12 {
            let d = rng.dir();
            let speed = rng.range(3.0, 9.0);
            let life = rng.range(0.35, 0.95);
            self.spark(at, (d + Vec3::Y * 0.6) * speed, life, 0.026);
        }
    }

    pub fn fuse(&mut self, at: Vec3, dt: f32, rng: &mut Rng) {
        if rng.f() < dt * 90.0 {
            let vel = (rng.dir() + Vec3::Y * 0.7) * rng.range(0.6, 2.2);
            let life = rng.range(0.1, 0.32);
            self.spark(at, vel, life, 0.014);
        }
        if rng.f() < dt * 14.0 {
            self.live.push(Particle {
                pos: at, vel: Vec3::Y * 0.5, size: 0.07, growth: 0.22, age: 0.0, life: 0.8, seed: rng.range(0.0, 60.0), roll: 0.0,
                heat: 0.0, drag: 0.6, lift: 0.2, opacity: 0.35,
            });
        }
    }

    pub fn flame(&mut self, at: Vec3, dt: f32, rng: &mut Rng) {
        if rng.f() < dt * 34.0 {
            let off = Vec3::new(rng.range(-0.13, 0.13), 0.0, rng.range(-0.13, 0.13));
            self.live.push(Particle {
                pos: at + off,
                vel: Vec3::new(-off.x * 0.9, rng.range(0.7, 1.15), -off.z * 0.9),
                size: rng.range(0.17, 0.25),
                growth: -0.10,
                age: 0.0,
                life: rng.range(0.45, 0.75),
                seed: rng.range(0.0, 60.0),
                roll: rng.range(-0.3, 0.3),
                heat: rng.range(0.75, 0.95),
                drag: 0.3,
                lift: 0.4,
                opacity: 0.9,
            });
        }
        if rng.f() < dt * 2.5 {
            let vel = Vec3::new(rng.range(-0.4, 0.4), rng.range(1.0, 2.0), rng.range(-0.4, 0.4));
            self.live.push(Particle {
                pos: at + Vec3::Y * 0.2, vel, size: 0.010, growth: 0.0, age: 0.0, life: rng.range(0.6, 1.6), seed: 0.0, roll: 0.0,
                heat: 2.0, drag: 0.4, lift: 0.3, opacity: 1.0,
            });
        }
    }
}

#[derive(Resource)]
pub struct FxMesh(Handle<Mesh>, Handle<FxMaterial>);

pub fn setup(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut mats: ResMut<Assets<FxMaterial>>) {
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
    mesh.raytracing = MeshRaytracingFlags::empty();
    fill(&mut mesh, &[], Vec3::X, Vec3::Y, Vec3::Z, &[]);
    let (mesh, mat) = (meshes.add(mesh), mats.add(FxMaterial { params: Vec4::ZERO }));
    commands.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(mat.clone()), Transform::default(), NoFrustumCulling, NotShadowCaster, NotShadowReceiver));
    commands.insert_resource(FxMesh(mesh, mat));
}

pub fn update(
    time: Res<Time>,
    mut fx: ResMut<Fx>,
    camera: Query<&Transform, With<Camera3d>>,
    handles: Res<FxMesh>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<FxMaterial>>,
) {
    let dt = time.delta_secs();
    for p in &mut fx.live {
        p.age += dt;
        if p.age < 0.0 {
            continue;
        }
        p.vel.y += p.lift * dt;
        p.vel *= (-p.drag * dt).exp();
        p.pos += p.vel * dt;
        p.size = (p.size + p.growth * dt).max(0.01);
        if p.heat >= 2.0 && p.pos.y < 0.02 && p.vel.y < 0.0 {
            p.vel.y *= -0.4;
        }
    }
    fx.live.retain(|p| p.age < p.life);

    let Ok(cam) = camera.single() else { return };
    let forward = *cam.forward();
    let fx = &mut *fx;
    fx.live.sort_unstable_by(|a, b| b.pos.dot(forward).total_cmp(&a.pos.dot(forward)));
    if let Some(mut mesh) = meshes.get_mut(&handles.0) {
        fill(&mut mesh, &fx.live, *cam.right(), *cam.up(), forward, &fx.lights);
    }
    if let Some(mut m) = mats.get_mut(&handles.1) {
        m.params = Vec4::new(time.elapsed_secs(), 7.0, 0.0, 0.0);
    }
}

fn fill(mesh: &mut Mesh, live: &[Particle], right: Vec3, up: Vec3, forward: Vec3, lights: &[(Vec3, f32)]) {
    let n = live.len() * 4 + 4;
    let (mut pos, mut uv, mut uv1, mut col) = (Vec::with_capacity(n), Vec::with_capacity(n), Vec::with_capacity(n), Vec::with_capacity(n));
    let mut idx: Vec<u32> = Vec::with_capacity(n / 4 * 6);
    let mut quad = |c: Vec3, x: Vec3, y: Vec3, seed: f32, heat: f32, color: [f32; 4]| {
        let b = pos.len() as u32;
        for (sx, sy) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            pos.push((c + x * sx + y * sy).to_array());
            uv.push([sx * 0.5 + 0.5, 0.5 - sy * 0.5]);
            uv1.push([seed, heat]);
            col.push(color);
        }
        idx.extend([b, b + 1, b + 2, b, b + 2, b + 3]);
    };
    // The mesh may never be empty, so there is always one quad of zero size.
    quad(Vec3::ZERO, Vec3::ZERO, Vec3::ZERO, 0.0, 0.0, [0.0; 4]);
    for p in live.iter().filter(|p| p.age >= 0.0) {
        let k = p.age / p.life;
        if p.heat >= 2.0 {
            // Sparks stretch along their motion on screen.
            let v = p.vel - forward * p.vel.dot(forward);
            let along = v.normalize_or(up);
            let side = along.cross(-forward).normalize_or(right);
            let bright = (1.0 - k) * 30.0;
            quad(p.pos, side * p.size, along * (p.size + v.length() * 0.012), 0.0, 2.0, [bright, bright * 0.45, bright * 0.10, 1.0]);
            continue;
        }
        let (s, c) = (p.roll + p.age * 0.35).sin_cos();
        let (x, y) = ((right * c + up * s) * p.size, (up * c - right * s) * p.size);
        let a = p.opacity * (1.0 - k).powf(0.7) * (p.age * 14.0).min(1.0);
        // Smoke is lit by moonlight plus whatever burns nearby.
        let mut lit = Vec3::new(0.050, 0.058, 0.078);
        if p.heat < 0.5 {
            for (at, strength) in lights {
                lit += Vec3::new(1.0, 0.42, 0.13) * (0.055 * strength / (at.distance_squared(p.pos) + 0.6));
            }
        }
        quad(p.pos, x, y, p.seed, p.heat * (1.0 - k * 0.55), [lit.x, lit.y, lit.z, a]);
    }
    let normals = vec![[0.0f32, 1.0, 0.0]; pos.len()];
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, pos);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uv);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_1, uv1);
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, col);
    mesh.insert_indices(Indices::U32(idx));
}
