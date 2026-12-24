//! What of the board is in the picture. On most levels that is all of it. Where the players are on their way
//! somewhere together, it follows them, and goes further away the further they are apart. It does not do so all the
//! time: it stays where it is until somebody comes close to its edge, and then makes one move that leaves them room.
//!
//! Both looks use this: [`crate::classic`] fits it into the window, and the camera of [`crate::scene`] looks at it.

use crate::{canvas::Canvas, classic::BAR, round::Round, scene};
use bevy::prelude::*;
use boomboom_rules::{Coop, LEAVE_MS, World as Rules};

/// How much is seen around the outermost players of those the picture follows when it has moved, in tiles.
const AROUND: Vec2 = Vec2::new(8.5, 5.0);
/// It moves when one of them gets closer to its edge than this.
const CLOSE: Vec2 = Vec2::new(3.0, 2.5);
/// So much further it goes than it would have to, the way they are going.
const AHEAD: f32 = 5.0;
/// It comes closer again once it could be so much narrower, for so many seconds.
const TOO_WIDE: f32 = 1.2;
const WAITS: f32 = 2.5;
/// So far behind the ends of the board it may show, to the sides, below and above.
const BEYOND: [f32; 3] = [3.0, 1.0, 1.8];
/// How fast it moves then. It starts and stops gently.
const SPEED: f32 = 4.5;
/// How long it takes to get dark at the end of a stage, and light again.
const FADES_MS: f32 = 650.0;

#[derive(Resource, Default)]
pub struct Eye {
    /// In tiles from the lower left corner of the board, up to the far corner of the last one.
    area: Rect,
    /// Where it is going, and how fast its two corners move.
    aim: Rect,
    speed: [Vec2; 2],
    /// For how long it has been too wide.
    wide_for: f32,
    /// The shape of the window that is for.
    shape: f32,
    /// Which round and which stage of it that is.
    of: Option<(u32, u8)>,
}

/// All of a board.
pub fn whole(rules: &Rules) -> Rect {
    Rect::new(0.0, 0.0, rules.width as f32, rules.height as f32)
}

impl Eye {
    /// What of this round's board has to be seen.
    pub fn area(&self, rules: &Rules) -> Rect {
        if rules.coop.is_some() && !self.area.is_empty() { self.area } else { whole(rules) }
    }
    /// The same from the middle of the board to the middle of that, as x and z in the 3D look, and half its size.
    pub fn on_floor(&self, rules: &Rules) -> (Vec2, Vec2) {
        let area = self.area(rules);
        let off = area.center() - whole(rules).center();
        (Vec2::new(off.x, -off.y), area.half_size())
    }
}

/// All that may ever be seen.
fn bounds(rules: &Rules) -> Rect {
    let (board, [side, below, above]) = (whole(rules), BEYOND);
    Rect { min: board.min - Vec2::new(side, below), max: board.max + Vec2::new(side, above) }
}

/// The tiles of all who are followed.
fn people(rules: &Rules) -> Rect {
    let mut people = Rect::EMPTY;
    for player in rules.players.iter().filter(|p| !p.is_boss() && p.is_alive()) {
        people = people.union_point(Vec2::new(player.pos.x as f32 + 0.5, player.pos.y as f32 + 0.5));
    }
    if people.min.x > people.max.x {
        people = Rect::from_center_size(whole(rules).center(), Vec2::ZERO);
    }
    people
}

/// Where the picture wants to be. `shape` is how wide the free part of the window is for its height, and `ahead` how
/// much further it should go than to the middle between the players.
fn wanted(rules: &Rules, coop: &Coop, shape: f32, ahead: Vec2) -> Rect {
    if let Some(rect) = scene::overview(rules.level, coop.stage) {
        return rect;
    }
    let (people, bounds) = (people(rules), bounds(rules));
    // Never closer than all of the shorter side of the board, or everything would swing up and down all the time.
    let high = bounds.height().min(people.height() + 2.0 * AROUND.y).max(bounds.height().min(16.0));
    // A window is filled by this much of it, as things further back look smaller.
    let wide = (people.width() + 2.0 * AROUND.x).max(high * shape * 0.86).min(bounds.width());
    let half = Vec2::new(wide, high) / 2.0;
    // Those who are last must not be close to the edge after that.
    let room = (half - people.half_size() - CLOSE - 1.0).max(Vec2::ZERO);
    let middle = (people.center() + ahead.clamp(-room, room)).clamp(bounds.min + half, bounds.max - half);
    Rect::from_center_half_size(middle, half)
}

impl Eye {
    /// Moves on by some seconds.
    fn look(&mut self, rules: &Rules, coop: &Coop, shape: f32, dt: f32) {
        // Everybody with a little around them, but nothing that is never seen.
        let (people, bounds) = (people(rules), bounds(rules));
        let near = Rect { min: (people.min - CLOSE).max(bounds.min), max: (people.max + CLOSE).min(bounds.max) };
        let way = |is_low: bool, is_high: bool| f32::from(is_high) - f32::from(is_low);
        let out = Vec2::new(way(near.min.x < self.aim.min.x, near.max.x > self.aim.max.x), way(near.min.y < self.aim.min.y, near.max.y > self.aim.max.y));
        let is_out = near.min.cmplt(self.aim.min - 0.01).any() || near.max.cmpgt(self.aim.max + 0.01).any();
        let calm = wanted(rules, coop, shape, Vec2::ZERO);
        self.wide_for = if self.aim.width() > calm.width() * TOO_WIDE { self.wide_for + dt } else { 0.0 };
        if is_out && scene::overview(rules.level, coop.stage).is_none() || (shape - self.shape).abs() > 0.01 {
            self.aim = wanted(rules, coop, shape, out * AHEAD);
            (self.shape, self.wide_for) = (shape, 0.0);
        } else if self.wide_for > WAITS {
            (self.aim, self.wide_for) = (calm, 0.0);
        }
        // Like a weight on a spring that never swings past.
        let fade = (-SPEED * dt).exp();
        for (at, to, speed) in [(&mut self.area.min, self.aim.min, 0), (&mut self.area.max, self.aim.max, 1)] {
            let speed = &mut self.speed[speed];
            let off = *at - to;
            let pull = (*speed + off * SPEED) * dt;
            *speed = (*speed - pull * SPEED) * fade;
            *at = to + (off + pull) * fade;
        }
    }
}

pub fn follow(mut eye: ResMut<Eye>, round: Res<Round>, canvas: Res<Canvas>, time: Res<Time<Real>>) {
    let Some((rules, coop)) = round.rules.as_ref().and_then(|r| Some((r, r.coop.as_ref()?))) else {
        eye.of = None;
        return;
    };
    let this = (round.number, coop.stage);
    // It stays where it is if there is nobody left to follow.
    let is_anybody = rules.players.iter().any(|p| !p.is_boss() && p.is_alive());
    if eye.of == Some(this) && !is_anybody {
        return;
    }
    let shape = canvas.size.x / (canvas.size.y - BAR - canvas.foot).max(1.0);
    if eye.of != Some(this) {
        let area = wanted(rules, coop, shape, Vec2::ZERO);
        *eye = Eye { area, aim: area, shape, of: Some(this), ..default() };
        return;
    }
    eye.look(rules, coop, shape, time.delta_secs().min(0.1));
}

/// How dark the picture is between two stages, from 0 to 1.
pub fn darkness(rules: &Rules) -> f32 {
    let Some(coop) = &rules.coop else { return 0.0 };
    if let Some(since) = coop.leaving {
        let left = (since + LEAVE_MS - rules.now) as f32;
        return (1.0 - left / FADES_MS).clamp(0.0, 1.0);
    }
    if coop.stage == 0 { 0.0 } else { (1.0 - (rules.now - coop.since) as f32 / FADES_MS).clamp(0.0, 1.0) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use boomboom_rules::{Config, Level, Pos};

    #[test]
    fn everybody_is_in_the_picture() {
        let mut rules = Rules::new(Config { level: Level::PlanetCoop, players: 3, ..default() }, 1);
        assert_eq!(whole(&rules).size(), Vec2::new(25.0, 23.0));
        rules.skip_to_stage(1);
        for (xs, shape) in [([1, 1, 1], 1.9), ([0, 30, 50], 1.9), ([50, 50, 49], 1.9), ([20, 24, 22], 0.6), ([3, 3, 3], 3.5)] {
            for (k, x) in xs.into_iter().enumerate() {
                rules.players[k].pos = Pos::new(x, 2 * k as i32);
            }
            let area = wanted(&rules, rules.coop.as_ref().unwrap(), shape, Vec2::ZERO);
            for x in xs {
                assert!(area.min.x <= x as f32 - 1.0 && area.max.x >= x as f32 + 2.0, "{xs:?} {area:?}");
            }
            assert!(area.min.y <= 0.0 && area.max.y >= 11.0 && area.min.x >= -3.0 && area.max.x <= 56.0, "{area:?}");
        }
        // Whoever is dead is not waited for.
        rules.players[0].pos = Pos::new(0, 0);
        rules.players[0].health = 0;
        (1..3).for_each(|k| rules.players[k].pos = Pos::new(48, 4));
        assert!(wanted(&rules, rules.coop.as_ref().unwrap(), 1.9, Vec2::ZERO).min.x > 20.0);
    }

    /// An eye on the cave, and how often it went somewhere else while the players did this for some seconds.
    fn watch(eye: &mut Eye, rules: &mut Rules, seconds: f32, place: impl Fn(f32, usize) -> f32) -> usize {
        const DT: f32 = 1.0 / 60.0;
        let mut moves = 0;
        for frame in 0..(seconds / DT) as usize {
            for k in 0..2 {
                rules.players[k].pos = Pos::new(place(frame as f32 * DT, k).clamp(0.0, 50.0) as i32, 4);
            }
            let before = eye.aim;
            eye.look(rules, rules.coop.as_ref().unwrap(), 1.9, DT);
            moves += usize::from(eye.aim != before);
            for p in &rules.players[..2] {
                let x = p.pos.x as f32;
                assert!(eye.area.min.x <= x && eye.area.max.x >= x + 1.0, "{x} is not in {:?}", eye.area);
            }
        }
        moves
    }

    #[test]
    fn it_only_moves_now_and_then() {
        let mut rules = Rules::new(Config { level: Level::PlanetCoop, players: 2, ..default() }, 1);
        rules.skip_to_stage(1);
        (0..2).for_each(|k| rules.players[k].pos = Pos::new(20, 4));
        let area = wanted(&rules, rules.coop.as_ref().unwrap(), 1.9, Vec2::ZERO);
        let mut eye = Eye { area, aim: area, shape: 1.9, ..default() };
        // To and fro around a few blocks: nothing moves at all.
        assert_eq!(watch(&mut eye, &mut rules, 10.0, |t, k| 20.0 + 5.0 * (t * 2.0 + k as f32).sin()), 0);
        assert_eq!(eye.area, area);
        // All the way to the right at a normal pace, and back as fast as anybody can.
        let moves = watch(&mut eye, &mut rules, 7.0, |t, k| 20.0 + 5.0 * t - k as f32);
        assert!((1..=5).contains(&moves), "{moves} moves");
        let moves = watch(&mut eye, &mut rules, 6.0, |t, k| 50.0 - 10.0 * t + k as f32);
        assert!((2..=6).contains(&moves), "{moves} moves");
        // One stays and one goes: it goes further away, and comes closer again a while after they have met.
        assert!(watch(&mut eye, &mut rules, 8.0, |t, k| 5.0 * t * k as f32) <= 5);
        let wide = eye.area.width();
        assert!(watch(&mut eye, &mut rules, 2.0, |_, k| 38.0 + k as f32) <= 1);
        watch(&mut eye, &mut rules, 5.0, |_, k| 38.0 + k as f32);
        assert!(eye.area.width() < wide * 0.7, "{} after {wide}", eye.area.width());
    }
}
