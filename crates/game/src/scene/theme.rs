//! What each level looks like. [`draft`] makes the shapes in the background, and [`Theme`]s are the
//! same with everything handed over to Bevy.

use super::{
    banquet,
    bulwarks,
    castle,
    critters::Critters,
    expedition as e,
    factory,
    sunken, skyport, fairground,
    graveyard as g,
    kit::{MOON, Metal, Water, stage_height},
    make,
    models as m,
    pirates,
    planet as p,
    train,
    toys,
    valley,
    woods as w,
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
    /// Of a string of lights on a tree.
    Bulb(usize),
    /// Coloured light tubes.
    Neon(usize),
    /// Leaves over the board, which must not hide it.
    Canopy,
    /// Mushrooms that glow faintly.
    Glimmer,
    /// Crystals that can be seen through and glow a little, in the colours they are painted in.
    Crystal,
    // The temple's.
    Block(usize),
    Masonry,
    Mosaic,
    Pool,
    /// Soot on the ground.
    Scorch,
    /// What glows red.
    Warning,
    /// Slime that glows.
    Ooze,
    // Plain ones for broken pieces, whose sides would show the whole chart.
    Plain(usize),
}

pub const NEON: [Vec3; 4] = [Vec3::new(1.0, 0.05, 0.55), Vec3::new(0.05, 0.55, 1.0), Vec3::new(0.45, 0.08, 1.0), Vec3::new(0.05, 1.0, 0.6)];

/// Red, green, blue and amber, as on a Christmas tree.
pub const BULBS: [Vec3; 4] = [Vec3::new(1.0, 0.035, 0.02), Vec3::new(0.04, 1.0, 0.10), Vec3::new(0.04, 0.16, 1.0), Vec3::new(1.0, 0.42, 0.05)];

/// Leaf greens, wood, gold, sandstone, cactus, the three rocks, needles, snow, ice, brick, mirrors, and
/// dark leaves, dead ones and old wood, and then what there is on the alien planet.
pub const PLAIN: [([f32; 3], f32, f32); 26] = [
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
    // Of the spooky woods.
    ([0.20, 0.30, 0.19], 0.8, 0.0),
    ([0.44, 0.29, 0.14], 0.9, 0.0),
    ([0.32, 0.27, 0.23], 0.9, 0.0),
    // Crystals, tubes, caps and black hulls.
    ([0.56, 0.26, 0.86], 0.15, 0.0),
    ([0.22, 0.60, 0.52], 0.6, 0.0),
    ([0.80, 0.30, 0.54], 0.6, 0.0),
    ([0.07, 0.09, 0.11], 0.2, 0.0),
    // Amber, and bones.
    ([0.90, 0.52, 0.14], 0.15, 0.0),
    ([0.82, 0.76, 0.62], 0.7, 0.0),
    // Plastic: red, blue and yellow.
    ([0.85, 0.09, 0.07], 0.25, 0.0),
    ([0.10, 0.34, 0.90], 0.25, 0.0),
    ([0.95, 0.70, 0.10], 0.25, 0.0),
];

/// How a part moves by itself.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Motion {
    /// Bends in the wind by this much, and springs back.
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
    /// Slides back by this much a second, and is where it was after so many tiles.
    Scroll { speed: f32, period: f32 },
    /// Like a wheel that rolls to the right, in turns per second.
    Roll(f32),
    /// Round on such a circle without turning, as rods between wheels do.
    Crank { speed: f32, radius: f32 },
    /// Up and down and from side to side on the waves.
    Bob(f32),
    /// Around its place in the air, so far away from it, in turns per second.
    Circle { radius: f32, speed: f32 },
    /// A large wing on that side.
    Beat(f32),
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
    pub lights: Vec<Shine>,
}

/// A small light that belongs to a model.
#[derive(Clone, Copy)]
pub struct Shine {
    pub at: Vec3,
    pub colour: Vec3,
    /// In lumens, and how far it reaches.
    pub strength: f32,
    pub reach: f32,
}

/// Bevy tells its materials apart by type.
#[derive(Clone)]
pub enum Coat {
    Solid(Metal),
    /// Something that can be seen through, and has no shadow.
    Sheer(Metal),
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
#[derive(Clone, Default)]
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

/// What is in the air when the weather is the level's own.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Drift {
    #[default]
    Nothing,
    Leaves,
    Sand,
    Dust,
    Snow,
    /// Something alive that glows a little, and goes up as well as down.
    Spores,
    /// Sparks that rise from below.
    Embers,
    /// Coloured lights that wander over the floor.
    Party,
    /// Air that rises from the bottom of the sea, and what floats in the water.
    Bubbles,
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

/// Something that stands in one place only. `M` may also be the number of a model in the `stock` of a [`Scenery`].
pub struct Placed<M = Model> {
    pub model: M,
    /// In tiles, as the board counts them.
    pub at: Vec2,
    pub turn: f32,
    pub size: f32,
    /// How far around it nothing else is put.
    pub clear: f32,
    /// Where the edge of the board is left open for it, and nothing grows. From corner to corner, in tiles.
    pub opens: Option<Rect>,
}

impl<M> Placed<M> {
    /// The same, made into something else.
    pub fn with_own<N>(self, make: impl FnOnce(M) -> N) -> Placed<N> {
        Placed { model: make(self.model), at: self.at, turn: self.turn, size: self.size, clear: self.clear, opens: self.opens }
    }
    /// Something else in the same place.
    pub fn with<N>(&self, model: N) -> Placed<N> {
        Placed { model, at: self.at, turn: self.turn, size: self.size, clear: self.clear, opens: self.opens }
    }
}

/// Without those that have no room beside the ones before them. On a small board that may be most of them.
pub fn apart(spots: &[Placed<usize>]) -> Vec<&Placed<usize>> {
    let mut kept: Vec<&Placed<usize>> = vec![];
    for spot in spots {
        let is_free = |p: &&Placed<usize>| p.clear == 0.0 || spot.clear == 0.0 || p.at.distance(spot.at) > p.clear + spot.clear;
        if kept.iter().all(is_free) {
            kept.push(spot);
        }
    }
    kept
}

/// What is around the board. The temple has its own.
pub struct Scenery<M = Model> {
    /// One tile long each, taking turns, and how far outside the board they stand.
    pub border: Vec<M>,
    /// Instead of those along the back, if there are any.
    pub wall: Vec<M>,
    pub pieces: Vec<Placed<M>>,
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
    /// If the board is more than a floor.
    pub land: Option<Land<M>>,
    /// Boards of any size can have this scenery: how it is made for one, and the models that are made beforehand for that.
    pub fit: Option<fn(&boomboom_rules::World) -> Fitted>,
    pub stock: Vec<M>,
}

/// What there is around one board, now that its size is known. See arenas.rs.
#[derive(Default)]
pub struct Fitted {
    /// Those of them that would be too close to one before them are left out.
    pub spots: Vec<Placed<usize>>,
    /// Made to measure.
    pub pieces: Vec<Placed<RawModel>>,
    /// As in [`Land`].
    pub decks: Vec<Vec<[Vec2; 2]>>,
    pub beyond: Option<Box<dyn Fn(Vec2) -> f32>>,
}

/// What there is where nobody can walk, and what the country around looks like. All places are in tiles from the lower
/// left corner of the board. See land.rs.
pub struct Land<M = Model> {
    /// How high the ground is outside of the board. Where it is below `level`, there is water, or whatever else the
    /// ground of the theme is. `None` if there is nothing but decks.
    pub beyond: Option<fn(Vec2) -> f32>,
    pub level: f32,
    /// How deep that is on the board, and how wide its banks are.
    pub depth: f32,
    pub bank: f32,
    /// Where it flows towards the viewer. Everywhere else it only moves to and fro.
    pub flows: Option<fn(Vec2) -> bool>,
    /// Flat floors with nothing below them, each in bands from left to right with two ends.
    pub decks: Vec<Vec<[Vec2; 2]>>,
    /// Large things, by how many tiles they cover.
    pub rocks: Vec<((i32, i32), M)>,
    /// A tile of a bridge that goes from left to right.
    pub bridge: Option<M>,
    pub gate: Option<Gate<M>>,
    /// What lies on the board and around it flies past at this speed.
    pub speed: f32,
}

/// A way on that is not there at first. Its hinge is at the origin, and it lies along -z.
pub struct Gate<M = Model> {
    pub model: M,
    pub at: Vec2,
    pub turn: f32,
    /// How far it is turned up until then.
    pub lifted: f32,
    /// The tiles that it leads over.
    pub covers: Rect,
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
    pub drift: Drift,
    pub critters: Option<Critters>,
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
        make::woods_texture(),
        make::planet_texture(),
        make::planks_texture(),
        make::flagstone_texture(),
        make::basalt_texture(),
        make::plates_texture(),
        make::passing_ground_texture(),
        make::desk_texture(),
        make::carpet_texture(),
        make::quilt_texture(),
        make::concrete_texture(),
        make::tread_texture(),
        make::circuit_texture(),
    ]
}

pub(super) const HERE: Transform = Transform::IDENTITY;

pub(super) fn solo(mesh: Mesh, skin: Skin) -> RawModel {
    Model { parts: vec![Part { mesh, skin, at: HERE, motion: None }], lights: vec![] }
}
pub(super) fn painted(shape: Shape) -> RawModel {
    solo(shape.finish(), Skin::Painted)
}
impl RawModel {
    pub(super) fn moving(mut self, motion: Motion) -> Self {
        self.parts[0].motion = Some(motion);
        self
    }
    /// Larger or smaller, with everything that hangs on it.
    pub(super) fn sized(mut self, by: Vec3) -> Self {
        self.parts[0].at.scale *= by;
        self
    }
    pub(super) fn raised(mut self, y: f32) -> Self {
        self.parts[0].at.translation.y = y;
        self
    }
    pub(super) fn and(mut self, mesh: Mesh, skin: Skin, at: Transform, motion: Option<Motion>) -> Self {
        self.parts.push(Part { mesh, skin, at, motion });
        self
    }
    pub(super) fn shining(mut self, at: Vec3, colour: Vec3, strength: f32, reach: f32) -> Self {
        self.lights.push(Shine { at, colour, strength, reach });
        self
    }
}

pub(super) fn prop(shape: Shape, high: f32, wide: f32, share: f32) -> Prop<RawModel> {
    Prop { model: painted(shape), high, wide, share }
}

pub(super) fn rubble(skins: &[usize], flat: f32) -> Rubble<Skin> {
    Rubble { skins: skins.iter().map(|i| Skin::Plain(*i)).collect(), flat }
}

pub(super) fn dry(texture: usize, tint: Vec3) -> Ground<usize> {
    Ground { texture: Some(texture), tint, shine: 0.5, params: Vec4::ZERO, look: Vec4::ZERO }
}

pub(super) fn scenery(border: Vec<Shape>) -> Scenery<RawModel> {
    Scenery {
        border: border.into_iter().map(painted).collect(),
        wall: vec![],
        pieces: vec![],
        gap: 0.22,
        carpet: [vec![], vec![]],
        props: vec![],
        fullness: 0.5,
        passing: vec![],
        lamp: None,
        back: vec![],
        drop: 0.012,
        land: None,
        fit: None,
        stock: vec![],
    }
}

pub(super) const fn rgb(r: f32, g: f32, b: f32) -> Vec3 {
    Vec3::new(r, g, b)
}

pub(super) fn day(air: &Air) -> Image {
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
        Level::Woods => woods(),
        Level::Graveyard => graveyard(),
        Level::Planet => planet(),
        Level::PlanetCoop => landing(),
        // The other stages come after all levels. See `further`.
        Level::PirateCoop => pirates::beach(),
        Level::DragonCoop => castle::yard(),
        Level::TrainCoop => train::cars(),
        Level::ValleyCoop => valley::clearing(),
        Level::ToyCoop => toys::desk(),
        Level::FactoryCoop => factory::bay(),
        Level::TempleCoop => sunken::first(),
        Level::SkyCoop => skyport::first(),
        Level::CarnivalCoop => fairground::first(),
        // Whatever these have around them depends on the size of the board.
        Level::Cove => pirates::arena(),
        Level::Keep => castle::arena(),
        Level::Express => train::arena(),
        Level::Valley => valley::arena(),
        Level::Toys => toys::arena(),
        Level::Works => factory::arena(),
        Level::Sunken => sunken::arena(),
        Level::Harbor => skyport::arena(),
        Level::Carnival => fairground::arena(),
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
        .shining(Vec3::Y * 0.46, rgb(0.08, 0.60, 1.0), 900.0, 2.7)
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
        drift: Drift::Nothing,
        critters: None,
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
        blocks: [0, 1, 2].map(|i| painted(m::bush(i)).moving(Motion::Sway(0.042))),
        barriers: [0, 1, 2].map(|i| painted(m::stump(i))),
        hammered: painted(m::logs()),
        facing: Facing::Any,
        rubble: [rubble(&[0], 0.12), rubble(&[1], 0.12), rubble(&[2], 0.12), rubble(&[3], 0.6), rubble(&[3], 0.8)],
        floor: dry(1, Vec3::ONE),
        ground: dry(1, rgb(0.62, 0.72, 0.55)),
        sky: day(&air),
        air,
        drift: Drift::Leaves,
        critters: Some(Critters::Glowbugs),
        scenery: Some(around),
    }
}

/// Where the sun never gets to the ground, not even by day. Hardly anything there has a light of its own.
fn woods() -> Draft {
    // Only seen in part: the usual time here is midnight.
    let air = Air {
        sun: Vec3::new(-5.0, 9.0, 3.0),
        sunlight: rgb(0.80, 0.90, 0.92),
        lux: 220.0,
        above: rgb(0.40, 0.50, 0.56),
        around: rgb(0.34, 0.42, 0.40),
        below: rgb(0.06, 0.06, 0.035),
        strength: 50.0,
        smoke: rgb(0.20, 0.23, 0.23),
        exposure: 0.95,
        saturation: 0.86,
        vignette: 0.60,
    };
    let mut around = scenery(vec![w::wall(0), w::wall(1), w::wall(2)]);
    around.gap = 0.20;
    around.carpet = [false, true].map(|light| (0..4).map(|k| painted(w::litter(k, light))).collect());
    around.fullness = 0.74;
    let glowing = painted(w::mushrooms(false)).and(w::mushrooms(true).finish(), Skin::Glimmer, HERE, None);
    around.props = vec![
        prop(w::old_tree(0), 3.0, 0.95, 3.4),
        prop(w::old_tree(1), 3.4, 0.95, 3.4),
        prop(w::old_tree(2), 3.8, 0.95, 2.4),
        prop(m::dead_tree(), 1.9, 0.6, 1.4),
        prop(w::thicket(0), 0.8, 0.5, 2.0),
        prop(w::thicket(1), 0.8, 0.5, 1.4),
        prop(m::undergrowth(3), 0.35, 0.4, 3.0),
        prop(m::pebbles(Paint::Tomb, 2), 0.12, 0.35, 1.0),
        prop(w::grave(0), 0.6, 0.40, 0.9),
        prop(w::grave(1), 0.6, 0.40, 0.7),
        Prop { model: glowing, high: 0.25, wide: 0.3, share: 0.8 },
    ];
    let tree = |k| painted(w::trunk(k)).and(w::canopy(k).finish(), Skin::Canopy, HERE, Some(Motion::Sway(0.010)));
    Theme {
        blocks: [0, 1, 2].map(|i| painted(w::thicket(i)).moving(Motion::Sway(0.030))),
        barriers: [0, 1, 2].map(tree),
        hammered: painted(w::stakes()),
        facing: Facing::Any,
        rubble: [rubble(&[14, 16], 0.12), rubble(&[15, 16], 0.12), rubble(&[14, 16], 0.12), rubble(&[3, 16], 0.5), rubble(&[16], 0.8)],
        floor: dry(6, Vec3::ONE),
        ground: dry(6, rgb(0.62, 0.66, 0.60)),
        sky: day(&air),
        air,
        drift: Drift::Leaves,
        critters: None,
        scenery: Some(around),
    }
}

/// Nobody has been buried here for a long time, and not everybody stays that way.
fn graveyard() -> Draft {
    // Only seen in part: the usual time here is night.
    let air = Air {
        sun: MOON,
        sunlight: rgb(0.62, 0.78, 1.0),
        lux: 160.0,
        above: rgb(0.20, 0.28, 0.46),
        around: rgb(0.22, 0.28, 0.34),
        below: rgb(0.05, 0.06, 0.05),
        strength: 42.0,
        smoke: rgb(0.06, 0.075, 0.085),
        exposure: 1.0,
        saturation: 0.88,
        vignette: 0.55,
    };
    let mut around = scenery(vec![g::fence(0), g::fence(1), g::fence(0), g::fence(2)]);
    around.gap = 0.18;
    around.carpet = [false, true].map(|light| (0..4).map(|k| painted(g::turf(k, light))).collect());
    around.fullness = 0.66;
    let pumpkin = painted(g::pumpkin(false)).and(g::pumpkin(true).finish(), Skin::Ember, HERE, None).shining(Vec3::new(0.0, 0.25, 0.45), rgb(1.0, 0.42, 0.08), 900.0, 1.8);
    around.props = vec![
        prop(g::gravestone(0), 0.8, 0.42, 3.0),
        prop(g::gravestone(1), 0.8, 0.42, 2.6),
        prop(g::gravestone(2), 0.9, 0.42, 1.6),
        prop(w::grave(0), 0.6, 0.40, 1.4),
        prop(w::grave(1), 0.6, 0.40, 1.4),
        prop(m::dead_tree(), 1.9, 0.6, 3.0),
        prop(w::old_tree(0), 3.0, 0.95, 0.8),
        prop(w::thicket(1), 0.8, 0.5, 0.8),
        prop(m::pebbles(Paint::Tomb, 1), 0.12, 0.35, 1.0),
        Prop { model: pumpkin, high: 0.4, wide: 0.3, share: 0.7 },
    ];
    let lamp = painted(m::iron_lantern()).and(m::lamp_light().finish(), Skin::Lamp, HERE, None);
    around.lamp = Some(Lamp { model: lamp, at: 1.04, colour: rgb(0.86, 0.80, 0.42), strength: 11_000.0, flame: false });
    Theme {
        blocks: [0, 1, 2].map(|i| painted(g::gravestone(i))),
        // All alike, or it could not be told which of so many stones will break.
        barriers: [0; 3].map(|i| painted(g::crypt(i))),
        hammered: painted(g::coffin()),
        facing: Facing::Viewer,
        rubble: [rubble(&[8, 12], 0.6), rubble(&[8, 12], 0.6), rubble(&[8, 12], 0.6), rubble(&[3, 16], 0.3), rubble(&[8], 0.8)],
        floor: dry(6, rgb(0.80, 0.92, 0.88)),
        ground: dry(6, rgb(0.52, 0.62, 0.60)),
        sky: make::night_sky(MOON.normalize()),
        air,
        drift: Drift::Leaves,
        critters: None,
        scenery: Some(around),
    }
}

/// Far away, where the light is strange and something lays eggs.
fn planet() -> Draft {
    let air = Air {
        sun: Vec3::new(-7.0, 7.5, 2.5),
        sunlight: rgb(0.92, 0.76, 1.0),
        lux: 560.0,
        above: rgb(0.44, 0.34, 0.86),
        around: rgb(0.26, 0.54, 0.58),
        below: rgb(0.10, 0.06, 0.15),
        strength: 88.0,
        smoke: rgb(0.24, 0.20, 0.31),
        exposure: 1.0,
        saturation: 1.05,
        vignette: 0.50,
    };
    let glow = rgb(0.10, 0.85, 0.62);
    let growth = |i| painted(p::growth(i)).and(p::growth_light(i).finish(), Skin::Glimmer, HERE, None);
    let spire = |i| painted(p::spire(i)).and(p::spire_light(i).finish(), Skin::Glimmer, HERE, None).shining(Vec3::new(0.0, 0.85, 0.35), glow, 450.0, 1.8);
    let stalk = |i| painted(p::stalk(i)).and(p::stalk_light(i).finish(), Skin::Glimmer, HERE, None).moving(Motion::Sway(0.016));
    let mut around = scenery(vec![p::edge(0), p::edge(1), p::edge(2)]);
    around.gap = 0.20;
    around.carpet = [false, true].map(|light| (0..4).map(|k| painted(p::feelers(k, light))).collect());
    around.fullness = 0.58;
    let wild = |model, high, wide, share| Prop { model, high, wide, share };
    around.props = vec![
        wild(growth(0), 0.9, 0.45, 0.9),
        wild(growth(1), 0.8, 0.45, 0.6),
        wild(growth(2), 0.7, 0.45, 0.9),
        wild(stalk(0), 1.6, 0.6, 2.4),
        wild(stalk(1), 2.0, 0.6, 2.0),
        wild(spire(1), 1.05, 0.45, 0.8),
        prop(p::ribs(), 0.75, 0.65, 0.8),
        prop(m::pebbles(Paint::Plum, 0), 0.12, 0.35, 2.0),
        prop(m::pebbles(Paint::Coal, 1), 0.12, 0.35, 1.5),
    ];
    let lamp = painted(p::beacon()).and(p::beacon_light().finish(), Skin::Glimmer, HERE, None);
    around.lamp = Some(Lamp { model: lamp, at: 0.98, colour: rgb(0.22, 0.95, 0.75), strength: 13_000.0, flame: false });
    Theme {
        blocks: [0, 1, 2].map(growth),
        barriers: bulwarks::monolith().map(|m| m.shining(Vec3::new(0.0, 0.95, 0.0), glow, 450.0, 1.8)),
        hammered: painted(p::supplies()),
        facing: Facing::Viewer,
        rubble: [rubble(&[17], 0.7), rubble(&[18], 0.4), rubble(&[19], 0.5), rubble(&[13, 4], 0.3), rubble(&[20], 0.7)],
        floor: dry(7, Vec3::ONE),
        ground: dry(7, rgb(0.60, 0.58, 0.68)),
        sky: day(&air),
        air,
        drift: Drift::Spores,
        critters: None,
        scenery: Some(around),
    }
}

/// Looks that no level has at its beginning, after those of [`Level::ALL`]. The last one is that of a feast.
pub fn further() -> Vec<Draft> {
    [cave(), lair()].into_iter().chain(pirates::drafts()).chain(castle::drafts()).chain(train::drafts()).chain(valley::drafts()).chain(toys::drafts()).chain(factory::drafts()).chain(sunken::drafts()).chain(skyport::drafts()).chain(fairground::drafts()).chain([banquet::draft()]).collect()
}
/// How many looks there are of the stages after the first one, before those of a level.
fn looks_before(level: Level) -> usize {
    Level::ALL.into_iter().take_while(|l| *l != level).map(|l| usize::from(l.stages().max(1)) - 1).sum()
}
/// Which of all looks a round has now.
pub fn look_of(rules: &boomboom_rules::World) -> usize {
    if rules.feast.is_some() {
        return Level::ALL.len() + Level::ALL.into_iter().map(|l| usize::from(l.stages().max(1)) - 1).sum::<usize>();
    }
    match rules.coop.as_ref().map_or(0, |c| usize::from(c.stage)) {
        0 => rules.level as usize,
        stage => Level::ALL.len() + looks_before(rules.level) + stage - 1,
    }
}

/// What has to be in the picture on a stage that is seen all at once, in tiles from the lower left corner of its board.
/// Everything else is followed by the camera.
pub fn overview(level: Level, stage: u8) -> Option<Rect> {
    match level {
        Level::PirateCoop => pirates::overview(stage),
        Level::DragonCoop => castle::overview(stage),
        Level::TrainCoop => train::overview(stage),
        Level::ValleyCoop => valley::overview(stage),
        Level::ToyCoop => toys::overview(stage),
        Level::FactoryCoop => factory::overview(stage),
        Level::TempleCoop => sunken::overview(stage),
        Level::SkyCoop => skyport::overview(stage),
        Level::CarnivalCoop => fairground::overview(stage),
        _ => e::overview(stage),
    }
}

pub(super) fn placed(model: RawModel, at: Vec2, clear: f32) -> Placed<RawModel> {
    Placed { model, at, turn: 0.0, size: 1.0, clear, opens: None }
}
const GLOW: Vec3 = rgb(0.10, 0.85, 0.62);

/// The way into the mountain, or out of it.
fn mouth() -> RawModel {
    painted(e::mouth())
        .and(e::mouth_light().finish(), Skin::Glimmer, HERE, None)
        .and(e::mouth_crystals().finish(), Skin::Crystal, HERE, None)
        .shining(Vec3::new(0.0, 1.1, 0.9), GLOW, 5_000.0, 5.0)
}

/// The same planet, where a ship from Earth has just landed. The sun is on the other side, or its shadow would be on
/// the board.
fn landing() -> Draft {
    let mut own = planet();
    own.air.sun = Vec3::new(6.5, 8.0, 4.5);
    own.sky = day(&own.air);
    let around = own.scenery.as_mut().expect("it has some");
    // Between the ship and the board there is not much room.
    around.fullness = 0.50;
    // Here one can see through the crystals.
    let crystals = || {
        let small = p::growth_light(0).all_in(Paint::Beryl);
        painted(p::crystal_bed()).and(p::crystals().finish(), Skin::Crystal, HERE, None).and(small.finish(), Skin::Crystal, HERE, None)
    };
    own.blocks[0] = crystals().shining(Vec3::new(0.0, 0.50, 0.40), rgb(0.62, 0.22, 1.0), 800.0, 1.7);
    around.props[0].model = crystals();
    around.border[1] = painted(p::jags(1)).and(p::edge_crystals().finish(), Skin::Crystal, HERE, None);
    let ship = painted(e::ship())
        .and(e::ship_light().finish(), Skin::Lamp, HERE, None)
        .and(e::ship_warning().finish(), Skin::Warning, HERE, None)
        .shining(Vec3::new(0.5, 7.6, 2.3), rgb(1.0, 0.66, 0.30), 26_000.0, 7.0)
        .shining(Vec3::new(0.6, 1.9, 4.3), rgb(1.0, 0.72, 0.40), 9_000.0, 5.0);
    let soot = solo(make::ground(Vec2::splat(7.6), 15.2), Skin::Scorch).raised(0.006);
    around.pieces = vec![
        Placed { size: 1.12, opens: Some(Rect::new(0.0, 0.0, 4.0, 5.0)), ..placed(ship, Vec2::new(-0.75, 7.75), 4.0) },
        placed(soot, Vec2::new(-0.75, 7.0), 0.0),
        placed(painted(e::tanks()), Vec2::new(-2.6, 2.2), 0.9),
        Placed { size: 1.25, turn: 0.4, ..placed(painted(e::dish()), Vec2::new(-4.6, 0.9), 0.9) },
        Placed { size: 0.9, turn: 0.3, ..placed(painted(p::supplies()), Vec2::new(-1.7, 0.7), 0.6) },
        Placed { size: 0.75, turn: -0.5, ..placed(painted(p::supplies()), Vec2::new(-2.7, 0.4), 0.6) },
        Placed { opens: Some(Rect::new(21.0, 21.0, 26.0, 24.0)), ..placed(mouth(), Vec2::new(23.0, 22.5), 6.2) },
        placed(painted(e::jaws()), Vec2::new(23.0, 22.5), 0.0),
    ];
    own
}

/// Where no daylight gets to. Whatever can be seen is seen by the light of what grows there.
fn underground(sunlight: Vec3) -> Air {
    Air {
        // Only so much from above that shapes can be told.
        sun: Vec3::new(3.0, 9.0, 3.5),
        sunlight,
        lux: 190.0,
        above: rgb(0.26, 0.30, 0.52),
        around: rgb(0.20, 0.34, 0.40),
        below: rgb(0.06, 0.05, 0.10),
        strength: 46.0,
        smoke: rgb(0.10, 0.11, 0.16),
        exposure: 1.12,
        saturation: 1.10,
        vignette: 0.72,
    }
}

/// Inside of the mountain, on the way down.
fn cave() -> Draft {
    let air = underground(rgb(0.60, 0.78, 1.0));
    let growth = |i| painted(e::cave_growth(i)).and(e::cave_growth_light(i).finish(), Skin::Glimmer, HERE, None);
    let crystals = painted(e::cave_growth(2)).and(e::cave_crystals().finish(), Skin::Crystal, HERE, None).shining(Vec3::new(0.0, 0.45, 0.42), rgb(1.0, 0.50, 0.10), 800.0, 1.7);
    let mut around = scenery(vec![e::rim(0), e::rim(1), e::rim(2)]);
    around.gap = 0.18;
    around.wall = (0..6).map(|k| painted(e::wall(k)).and(e::wall_light(k).finish(), if e::has_crystals(k) { Skin::Crystal } else { Skin::Glimmer }, HERE, None)).collect();
    around.carpet = [false, true].map(|light| (0..4).map(|k| painted(e::litter(k, light))).collect());
    around.fullness = 0.92;
    around.props = vec![
        prop(e::crag(0), 1.6, 0.85, 2.0),
        prop(e::crag(1), 1.6, 0.85, 2.0),
        prop(e::rim(0), 0.3, 0.5, 1.2),
        prop(e::rim(1), 0.3, 0.5, 1.2),
        prop(m::pebbles(Paint::Coal, 2), 0.12, 0.35, 0.8),
    ];
    let lamp = painted(e::geode()).and(e::geode_crystals().finish(), Skin::Crystal, HERE, None);
    around.lamp = Some(Lamp { model: lamp, at: 0.95, colour: rgb(0.20, 0.92, 0.80), strength: 21_000.0, flame: false });
    around.pieces = vec![
        Placed { turn: PI / 2.0, size: 1.35, opens: Some(Rect::new(-1.0, 2.0, 1.0, 9.0)), ..placed(mouth(), Vec2::new(-0.75, 5.0), 4.5) },
        Placed { turn: -PI / 2.0, opens: Some(Rect::new(52.0, 4.0, 54.0, 7.0)), ..placed(mouth(), Vec2::new(52.65, 5.0), 4.5) },
    ];
    Theme {
        blocks: [growth(0), growth(1), crystals],
        barriers: bulwarks::cave_stone().map(|m| m.shining(Vec3::new(0.0, 0.95, 0.30), GLOW, 520.0, 1.9)),
        hammered: painted(p::supplies()),
        facing: Facing::Viewer,
        rubble: [rubble(&[18, 9], 0.5), rubble(&[9], 0.8), rubble(&[21], 0.7), rubble(&[13, 4], 0.3), rubble(&[8], 0.8)],
        floor: dry(7, rgb(0.78, 0.84, 0.92)),
        ground: dry(7, rgb(0.16, 0.15, 0.20)),
        sky: day(&air),
        air,
        drift: Drift::Spores,
        critters: None,
        scenery: Some(around),
    }
}

/// At its end, where somebody lives who does not like visitors.
fn lair() -> Draft {
    let mut air = underground(rgb(1.0, 0.70, 0.56));
    (air.above, air.around, air.below) = (rgb(0.42, 0.26, 0.40), rgb(0.44, 0.22, 0.22), rgb(0.12, 0.05, 0.05));
    let heat = rgb(1.0, 0.36, 0.08);
    let growth = |i| painted(e::lair_growth(i)).and(e::lair_growth_light(i).finish(), if i == 1 { Skin::Ooze } else { Skin::Glimmer }, HERE, None);
    let mut around = scenery(vec![e::rim(0), e::rim(1), e::rim(2)]);
    around.gap = 0.18;
    let on_wall = |k| {
        let shape = e::wall_light(k);
        if e::has_crystals(k) { (shape.all_in(Paint::Garnet).finish(), Skin::Crystal) } else { (shape.finish(), Skin::Warning) }
    };
    around.wall = (0..6).map(|k| (k, on_wall(k))).map(|(k, (mesh, skin))| painted(e::wall(k)).and(mesh, skin, HERE, None)).collect();
    around.carpet = [false, true].map(|light| (0..4).map(|k| painted(e::litter(k, light))).collect());
    around.fullness = 0.90;
    around.props = vec![
        prop(e::crag(0), 1.6, 0.85, 2.0),
        prop(e::crag(1), 1.6, 0.85, 2.0),
        prop(e::rim(2), 0.3, 0.5, 1.0),
        prop(super::ideas::egg(), 0.75, 0.42, 1.0),
        prop(e::lair_growth(0), 0.7, 0.46, 0.9),
        prop(p::ribs(), 0.75, 0.65, 0.5),
    ];
    let lamp = painted(e::geode()).and(e::geode_crystals().all_in(Paint::Garnet).finish(), Skin::Crystal, HERE, None);
    around.lamp = Some(Lamp { model: lamp, at: 0.95, colour: rgb(1.0, 0.34, 0.10), strength: 24_000.0, flame: false });
    let pool = || painted(e::pool_edge()).and(e::pool_light().finish(), Skin::Ooze, HERE, None).shining(Vec3::Y * 0.8, rgb(0.45, 1.0, 0.12), 3_500.0, 4.0);
    around.pieces = vec![Placed { size: 1.45, opens: Some(Rect::new(5.0, 16.0, 10.0, 18.0)), ..placed(mouth(), Vec2::new(7.0, 16.75), 7.0) }];
    for (side, x) in [(1.0, -1.35), (-1.0, 15.35)] {
        for y in [1.5, 6.0, 10.5] {
            around.pieces.push(placed(painted(e::great_rib(side)), Vec2::new(x, y), 1.0));
        }
        for (off, y, size) in [(1.2, 3.8, 1.7), (1.6, 8.4, 1.4)] {
            around.pieces.push(Placed { size, ..placed(pool(), Vec2::new(x - side * off * 0.6, y), size * 0.62) });
        }
    }
    Theme {
        blocks: [0, 1, 2].map(growth),
        barriers: bulwarks::lair_stone().map(|m| m.shining(Vec3::new(0.0, 0.95, 0.30), heat, 480.0, 1.9)),
        hammered: painted(p::supplies()),
        facing: Facing::Viewer,
        rubble: [rubble(&[22], 0.4), rubble(&[15, 16], 0.5), rubble(&[22], 0.6), rubble(&[13, 4], 0.3), rubble(&[20], 0.7)],
        floor: dry(7, rgb(1.0, 0.74, 0.70)),
        ground: dry(7, rgb(0.20, 0.13, 0.13)),
        sky: day(&air),
        air,
        drift: Drift::Spores,
        critters: None,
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
    let pyramid = |i| painted(m::pyramid(i)).and(m::doorway().finish(), Skin::Ember, HERE, None).shining(Vec3::new(0.0, 0.16, 0.56), rgb(1.0, 0.40, 0.10), 260.0, 1.8);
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
        drift: Drift::Sand,
        critters: None,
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
        drift: Drift::Dust,
        critters: None,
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
        drift: Drift::Nothing,
        critters: None,
        scenery: Some(around),
    }
}

/// What a hammer makes of a fir. Its bulbs are far too many for a light each, so a few stand for all.
fn christmas_tree() -> RawModel {
    let mut tree = painted(m::firs(3));
    for (k, colour) in BULBS.into_iter().enumerate() {
        tree = tree.and(m::bulbs(k).finish(), Skin::Bulb(k), HERE, None).shining(m::bulb_light(k), colour, 480.0, 2.4);
    }
    tree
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
        blocks: [0, 1, 2].map(|i| painted(m::firs(i)).moving(Motion::Sway(0.022))),
        barriers: [0, 1, 2].map(ice),
        hammered: christmas_tree(),
        facing: Facing::Any,
        rubble: [rubble(&[2, 10], 0.4), rubble(&[2, 10], 0.4), rubble(&[2, 10], 0.4), rubble(&[2, 10], 0.4), rubble(&[11], 0.7)],
        floor: Ground { look: Vec4::new(3.0, 500.0, 0.0, 0.0), ..dry(5, Vec3::ONE) },
        ground: Ground { look: Vec4::new(3.0, 500.0, 0.0, 0.0), ..dry(5, rgb(0.92, 0.94, 0.98)) },
        sky: day(&air),
        air,
        drift: Drift::Snow,
        critters: Some(Critters::Faeries),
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
        .map(|k| painted(m::club_border()).and(m::light_tube().finish(), Skin::Neon(k), HERE, None).shining(Vec3::Y * 0.32, NEON[k], 420.0, 2.2))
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
        drift: Drift::Party,
        critters: None,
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
