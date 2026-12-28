//! What there is in the bedroom where everybody is tiny: a word that has to be typed by stepping on the keys, a puzzle
//! whose pieces are hidden in the blocks, and a toy train that goes round and round.

use crate::{Coop, Dir, ItemKind, Offset, Pos, Rng, Sound, TICK_MS, Tile, World, maps::Goal};

/// The first word is always the same. Two of the same letter never follow each other.
const FIRST: &str = "BOMB";
const SECOND: [&str; 4] = ["STORM", "ROBOT", "MOTOR", "ROBOTS"];

/// What has to be typed. Every key is a tile, and only the next one does anything.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Typing {
    pub words: [&'static str; 2],
    /// How many letters of both together are there already.
    pub done: usize,
    pub typed_at: i64,
}

impl Typing {
    pub(crate) fn new(rng: &mut Rng) -> Self {
        Typing { words: [FIRST, SECOND[rng.below(SECOND.len() as u32) as usize]], done: 0, typed_at: -10_000 }
    }
    /// The word they are at, and how much of it there is.
    pub fn word(&self) -> (&'static str, usize) {
        let first = self.words[0].len();
        if self.done < first { (self.words[0], self.done) } else { (self.words[1], self.done - first) }
    }
    pub fn next(&self) -> Option<char> {
        let (word, done) = self.word();
        word.as_bytes().get(done).map(|b| *b as char)
    }
}

/// How many pieces of the puzzle there are, and how many they have. Each is a tile of the bridge.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Puzzle {
    pub found: i32,
    pub total: i32,
}

const PIECES: i32 = 6;

/// Milliseconds per tile, how many tiles long it is, and how hard it hits.
const PACE_MS: i64 = 155;
pub const CARS: usize = 5;
const RUNS_OVER: i32 = 30;
const SCRAPES: i32 = 9;
const SCRAPES_MS: i64 = 450;
/// How long it waits before it leaves for the first time, and after a bomb has thrown it off the rails.
const WAITS_MS: i64 = 9_000;
const DERAILED_MS: i64 = 5_000;

/// A toy train. Nobody drives it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Loco {
    /// All tiles with rails, in the order in which it gets to them.
    pub rails: Vec<Pos>,
    walked: i64,
    pub held_until: i64,
    /// Whether it lies there because of a bomb.
    pub is_derailed: bool,
}

impl Loco {
    pub(crate) fn new(rails: Vec<Pos>, now: i64) -> Self {
        Loco { rails, walked: CARS as i64 * PACE_MS, held_until: now + WAITS_MS, is_derailed: false }
    }
    pub fn is_held(&self, now: i64) -> bool {
        now < self.held_until
    }
    /// How many tiles its front has come so far, with every step of it.
    pub fn along(&self) -> f32 {
        self.walked as f32 / PACE_MS as f32
    }
    fn tile(&self, along: i64) -> Pos {
        self.rails[along.rem_euclid(self.rails.len() as i64) as usize]
    }
    /// The tiles below it, from the front to the back.
    pub fn cars(&self) -> impl Iterator<Item = Pos> + '_ {
        let front = self.walked / PACE_MS;
        (0..CARS as i64).map(move |k| self.tile(front - k))
    }
    /// The tiles it gets to next, and when.
    pub(crate) fn ahead(&self, now: i64) -> impl Iterator<Item = (Pos, i64)> + '_ {
        let front = self.walked / PACE_MS;
        (1..16).map(move |k| (self.tile(front + k), now.max(self.held_until) + (front + k) * PACE_MS - self.walked))
    }
    pub(crate) fn passes_in(&self) -> i64 {
        CARS as i64 * PACE_MS
    }
    pub(crate) fn write_state(&self, out: &mut impl FnMut(i64)) {
        [self.walked, self.held_until, i64::from(self.is_derailed)].into_iter().for_each(out);
    }
}

/// The rails of a stage, which go round without ever branching.
pub(crate) fn rails(all: &[Pos]) -> Vec<Pos> {
    let Some(first) = all.first().copied() else { return vec![] };
    let mut path = vec![first];
    while let Some(here) = path.last().copied()
        && let Some(next) = Dir::ALL.into_iter().map(|d| here + d).find(|p| all.contains(p) && !path.contains(p))
    {
        path.push(next);
    }
    path
}

impl Coop {
    /// Where the key with this letter is.
    pub fn key(&self, letter: char) -> Option<Pos> {
        self.map().all(letter.to_ascii_lowercase()).next()
    }
    /// All of them.
    pub fn keys(&self) -> impl Iterator<Item = (char, Pos)> + '_ {
        let map = self.map();
        map.tiles().filter_map(|p| Some((map.sign(p).filter(char::is_ascii_lowercase)?.to_ascii_uppercase(), p)))
    }
    /// The one that has to be stepped on next.
    pub fn next_key(&self) -> Option<Pos> {
        self.key(self.typing.as_ref()?.next()?)
    }
}

impl World {
    /// Hides the pieces of the puzzle, far from each other, and thinks of a word.
    pub(crate) fn prepare_toys(&mut self, goal: Goal) {
        if goal == Goal::Spell {
            let typing = Typing::new(&mut self.rng);
            self.coop.iter_mut().for_each(|c| c.typing = Some(typing.clone()));
        }
        if goal != Goal::Find {
            return;
        }
        let blocks: Vec<Pos> = self.squares().filter(|(_, s)| s.tile == Tile::Block && !s.has_relic).map(|(p, _)| p).collect();
        let mut hidden: Vec<Pos> = vec![];
        for _ in 0..60 {
            if hidden.len() as i32 == PIECES {
                break;
            }
            // The best of a few, so that they are neither together nor always in the same corners.
            let some: Vec<Pos> = (0..6).filter_map(|_| blocks.get(self.rng.below(blocks.len().max(1) as u32) as usize).copied()).collect();
            let gap = |p: &Pos| hidden.iter().map(|q| q.distance(*p)).min().unwrap_or(99);
            hidden.extend(some.into_iter().max_by_key(gap).filter(|p| !hidden.contains(p)));
        }
        hidden.iter().for_each(|p| self.square_mut(*p).has_piece = true);
        let puzzle = Puzzle { found: 0, total: hidden.len() as i32 };
        self.coop.iter_mut().for_each(|c| c.puzzle = Some(puzzle));
    }

    /// Somebody has got one.
    pub(crate) fn find_piece(&mut self) {
        self.coop.iter_mut().filter_map(|c| c.puzzle.as_mut()).for_each(|p| p.found += 1);
        self.sound(Sound::PieceFound);
    }

    /// Whether everything that has to be typed or found is there.
    pub(crate) fn are_toys_done(&self) -> bool {
        let Some(coop) = &self.coop else { return false };
        match coop.goal() {
            Goal::Spell => coop.typing.as_ref().is_some_and(|t| t.next().is_none()),
            Goal::Find => coop.puzzle.is_some_and(|p| p.found >= p.total),
            _ => false,
        }
    }

    /// Whoever stands on the next key has pressed it.
    pub(crate) fn update_typing(&mut self) {
        let now = self.now;
        let Some(key) = self.coop.as_ref().and_then(Coop::next_key) else { return };
        if !self.players.iter().any(|p| p.is_alive() && !p.is_boss() && p.pos == key) {
            return;
        }
        let Some(typing) = self.coop.as_mut().and_then(|c| c.typing.as_mut()) else { return };
        (typing.done, typing.typed_at) = (typing.done + 1, now);
        let is_whole = typing.word().1 == 0 || typing.next().is_none();
        self.sound(if is_whole { Sound::WordTyped } else { Sound::KeyPressed });
    }

    pub(crate) fn update_loco(&mut self) {
        let now = self.now;
        if self.are_foes_held() {
            return;
        }
        let Some(loco) = self.hazards.loco.as_mut() else { return };
        if now == loco.held_until {
            loco.is_derailed = false;
            self.sound(Sound::ToyTrainWhistles);
            return;
        }
        if loco.is_held(now) {
            return;
        }
        loco.walked += TICK_MS;
        let is_next = loco.walked % PACE_MS == 0;
        let cars: Vec<Pos> = loco.cars().collect();
        if is_next && loco.walked / PACE_MS % 14 == 0 {
            self.sound(Sound::ToyTrainRolls);
        }
        if is_next {
            let front = cars[0];
            self.crush(front);
            self.set_off(self.square(front).and_then(|s| s.bomb));
            let is_hit = |w: &World, i: usize| w.players[i].is_alive() && w.players[i].pos == front;
            if (0..self.players.len()).any(|i| is_hit(self, i)) {
                self.sound(Sound::ToyTrainHits);
            }
            (0..self.players.len()).filter(|i| is_hit(self, *i)).collect::<Vec<_>>().into_iter().for_each(|i| self.harm(i, RUNS_OVER));
            self.hurt_npcs(&|p, _| p == front, RUNS_OVER);
        }
        if now % SCRAPES_MS == 0 {
            for i in 0..self.players.len() {
                if self.players[i].is_alive() && cars[1..].contains(&self.players[i].pos) {
                    self.harm(i, SCRAPES);
                }
            }
        }
    }

    /// Something has gone off there.
    pub(crate) fn derail(&mut self, at: Pos) {
        let now = self.now;
        let Some(loco) = self.hazards.loco.as_mut() else { return };
        if loco.is_held(now) || !loco.cars().any(|p| p.distance(at) <= 1) {
            return;
        }
        (loco.held_until, loco.is_derailed) = (now + DERAILED_MS, true);
        self.sound(Sound::ToyTrainHits);
    }

    /// Puts another player into one, who can't do anything until it bursts.
    pub(crate) fn bubble(&mut self, i: usize) {
        const FLOATS_MS: i64 = 1_700;
        const SPARES_MS: i64 = 2_600;
        let (now, p) = (self.now, &mut self.players[i]);
        if p.is_alive() && now >= p.spared_until {
            (p.bubbled_until, p.spared_until, p.slipping) = (now + FLOATS_MS, now + FLOATS_MS + SPARES_MS, None);
            p.freeze(now, FLOATS_MS);
        }
    }

    /// Puts everybody there into a bubble. False if nobody is.
    pub(crate) fn catch_in_bubble(&mut self, here: Offset) -> bool {
        const FLOATS_MS: i64 = 3_600;
        let now = self.now;
        let mut has_one = false;
        for k in 0..self.npcs.len() {
            let n = &self.npcs[k];
            if n.kind.is_foe() && !n.is_entering(now) && n.fallen.is_none() && crate::smooth::close(here, crate::smooth::spot(n.pos, n.offset)) {
                let n = &mut self.npcs[k];
                (n.bubbled, n.iced_until, n.aims_until) = (Some(now + FLOATS_MS), now + FLOATS_MS, None);
                has_one = true;
            }
        }
        has_one
    }
}

impl ItemKind {
    /// Nothing destroys these: the relics, and what a stage can't be won without.
    pub(crate) const fn is_precious(self) -> bool {
        self.is_relic() || matches!(self, ItemKind::PuzzlePiece | ItemKind::PowerCell)
    }
}
