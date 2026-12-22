//! The round being played: feeds inputs and time to the rules, and keeps score.

use crate::{
    input::Input,
    players::Sources,
    settings::{Session, Settings},
};
use bevy::prelude::*;
use boomboom_rules::{Config, Event, Level, MAX_PLAYERS, Offset, PlayerInput, Pos, Rng, TICK_MS, TILE, World as Rules};

/// After a hiccup longer than this the game slows down instead of leaping ahead.
const LONGEST_FRAME_MS: f64 = 100.0;

/// Chance for things that do not affect play, which must never use the rules' own.
#[derive(Resource)]
pub struct Dice(pub Rng);

impl Dice {
    pub fn from_clock() -> Self {
        let since_1970 = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
        Dice(Rng::new(since_1970.map_or(0, |t| t.as_nanos() as u64)))
    }
    pub fn below(&mut self, n: usize) -> usize {
        self.0.below(n as u32) as usize
    }
    /// From 0 up to 1.
    pub fn unit(&mut self) -> f32 {
        self.0.below(1 << 24) as f32 / (1 << 24) as f32
    }
}

/// Where things that move are, in tiles.
#[derive(Default, Clone)]
pub struct Spots {
    pub players: Vec<Vec2>,
    pub bombs: Vec<(u32, Vec2)>,
    pub rockets: Vec<(u32, Vec2)>,
}

impl Spots {
    fn of(rules: &Rules) -> Self {
        let spot = |pos: Pos, offset: Offset| {
            Vec2::new(pos.x as f32, pos.y as f32) + Vec2::new(offset.x as f32, offset.y as f32) / TILE as f32
        };
        Spots {
            players: rules.players.iter().map(|p| spot(p.pos, p.offset)).collect(),
            bombs: rules.bombs.iter().map(|b| (b.id, spot(b.pos, b.offset))).collect(),
            rockets: rules.rockets.iter().map(|r| (r.id, spot(r.pos, r.offset))).collect(),
        }
    }
}

/// Part of the way between two steps. Whatever jumped is already there.
fn blend(before: Vec2, now: Vec2, part: f32) -> Vec2 {
    if before.distance_squared(now) > 0.25 { now } else { before.lerp(now, part) }
}

#[derive(Resource, Default)]
pub struct Round {
    /// Every way of drawing the game works from this and [`Round::spots`] alone, so they can be
    /// swapped at any moment.
    pub rules: Option<Rules>,
    /// The slot of each player in the round. Players are counted without gaps, slots may have some.
    pub slots: Vec<usize>,
    /// Goes up with every round, to tell them apart.
    pub number: u32,
    /// What happened this frame.
    pub events: Vec<Event>,
    spare_ms: f64,
    /// Where everything was one step ago.
    before: Spots,
    waiting: [PlayerInput; MAX_PLAYERS],
}

impl Round {
    pub fn start(&mut self, settings: &Settings, sources: &Sources, dice: &mut Dice) {
        let slots: Vec<usize> = (0..MAX_PLAYERS).filter(|i| sources[*i].is_some()).collect();
        let (width, height) = settings.board(slots.len());
        let level = Level::ALL[settings.level.unwrap_or_else(|| dice.below(Level::ALL.len()))];
        let config = Config { level, players: slots.len(), width, height, veteran: settings.veteran, smooth: settings.smooth };
        let seed = (dice.0.next_u32() as u64) << 32 | dice.0.next_u32() as u64;
        *self = Round { rules: Some(Rules::new(config, seed)), slots, number: self.number + 1, ..default() };
    }

    /// Leaves the round, counting it if it was decided.
    pub fn end(&mut self, settings: &mut Settings, session: &mut Session) {
        let Some(rules) = self.rules.take().filter(Rules::is_over) else { return };
        match rules.winner().map(|i| self.slots[i]) {
            Some(i) => {
                settings.wins[i] += 1;
                session.wins[i] += 1;
            }
            None => {
                settings.ties += 1;
                session.ties += 1;
            }
        }
        settings.save();
    }

    /// Where to draw everything. Frames rarely fall exactly on a step, and without evening that out
    /// smooth movement would judder.
    pub fn spots(&self) -> Spots {
        let Some(rules) = &self.rules else { return default() };
        let part = (self.spare_ms / TICK_MS as f64) as f32;
        let mut spots = Spots::of(rules);
        for (now, before) in spots.players.iter_mut().zip(&self.before.players) {
            *now = blend(*before, *now, part);
        }
        for (now, before) in [(&mut spots.bombs, &self.before.bombs), (&mut spots.rockets, &self.before.rockets)] {
            for (id, now) in now {
                if let Some((_, before)) = before.iter().find(|(b, _)| b == id) {
                    *now = blend(*before, *now, part);
                }
            }
        }
        spots
    }

    fn advance(&mut self, ms: f64, input: &[PlayerInput; MAX_PLAYERS]) {
        let Some(rules) = &mut self.rules else { return };
        // On fast displays some frames pass without a step. Presses made then must not get lost.
        for (slot, waiting) in self.slots.iter().zip(&mut self.waiting) {
            let now = &input[*slot];
            *waiting = PlayerInput {
                tapped: now.tapped.or(waiting.tapped),
                bomb: now.bomb || waiting.bomb,
                use_item: now.use_item || waiting.use_item,
                ..*now
            };
        }
        self.spare_ms += ms.min(LONGEST_FRAME_MS);
        while self.spare_ms >= TICK_MS as f64 {
            self.spare_ms -= TICK_MS as f64;
            if self.spare_ms < TICK_MS as f64 {
                self.before = Spots::of(rules);
            }
            rules.step(&self.waiting);
            self.events.extend_from_slice(&rules.events);
            for waiting in &mut self.waiting {
                *waiting = PlayerInput { tapped: None, bomb: false, use_item: false, ..*waiting };
            }
        }
    }
}

pub fn play(
    mut round: ResMut<Round>,
    input: Res<Input>,
    menu: Res<crate::menu::Menu>,
    settings: Res<Settings>,
    time: Res<Time<Real>>,
) {
    round.events.clear();
    if menu.is_playing() {
        // The pause menu can change it.
        if let Some(rules) = &mut round.rules {
            rules.set_smooth(settings.smooth);
        }
        round.advance(time.delta_secs_f64() * 1000.0, &input.players);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::players::resolve;

    fn started(settings: &Settings) -> Round {
        let mut round = Round::default();
        round.start(settings, &resolve(&settings.controls, &[false; MAX_PLAYERS]), &mut Dice(Rng::new(1)));
        round
    }

    #[test]
    fn a_press_between_steps_is_kept() {
        let mut round = started(&Settings::default());
        let mut input = [PlayerInput::default(); MAX_PLAYERS];
        input[0].bomb = true;
        round.advance(2.0, &input);
        assert_eq!(round.rules.as_ref().unwrap().now, 0);
        input[0].bomb = false;
        round.advance(3.0, &input);
        assert_eq!(round.rules.as_ref().unwrap().bombs.len(), 1);
    }

    /// Steps and frames of most displays do not line up, but the picture must still move evenly.
    #[test]
    fn smooth_movement_looks_even() {
        for hz in [60.0, 144.0, 165.0, 240.0] {
            let mut round = started(&Settings { smooth: true, ..default() });
            let mut input = [PlayerInput::default(); MAX_PLAYERS];
            let spawn = round.rules.as_ref().unwrap().players[0].pos;
            let dir = if spawn.x == 0 { boomboom_rules::Dir::Right } else { boomboom_rules::Dir::Left };
            input[0].held[dir as usize] = true;
            let mut last = None;
            // Well within the first tile, which takes 200 ms and is always free.
            for frame in 0..(hz * 0.15) as i32 {
                round.advance(1000.0 / hz, &input);
                let x = round.spots().players[0].x;
                if let Some(last) = last.replace(x).filter(|_| frame > 2) {
                    let (moved, want): (f32, f32) = (x - last, 5.0 / hz as f32);
                    assert!((moved.abs() - want).abs() < want * 0.02, "{moved} instead of {want} at {hz} Hz");
                }
            }
        }
    }

    #[test]
    fn jumps_are_not_drawn_as_glides() {
        assert_eq!(blend(Vec2::ZERO, Vec2::new(1.0, 0.0), 0.1), Vec2::new(1.0, 0.0));
        assert_eq!(blend(Vec2::ZERO, Vec2::new(0.2, 0.0), 0.5), Vec2::new(0.1, 0.0));
    }

    #[test]
    fn time_keeps_pace_at_any_frame_rate() {
        for hz in [30.0, 60.0, 165.0, 240.0] {
            let mut round = started(&Settings::default());
            for _ in 0..(hz as i32 * 10) {
                round.advance(1000.0 / hz, &[PlayerInput::default(); MAX_PLAYERS]);
            }
            let now = round.rules.unwrap().now;
            assert!((9_990..=10_000).contains(&now), "{now} ms passed at {hz} Hz instead of 10 s");
        }
    }
}
