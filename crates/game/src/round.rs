//! The round being played: feeds inputs and time to the rules, and keeps score.

use crate::{
    input::Input,
    players::Sources,
    settings::{Session, Settings},
};
use bevy::prelude::*;
use boomboom_rules::{Config, Event, Level, MAX_PLAYERS, PlayerInput, Rng, TICK_MS, World as Rules};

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

#[derive(Resource, Default)]
pub struct Round {
    /// Every way of drawing the game works from this alone, so they can be swapped at any moment.
    pub rules: Option<Rules>,
    /// The slot of each player in the round. Players are counted without gaps, slots may have some.
    pub slots: Vec<usize>,
    /// What happened this frame.
    pub events: Vec<Event>,
    spare_ms: f64,
    waiting: [PlayerInput; MAX_PLAYERS],
}

impl Round {
    pub fn start(&mut self, settings: &Settings, sources: &Sources, dice: &mut Dice) {
        let slots: Vec<usize> = (0..MAX_PLAYERS).filter(|i| sources[*i].is_some()).collect();
        let (width, height) = settings.board(slots.len());
        let level = Level::ALL[settings.level.unwrap_or_else(|| dice.below(Level::ALL.len()))];
        let config = Config { level, players: slots.len(), width, height, veteran: settings.veteran };
        let seed = (dice.0.next_u32() as u64) << 32 | dice.0.next_u32() as u64;
        *self = Round { rules: Some(Rules::new(config, seed)), slots, ..default() };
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
            rules.step(&self.waiting);
            self.events.extend_from_slice(&rules.events);
            for waiting in &mut self.waiting {
                *waiting = PlayerInput { tapped: None, bomb: false, use_item: false, ..*waiting };
            }
        }
    }
}

pub fn play(mut round: ResMut<Round>, input: Res<Input>, menu: Res<crate::menu::Menu>, time: Res<Time<Real>>) {
    round.events.clear();
    if menu.is_playing() {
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
