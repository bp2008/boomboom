//! Who plays, and with what. Every player slot is one character, whether or not anybody uses it.

use boomboom_rules::{MAX_PLAYERS, Skill};

/// A part of the keyboard that is enough for one player.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Keys {
    Wasd,
    Numpad,
    /// For keyboards without a numpad.
    Ijkl,
}

impl Keys {
    pub const ALL: [Keys; 3] = [Keys::Wasd, Keys::Numpad, Keys::Ijkl];

    pub fn name(self) -> &'static str {
        match self {
            Keys::Wasd => "Keyboard WASD",
            Keys::Numpad => "Keyboard Numpad",
            Keys::Ijkl => "Keyboard IJKL",
        }
    }
}

/// Something one player holds. Gamepads are numbered from 0 in the order they joined.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Source {
    Keys(Keys),
    Pad(usize),
    /// The computer plays in this slot, and nobody holds anything.
    Bot(usize, Skill),
}

impl Source {
    pub fn name(self) -> String {
        match self {
            Source::Keys(keys) => keys.name().into(),
            Source::Pad(n) => format!("Controller {}", n + 1),
            Source::Bot(_, skill) => skill.name().into(),
        }
    }
    pub fn is_pad(self) -> bool {
        matches!(self, Source::Pad(_))
    }
    pub fn is_person(self) -> bool {
        !matches!(self, Source::Bot(..))
    }
}

/// What each slot is played with. Slots with `None` do not take part.
pub type Sources = [Option<Source>; MAX_PLAYERS];

/// Something that can work the menus.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Hand {
    Source(Source),
    /// The mouse, and the keys that belong to no player, such as Enter and the arrows.
    Desk,
}

impl Hand {
    pub fn name(self) -> String {
        match self {
            Hand::Source(source) => source.name(),
            Hand::Desk => "Keyboard & Mouse".into(),
        }
    }

    /// If only one player is at the keyboard, the mouse and all other keys are theirs as well.
    pub fn owner(self, seats: &Sources) -> Hand {
        let mut parts = seats.iter().flatten().filter(|s| matches!(s, Source::Keys(_)));
        match (self, parts.next(), parts.next()) {
            (Hand::Desk, Some(only), None) => Hand::Source(*only),
            _ => self,
        }
    }

    pub fn slot(self, seats: &Sources) -> Option<usize> {
        let Hand::Source(source) = self.owner(seats) else { return None };
        slot_of(seats, source)
    }
}

pub fn slot_of(seats: &Sources, source: Source) -> Option<usize> {
    seats.iter().position(|s| *s == Some(source))
}

pub fn is_bot(seats: &Sources, slot: usize) -> bool {
    seats[slot].is_some_and(|s| !s.is_person())
}

/// Gives the first free slot to something nobody has used before. Those of `guests` are taken. If all are, a bot has
/// to go, and if there is none, there is no room.
pub fn sit_down(seats: &mut Sources, guests: &[bool; MAX_PLAYERS], source: Source) {
    let free = |i: &usize| seats[*i].is_none();
    if slot_of(seats, source).is_none()
        && let Some(slot) = (0..MAX_PLAYERS).find(|i| free(i) && !guests[*i]).or_else(|| (0..MAX_PLAYERS).rfind(|i| is_bot(seats, *i)))
    {
        seats[slot] = Some(source);
    }
}

/// Leaves the slot, if there was one.
pub fn stand_up(seats: &mut Sources, source: Source) {
    seats.iter_mut().filter(|s| **s == Some(source)).for_each(|s| *s = None);
}

/// Two slots change places, with whoever is there.
pub fn swap_places(seats: &mut Sources, a: usize, b: usize) {
    seats.swap(a, b);
    for slot in [a, b] {
        // Bots are known by where they are.
        if let Some(Source::Bot(at, _)) = &mut seats[slot] {
            *at = slot;
        }
    }
}

/// How long one hand keeps the menus to itself without doing anything, in seconds.
pub const PATIENCE: f32 = 4.0;

/// Sees to it that only one hand at a time works the menus.
#[derive(Default, Debug)]
pub struct Control {
    /// And when it was last used.
    holder: Option<(Hand, f32)>,
    /// Who had it before.
    last: Option<Hand>,
}

/// Whether a press counts.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Verdict {
    Yes,
    /// It took over the menus from somebody else, who may have left them at anything. So it should not
    /// choose that by accident.
    Careful,
    No,
}

impl Control {
    pub fn holder(&self) -> Option<Hand> {
        self.holder.map(|h| h.0)
    }

    /// A press by this hand.
    pub fn ask(&mut self, hand: Hand, seats: &Sources, now: f32) -> Verdict {
        let is_same = |other: Hand| other.owner(seats) == hand.owner(seats);
        let verdict = match (self.holder, self.last) {
            (Some((holder, _)), _) if is_same(holder) => Verdict::Yes,
            (Some(_), _) => return Verdict::No,
            (None, Some(last)) if !is_same(last) => Verdict::Careful,
            (None, _) => Verdict::Yes,
        };
        self.give(hand, now);
        verdict
    }

    pub fn give(&mut self, hand: Hand, now: f32) {
        (self.holder, self.last) = (Some((hand, now)), Some(hand));
    }

    /// Something is held down or moved, which is not worth a press.
    pub fn keep(&mut self, hand: Hand, seats: &Sources, now: f32) {
        if let Some((holder, used)) = &mut self.holder
            && holder.owner(seats) == hand.owner(seats)
        {
            *used = now;
        }
    }

    pub fn release(&mut self) {
        self.holder = None;
    }

    /// Nobody has it, and nobody had it before.
    pub fn forget(&mut self) {
        *self = Control::default();
    }

    /// Takes it from those who are idle or no longer there.
    pub fn expire(&mut self, now: f32, is_there: impl Fn(Hand) -> bool) {
        if self.holder.is_some_and(|(hand, used)| now - used > PATIENCE || !is_there(hand)) {
            self.holder = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WASD: Source = Source::Keys(Keys::Wasd);
    const NUMPAD: Source = Source::Keys(Keys::Numpad);
    const PAD: Source = Source::Pad(0);

    #[test]
    fn everybody_gets_a_slot_of_their_own() {
        let mut seats = Sources::default();
        for source in [PAD, WASD, PAD, NUMPAD] {
            sit_down(&mut seats, &[false; MAX_PLAYERS], source);
        }
        assert_eq!(seats[..4], [Some(PAD), Some(WASD), Some(NUMPAD), None]);
        stand_up(&mut seats, WASD);
        sit_down(&mut seats, &[false; MAX_PLAYERS], Source::Pad(1));
        assert_eq!(seats[..3], [Some(PAD), Some(Source::Pad(1)), Some(NUMPAD)]);
        (2..12).for_each(|i| sit_down(&mut seats, &[false; MAX_PLAYERS], Source::Pad(i)));
        assert_eq!(slot_of(&seats, Source::Pad(6)), Some(7));
        assert_eq!(slot_of(&seats, Source::Pad(7)), None, "there are only eight");
    }

    #[test]
    fn bots_make_room_for_people() {
        let mut seats: Sources = std::array::from_fn(|i| Some(Source::Bot(i, Skill::Easy)));
        seats[7] = Some(PAD);
        sit_down(&mut seats, &[false; MAX_PLAYERS], WASD);
        assert_eq!(seats[5..], [Some(Source::Bot(5, Skill::Easy)), Some(WASD), Some(PAD)]);
        assert_eq!(Hand::Desk.slot(&seats), Some(6), "nobody else is at the keyboard");
    }

    #[test]
    fn the_mouse_belongs_to_whoever_is_alone_at_the_keyboard() {
        let mut seats = Sources::default();
        assert_eq!(Hand::Desk.slot(&seats), None);
        sit_down(&mut seats, &[false; MAX_PLAYERS], PAD);
        sit_down(&mut seats, &[false; MAX_PLAYERS], WASD);
        assert_eq!(Hand::Desk.slot(&seats), Some(1));
        sit_down(&mut seats, &[false; MAX_PLAYERS], NUMPAD);
        assert_eq!(Hand::Desk.slot(&seats), None);
    }

    #[test]
    fn one_hand_at_a_time() {
        let mut seats = Sources::default();
        [PAD, WASD].into_iter().for_each(|s| sit_down(&mut seats, &[false; MAX_PLAYERS], s));
        let mut c = Control::default();
        let (pad, wasd) = (Hand::Source(PAD), Hand::Source(WASD));
        assert_eq!(c.ask(pad, &seats, 0.0), Verdict::Yes);
        assert_eq!(c.ask(wasd, &seats, 1.0), Verdict::No);
        assert_eq!(c.ask(pad, &seats, 3.0), Verdict::Yes);
        c.expire(3.0 + PATIENCE - 0.1, |_| true);
        assert_eq!(c.holder(), Some(pad));
        c.keep(pad, &seats, 5.0);
        c.keep(wasd, &seats, 8.0);
        c.expire(5.0 + PATIENCE + 0.1, |_| true);
        assert_eq!(c.holder(), None);
        // Coming back to it is no different from never having left.
        assert_eq!(c.ask(pad, &seats, 10.0), Verdict::Yes);
        c.release();
        assert_eq!(c.ask(Hand::Desk, &seats, 10.0), Verdict::Careful);
        assert_eq!(c.ask(wasd, &seats, 10.0), Verdict::Yes, "that is the same person");
        // Unplugged.
        c.expire(10.0, |hand| hand == pad);
        assert_eq!(c.holder(), None);
    }
}
