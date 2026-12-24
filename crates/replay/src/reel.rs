//! A recording to look at: it can go to any moment at once, and knows which ones are worth it.
//!
//! The only way to find out what a round was like after a minute is to play that minute. That is quick, but not quick
//! enough for somebody who drags the time to and fro. So the round is played once at the start, and a copy of it is
//! kept every few seconds. From there it is never far.

use crate::{Change, Inputs, Replay, fields, steps_of, stream::expected};
use boomboom_rules::{ItemKind, World};

/// Steps between two copies, which is five seconds.
const APART: u32 = 1000;
/// Whoever uses the same item again within so many steps is still at it.
const SAME_USE: u32 = 1200;

/// Where somebody is in a recording, apart from the round itself.
#[derive(Clone, Default, Debug)]
pub struct Place {
    /// What the last step was played with.
    pub inputs: Inputs,
    /// The number of the next change.
    next: usize,
}

impl Replay {
    /// Plays one more step. False at the end.
    pub fn step(&self, world: &mut World, place: &mut Place) -> bool {
        let now = steps_of(world);
        if now >= self.steps {
            return false;
        }
        place.inputs = expected(&place.inputs);
        while let Some((_, change)) = self.changes.get(place.next).filter(|c| c.0 == now) {
            match change {
                Change::Inputs(inputs) => place.inputs = *inputs,
                Change::Smooth(smooth) => world.set_smooth(*smooth),
            }
            place.next += 1;
        }
        world.step(&place.inputs);
        true
    }
}

/// Something one may want to see again. Players are counted from 0.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Event {
    Death(usize),
    /// Back among the living.
    Return(usize),
    /// Something that hardly ever happens.
    Use(usize, ItemKind),
    /// Another stage of a co-op level, counted from 0.
    Stage(usize),
    /// At a co-op level this is for everybody.
    Win(Option<usize>),
    Loss,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Moment {
    /// In steps from the start.
    pub at: u32,
    pub event: Event,
}

pub struct Reel {
    pub replay: Replay,
    pub moments: Vec<Moment>,
    /// The first step at which the round was found to go another way than when it was recorded, as the rules have changed
    /// since then.
    pub differs_at: Option<u32>,
    copies: Vec<(World, Place)>,
}

/// Whether many rounds go by without it.
fn is_rare(kind: ItemKind) -> bool {
    use ItemKind::*;
    kind.is_relic() || matches!(kind, Laser | Earthquake | AngelOfDeath | WerewolfHead | Glutton | Stopwatch)
}

/// How often somebody has used such a thing. Some of them work as soon as they are picked up.
fn uses_of(deeds: &boomboom_rules::Deeds, kind: ItemKind) -> u16 {
    use ItemKind::*;
    if kind.is_relic() {
        // Whoever has it uses it all the time.
        return deeds.picked[kind as usize];
    }
    deeds.used[kind as usize] + if matches!(kind, Earthquake | AngelOfDeath | WerewolfHead | Glutton) { deeds.picked[kind as usize] } else { 0 }
}

fn rare() -> impl Iterator<Item = ItemKind> {
    ItemKind::ALL.into_iter().filter(|k| is_rare(*k))
}

/// What is compared before and after a step.
struct Before {
    lives: Vec<(bool, bool)>,
    /// Of the rare ones.
    uses: Vec<Vec<u16>>,
    stage: Option<usize>,
}

impl Before {
    fn of(world: &World) -> Self {
        Before {
            lives: world.players.iter().map(|p| (p.is_alive(), p.undead.is_some())).collect(),
            uses: world.tally.players.iter().map(|p| rare().map(|k| uses_of(p, k)).collect()).collect(),
            stage: world.coop.as_ref().map(|c| usize::from(c.stage)),
        }
    }
}

impl Reel {
    /// Takes about as long as reading a large picture, so better not where somebody waits for the next frame.
    pub fn new(replay: Replay) -> Self {
        let (mut world, mut place) = (World::new(replay.info.meta.config, replay.info.meta.seed), Place::default());
        let mut reel = Reel { copies: vec![(world.clone(), place.clone())], moments: vec![], differs_at: None, replay };
        let mut before = Before::of(&world);
        let mut marks = reel.replay.marks.clone().into_iter().peekable();
        let mut is_over = false;
        while reel.replay.step(&mut world, &mut place) {
            let at = steps_of(&world);
            if at.is_multiple_of(APART) {
                reel.copies.push((world.clone(), place.clone()));
            }
            if let Some((_, sum)) = marks.next_if(|m| m.0 == at)
                && sum != fields::NO_MARK
                && reel.differs_at.is_none()
                && world.checksum() != sum
            {
                reel.differs_at = Some(at);
            }
            reel.look(&world, &mut before, at);
            if world.is_over() && !is_over {
                is_over = true;
                let event = match world.coop.as_ref().and_then(|c| c.outcome) {
                    Some(outcome) if outcome.is_won => Event::Win(None),
                    Some(_) => Event::Loss,
                    None => match world.winner() {
                        Some(winner) => Event::Win(Some(winner)),
                        None => continue,
                    },
                };
                reel.moments.push(Moment { at, event });
            }
        }
        reel
    }

    fn look(&mut self, world: &World, before: &mut Before, at: u32) {
        let mut note = |event| self.moments.push(Moment { at, event });
        let people = world.people();
        for (i, player) in world.players.iter().enumerate().take(people) {
            let now = (player.is_alive(), player.undead.is_some());
            match std::mem::replace(&mut before.lives[i], now) {
                was if was == now => {}
                // Whoever dies in a graveyard may get up at once.
                (true, _) => note(Event::Death(i)),
                (false, _) => note(Event::Return(i)),
            }
        }
        for (i, deeds) in world.tally.players.iter().enumerate().take(people) {
            for (kind, before) in rare().zip(&mut before.uses[i]) {
                let count = uses_of(deeds, kind);
                let is_new = std::mem::replace(before, count) != count;
                let event = Event::Use(i, kind);
                if is_new && !self.moments.iter().rev().take_while(|m| m.at + SAME_USE > at).any(|m| m.event == event) {
                    self.moments.push(Moment { at, event });
                }
            }
        }
        let stage = world.coop.as_ref().map(|c| usize::from(c.stage));
        if stage != std::mem::replace(&mut before.stage, stage)
            && let Some(stage) = stage
        {
            self.moments.push(Moment { at, event: Event::Stage(stage) });
        }
    }

    /// The number of steps.
    pub fn length(&self) -> u32 {
        self.replay.steps
    }

    /// What the round was like after so many steps.
    pub fn at(&self, step: u32) -> (World, Place) {
        let step = step.min(self.length());
        let (mut world, mut place) = self.copies[((step / APART) as usize).min(self.copies.len() - 1)].clone();
        while steps_of(&world) < step && self.replay.step(&mut world, &mut place) {}
        // Nobody has heard any of that.
        world.events.clear();
        (world, place)
    }
}
