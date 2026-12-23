//! The round being played: feeds inputs and time to the rules, and keeps score.

use crate::{
    input::Input,
    players::Sources,
    online::Online,
    settings::{Scores, Settings},
};
use bevy::prelude::*;
use boomboom_net::{Game, Guest, Host, Inputs, Names};
use boomboom_rules::{Config, Event, Level, MAX_PLAYERS, Offset, PlayerInput, Pos, Rng, TICK_MS, TILE, World as Rules};

/// After a hiccup longer than this the game slows down instead of leaping ahead.
const LONGEST_FRAME_MS: f64 = 100.0;
/// How long the last one standing has to stay alive to win.
const SETTLE_MS: i64 = 2000;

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

/// Seconds in which most of a correction is made up for.
const EASE: f32 = 0.1;
/// Larger corrections than this, in tiles, are made at once.
const FURTHEST_GLIDE: f32 = 2.2;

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

impl Spots {
    /// Adds the difference between what was shown and what is right, and lets the rest wear off.
    fn ease(&mut self, slips: &[(Rules, Rules)], seconds: f32) {
        let left = (-seconds / EASE).exp();
        self.players.iter_mut().chain(self.bombs.iter_mut().chain(&mut self.rockets).map(|(_, v)| v)).for_each(|v| *v *= left);
        for (was, is) in slips {
            // Who jumps from tile to tile or teleports looks better doing so.
            let furthest = if is.is_smooth() { FURTHEST_GLIDE } else { 0.0 };
            let (was, is) = (Spots::of(was), Spots::of(is));
            let gap = |was: Vec2, is: Vec2| Some(was - is).filter(|d| d.length() < furthest).unwrap_or_default();
            self.players.resize(is.players.len(), Vec2::ZERO);
            for ((slip, was), is) in self.players.iter_mut().zip(was.players).zip(is.players) {
                *slip = (*slip + gap(was, is)).clamp_length_max(FURTHEST_GLIDE);
            }
            for (slips, was, is) in [(&mut self.bombs, was.bombs, is.bombs), (&mut self.rockets, was.rockets, is.rockets)] {
                let old = std::mem::take(slips);
                *slips = is
                    .iter()
                    .map(|(id, is)| {
                        let of = |list: &[(u32, Vec2)]| list.iter().find(|(i, _)| i == id).map(|(_, v)| *v);
                        (*id, (of(&old).unwrap_or_default() + of(&was).map_or(Vec2::ZERO, |was| gap(was, *is))).clamp_length_max(FURTHEST_GLIDE))
                    })
                    .collect();
            }
        }
    }

    fn shift(&mut self, by: &Spots) {
        for (spot, slip) in self.players.iter_mut().zip(&by.players) {
            *spot += *slip;
        }
        for (spots, slips) in [(&mut self.bombs, &by.bombs), (&mut self.rockets, &by.rockets)] {
            for (id, spot) in spots {
                *spot += slips.iter().find(|(i, _)| i == id).map_or(Vec2::ZERO, |(_, v)| *v);
            }
        }
    }
}

/// Part of the way between two steps. Whatever jumped is already there.
fn blend(before: Vec2, now: Vec2, part: f32) -> Vec2 {
    if before.distance_squared(now) > 0.25 { now } else { before.lerp(now, part) }
}

/// All it takes to start the same round again.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Plan {
    pub config: Config,
    pub seed: u64,
    /// Nobody chose the level.
    pub is_random: bool,
}

#[derive(Resource, Default)]
pub struct Round {
    /// How the round started.
    pub plan: Option<Plan>,
    /// Every way of drawing the game works from this and [`Round::spots`] alone, so they can be
    /// swapped at any moment.
    pub rules: Option<Rules>,
    /// The slot of each player in the round. Players are counted without gaps, slots may have some.
    pub slots: Vec<usize>,
    /// By slot. Those of a guest come from the host.
    pub names: Names,
    /// Who plays at this computer, by slot.
    pub is_local: [bool; MAX_PLAYERS],
    /// Goes up with every round, to tell them apart.
    pub number: u32,
    /// What happened this frame.
    pub events: Vec<Event>,
    /// What the steps of this frame were played with. At a guest, those that became certain.
    pub steps: Vec<Inputs>,
    /// The round before, if it was left early.
    pub left: Option<Rules>,
    /// The result is final, and has been counted.
    pub is_settled: bool,
    /// When at most one player was left.
    over_since: Option<i64>,
    /// So that a random level is not the same twice in a row.
    last_level: Option<Level>,
    spare_ms: f64,
    /// Where everything was one step ago.
    before: Spots,
    waiting: [PlayerInput; MAX_PLAYERS],
    /// Time stands still.
    pub paused: bool,
    /// At a guest, how far everything is drawn from where it is. After a correction it glides there.
    slip: Spots,
    /// At a guest, whether the round is really decided, and not just probably.
    decided: Option<bool>,
    /// The host's number of the round.
    followed: Option<u32>,
}

impl Round {
    pub fn start(&mut self, settings: &Settings, sources: &Sources, names: Names, dice: &mut Dice) {
        let slots: Vec<usize> = (0..MAX_PLAYERS).filter(|i| sources[*i].is_some()).collect();
        let plan = self.plan(settings, slots.len(), dice);
        self.begin(plan, slots, names, sources.map(|s| s.is_some()));
    }

    /// What the next round will be like.
    pub fn plan(&self, settings: &Settings, players: usize, dice: &mut Dice) -> Plan {
        let (width, height) = settings.board(players);
        let level = settings.level.map_or_else(
            || {
                let others: Vec<Level> = Level::ALL.into_iter().filter(|l| Some(*l) != self.last_level).collect();
                others[dice.below(others.len())]
            },
            |l| Level::ALL[l],
        );
        let seed = (dice.0.next_u32() as u64) << 32 | dice.0.next_u32() as u64;
        let config = Config { level, players, width, height, veteran: settings.veteran, smooth: settings.smooth };
        Plan { config, seed, is_random: settings.level.is_none() }
    }

    pub fn begin(&mut self, plan: Plan, slots: Vec<usize>, names: Names, is_local: [bool; MAX_PLAYERS]) {
        *self = Round {
            rules: Some(Rules::new(plan.config, plan.seed)),
            plan: Some(plan),
            slots,
            names,
            is_local,
            number: self.number + 1,
            last_level: Some(plan.config.level),
            ..default()
        };
    }

    /// Back to the menus.
    pub fn leave(&mut self) {
        self.left = self.rules.take();
    }

    /// Whether at most one player is left.
    pub fn is_over(&self) -> bool {
        self.decided.unwrap_or_else(|| self.rules.as_ref().is_some_and(Rules::is_over))
    }

    /// Shows what a guest knows of the host's round.
    fn follow(&mut self, game: &Game, slips: &[(Rules, Rules)], seconds: f32) {
        // Every round of the host gets a number of our own, or two hosts might have the same.
        if self.followed != Some(game.number) || self.rules.is_none() {
            let plan = Some(Plan { config: game.config, seed: game.seed, is_random: false });
            *self = Round { number: self.number + 1, slots: game.slots.clone(), followed: Some(game.number), plan, ..default() };
        }
        self.slip.ease(slips, seconds);
        let (before, part) = game.before();
        self.before = Spots::of(before);
        self.spare_ms = part * TICK_MS as f64;
        self.decided = Some(game.certain().is_over());
        self.paused = game.paused;
        match &mut self.rules {
            Some(rules) => rules.clone_from(game.world()),
            none => *none = Some(game.world().clone()),
        }
        self.look_at_the_time();
    }

    fn look_at_the_time(&mut self) {
        if self.over_since.is_none() && self.is_over() {
            self.over_since = self.rules.as_ref().map(|r| r.now);
        }
    }

    /// The round is over, and nothing about its result will change any more.
    pub fn is_decided(&self) -> bool {
        self.rules.as_ref().zip(self.over_since).is_some_and(|(r, since)| r.now >= since + SETTLE_MS)
    }

    /// The slot of the winner.
    pub fn winner(&self) -> Option<usize> {
        self.rules.as_ref().and_then(Rules::winner).map(|i| self.slots[i])
    }

    /// What to call somebody in this slot.
    pub fn name(&self, slot: usize) -> String {
        call(slot, &self.names[slot])
    }

    /// How often they have won since the game was started. A guest hears that from the host.
    pub fn wins(&self, session: &Scores, slot: usize) -> u32 {
        if self.followed.is_some() { session.wins[slot] } else { session.wins_of(slot, &self.names[slot]) }
    }

    /// Counts the result, once.
    ///
    /// With other computers, a slot may be somebody else next time. So only those with a name count for
    /// longer than this session.
    pub fn settle(&mut self, settings: &mut Settings, session: &mut Scores, is_online: bool) {
        if self.is_settled || !self.is_over() {
            return;
        }
        self.is_settled = true;
        let winner = self.winner();
        // Whoever only watches a round has nothing to do with it.
        let is_there = self.slots.iter().any(|s| self.is_local[*s]);
        if self.followed.is_none() {
            session.count(&self.slots, &self.names, &self.is_local, winner, false);
        }
        if is_there {
            settings.scores.count(&self.slots, &self.names, &self.is_local, winner, is_online);
            settings.save();
        }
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
        spots.shift(&self.slip);
        spots
    }

    fn advance(&mut self, ms: f64, input: &[PlayerInput; MAX_PLAYERS], mut host: Option<&mut Host>) {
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
            let inputs = host.as_mut().map_or(self.waiting, |h| h.step(&self.waiting));
            rules.step(&inputs);
            self.steps.push(inputs);
            if let Some(host) = &mut host {
                host.stepped(rules);
            }
            self.events.extend_from_slice(&rules.events);
            for waiting in &mut self.waiting {
                *waiting = PlayerInput { tapped: None, bomb: false, use_item: false, ..*waiting };
            }
        }
        self.look_at_the_time();
    }
}

/// Their name, or the number of their slot.
pub fn call(slot: usize, name: &boomboom_net::PlayerName) -> String {
    if name.is_empty() { format!("Player {}", slot + 1) } else { name.to_string() }
}

pub fn play(
    mut round: ResMut<Round>,
    input: Res<Input>,
    menu: Res<crate::menu::Menu>,
    settings: Res<Settings>,
    time: Res<Time<Real>>,
    mut online: ResMut<Online>,
) {
    round.events.clear();
    round.steps.clear();
    let is_hosting = online.is_hosting();
    if let Some(guest) = online.guest() {
        follow(&mut round, guest, &input, menu.is_playing(), time.delta_secs_f64());
        return;
    }
    round.paused = !menu.is_playing() && !menu.is_choosing();
    if !round.paused {
        // The pause menu can change it.
        if let Some(rules) = round.rules.as_mut().filter(|_| !is_hosting) {
            rules.set_smooth(settings.smooth);
        }
        round.advance(time.delta_secs_f64() * 1000.0, &input.players, online.host());
    }
}

/// At a guest the round goes on whatever the menu shows, as it is not theirs to stop.
fn follow(round: &mut Round, guest: &mut Guest, input: &Input, is_playing: bool, seconds: f64) {
    let mut own = [PlayerInput::default(); MAX_PLAYERS];
    let people = (0..MAX_PLAYERS).filter(|slot| input.sources[*slot].is_some());
    for (own, slot) in own.iter_mut().zip(people).filter(|_| is_playing) {
        *own = input.players[slot];
    }
    guest.play(seconds, &own);
    let slips = guest.take_slips();
    round.events = match guest.game() {
        Some(game) => {
            round.follow(game, &slips, seconds as f32);
            round.is_local = std::array::from_fn(|slot| {
                let player = round.slots.iter().position(|s| *s == slot);
                player.is_some_and(|player| (0..MAX_PLAYERS).any(|person| game.yours(person) == Some(player)))
            });
            round.steps = guest.take_record();
            // These may come a moment later than the round.
            round.names = *guest.names();
            guest.take_events()
        }
        None => {
            round.leave();
            vec![]
        }
    };
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::players::Source;

    fn started(settings: &Settings) -> Round {
        let mut round = Round::default();
        round.start(settings, &std::array::from_fn(|i| (i < 2).then_some(Source::Pad(i))), default(), &mut Dice(Rng::new(1)));
        round
    }

    #[test]
    fn random_levels_are_never_the_same_twice_in_a_row() {
        let (mut round, mut dice) = (Round::default(), Dice::from_clock());
        let mut seen = [0; Level::ALL.len()];
        let mut last = None;
        for _ in 0..700 {
            round.start(&Settings::default(), &std::array::from_fn(|i| (i < 2).then_some(Source::Pad(i))), default(), &mut dice);
            let level = round.rules.as_ref().unwrap().level;
            assert_ne!(last.replace(level), Some(level));
            seen[level as usize] += 1;
        }
        assert!(seen.iter().all(|n| (50..150).contains(n)), "{seen:?}");
    }

    #[test]
    fn results_count_once_and_for_those_who_played() {
        let (mut settings, mut session) = (Settings::default(), Scores::default());
        let mut round = Round::default();
        for (alive, online) in [(vec![1], false), (vec![], false), (vec![0], true)] {
            round.start(&settings, &std::array::from_fn(|i| (i % 3 == 2).then_some(Source::Pad(i))), default(), &mut Dice(Rng::new(1)));
            for (i, player) in round.rules.as_mut().unwrap().players.iter_mut().enumerate() {
                player.health = if alive.contains(&i) { 100 } else { 0 };
            }
            round.advance(10.0, &default(), None);
            assert!(round.is_over() && !round.is_decided());
            for _ in 0..30 {
                round.advance(100.0, &default(), None);
            }
            assert!(round.is_decided());
            round.settle(&mut settings, &mut session, online);
            round.settle(&mut settings, &mut session, online);
        }
        // Slots 3 and 6.
        let own = &settings.scores;
        assert_eq!((own.wins, own.losses, own.tied, own.ties), ([0, 0, 0, 0, 0, 1, 0, 0], [0, 0, 1, 0, 0, 0, 0, 0], [0, 0, 1, 0, 0, 1, 0, 0], 1));
        assert_eq!((session.wins, session.losses), ([0, 0, 1, 0, 0, 1, 0, 0], [0, 0, 1, 0, 0, 1, 0, 0]));
    }

    #[test]
    fn a_press_between_steps_is_kept() {
        let mut round = started(&Settings::default());
        let mut input = [PlayerInput::default(); MAX_PLAYERS];
        input[0].bomb = true;
        round.advance(2.0, &input, None);
        assert_eq!(round.rules.as_ref().unwrap().now, 0);
        input[0].bomb = false;
        round.advance(3.0, &input, None);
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
                round.advance(1000.0 / hz, &input, None);
                let x = round.spots().players[0].x;
                if let Some(last) = last.replace(x).filter(|_| frame > 2) {
                    let (moved, want): (f32, f32) = (x - last, 5.0 / hz as f32);
                    assert!((moved.abs() - want).abs() < want * 0.02, "{moved} instead of {want} at {hz} Hz");
                }
            }
        }
    }

    /// Somebody else was expected to walk on, but had turned round.
    #[test]
    fn corrections_are_glided_over() {
        let world = |x: i32, smooth| {
            let mut rules = Rules::new(Config { smooth, ..default() }, 1);
            rules.players[1].pos = Pos::new(x, 0);
            rules
        };
        let mut slip = Spots::default();
        slip.ease(&[(world(11, true), world(10, true))], 0.016);
        assert_eq!(slip.players, [Vec2::ZERO, Vec2::X]);
        // Together with the next correction, and wearing off without one.
        slip.ease(&[(world(10, true), world(11, true))], EASE);
        assert!(slip.players[1].x < 0.0 && slip.players[1].x > -0.7, "{:?}", slip.players);
        slip.ease(&[], 1.0);
        assert!(slip.players[1].length() < 0.001);
        // Teleporters and steps from tile to tile are meant to jump.
        slip = default();
        slip.ease(&[(world(20, true), world(10, true)), (world(11, false), world(10, false))], 0.016);
        assert_eq!(slip.players, [Vec2::ZERO; 2]);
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
                round.advance(1000.0 / hz, &[PlayerInput::default(); MAX_PLAYERS], None);
            }
            let now = round.rules.unwrap().now;
            assert!((9_990..=10_000).contains(&now), "{now} ms passed at {hz} Hz instead of 10 s");
        }
    }
}
