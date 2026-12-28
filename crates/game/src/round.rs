//! The round being played: feeds inputs and time to the rules, and keeps score.

use crate::{
    conditions::{Conditions, Hour, Kind, Weather},
    input::Input,
    players::{Source, Sources},
    online::Online,
    settings::{Scores, Settings},
};
use bevy::prelude::*;
use boomboom_net::{Game, Guest, Host, Inputs, Names};
use boomboom_replay::{Place, Reel};
use boomboom_rules::{Bots, Brain, Config, Event, Item, Level, MAX_PLAYERS, Npc, Offset, PlayerInput, Pos, Rng, TICK_MS, TILE, World as Rules};

/// After a hiccup longer than this the game slows down instead of leaping ahead.
const LONGEST_FRAME_MS: f64 = 100.0;
/// How long the last one standing has to stay alive to win.
const SETTLE_MS: i64 = 2000;
/// Whoever has beaten the end of a co-op level wants to see it fall, and to be cheered.
const TRIUMPH_MS: i64 = 6500;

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
    /// Zombies and the like.
    pub npcs: Vec<(u32, Vec2)>,
    /// The werewolf, once it is on the board.
    pub wolf: Option<Vec2>,
}

/// Seconds in which most of a correction is made up for.
const EASE: f32 = 0.1;
/// Larger corrections than this, in tiles, are made at once.
const FURTHEST_GLIDE: f32 = 2.2;

/// Where something is, in tiles.
pub fn spot(pos: Pos, offset: Offset) -> Vec2 {
    Vec2::new(pos.x as f32, pos.y as f32) + Vec2::new(offset.x as f32, offset.y as f32) / TILE as f32
}

impl Spots {
    fn of(rules: &Rules) -> Self {
        let mut spots = Spots {
            players: rules.players.iter().map(|p| spot(p.pos, p.offset)).collect(),
            bombs: rules.bombs.iter().map(|b| (b.id, spot(b.pos, b.offset))).collect(),
            rockets: rules.rockets.iter().map(|r| (r.id, spot(r.pos, r.offset))).collect(),
            npcs: rules.npcs.iter().map(|n| (n.id, spot(n.pos, n.offset))).collect(),
            wolf: rules.wolf.as_ref().filter(|w| w.is_on_board()).map(|w| spot(w.pos, w.offset)),
        };
        // The rules are done at once with whoever is pulled along by a rope.
        for hook in rules.hooks.iter().filter(|h| rules.now < h.ends()) {
            let tile = |p: Pos| spot(p, Offset::default());
            let share = (rules.now - hook.holds_at()) as f32 / (hook.ends() - hook.holds_at()).max(1) as f32;
            let along = |from: Pos, to: Pos| tile(from).lerp(tile(to), share.clamp(0.0, 1.0));
            if let (Some(to), Some(player)) = (hook.reels, spots.players.get_mut(hook.owner)) {
                *player = along(hook.from, to);
            }
            if let Some((taken, _)) = hook.drags {
                spots.players[taken] = along(hook.to, rules.players[taken].pos);
            }
            if let Some((taken, to)) = hook.takes {
                spots.npcs.iter_mut().filter(|(id, _)| *id == taken).for_each(|(_, at)| *at = along(hook.to, to));
            }
        }
        spots
    }

    /// Everybody who walks by themselves, and all players who are rabbits just now, with where they are.
    pub fn walkers(&self, rules: &Rules) -> Vec<(Npc, Vec2)> {
        let rabbits = rules.players.iter().zip(&self.players).enumerate().filter(|(_, (p, _))| p.is_alive() && p.is_rabbit(rules.now));
        let others = rules.npcs.iter().zip(&self.npcs).map(|(n, (_, spot))| (n.clone(), *spot));
        others.chain(rabbits.map(|(i, (p, spot))| (Npc::as_rabbit(p, i), *spot))).collect()
    }
}

impl Spots {
    /// Adds the difference between what was shown and what is right, and lets the rest wear off.
    fn ease(&mut self, slips: &[(Rules, Rules)], seconds: f32) {
        let left = (-seconds / EASE).exp();
        self.players.iter_mut().chain(self.bombs.iter_mut().chain(&mut self.rockets).chain(&mut self.npcs).map(|(_, v)| v)).chain(&mut self.wolf).for_each(|v| *v *= left);
        for (was, is) in slips {
            // Who jumps from tile to tile or teleports looks better doing so.
            let furthest = if is.is_smooth() { FURTHEST_GLIDE } else { 0.0 };
            let (was, is) = (Spots::of(was), Spots::of(is));
            let gap = |was: Vec2, is: Vec2| Some(was - is).filter(|d| d.length() < furthest).unwrap_or_default();
            self.players.resize(is.players.len(), Vec2::ZERO);
            for ((slip, was), is) in self.players.iter_mut().zip(was.players).zip(is.players) {
                *slip = (*slip + gap(was, is)).clamp_length_max(FURTHEST_GLIDE);
            }
            self.wolf = is.wolf.map(|now| {
                (self.wolf.unwrap_or_default() + was.wolf.map_or(Vec2::ZERO, |was| gap(was, now))).clamp_length_max(FURTHEST_GLIDE)
            });
            for (slips, was, is) in [(&mut self.bombs, was.bombs, is.bombs), (&mut self.rockets, was.rockets, is.rockets), (&mut self.npcs, was.npcs, is.npcs)] {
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
        if let (Some(spot), Some(slip)) = (&mut self.wolf, by.wolf) {
            *spot += slip;
        }
        for (spots, slips) in [(&mut self.bombs, &by.bombs), (&mut self.rockets, &by.rockets), (&mut self.npcs, &by.npcs)] {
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
    pub conditions: Conditions,
    /// Nobody chose the level.
    pub is_random: bool,
}

#[derive(Resource, Default)]
pub struct Round {
    /// What a recorded round was played with, see `capture`.
    #[cfg(feature = "capture")]
    pub tape: std::collections::VecDeque<[PlayerInput; MAX_PLAYERS]>,
    /// How the round started.
    pub plan: Option<Plan>,
    /// Every way of drawing the game works from this and [`Round::spots`] alone, so they can be
    /// swapped at any moment.
    pub rules: Option<Rules>,
    pub conditions: Conditions,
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
    /// What the steps of this frame were played with. With other computers, those that became certain.
    pub steps: Vec<Inputs>,
    /// The round before, if it was left early.
    pub left: Option<Rules>,
    /// The result is final, and has been counted.
    pub is_settled: bool,
    /// When at most one player was left.
    over_since: Option<i64>,
    /// So that nothing random is the same twice in a row.
    last: Option<(Level, Conditions)>,
    spare_ms: f64,
    /// Where everything was one step ago.
    before: Spots,
    waiting: [PlayerInput; MAX_PLAYERS],
    /// Of the bots, with who they are. Guests have none, as bots are played like people at the host.
    brains: Vec<(usize, Brain)>,
    /// It has happened before, and is only shown again. See `theater`.
    pub is_replay: bool,
    /// How much faster than usual that goes, in parts of the usual speed.
    pub haste: f32,
    /// Time stands still.
    pub paused: bool,
    /// With other computers, how far everything is drawn from where it is. After a correction it glides there.
    slip: Spots,
    /// With other computers, whether at most one is left for sure, and not just probably, and the time up to
    /// which everything is sure.
    certain: Option<(bool, i64)>,
    /// The host's number of the round.
    followed: Option<u32>,
}

impl Round {
    pub fn start(&mut self, settings: &Settings, sources: &Sources, names: Names, dice: &mut Dice) {
        let slots: Vec<usize> = (0..MAX_PLAYERS).filter(|i| sources[*i].is_some()).collect();
        let mut plan = self.plan(settings, slots.len(), dice);
        plan.config.bots = bots(&slots, sources);
        self.begin(plan, slots, names, people(sources));
    }

    /// What the next round will be like.
    pub fn plan(&self, settings: &Settings, players: usize, dice: &mut Dice) -> Plan {
        let (width, height) = settings.board(players);
        let last = |of: fn(&(Level, Conditions)) -> usize| self.last.as_ref().map(of);
        let level = Level::ALL[settings.level_to_play().unwrap_or_else(|| settings.levels_to_pick().pick(Kind::Level, last(|l| l.0 as usize), dice))];
        // Some levels are only there in one size.
        let (width, height) = level.size().unwrap_or((width, height));
        let hour = settings.hour.unwrap_or_else(|| Hour::ALL[settings.pool.pick(Kind::Hour, last(|l| l.1.hour as usize), dice)]);
        let weather = settings.weather.unwrap_or_else(|| Weather::ALL[settings.pool.pick(Kind::Weather, last(|l| l.1.weather as usize), dice)]);
        let seed = (dice.0.next_u32() as u64) << 32 | dice.0.next_u32() as u64;
        let config = Config { level, players, width, height, veteran: settings.veteran, smooth: settings.smooth, experiments: settings.experiments, rates: settings.rates, bots: Default::default() };
        Plan { config, seed, conditions: Conditions { hour, weather }, is_random: settings.level_to_play().is_none() }
    }

    pub fn begin(&mut self, plan: Plan, slots: Vec<usize>, names: Names, is_local: [bool; MAX_PLAYERS]) {
        *self = Round {
            rules: Some(Rules::new(plan.config, plan.seed)),
            brains: (0..plan.config.players).filter_map(|i| Some((i, Brain::bot(plan.seed.wrapping_add(i as u64 + 1), plan.config.bots.skill(i)?)))).collect(),
            plan: Some(plan),
            conditions: plan.conditions,
            slots,
            names,
            is_local,
            number: self.number + 1,
            last: Some((plan.config.level, plan.conditions)),
            ..default()
        };
    }

    /// To show a recorded one, from the start.
    pub fn open_replay(&mut self, meta: &boomboom_replay::Meta) {
        let look = |name: &str| meta.extras.iter().find(|e| e.0 == name).map(|e| e.1.as_str());
        let hour = Hour::ALL.into_iter().find(|h| Some(h.key()) == look("time_of_day")).unwrap_or_default();
        let weather = Weather::ALL.into_iter().find(|w| Some(w.key()) == look("weather")).unwrap_or_default();
        let slots: Vec<usize> = meta.players.iter().map(|p| usize::from(p.slot).min(MAX_PLAYERS - 1)).collect();
        let mut names = Names::default();
        for (slot, player) in slots.iter().zip(&meta.players) {
            names[*slot] = boomboom_net::PlayerName::new(match &player.mind {
                boomboom_replay::Mind::Computer(name) if player.name.is_empty() => name,
                _ => &player.name,
            });
        }
        let plan = Plan { config: meta.config, seed: meta.seed, conditions: Conditions { hour, weather }, is_random: meta.is_random_level };
        // Now everybody may see what they all had.
        self.begin(plan, slots, names, [true; MAX_PLAYERS]);
        self.brains.clear();
        self.is_replay = true;
    }

    /// For what is there by chance and has nothing to do with the rules, such as bushes around the board. It stays the
    /// same for as long as the round goes on, and when it is shown again, from whichever moment.
    pub fn seed(&self) -> u32 {
        self.plan.as_ref().map_or(self.number, |plan| (plan.seed ^ plan.seed >> 32) as u32)
    }

    /// Goes to another moment of a recorded round. Whatever draws it or can be heard starts anew, as after a new round.
    pub fn jump(&mut self, world: Rules) {
        self.number += 1;
        (self.before, self.spare_ms, self.over_since) = (Spots::of(&world), 0.0, None);
        self.events.clear();
        self.rules = Some(world);
        self.look_at_the_time();
    }

    /// Goes on with a recorded round. False at its end.
    pub fn show(&mut self, reel: &Reel, place: &mut Place, ms: f64) -> bool {
        let Some(rules) = &mut self.rules else { return false };
        self.spare_ms += ms;
        let mut goes_on = true;
        while self.spare_ms >= TICK_MS as f64 && goes_on {
            self.spare_ms -= TICK_MS as f64;
            if self.spare_ms < TICK_MS as f64 {
                self.before = Spots::of(rules);
            }
            goes_on = reel.replay.step(rules, place);
            if goes_on {
                self.events.extend_from_slice(&rules.events);
            }
        }
        if !goes_on {
            self.spare_ms = 0.0;
        }
        self.look_at_the_time();
        goes_on
    }

    /// Back to the menus.
    pub fn leave(&mut self) {
        self.left = self.rules.take();
    }

    /// Whether it does not matter to any round any more who sits where.
    pub fn can_change_seats(&self) -> bool {
        self.rules.is_none() || self.is_settled
    }

    /// Whether at most one player is left.
    pub fn is_over(&self) -> bool {
        self.certain.map(|c| c.0).unwrap_or_else(|| self.rules.as_ref().is_some_and(Rules::is_over))
    }

    /// Shows what a guest knows of the host's round.
    fn follow(&mut self, game: &Game, slips: &[(Rules, Rules)], seconds: f32) {
        // Every round of the host gets a number of our own, or two hosts might have the same.
        if self.followed != Some(game.number) || self.rules.is_none() {
            let conditions = Conditions::from_bytes(game.looks);
            let plan = Some(Plan { config: game.config, seed: game.seed, conditions, is_random: false });
            *self = Round { conditions, number: self.number + 1, slots: game.slots.clone(), followed: Some(game.number), plan, ..default() };
        }
        self.paused = game.paused;
        self.mirror(game, slips, seconds);
    }

    /// Shows a round with other computers, as it probably is at the moment.
    fn mirror(&mut self, game: &Game, slips: &[(Rules, Rules)], seconds: f32) {
        self.slip.ease(slips, seconds);
        let (before, part) = game.before();
        self.before = Spots::of(before);
        self.spare_ms = part * TICK_MS as f64;
        let certain = game.certain();
        self.certain = Some((certain.is_over(), certain.now));
        if self.over_since.is_none() && certain.is_over() {
            self.over_since = Some(over_at(certain));
        }
        match &mut self.rules {
            Some(rules) => rules.clone_from(game.world()),
            none => *none = Some(game.world().clone()),
        }
    }

    fn look_at_the_time(&mut self) {
        if self.over_since.is_none() && self.is_over() {
            self.over_since = self.rules.as_ref().map(over_at);
        }
    }

    /// The round is over, and nothing about its result will change any more.
    pub fn is_decided(&self) -> bool {
        let now = self.certain.map(|c| c.1).or(self.rules.as_ref().map(|r| r.now));
        now.zip(self.over_since).is_some_and(|(now, since)| now >= since + if self.is_won() == Some(true) { TRIUMPH_MS } else { SETTLE_MS })
    }

    /// Whether music and everything else that takes time waits.
    pub fn is_halted(&self) -> bool {
        self.rules.is_some() && self.paused && !self.is_decided()
    }

    /// Since when it has been over, in milliseconds.
    pub fn over_for(&self) -> Option<i64> {
        Some((self.rules.as_ref()?.now - self.over_since?).max(0))
    }

    /// The slot of the winner.
    pub fn winner(&self) -> Option<usize> {
        self.rules.as_ref().and_then(Rules::winner).map(|i| self.slots[i])
    }

    /// Whether it ended because all people are dead, with more than one bot left.
    pub fn have_bots_won(&self) -> bool {
        self.winner().is_none() && self.is_won().is_none() && self.rules.as_ref().is_some_and(|r| r.is_over() && r.humans() > 1)
    }

    /// Whether everybody has won together or lost together, where they are on the same side.
    pub fn is_won(&self) -> Option<bool> {
        self.rules.as_ref()?.coop.as_ref()?.outcome.map(|o| o.is_won)
    }

    /// The slot of this player, unless it is one that nobody plays.
    pub fn slot(&self, player: usize) -> Option<usize> {
        self.slots.get(player).copied()
    }

    /// What to call somebody in this slot.
    pub fn name(&self, slot: usize) -> String {
        call(slot, &self.names[slot])
    }

    /// What a player has in their hand, of the kind `None` if it is empty.
    ///
    /// Nothing at all for those at other computers. It is a secret what they have.
    pub fn hand(&self, player: usize) -> Option<Item> {
        let rules = self.rules.as_ref().filter(|_| self.slot(player).is_some_and(|s| self.is_local[s]))?;
        let player = &rules.players[player];
        Some(if player.is_alive() && player.item.is_useful() { player.item } else { Item::default() })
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
        if self.is_won().is_some() {
            return; // Scores are about who beats whom.
        }
        let Some(rules) = &self.rules else { return };
        let results: Vec<_> = self.slots.iter().enumerate().map(|(i, slot)| (*slot, rules.standing(i))).collect();
        // Whoever only watches a round of others has nothing to do with it.
        let is_there = !is_online || self.slots.iter().any(|s| self.is_local[*s]);
        if self.followed.is_none() {
            session.count(&results, &self.names, &self.is_local, false);
        }
        if is_there {
            settings.scores.count(&results, &self.names, &self.is_local, is_online);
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
        for (now, before) in [(&mut spots.bombs, &self.before.bombs), (&mut spots.rockets, &self.before.rockets), (&mut spots.npcs, &self.before.npcs)] {
            for (id, now) in now {
                if let Some((_, before)) = before.iter().find(|(b, _)| b == id) {
                    *now = blend(*before, *now, part);
                }
            }
        }
        spots.shift(&self.slip);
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
            for (player, brain) in &mut self.brains {
                self.waiting[*player] = brain.play(rules, *player);
            }
            let inputs = self.waiting;
            #[cfg(feature = "capture")]
            let inputs = self.tape.pop_front().unwrap_or(inputs);
            rules.step(&inputs);
            self.steps.push(inputs);
            self.events.extend_from_slice(&rules.events);
            for waiting in &mut self.waiting {
                *waiting = PlayerInput { tapped: None, bomb: false, use_item: false, ..*waiting };
            }
        }
        self.look_at_the_time();
    }

    /// Lets time pass in a round that others take part in. They are heard even while it stands still.
    fn host(&mut self, host: &mut Host, input: &[PlayerInput; MAX_PLAYERS], seconds: f64) {
        let mut own = Inputs::default();
        for (own, slot) in own.iter_mut().zip(&self.slots).filter(|(_, slot)| self.is_local[**slot]) {
            *own = input[*slot];
        }
        let brains = &mut self.brains;
        let seconds = if self.paused { 0.0 } else { seconds.min(LONGEST_FRAME_MS / 1000.0) };
        host.play(crate::wire::now(), seconds, &own, |world, inputs| {
            for (player, brain) in brains.iter_mut() {
                inputs[*player] = brain.play(world, *player);
            }
        });
        self.steps = host.take_record();
        self.events = host.take_events();
        let slips = host.take_slips();
        if let Some(game) = host.game() {
            self.mirror(game, &slips, seconds as f32);
        }
    }
}

/// When the last but one of them died. The host stops time once the result is settled, so a guest
/// that only counts from when it heard of it would never get there.
fn over_at(rules: &Rules) -> i64 {
    if let Some(coop) = &rules.coop {
        return coop.outcome.map_or(rules.now, |o| o.at);
    }
    let mut deaths: Vec<i64> = rules.tally.players.iter().filter_map(|p| p.died_at).collect();
    deaths.sort();
    let last_but_one = deaths.get(rules.players.len().saturating_sub(2)).copied();
    // Or the last person, if bots are left.
    let people = rules.tally.players.iter().enumerate().filter(|(i, _)| !rules.bots.has(*i)).map(|(_, p)| p.died_at);
    let last_person = people.collect::<Option<Vec<i64>>>().and_then(|all| all.into_iter().max());
    last_but_one.into_iter().chain(last_person).min().unwrap_or(rules.now)
}

/// Which of the players in these slots are bots.
pub fn bots(slots: &[usize], sources: &Sources) -> Bots {
    slots.iter().enumerate().fold(Bots::default(), |all, (player, slot)| match sources[*slot] {
        Some(Source::Bot(_, skill)) => all.with(player, skill),
        _ => all,
    })
}

/// In which slots people of this computer are.
pub fn people(sources: &Sources) -> [bool; MAX_PLAYERS] {
    sources.map(|s| s.is_some_and(Source::is_person))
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
    if round.is_replay {
        return;
    }
    if let Some(guest) = online.guest() {
        follow(&mut round, guest, &input, menu.is_playing(), time.delta_secs_f64());
        return;
    }
    // Also while the next level is chosen, as nobody looks after their player then.
    round.paused = !menu.is_playing();
    if let Some(host) = online.host() {
        if round.rules.is_some() {
            round.host(host, &input.players, time.delta_secs_f64());
        }
    } else if !round.paused {
        // The pause menu can change it.
        if let Some(rules) = &mut round.rules {
            rules.set_smooth(settings.smooth);
        }
        round.advance(time.delta_secs_f64() * 1000.0, &input.players);
    }
}

/// At a guest the round goes on whatever the menu shows, as it is not theirs to stop.
fn follow(round: &mut Round, guest: &mut Guest, input: &Input, is_playing: bool, seconds: f64) {
    let mut own = [PlayerInput::default(); MAX_PLAYERS];
    for slot in (0..MAX_PLAYERS).filter(|slot| is_playing && input.sources[*slot].is_some()) {
        own[slot] = input.players[slot];
    }
    guest.play(crate::wire::now(), &own);
    let slips = guest.take_slips();
    round.events = match guest.game() {
        Some(game) => {
            round.follow(game, &slips, seconds as f32);
            round.is_local = std::array::from_fn(|slot| {
                let player = round.slots.iter().position(|s| *s == slot);
                player.is_some_and(|player| (0..MAX_PLAYERS).any(|person| game.yours(person) == Some(player)))
            });
            round.steps = guest.take_record();
            // These may come a moment later than the round. After it, others may be in the same slots.
            if !round.is_settled {
                round.names = *guest.names();
            }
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
    use boomboom_rules::{ItemKind, Skill};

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
        for _ in 0..1300 {
            round.start(&Settings::default(), &std::array::from_fn(|i| (i < 2).then_some(Source::Pad(i))), default(), &mut dice);
            let level = round.rules.as_ref().unwrap().level;
            assert_ne!(last.replace(level), Some(level));
            seen[level as usize] += 1;
        }
        // About 70 of each, but these are real dice.
        let is_fair = |(level, count): (Level, i32)| if level.is_coop() { count == 0 } else { (30..150).contains(&count) };
        assert!(Level::ALL.into_iter().zip(seen).all(is_fair), "{seen:?}");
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
            round.advance(10.0, &default());
            assert!(round.is_over() && !round.is_decided());
            for _ in 0..30 {
                round.advance(100.0, &default());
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
    fn bots_play_and_count_for_their_kind() {
        let sources: Sources = std::array::from_fn(|i| match i {
            1 => Some(Source::Pad(0)),
            2 | 5 => Some(Source::Bot(i, Skill::Hard)),
            6 => Some(Source::Bot(i, Skill::Easy)),
            _ => None,
        });
        let names = sources.map(|s| s.map_or(default(), |s| if s.is_person() { default() } else { boomboom_net::PlayerName::new(&s.name()) }));
        let (mut settings, mut session) = (Settings::default(), Scores::default());
        settings.level = Some(Level::Temple as usize);
        let mut round = Round::default();
        round.start(&settings, &sources, names, &mut Dice(Rng::new(1)));
        let own = [PlayerInput::default(); MAX_PLAYERS];
        for _ in 0..40 {
            round.advance(100.0, &own);
        }
        assert!(round.steps.iter().any(|s| s[1].held.contains(&true)) && round.steps.iter().all(|s| s[0] == PlayerInput::default()));
        assert_eq!((round.hand(0).is_some(), round.hand(1).is_some()), (true, false), "nobody sees what a bot has");
        // The person dies, and then two bots are left.
        for player in [0, 3] {
            round.rules.as_mut().unwrap().die(player);
        }
        round.look_at_the_time();
        assert!(round.is_over() && round.have_bots_won());
        round.settle(&mut settings, &mut session, false);
        let count = |name: &str| session.named.iter().find(|r| r.name.to_string() == name).map(|r| (r.wins, r.losses, r.tied));
        assert_eq!((count("Hard bot"), count("Easy bot"), session.losses[1], session.ties), (Some((0, 0, 2)), Some((0, 1, 0)), 1, 1));
    }

    #[test]
    fn only_those_here_show_what_they_hold() {
        let mut round = started(&Settings::default());
        for player in &mut round.rules.as_mut().unwrap().players {
            player.item = Item::new(ItemKind::Heatseeker, 0);
        }
        let hands = |round: &Round| [0, 1].map(|i| round.hand(i).map(|item| (item.kind, item.charges)));
        assert_eq!(hands(&round), [Some((ItemKind::Heatseeker, 4)); 2]);
        round.is_local[1] = false;
        assert_eq!(hands(&round), [Some((ItemKind::Heatseeker, 4)), None]);
        // Used up, and dead.
        round.rules.as_mut().unwrap().players[0].item.charges = 0;
        assert_eq!(hands(&round), [Some((ItemKind::None, 0)), None]);
        round.is_local[1] = true;
        round.rules.as_mut().unwrap().players[1].health = 0;
        assert_eq!(hands(&round), [Some((ItemKind::None, 0)); 2]);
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
                round.advance(1000.0 / hz, &[PlayerInput::default(); MAX_PLAYERS]);
            }
            let now = round.rules.unwrap().now;
            assert!((9_990..=10_000).contains(&now), "{now} ms passed at {hz} Hz instead of 10 s");
        }
    }
}
