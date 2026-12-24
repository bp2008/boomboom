//! Fire, smoke and sparks. Moved here and drawn as one mesh of squares that face the camera.

use super::Chance;
use super::late::Late;
use bevy::{
    asset::RenderAssetUsages,
    camera::visibility::NoFrustumCulling,
    light::{NotShadowCaster, NotShadowReceiver},
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
    render::{batching::NoAutomaticBatching, render_resource::AsBindGroup},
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
    /// Rain, and the ring it leaves on the ground.
    Drop,
    Splash,
    /// A splash of water, that falls in a curve.
    Water,
    Mist,
    /// Air under water. It wobbles on its way up.
    Bubble,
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
    /// Of smoke and dust.
    tint: Vec3,
    /// Weather may not take the place of fire and smoke.
    is_weather: bool,
}

impl Particle {
    /// Whether smoothing over time would swallow it.
    fn is_late(&self) -> bool {
        matches!(self.kind, Kind::Drop | Kind::Splash | Kind::Water | Kind::Bubble | Kind::Flake(_, false))
    }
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
    tint: Vec3::ONE,
    is_weather: false,
};

pub const EMBER: Vec3 = Vec3::new(30.0, 13.0, 3.0);
pub const FROST: Vec3 = Vec3::new(5.0, 14.0, 26.0);
pub const LASER: Vec3 = Vec3::new(3.0, 30.0, 6.0);
pub const PORTAL: Vec3 = Vec3::new(6.0, 16.0, 30.0);

/// More than this at once would slow things down without looking any fuller.
const MOST: usize = 2500;
/// The same for rain, snow and the like. A blizzard takes nearly all of them.
const MOST_WEATHER: usize = 11_000;

/// What shines for one frame: where, how large, and in which colour.
type Glint = (Vec3, f32, Vec3);

/// A tongue of fire that goes on without a gap.
pub struct Ribbon {
    pub from: Vec3,
    pub to: Vec3,
    /// How wide it starts, compared to what it gets to: 1 is no narrower at all.
    pub narrow: f32,
    /// Half its width at places along the way, from 0 to 1. There are at least two.
    pub wide: Vec<(f32, f32)>,
    /// From 0 to 1.
    pub power: f32,
    pub seed: f32,
    pub is_spray: bool,
    pub is_holy: bool,
}

/// A stroke of lightning, as places it goes through, and how bright it is.
pub struct Bolt {
    pub path: Vec<Vec3>,
    pub light: f32,
}

#[derive(Resource, Default)]
pub struct Fx {
    live: Vec<Particle>,
    /// How many of them are weather.
    weather: usize,
    /// Where light comes from this frame, and its colour times its strength, for all that flies.
    pub lights: Vec<(Vec3, Vec3)>,
    /// How much light all but smoke gets from the sky.
    pub daylight: f32,
    pub glints: Vec<Glint>,
    /// The same, but large and soft.
    pub halos: Vec<Glint>,
    pub ribbons: Vec<Ribbon>,
    /// Where splashes of water have come down, and how large they were.
    pub landed: Vec<(Vec3, f32)>,
    pub bolts: Vec<Bolt>,
    /// The light that reaches smoke from the sky.
    pub sky: Vec3,
    pub chance: Chance,
}

impl Fx {
    pub fn clear(&mut self) {
        self.live.clear();
        self.bolts.clear();
        self.ribbons.clear();
        self.landed.clear();
        self.weather = 0;
    }

    fn add(&mut self, particle: Particle) {
        let (count, most) = if particle.is_weather { (self.weather, MOST_WEATHER) } else { (self.live.len() - self.weather, MOST) };
        if count < most {
            self.live.push(particle);
            self.weather += particle.is_weather as usize;
        }
    }
    /// How much of the usual amount to make. Less when there is a lot already.
    fn plenty(&self) -> f32 {
        1.0 - 0.75 * ((self.live.len() - self.weather) as f32 / MOST as f32)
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

    /// A bit of a flame that runs along there, no further than `room`.
    pub fn lick(&mut self, at: Vec3, along: Vec3, flow: f32, room: f32, wide: f32, holy: bool) {
        const DRAG: f32 = 3.5;
        let c = &mut self.chance;
        let (off, life) = (c.direction(), c.range(0.17, 0.34));
        let speed = (flow * c.range(0.6, 1.1)).min(room.max(0.0) * DRAG / (1.0 - (-DRAG * life).exp()));
        let particle = Particle {
            kind: if holy { Kind::Holy } else { Kind::Fire },
            pos: at + off * wide * 0.45,
            vel: along * speed + off * 0.5 + Vec3::Y * 0.5,
            size: wide * c.range(0.75, 1.1) + 0.02,
            growth: 0.45,
            life,
            seed: c.range(0.0, 60.0),
            roll: c.range(0.0, 6.28),
            heat: c.range(0.82, 1.0),
            drag: DRAG,
            lift: 1.6,
            opacity: 0.95,
            ..PUFF
        };
        self.add(particle);
    }

    /// Water that flies off, and leaves a wet spot where it lands.
    pub fn water(&mut self, pos: Vec3, vel: Vec3, size: f32) {
        self.add(Particle { kind: Kind::Water, pos, vel, size, growth: 0.0, life: 4.0, drag: 0.25, lift: -9.8, ..PUFF });
    }

    /// Fire that breaks out in the middle of a bomb and burns for `seconds`.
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
        self.aftermath(at, Vec3::ZERO, size, seconds, holy);
    }

    /// Smoke and sparks of a tile that burns for `seconds`, spread out that far to both sides.
    pub fn aftermath(&mut self, at: Vec3, spread: Vec3, size: f32, seconds: f32, holy: bool) {
        let plenty = self.plenty();
        let many = |n: f32| (n * plenty).ceil() as usize;
        // By day smoke is bright, and would hide more.
        let opacity = if self.sky.y > 0.2 { 0.27 } else { 0.42 };
        for _ in 0..many(if holy { 0.0 } else { 4.0 }) {
            let c = &mut self.chance;
            let d = c.direction();
            let particle = Particle {
                pos: at + spread * c.range(-1.0, 1.0) + d * size * 0.4 + Vec3::Y * 0.1,
                vel: d * c.range(0.2, 0.9) + Vec3::Y * c.range(0.5, 1.2),
                size: size * c.range(0.55, 0.85),
                growth: 0.5,
                // Appears as the fire dies.
                age: -(seconds + c.range(0.0, 0.15)),
                life: c.range(0.45, 1.0),
                seed: c.range(0.0, 60.0),
                roll: c.range(0.0, 6.28),
                opacity,
                ..PUFF
            };
            self.add(particle);
        }
        let colour = if holy { FROST } else { EMBER };
        for _ in 0..many(4.0) {
            let at = at + spread * self.chance.range(-1.0, 1.0);
            self.burst(at, 2, 9.0, colour);
        }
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
        self.add(Particle { kind, pos, vel, size, growth: 0.0, life, roll, drag: 0.0, lift: 0.0, opacity: 1.0, is_weather: true, ..PUFF });
    }

    /// Air that rises.
    pub fn bubble(&mut self, pos: Vec3, vel: Vec3, size: f32, life: f32) {
        let roll = self.chance.range(0.0, 6.28);
        self.add(Particle { kind: Kind::Bubble, pos, vel, size, growth: size * 0.18, life, roll, drag: 0.0, lift: 0.0, opacity: 1.0, is_weather: true, ..PUFF });
    }

    /// Falls straight on until it hits the ground.
    pub fn drop(&mut self, pos: Vec3, vel: Vec3) {
        self.add(Particle { kind: Kind::Drop, pos, vel, size: 0.013, growth: 0.0, life: pos.y / -vel.y, drag: 0.0, lift: 0.0, is_weather: true, ..PUFF });
    }

    /// A bank of fog that is already this old.
    pub fn mist(&mut self, pos: Vec3, vel: Vec3, size: f32, life: f32, age: f32, opacity: f32) {
        let (seed, roll) = (self.chance.range(0.0, 60.0), self.chance.range(0.0, 6.28));
        self.add(Particle { kind: Kind::Mist, pos: pos + vel * age, vel, size, growth: 0.03, age, life, seed, roll, drag: 0.0, lift: 0.0, opacity, is_weather: true, ..PUFF });
    }

    /// Smoke or dust.
    pub fn puff(&mut self, at: Vec3, vel: Vec3, size: f32, life: f32, opacity: f32) {
        self.dust(at, vel, size, life, opacity, Vec3::ONE);
    }

    /// The same in a colour of its own.
    pub fn dust(&mut self, at: Vec3, vel: Vec3, size: f32, life: f32, opacity: f32, tint: Vec3) {
        let (seed, roll) = (self.chance.range(0.0, 60.0), self.chance.range(0.0, 6.28));
        self.add(Particle { pos: at, vel, size, life, opacity, seed, roll, tint, ..PUFF });
    }
}

/// Flakes faster than this are streaks.
const RACES: f32 = 2.8;

#[derive(Component)]
pub struct FxMesh;

pub fn set_up(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut materials: ResMut<Assets<FxMaterial>>) {
    let material = materials.add(FxMaterial { params: Vec4::ZERO });
    for is_late in [false, true] {
        let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
        fill(&mut mesh, &Fx::default(), is_late, Vec3::X, Vec3::Y, Vec3::Z);
        let mut drawn = commands.spawn((
            FxMesh,
            Mesh3d(meshes.add(mesh)),
            MeshMaterial3d(material.clone()),
            NoFrustumCulling,
            NotShadowCaster,
            NotShadowReceiver,
            super::Belongs,
        ));
        if is_late {
            drawn.insert((Late, NoAutomaticBatching));
        }
    }
}

pub fn update(
    stage: Res<super::Stage>,
    mut fx: ResMut<Fx>,
    camera: Query<&Transform, With<Camera3d>>,
    drawn: Query<(&Mesh3d, &MeshMaterial3d<FxMaterial>, Has<Late>), With<FxMesh>>,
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
        if p.kind == Kind::Water && p.pos.y < 0.03 && p.vel.y < 0.0 {
            p.age = p.life;
        }
    }
    let (mut splashes, mut landed) = (vec![], vec![]);
    fx.live.retain(|p| {
        if p.age >= p.life && matches!(p.kind, Kind::Drop | Kind::Water) {
            splashes.push(p.pos.with_y(0.035));
        }
        if p.age >= p.life && p.kind == Kind::Water {
            landed.push((p.pos, p.size));
        }
        p.age < p.life
    });
    fx.landed.extend(landed);
    fx.weather = fx.live.iter().filter(|p| p.is_weather).count();
    for pos in splashes {
        let life = fx.chance.range(0.16, 0.30);
        fx.add(Particle { kind: Kind::Splash, pos, size: 0.012, growth: 0.26, life, drag: 0.0, lift: 0.0, is_weather: true, ..PUFF });
    }

    let Ok(camera) = camera.single() else { return };
    let forward = *camera.forward();
    let fx = &mut *fx;
    fx.live.sort_unstable_by(|a, b| b.pos.dot(forward).total_cmp(&a.pos.dot(forward)));
    for (mesh, material, is_late) in &drawn {
        if let Some(mut mesh) = meshes.get_mut(&mesh.0) {
            fill(&mut mesh, fx, is_late, *camera.right(), *camera.up(), forward);
        }
        if let Some(mut m) = materials.get_mut(&material.0) {
            m.params = Vec4::new(stage.clock, 5.5, 0.0, 0.0);
        }
    }
    fx.glints.clear();
    fx.halos.clear();
    fx.ribbons.clear();
}

/// With everything that is drawn late, or all the rest.
fn fill(mesh: &mut Mesh, fx: &Fx, is_late: bool, right: Vec3, up: Vec3, forward: Vec3) {
    let Fx { live, lights, sky, daylight, glints, halos, ribbons, bolts, .. } = fx;
    // Lights fall off with the distance. This is how bright something ordinary gets.
    let lit = |from: Vec3, pos: Vec3, share: f32| lights.iter().fold(from, |lit, (at, light)| lit + *light * (share / (at.distance_squared(pos) + 0.6)));
    // What falls is seen from above, and nearly everything that shines is below it. Then only its far side is lit,
    // and all that gets here is what comes through. The more a light is on the side of the viewer, the more of
    // the lit half shows, as with the moon.
    let caught = |from: Vec3, pos: Vec3, share: f32| {
        lights.iter().fold(from, |lit, (at, light)| {
            let way = *at - pos;
            let far = way.length_squared();
            let seen = 0.5 - 0.5 * way.dot(forward) / (far + 1e-4).sqrt();
            lit + *light * (share * (0.30 + 0.70 * seen * seen) / (far + 0.6))
        })
    };
    let n = live.len() * 4 + 4;
    let (mut pos, mut uv, mut uv1, mut col) =
        (Vec::with_capacity(n), Vec::with_capacity(n), Vec::with_capacity(n), Vec::with_capacity(n));
    let mut idx: Vec<u32> = Vec::with_capacity(n / 4 * 6);
    // Corners by their place, where they are on the picture, and what it shows.
    let mut add = |corners: [(Vec3, [f32; 2], f32); 4], seed: f32, colour: [f32; 4]| {
        let b = pos.len() as u32;
        for (at, on, heat) in corners {
            pos.push(at.to_array());
            uv.push(on);
            uv1.push([seed, heat]);
            col.push(colour);
        }
        idx.extend([b, b + 1, b + 2, b, b + 2, b + 3]);
    };
    // A mesh may never be empty, so there is always one square of no size.
    add([(Vec3::ZERO, [0.0; 2], 0.0); 4], 0.0, [0.0; 4]);
    // Below the flames that dance around them.
    for ribbon in ribbons.iter().filter(|_| !is_late) {
        let way = ribbon.to - ribbon.from;
        // On screen it always shows its full width.
        let side = way.cross(forward).normalize_or(right);
        // What is left of the numbers says what it is like.
        let kind = [way.length(), if ribbon.is_holy { 1.0 } else { 0.0 }, ribbon.narrow, ribbon.power];
        for pair in ribbon.wide.windows(2) {
            let corners = [(-1.0, pair[1]), (1.0, pair[1]), (1.0, pair[0]), (-1.0, pair[0])].map(|(x, (at, wide))| {
                // Smaller flames burn closer to the ground.
                let low = Vec3::Y * if ribbon.is_spray { 0.0 } else { (wide - 0.42) * 0.55 };
                let place = ribbon.from + way * at + low + side * wide * 1.4 * x;
                (place, [x * 0.5 + 0.5, at], if ribbon.is_spray { 4.0 } else { 3.0 } + wide)
            });
            add(corners, ribbon.seed, kind);
        }
    }
    let mut quad = |c: Vec3, x: Vec3, y: Vec3, seed: f32, heat: f32, colour: [f32; 4]| {
        let corners = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)];
        add(corners.map(|(sx, sy)| (c + x * sx + y * sy, [sx * 0.5 + 0.5, 0.5 - sy * 0.5], heat)), seed, colour);
    };
    for p in live.iter().filter(|p| p.age >= 0.0 && p.is_late() == is_late) {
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
            let (mut x, mut y) = ((right * c + up * s) * p.size, (up * c - right * s) * p.size);
            if !tumbles && p.vel.length_squared() > RACES * RACES {
                // Too fast for the eye.
                let v = p.vel - forward * p.vel.dot(forward);
                let along = v.normalize_or(up);
                (x, y) = (along.cross(-forward).normalize_or(right) * p.size * 0.8, along * (p.size + v.length() * 0.014));
            }
            let mut shade = 1.0;
            if tumbles {
                let flip = (p.age * 4.0 + p.roll).cos();
                y *= 0.15 + 0.45 * flip.abs();
                shade = 0.75 + 0.25 * flip;
            }
            // Comes and goes gently.
            let a = (p.age * 3.0).min((p.life - p.age) * 3.0).clamp(0.0, 1.0);
            let colour = colour * shade * caught(Vec3::splat(*daylight), p.pos, 0.36);
            quad(p.pos, x, y, 0.0, 1.2, [colour.x, colour.y, colour.z, if tumbles { a } else { a * 0.85 }]);
            continue;
        }
        if p.kind == Kind::Bubble {
            let wobble = (p.age * 5.0 + p.roll).sin();
            let at = p.pos + Vec3::new(wobble, 0.0, (p.age * 4.1 + p.roll).cos()) * (0.03 + p.size * 0.35);
            let (x, y) = (right * p.size * (1.0 + 0.10 * wobble), up * p.size * (1.0 - 0.10 * wobble));
            // It bursts in the end, and starts as nothing.
            let grown = (p.age * 6.0).min(1.0);
            let c = Vec3::new(0.70, 0.95, 1.0) * lit(Vec3::splat(*daylight * 0.75), p.pos, 0.14);
            quad(at, x * grown, y * grown, 0.0, 1.45, [c.x, c.y, c.z, 0.85]);
            continue;
        }
        if p.kind == Kind::Drop {
            // Only a thin streak, that shows best where there is light.
            let v = p.vel - forward * p.vel.dot(forward);
            let along = v.normalize_or(up);
            let c = Vec3::new(0.80, 0.90, 1.0) * lit(Vec3::splat(*daylight * 0.45), p.pos, 0.12);
            quad(p.pos, along.cross(-forward).normalize_or(right) * p.size, along * v.length() * 0.030, 0.0, 2.0, [c.x, c.y, c.z, 1.0]);
            continue;
        }
        if p.kind == Kind::Water {
            // Longer the faster it is, and as bright as what shines on it.
            let v = p.vel - forward * p.vel.dot(forward);
            let along = v.normalize_or(up);
            let c = Vec3::new(0.50, 0.80, 1.0) * lit(Vec3::splat(*daylight * 0.55), p.pos, 0.16);
            quad(p.pos, along.cross(-forward).normalize_or(right) * p.size, along * (p.size + v.length() * 0.013), 0.0, 1.2, [c.x, c.y, c.z, 0.7]);
            continue;
        }
        if p.kind == Kind::Splash {
            // No brighter than the wet ground around it, or a shower would be a field of white rings.
            let c = Vec3::new(0.80, 0.90, 1.0) * lit(Vec3::splat(*daylight * 0.24), p.pos, 0.045);
            quad(p.pos, Vec3::X * p.size, Vec3::NEG_Z * p.size, 0.0, 1.35, [c.x, c.y, c.z, 0.45 * (1.0 - k)]);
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
                // There is a lot of fog, but little of it is lit.
                lit(*sky, p.pos, if p.kind == Kind::Mist { 0.085 } else { 0.055 }) * p.tint
            }
        };
        if p.kind == Kind::Mist {
            // Comes and goes slowly.
            let a = p.opacity * (k * 5.0).min((1.0 - k) * 4.0).clamp(0.0, 1.0);
            quad(p.pos, x, y, p.seed, -1.0, [colour.x, colour.y, colour.z, a]);
            continue;
        }
        quad(p.pos, x, y, p.seed, p.heat * (1.0 - k * 0.55), [colour.x, colour.y, colour.z, a]);
    }
    for (at, size, colour) in glints.iter().filter(|_| is_late) {
        quad(*at, right * *size, up * *size, 0.0, 2.0, [colour.x, colour.y, colour.z, 1.0]);
    }
    for (at, size, colour) in halos.iter().filter(|_| is_late) {
        quad(*at, right * *size, up * *size, 0.0, 1.7, [colour.x, colour.y, colour.z, 1.0]);
    }
    for bolt in bolts.iter().filter(|_| is_late) {
        for pair in bolt.path.windows(2) {
            let (half, middle) = ((pair[1] - pair[0]) * 0.5, (pair[0] + pair[1]) * 0.5);
            let side = half.cross(-forward).normalize_or(right);
            // A thin core, and the air around it.
            for (width, c) in [(0.05, Vec3::new(30.0, 34.0, 44.0)), (0.34, Vec3::new(1.2, 1.6, 3.6))] {
                let c = c * bolt.light;
                quad(middle, side * width, half * 1.35, 0.0, 2.5, [c.x, c.y, c.z, 1.0]);
            }
        }
    }
    let normals = vec![[0.0f32, 1.0, 0.0]; pos.len()];
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, pos);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uv);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_1, uv1);
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, col);
    mesh.insert_indices(Indices::U32(idx));
}
