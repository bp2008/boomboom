//! The original look: flat pixel art and a bar of health meters.

use crate::{
    canvas::{Atlas, Canvas, Fonts, Rgba, WHITE, exact, rgb},
    round::{Dice, Round},
    settings::{Scores, Settings},
};
use bevy::prelude::*;
use std::ops::Range;
use boomboom_rules::{
    Angel, AngelPhase, Bomb, Dir, Explosion, ExplosionKind, ItemKind, Level, MAX_PLAYERS, Player, Rng, Shape, Tile,
    World as Rules,
};

/// Height of the bar at the top.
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

    fn squares(&mut self, rules: &Rules, columns: Range<i32>) {
        const LEVELS: [&str; 7] = ["World0", "World1", "World2", "World3", "World4", "World5", "World6"];
        let level = LEVELS[rules.level as usize];
        // 0, 1, 2, 1 and round again.
        let sway = |ms: i64| [0, 1, 2, 1][(rules.now / ms % 4) as usize];
        for (pos, square) in rules.squares().filter(|(pos, _)| columns.contains(&pos.x)) {
            let (x, y) = (pos.x as f32, pos.y as f32);
            let frame = match square.tile {
                Tile::Empty => 1,
                Tile::Hammered => 2,
                Tile::Block => 6 + square.block_look as usize,
                Tile::Barrier => {
                    3 + match rules.level {
                        Level::Desert => sway(125),
                        Level::Temple => sway(375),
                        Level::Wasteland | Level::BoomBoom => square.barrier_look as usize,
                        Level::Forest | Level::Retro | Level::Snow => (rules.now / 125 % 2) as usize,
                    }
                }
            };
            self.draw(level, frame, x, y, WHITE);
            if square.tile == Tile::Empty && square.banana_peel {
                self.draw("BananaPeel", 0, x, y, WHITE);
            }
            if square.item.kind != ItemKind::None {
                self.draw("Items", item_frame(square.item.kind), x, y, WHITE);
            }
        }
    }

    fn player(&mut self, rules: &Rules, slot: usize, player: &Player, spot: Vec2) {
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
    }

    fn bomb(&mut self, now: i64, bomb: &Bomb, spot: Vec2) {
        let frame = [2, 1, 0, 1][((now - bomb.placed_at) / 250 % 4) as usize];
        let name = if bomb.kind == ItemKind::Detonator { "Detonator" } else { "Bomb" };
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

/// These columns of a round that nobody plays, from `corner` on.
pub fn draw_sample(canvas: &mut Canvas, atlas: &Atlas, rules: &Rules, columns: Range<i32>, corner: Vec2, tile: Vec2) {
    let corner = corner - Vec2::X * columns.start as f32 * tile;
    let mut board = Board { canvas, atlas, corner, tile };
    board.squares(rules, columns.clone());
    for (slot, player) in rules.players.iter().enumerate().filter(|(_, p)| columns.contains(&p.pos.x)) {
        board.player(rules, slot, player, Vec2::new(player.pos.x as f32, player.pos.y as f32));
    }
}

fn draw_bar(canvas: &mut Canvas, fonts: &Fonts, round: &Round, rules: &Rules, settings: &Settings, session: &Scores) {
    let Vec2 { x: width, y: height } = canvas.size;
    let (edge, rim, face) = (rgb(66, 70, 132), rgb(88, 90, 154), rgb(99, 101, 165));
    canvas.fill(0.0, height - BAR + 8.0, width, BAR - 16.0, face);
    canvas.fill(0.0, height - BAR + 4.0, width, 4.0, rim);
    canvas.fill(0.0, height - 8.0, width, 4.0, rim);
    canvas.fill(0.0, height - BAR, width, 4.0, edge);
    canvas.fill(0.0, height - 4.0, width, 4.0, edge);

    let y = height - ((BAR - 8.0) - (BAR - 16.0 - 24.0) / 2.0);
    // More than four players share the bar with narrower meters.
    let players = rules.players.len();
    let (room, before) = if players > 4 { ((width - 130.0) / players as f32, 84.0) } else { (width / 4.0, 136.0) };
    let meter = (room - before - 20.0).min(200.0);
    for (i, player) in rules.players.iter().enumerate() {
        let slot = round.slots[i];
        let left = room * i as f32;
        let x = left + before;
        let name = &round.names[slot];
        // The name goes below the meter, which makes room for it.
        let y = if name.is_empty() { y } else { y + 11.0 };
        if !name.is_empty() {
            let (font, name) = (&fonts.plain, name.to_string());
            font.draw_scaled(canvas, &name, x, y - 5.0, font.fit(&name, meter + 8.0, 0.36), WHITE);
        }
        canvas.fill(x, y + 20.0, meter + 4.0, 4.0, edge);
        canvas.fill(x + meter + 4.0, y + 4.0, 4.0, 20.0, rgb(44, 50, 110));
        canvas.fill(x + 4.0, y, meter + 4.0, 4.0, rgb(150, 155, 210));
        canvas.fill(x + 4.0, y + 4.0, player.health as f32 / 100.0 * meter, 16.0, METER_COLOURS[slot]);
        if settings.show_scores {
            fonts.fancy.draw(canvas, &round.wins(session, slot).to_string(), left + 6.0, height - 12.0, METER_COLOURS[slot]);
        }
    }
    if settings.show_scores {
        fonts.fancy.draw(canvas, &session.ties.to_string(), width - 120.0, height - 12.0, [0.25, 0.25, 0.25, 1.0]);
    }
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

pub fn draw(
    mut canvas: ResMut<Canvas>,
    round: Res<Round>,
    atlas: Res<Atlas>,
    fonts: Res<Fonts>,
    settings: Res<Settings>,
    session: Res<Scores>,
    scene: Option<Res<crate::scene::Stage>>,
) {
    let Some(rules) = &round.rules else { return };
    if scene.is_some_and(|stage| stage.is_shown()) {
        // The 3D look shows everything but this.
        return draw_bar(&mut canvas, &fonts, &round, rules, &settings, &session);
    }
    if rules.level == Level::BoomBoom {
        canvas.backdrop();
    }

    let space = canvas.size - Vec2::new(0.0, BAR);
    let (tile, mut corner) = fit(space, Vec2::new(rules.width as f32, rules.height as f32));
    if rules.level == Level::BoomBoom {
        // The other levels have black around them, but this one can be seen through.
        let (end, shade) = (space - corner, [0.0, 0.0, 0.0, 0.7]);
        canvas.fill(0.0, 0.0, space.x, corner.y, shade);
        canvas.fill(0.0, end.y, space.x, corner.y, shade);
        canvas.fill(0.0, corner.y, corner.x, end.y - corner.y, shade);
        canvas.fill(end.x, corner.y, corner.x, end.y - corner.y, shade);
    }
    if let Some(quake) = &rules.quake {
        let along = (rules.now - quake.since) as f32 / 1000.0;
        let strength = if quake.shuffled { 1.0 - along } else { along };
        // By the round's clock, so that it stops when the round is paused.
        let mut jolt = Dice(Rng::new(rules.now as u64));
        corner += Vec2::new(0.5 - jolt.unit(), 0.5 - jolt.unit()) * strength * tile;
    }
    let mut board = Board { canvas: &mut canvas, atlas: &atlas, corner, tile };
    board.squares(rules, 0..rules.width);
    let spots = round.spots();
    for (i, player) in rules.players.iter().enumerate() {
        board.player(rules, round.slots[i], player, spots.players[i]);
    }
    for (rocket, (_, spot)) in rules.rockets.iter().zip(&spots.rockets) {
        board.draw("Rocket", rocket.heading as usize, spot.x, spot.y, WHITE);
    }
    for (bomb, (_, spot)) in rules.bombs.iter().zip(&spots.bombs) {
        board.bomb(rules.now, bomb, *spot);
    }
    if let Some(angel) = &rules.angel {
        board.angel(rules, angel);
    }
    for explosion in &rules.explosions {
        board.explosion(explosion);
    }
    draw_bar(&mut canvas, &fonts, &round, rules, &settings, &session);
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
