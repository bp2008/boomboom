//! What no bomb can break. On every stage of the co-op levels that is one kind of block, and all of them are built the
//! same way, so that anybody can tell at a glance: they fill their whole tile, and are square and heavy, with a foot, a
//! frame round the top and a stud in each corner. Only what they are made of and the sign on top belong to the stage.
//! Whatever breaks is smaller, lighter, and never has such a frame.

use super::{
    Chance,
    models::{STILL, polar, v},
    shape::{Paint, Shape, lit},
    theme::{HERE, RawModel, Skin, painted},
    toys::{even, glossy, hoop, on, spun},
};
use bevy::prelude::*;
use std::f32::consts::{PI, TAU};

/// How high the top is that a sign lies on.
const TOP: f32 = 0.87;

/// What a block is made of: its walls, its frame, what is inside of the frame, and its studs.
#[derive(Clone, Copy)]
struct Stuff {
    wall: Paint,
    frame: Paint,
    panel: Paint,
    stud: Paint,
}

/// The same for all looks that the rules know.
fn always(model: impl Fn() -> RawModel) -> [RawModel; 3] {
    std::array::from_fn(|_| model())
}

fn block(stuff: Stuff, sign: &Shape) -> Shape {
    let mut s = Shape::default();
    let Stuff { wall, frame, panel, stud } = stuff;
    s.brick(v(0.0, 0.06, 0.0), v(0.485, 0.06, 0.485), 0.025, STILL, frame, (0.05, 0.62));
    s.brick(v(0.0, 0.42, 0.0), v(0.420, 0.31, 0.420), 0.010, STILL, wall, (0.05, 0.62));
    for (x, z) in [(-1.0, -1.0), (-1.0, 1.0), (1.0, -1.0), (1.0, 1.0)] {
        s.brick(v(x * 0.395, 0.42, z * 0.395), v(0.070, 0.31, 0.070), 0.015, STILL, frame, (0.05, 0.70));
        s.ball(v(x * 0.405, TOP + 0.005, z * 0.405), v(0.055, 0.045, 0.055), STILL, 7, stud, (0.1, 1.0));
    }
    // The frame, and what it goes round.
    for (x, z, along) in [(0.0, -0.405, true), (0.0, 0.405, true), (-0.405, 0.0, false), (0.405, 0.0, false)] {
        let half = if along { v(0.485, 0.070, 0.080) } else { v(0.080, 0.070, 0.325) };
        s.brick(v(x, 0.80, z), half, 0.018, STILL, frame, (0.10, 0.95));
    }
    s.brick(v(0.0, 0.775, 0.0), v(0.335, 0.070, 0.335), 0.005, STILL, panel, (0.05, 0.55));
    s.add(sign, on(0.0, TOP - 0.025, 0.0));
    s
}
/// Some strokes that glow lie on top, and once more on the side that can be seen.
fn glowing(stuff: Stuff, strokes: &[[f32; 4]], skin: Skin) -> RawModel {
    let mut light = Shape::default();
    for [x, z, x2, z2] in strokes {
        light.rod(v(*x, TOP - 0.02, *z), v(*x2, TOP - 0.02, *z2), (0.022, 0.022), 6, Paint::Bone, (0.5, 1.0));
        let on_side = |x: f32, z: f32| v(x * 0.80, 0.42 - z * 0.80, 0.422);
        light.rod(on_side(*x, *z), on_side(*x2, *z2), (0.016, 0.016), 6, Paint::Bone, (0.5, 1.0));
    }
    painted(block(stuff, &Shape::default())).and(light.finish(), skin, HERE, None)
}
/// Strokes from corner to corner of a figure, which may be closed.
fn figure(corners: &[(f32, f32)], closed: bool) -> Vec<[f32; 4]> {
    let all = corners.len();
    (0..if closed { all } else { all - 1 }).map(|k| (corners[k], corners[(k + 1) % all])).map(|(a, b)| [a.0, a.1, b.0, b.1]).collect()
}
fn round_figure(corners: usize, radius: f32, turn: f32) -> Vec<(f32, f32)> {
    (0..corners).map(|k| Vec2::from_angle(turn + k as f32 * TAU / corners as f32) * radius).map(|p| (p.x, p.y)).collect()
}

// --- The alien planet ----------------------------------------------------------------------------

const ALIEN: Stuff = Stuff { wall: Paint::Slate, frame: Paint::Tomb, panel: Paint::Carapace, stud: Paint::Tomb };

pub fn monolith() -> [RawModel; 3] {
    let mut eye = figure(&round_figure(6, 0.24, 0.0), true);
    eye.extend(figure(&[(-0.10, 0.0), (0.0, -0.10), (0.10, 0.0), (0.0, 0.10)], true));
    always(|| glowing(ALIEN, &eye, Skin::Glimmer))
}
pub fn cave_stone() -> [RawModel; 3] {
    let mut mark = figure(&[(-0.22, 0.12), (0.0, -0.22), (0.22, 0.12)], false);
    mark.extend(figure(&[(-0.12, 0.22), (0.0, 0.04), (0.12, 0.22)], false));
    always(|| glowing(ALIEN, &mark, Skin::Glimmer))
}
pub fn lair_stone() -> [RawModel; 3] {
    let stuff = Stuff { wall: Paint::Tomb, frame: Paint::Tomb, panel: Paint::Coal, stud: Paint::Bone };
    let claws: Vec<[f32; 4]> = [-0.15, 0.0, 0.15].map(|x| [x + 0.07, -0.22, x - 0.07, 0.22]).into();
    always(|| glowing(stuff, &claws, Skin::Warning))
}

// --- Skull Cove ----------------------------------------------------------------------------------

/// Cut stone with a skull on it.
pub fn skull_stone() -> [RawModel; 3] {
    let mut s = Shape::default();
    let bone = |s: &mut Shape, at: Vec3, radii: Vec3| s.ball(at, radii, STILL, 11, Paint::Bone, (0.15, 1.0));
    for turn in [0.7, -0.7] {
        let along = Quat::from_rotation_y(turn) * Vec3::X * 0.25;
        s.rod(-along + Vec3::Y * 0.03, along + Vec3::Y * 0.03, (0.030, 0.030), 8, Paint::Bone, (0.1, 0.9));
        for end in [-along, along] {
            bone(&mut s, end + v(0.0, 0.03, 0.025), Vec3::splat(0.042));
            bone(&mut s, end + v(0.0, 0.03, -0.025), Vec3::splat(0.042));
        }
    }
    bone(&mut s, v(0.0, 0.05, -0.04), v(0.17, 0.12, 0.15));
    bone(&mut s, v(0.0, 0.04, 0.12), v(0.10, 0.08, 0.08));
    for x in [-0.068, 0.068] {
        s.ball(v(x, 0.12, 0.045), v(0.045, 0.045, 0.048), STILL, 8, Paint::Hollow, (0.0, 0.5));
    }
    always(|| painted(block(Stuff { wall: Paint::Stone, frame: Paint::Stone, panel: Paint::Slate, stud: Paint::Stone }, &s)))
}
/// Black iron with brass and an anchor.
pub fn anchor_block() -> [RawModel; 3] {
    let mut s = Shape::default();
    let y = 0.045;
    s.rod(v(0.0, y, -0.20), v(0.0, y, 0.24), (0.030, 0.034), 10, Paint::Brass, (0.1, 1.0));
    s.rod(v(-0.13, y, -0.12), v(0.13, y, -0.12), (0.026, 0.026), 10, Paint::Brass, (0.1, 1.0));
    hoop(&mut s, v(0.0, y, -0.25), STILL, 0.050, 0.020, Paint::Brass);
    let arms: Vec<(Vec3, f32)> = (0..=12).map(|k| PI * (0.08 + 0.84 * k as f32 / 12.0)).map(|a| (v(a.cos() * 0.23, y, 0.02 + a.sin() * 0.22), 0.028)).collect();
    s.tube(&arms, 9, even, glossy(Paint::Brass));
    for x in [-1.0, 1.0] {
        s.spike(v(x * 0.21, y, 0.12), v(x * 0.27, y, 0.00), 0.055, Paint::Brass, (0.2, 1.0));
    }
    always(|| painted(block(Stuff { wall: Paint::Boiler, frame: Paint::Iron, panel: Paint::Boiler, stud: Paint::Brass }, &s)))
}

// --- Dragon's Keep -------------------------------------------------------------------------------

/// Like the top of a tower.
pub fn battlement() -> [RawModel; 3] {
    let mut s = Shape::default();
    for k in 0..4 {
        let turn = Quat::from_rotation_y(k as f32 * PI / 2.0);
        s.brick(turn * v(0.385, 0.12, 0.385), v(0.100, 0.13, 0.100), 0.018, STILL, Paint::Rampart, (0.10, 1.0));
        s.brick(turn * v(0.0, 0.10, 0.405), v(0.110, 0.11, 0.080), 0.018, turn, Paint::Rampart, (0.10, 0.92));
    }
    // A blue shield with a gold cross.
    s.brick(v(0.0, 0.02, 0.0), v(0.20, 0.020, 0.20), 0.01, Quat::from_rotation_y(PI / 4.0), Paint::Navy, (0.2, 0.9));
    s.brick(v(0.0, 0.045, 0.0), v(0.030, 0.010, 0.20), 0.004, STILL, Paint::Gold, (0.2, 0.9));
    s.brick(v(0.0, 0.045, 0.0), v(0.20, 0.010, 0.030), 0.004, STILL, Paint::Gold, (0.2, 0.9));
    always(|| painted(block(Stuff { wall: Paint::Rampart, frame: Paint::Rampart, panel: Paint::Slate, stud: Paint::Rampart }, &s)))
}
/// Black stone from below the mountain. It has the mark of a dragon, which glows.
pub fn dragon_stone() -> [RawModel; 3] {
    let stuff = Stuff { wall: Paint::Tomb, frame: Paint::Rampart, panel: Paint::Coal, stud: Paint::Brass };
    let mut flame = figure(&[(0.0, -0.25), (0.13, -0.06), (0.17, 0.10), (0.0, 0.24), (-0.17, 0.10), (-0.13, -0.06)], true);
    flame.extend(figure(&[(0.0, -0.06), (0.06, 0.06), (0.0, 0.14), (-0.06, 0.06)], true));
    always(|| glowing(stuff, &flame, Skin::Warning))
}

// --- Midnight Express ----------------------------------------------------------------------------

/// Riveted iron with a red wheel on it, to turn something off.
pub fn valve_block() -> [RawModel; 3] {
    let mut s = Shape::default();
    s.rod(v(0.0, 0.0, 0.0), v(0.0, 0.11, 0.0), (0.055, 0.045), 12, Paint::Brass, (0.1, 1.0));
    hoop(&mut s, v(0.0, 0.10, 0.0), STILL, 0.215, 0.034, Paint::ToyRed);
    for k in 0..5 {
        let a = k as f32 * TAU / 5.0 + 0.3;
        s.rod(v(0.0, 0.10, 0.0), polar(a, 0.215, 0.10), (0.024, 0.024), 7, Paint::ToyRed, (0.1, 1.0));
    }
    always(|| painted(block(IRON, &s)))
}
const IRON: Stuff = Stuff { wall: Paint::Boiler, frame: Paint::Iron, panel: Paint::Boiler, stud: Paint::Brass };

/// Where the air inside of the car comes from.
pub fn vent() -> [RawModel; 3] {
    let mut s = Shape::default();
    for k in 0..5 {
        s.brick(v(0.0, 0.03, -0.24 + 0.12 * k as f32), v(0.29, 0.010, 0.055), 0.004, Quat::from_rotation_x(0.55), Paint::Iron, (0.2, 1.0));
    }
    always(|| painted(block(Stuff { panel: Paint::Hollow, ..IRON }, &s)))
}

// --- The lost valley -----------------------------------------------------------------------------

/// Whose shell turned to stone long ago.
fn ammonite(paint: Paint) -> Shape {
    let mut s = Shape::default();
    let coil: Vec<(Vec3, f32)> = (0..=54).map(|k| k as f32 / 54.0).map(|t| (polar(t * TAU * 2.4, 0.03 + 0.21 * t, 0.03), 0.012 + 0.052 * t)).collect();
    s.tube(&coil, 9, |_, t| 1.0 + 0.10 * (t * 150.0).sin(), move |_, _, _, n| (paint, lit(0.0, 1.0, n)));
    s
}
fn with_fossil(wall: Paint, panel: Paint, moss: bool) -> [RawModel; 3] {
    let mut s = ammonite(Paint::Bone);
    let mut c = Chance::new(9100);
    for (x, z) in [(-0.33, -0.36), (0.30, -0.42), (0.42, 0.18), (-0.40, 0.30)].into_iter().filter(|_| moss) {
        for _ in 0..3 {
            s.ball(v(x + c.range(-0.05, 0.05), 0.03, z + c.range(-0.05, 0.05)), v(c.range(0.05, 0.09), 0.022, c.range(0.05, 0.09)), STILL, 7, Paint::Moss, (0.1, 1.0));
        }
    }
    always(|| painted(block(Stuff { wall, frame: wall, panel, stud: wall }, &s)))
}
pub fn mossy_fossil() -> [RawModel; 3] {
    with_fossil(Paint::Stone, Paint::Slate, true)
}
pub fn red_fossil() -> [RawModel; 3] {
    with_fossil(Paint::Rampart, Paint::Slate, false)
}
/// With the foot of a tyrant.
pub fn track_stone() -> [RawModel; 3] {
    let stuff = Stuff { wall: Paint::Tomb, frame: Paint::Rampart, panel: Paint::Coal, stud: Paint::Rampart };
    let foot = [[0.0, 0.20, 0.0, -0.24], [0.0, 0.12, 0.19, -0.13], [0.0, 0.12, -0.19, -0.13]];
    always(|| glowing(stuff, &foot, Skin::Warning))
}

// --- The toy room --------------------------------------------------------------------------------

/// From a box of metal parts, held together by a nut. Nothing in the room is as heavy.
fn girders(colour: Paint) -> [RawModel; 3] {
    let mut s = Shape::default();
    for turn in [PI / 4.0, -PI / 4.0] {
        s.brick(v(0.0, 0.015, 0.0), v(0.44, 0.014, 0.055), 0.004, Quat::from_rotation_y(turn), Paint::Chrome, (0.2, 0.9));
    }
    s.turned(&[(0.0, 0.02), (0.17, 0.02), (0.17, 0.12), (0.15, 0.14), (0.0, 0.14)], 6, glossy(Paint::Chrome));
    spun(&mut s, on(0.0, 0.0, 0.0), &[(0.0, 0.14), (0.075, 0.14), (0.075, 0.18), (0.055, 0.20), (0.0, 0.20)], 14, Paint::Chrome);
    for turn in [PI / 4.0, -PI / 4.0] {
        s.brick(v(0.0, -0.44, 0.425), v(0.38, 0.045, 0.008), 0.003, Quat::from_rotation_z(turn), Paint::Chrome, (0.1, 0.8));
    }
    always(|| painted(block(Stuff { wall: Paint::Boiler, frame: colour, panel: Paint::Boiler, stud: Paint::Chrome }, &s)))
}
pub fn steel_on_the_desk() -> [RawModel; 3] {
    girders(Paint::Iron)
}
pub fn steel_on_the_carpet() -> [RawModel; 3] {
    girders(Paint::Iron)
}

// --- Robot Works ---------------------------------------------------------------------------------

/// Concrete with the yellow that says watch out all round its top.
pub fn concrete_block() -> [RawModel; 3] {
    let mut s = Shape::default();
    for side in 0..4 {
        let turn = Quat::from_rotation_y(side as f32 * PI / 2.0);
        for k in 0..4 {
            s.brick(turn * v(-0.255 + 0.17 * k as f32, 0.026, 0.405), v(0.042, 0.004, 0.080), 0.001, turn, Paint::Coal, (0.1, 0.4));
            s.brick(turn * v(-0.255 + 0.17 * k as f32, -0.045, 0.4865), v(0.042, 0.068, 0.002), 0.001, turn, Paint::Coal, (0.1, 0.4));
        }
    }
    s.turned(&[(0.0, 0.0), (0.17, 0.0), (0.17, 0.07), (0.15, 0.09), (0.0, 0.09)], 6, glossy(Paint::Iron));
    s.brick(v(0.0, 0.095, 0.0), v(0.13, 0.008, 0.020), 0.003, Quat::from_rotation_y(0.5), Paint::Hollow, (0.1, 0.6));
    always(|| painted(block(Stuff { wall: Paint::Concrete, frame: Paint::Safety, panel: Paint::Concrete, stud: Paint::Iron }, &s)))
}

// --- The sunken temple ---------------------------------------------------------------------------

/// Bronze that has turned green, with a shell of gold.
pub fn shell_block() -> [RawModel; 3] {
    let mut s = Shape::default();
    for k in 0..7 {
        let a = PI * (0.14 + 0.72 * k as f32 / 6.0);
        let end = v(a.cos() * 0.25, 0.04, 0.17 - a.sin() * 0.38);
        s.rod(v(0.0, 0.03, 0.19), end, (0.018, 0.048), 9, Paint::Gold, (0.0, 1.0));
        s.ball(end, Vec3::splat(0.049), STILL, 7, Paint::Gold, (0.1, 1.0));
    }
    s.brick(v(0.0, 0.03, 0.21), v(0.095, 0.028, 0.030), 0.01, STILL, Paint::Gold, (0.1, 1.0));
    always(|| painted(block(Stuff { wall: Paint::Verdigris, frame: Paint::Verdigris, panel: Paint::Slate, stud: Paint::Gold }, &s)))
}
/// Out of the same bronze, with waves that glow, as nothing else could be seen down there.
pub fn deep_block() -> [RawModel; 3] {
    let stuff = Stuff { wall: Paint::Verdigris, frame: Paint::Verdigris, panel: Paint::Slate, stud: Paint::Gold };
    let wave = |z: f32| figure(&[(-0.24, z + 0.05), (-0.12, z - 0.05), (0.0, z + 0.05), (0.12, z - 0.05), (0.24, z + 0.05)], false);
    let waves = [wave(-0.13), wave(0.0), wave(0.13)].concat();
    always(|| glowing(stuff, &waves, Skin::Neon(1)))
}

// --- Sky Harbor ----------------------------------------------------------------------------------

/// A stone that shows where north is.
pub fn compass_stone() -> [RawModel; 3] {
    let mut s = Shape::default();
    hoop(&mut s, v(0.0, 0.01, 0.0), STILL, 0.235, 0.020, Paint::Brass);
    for k in 0..8 {
        let (long, wide) = if k % 2 == 0 { (0.27, 0.060) } else { (0.16, 0.045) };
        let turn = Quat::from_rotation_y(k as f32 * PI / 4.0);
        let (tip, side, top) = (turn * v(0.0, 0.015, -long), turn * v(wide, 0.015, -wide), v(0.0, 0.075, 0.0));
        let other = turn * v(-wide, 0.015, -wide);
        let paint = if k == 0 { Paint::ToyRed } else { Paint::Brass };
        s.flat(&[top, side, tip], paint, 0.9);
        s.flat(&[top, tip, other], paint, 0.45);
    }
    always(|| painted(block(Stuff { wall: Paint::Rampart, frame: Paint::Stone, panel: Paint::Navy, stud: Paint::Brass }, &s)))
}
/// Belongs to what moves the ship.
pub fn gear_block() -> [RawModel; 3] {
    let mut s = Shape::default();
    for k in 0..10 {
        let a = k as f32 * TAU / 10.0;
        s.brick(polar(a, 0.235, 0.045), v(0.040, 0.035, 0.034), 0.008, Quat::from_rotation_y(-a), Paint::Brass, (0.1, 1.0));
    }
    s.turned(&[(0.075, 0.0), (0.22, 0.0), (0.22, 0.08), (0.075, 0.08), (0.075, 0.0)], 24, glossy(Paint::Brass));
    s.rod(v(0.0, 0.0, 0.0), v(0.0, 0.10, 0.0), (0.060, 0.050), 12, Paint::Iron, (0.1, 1.0));
    always(|| painted(block(IRON, &s)))
}
/// Where lightning has been before.
pub fn storm_stone() -> [RawModel; 3] {
    let stuff = Stuff { wall: Paint::Slate, frame: Paint::Rampart, panel: Paint::Coal, stud: Paint::Brass };
    let bolt = figure(&[(0.06, -0.25), (-0.13, 0.03), (0.02, 0.03), (-0.06, 0.25), (0.14, -0.05), (-0.01, -0.05)], true);
    always(|| glowing(stuff, &bolt, Skin::Neon(1)))
}

// --- The carnival --------------------------------------------------------------------------------

/// What the rides are bolted to, with a star of brass.
fn ride_foot(wall: Paint) -> [RawModel; 3] {
    let mut s = Shape::default();
    let flat = Transform::from_xyz(0.0, 0.02, 0.0).with_rotation(Quat::from_rotation_x(-PI / 2.0));
    s.add(&super::fairground::star(0.27, Paint::Gold), flat);
    s.add(&super::fairground::star(0.20, Paint::Gold), Transform::from_xyz(0.0, -0.44, 0.425));
    always(|| painted(block(Stuff { wall, frame: Paint::Iron, panel: wall, stud: Paint::Gold }, &s)))
}
pub fn red_foot() -> [RawModel; 3] {
    ride_foot(Paint::Crimson)
}
pub fn blue_foot() -> [RawModel; 3] {
    ride_foot(Paint::Navy)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn models_are_sound() {
        for sign in [ammonite(Paint::Bone), Shape::default()] {
            block(IRON, &sign).check("block");
        }
        // Making them is what fails if a figure has no corners or a tube no direction.
        for make in [
            monolith, cave_stone, lair_stone, skull_stone, anchor_block, battlement, dragon_stone, valve_block, vent, mossy_fossil, red_fossil, track_stone, steel_on_the_desk,
            steel_on_the_carpet, concrete_block, shell_block, deep_block, compass_stone, gear_block, storm_stone, red_foot, blue_foot,
        ] {
            assert!(make().iter().all(|m| m.parts[0].mesh.count_vertices() > 100));
        }
    }

    #[test]
    fn they_fill_their_tile_and_no_more() {
        let widest = [monolith(), battlement(), concrete_block(), blue_foot()].iter().map(|m| {
            let Some(bevy::mesh::VertexAttributeValues::Float32x3(all)) = m[0].parts[0].mesh.attribute(Mesh::ATTRIBUTE_POSITION) else { panic!("no places") };
            all.iter().map(|p| p[0].abs().max(p[2].abs())).fold(0.0, f32::max)
        }).fold(0.0, f32::max);
        assert!((0.48..0.5).contains(&widest), "{widest}");
    }
}
