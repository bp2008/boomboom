//! A tiny self-playing match on a full-size 21x11 board, in the spirit of the Temple level.
//! The rules here are a stand-in: just enough movement, bombs and explosions to stress the renderer.

use crate::{
    Mode,
    fx::Fx,
    procedural::{self as make, traceable},
};
use bevy::{pbr::ExtendedMaterial, prelude::*, solari::prelude::*};
use std::f32::consts::{PI, TAU};

pub const W: i32 = 21;
pub const H: i32 = 11;
const FUSE: f32 = 2.6;
const BLAST: i32 = 3;
/// Direction of the moon. Behind the board, so that wet floor glints towards the camera.
pub const MOON: Vec3 = Vec3::new(-7.0, 10.0, -5.5);
const STEP_TIME: f32 = 0.27;
const BLOCK_Y: f32 = 0.42;

pub type WetFloor = ExtendedMaterial<StandardMaterial, Wet>;

/// Puddles and ripples on top of a normal material. See shaders/floor.wesl.
#[derive(Asset, bevy::render::render_resource::AsBindGroup, Reflect, Debug, Clone, Default)]
pub struct Wet {
    #[uniform(100)]
    pub params: Vec4,
}

impl bevy::pbr::MaterialExtension for Wet {
    fn fragment_shader() -> bevy::shader::ShaderRef {
        "embedded://boomboom_prototype_3d/shaders/floor.wesl".into()
    }
    fn deferred_fragment_shader() -> bevy::shader::ShaderRef {
        "embedded://boomboom_prototype_3d/shaders/floor.wesl".into()
    }
}

/// Small deterministic generator so every run and every benchmark plays the same way.
#[derive(Resource)]
pub struct Rng(u32);
impl Rng {
    pub fn f(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 & 0xFF_FFFF) as f32 / 0x100_0000 as f32
    }
    pub fn range(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.f()
    }
    pub fn dir(&mut self) -> Vec3 {
        let (z, a) = (self.range(-1.0, 1.0), self.range(0.0, TAU));
        let r = (1.0 - z * z).sqrt();
        Vec3::new(r * a.cos(), z, r * a.sin())
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Tile {
    Empty,
    Pool,
    Block,
}

#[derive(Resource)]
pub struct Board {
    tiles: Vec<Tile>,
    regrow: Vec<f32>,
    pub last_blast: f32,
}

impl Board {
    fn idx(c: IVec2) -> Option<usize> {
        (c.x >= 0 && c.y >= 0 && c.x < W && c.y < H).then(|| (c.y * W + c.x) as usize)
    }
    fn at(&self, c: IVec2) -> Tile {
        Self::idx(c).map_or(Tile::Pool, |i| self.tiles[i])
    }
}

pub fn to_world(c: IVec2) -> Vec3 {
    Vec3::new((c.x - W / 2) as f32, 0.0, (H / 2 - c.y) as f32)
}

const DIRS: [IVec2; 4] = [IVec2::X, IVec2::NEG_X, IVec2::Y, IVec2::NEG_Y];

/// Tiles reached by a blast: runs along each axis until a pool, and stops at the first block.
fn blast_tiles(board: &Board, from: IVec2) -> Vec<IVec2> {
    let mut out = vec![from];
    for d in DIRS {
        for k in 1..=BLAST {
            let c = from + d * k;
            match board.at(c) {
                Tile::Pool => break,
                Tile::Block => {
                    out.push(c);
                    break;
                }
                Tile::Empty => out.push(c),
            }
        }
    }
    out
}

/// Something that gives off light by burning. In ray-traced modes the light really comes from the
/// glowing shape (`RaytracingMesh3d` without `Mesh3d`: lights and reflects, but the camera only sees
/// the particles). In raster mode a point light of the same power stands in.
#[derive(Component)]
pub struct Burning {
    radius: f32,
    /// 1 at normal brightness. Fades to 0 as the fire dies.
    pub strength: f32,
    luminance: f32,
    shadows: bool,
}

impl Burning {
    fn lumens(&self) -> f32 {
        4.0 * PI * PI * (self.radius * self.strength.sqrt()).powi(2) * self.luminance
    }
}

#[derive(Component)]
pub struct Brazier;
#[derive(Component)]
pub struct Block(IVec2);
#[derive(Component)]
pub struct Bomb {
    cell: IVec2,
    fuse: f32,
}
#[derive(Component)]
pub struct Fireball {
    age: f32,
    delay: f32,
    lit: bool,
    size: f32,
}
#[derive(Component)]
pub struct Debris {
    vel: Vec3,
    spin: Vec3,
    age: f32,
    size: f32,
}

#[derive(Component)]
pub struct Player {
    cell: IVec2,
    from: IVec2,
    t: f32,
    walk: f32,
    facing: f32,
    cooldown: f32,
    hurt: f32,
    human: f32, // seconds of manual control left before the autopilot takes over
    index: usize,
}

#[derive(Component, Clone, Copy)]
pub enum Part {
    Body,
    Foot(f32),
    Hand(f32),
}

#[derive(Resource)]
pub struct Kit {
    block: Handle<Mesh>,
    chunk: Handle<Mesh>,
    block_mats: [Handle<StandardMaterial>; 3],
    ball: Handle<Mesh>,
    fuse_ball: Handle<Mesh>,
    fire_mat: Handle<StandardMaterial>,
    bomb: Handle<Mesh>,
    bomb_cap: Handle<Mesh>,
    bomb_mat: Handle<StandardMaterial>,
    gold: Handle<StandardMaterial>,
    wet: [Handle<WetFloor>; 3],
}

/// Seen by the camera, by rays, and by raster shadow maps.
fn solid(mesh: &Handle<Mesh>, mat: &Handle<StandardMaterial>, t: Transform) -> impl Bundle + use<> {
    (Mesh3d(mesh.clone()), RaytracingMesh3d(mesh.clone()), MeshMaterial3d(mat.clone()), t)
}

const FIRE_LUMINANCE: f32 = 8_000.0;
const POOL_GLOW: f32 = 60.0;

pub fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    mut wet: ResMut<Assets<WetFloor>>,
    mut images: ResMut<Assets<Image>>,
) {
    let mut rng = Rng(0x1234_5678);
    let started = std::time::Instant::now();
    let floor_tex = make::floor_texture(&mut images);
    let block_tex = make::block_texture(&mut images);
    let mosaic_tex = make::mosaic_texture(&mut images);
    let gold_tex = make::gold_texture(&mut images);
    info!("generated all textures in {:.0} ms", started.elapsed().as_secs_f32() * 1000.0);

    let gold = mats.add(gold_tex.material());
    let mosaic = mats.add(mosaic_tex.material());
    let marble = mats.add(floor_tex.material());
    let block_mats = [(1.0, 1.0, 1.0), (1.25, 0.95, 0.9), (0.8, 0.95, 1.2)]
        .map(|(r, g, b)| mats.add(StandardMaterial { base_color: Color::linear_rgb(r, g, b), ..block_tex.material() }));
    let fire_mat = mats.add(StandardMaterial {
        base_color: Color::BLACK,
        emissive: LinearRgba::rgb(1.0, 0.40, 0.10) * FIRE_LUMINANCE,
        ..default()
    });

    // --- Ground: the wet marble terrace, and dark water all around it. -------------------------
    let mut floor_base = floor_tex.material();
    floor_base.reflectance = 0.5;
    let floor_mat = wet.add(WetFloor { base: floor_base, extension: Wet { params: Vec4::new(0.0, 0.485, 1.0, 0.0) } });
    let terrace = Vec2::new(W as f32 * 0.5 + 1.6, H as f32 * 0.5 + 1.6);
    let floor = meshes.add(make::ground(terrace, 4.0));
    commands.spawn((
        Mesh3d(floor.clone()),
        MeshMaterial3d(floor_mat.clone()),
        RaytracingMesh3d(floor),
        RaytracingMaterial3d(marble.clone()),
        Transform::default(),
    ));
    let kerb = meshes.add(make::rounded_box(Vec3::new(1.0, 0.5, 0.35), 0.05));
    for x in 0..=(terrace.x * 2.0) as i32 {
        for s in [-1.0, 1.0] {
            let pos = Vec3::new(x as f32 - terrace.x + 0.4, -0.14, s * terrace.y);
            commands.spawn(solid(&kerb, &marble, Transform::from_translation(pos)));
        }
    }
    for z in 0..=(terrace.y * 2.0) as i32 {
        for s in [-1.0, 1.0] {
            let pos = Vec3::new(s * terrace.x, -0.14, z as f32 - terrace.y + 0.4);
            commands.spawn(solid(&kerb, &marble, Transform::from_translation(pos).with_rotation(Quat::from_rotation_y(PI / 2.0))));
        }
    }

    let water_look = StandardMaterial {
        base_color: Color::linear_rgb(0.006, 0.030, 0.036),
        perceptual_roughness: 0.03,
        reflectance: 0.95,
        ..default()
    };
    let water_proxy = mats.add(StandardMaterial { perceptual_roughness: 0.2, ..water_look.clone() });
    let water_look_pool = water_look.clone();
    let water_mat = wet.add(WetFloor { base: water_look, extension: Wet { params: Vec4::new(0.0, 2.0, 1.6, 0.0) } });
    let pool_mat = wet.add(WetFloor {
        base: water_look_pool,
        extension: Wet { params: Vec4::new(0.0, 2.0, 1.2, POOL_GLOW) },
    });
    let pool_proxy = mats.add(StandardMaterial {
        base_color: Color::linear_rgb(0.006, 0.05, 0.06),
        emissive: LinearRgba::rgb(0.02, 0.55, 0.62) * POOL_GLOW * 0.5,
        perceptual_roughness: 0.2,
        ..default()
    });
    let sea = meshes.add(make::ground(Vec2::new(60.0, 60.0), 4.0));
    spawn_water_at(&mut commands, &sea, &water_mat, &water_proxy, Vec3::Y * -0.32);

    // --- Board ---------------------------------------------------------------------------------
    let rim = meshes.add(make::pool_rim(0.47, 0.33, 0.42));
    let pool_water = meshes.add(make::ground(Vec2::splat(0.34), 1.0));
    let block = meshes.add(make::rounded_box(Vec3::new(0.96, 0.84, 0.96), 0.055));
    let mut board = Board { tiles: vec![Tile::Empty; (W * H) as usize], regrow: vec![0.0; (W * H) as usize], last_blast: -10.0 };
    let starts = [IVec2::new(0, H - 1), IVec2::new(W - 1, 0), IVec2::new(0, 0), IVec2::new(W - 1, H - 1)];
    for y in 0..H {
        for x in 0..W {
            let c = IVec2::new(x, y);
            let pos = to_world(c);
            let i = Board::idx(c).unwrap();
            if x % 2 == 1 && y % 2 == 1 {
                board.tiles[i] = Tile::Pool;
                commands.spawn(solid(&rim, &mosaic, Transform::from_translation(pos)));
                spawn_water_at(&mut commands, &pool_water, &pool_mat, &pool_proxy, pos + Vec3::Y * 0.31);
            } else if starts.iter().all(|s| (*s - c).abs().element_sum() > 2) && rng.f() < 0.62 {
                board.tiles[i] = Tile::Block;
                spawn_block(&mut commands, &block, &block_mats, c, BLOCK_Y, &mut rng);
            }
        }
    }

    // --- Surroundings: columns and braziers ----------------------------------------------------
    let shaft = meshes.add(make::lathe(&[(0.40, 0.0), (0.38, 1.6), (0.33, 3.3)], 96, Some((16, 0.045))));
    let base = meshes.add(make::lathe(
        &[(0.0, 0.0), (0.56, 0.0), (0.58, 0.06), (0.56, 0.14), (0.47, 0.18), (0.49, 0.26), (0.42, 0.30), (0.0, 0.30)],
        48,
        None,
    ));
    let capital = meshes.add(make::lathe(
        &[(0.0, 0.0), (0.36, 0.0), (0.40, 0.08), (0.36, 0.14), (0.52, 0.34), (0.60, 0.40), (0.60, 0.52), (0.0, 0.52)],
        48,
        None,
    ));
    let bowl = meshes.add(make::lathe(
        &[(0.0, 0.0), (0.17, 0.0), (0.09, 0.08), (0.08, 0.55), (0.20, 0.66), (0.33, 0.82), (0.36, 0.92), (0.31, 0.92), (0.24, 0.80), (0.0, 0.74)],
        48,
        None,
    ));
    let ball = meshes.add(traceable(Sphere::new(1.0).mesh().ico(3).unwrap()));
    for k in -4..=4 {
        let x = k as f32 * 2.95;
        let at = Vec3::new(x, 0.0, -terrace.y + 0.55);
        if k % 2 == 0 {
            commands.spawn(solid(&base, &marble, Transform::from_translation(at)));
            commands.spawn(solid(&shaft, &marble, Transform::from_translation(at + Vec3::Y * 0.3)));
            commands.spawn(solid(&capital, &gold, Transform::from_translation(at + Vec3::Y * 3.55)));
        }
    }
    let mut torches: Vec<Vec3> = [-3, -1, 1, 3].map(|k| Vec3::new(k as f32 * 2.95, 0.0, -terrace.y + 0.55)).into();
    for z in [-2.6, 3.0] {
        for s in [-1.0, 1.0] {
            torches.push(Vec3::new(s * (terrace.x - 0.6), 0.0, z));
        }
    }
    for (i, at) in torches.into_iter().enumerate() {
        commands.spawn(solid(&bowl, &gold, Transform::from_translation(at)));
        commands.spawn((
            Brazier,
            Burning { radius: 0.17, strength: 1.0, luminance: FIRE_LUMINANCE * 4.5, shadows: i < 4 },
            RaytracingMesh3d(ball.clone()),
            RaytracingMaterial3d(mats.add(StandardMaterial {
                base_color: Color::BLACK,
                emissive: LinearRgba::rgb(1.0, 0.42, 0.11) * FIRE_LUMINANCE * 4.5,
                ..default()
            })),
            Transform::from_translation(at + Vec3::Y * 1.12),
            Visibility::default(),
        ));
    }

    // --- Moon ----------------------------------------------------------------------------------
    commands.spawn((
        DirectionalLight { color: Color::srgb(0.62, 0.74, 1.0), illuminance: 170.0, shadow_maps_enabled: false, ..default() },
        Transform::from_translation(MOON).looking_at(Vec3::ZERO, Vec3::Y),
        Moon,
    ));

    // --- Kit for things made during play ---------------------------------------------------------
    let bomb = meshes.add(traceable(Sphere::new(0.34).mesh().uv(48, 32)));
    let bomb_cap = meshes.add(make::lathe(&[(0.0, 0.0), (0.10, 0.0), (0.11, 0.03), (0.10, 0.10), (0.06, 0.12), (0.0, 0.12)], 32, None));
    let kit = Kit {
        chunk: meshes.add(make::rounded_box(Vec3::ONE, 0.12)),
        bomb_mat: mats.add(StandardMaterial {
            base_color: Color::linear_rgb(0.012, 0.013, 0.018),
            perceptual_roughness: 0.13,
            reflectance: 0.8,
            ..default()
        }),
        fuse_ball: ball.clone(),
        block,
        block_mats,
        ball,
        fire_mat,
        bomb,
        bomb_cap,
        gold: gold.clone(),
        wet: [floor_mat, water_mat, pool_mat],
    };

    // --- Players -------------------------------------------------------------------------------
    let robes = [
        Color::srgb(0.10, 0.22, 0.85),
        Color::srgb(0.80, 0.10, 0.07),
        Color::srgb(0.06, 0.55, 0.12),
        Color::srgb(0.55, 0.12, 0.62),
    ];
    for (index, (cell, robe)) in starts.into_iter().zip(robes).enumerate() {
        spawn_player(&mut commands, &mut meshes, &mut mats, &kit.gold, index, cell, robe);
    }

    commands.insert_resource(kit);
    commands.insert_resource(board);
    commands.insert_resource(rng);
}

#[derive(Component)]
pub struct Moon;

fn spawn_water_at(commands: &mut Commands, mesh: &Handle<Mesh>, mat: &Handle<WetFloor>, proxy: &Handle<StandardMaterial>, pos: Vec3) {
    commands.spawn((
        Mesh3d(mesh.clone()),
        MeshMaterial3d(mat.clone()),
        RaytracingMesh3d(mesh.clone()),
        RaytracingMaterial3d(proxy.clone()),
        Transform::from_translation(pos),
    ));
}

fn spawn_block(commands: &mut Commands, mesh: &Handle<Mesh>, mats: &[Handle<StandardMaterial>; 3], c: IVec2, y: f32, rng: &mut Rng) {
    let mat = &mats[(rng.f() * 3.0) as usize];
    let turn = Quat::from_rotation_y((rng.f() * 4.0).floor() * PI / 2.0);
    commands.spawn((solid(mesh, mat, Transform::from_translation(to_world(c) + Vec3::Y * y).with_rotation(turn)), Block(c)));
}

/// The old man from the original game, built from separate solid parts. Bevy's ray tracer cannot
/// trace skinned (bone-deformed) meshes yet, but it handles rigid parts that move separately.
fn spawn_player(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    mats: &mut Assets<StandardMaterial>,
    gold: &Handle<StandardMaterial>,
    index: usize,
    cell: IVec2,
    robe: Color,
) {
    let mut flat = |color: Color, rough: f32| {
        mats.add(StandardMaterial { base_color: color, perceptual_roughness: rough, ..default() })
    };
    let skin = flat(Color::srgb(0.88, 0.62, 0.48), 0.42);
    let hair = flat(Color::srgb(0.86, 0.86, 0.84), 0.85);
    let cloth = flat(robe, 0.7);
    let dark = flat(Color::srgb(0.02, 0.02, 0.025), 0.12);
    let shoe = flat(Color::srgb(0.16, 0.08, 0.04), 0.35);
    let sphere = meshes.add(traceable(Sphere::new(1.0).mesh().uv(40, 28)));
    let torso = meshes.add(make::lathe(&[(0.0, 0.0), (0.25, 0.0), (0.275, 0.05), (0.25, 0.20), (0.19, 0.36), (0.12, 0.44), (0.0, 0.46)], 40, None));
    let belt = meshes.add(make::lathe(&[(0.24, 0.0), (0.268, 0.01), (0.268, 0.06), (0.235, 0.07)], 40, None));

    let ball = |mat: &Handle<StandardMaterial>, pos: [f32; 3], scale: [f32; 3]| {
        solid(&sphere, mat, Transform::from_translation(pos.into()).with_scale(scale.into()))
    };
    commands
        .spawn((
            Player {
                cell,
                from: cell,
                t: 1.0,
                walk: 0.0,
                facing: 0.0,
                cooldown: 1.0 + index as f32 * 0.7,
                hurt: 0.0,
                human: 0.0,
                index,
            },
            Transform::from_translation(to_world(cell)),
            Visibility::default(),
        ))
        .with_children(|p| {
            p.spawn((Part::Body, Transform::default(), Visibility::default())).with_children(|b| {
                b.spawn(solid(&torso, &cloth, Transform::from_xyz(0.0, 0.10, 0.0)));
                b.spawn(solid(&belt, gold, Transform::from_xyz(0.0, 0.19, 0.0)));
                b.spawn(ball(&skin, [0.0, 0.70, 0.0], [0.215, 0.215, 0.205]));
                b.spawn(ball(&skin, [0.0, 0.665, 0.215], [0.055, 0.048, 0.06])); // nose
                for s in [-1.0, 1.0] {
                    b.spawn(ball(&hair, [s * 0.185, 0.68, -0.04], [0.065, 0.10, 0.12])); // side hair
                    b.spawn(ball(&skin, [s * 0.215, 0.665, 0.02], [0.035, 0.055, 0.04])); // ears
                    b.spawn(ball(&dark, [s * 0.075, 0.735, 0.182], [0.028, 0.038, 0.022])); // eyes
                    b.spawn(ball(&hair, [s * 0.08, 0.79, 0.178], [0.05, 0.014, 0.022])); // brows
                    b.spawn(ball(&hair, [s * 0.055, 0.615, 0.20], [0.07, 0.028, 0.035])); // moustache
                }
                b.spawn(ball(&hair, [0.0, 0.66, -0.12], [0.18, 0.12, 0.11]));
            });
            for s in [-1.0, 1.0] {
                p.spawn((Part::Hand(s), ball(&skin, [s * 0.30, 0.34, 0.0], [0.065, 0.065, 0.065])));
                p.spawn((Part::Foot(s), ball(&shoe, [s * 0.11, 0.06, 0.03], [0.085, 0.06, 0.13])));
            }
        });
}

// ---------------------------------------------------------------------------------------------
// Play
// ---------------------------------------------------------------------------------------------

pub fn drive_players(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    pads: Query<&Gamepad>,
    mut players: Query<(&mut Player, &mut Transform)>,
    mut parts: Query<(&Part, &ChildOf, &mut Transform), Without<Player>>,
    bombs: Query<&Bomb>,
    fireballs: Query<(&Fireball, &Transform), (Without<Player>, Without<Part>)>,
    board: Res<Board>,
    kit: Res<Kit>,
    mut rng: ResMut<Rng>,
    mut commands: Commands,
) {
    let dt = time.delta_secs();
    let danger: Vec<(IVec2, f32)> =
        bombs.iter().flat_map(|b| blast_tiles(&board, b.cell).into_iter().map(|c| (c, b.fuse))).collect();
    let in_danger = |c: IVec2| danger.iter().any(|(d, _)| *d == c);
    let open = |c: IVec2| board.at(c) == Tile::Empty && !bombs.iter().any(|b| b.cell == c);

    // Player 1 can be driven by keyboard or gamepad.
    let mut want = IVec2::ZERO;
    let mut drop = keys.just_pressed(KeyCode::Space);
    for (key, d) in [
        (KeyCode::KeyD, IVec2::X),
        (KeyCode::KeyA, IVec2::NEG_X),
        (KeyCode::KeyW, IVec2::Y),
        (KeyCode::KeyS, IVec2::NEG_Y),
    ] {
        if keys.pressed(key) {
            want = d;
        }
    }
    for pad in &pads {
        let stick = pad.left_stick() + pad.dpad();
        if stick.length() > 0.5 {
            want = if stick.x.abs() > stick.y.abs() { IVec2::new(stick.x.signum() as i32, 0) } else { IVec2::new(0, stick.y.signum() as i32) };
        }
        drop |= pad.just_pressed(GamepadButton::South);
    }

    for (mut p, mut t) in &mut players {
        p.cooldown -= dt;
        p.hurt = (p.hurt - dt).max(0.0);
        p.human = (p.human - dt).max(0.0);
        if p.index == 0 && (want != IVec2::ZERO || drop) {
            p.human = 6.0;
        }
        if p.t < 1.0 {
            p.t = (p.t + dt / STEP_TIME).min(1.0);
        }
        if p.t >= 1.0 {
            p.from = p.cell;
            let place;
            let mut step = None;
            if p.human > 0.0 {
                place = drop;
                step = (want != IVec2::ZERO && open(p.cell + want)).then_some(want);
                if want != IVec2::ZERO {
                    p.facing = facing(want);
                }
            } else {
                let here = p.cell;
                let exits: Vec<IVec2> = DIRS.into_iter().filter(|d| open(here + *d)).collect();
                let safe: Vec<IVec2> = exits.iter().copied().filter(|d| !in_danger(here + *d)).collect();
                if in_danger(here) {
                    // Leave: straight to safety if it is next door, otherwise along any exit.
                    let options = if safe.is_empty() { &exits } else { &safe };
                    if !options.is_empty() {
                        step = Some(options[(rng.f() * options.len() as f32) as usize]);
                    }
                } else if !safe.is_empty() && rng.f() < 0.9 {
                    let forward = safe.iter().copied().find(|d| facing(*d) == p.facing);
                    step = match forward {
                        Some(d) if rng.f() < 0.65 => Some(d),
                        _ => Some(safe[(rng.f() * safe.len() as f32) as usize]),
                    };
                }
                let near_block = DIRS.into_iter().any(|d| board.at(here + d) == Tile::Block);
                place = p.cooldown <= 0.0 && near_block && !exits.is_empty() && !in_danger(here);
            }
            if place && !bombs.iter().any(|b| b.cell == p.cell) {
                p.cooldown = rng.range(1.6, 3.2);
                spawn_bomb(&mut commands, &kit, p.cell);
            }
            if let Some(d) = step {
                p.cell += d;
                p.t = 0.0;
                p.facing = facing(d);
            }
        }
        let (a, b) = (to_world(p.from), to_world(p.cell));
        let moving = p.t < 1.0;
        t.translation = a.lerp(b, p.t);
        if moving {
            p.walk += dt * PI / STEP_TIME;
        }
        for (f, ft) in &fireballs {
            if f.lit && f.age < 0.25 && p.hurt <= 0.0 && ft.translation.xz().distance(t.translation.xz()) < 0.6 {
                p.hurt = 0.9;
            }
        }
        // Jump and spin when caught in a blast.
        let h = p.hurt / 0.9;
        t.translation.y = (h * PI).sin() * 0.8;
        let target = Quat::from_rotation_y(p.facing + h * TAU * 2.0);
        t.rotation = if p.hurt > 0.0 { target } else { t.rotation.slerp(target, (dt * 16.0).min(1.0)) };
    }

    let now = time.elapsed_secs();
    for (part, child_of, mut t) in &mut parts {
        let Ok((p, _)) = players.get(child_of.parent()) else { continue };
        let swing = if p.t < 1.0 { p.walk.sin() } else { 0.0 };
        match *part {
            Part::Body => {
                let bob = if p.t < 1.0 { p.walk.cos().abs() * 0.035 } else { (now * 2.2 + p.index as f32).sin() * 0.008 };
                t.translation.y = bob;
                t.rotation = Quat::from_rotation_z(swing * 0.07);
            }
            Part::Foot(s) => t.translation = Vec3::new(s * 0.11, 0.06 + (swing * s).max(0.0) * 0.07, 0.03 + swing * s * 0.13),
            Part::Hand(s) => t.translation = Vec3::new(s * 0.30, 0.34 + p.hurt * 0.4, -swing * s * 0.16),
        }
    }
}

fn facing(d: IVec2) -> f32 {
    // Models face +Z, which is "down" on the board.
    (d.x as f32).atan2(-d.y as f32)
}

fn spawn_bomb(commands: &mut Commands, kit: &Kit, cell: IVec2) {
    commands
        .spawn((Bomb { cell, fuse: FUSE }, solid(&kit.bomb, &kit.bomb_mat, Transform::from_translation(to_world(cell) + Vec3::Y * 0.34)), Visibility::default()))
        .with_children(|b| {
            b.spawn(solid(&kit.bomb_cap, &kit.gold, Transform::from_xyz(0.0, 0.31, 0.0)));
            b.spawn((
                Burning { radius: 0.045, strength: 1.0, luminance: FIRE_LUMINANCE * 6.0, shadows: false },
                RaytracingMesh3d(kit.fuse_ball.clone()),
                RaytracingMaterial3d(kit.fire_mat.clone()),
                Transform::from_xyz(0.05, 0.50, 0.0).with_scale(Vec3::splat(0.045)),
                Visibility::default(),
            ));
        });
}

pub fn run_bombs(
    time: Res<Time>,
    mut commands: Commands,
    mut bombs: Query<(Entity, &mut Bomb, &mut Transform), Without<Block>>,
    blocks: Query<(Entity, &Block)>,
    players: Query<&Player>,
    mut board: ResMut<Board>,
    mut rng: ResMut<Rng>,
    mut fx: ResMut<Fx>,
    kit: Res<Kit>,
) {
    let (dt, now) = (time.delta_secs(), time.elapsed_secs());
    let mut blown: Vec<IVec2> = vec![];
    for (e, mut bomb, mut t) in &mut bombs {
        bomb.fuse -= dt;
        let hurry = 1.0 - (bomb.fuse / FUSE).clamp(0.0, 1.0);
        t.scale = Vec3::splat(1.0 + (now * (5.0 + 9.0 * hurry)).sin() * (0.03 + 0.06 * hurry));
        fx.fuse(t.translation + Vec3::new(0.05, 0.50, 0.0) * t.scale, dt, &mut rng);
        if bomb.fuse <= 0.0 {
            commands.entity(e).despawn();
            blown.push(bomb.cell);
        }
    }
    for from in blown {
        board.last_blast = now;
        let tiles = blast_tiles(&board, from);
        // Chain reactions: other bombs in reach go off next frame.
        for (_, mut other, _) in &mut bombs {
            if other.fuse > 0.0 && tiles.contains(&other.cell) {
                other.fuse = other.fuse.min(0.05);
            }
        }
        for c in tiles {
            let reach = (c - from).abs().element_sum() as f32;
            let centre = reach == 0.0;
            commands.spawn((
                Fireball { age: 0.0, delay: reach * 0.028, lit: false, size: if centre { 0.55 } else { 0.42 } },
                Burning { radius: if centre { 0.55 } else { 0.42 }, strength: 0.0, luminance: FIRE_LUMINANCE, shadows: centre },
                RaytracingMesh3d(kit.ball.clone()),
                RaytracingMaterial3d(kit.fire_mat.clone()),
                Transform::from_translation(to_world(c) + Vec3::Y * 0.45).with_scale(Vec3::splat(0.001)),
                Visibility::default(),
            ));
            if board.at(c) == Tile::Block {
                let i = Board::idx(c).unwrap();
                board.tiles[i] = Tile::Empty;
                board.regrow[i] = rng.range(9.0, 16.0);
                for (e, b) in &blocks {
                    if b.0 == c {
                        commands.entity(e).despawn();
                    }
                }
                let push = to_world(c) - to_world(from);
                for _ in 0..16 {
                    let size = rng.range(0.08, 0.26);
                    let at = to_world(c) + Vec3::new(rng.range(-0.35, 0.35), rng.range(0.1, 0.8), rng.range(-0.35, 0.35));
                    let vel = push.normalize_or_zero() * rng.range(0.5, 3.0) + rng.dir() * 1.8 + Vec3::Y * rng.range(1.5, 5.0);
                    commands.spawn((
                        Debris { vel, spin: rng.dir() * rng.range(3.0, 14.0), age: 0.0, size },
                        solid(&kit.chunk, &kit.block_mats[0], Transform::from_translation(at).with_scale(Vec3::splat(size))),
                    ));
                }
            }
        }
    }

    // Blocks grow back so that the demo never runs out of things to blow up.
    for y in 0..H {
        for x in 0..W {
            let c = IVec2::new(x, y);
            let i = Board::idx(c).unwrap();
            if board.regrow[i] > 0.0 {
                board.regrow[i] -= dt;
                let clear = players.iter().all(|p| (p.cell - c).abs().element_sum() > 1) && bombs.iter().all(|(_, b, _)| b.cell != c);
                if board.regrow[i] <= 0.0 {
                    if clear && board.tiles[i] == Tile::Empty {
                        board.tiles[i] = Tile::Block;
                        spawn_block(&mut commands, &kit.block, &kit.block_mats, c, -0.45, &mut rng);
                    } else {
                        board.regrow[i] = 2.0;
                    }
                }
            }
        }
    }
}

/// New blocks rise out of the floor.
pub fn grow_blocks(time: Res<Time>, mut blocks: Query<&mut Transform, With<Block>>) {
    for mut t in &mut blocks {
        if t.translation.y < BLOCK_Y {
            t.translation.y = (t.translation.y + time.delta_secs() * 1.6).min(BLOCK_Y);
        }
    }
}

pub fn burn(
    time: Res<Time>,
    mut commands: Commands,
    mut balls: Query<(Entity, &mut Fireball, &mut Burning, &mut Transform)>,
    mut braziers: Query<(&mut Burning, &mut Transform), (With<Brazier>, Without<Fireball>)>,
    mut rng: ResMut<Rng>,
    mut fx: ResMut<Fx>,
) {
    let (dt, now) = (time.delta_secs(), time.elapsed_secs());
    for (e, mut f, mut b, mut t) in &mut balls {
        f.age += dt;
        let a = f.age - f.delay;
        if a < 0.0 {
            continue;
        }
        if !f.lit {
            f.lit = true;
            fx.explosion(t.translation, f.size, &mut rng);
        }
        // Flash up in 40 ms, then die away over half a second.
        b.strength = (a / 0.04).min(1.0) * (1.0 - a / 0.55).max(0.0).powf(1.6);
        t.scale = Vec3::splat((f.size * b.strength.sqrt()).max(0.001));
        if a > 0.55 {
            commands.entity(e).despawn();
        }
    }
    for (i, (mut b, mut t)) in braziers.iter_mut().enumerate() {
        let k = i as f32 * 1.7;
        b.strength = 0.85 + 0.13 * (now * 9.0 + k).sin() * (now * 5.3 + k * 2.0).cos() + 0.07 * (now * 23.0 + k).sin();
        t.scale = Vec3::new(0.15, 0.24, 0.15) * b.strength.sqrt();
        fx.flame(t.translation - Vec3::Y * 0.22, dt, &mut rng);
    }
}

pub fn tumble(time: Res<Time>, mut commands: Commands, mut debris: Query<(Entity, &mut Debris, &mut Transform)>) {
    let dt = time.delta_secs();
    for (e, mut d, mut t) in &mut debris {
        d.age += dt;
        d.vel.y -= 13.0 * dt;
        t.translation += d.vel * dt;
        t.rotate(Quat::from_scaled_axis(d.spin * dt));
        let r = d.size * 0.5;
        if t.translation.y < r && d.vel.y < 0.0 {
            t.translation.y = r;
            d.vel = Vec3::new(d.vel.x * 0.55, -d.vel.y * 0.32, d.vel.z * 0.55);
            d.spin *= 0.5;
        }
        t.scale = Vec3::splat(d.size * (1.0 - (d.age - 1.8) / 0.5).clamp(0.001, 1.0));
        if d.age > 2.3 {
            commands.entity(e).despawn();
        }
    }
}

/// Raster mode uses point lights and shadow maps. Ray-traced modes light the scene from the glowing
/// shapes themselves, so the stand-in lights have to go.
pub fn stand_in_lights(
    mode: Res<Mode>,
    args: Res<crate::tour::Args>,
    mut commands: Commands,
    mut fires: Query<(Entity, &Burning, Option<&mut PointLight>)>,
    mut moon: Query<&mut DirectionalLight, With<Moon>>,
) {
    let raster = !mode.ray_traced();
    for (e, b, light) in &mut fires {
        match light {
            Some(mut l) if raster => l.intensity = b.lumens(),
            Some(_) => {
                commands.entity(e).remove::<PointLight>();
            }
            None if raster => {
                commands.entity(e).insert(PointLight {
                    color: Color::linear_rgb(1.0, 0.42, 0.11),
                    intensity: b.lumens(),
                    range: 12.0,
                    radius: b.radius,
                    shadow_maps_enabled: b.shadows && !args.no_fire_shadows,
                    ..default()
                });
            }
            None => {}
        }
    }
    for mut m in &mut moon {
        if m.shadow_maps_enabled != raster {
            m.shadow_maps_enabled = raster;
        }
    }
}

/// Light sources for shading smoke on the CPU: position and strength relative to white.
pub fn light_list(fires: Query<(&GlobalTransform, &Burning)>, mut fx: ResMut<Fx>) {
    fx.lights.clear();
    fx.lights.extend(fires.iter().filter(|(_, b)| b.strength > 0.02).map(|(t, b)| (t.translation(), b.lumens() / 9000.0)));
}

pub fn ripple(time: Res<Time>, kit: Res<Kit>, mut wet: ResMut<Assets<WetFloor>>) {
    for h in &kit.wet {
        if let Some(mut m) = wet.get_mut(h) {
            m.extension.params.x = time.elapsed_secs();
        }
    }
}
