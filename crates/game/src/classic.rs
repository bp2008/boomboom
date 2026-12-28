//! The original look: flat pixel art. What is above it is in [`crate::hud`].

use crate::{
    canvas::{Atlas, Canvas, Fonts, Rgba, WHITE, exact, rgb},
    eye::{self, Eye},
    hud,
    menu::Menu,
    round::{Dice, Round},
    settings::{Scores, Settings},
};
use bevy::prelude::*;
use std::{f32::consts::TAU, ops::Range};
use boomboom_rules::{
    Dragon,
    Act, Angel, AngelPhase, Area, BELT_MS, Bomb, CARS, Dir, DuckKind, Explosion, ExplosionKind, FALLEN_MS, Floor, GATE_WARNS_MS, Hunt, ItemKind, Level, MAX_PLAYERS, Mood, Npc, NpcKind, Morsel, Player, Pos,
    Rng, SLUG_LASTS_MS, SPELL_LASTS_MS, STORM_LASTS_MS, Shape, ShotKind, Sitter, Soars, Spray, StrikeKind, SWIMS_MS, TILE, Terrain, ThingKind, Tile,
    World as Rules, ray,
};

/// Height of what is kept free at the top for the cards of the players.
pub const BAR: f32 = 74.285_71;

/// Hair, clothes and winter hat of each player.
pub const PLAYER_COLOURS: [[Rgba; 3]; MAX_PLAYERS] = [
    [rgb(13, 13, 147), rgb(147, 13, 13), rgb(1, 100, 225)],
    [rgb(0, 0, 0), [0.5, 0.5, 0.5, 1.0], rgb(221, 0, 0)],
    [rgb(13, 103, 13), rgb(13, 177, 13), rgb(1, 215, 1)],
    [rgb(160, 30, 20), rgb(120, 20, 20), [1.0, 0.65, 0.0, 1.0]],
    // The original had only four.
    [rgb(225, 190, 0), rgb(120, 90, 0), rgb(255, 235, 60)],
    [rgb(110, 25, 160), rgb(190, 110, 235), rgb(160, 60, 220)],
    [rgb(0, 165, 175), rgb(230, 245, 245), rgb(0, 220, 230)],
    [rgb(240, 95, 170), rgb(110, 20, 70), rgb(255, 150, 205)],
];
pub const METER_COLOURS: [Rgba; MAX_PLAYERS] = [
    rgb(0, 0, 255),
    rgb(0, 0, 0),
    rgb(0, 200, 0),
    rgb(160, 30, 20),
    rgb(240, 210, 0),
    rgb(120, 20, 180),
    rgb(0, 225, 235),
    rgb(255, 120, 190),
];

/// What an imp looks like, which is no item. In white, so that it can have any colour.
const IMP: usize = 43;

pub fn item_frame(kind: ItemKind) -> usize {
    match kind {
        ItemKind::None | ItemKind::Bomb => 0,
        ItemKind::Power => 1,
        ItemKind::Foot => 2,
        ItemKind::Rollerskates => 3,
        ItemKind::Pizza => 4,
        ItemKind::Heatseeker => 5,
        ItemKind::Detonator => 6,
        ItemKind::Flamethrower => 7,
        ItemKind::HealthMedicine => 8,
        ItemKind::Hammer => 9,
        ItemKind::RandomFuse => 10,
        ItemKind::ShortFuse => 11,
        ItemKind::LineBomb => 12,
        ItemKind::DoubleHealthMedicine => 13,
        ItemKind::Disease => 14,
        ItemKind::AngelOfDeath => 15,
        ItemKind::Laser => 16,
        ItemKind::Teleporter => 17,
        ItemKind::HolyChalice => 18,
        ItemKind::AutoHammer => 19,
        ItemKind::Popsicle => 20,
        ItemKind::TwinPop => 21,
        ItemKind::SwapPortal => 24,
        ItemKind::Banana => 25,
        ItemKind::Earthquake => 28,
        ItemKind::WerewolfHead => 29,
        // 30 is that of a werewolf's dash.
        ItemKind::Stopwatch => 31,
        ItemKind::Glutton => 32,
        ItemKind::TurtleShell => 33,
        ItemKind::BombShell => 34,
        ItemKind::Mommet => 35,
        ItemKind::Firefighters => 36,
        ItemKind::Extinguisher => 37,
        ItemKind::Ghost => 38,
        ItemKind::BunkerBuster => 39,
        // 40 and 41 are the two below.
        ItemKind::Resurrection => 42,
        // 43 is an imp.
        ItemKind::HandCannon => 44,
        ItemKind::StormHammer => 45,
        ItemKind::Revolver => 46,
        ItemKind::Boomerang => 47,
        ItemKind::BubbleBlaster => 48,
        ItemKind::PuzzlePiece => 49,
        ItemKind::RailGun => 50,
        ItemKind::PowerCell => 51,
        ItemKind::Trident => 52,
        ItemKind::Grapnel => 53,
        ItemKind::MagicWand => 54,
    }
}

/// An alien's egg, which is no item, but has a picture among them.
pub const EGG_FRAME: usize = 40;
/// And that of a bomb with plates of silver around it.
const ARMOR_FRAME: usize = 41;

/// Instead of the number of a picture: there is something else.
const NOTHING: usize = usize::MAX;

/// The planet is snow in other colours, and there is less light in the cave.
fn tint(rules: &Rules) -> Rgba {
    match rules.place() {
        (Level::PlanetCoop, 1) => [0.42, 0.56, 0.68, 1.0],
        (Level::PlanetCoop, 2) => [0.72, 0.42, 0.44, 1.0],
        (Level::Planet | Level::PlanetCoop, _) => [0.66, 0.44, 0.86, 1.0],
        // Evening, night, dawn, and what fire shines on.
        (Level::PirateCoop, 1) => [1.0, 0.80, 0.62, 1.0],
        (Level::PirateCoop, 2) | (Level::TrainCoop, 1) => [0.50, 0.60, 0.86, 1.0],
        (Level::DragonCoop, 0) => [0.72, 0.70, 0.92, 1.0],
        (Level::DragonCoop, _) => [0.86, 0.52, 0.42, 1.0],
        (Level::TrainCoop, _) | (Level::ValleyCoop, 1) => [1.0, 0.86, 0.72, 1.0],
        (Level::ValleyCoop, 2) => [0.90, 0.60, 0.52, 1.0],
        (Level::ToyCoop, 0) => [0.92, 0.74, 0.62, 1.0],
        (Level::ToyCoop, 1) => [0.70, 0.86, 1.0, 1.0],
        (Level::ToyCoop, _) => [0.80, 0.66, 0.92, 1.0],
        (Level::FactoryCoop, 2) => [0.80, 0.56, 0.52, 1.0],
        (Level::FactoryCoop, _) => [0.62, 0.72, 0.84, 1.0],
        (Level::TempleCoop, 0) => [0.52, 0.86, 0.80, 1.0],
        (Level::TempleCoop, 1) => [0.36, 0.60, 0.76, 1.0],
        (Level::TempleCoop, _) => [0.24, 0.30, 0.52, 1.0],
        (Level::SkyCoop, 0) => [1.0, 0.98, 0.88, 1.0],
        (Level::SkyCoop, 1) => [0.52, 0.56, 0.74, 1.0],
        (Level::SkyCoop, _) => [0.92, 0.76, 0.80, 1.0],
        (Level::CarnivalCoop, 0) => [0.62, 0.60, 0.86, 1.0],
        (Level::CarnivalCoop, 1) => [0.80, 0.62, 0.66, 1.0],
        (Level::CarnivalCoop, _) => [1.0, 0.82, 0.62, 1.0],
        _ => WHITE,
    }
}

/// Draws in tiles instead of pixels.
struct Board<'a> {
    canvas: &'a mut Canvas,
    atlas: &'a Atlas,
    corner: Vec2,
    tile: Vec2,
}

impl Board<'_> {
    fn draw(&mut self, name: &str, frame: usize, x: f32, y: f32, colour: Rgba) {
        self.draw_turned(name, frame, x, y, 0.0, colour);
    }
    fn draw_turned(&mut self, name: &str, frame: usize, x: f32, y: f32, turn: f32, colour: Rgba) {
        let at = self.corner + Vec2::new(x, y) * self.tile;
        self.canvas.draw_turned(self.atlas.frame(name, frame), at.x, at.y, self.tile.x, self.tile.y, turn, colour);
    }

    fn squares(&mut self, rules: &Rules, columns: Range<i32>, rows: Range<i32>) {
        // There are no pictures of the woods, the graveyard, the alien planet and what is further away. The planet is snow in other colours, and so is the bottom of the sea.
        const LEVELS: [&str; Level::ALL.len()] =
            ["World0", "World1", "World2", "World3", "World4", "World5", "World6", "World0", "World2", "World5", "World5", "World1", "World3", "World2", "World0", "World4", "World3", "World5", "World0", "World1",
             "World5", "World5", "World1", "World3", "World2", "World0", "World4", "World3", "World5"];
        let level = LEVELS[rules.level as usize];
        let tint = tint(rules);
        // 0, 1, 2, 1 and round again.
        let sway = |ms: i64| [0, 1, 2, 1][(rules.now / ms % 4) as usize];
        for (pos, square) in rules.squares().filter(|(pos, square)| columns.contains(&pos.x) && rows.contains(&pos.y) && !square.is_outside) {
            let (x, y) = (pos.x as f32, pos.y as f32);
            if matches!(square.terrain, Terrain::Deep | Terrain::Bridge) {
                self.crossing(rules, pos, square.terrain == Terrain::Bridge);
            }
            let frame = match square.tile {
                _ if square.terrain == Terrain::Deep => continue,
                Tile::Empty if square.terrain == Terrain::Bridge => NOTHING,
                Tile::Empty => 1,
                Tile::Hammered => 2,
                Tile::Block => 6 + square.block_look as usize,
                Tile::Barrier => {
                    3 + match rules.level {
                        Level::Desert => sway(125),
                        Level::Temple => sway(375),
                        Level::Wasteland | Level::BoomBoom => square.barrier_look as usize,
                        Level::Forest | Level::Retro | Level::Snow | Level::Woods | Level::Graveyard | Level::Planet | Level::PlanetCoop => (rules.now / 125 % 2) as usize,
                        // All the places of the co-op levels.
                        _ => sway(375),
                    }
                }
            };
            if frame != NOTHING {
                self.draw(level, frame, x, y, tint);
            }
            if square.has_eyes {
                for side in [0.34, 0.56] {
                    let at = self.corner + Vec2::new(x + side, y + 0.5) * self.tile;
                    self.canvas.fill(at.x, at.y, self.tile.x * 0.1, self.tile.y * 0.1, [0.9, 0.1, 0.05, 1.0]);
                }
            }
            let mut spot = |low: f32, size: f32, colour: Rgba| {
                let at = self.corner + Vec2::new(x + 0.5 - size / 2.0, y + low) * self.tile;
                let area = Rect::from_corners(at, at + size * self.tile);
                self.canvas.fill_round(area, size * self.tile.min_element() * 0.45, colour);
            };
            match square.floor {
                Floor::Whole => {}
                Floor::Cracked => (0..4).for_each(|k| spot(0.12 + 0.2 * k as f32, 0.14 + 0.04 * (k % 2) as f32, [0.0, 0.0, 0.0, 0.7])),
                Floor::Hole => {
                    spot(0.04, 0.92, [0.16, 0.10, 0.06, 1.0]);
                    spot(0.06, 0.80, [0.0, 0.0, 0.0, 1.0]);
                }
            }
            match square.morsel {
                Some(Morsel::Candy) => spot(0.42, 0.16, [1.0, 0.85, 0.6, 1.0]),
                Some(Morsel::Chili) => spot(0.30, 0.40, [1.0, 0.85, 0.6, 1.0]),
                None => {}
            }
            if square.tile == Tile::Empty && square.banana_peel {
                self.draw("BananaPeel", 0, x, y, WHITE);
            }
            if square.item.kind != ItemKind::None {
                self.draw("Items", item_frame(square.item.kind), x, y, WHITE);
            }
        }
    }

    /// The board of a feast, which looks the same on every level: so dark that nobody can miss anything to eat.
    fn feast_squares(&mut self, rules: &Rules) {
        for (pos, square) in rules.squares().filter(|(_, square)| !square.is_outside) {
            let middle = Vec2::new(pos.x as f32, pos.y as f32) + 0.5;
            let mut layer = |half: f32, round: f32, colour: Rgba| self.slab(Rect::from_center_half_size(middle, Vec2::splat(half)), round, colour);
            layer(0.5, 0.0, if (pos.x + pos.y) % 2 == 0 { rgb(13, 14, 28) } else { rgb(17, 18, 36) });
            if square.tile == Tile::Barrier {
                layer(0.46, 0.16, rgb(52, 104, 255));
                layer(0.40, 0.11, rgb(20, 24, 62));
            }
            match square.morsel {
                Some(Morsel::Candy) => layer(0.10, 0.10, rgb(255, 224, 170)),
                Some(Morsel::Chili) => layer(0.23, 0.23, rgb(255, 224, 170)),
                None => {}
            }
        }
    }

    /// A tile of water, lava, or whatever else there is no walking on, and what leads over it.
    fn crossing(&mut self, rules: &Rules, pos: Pos, is_bridge: bool) {
        let place = rules.place();
        let time = rules.now as f32 / 1000.0;
        let (deep, light) = match place {
            (Level::DragonCoop, 1..) | (Level::ValleyCoop, 2) => (rgb(196, 50, 8), rgb(255, 176, 40)),
            (Level::TrainCoop, _) => (rgb(40, 34, 32), rgb(74, 62, 56)),
            (Level::ValleyCoop, _) => (rgb(16, 74, 70), rgb(90, 170, 150)),
            // Nothing at all below the desk, and milk.
            (Level::ToyCoop, 0) => (rgb(12, 12, 22), rgb(20, 20, 34)),
            (Level::ToyCoop, _) => (rgb(226, 222, 208), rgb(255, 254, 246)),
            (Level::FactoryCoop, _) => (rgb(214, 74, 14), rgb(255, 206, 80)),
            // Clouds, far below.
            (Level::SkyCoop, 0) => (rgb(120, 172, 220), rgb(214, 232, 248)),
            (Level::SkyCoop, _) => (rgb(26, 30, 48), rgb(48, 54, 78)),
            _ => (rgb(14, 58, 92), rgb(60, 142, 170)),
        };
        let from = Vec2::new(pos.x as f32, pos.y as f32);
        self.slab(Rect::from_corners(from, from + 1.0), 0.0, deep);
        // The ground below a train goes past.
        let flow = if place.0 == Level::TrainCoop { time * 6.0 } else { 0.35 * (time * 0.9 + pos.y as f32).sin() + 0.5 };
        for k in 0..2 {
            let x = (0.13 + 0.5 * k as f32 + 0.31 * pos.y as f32 - flow).rem_euclid(1.0) * 0.7;
            self.slab(Rect::from_corners(from + Vec2::new(x, 0.22 + 0.46 * k as f32), from + Vec2::new(x + 0.3, 0.30 + 0.46 * k as f32)), 0.04, light);
        }
        if is_bridge {
            for k in 0..4 {
                self.slab(Rect::from_corners(from + Vec2::new(0.02, 0.02 + 0.25 * k as f32), from + Vec2::new(0.98, 0.24 + 0.25 * k as f32)), 0.03, rgb(136 - 14 * (k % 2) as u8, 92, 52));
            }
        }
    }

    /// Where something is about to hit, what flies, and lightning.
    fn perils(&mut self, rules: &Rules) {
        let middle = |pos: Pos| Vec2::new(pos.x as f32, pos.y as f32) + 0.5;
        for strike in &rules.strikes {
            for pos in rules.tiles_of(strike) {
                let at = strike.hits_at(pos);
                if rules.now < at {
                    let near = 1.0 - ((at - rules.now) as f32 / (at - strike.since).max(1) as f32).clamp(0.0, 1.0);
                    let beat = 0.5 + 0.5 * (rules.now as f32 / 1000.0 * (8.0 + 14.0 * near)).sin();
                    self.slab(Rect::from_center_half_size(middle(pos), Vec2::splat(0.46)), 0.12, [1.0, 0.16, 0.05, 0.16 + 0.34 * near * beat]);
                } else if rules.now < at + 350 {
                    let left = 1.0 - (rules.now - at) as f32 / 350.0;
                    let colour = match strike.kind {
                        StrikeKind::Cannonball | StrikeKind::Breath | StrikeKind::LavaBomb | StrikeKind::Slag | StrikeKind::Dynamite => rgb(255, 150, 30),
                        StrikeKind::Claw | StrikeKind::Tail => rgb(176, 40, 36),
                        StrikeKind::Gust => rgb(214, 220, 232),
                        StrikeKind::Volley => rgb(255, 214, 120),
                        StrikeKind::Weld => rgb(150, 210, 255),
                        StrikeKind::Hoop | StrikeKind::Juggled => rgb(255, 140, 30),
                        StrikeKind::Cards => rgb(250, 246, 240),
                        StrikeKind::Dive | StrikeKind::Tumble => rgb(90, 130, 220),
                        StrikeKind::Bolt => rgb(214, 236, 255),
                        StrikeKind::Rush | StrikeKind::Gulp | StrikeKind::Flop => rgb(110, 60, 150),
                        StrikeKind::Ram => rgb(236, 180, 30),
                        StrikeKind::Tentacle => rgb(130, 60, 140),
                        StrikeKind::Stalactite | StrikeKind::Gantry | StrikeKind::Bite | StrikeKind::Charge => rgb(120, 112, 118),
                        StrikeKind::Paw => rgb(236, 150, 70),
                        StrikeKind::Pop | StrikeKind::Rattle | StrikeKind::Punch | StrikeKind::ToyBall => rgb(236, 60, 50),
                    };
                    self.slab(Rect::from_center_half_size(middle(pos), Vec2::splat(0.5)), 0.1, [colour[0], colour[1], colour[2], left]);
                }
            }
        }
        for shot in &rules.shots {
            let at = middle(shot.pos) + Vec2::new(shot.offset.x as f32, shot.offset.y as f32) / TILE as f32;
            let (size, colour) = match shot.kind { ShotKind::Pie => (0.20, rgb(255, 246, 236)), ShotKind::Cannonball => (0.17, rgb(24, 24, 30)), ShotKind::Bullet => (0.08, rgb(255, 220, 90)), ShotKind::Lead => (0.09, rgb(255, 120, 60)), ShotKind::Boomerang => (0.20, rgb(190, 120, 60)), ShotKind::Acid => (0.13, rgb(130, 230, 40)), ShotKind::Zap => (0.12, rgb(120, 200, 255)), ShotKind::Cork => (0.11, rgb(206, 160, 104)), ShotKind::Bubble => (0.27, [0.70, 0.90, 1.0, 0.55]) };
            self.dot(at, Vec2::splat(size), colour);
        }
        for storm in &rules.storms {
            let left = 1.0 - (rules.now - storm.since) as f32 / STORM_LASTS_MS as f32;
            for hit in &storm.hits {
                let (from, to) = (middle(storm.from), middle(*hit));
                for k in 0..=14 {
                    let side = (to - from).perp().normalize_or_zero() * 0.22 * ((k * 37 + rules.now as i32 / 40 * 11) as f32).sin();
                    self.dot(from.lerp(to, k as f32 / 14.0) + side, Vec2::splat(0.09), [0.65, 0.85, 1.0, left.max(0.0)]);
                }
            }
        }
    }

    /// An item's picture with nothing but this for a while, for what has no other picture in this look.
    fn sign(&mut self, kind: ItemKind, spot: Vec2, size: f32, colour: Rgba) {
        self.picture(item_frame(kind), spot, size, colour);
    }
    fn picture(&mut self, frame: usize, spot: Vec2, size: f32, colour: Rgba) {
        let (at, size) = (self.corner + (spot + Vec2::splat((1.0 - size) / 2.0)) * self.tile, self.tile * size);
        self.canvas.draw(self.atlas.frame("Items", frame), at.x, at.y, size.x, size.y, colour);
    }

    fn dot(&mut self, middle: Vec2, half: Vec2, colour: Rgba) {
        let area = Rect::from_corners(self.corner + (middle - half) * self.tile, self.corner + (middle + half) * self.tile);
        self.canvas.fill_round(area, half.min_element() * self.tile.min_element(), colour);
    }

    /// Eggs, mommets, foam, and everybody who walks by themselves.
    fn others(&mut self, rules: &Rules, walkers: &[(Npc, Vec2)]) {
        let place = |pos: Pos| Vec2::new(pos.x as f32, pos.y as f32);
        for spray in &rules.sprays {
            let part = 1.0 - ((rules.now - spray.since) as f32 / Spray::LASTS_MS as f32).clamp(0.0, 1.0);
            let (dx, dy) = spray.dir.delta();
            for k in 0..spray.reach {
                let at = self.corner + (place(spray.pos) + Vec2::new((dx * k) as f32, (dy * k) as f32) + 0.1) * self.tile;
                self.canvas.fill_round(Rect::from_corners(at, at + 0.8 * self.tile), 0.35 * self.tile.min_element(), [1.0, 1.0, 1.0, 0.75 * part]);
            }
        }
        for thing in &rules.things {
            match thing.kind {
                ThingKind::Mommet => self.sign(ItemKind::Mommet, place(thing.pos), 1.0, WHITE),
                ThingKind::Target => {
                    // Rings, that go dark once it has been hit.
                    let light = if thing.hit_at.is_some() { 0.35 } else { 1.0 };
                    for (size, [r, g, b, _]) in [(0.44, rgb(230, 40, 30)), (0.31, WHITE), (0.18, rgb(230, 40, 30))] {
                        self.dot(place(thing.pos) + 0.5, Vec2::splat(size), [r * light, g * light, b * light, 1.0]);
                    }
                }
                ThingKind::Mirror => {
                    // Like a slash, or the other way round.
                    let side = if thing.is_turned { -1.0 } else { 1.0 };
                    self.dot(place(thing.pos) + 0.5, Vec2::splat(0.46), rgb(40, 92, 84));
                    for k in -4..=4 {
                        let along = k as f32 * 0.085;
                        self.dot(place(thing.pos) + 0.5 + Vec2::new(along, side * along), Vec2::splat(0.075), rgb(220, 244, 255));
                    }
                }
                ThingKind::Crystal => {
                    let colour = if thing.hit_at.is_some() { rgb(190, 246, 255) } else { rgb(54, 84, 150) };
                    for (x, y, size) in [(0.0, 0.06, 0.26), (-0.2, -0.12, 0.17), (0.2, -0.10, 0.17), (0.0, 0.32, 0.12)] {
                        self.dot(place(thing.pos) + 0.5 + Vec2::new(x, y), Vec2::splat(size), colour);
                    }
                }
                ThingKind::Fire => {
                    let at = place(thing.pos) + 0.5;
                    self.dot(at, Vec2::splat(0.42), rgb(52, 50, 56));
                    self.dot(at, Vec2::splat(0.30), rgb(104, 66, 36));
                    if thing.hit_at.is_some() {
                        let beat = 0.05 * (rules.now as f32 / 70.0 + thing.pos.x as f32).sin();
                        for (up, size, colour) in [(0.06, 0.34, rgb(255, 96, 20)), (0.12, 0.24, rgb(255, 176, 40)), (0.12, 0.13, rgb(255, 246, 190))] {
                            self.dot(at + Vec2::Y * (up + beat), Vec2::new(size - beat, size + beat), colour);
                        }
                    }
                }
                ThingKind::Engine => {
                    let at = place(thing.pos) + 0.5;
                    self.dot(at, Vec2::splat(0.45), rgb(196, 142, 40));
                    self.dot(at, Vec2::splat(0.38), rgb(70, 82, 92));
                    // Its propeller only turns while it runs.
                    let a = if thing.hit_at.is_some() { 0.6 } else { rules.now as f32 / 60.0 };
                    for blade in 0..3 {
                        let way = Vec2::from_angle(a + blade as f32 * TAU / 3.0);
                        (1..=4).for_each(|k| self.dot(at + way * 0.09 * k as f32, Vec2::splat(0.07), rgb(236, 226, 206)));
                    }
                    self.dot(at, Vec2::splat(0.10), if thing.hit_at.is_some() { rgb(255, 60, 40) } else { rgb(110, 230, 90) });
                }
                ThingKind::Rod => {
                    let at = place(thing.pos) + 0.5;
                    self.dot(at, Vec2::splat(0.40), rgb(66, 70, 84));
                    self.dot(at, Vec2::splat(0.28), rgb(196, 110, 60));
                    self.dot(at, Vec2::splat(0.19), if thing.hit_at.is_some() { rgb(170, 226, 255) } else { rgb(30, 34, 46) });
                }
                ThingKind::Egg => {
                    let beat = 0.03 * (rules.now as f32 / 1000.0 * (4.0 + 14.0 * thing.age(rules.now))).sin();
                    let size = Vec2::new(1.0 + 2.0 * beat, 1.0 - beat);
                    let at = self.corner + (place(thing.pos) + Vec2::new((1.0 - size.x) / 2.0, 0.0)) * self.tile;
                    self.canvas.draw(self.atlas.frame("Items", EGG_FRAME), at.x, at.y, self.tile.x * size.x, self.tile.y * size.y, WHITE);
                }
            }
        }
        for (npc, spot) in walkers {
            // The old man in other colours.
            let colours: [Rgba; 3] = match npc.kind {
                NpcKind::Zombie => [rgb(120, 170, 90), rgb(60, 50, 40), rgb(80, 60, 50)],
                NpcKind::Facehugger => [rgb(235, 200, 150), rgb(220, 180, 130), rgb(200, 160, 110)],
                NpcKind::Alien => [rgb(30, 50, 45), rgb(12, 18, 22), rgb(30, 44, 50)],
                NpcKind::Firefighter => [WHITE, rgb(210, 30, 20), rgb(240, 200, 40)],
                NpcKind::Raider => [rgb(255, 190, 80), rgb(150, 60, 10), rgb(200, 100, 20)],
                NpcKind::Brute => [rgb(235, 110, 95), rgb(90, 20, 40), rgb(140, 45, 50)],
                NpcKind::Pirate => [rgb(236, 190, 150), rgb(150, 20, 26), rgb(40, 36, 44)],
                NpcKind::Gunner => [rgb(236, 190, 150), rgb(30, 60, 130), rgb(220, 210, 190)],
                NpcKind::Skeleton => [rgb(240, 234, 210), rgb(110, 104, 92), rgb(150, 142, 124)],
                NpcKind::Whelp => [rgb(255, 170, 60), rgb(170, 30, 20), rgb(220, 90, 20)],
                NpcKind::Outlaw => [rgb(228, 180, 140), rgb(96, 62, 36), rgb(40, 34, 34)],
                NpcKind::Bandit => [rgb(228, 180, 140), rgb(30, 30, 34), rgb(170, 30, 24)],
                NpcKind::Raptor => [rgb(232, 128, 46), rgb(110, 40, 14), rgb(200, 40, 30)],
                NpcKind::Spitter => [rgb(66, 200, 176), rgb(20, 90, 100), rgb(255, 170, 34)],
                NpcKind::Soldier => [rgb(255, 200, 196), rgb(214, 30, 30), rgb(30, 40, 90)],
                NpcKind::Mouse => [rgb(150, 210, 236), rgb(80, 140, 176), rgb(255, 170, 190)],
                NpcKind::Sawbot => [rgb(190, 200, 210), rgb(226, 106, 20), rgb(70, 74, 82)],
                NpcKind::Drone => [rgb(255, 70, 40), rgb(196, 204, 214), rgb(240, 190, 30)],
                NpcKind::Crab => [rgb(255, 130, 70), rgb(190, 40, 26), rgb(240, 160, 90)],
                NpcKind::Jelly => [rgb(255, 170, 220), rgb(140, 90, 220), rgb(230, 160, 250)],
                NpcKind::Gremlin => [rgb(110, 170, 70), rgb(96, 62, 36), rgb(70, 120, 50)],
                NpcKind::Buzzard => [rgb(236, 130, 120), rgb(92, 58, 34), rgb(240, 234, 220)],
                NpcKind::Clown => [rgb(255, 250, 246), rgb(250, 190, 20), rgb(230, 40, 40)],
                NpcKind::Hound => [rgb(120, 220, 255), rgb(60, 170, 240), rgb(90, 200, 250)],
                NpcKind::Rabbit => [WHITE, rgb(236, 230, 232), rgb(255, 180, 200)],
            };
            // What is left of a skeleton that will get up again.
            let colours = if npc.fallen.is_some() { colours.map(|[r, g, b, _]| [r, g, b, 0.4]) } else { colours };
            let colours = if npc.is_iced(rules.now) { [rgb(120, 180, 255); 3] } else { colours };
            let frame = match npc.facing { Dir::Up => 0, Dir::Right => 3, Dir::Down => 6, Dir::Left => 9 } + (rules.now / 160 % 3) as usize;
            let size = match npc.kind { NpcKind::Facehugger => 0.6, NpcKind::Mouse | NpcKind::Gremlin | NpcKind::Hound => 0.72, NpcKind::Rabbit => 0.55, NpcKind::Alien => 1.35, NpcKind::Brute => 1.3, NpcKind::Whelp | NpcKind::Drone | NpcKind::Crab | NpcKind::Jelly => 0.8, _ => 1.0 };
            // Some come over the border from outside.
            let (dx, dy) = npc.facing.delta();
            let away = npc.entered(rules.now).map_or(0.0, |share| 1.7 * (1.0 - share));
            let spot = *spot - Vec2::new(dx as f32, dy as f32) * away;
            let at = self.corner + (spot + Vec2::new((1.0 - size) / 2.0, 0.0)) * self.tile;
            for (layer, colour) in [("Char_Old_Man_0_NC", 0), ("Char_Old_Man_1_C0", 1), ("Char_Old_Man_2_C0", 1), ("Char_Old_Man_3_C1", 2), ("Char_Old_Man_4_C1", 2)] {
                self.canvas.draw(self.atlas.frame(layer, frame), at.x, at.y, self.tile.x * size, self.tile.y * size, colours[colour]);
            }
            if npc.bubbled.is_some() {
                self.dot(spot + 0.5, Vec2::splat(0.62), [0.70, 0.90, 1.0, 0.40]);
            }
        }
    }

    /// The one at the end of a co-op level, as large as there is room for.
    fn boss(&mut self, rules: &Rules, player: &Player, spot: Vec2) {
        const SIZE: f32 = 1.7;
        let first = match player.facing { Dir::Up => 0, Dir::Right => 3, Dir::Down => 6, Dir::Left => 9 };
        let is_down = !player.is_alive() || (player.slipping.is_some() && player.is_frozen(rules.now));
        let frame = if is_down { 12 } else { first + player.stride as usize };
        let is_iced = player.iced && player.is_frozen(rules.now);
        let colours = if is_iced { [rgb(120, 180, 255); 3] } else { [rgb(150, 200, 90), rgb(60, 80, 30), rgb(150, 100, 40)] };
        let at = self.corner + (spot + Vec2::new((1.0 - SIZE) / 2.0, -0.05)) * self.tile;
        for (layer, colour) in [("Char_Old_Man_0_NC", 0), ("Char_Old_Man_1_C0", 1), ("Char_Old_Man_2_C0", 1), ("Char_Old_Man_3_C1", 2), ("Char_Old_Man_4_C1", 2)] {
            self.canvas.draw(self.atlas.frame(layer, frame), at.x, at.y, self.tile.x * SIZE, self.tile.y * SIZE, colours[colour]);
        }
    }

    /// The nest, and those that are larger than a tile.
    fn giants(&mut self, rules: &Rules) {
        let Some(coop) = &rules.coop else { return };
        if let Some(ward) = coop.ward() {
            let (from, to) = (Vec2::new(ward.area.from.x as f32, ward.area.from.y as f32), Vec2::new(ward.area.to.x as f32 + 1.0, ward.area.to.y as f32 + 1.0));
            let (middle, half) = ((from + to) / 2.0, (to - from) / 2.0);
            for (size, colour) in [(1.0, rgb(126, 86, 40)), (0.86, rgb(196, 146, 74)), (0.66, rgb(92, 60, 30))] {
                self.dot(middle, half * size, colour);
            }
            for k in 0..6 {
                let a = k as f32 * TAU / 6.0;
                self.dot(middle + Vec2::new(a.cos(), a.sin()) * half * 0.38, Vec2::new(0.20, 0.26), if k % 2 == 0 { rgb(238, 232, 214) } else { rgb(214, 228, 220) });
            }
        }
        if let Some(chase) = &coop.chase {
            // Only its head is on the board.
            let middle = Vec2::new(chase.reach() - 1.6, rules.height as f32 / 2.0 + 0.5 * (rules.now as f32 / 700.0).sin());
            let gape = if rules.now - chase.bit_at < 300 { 0.2 } else { 1.0 };
            self.tyrant(middle, Vec2::X, 2.3, gape, chase.is_held(rules.now));
        }
        if let Some(dragon) = coop.dragon.as_ref().filter(|d| d.health > 0) {
            self.dragon(rules, dragon);
        }
        if let Some(beast) = coop.beast.as_ref().filter(|b| b.health > 0) {
            let (dx, dy) = beast.facing.delta();
            let at = Vec2::new(beast.pos.x as f32 + 0.5, beast.pos.y as f32 + 0.5) + Vec2::new(beast.offset.x as f32, beast.offset.y as f32) / TILE as f32;
            let gape = match beast.mood { Mood::Bites | Mood::Charges => 1.0, Mood::Dazed => 0.5, _ => 0.3 };
            self.tyrant(at, Vec2::new(dx as f32, dy as f32), 1.0, gape, rules.now - beast.hurt_at < 150);
        }
    }
    /// Light around the way out, and behind what brings somebody back to life, as in [`crate::scene::beacons`].
    fn beacons(&mut self, rules: &Rules) {
        use crate::scene::beacons::{NEW_LIFE, WAY_OUT, is_open, lives};
        let beat = 0.5 + 0.5 * (rules.now as f32 / 380.0).sin();
        for pos in lives(rules) {
            for (size, alpha) in [(1.9, 0.10), (1.4, 0.16), (1.0, 0.24)] {
                self.dot(Vec2::new(pos.x as f32, pos.y as f32) + 0.5, Vec2::splat(size * (0.5 + 0.08 * beat)), [NEW_LIFE.x, NEW_LIFE.y, NEW_LIFE.z, alpha]);
            }
        }
        let Some(exit) = rules.coop.as_ref().and_then(|c| c.exit()) else { return };
        let [from, to] = [(exit.from, 0), (exit.to, 1)].map(|(p, more)| (self.corner + Vec2::new((p.x + more) as f32, (p.y + more) as f32) * self.tile).round());
        let light = if is_open(rules) { 0.75 + 0.25 * beat } else { 0.30 };
        // The line, and what it shines on.
        for (wide, alpha) in [(0.30, 0.16), (0.18, 0.22), (0.07, 1.0)] {
            let wide = (self.tile.x * wide).max(2.0).round();
            for (x, y, w, h) in [(from.x, from.y, wide, to.y - from.y), (to.x - wide, from.y, wide, to.y - from.y), (from.x, from.y, to.x - from.x, wide), (from.x, to.y - wide, to.x - from.x, wide)] {
                self.canvas.fill(x, y, w, h, [WAY_OUT.x, WAY_OUT.y, WAY_OUT.z, alpha * light]);
            }
        }
    }
    /// Boxes around what nothing can break, as in [`crate::scene::outline`].
    fn outlines(&mut self, rules: &Rules) {
        use crate::scene::outline::{CLEAR, COLOUR, FAINT, permanent};
        let [r, g, b] = COLOUR;
        let all = permanent(rules);
        for p in &all {
            let from = (self.corner + Vec2::new(p.x as f32, p.y as f32) * self.tile).round();
            let to = (self.corner + Vec2::new(p.x as f32 + 1.0, p.y as f32 + 1.0) * self.tile).round();
            self.canvas.fill(from.x, from.y, to.x - from.x, to.y - from.y, [r, g, b, FAINT]);
            let wide = (self.tile.x * 0.05).max(2.0).round();
            let [left, right, down, up] = [Dir::Left, Dir::Right, Dir::Down, Dir::Up].map(|d| !all.contains(&(*p + d)));
            for (is_edge, x, y, w, h) in [(left, from.x, from.y, wide, to.y - from.y), (right, to.x - wide, from.y, wide, to.y - from.y), (down, from.x, from.y, to.x - from.x, wide), (up, from.x, to.y - wide, to.x - from.x, wide)] {
                if is_edge {
                    self.canvas.fill(x, y, w, h, [r, g, b, CLEAR]);
                }
            }
        }
    }
    /// From above: its body with its wings and tail, its head on the side that it attacks, and its claw.
    fn dragon(&mut self, rules: &Rules, dragon: &Dragon) {
        let (from, to) = (dragon.body.from, dragon.body.to);
        let middle = Vec2::new((from.x + to.x + 1) as f32, (from.y + to.y + 1) as f32) / 2.0;
        let now = rules.now as f32 / 1000.0;
        let is_hurt = rules.now - dragon.hurt_at < 150;
        let (dark, skin, pale) = if is_hurt { (rgb(255, 120, 90), rgb(255, 200, 170), rgb(255, 240, 220)) } else { (rgb(84, 14, 18), rgb(176, 36, 34), rgb(240, 176, 90)) };
        let beats = if rules.strikes.iter().any(|s| s.kind == StrikeKind::Gust) { (now * 26.0).sin() } else { 0.3 * (now * 2.0).sin() };
        for side in [-1.0, 1.0] {
            for k in 0..6 {
                let out = 1.4 + 0.55 * k as f32;
                self.dot(middle + Vec2::new(side * out, 0.9 - 0.16 * k as f32 + 0.25 * beats * k as f32 * 0.4), Vec2::new(0.50, 1.35 - 0.17 * k as f32), if k % 2 == 0 { dark } else { rgb(150, 52, 26) });
            }
        }
        for k in 0..9 {
            let t = k as f32 / 8.0;
            self.dot(middle + Vec2::new(1.6 * (t * 2.6 + now * 0.5).sin() * t, 1.4 + 2.2 * t), Vec2::splat(0.62 * (1.0 - t) + 0.12), dark);
        }
        self.dot(middle, Vec2::new(1.55, 2.15), dark);
        self.dot(middle + Vec2::new(0.0, -0.1), Vec2::new(1.30, 1.85), skin);
        self.dot(middle + Vec2::new(0.0, -0.9), Vec2::new(0.62, 0.85), pale);
        // Its head goes to where it breathes, or looks around.
        let breath = rules.strikes.iter().find(|s| s.kind == StrikeKind::Breath);
        let way = breath.map_or(Vec2::new(0.5 * (now * 0.6).sin(), -1.0), |s| { let (x, y) = s.way.delta(); Vec2::new(x as f32, y as f32) }).normalize_or(Vec2::NEG_Y);
        for k in 1..=5 {
            self.dot(middle + way * (1.2 + 0.42 * k as f32), Vec2::splat(0.62 - 0.04 * k as f32), if k % 2 == 0 { skin } else { dark });
        }
        let (head, side) = (middle + way * 3.9, way.perp());
        self.dot(head, Vec2::splat(0.80), skin);
        self.dot(head + way * 0.65, Vec2::splat(0.52), skin);
        for s in [-1.0, 1.0] {
            self.dot(head - way * 0.75 + side * s * 0.55, Vec2::splat(0.20), rgb(226, 202, 158));
            self.dot(head + way * 0.15 + side * s * 0.42, Vec2::splat(0.16), rgb(255, 220, 60));
            self.dot(head + way * 0.20 + side * s * 0.42, Vec2::splat(0.07), rgb(20, 8, 8));
        }
        if let Some((area, _)) = dragon.claw {
            let at = Vec2::new(area.middle().x as f32, area.middle().y as f32) + 0.5;
            let out = (at - middle).normalize_or(Vec2::NEG_Y);
            (0..8).for_each(|k| self.dot((middle + out * 1.4).lerp(at, k as f32 / 8.0), Vec2::splat(0.36), dark));
            self.dot(at, Vec2::splat(0.78), skin);
            for k in 0..5 {
                let a = (k as f32 - 2.0) * 0.5;
                self.dot(at + Vec2::from_angle(a).rotate(out) * 1.05, Vec2::splat(0.22), rgb(226, 202, 158));
            }
        }
    }
    /// The keys and what is typed on them, the train, and the jack-in-the-box.
    fn toys(&mut self, rules: &Rules, fonts: &Fonts) {
        let coop = rules.coop.as_ref();
        let corner = |pos: Pos| Vec2::new(pos.x as f32, pos.y as f32);
        let next = coop.and_then(|c| c.next_key());
        for (letter, pos) in coop.into_iter().flat_map(|c| c.keys()) {
            let is_next = next == Some(pos);
            let beat = 0.5 + 0.5 * (rules.now as f32 / 160.0).sin();
            self.slab(Rect::from_corners(corner(pos) + 0.05, corner(pos) + 0.95), 0.18, rgb(60, 58, 66));
            self.slab(Rect::from_corners(corner(pos) + 0.12, corner(pos) + 0.92), 0.15, if is_next { [1.0, 0.72 + 0.2 * beat, 0.2, 1.0] } else { rgb(226, 220, 206) });
            let font = &fonts.plain;
            let scale = 0.62 * self.tile.y / font.cap;
            let text = letter.to_string();
            let at = self.corner + (corner(pos) + 0.5) * self.tile;
            font.draw_scaled(self.canvas, &text, at.x - font.width(&text) * scale / 2.0, at.y + font.cap * scale / 2.0, scale, rgb(30, 28, 36));
        }
        if let Some(loco) = &rules.hazards.loco {
            for pos in &loco.rails {
                self.slab(Rect::from_corners(corner(*pos) + 0.14, corner(*pos) + 0.86), 0.10, rgb(206, 160, 100));
                self.slab(Rect::from_corners(corner(*pos) + 0.30, corner(*pos) + 0.70), 0.10, rgb(150, 104, 58));
            }
            let count = loco.rails.len() as i64;
            for k in (0..CARS as i64).rev() {
                let along = loco.along() - 1.0 - k as f32;
                let tile = |i: i64| corner(loco.rails[i.rem_euclid(count) as usize]) + 0.5;
                let at = tile(along.floor() as i64).lerp(tile(along.floor() as i64 + 1), along - along.floor());
                let colour = [rgb(214, 30, 30), rgb(40, 160, 70), rgb(240, 190, 40), rgb(60, 120, 230), rgb(214, 30, 30)][k as usize % 5];
                self.slab(Rect::from_center_half_size(at, Vec2::splat(0.44)), 0.14, if loco.is_derailed { rgb(110, 100, 100) } else { colour });
                self.dot(at, Vec2::splat(if k == 0 { 0.22 } else { 0.14 }), if k == 0 { rgb(255, 220, 80) } else { WHITE });
            }
        }
        if let Some((coop, jack)) = coop.and_then(|c| Some((c, c.jack.as_ref()?))) {
            for pos in coop.hatches() {
                let shakes = if jack.act == Act::Rattles && (pos == jack.pos || jack.decoy == Some(pos)) { 0.08 * (rules.now as f32 / 22.0).sin() } else { 0.0 };
                self.dot(corner(pos) + 0.5, Vec2::splat(1.42 + shakes), rgb(236, 190, 40));
                self.dot(corner(pos) + 0.5, Vec2::splat(1.24 + shakes), rgb(96, 50, 150));
            }
            if matches!(jack.act, Act::Out | Act::Ducks) {
                let middle = corner(jack.pos) + 0.5;
                let is_hurt = rules.now - jack.hurt_at < 150;
                self.dot(middle, Vec2::splat(1.2), rgb(20, 14, 26));
                for (x, colour) in [(-0.62, rgb(40, 90, 220)), (0.62, rgb(220, 30, 30))] {
                    self.dot(middle + Vec2::new(x, 0.62), Vec2::splat(0.34), colour);
                    self.dot(middle + Vec2::new(1.6 * x, 0.52), Vec2::splat(0.13), rgb(250, 210, 80));
                    self.dot(middle + Vec2::new(1.45 * x, -0.42), Vec2::splat(0.32), rgb(220, 30, 30));
                }
                self.dot(middle, Vec2::splat(0.72), if is_hurt { rgb(255, 150, 130) } else { rgb(250, 240, 226) });
                for x in [-0.25, 0.25] {
                    self.dot(middle + Vec2::new(x, 0.18), Vec2::new(0.13, 0.17), rgb(20, 14, 26));
                }
                self.dot(middle, Vec2::splat(0.14), rgb(220, 30, 30));
                self.slab(Rect::from_center_half_size(middle - Vec2::Y * 0.34, Vec2::new(0.36, 0.09)), 0.08, rgb(150, 20, 24));
            }
        }
    }

    /// Belts, the lift, sockets, gates, and the machine with its beams.
    fn works(&mut self, rules: &Rules) {
        if !matches!(rules.place().0, Level::FactoryCoop | Level::CarnivalCoop) {
            return;
        }
        let coop = rules.coop.as_ref();
        let middle = |pos: Pos| Vec2::new(pos.x as f32, pos.y as f32) + 0.5;
        let way = |dir: Dir| { let (x, y) = dir.delta(); Vec2::new(x as f32, y as f32) };
        let area = |a: &Area, more: f32| Rect::from_corners(middle(a.from) - 0.5 - more, middle(a.to) + 0.5 + more);
        for (pos, _) in rules.squares().filter(|(_, s)| s.belt.is_some() && s.tile != Tile::Block) {
            let Some(dir) = rules.belt(pos) else { continue };
            self.slab(Rect::from_center_half_size(middle(pos), Vec2::splat(0.5)), 0.0, rgb(38, 38, 44));
            let (ahead, gone) = (way(dir), rules.now.rem_euclid(BELT_MS) as f32 / BELT_MS as f32);
            for k in 0..3 {
                // An arrow out of three dots.
                let tip = middle(pos) + ahead * (gone - 0.5);
                let at = if k == 0 { tip } else { tip - ahead * 0.18 + ahead.perp() * if k == 1 { 0.20 } else { -0.20 } };
                self.dot(at, Vec2::splat(0.09), rgb(240, 180, 40));
            }
        }
        if let Some(lift) = coop.and_then(|c| c.lift.as_ref()) {
            let colour = if lift.is_blocked { rgb(230, 60, 40) } else { rgb(80, 220, 110) };
            self.slab(area(&lift.area, -0.04), 0.12, [0.92, 0.74, 0.16, 0.55]);
            self.slab(area(&lift.area, -0.18), 0.10, [0.16, 0.18, 0.22, 0.75]);
            let inner = area(&lift.area, -0.30);
            let top = inner.min.y + inner.height() * lift.charged();
            self.slab(Rect { max: Vec2::new(inner.max.x, top), ..inner }, 0.05, [colour[0], colour[1], colour[2], 0.45]);
        }
        if let Some(line) = &rules.hazards.line {
            for (pos, since) in &line.sockets {
                self.dot(middle(*pos), Vec2::splat(0.42), rgb(70, 74, 84));
                self.dot(middle(*pos), Vec2::splat(0.27), if since.is_some() { rgb(70, 200, 255) } else { rgb(20, 20, 26) });
            }
            for (k, gate) in line.gates.iter().enumerate() {
                let time = rules.now - rules.hazards.since;
                self.slab(area(gate, -0.30), 0.05, rgb(60, 40, 40));
                let warns = line.burns_in(k, time) < GATE_WARNS_MS && rules.now / 60 % 2 == 0;
                if line.burns(k, time) || warns {
                    self.slab(area(gate, if warns { -0.46 } else { -0.38 }), 0.05, rgb(255, 60, 40));
                }
            }
        }
        for slug in &rules.slugs {
            let left = 1.0 - (rules.now - slug.since) as f32 / SLUG_LASTS_MS as f32;
            let side = way(slug.dir).perp().abs() * 0.12 * left + way(slug.dir).abs() * 0.4;
            let (from, to) = (middle(slug.from), middle(slug.to));
            self.slab(Rect::from_corners(from.min(to) - side, from.max(to) + side), 0.1, [0.55, 0.85, 1.0, left.clamp(0.0, 1.0)]);
        }
        let Some(o) = coop.and_then(|c| c.overseer.as_ref()) else { return };
        let is_hurt = rules.now - o.hurt_at < 150;
        self.slab(area(&o.body, -0.06), 0.8, if is_hurt { rgb(255, 170, 150) } else { rgb(88, 94, 106) });
        self.slab(area(&o.body, -0.40), 0.7, rgb(56, 60, 70));
        for dir in Dir::ALL {
            let mouth = middle(o.body.middle()) + way(dir) * 2.1;
            self.dot(mouth, Vec2::splat(0.44), rgb(236, 180, 30));
            self.dot(mouth, Vec2::splat(if o.is_open() { 0.36 } else { 0.10 }), rgb(255, 90, 20));
        }
        let heart = middle(o.body.middle());
        for angle in o.beams().filter(|_| o.is_open()) {
            let (x, y) = ray(angle);
            let ahead = Vec2::new(x as f32, y as f32).normalize_or_zero();
            let long = rules.beam(o.body, angle).last().map_or(2.6, |last| (middle(*last) - heart).length());
            let steps = (long * 6.0) as i32;
            for k in 6..steps {
                self.dot(heart + ahead * long * k as f32 / steps as f32, Vec2::splat(if o.burns(rules.now) { 0.16 } else { 0.05 }), rgb(255, 70, 40));
            }
        }
        self.dot(heart, Vec2::splat(1.0), rgb(150, 158, 172));
        self.dot(heart, Vec2::splat(0.55), if o.is_angry() { rgb(255, 40, 20) } else { rgb(255, 150, 30) });
        self.dot(heart, Vec2::splat(0.22), rgb(20, 10, 10));
    }

    /// Air, light, the turtle, and what lives below the temple.
    fn sea(&mut self, rules: &Rules) {
        let middle = |pos: Pos| Vec2::new(pos.x as f32, pos.y as f32) + 0.5;
        let way = |dir: Dir| { let (x, y) = dir.delta(); Vec2::new(x as f32, y as f32) };
        let time = rules.now as f32 / 1000.0;
        for w in &rules.waves {
            for (lane, (far, goes_on)) in w.lanes.iter().enumerate().filter(|(_, l)| l.0 > 0) {
                self.dot(middle(w.tile(lane, *far)), Vec2::splat(0.46), [0.35, 0.75, 1.0, if *goes_on { 0.85 } else { 0.35 }]);
                self.dot(middle(w.tile(lane, *far)) + way(w.dir) * 0.2, Vec2::splat(0.24), [0.95, 1.0, 1.0, 0.8]);
            }
        }
        if !rules.is_deep_down() {
            return;
        }
        for (pos, _) in rules.squares().filter(|(_, s)| s.has_air) {
            for k in 0..5 {
                let share = (time * 0.6 + 0.2 * k as f32 + 0.13 * pos.x as f32).fract();
                self.dot(middle(pos) + Vec2::new(0.26 * (k as f32 * 2.4).sin(), share - 0.4), Vec2::splat(0.10 * (1.1 - share)), [0.80, 0.97, 1.0, 0.85]);
            }
        }
        if let Some(light) = rules.light() {
            for (pos, dir) in rules.ray_of_light().into_iter().filter(|(p, _)| *p != light.eye) {
                let (along, across) = (way(dir).abs() * 0.5, way(dir).perp().abs() * 0.07);
                self.slab(Rect::from_center_half_size(middle(pos), along + across), 0.0, [1.0, 0.92, 0.55, 0.80]);
            }
            self.dot(middle(light.eye), Vec2::splat(0.62), rgb(40, 92, 84));
            self.dot(middle(light.eye), Vec2::splat(0.46), WHITE);
            self.dot(middle(light.eye), Vec2::splat(0.26), if light.lit.is_some() { rgb(255, 190, 40) } else { rgb(40, 60, 66) });
        }
        if let Some(t) = rules.turtle() {
            let next = t.path.get(t.step + 1).copied().unwrap_or(t.path[t.step]);
            let at = middle(t.path[t.step]).lerp(middle(next), t.along as f32 / SWIMS_MS as f32);
            let (ahead, beat) = (way(t.facing()), 0.12 * (time * 5.0).sin());
            for p in t.path.iter().skip(t.step + 3) {
                self.dot(middle(*p), Vec2::splat(0.08), rgb(120, 230, 255));
            }
            for (along, across) in [(0.75, 1.15), (0.75, -1.15), (-0.95, 0.85), (-0.95, -0.85)] {
                self.dot(at + ahead * (along + beat) + ahead.perp() * across, Vec2::splat(0.34), rgb(70, 150, 130));
            }
            self.dot(at + ahead * 1.35, Vec2::splat(0.34), rgb(90, 180, 150));
            self.dot(at, Vec2::splat(1.12), rgb(46, 96, 82));
            for (x, y) in [(0.0, 0.0), (0.55, 0.3), (-0.55, 0.3), (0.55, -0.3), (-0.55, -0.3), (0.0, 0.66), (0.0, -0.66)] {
                self.dot(at + Vec2::new(x, y), Vec2::splat(0.25), rgb(94, 168, 120));
            }
        }
        let Some(a) = rules.angler() else { return };
        let (w, h, lane) = (rules.width as f32, rules.height as f32, a.lane as f32 + 0.5);
        let edge = match a.side { Dir::Left => Vec2::new(0.0, lane), Dir::Right => Vec2::new(w, lane), Dir::Down => Vec2::new(lane, 0.0), Dir::Up => Vec2::new(lane, h) };
        let since = rules.now - a.since;
        let (at, ahead) = match a.hunt {
            Hunt::Falls | Hunt::Dazzled => (middle(a.nest), Vec2::X),
            Hunt::Rushes => (edge - way(a.side) * ((since - StrikeKind::Rush.warns()).max(0) as f32 / StrikeKind::Rush.pace() as f32 - 1.6), -way(a.side)),
            _ => (edge + way(a.side) * 1.5, -way(a.side)),
        };
        for (pos, _) in rules.squares().filter(|(p, _)| rules.current(*p).is_some()) {
            let share = (time * 2.2 + 0.31 * (pos.x + 2 * pos.y) as f32).fract();
            self.dot(middle(pos) + way(a.side) * (share - 0.5), Vec2::splat(0.06), [0.7, 0.95, 1.0, 0.8]);
        }
        let size = if a.hunt == Hunt::Falls { 0.5 + 0.5 * (since as f32 / StrikeKind::Flop.warns() as f32).min(1.0) } else { 1.0 };
        let skin = if rules.now - a.hurt_at < 150 { rgb(230, 170, 200) } else { rgb(70, 40, 96) };
        for k in 0..3 {
            self.dot(at - ahead * (1.1 + 0.4 * k as f32) * size, Vec2::splat((0.6 - 0.15 * k as f32) * size), skin);
        }
        self.dot(at, Vec2::splat(1.2 * size), skin);
        self.dot(at + ahead * 0.75 * size, Vec2::splat(if a.hunt == Hunt::Lurks { 0.35 } else { 0.70 } * size), rgb(120, 16, 30));
        for k in -2..=2 {
            self.dot(at + (ahead * 1.15 + ahead.perp() * 0.3 * k as f32) * size, Vec2::splat(0.11 * size), WHITE);
        }
        let glows = if a.is_angry() { rgb(255, 60, 40) } else { rgb(90, 210, 255) };
        for side in [-0.6, 0.6] {
            self.dot(at + (ahead * 0.3 + ahead.perp() * side) * size, Vec2::splat(0.17 * size), glows);
        }
        if a.hunt != Hunt::Dazzled {
            self.dot(at + ahead * 2.0 * size, Vec2::splat(0.22), rgb(200, 255, 150));
        }
    }

    /// Ropes with hooks, wind, and the bird that brings the storm.
    fn sky(&mut self, rules: &Rules) {
        let middle = |pos: Pos| Vec2::new(pos.x as f32, pos.y as f32) + 0.5;
        let way = |dir: Dir| { let (x, y) = dir.delta(); Vec2::new(x as f32, y as f32) };
        let time = rules.now as f32 / 1000.0;
        for hook in rules.hooks.iter().filter(|h| rules.now < h.ends()) {
            let out = ((rules.now - hook.since) as f32 / (hook.holds_at() - hook.since).max(1) as f32).min(1.0);
            let (from, to) = (middle(hook.from), middle(hook.from).lerp(middle(hook.to), out));
            let steps = ((to - from).length() * 6.0) as i32;
            (0..=steps).for_each(|k| self.dot(from.lerp(to, k as f32 / steps.max(1) as f32), Vec2::splat(0.05), rgb(214, 178, 110)));
            self.dot(to, Vec2::splat(0.15), rgb(214, 222, 232));
        }
        if !rules.level.is_high_up() {
            return;
        }
        if let Some(gust) = rules.gust() {
            // Lines that go with it, faint before it is there.
            let (speed, alpha) = if gust.blows(rules.now) { (9.0, 0.60) } else { (3.0, 0.28) };
            let (w, h) = (rules.width as f32, rules.height as f32);
            for k in 0..40 {
                let k = k as f32;
                let start = Vec2::new((k * 7.31).rem_euclid(w), (k * 4.77).rem_euclid(h));
                let at = start + way(gust.dir) * (time * speed + k);
                let at = Vec2::new(at.x.rem_euclid(w), at.y.rem_euclid(h));
                let half = way(gust.dir).abs() * 0.55 + way(gust.dir).perp().abs() * 0.035;
                self.slab(Rect::from_center_half_size(at, half), 0.03, [1.0, 1.0, 1.0, alpha]);
            }
        }
        let Some(roc) = rules.roc() else { return };
        let (w, h, lane) = (rules.width as f32, rules.height as f32, roc.lane as f32 + 0.5);
        let edge = match roc.side { Dir::Left => Vec2::new(0.0, lane), Dir::Right => Vec2::new(w, lane), Dir::Down => Vec2::new(lane, 0.0), Dir::Up => Vec2::new(lane, h) };
        let since = rules.now - roc.since;
        let (at, ahead, beat) = match roc.mood {
            Soars::Falls | Soars::Stunned => (middle(roc.nest), Vec2::X, -0.35),
            Soars::Calls => (middle(roc.nest), Vec2::NEG_Y, (time * 7.0).sin()),
            Soars::Dives => (edge - way(roc.side) * ((since - StrikeKind::Dive.warns()).max(0) as f32 / StrikeKind::Dive.pace() as f32 - 1.6), -way(roc.side), -0.5),
            _ => (edge + way(roc.side) * 1.2, -way(roc.side), (time * if roc.mood == Soars::Beats { 14.0 } else { 5.0 }).sin()),
        };
        let size = if roc.mood == Soars::Falls { 0.5 + 0.5 * (since as f32 / StrikeKind::Tumble.warns() as f32).min(1.0) } else { 1.0 };
        let (dark, pale) = if rules.now - roc.hurt_at < 150 { (rgb(230, 170, 190), rgb(255, 220, 220)) } else { (rgb(34, 52, 112), rgb(92, 142, 226)) };
        let place = |along: f32, across: f32| at + (ahead * along + ahead.perp() * across) * size;
        for k in 0..4 {
            self.dot(place(-1.0 - 0.32 * k as f32, 0.0), Vec2::splat((0.40 - 0.05 * k as f32) * size), if k % 2 == 0 { dark } else { pale });
        }
        for side in [-1.0, 1.0] {
            for k in 0..6 {
                let k = k as f32;
                let back = 0.25 - 0.05 * k * k * (0.8 + 0.3 * beat);
                self.dot(place(back, side * (0.55 + 0.36 * k)), Vec2::splat((0.46 - 0.05 * k) * size), if k as i32 % 2 == 0 { dark } else { pale });
            }
        }
        self.dot(place(0.0, 0.0), Vec2::splat(0.78 * size), dark);
        self.dot(place(0.70, 0.0), Vec2::splat(0.46 * size), rgb(240, 240, 246));
        self.dot(place(1.05, 0.0), Vec2::splat(0.36 * size), dark);
        self.dot(place(1.42, 0.0), Vec2::splat(0.18 * size), rgb(255, 190, 40));
        let eyes = if roc.is_angry() { rgb(255, 60, 40) } else { rgb(255, 214, 60) };
        for side in [-0.18, 0.18] {
            self.dot(place(1.14, side), Vec2::splat(0.09 * size), eyes);
        }
    }

    /// Ducks, seats, hats, and the one below them.
    fn fair(&mut self, rules: &Rules) {
        let middle = |pos: Pos| Vec2::new(pos.x as f32, pos.y as f32) + 0.5;
        for s in &rules.spells {
            let left = 1.0 - (rules.now - s.since) as f32 / SPELL_LASTS_MS as f32;
            for k in 0..=16 {
                self.dot(middle(s.from).lerp(middle(s.to), k as f32 / 16.0), Vec2::splat(0.10 * left), [0.90, 0.60, 1.0, left.clamp(0.0, 1.0)]);
            }
        }
        if let Some(gallery) = rules.gallery() {
            for d in &gallery.ducks {
                let (pos, offset) = d.place(rules.now);
                let at = middle(pos) + Vec2::new(offset.x as f32, offset.y as f32) / TILE as f32;
                let ahead = if d.lane.dir == Dir::Left { -1.0 } else { 1.0 };
                let (coat, beak) = match d.kind {
                    DuckKind::Tin => (rgb(250, 200, 20), rgb(255, 110, 20)),
                    DuckKind::Gold => (rgb(255, 232, 120), rgb(240, 150, 20)),
                    DuckKind::Black => (rgb(34, 34, 42), rgb(220, 40, 30)),
                };
                // One that has been hit lies flat.
                let high = d.hit_at.map_or(1.0, |t| (1.0 - (rules.now - t) as f32 / FALLEN_MS as f32).max(0.15));
                self.dot(at + Vec2::new(ahead * 0.44, 0.24 * high), Vec2::new(0.12, 0.07 * high), beak);
                self.dot(at + Vec2::new(-ahead * 0.06, -0.08), Vec2::new(0.38, 0.27 * high), coat);
                self.dot(at + Vec2::new(ahead * 0.22, 0.24 * high), Vec2::new(0.20, 0.20 * high), coat);
                self.dot(at + Vec2::new(ahead * 0.27, 0.28 * high), Vec2::splat(0.05), if d.kind == DuckKind::Black { WHITE } else { rgb(20, 14, 10) });
                self.dot(at + Vec2::new(-ahead * 0.06, -0.08), Vec2::new(0.15, 0.15 * high), WHITE);
                self.dot(at + Vec2::new(-ahead * 0.06, -0.08), Vec2::new(0.09, 0.09 * high), rgb(220, 30, 30));
            }
        }
        if let Some(party) = rules.party() {
            for seat in &party.seats {
                let beat = 0.04 * (rules.now as f32 / 90.0).sin();
                let colour = match seat.taken { None => rgb(255, 206, 60), Some(Sitter::Player(_)) => rgb(80, 230, 100), Some(Sitter::Clown) => rgb(240, 60, 50) };
                self.dot(middle(seat.pos), Vec2::splat(0.48 + beat), [colour[0], colour[1], colour[2], 0.45]);
                self.dot(middle(seat.pos), Vec2::splat(0.34 + beat), colour);
                self.dot(middle(seat.pos), Vec2::splat(0.20), rgb(255, 250, 230));
            }
        }
        let Some(show) = rules.show() else { return };
        if show.is_out() {
            let at = middle(show.pos);
            let is_hurt = rules.now - show.hurt_at < 150;
            self.dot(at - Vec2::Y * 0.45, Vec2::new(0.72, 0.62), if is_hurt { rgb(255, 160, 140) } else { rgb(206, 26, 34) });
            self.slab(Rect::from_center_half_size(at - Vec2::Y * 0.40, Vec2::new(0.14, 0.50)), 0.05, WHITE);
            self.dot(at + Vec2::Y * 0.30, Vec2::splat(0.42), rgb(246, 204, 170));
            for side in [-1.0, 1.0] {
                self.dot(at + Vec2::new(side * 0.15, 0.36), Vec2::splat(0.07), rgb(20, 14, 20));
                self.dot(at + Vec2::new(side * 0.17, 0.14), Vec2::new(0.18, 0.06), rgb(20, 14, 20));
            }
            self.slab(Rect::from_center_half_size(at + Vec2::Y * 0.60, Vec2::new(0.58, 0.07)), 0.05, rgb(24, 22, 30));
            self.slab(Rect::from_center_half_size(at + Vec2::Y * 0.92, Vec2::new(0.36, 0.34)), 0.05, rgb(24, 22, 30));
            self.slab(Rect::from_center_half_size(at + Vec2::Y * 0.72, Vec2::new(0.37, 0.07)), 0.0, rgb(206, 26, 34));
        }
        for hat in &show.hats {
            let at = middle(hat.from).lerp(middle(hat.to), hat.along(rules.now));
            self.dot(at, Vec2::splat(1.42), rgb(24, 22, 30));
            self.dot(at, Vec2::splat(1.24), rgb(52, 48, 62));
            self.dot(at, Vec2::splat(1.04), rgb(206, 26, 34));
            self.dot(at, Vec2::splat(0.92), rgb(34, 32, 42));
        }
    }

    /// From above: tail, body, head, stripes, eyes and teeth.
    fn tyrant(&mut self, at: Vec2, ahead: Vec2, size: f32, gape: f32, is_hurt: bool) {
        let side = ahead.perp();
        let place = |along: f32, across: f32| at + (ahead * along + side * across) * size;
        // How far something reaches along the board's edges.
        let half = |along: f32, across: f32| (ahead.abs() * along + side.abs() * across) * size;
        let (back, stripe) = if is_hurt { (rgb(236, 150, 110), rgb(170, 60, 40)) } else { (rgb(120, 132, 52), rgb(52, 60, 26)) };
        for k in 0..5 {
            let k = k as f32;
            self.dot(place(-1.2 - 0.33 * k, 0.0), half(0.30, 0.42 - 0.075 * k), if k as i32 % 2 == 0 { stripe } else { back });
        }
        for across in [-0.72, 0.72] {
            self.dot(place(-0.25, across), half(0.42, 0.24), stripe);
        }
        self.dot(place(-0.25, 0.0), half(0.98, 0.70), back);
        for along in [-0.75, -0.25, 0.25] {
            self.dot(place(along, 0.0), half(0.10, 0.58), stripe);
        }
        // The mouth, open to both sides of the snout.
        self.dot(place(1.10, 0.0), half(0.56, 0.36 + 0.14 * gape), rgb(150, 24, 24));
        for k in 0..4 {
            for across in [-1.0, 1.0] {
                self.dot(place(0.86 + 0.20 * k as f32, across * (0.34 + 0.12 * gape)), Vec2::splat(0.07 * size), WHITE);
            }
        }
        self.dot(place(0.98, 0.0), half(0.62, 0.36), back);
        for across in [-0.24, 0.24] {
            self.dot(place(0.78, across), Vec2::splat(0.10 * size), rgb(255, 214, 30));
            self.dot(place(0.82, across), Vec2::splat(0.05 * size), rgb(10, 10, 10));
        }
    }

    /// Something with round corners, in tiles.
    fn slab(&mut self, area: Rect, round: f32, colour: Rgba) {
        let place = |p: Vec2| self.corner + p * self.tile;
        self.canvas.fill_round(Rect::from_corners(place(area.min), place(area.max)), round * self.tile.min_element(), colour);
    }

    /// What is around a board that has been cut out of the ground: more of the ground, a ship, and the way on.
    fn around(&mut self, rules: &Rules, room: Vec2) {
        let Some(coop) = &rules.coop else { return };
        if rules.level != Level::PlanetCoop {
            let [r, g, b] = match (rules.level, coop.stage) {
                (Level::PirateCoop, _) => [0.04, 0.17, 0.27],
                (Level::DragonCoop, 0) => [0.06, 0.09, 0.07],
                (Level::DragonCoop, _) | (Level::ValleyCoop, 2) => [0.20, 0.05, 0.02],
                (Level::ValleyCoop, 0) => [0.05, 0.13, 0.05],
                (Level::ToyCoop, 1) => [0.05, 0.12, 0.24],
                (Level::ToyCoop, 2) => [0.13, 0.06, 0.16],
                (Level::FactoryCoop, _) => [0.08, 0.09, 0.12],
                (Level::TempleCoop, 0) => [0.05, 0.22, 0.27],
                (Level::TempleCoop, 1) => [0.03, 0.12, 0.20],
                (Level::TempleCoop, _) => [0.01, 0.02, 0.06],
                (Level::SkyCoop, 0) => [0.42, 0.62, 0.82],
                (Level::SkyCoop, 1) => [0.07, 0.08, 0.14],
                (Level::SkyCoop, _) => [0.44, 0.30, 0.38],
                (Level::CarnivalCoop, _) => [0.10, 0.06, 0.13],
                _ => [0.12, 0.10, 0.09],
            };
            return self.canvas.fill(0.0, 0.0, room.x, room.y, [r, g, b, 1.0]);
        }
        let [r, g, b, _] = tint(rules);
        let dim = if coop.stage == 0 { 0.52 } else { 0.24 };
        let from = ((Vec2::ZERO - self.corner) / self.tile).floor().as_ivec2();
        let to = ((room - self.corner) / self.tile).ceil().as_ivec2();
        for x in from.x..to.x {
            for y in from.y..to.y {
                if rules.square(Pos::new(x, y)).is_none_or(|s| s.is_outside) {
                    // Rocks here and there, always in the same places.
                    let frame = if (x * 7 + y * 13 + x * y).rem_euclid(if coop.stage == 0 { 9 } else { 2 }) == 0 { 6 + (x + y).rem_euclid(3) as usize } else { 1 };
                    self.draw("World5", frame, x as f32, y as f32, [r * dim, g * dim, b * dim, 1.0]);
                }
            }
        }
        if let Some(exit) = coop.exit() {
            let (from, to) = (Vec2::new(exit.from.x as f32, exit.from.y as f32), Vec2::new(exit.to.x as f32 + 1.0, exit.to.y as f32 + 1.0));
            let is_up = coop.stage == 0;
            let deep = if is_up { Vec2::Y * 1.6 } else { Vec2::X * 1.6 };
            let edge = if is_up { Vec2::X * 0.7 } else { Vec2::Y * 0.7 };
            for (more, colour) in [(1.0, rgb(58, 46, 70)), (0.45, rgb(86, 72, 100)), (0.0, [0.02, 0.01, 0.03, 1.0])] {
                self.slab(Rect::from_corners(from + deep * 0.55 - edge * more, to + deep * (0.45 + 0.35 * more) + edge * more), 1.1, colour);
            }
        }
        if coop.stage != 0 {
            return;
        }
        // Soot, legs, hull, nose, belt, windows, and the lift with its door.
        for (size, alpha) in [(4.4, 0.22), (3.4, 0.30), (2.3, 0.40)] {
            self.slab(Rect::from_center_half_size(Vec2::new(-0.3, 6.0), Vec2::new(size, size * 0.72)), size * 0.72, [0.02, 0.01, 0.02, alpha]);
        }
        for x in [-2.9, -0.7, 1.5] {
            self.slab(Rect::from_center_half_size(Vec2::new(x, 6.0), Vec2::new(0.18, 0.9)), 0.1, rgb(120, 126, 140));
            self.slab(Rect::from_center_half_size(Vec2::new(x, 5.15), Vec2::new(0.48, 0.16)), 0.15, rgb(60, 62, 70));
        }
        let steps = 7;
        for k in 0..=steps {
            // Narrower and narrower towards the tip.
            let t = k as f32 / steps as f32;
            let half = 2.35 * (1.0 - t.powf(1.9)).max(0.03).sqrt();
            self.slab(Rect::new(-0.7 - half, 6.4, -0.7 + half, 15.6 + 4.6 * t), half.min(1.0), rgb(214, 218, 228));
        }
        self.slab(Rect::new(-3.05, 6.4, -2.45, 15.4), 0.3, rgb(178, 184, 198));
        self.slab(Rect::new(-3.05, 6.4, 1.65, 7.3), 0.2, rgb(138, 144, 158));
        for k in 0..8 {
            self.slab(Rect::from_corners(Vec2::new(-2.98 + 0.58 * k as f32, 14.4), Vec2::new(-2.46 + 0.58 * k as f32, 15.4)), 0.06, rgb(28, 44, 100));
        }
        for k in 0..5 {
            self.slab(Rect::from_center_half_size(Vec2::new(-2.3 + 0.8 * k as f32, 16.6), Vec2::new(0.22, 0.30)), 0.15, rgb(255, 216, 130));
        }
        self.slab(Rect::new(-0.5, 11.1, 1.1, 13.0), 0.1, rgb(40, 40, 48));
        for x in [-0.35, 0.95] {
            self.slab(Rect::from_corners(Vec2::new(x - 0.05, 4.3), Vec2::new(x + 0.05, 13.0)), 0.02, rgb(236, 190, 40));
        }
        self.slab(Rect::new(-0.7, 4.15, 1.3, 4.75), 0.1, rgb(236, 190, 40));
        self.slab(Rect::new(-0.55, 4.35, 1.15, 4.75), 0.06, rgb(66, 66, 76));
    }

    fn player(&mut self, rules: &Rules, slot: usize, player: &Player, spot: Vec2) {
        if player.is_alive() && player.is_rabbit(rules.now) {
            // The rabbit itself is one of the others. This is whose it is.
            return self.dot(spot + Vec2::new(0.5, 0.62), Vec2::splat(0.12), hud::COLOURS[slot]);
        }
        if let Some((fell, hole)) = player.fell.filter(|_| !player.is_alive() || player.is_falling(rules.now)) {
            let spot = Vec2::new(hole.x as f32, hole.y as f32);
            // Gets smaller, and is gone.
            let size = 1.0 - (rules.now - fell) as f32 / 500.0;
            if size > 0.0 {
                let look = Look { turn: size * 400.0, ..Look::posing(slot) };
                draw_person(self.canvas, self.atlas, look, self.corner + (spot + (1.0 - size) / 2.0) * self.tile, self.tile * size);
            }
            return;
        }
        if let Some(feast) = rules.feast.as_ref().filter(|_| player.is_alive()) {
            let is_glutton = rules.players.get(feast.glutton).is_some_and(|p| std::ptr::eq(p, player));
            let is_scary = feast.is_scary(rules.now);
            let colour = if is_glutton { WHITE } else if is_scary { [0.35, 0.50, 1.0, 1.0] } else { [1.0, 0.30, 0.22, 1.0] };
            let fears = is_scary && !is_glutton;
            let time = rules.now as f32 / 1000.0;
            let shake = if fears { Vec2::new(0.05 * (time * 61.0 + slot as f32).sin(), 0.02 * (time * 47.0).sin()) } else { Vec2::ZERO };
            self.picture(if is_glutton { item_frame(ItemKind::Glutton) } else { IMP }, spot + shake, 1.05, colour);
            if !is_glutton {
                self.dot(spot + shake + Vec2::new(0.5, 0.95), Vec2::splat(0.09), hud::COLOURS[slot]);
            }
            if fears {
                // Its grin has to go, and wails instead.
                for (half, colour) in [(Vec2::new(0.18, 0.14), colour), (Vec2::new(0.10, 0.09 + 0.02 * (time * 19.0).sin()), [0.04, 0.03, 0.12, 1.0])] {
                    let middle = spot + shake + Vec2::new(0.5, 0.43);
                    self.dot(middle, half, colour);
                }
            }
            // Tears run down from both eyes.
            for k in 0..if fears { 6 } else { 0 } {
                let t = (time * 1.15 + (k / 2) as f32 / 3.0 + 0.17 * (k % 2) as f32).fract();
                let middle = spot + shake + Vec2::new(if k % 2 == 0 { 0.36 } else { 0.64 }, 0.52 - 0.50 * t * t);
                let half = Vec2::new(0.045, 0.07) * (t * 5.0).min(1.0);
                self.dot(middle, half, [0.55, 0.90, 1.0, 1.0]);
            }
            return;
        }
        let frozen = player.is_frozen(rules.now);
        let (frame, turn) = match player.slipping.filter(|_| frozen) {
            Some(Dir::Up | Dir::Left) => (10, -90.0),
            Some(Dir::Down | Dir::Right) => (4, 90.0),
            None if !player.is_alive() => (12, 0.0),
            None => {
                let first = match player.facing {
                    Dir::Up => 0,
                    Dir::Right => 3,
                    Dir::Down => 6,
                    Dir::Left => 9,
                };
                (first + player.stride as usize, 0.0)
            }
        };
        let skin = if player.is_sick() && rules.now % 400 > 200 {
            [1.0, 0.0, 0.0, 1.0]
        } else if player.undead.is_some() {
            [0.45, 0.75, 0.35, 1.0]
        } else if player.iced && frozen {
            [0.0, 0.0, 1.0, 1.0]
        } else {
            WHITE
        };
        let snow = rules.level == Level::Snow;
        let laser = player.item.kind == ItemKind::Laser && player.item.charges > 0;
        let at = self.corner + spot * self.tile;
        let look = Look { slot, frame, turn, skin, angel: player.has_angel, snow, laser };
        draw_person(self.canvas, self.atlas, look, at, self.tile);
        let holds_shell = player.item.kind == ItemKind::TurtleShell;
        for (shown, kind, at, size) in [
            (holds_shell && player.is_alive(), ItemKind::TurtleShell, Vec2::new(-0.30, -0.25), 0.45),
            (player.is_ghostly(rules.now) && player.is_alive(), ItemKind::Ghost, Vec2::new(0.30, 0.25), 0.45),
        ] {
            if shown {
                self.sign(kind, spot + at, size, WHITE);
            }
        }
        if player.alien.is_some() && player.is_alive() && rules.now % 600 > 200 {
            let at = self.corner + (spot + Vec2::new(0.36, 0.52)) * self.tile;
            self.canvas.fill_round(Rect::from_corners(at, at + 0.28 * self.tile), 0.12 * self.tile.min_element(), [0.55, 0.9, 0.25, 1.0]);
        }
        if player.is_werewolf() && player.is_alive() {
            self.head(spot + Vec2::new(0.2, 0.45), 0.6);
        }
    }

    /// All there is of a werewolf in this look so far.
    fn head(&mut self, spot: Vec2, size: f32) {
        let (at, size) = (self.corner + spot * self.tile, self.tile * size);
        self.canvas.draw(self.atlas.frame("Items", item_frame(ItemKind::WerewolfHead)), at.x, at.y, size.x, size.y, WHITE);
    }

    fn bomb(&mut self, now: i64, bomb: &Bomb, spot: Vec2) {
        if bomb.digs {
            // Shakes, and gets a little smaller as it goes down.
            let age = (now - bomb.placed_at) as f32 / 1000.0;
            let at = spot + Vec2::new(0.03 * (age * 60.0).sin(), 0.0);
            return self.sign(ItemKind::BunkerBuster, at, 0.95 - 0.12 * age.min(3.0), WHITE);
        }
        let frame = [2, 1, 0, 1][((now - bomb.placed_at) / 250 % 4) as usize];
        let name = if bomb.kind == ItemKind::Detonator { "Detonator" } else { "Bomb" };
        if bomb.shelled {
            // It swells as the others do.
            let size = [1.06, 1.13, 1.20][frame];
            let at = self.corner + (spot + Vec2::splat((1.0 - size) / 2.0)) * self.tile;
            return self.canvas.draw(self.atlas.frame("Items", ARMOR_FRAME), at.x, at.y, self.tile.x * size, self.tile.y * size, WHITE);
        }
        self.draw(name, frame, spot.x, spot.y, WHITE);
    }

    fn angel(&mut self, rules: &Rules, angel: &Angel) {
        let (target, top) = (angel.target.y as f32, rules.height as f32 + 1.0);
        let along = |length: i64| ((rules.now - angel.since) as f32 / length as f32).clamp(0.0, 1.0);
        let y = match angel.phase {
            AngelPhase::Arriving => -1.0 + (target + 1.0) * along(Angel::ARRIVE_MS),
            AngelPhase::Waiting | AngelPhase::Fired => target,
            AngelPhase::Leaving => target + (top - target) * along(Angel::LEAVE_MS),
        };
        // Twice the size of a tile.
        let at = self.corner + Vec2::new(angel.target.x as f32 - 0.5, y - 0.5) * self.tile;
        self.canvas.draw(self.atlas.frame("Angel", 0), at.x, at.y, self.tile.x * 2.0, self.tile.y * 2.0, WHITE);
    }

    fn explosion(&mut self, explosion: &Explosion) {
        let fading = 8 - explosion.strength.clamp(1, 8) as usize;
        let frame = fading
            + match explosion.shape {
                Shape::Vertical => 0,
                Shape::Cross => 8,
                Shape::Horizontal => 16,
            };
        let (name, colour) = match explosion.kind {
            ExplosionKind::Flamethrower => ("ExplosionWhite", [1.0, 0.5, 0.0, 1.0]),
            ExplosionKind::Laser => ("ExplosionWhite", [0.0, 1.0, 0.0, 1.0]),
            ExplosionKind::Angel => ("ExplosionAngel", WHITE),
            ExplosionKind::Blue => ("ExplosionBlue", WHITE),
            ExplosionKind::Normal | ExplosionKind::Rocket | ExplosionKind::Aura => ("Explosion", WHITE),
        };
        self.draw(name, frame, explosion.pos.x as f32, explosion.pos.y as f32, colour);
    }
}

#[derive(Clone, Copy)]
pub struct Look {
    pub slot: usize,
    pub frame: usize,
    pub turn: f32,
    pub skin: Rgba,
    pub angel: bool,
    pub snow: bool,
    pub laser: bool,
}

impl Look {
    /// Standing still and looking at you.
    pub fn posing(slot: usize) -> Self {
        Look { slot, frame: 6, turn: 0.0, skin: WHITE, angel: false, snow: false, laser: false }
    }
}

pub fn draw_person(canvas: &mut Canvas, atlas: &Atlas, look: Look, at: Vec2, size: Vec2) {
    let [dark, light, hat] = PLAYER_COLOURS[look.slot];
    for (layer, shown, colour) in [
        ("Char_Old_Man_0_NC", true, look.skin),
        ("Char_Old_Man_1_C0", true, dark),
        ("Char_Old_Man_2_C0", true, dark),
        ("Char_Old_Man_3_C1", true, light),
        ("Char_Old_Man_4_C1", true, light),
        ("Char_Old_Man_5_NC_AngelEyes", look.angel, look.skin),
        ("Char_Old_Man_6_NC_WinterHat", look.snow, look.skin),
        ("Char_Old_Man_7_C2_WinterHat", look.snow, hat),
        ("Char_Old_Man_8_NC_LaserSpecs", look.laser, look.skin),
    ] {
        if shown {
            canvas.draw_turned(atlas.frame(layer, look.frame), at.x, at.y, size.x, size.y, look.turn, colour);
        }
    }
}

/// These columns and rows of a round that nobody plays, from `corner` on.
pub fn draw_sample(canvas: &mut Canvas, atlas: &Atlas, rules: &Rules, columns: Range<i32>, rows: Range<i32>, corner: Vec2, tile: Vec2) {
    let corner = corner - Vec2::new(columns.start as f32, rows.start as f32) * tile;
    let mut board = Board { canvas, atlas, corner, tile };
    board.squares(rules, columns.clone(), rows.clone());
    for (slot, player) in rules.players.iter().enumerate().filter(|(_, p)| columns.contains(&p.pos.x) && rows.contains(&p.pos.y)) {
        board.player(rules, slot, player, Vec2::new(player.pos.x as f32, player.pos.y as f32));
    }
}

/// Where the classic look has the board of a round, of which it may not show everything.
pub fn fit_board(canvas: Vec2, rules: &Rules, eye: &Eye) -> (Vec2, Vec2) {
    let area = eye.area(rules);
    let (tile, corner) = fit(canvas - Vec2::Y * BAR, area.size());
    (tile, corner - area.min * tile)
}

/// The largest square tiles that fit, and the bottom left corner that puts the board in the middle.
fn fit(space: Vec2, board: Vec2) -> (Vec2, Vec2) {
    let mut tile = space / board;
    // The original stretched them to fill the screen, which only comparisons with it still do.
    if !exact() {
        tile = Vec2::splat(tile.min_element());
    }
    (tile, (space - tile * board) / 2.0)
}

#[allow(clippy::too_many_arguments)]
pub fn draw(
    mut canvas: ResMut<Canvas>,
    round: Res<Round>,
    atlas: Res<Atlas>,
    fonts: Res<Fonts>,
    settings: Res<Settings>,
    session: Res<Scores>,
    menu: Res<Menu>,
    eye: Res<Eye>,
    scene: Option<Res<crate::scene::Stage>>,
) {
    let Some(rules) = &round.rules else { return };
    let between = eye::darkness(rules);
    // Under the cards, which still count when the round is over.
    let dark = menu.shade(&round);
    let shade = |canvas: &mut Canvas| {
        for dark in [between, dark] {
            if dark > 0.0 {
                canvas.fill(0.0, 0.0, canvas.size.x, canvas.size.y, [0.0, 0.0, 0.0, dark]);
            }
        }
    };
    if let Some(stage) = scene.filter(|stage| stage.is_shown()) {
        // The 3D look shows everything but this.
        let light = stage.mood.bar;
        shade(&mut canvas);
        hud::draw(&mut canvas, &atlas, &fonts, &round, rules, &settings, &session, &menu.party, light);
        return;
    }
    if rules.level == Level::BoomBoom {
        canvas.backdrop();
    }

    let foot = Vec2::Y * canvas.foot;
    let space = canvas.size - Vec2::Y * BAR;
    let (tile, mut corner) = fit_board(canvas.size - foot, rules, &eye);
    corner += foot;
    if rules.level == Level::BoomBoom {
        // The other levels have black around them, but this one can be seen through.
        let (end, dark) = (space - corner + foot, [0.0, 0.0, 0.0, 0.7]);
        canvas.fill(0.0, 0.0, space.x, corner.y, dark);
        canvas.fill(0.0, end.y, space.x, space.y + BAR - end.y, dark);
        canvas.fill(0.0, corner.y, corner.x, end.y - corner.y, dark);
        canvas.fill(end.x, corner.y, corner.x, end.y - corner.y, dark);
    }
    if let Some(quake) = &rules.quake {
        let along = (rules.now - quake.since) as f32 / 1000.0;
        let strength = if quake.shuffled { 1.0 - along } else { along };
        // By the round's clock, so that it stops when the round is paused.
        let mut jolt = Dice(Rng::new(rules.now as u64));
        corner += Vec2::new(0.5 - jolt.unit(), 0.5 - jolt.unit()) * strength * tile;
    }
    let mut board = Board { canvas: &mut canvas, atlas: &atlas, corner, tile };
    board.around(rules, space);
    if rules.feast.is_some() { board.feast_squares(rules) } else { board.squares(rules, 0..rules.width, 0..rules.height) }
    let spots = round.spots();
    for (i, player) in rules.players.iter().enumerate() {
        match round.slot(i) {
            _ if rules.is_left_behind(i) => {}
            Some(slot) => board.player(rules, slot, player, spots.players[i]),
            None => board.boss(rules, player, spots.players[i]),
        }
    }
    board.others(rules, &spots.walkers(rules));
    if rules.feast.is_none() {
        board.giants(rules);
        board.toys(rules, &fonts);
        board.works(rules);
        board.sea(rules);
        board.sky(rules);
        board.fair(rules);
        board.beacons(rules);
        board.perils(rules);
    }
    for (rocket, (_, spot)) in rules.rockets.iter().zip(&spots.rockets) {
        board.draw("Rocket", rocket.heading as usize, spot.x, spot.y, WHITE);
    }
    for (bomb, (_, spot)) in rules.bombs.iter().zip(&spots.bombs) {
        board.bomb(rules.now, bomb, *spot);
    }
    if let Some(spot) = spots.wolf {
        board.head(spot, 1.0);
    }
    if let Some(angel) = &rules.angel {
        board.angel(rules, angel);
    }
    for explosion in &rules.explosions {
        board.explosion(explosion);
    }
    if settings.show_outlines {
        board.outlines(rules);
    }
    if rules.coop.is_some() {
        // What is there above the picture is behind the cards.
        canvas.fill(0.0, space.y, space.x, BAR, [0.0, 0.0, 0.0, 1.0]);
    }
    shade(&mut canvas);
    hud::draw(&mut canvas, &atlas, &fonts, &round, rules, &settings, &session, &menu.party, 1.0);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tiles_are_square_and_the_board_is_in_the_middle() {
        for (space, board) in [((1920, 1006), (21, 11)), ((2560, 1006), (21, 11)), ((1920, 1006), (99, 5)), ((1920, 3000), (13, 7))] {
            let vec = |(x, y)| Vec2::new(x as f32, y as f32);
            let (space, board) = (vec(space), vec(board));
            let (tile, corner) = fit(space, board);
            assert_eq!(tile.x, tile.y);
            let border = space - tile * board;
            assert!(border.min_element().abs() < 0.01 && border.max_element() >= -0.01, "{border}");
            assert!((corner * 2.0 - border).length() < 0.01);
        }
    }
}
