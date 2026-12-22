//! What each level looks like. [`draft`] makes the shapes in the background, and [`Theme`]s are the
//! same with everything handed over to Bevy.

use super::{
    kit::{MOON, Metal, Water, stage_height},
    make,
    models as m,
    shape::{Paint, Shape},
};
use bevy::prelude::*;
use boomboom_rules::Level;
use std::f32::consts::PI;

/// Materials that themes are made of.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Skin {
    /// The chart of paints that everything made with [`Shape`] uses.
    Painted,
    Brick,
    Ice,
    /// Light behind a door, or of a lamp.
    Ember,
    Lamp,
    /// Coloured light tubes.
    Neon(usize),
    // The temple's.
    Block(usize),
    Masonry,
    Mosaic,
    Pool,
    // Plain ones for broken pieces, whose sides would show the whole chart.
    Plain(usize),
}

pub const NEON: [Vec3; 4] = [Vec3::new(1.0, 0.05, 0.55), Vec3::new(0.05, 0.55, 1.0), Vec3::new(0.45, 0.08, 1.0), Vec3::new(0.05, 1.0, 0.6)];

/// Leaf greens, wood, gold, sandstone, cactus, the three rocks, needles, snow, ice, brick and mirrors.
pub const PLAIN: [([f32; 3], f32, f32); 14] = [
    ([0.42, 0.72, 0.60], 0.6, 0.0),
    ([0.48, 0.74, 0.22], 0.6, 0.0),
    ([0.14, 0.46, 0.27], 0.6, 0.0),
    ([0.80, 0.55, 0.28], 0.8, 0.0),
    ([0.95, 0.68, 0.25], 0.3, 1.0),
    ([0.72, 0.46, 0.26], 0.9, 0.0),
    ([0.22, 0.45, 0.16], 0.6, 0.0),
    ([0.50, 0.26, 0.12], 0.9, 0.0),
    ([0.28, 0.27, 0.27], 0.8, 0.0),
    ([0.36, 0.18, 0.44], 0.7, 0.0),
    ([0.94, 0.96, 1.00], 0.8, 0.0),
    ([0.10, 0.70, 0.75], 0.1, 0.0),
    ([0.72, 0.72, 0.72], 0.8, 0.0),
    ([0.80, 0.74, 0.90], 0.1, 1.0),
];

/// How a part moves by itself.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Motion {
    /// In the wind, by this much.
    Sway(f32),
    /// Turns per second.
    Spin(f32),
    /// Like the cone of a loudspeaker.
    Pump,
    /// A bar of a sound level meter, and which one.
    Level(usize),
    /// Turns and hovers in jerks, as on an old computer.
    Coin,
    /// Along the board and round again, at this speed, rolling if it has a radius.
    Pass { speed: f32, reach: f32, radius: f32 },
    /// Here and there around its place.
    Flutter,
    /// A wing on that side.
    Flap(f32),
}

pub struct Part<M, S> {
    pub mesh: M,
    pub skin: S,
    pub at: Transform,
    pub motion: Option<Motion>,
}

pub struct Model<M = Handle<Mesh>, S = Coat> {
    /// The others hang on the first one, which has to stand at the origin or straight above it.
    pub parts: Vec<Part<M, S>>,
}

/// Bevy tells its materials apart by type.
#[derive(Clone)]
pub enum Coat {
    Solid(Metal),
    Wet(Handle<Water>),
}

/// Which way things on tiles are turned.
#[derive(Clone, Copy, PartialEq)]
pub enum Facing {
    /// They have a front.
    Viewer,
    Quarters,
    Any,
}

/// What flies around when something breaks: a few materials, and how flat the pieces are.
#[derive(Clone)]
pub struct Rubble<S = Metal> {
    pub skins: Vec<S>,
    pub flat: f32,
}

/// Light and air.
#[derive(Clone)]
pub struct Air {
    /// Where the sun or the moon is.
    pub sun: Vec3,
    pub sunlight: Vec3,
    pub lux: f32,
    /// Light from above, from the sides, and from the ground, and how strong it is.
    pub above: Vec3,
    pub around: Vec3,
    pub below: Vec3,
    pub strength: f32,
    /// What smoke looks like without any fire near it.
    pub smoke: Vec3,
    pub exposure: f32,
    pub saturation: f32,
    pub vignette: f32,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Weather {
    Fair,
    Leaves,
    Sand,
    Dust,
    Snow,
    /// Coloured lights that wander over the floor.
    Party,
}

/// A prop, how high and how wide it is, and how often to use it.
pub struct Prop<M = Model> {
    pub model: M,
    pub high: f32,
    pub wide: f32,
    pub share: f32,
}

pub struct Lamp<M = Model> {
    pub model: M,
    pub at: f32,
    pub colour: Vec3,
    pub strength: f32,
    pub flame: bool,
}

/// What is around the board. The temple has its own.
pub struct Scenery<M = Model> {
    /// One tile long each, taking turns, and how far outside the board they stand.
    pub border: Vec<M>,
    pub gap: f32,
    /// Put on every tile, half of them for each colour of the chequered pattern.
    pub carpet: [Vec<M>; 2],
    pub props: Vec<Prop<M>>,
    /// How many places out of all of them have a prop.
    pub fullness: f32,
    /// Some that cross the ground behind or in front of the board.
    pub passing: Vec<M>,
    pub lamp: Option<Lamp<M>>,
    /// A row of these along the back.
    pub back: Vec<M>,
    /// How deep the ground outside lies.
    pub drop: f32,
}

/// What the ground is: its texture, how it is wet, and the shader's special looks.
pub struct Ground<T> {
    pub texture: Option<T>,
    pub tint: Vec3,
    pub shine: f32,
    pub params: Vec4,
    pub look: Vec4,
}

pub struct Theme<M = Model, S = Metal, G = Handle<Water>, I = EnvironmentMapLight> {
    pub blocks: [M; 3],
    pub barriers: [M; 3],
    pub hammered: M,
    pub facing: Facing,
    /// Of blocks (by look), of hammered ones and of barriers.
    pub rubble: [Rubble<S>; 5],
    pub floor: G,
    pub ground: G,
    pub air: Air,
    pub sky: I,
    pub weather: Weather,
    pub scenery: Option<Scenery<M>>,
}

pub type RawModel = Model<Mesh, Skin>;
pub type Draft = Theme<RawModel, Skin, Ground<usize>, Image>;

/// Textures of the ground, by their number in [`Ground`].
pub fn ground_textures() -> Vec<make::TextureSet> {
    vec![
        make::floor_texture(),
        make::grass_texture(),
        make::sand_texture(),
        make::dirt_texture(),
        make::retro_floor_texture(),
        make::snow_texture(),
    ]
}

const HERE: Transform = Transform::IDENTITY;

fn solo(mesh: Mesh, skin: Skin) -> RawModel {
    Model { parts: vec![Part { mesh, skin, at: HERE, motion: None }] }
}
fn painted(shape: Shape) -> RawModel {
    solo(shape.finish(), Skin::Painted)
}
impl RawModel {
    fn moving(mut self, motion: Motion) -> Self {
        self.parts[0].motion = Some(motion);
        self
    }
    fn raised(mut self, y: f32) -> Self {
        self.parts[0].at.translation.y = y;
        self
    }
    fn and(mut self, mesh: Mesh, skin: Skin, at: Transform, motion: Option<Motion>) -> Self {
        self.parts.push(Part { mesh, skin, at, motion });
        self
    }
}

fn prop(shape: Shape, high: f32, wide: f32, share: f32) -> Prop<RawModel> {
    Prop { model: painted(shape), high, wide, share }
}

fn rubble(skins: &[usize], flat: f32) -> Rubble<Skin> {
    Rubble { skins: skins.iter().map(|i| Skin::Plain(*i)).collect(), flat }
}

fn dry(texture: usize, tint: Vec3) -> Ground<usize> {
    Ground { texture: Some(texture), tint, shine: 0.5, params: Vec4::ZERO, look: Vec4::ZERO }
}

fn scenery(border: Vec<Shape>) -> Scenery<RawModel> {
    Scenery {
        border: border.into_iter().map(painted).collect(),
        gap: 0.22,
        carpet: [vec![], vec![]],
        props: vec![],
        fullness: 0.5,
        passing: vec![],
        lamp: None,
        back: vec![],
        drop: 0.012,
    }
}

const fn rgb(r: f32, g: f32, b: f32) -> Vec3 {
    Vec3::new(r, g, b)
}

fn day(air: &Air) -> Image {
    make::day_sky(air.above, air.around, air.below, air.sun.normalize(), air.sunlight)
}

pub fn draft(level: Level) -> Draft {
    match level {
        Level::Forest => forest(),
        Level::Desert => desert(),
        Level::Wasteland => wasteland(),
        Level::Temple => temple(),
        Level::Retro => retro(),
        Level::Snow => snow(),
        Level::BoomBoom => club(),
    }
}

fn temple() -> Draft {
    let half = stage_height() / 2.0;
    let block = || make::rounded_box(Vec3::new(0.95, stage_height(), 0.95), 0.055);
    let pool = || {
        solo(make::pool_rim(0.47, 0.33, 0.36), Skin::Mosaic).and(
            make::ground(Vec2::splat(0.34), 1.0),
            Skin::Pool,
            Transform::from_xyz(0.0, 0.27, 0.0),
            None,
        )
    };
    let broken = |skin| Rubble { skins: vec![skin], flat: 1.0 };
    Theme {
        blocks: [0, 1, 2].map(|i| solo(block(), Skin::Block(i)).raised(half)),
        barriers: [pool(), pool(), pool()],
        hammered: solo(block(), Skin::Masonry).raised(half),
        facing: Facing::Quarters,
        rubble: [Skin::Block(0), Skin::Block(0), Skin::Block(0), Skin::Masonry, Skin::Mosaic].map(broken),
        floor: Ground { texture: Some(0), tint: Vec3::ONE, shine: 0.5, params: Vec4::new(0.0, 0.455, 1.0, 0.0), look: Vec4::ZERO },
        ground: Ground { texture: None, tint: rgb(0.006, 0.030, 0.036), shine: 0.95, params: Vec4::new(0.0, 2.0, 1.6, 0.0), look: Vec4::ZERO },
        air: Air {
            sun: MOON,
            sunlight: rgb(0.70, 0.80, 1.0),
            lux: 420.0,
            above: rgb(0.16, 0.21, 0.40),
            around: rgb(0.24, 0.21, 0.30),
            below: rgb(0.05, 0.05, 0.06),
            strength: 95.0,
            smoke: rgb(0.10, 0.11, 0.14),
            exposure: 1.0,
            saturation: 1.08,
            vignette: 0.35,
        },
        sky: make::night_sky(MOON.normalize()),
        weather: Weather::Fair,
        scenery: None,
    }
}

/// A clearing on a summer morning.
fn forest() -> Draft {
    let air = Air {
        sun: Vec3::new(-6.0, 9.5, 2.5),
        sunlight: rgb(1.0, 0.92, 0.74),
        lux: 1050.0,
        above: rgb(0.42, 0.66, 1.0),
        around: rgb(0.62, 0.74, 0.62),
        below: rgb(0.16, 0.24, 0.06),
        strength: 130.0,
        smoke: rgb(0.42, 0.44, 0.42),
        exposure: 0.95,
        saturation: 1.05,
        vignette: 0.45,
    };
    let mut around = scenery(vec![m::log_border(0), m::log_border(1), m::log_border(2)]);
    around.carpet = [false, true].map(|light| (0..4).map(|k| painted(m::lawn(k, light))).collect());
    around.fullness = 0.62;
    around.props = vec![
        prop(m::undergrowth(0), 0.25, 0.3, 3.0),
        prop(m::undergrowth(1), 0.25, 0.3, 2.0),
        prop(m::undergrowth(2), 0.25, 0.3, 3.0),
        prop(m::undergrowth(3), 0.35, 0.4, 4.0),
        prop(m::pebbles(Paint::Stone, 0), 0.12, 0.35, 1.0),
        prop(m::tree(0), 2.3, 0.9, 2.4),
        prop(m::tree(1), 2.6, 0.9, 2.4),
        prop(m::tree(2), 3.0, 0.9, 0.7),
        prop(m::bush(1), 0.7, 0.45, 1.0),
    ];
    around.passing = (0..3)
        .map(|k| {
            let wing = |side: f32| m::butterfly_wing(side, k).finish();
            solo(wing(1.0), Skin::Painted).moving(Motion::Flutter).and(wing(-1.0), Skin::Painted, HERE, Some(Motion::Flap(-1.0)))
        })
        .collect();
    Theme {
        blocks: [0, 1, 2].map(|i| painted(m::bush(i)).moving(Motion::Sway(0.035))),
        barriers: [0, 1, 2].map(|i| painted(m::stump(i))),
        hammered: painted(m::logs()),
        facing: Facing::Any,
        rubble: [rubble(&[0], 0.12), rubble(&[1], 0.12), rubble(&[2], 0.12), rubble(&[3], 0.6), rubble(&[3], 0.8)],
        floor: dry(1, Vec3::ONE),
        ground: dry(1, rgb(0.62, 0.72, 0.55)),
        sky: day(&air),
        air,
        weather: Weather::Leaves,
        scenery: Some(around),
    }
}

/// Late in the afternoon, between the ruins of people who had too much gold.
fn desert() -> Draft {
    let air = Air {
        sun: Vec3::new(-8.0, 7.5, 2.0),
        sunlight: rgb(1.0, 0.87, 0.68),
        lux: 900.0,
        above: rgb(0.42, 0.58, 0.96),
        around: rgb(0.80, 0.74, 0.62),
        below: rgb(0.40, 0.30, 0.15),
        strength: 105.0,
        smoke: rgb(0.46, 0.36, 0.24),
        exposure: 0.82,
        saturation: 1.02,
        vignette: 0.45,
    };
    let mut around = scenery(vec![m::sandstone_border(0), m::sandstone_border(1), m::sandstone_border(2), m::sandstone_border(3)]);
    around.fullness = 0.30;
    around.props = vec![
        prop(m::pebbles(Paint::Sandstone, 0), 0.12, 0.35, 4.0),
        prop(m::pebbles(Paint::Sandstone, 1), 0.12, 0.35, 4.0),
        prop(m::ruin(0), 1.0, 0.4, 1.5),
        prop(m::ruin(1), 1.85, 0.4, 1.0),
        prop(m::ruin(2), 0.5, 0.3, 1.5),
        prop(m::palm(0), 1.9, 0.9, 2.0),
        prop(m::palm(1), 2.3, 0.9, 2.0),
    ];
    around.lamp = Some(Lamp { model: temple_bowl(), at: 0.90, colour: rgb(1.0, 0.42, 0.11), strength: 22_000.0, flame: true });
    // Leaning back a little, or all there is to see from up here would be the tops of their heads.
    let statue = |i| {
        let mut model = painted(m::statue(i));
        model.parts[0].at = Transform::from_rotation(Quat::from_rotation_x(-0.30)).with_scale(Vec3::splat(1.04));
        model.raised(-0.06)
    };
    let pyramid = |i| painted(m::pyramid(i)).and(m::doorway().finish(), Skin::Ember, HERE, None);
    Theme {
        blocks: [0, 1, 2].map(statue),
        barriers: [0, 1, 2].map(pyramid),
        hammered: statue(3),
        facing: Facing::Viewer,
        rubble: [rubble(&[4], 0.7), rubble(&[4], 0.7), rubble(&[4], 0.7), rubble(&[4], 0.7), rubble(&[5], 0.7)],
        floor: dry(2, Vec3::ONE),
        ground: dry(2, rgb(0.90, 0.84, 0.76)),
        sky: day(&air),
        air,
        weather: Weather::Sand,
        scenery: Some(around),
    }
}

/// The same bowl as in the temple, but of stone.
fn temple_bowl() -> RawModel {
    let mut s = Shape::default();
    let profile = [(0.0, 0.0), (0.17, 0.0), (0.09, 0.08), (0.08, 0.55), (0.20, 0.66), (0.33, 0.82), (0.36, 0.92), (0.31, 0.92), (0.24, 0.80), (0.0, 0.74)];
    s.turned(&profile, 28, |_, _, _, n| (Paint::Gold, super::shape::lit(0.1, 0.9, n)));
    painted(s)
}

/// Sundown where nobody wants to live.
fn wasteland() -> Draft {
    let air = Air {
        sun: Vec3::new(8.0, 5.5, -1.5),
        sunlight: rgb(1.0, 0.66, 0.42),
        lux: 950.0,
        above: rgb(0.34, 0.34, 0.66),
        around: rgb(0.66, 0.46, 0.44),
        below: rgb(0.18, 0.10, 0.07),
        strength: 130.0,
        smoke: rgb(0.34, 0.22, 0.18),
        exposure: 1.05,
        saturation: 0.98,
        vignette: 0.55,
    };
    let mut around = scenery(vec![m::wire_border(0), m::wire_border(1), m::wire_border(2)]);
    around.fullness = 0.30;
    around.props = vec![
        prop(m::pebbles(Paint::Rust, 0), 0.12, 0.35, 5.0),
        prop(m::pebbles(Paint::Coal, 1), 0.12, 0.35, 3.0),
        prop(m::rock_border(Paint::Rust, 1), 0.2, 0.5, 2.0),
        prop(m::cactus(0, 1.7), 1.5, 0.45, 2.0),
        prop(m::cactus(2, 2.1), 1.9, 0.45, 1.5),
        prop(m::dead_tree(), 1.8, 0.8, 1.5),
        prop(m::skull(), 0.4, 0.4, 1.2),
        prop(m::wasteland_rock(1), 0.6, 0.5, 1.0),
    ];
    around.passing = (0..3)
        .map(|k| painted(m::tumbleweed()).moving(Motion::Pass { speed: 1.3 + 0.35 * k as f32, reach: 6.0, radius: 0.22 }))
        .collect();
    // Leaning back, to show its face.
    let mut sad = painted(m::cactus(3, 1.0));
    sad.parts[0].at = Transform::from_xyz(0.0, 0.0, 0.12).with_rotation(Quat::from_rotation_x(-0.42));
    Theme {
        blocks: [0, 1, 2].map(|i| painted(m::cactus(i, 1.0))),
        barriers: [0, 1, 2].map(|i| painted(m::wasteland_rock(i))),
        hammered: sad,
        facing: Facing::Viewer,
        rubble: [rubble(&[6], 0.6), rubble(&[6], 0.6), rubble(&[6], 0.6), rubble(&[6], 0.6), rubble(&[7, 8, 9], 0.8)],
        floor: dry(3, Vec3::ONE),
        ground: dry(3, rgb(0.82, 0.78, 0.78)),
        sky: day(&air),
        air,
        weather: Weather::Dust,
        scenery: Some(around),
    }
}

/// A home computer of the eighties, if it had been able to.
fn retro() -> Draft {
    let air = Air {
        sun: Vec3::new(-5.0, 10.0, 4.0),
        sunlight: rgb(1.0, 0.98, 0.94),
        lux: 950.0,
        above: rgb(0.45, 0.62, 1.0),
        around: rgb(0.70, 0.78, 0.92),
        below: rgb(0.14, 0.30, 0.12),
        strength: 140.0,
        smoke: rgb(0.50, 0.50, 0.54),
        exposure: 0.95,
        saturation: 1.12,
        vignette: 0.15,
    };
    let brick = || solo(make::rounded_box(Vec3::new(0.98, stage_height(), 0.98), 0.02), Skin::Brick).raised(stage_height() / 2.0);
    let mut around = scenery(vec![m::retro_border()]);
    around.fullness = 0.42;
    around.props = vec![
        prop(m::retro_flower(0), 0.4, 0.2, 3.0),
        prop(m::retro_flower(1), 0.4, 0.2, 3.0),
        prop(m::retro_mushroom(), 0.5, 0.3, 1.5),
        prop(m::retro_tree(0), 1.7, 0.75, 2.5),
        prop(m::retro_tree(1), 1.7, 0.75, 2.0),
        Prop { model: painted(m::retro_coin()).moving(Motion::Coin), high: 0.8, wide: 0.3, share: 1.5 },
    ];
    around.passing = [0, 1, 0]
        .into_iter()
        .map(|k| painted(m::retro_cloud(k)).moving(Motion::Pass { speed: 0.5, reach: 5.0, radius: 0.0 }))
        .collect();
    let gone = || rubble(&[12], 1.0);
    Theme {
        blocks: [brick(), brick(), brick()],
        barriers: [0, 1, 2].map(|_| painted(m::retro_barrier())),
        hammered: brick(),
        facing: Facing::Viewer,
        rubble: [gone(), gone(), gone(), gone(), gone()],
        floor: dry(4, Vec3::ONE),
        ground: dry(4, rgb(0.72, 0.80, 0.72)),
        sky: day(&air),
        air,
        weather: Weather::Fair,
        scenery: Some(around),
    }
}

/// A winter evening, just before it gets dark.
fn snow() -> Draft {
    let air = Air {
        sun: Vec3::new(-8.0, 6.5, -2.0),
        sunlight: rgb(1.0, 0.80, 0.66),
        lux: 330.0,
        above: rgb(0.24, 0.36, 0.78),
        around: rgb(0.40, 0.46, 0.76),
        below: rgb(0.30, 0.36, 0.56),
        strength: 78.0,
        smoke: rgb(0.26, 0.29, 0.38),
        exposure: 0.92,
        saturation: 1.08,
        vignette: 0.45,
    };
    let mut around = scenery(vec![m::snow_border(0), m::snow_border(1), m::snow_border(2)]);
    around.fullness = 0.40;
    around.props = vec![
        prop(m::big_fir(0), 1.9, 0.65, 3.0),
        prop(m::big_fir(1), 2.4, 0.7, 3.0),
        prop(m::firs(2), 0.9, 0.45, 1.5),
        prop(m::snowman(), 1.3, 0.45, 1.0),
        prop(m::snow_border(1), 0.2, 0.5, 2.0),
        prop(m::pebbles(Paint::Stone, 2), 0.12, 0.35, 1.0),
    ];
    let lamp = painted(m::lantern()).and(m::lamp_light().finish(), Skin::Lamp, HERE, None);
    around.lamp = Some(Lamp { model: lamp, at: 1.04, colour: rgb(1.0, 0.55, 0.20), strength: 24_000.0, flame: false });
    let ice = |i: usize| painted(m::ice_foot()).and(m::ice(i).finish(), Skin::Ice, HERE, None);
    Theme {
        blocks: [0, 1, 2].map(|i| painted(m::firs(i))),
        barriers: [0, 1, 2].map(ice),
        hammered: painted(m::firs(3)),
        facing: Facing::Any,
        rubble: [rubble(&[2, 10], 0.4), rubble(&[2, 10], 0.4), rubble(&[2, 10], 0.4), rubble(&[2, 10], 0.4), rubble(&[11], 0.7)],
        floor: Ground { look: Vec4::new(3.0, 500.0, 0.0, 0.0), ..dry(5, Vec3::ONE) },
        ground: Ground { look: Vec4::new(3.0, 500.0, 0.0, 0.0), ..dry(5, rgb(0.92, 0.94, 0.98)) },
        sky: day(&air),
        air,
        weather: Weather::Snow,
        scenery: Some(around),
    }
}

/// Friday night, one in the morning.
fn club() -> Draft {
    let air = Air {
        sun: Vec3::new(-3.0, 10.0, 3.0),
        sunlight: rgb(0.86, 0.80, 1.0),
        lux: 330.0,
        above: rgb(0.42, 0.34, 0.80),
        around: rgb(0.36, 0.28, 0.66),
        below: rgb(0.14, 0.12, 0.34),
        strength: 125.0,
        smoke: rgb(0.16, 0.11, 0.26),
        exposure: 1.0,
        saturation: 1.12,
        vignette: 0.45,
    };
    let mut around = scenery(vec![]);
    around.border = (0..4)
        .map(|k| painted(m::club_border()).and(m::light_tube().finish(), Skin::Neon(k), HERE, None))
        .collect();
    around.gap = 0.12;
    around.drop = 6.0;
    around.lamp = Some(Lamp { model: painted(m::tower()), at: 1.0, colour: Vec3::ONE, strength: 0.0, flame: false });
    around.back = (0..8)
        .map(|k| solo(m::level_bar().finish(), Skin::Neon(k % 4)).moving(Motion::Level(k)))
        .collect();
    let ball = |i| painted(m::mirror_ball(i)).raised(0.44).moving(Motion::Spin(0.10));
    let speaker = |i| painted(m::speaker(i)).and(m::speaker_cone(i).finish(), Skin::Painted, HERE, Some(Motion::Pump));
    let glass = || rubble(&[13], 0.10);
    Theme {
        blocks: [0, 1, 2].map(ball),
        barriers: [0, 1, 2].map(speaker),
        hammered: ball(1),
        facing: Facing::Quarters,
        rubble: [glass(), glass(), glass(), glass(), rubble(&[3], 0.3)],
        floor: Ground { texture: None, tint: rgb(0.018, 0.016, 0.030), shine: 0.7, params: Vec4::ZERO, look: Vec4::new(1.0, 75.0, 0.0, 0.0) },
        ground: Ground { texture: None, tint: rgb(0.003, 0.003, 0.006), shine: 0.2, params: Vec4::ZERO, look: Vec4::new(2.0, 170.0, 0.0, 0.0) },
        sky: make::club_sky(),
        air,
        weather: Weather::Party,
        scenery: Some(around),
    }
}

/// Turned by quarters, the same way every time for the same tile.
pub fn turn(facing: Facing, x: i32, y: i32) -> Quat {
    let angle = match facing {
        Facing::Viewer => 0.0,
        Facing::Quarters => (x * 7 + y * 3).rem_euclid(4) as f32 * PI / 2.0,
        Facing::Any => (x * 37 + y * 61).rem_euclid(100) as f32 / 100.0 * PI * 2.0,
    };
    Quat::from_rotation_y(angle)
}
