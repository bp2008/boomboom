//! The players' screen: a card for every slot, and a cursor for everything that somebody holds, so that all can
//! choose at the same time. Pressing on a card opens a short list of what can be done there, with what most people
//! want first. Others at other computers see the same cards, but the host decides who gets which.

use crate::{
    canvas::{Atlas, Canvas, Font, Fonts, Picture, Region, Rgba, WHITE},
    classic::{Look as Person, draw_person},
    hud::COLOURS,
    input::{Input, Press},
    names::Naming,
    online::{Latency, Party},
    players::{Hand, Keys, PATIENCE, Source, sit_down, slot_of, stand_up, swap_places},
    round::call,
    settings::Settings,
    ui::{self, DIM, FAINT, Look, PALE, SMALL, State, TEXT, TINY, Tone, WARN, Widget, button, widget, write},
};
use bevy::prelude::*;
use boomboom_net::{Device, NOBODY, Seat, THE_HOST};
use boomboom_rules::{Dir, MAX_PLAYERS, Skill, most_players, spawns};

const NOTE_SECONDS: f32 = 3.5;
/// Whoever moves the mouse further than this with a card under it wants to move the card.
const DRAG: f32 = 24.0;

/// What a cursor can be on.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Spot {
    Slot(usize),
    AddBot,
    BySlot,
    Done,
}

/// Something in the list of a card.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Deed {
    Play,
    AddBot,
    /// How well the bot plays. Left and right change it, and so does choosing it.
    Skill(Skill),
    Name,
    /// Picks the card up, to put it down somewhere else.
    Move,
    /// With whoever is there.
    ChangePlaces,
    Stop,
    /// Somebody else, who does not seem to be there any more.
    TakeOut,
    RemoveBot,
    /// A computer with this many people.
    Remove(usize),
}

/// Who has a slot.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Who {
    Nobody,
    Here(Source),
    Bot(Skill),
    Away(Seat),
}

/// Something to be done that takes more than the seats of this computer.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Ask {
    /// Everybody at the computer of whoever has this slot.
    Remove(usize),
    /// These two change places.
    Swap(usize, usize),
    /// Somebody here wants that slot, which is up to the host.
    Want { person: usize, slot: usize },
    /// Names are to belong to something else.
    NamesBySlot,
}

struct Cursor {
    hand: Hand,
    at: Spot,
    /// The list of the card is open, at this line.
    line: Option<usize>,
    /// The card that is being moved.
    carries: Option<usize>,
    /// When it was last used, if ever.
    used: Option<f32>,
    /// The next press removes somebody.
    is_sure: bool,
}

impl Cursor {
    fn is_idle(&self, now: f32) -> bool {
        self.used.is_none_or(|used| now - used > PATIENCE)
    }
    fn go(&mut self, at: Spot) {
        (self.at, self.line, self.is_sure) = (at, None, false);
    }
}

#[derive(Default)]
pub struct Roster {
    cursors: Vec<Cursor>,
    mouse: Option<Vec2>,
    /// Where the mouse went down on which card.
    grip: Option<(usize, Vec2)>,
    is_dragging: bool,
    /// Why something did not work, and until when to say so.
    note: Option<(String, f32)>,
    /// How well the next bot plays.
    skill: Option<Skill>,
    /// For somebody else to see to.
    pub asks: Vec<Ask>,
    /// Somebody says who they are. Everything else waits meanwhile.
    pub naming: Option<Naming>,
}

const CARD: Vec2 = Vec2::new(435.0, 332.0);
const GAP: f32 = 20.0;
const HEAD: f32 = 62.0;
const LINE: f32 = 60.0;

fn card(slot: usize) -> Rect {
    let (column, row) = ((slot % 4) as f32, (slot / 4) as f32);
    let left = 60.0 + column * (CARD.x + GAP);
    let top = 952.0 - row * (CARD.y + GAP);
    Rect::new(left, top - CARD.y, left + CARD.x, top)
}
/// One of the lines of its list.
fn line(slot: usize, i: usize) -> Rect {
    let card = card(slot);
    let top = card.max.y - HEAD - 12.0 - i as f32 * (LINE + 4.0);
    Rect::new(card.min.x + 14.0, top - LINE, card.max.x - 14.0, top)
}
fn place(spot: Spot) -> Rect {
    match spot {
        Spot::Slot(slot) => card(slot),
        Spot::AddBot => Rect::new(60.0, 158.0, 435.0, 242.0),
        Spot::BySlot => Rect::new(455.0, 158.0, 1105.0, 242.0),
        Spot::Done => Rect::new(1425.0, 158.0, 1860.0, 242.0),
    }
}

/// Whoever is alone at the keyboard also has the mouse and all other keys.
fn whose(hand: Hand, input: &Input) -> Hand {
    match (hand, &input.keys[..]) {
        (Hand::Desk, [only]) => Hand::Source(Source::Keys(*only)),
        _ => hand,
    }
}

fn who(slot: usize, input: &Input, party: &Party) -> Who {
    let seat = party.seats[slot];
    if party.is_guest {
        return match party.own.iter().position(|s| *s == Some(slot)).and_then(|person| input.seats[person]) {
            Some(source) => Who::Here(source),
            None if seat.owner == NOBODY || seat.owner == party.you => Who::Nobody,
            None => Who::Away(seat),
        };
    }
    match input.seats[slot] {
        Some(Source::Bot(_, skill)) => Who::Bot(skill),
        Some(source) => Who::Here(source),
        // Somebody here may have just left it.
        None if !party.is_host || matches!(seat.owner, NOBODY | THE_HOST) => Who::Nobody,
        None => Who::Away(seat),
    }
}

/// The slot of something here, as everybody knows it.
fn slot_for(source: Source, input: &Input, party: &Party) -> Option<usize> {
    let slot = slot_of(&input.seats, source)?;
    if party.is_guest { party.own[slot] } else { Some(slot) }
}

/// What a hand would play with. The mouse has keys to offer, unless others play with all of them.
fn player_of(hand: Hand, input: &Input) -> Option<Source> {
    match hand {
        Hand::Source(source) => Some(source),
        Hand::Desk if input.keys.is_empty() => Some(Source::Keys(Keys::Wasd)),
        Hand::Desk => input.keys.iter().map(|k| Source::Keys(*k)).find(|s| slot_of(&input.seats, *s).is_none()),
    }
}

fn next_skill(skill: Skill, up: bool) -> Skill {
    let all = Skill::ALL;
    all[(skill as usize + if up { 1 } else { all.len() - 1 }) % all.len()]
}

impl Roster {
    /// Nobody has moved yet.
    pub fn open(&mut self) {
        *self = Roster { skill: self.skill, mouse: self.mouse, ..default() };
    }

    /// Whether whoever plays with this has done nothing for a while.
    fn is_idle(&self, source: Source, now: f32) -> bool {
        self.cursors.iter().find(|c| c.hand == Hand::Source(source)).is_none_or(|c| c.is_idle(now))
    }

    /// What this hand can do with a slot. What most people want comes first.
    fn deeds(&self, hand: Hand, slot: usize, input: &Input, party: &Party, now: f32) -> Vec<Deed> {
        let may_play = player_of(hand, input).is_some();
        let all: Vec<(Deed, bool)> = match who(slot, input, party) {
            Who::Nobody => vec![(Deed::Play, may_play), (Deed::AddBot, !party.is_guest)],
            Who::Bot(skill) => vec![(Deed::Skill(skill), true), (Deed::Play, may_play), (Deed::Move, true), (Deed::RemoveBot, true)],
            Who::Here(source) if hand == Hand::Source(source) => vec![(Deed::Name, true), (Deed::Move, !party.is_guest), (Deed::Stop, true)],
            Who::Here(source) if hand == Hand::Desk || self.is_idle(source, now) => vec![(Deed::Name, true), (Deed::Move, !party.is_guest), (Deed::TakeOut, true)],
            Who::Here(_) => {
                let has_place = matches!(hand, Hand::Source(own) if slot_of(&input.seats, own).is_some());
                vec![(Deed::ChangePlaces, has_place && !party.is_guest)]
            }
            Who::Away(seat) => vec![(Deed::Move, party.is_host), (Deed::Remove(party.seats.iter().filter(|s| s.owner == seat.owner).count()), party.is_host)],
        };
        all.into_iter().filter(|d| d.1).map(|d| d.0).collect()
    }

    fn widgets(&self, input: &Input, party: &Party) -> Vec<Widget<Spot>> {
        let mut all: Vec<_> = (0..MAX_PLAYERS).map(|slot| button(Spot::Slot(slot), card(slot), "", Tone::Plain)).collect();
        if !party.is_guest {
            let is_full = (0..MAX_PLAYERS).all(|slot| who(slot, input, party) != Who::Nobody);
            all.push(button(Spot::AddBot, place(Spot::AddBot), "Add a Bot", Tone::Plain).off(is_full));
            all.push(widget(Spot::BySlot, place(Spot::BySlot), Look::Switch { text: "Names stay with the slots".into(), note: "", is_on: input.by_slot }));
        }
        all.push(button(Spot::Done, place(Spot::Done), "Done", Tone::Main));
        all
    }

    fn spot_at(&self, at: Vec2, input: &Input, party: &Party) -> Option<Spot> {
        self.widgets(input, party).into_iter().find(|w| !w.is_off && w.area.contains(at)).map(|w| w.id)
    }

    /// Finds the cursor of this hand, or gives it one.
    fn cursor(&mut self, hand: Hand, input: &Input, party: &Party) -> usize {
        if let Some(i) = self.cursors.iter().position(|c| c.hand == hand) {
            return i;
        }
        let at = match hand {
            Hand::Source(source) => match slot_for(source, input, party) {
                Some(slot) => Spot::Slot(slot),
                None => Spot::Slot((0..MAX_PLAYERS).find(|slot| who(*slot, input, party) == Who::Nobody).unwrap_or(0)),
            },
            Hand::Desk => Spot::Done,
        };
        self.cursors.push(Cursor { hand, at, line: None, carries: None, used: None, is_sure: false });
        self.cursors.len() - 1
    }

    /// `at` counts from the corner of the 1920 x 1080 in the middle. A mouse that lies still does not get in the way.
    pub fn point(&mut self, at: Vec2, is_down: bool, input: &mut Input, settings: &Settings, party: &Party, now: f32) {
        let has_moved = self.mouse.replace(at).is_some_and(|before| before != at);
        if let Some(naming) = &mut self.naming {
            let known = naming.count_known(input, settings);
            naming.point(at, known);
            return;
        }
        if self.grip.is_some_and(|(_, from)| from.distance(at) > DRAG) && is_down {
            self.is_dragging = true;
        }
        if has_moved {
            let hand = whose(Hand::Desk, input);
            let spot = self.spot_at(at, input, party);
            let i = self.cursor(hand, input, party);
            self.cursors[i].used = Some(now);
            match (self.cursors[i].line, spot) {
                (Some(_), _) if !self.is_dragging => {
                    // The list stays open until somebody presses beside it.
                    if let Spot::Slot(slot) = self.cursors[i].at {
                        let count = self.deeds(hand, slot, input, party, now).len();
                        if let Some(under) = (0..count).find(|k| line(slot, *k).contains(at)) {
                            self.cursors[i].line = Some(under);
                        }
                    }
                }
                (_, Some(spot)) => self.cursors[i].go(spot),
                _ => {}
            }
        }
        if self.is_dragging {
            let hand = whose(Hand::Desk, input);
            let i = self.cursor(hand, input, party);
            let grip = self.grip.map(|g| g.0);
            if self.cursors[i].carries.is_none() {
                let may_move = grip.is_some_and(|slot| self.deeds(Hand::Desk, slot, input, party, now).contains(&Deed::Move));
                self.is_dragging = may_move;
                if may_move {
                    self.cursors[i].line = None;
                    self.cursors[i].carries = grip;
                }
            }
        }
        if !is_down {
            if std::mem::take(&mut self.is_dragging) {
                let i = self.cursor(whose(Hand::Desk, input), input, party);
                if let Some(Spot::Slot(to)) = self.spot_at(at, input, party) {
                    self.put_down(i, to, input);
                }
                self.cursors[i].carries = None;
            }
            self.grip = None;
        }
    }

    /// The cursors come and go with their devices.
    pub fn update(&mut self, input: &Input, party: &Party, now: f32, seconds: f32) {
        self.cursors.retain(|c| match c.hand {
            Hand::Source(source) => input.known().any(|s| s == source),
            Hand::Desk => whose(Hand::Desk, input) == Hand::Desk,
        });
        for source in input.known().collect::<Vec<_>>() {
            self.cursor(Hand::Source(source), input, party);
        }
        self.naming.take_if(|n| !input.known().any(|s| s == n.source));
        for i in 0..self.cursors.len() {
            let c = &self.cursors[i];
            // What was there may be gone by now, and others may have put away their controller.
            let count = if let Spot::Slot(slot) = c.at { self.deeds(c.hand, slot, input, party, now).len() } else { 0 };
            let is_over = count == 0 || c.is_idle(now) && c.hand != whose(Hand::Desk, input);
            let is_lost = c.carries.is_some_and(|slot| who(slot, input, party) == Who::Nobody);
            let c = &mut self.cursors[i];
            c.line = c.line.filter(|_| !is_over).map(|l| l.min(count - 1));
            c.carries = c.carries.filter(|_| !is_lost);
            if self.naming.is_some() {
                // Nobody has gone away, they only wait.
                c.used = c.used.map(|used| used + seconds);
            } else if input.reaches.iter().any(|r| r.hand == c.hand) {
                c.used = Some(now);
            }
        }
        self.note.take_if(|n| now > n.1);
    }

    fn say(&mut self, text: impl Into<String>, now: f32) {
        self.note = Some((text.into(), now + NOTE_SECONDS));
    }

    /// Does what was asked for. True to leave the screen.
    pub fn press(&mut self, input: &mut Input, settings: &Settings, party: &Party, hand: Hand, press: Press, now: f32) -> bool {
        let is_mouse = press == Press::Click;
        let hand = whose(hand, input);
        let i = self.cursor(hand, input, party);
        self.cursors[i].used = Some(now);
        if is_mouse {
            let Some(at) = self.mouse else { return false };
            let spot = self.spot_at(at, input, party);
            if let (Some(_), Spot::Slot(slot)) = (self.cursors[i].line, self.cursors[i].at) {
                let count = self.deeds(hand, slot, input, party, now).len();
                let under = (0..count).find(|k| line(slot, *k).contains(at));
                self.cursors[i].line = under;
                if under.is_none() && spot == Some(Spot::Slot(slot)) {
                    return false;
                }
            }
            // Not from within a list, where a click means something else.
            self.grip = match spot {
                Some(Spot::Slot(slot)) if self.cursors[i].line.is_none() => Some((slot, at)),
                _ => None,
            };
            match spot {
                Some(spot) if self.cursors[i].line.is_none() => self.cursors[i].go(spot),
                Some(_) => {}
                None => return false,
            }
        }
        let cursor = &mut self.cursors[i];
        let is_choice = is_mouse || matches!(press, Press::Bomb | Press::Enter);
        match (press, cursor.carries, cursor.line, cursor.at) {
            // --- Moving a card ---
            (Press::Menu | Press::Item, Some(_), ..) => cursor.carries = None,
            (_, Some(_), _, Spot::Slot(to)) if is_choice => {
                self.put_down(i, to, input);
                self.cursors[i].carries = None;
            }
            // --- In the list of a card ---
            (Press::Menu | Press::Item, _, Some(_), _) => (cursor.line, cursor.is_sure) = (None, false),
            (Press::Move(dir), _, Some(at), Spot::Slot(slot)) => {
                let deeds = self.deeds(hand, slot, input, party, now);
                let cursor = &mut self.cursors[i];
                match (dir, deeds.get(at)) {
                    (Dir::Up, _) => cursor.line = Some((at + deeds.len() - 1) % deeds.len()),
                    (Dir::Down, _) => cursor.line = Some((at + 1) % deeds.len()),
                    (_, Some(Deed::Skill(skill))) => {
                        self.skill = Some(next_skill(*skill, dir == Dir::Right));
                        input.seats[slot] = self.skill.map(|s| Source::Bot(slot, s));
                    }
                    _ => {}
                }
                self.cursors[i].is_sure = false;
            }
            (_, _, Some(at), Spot::Slot(slot)) if is_choice => {
                let deed = self.deeds(hand, slot, input, party, now).get(at).copied();
                if let Some(deed) = deed {
                    self.act(i, slot, deed, input, settings, party, now);
                }
            }
            // --- Everywhere else ---
            (Press::Menu, ..) => return true,
            (Press::Move(dir), ..) => {
                let from = cursor.at;
                if let Some(to) = ui::step(&self.widgets(input, party), from, dir) {
                    self.cursors[i].go(to);
                }
            }
            (_, _, _, spot) if is_choice => return self.choose(i, spot, input, party, now),
            _ => {}
        }
        false
    }

    fn choose(&mut self, i: usize, spot: Spot, input: &mut Input, party: &Party, now: f32) -> bool {
        match spot {
            Spot::Done => return true,
            Spot::BySlot => self.asks.push(Ask::NamesBySlot),
            Spot::AddBot => {
                if let Some(slot) = (0..MAX_PLAYERS).find(|slot| who(*slot, input, party) == Who::Nobody) {
                    input.seats[slot] = Some(Source::Bot(slot, self.skill.unwrap_or(Skill::Medium)));
                }
            }
            Spot::Slot(slot) => {
                let hand = self.cursors[i].hand;
                let is_taken = |c: &Cursor| c.hand != hand && c.at == spot && c.line.is_some() && !c.is_idle(now);
                if let Some(other) = self.cursors.iter().find(|c| is_taken(c)) {
                    let text = format!("{} is choosing something there.", other.hand.name());
                    self.say(text, now);
                } else if !self.deeds(hand, slot, input, party, now).is_empty() {
                    self.cursors[i].line = Some(0);
                } else {
                    let text = match who(slot, input, party) {
                        Who::Here(source) => format!("{} is in use.", source.name()),
                        _ => "Only the host can move others, or remove them.".into(),
                    };
                    self.say(text, now);
                }
            }
        }
        false
    }

    #[allow(clippy::too_many_arguments)]
    fn act(&mut self, i: usize, slot: usize, deed: Deed, input: &mut Input, settings: &Settings, party: &Party, now: f32) {
        let hand = self.cursors[i].hand;
        let there = if let Who::Here(source) = who(slot, input, party) { Some(source) } else { None };
        // Most of it is done with one press.
        let line = self.cursors[i].line.take();
        match deed {
            Deed::Play => {
                let Some(source) = player_of(hand, input) else { return };
                if let Source::Keys(keys) = source
                    && !input.keys.contains(&keys)
                {
                    input.keys.push(keys);
                }
                if party.is_guest {
                    // The slots here only say who is who. Which one that is in the game is up to the host.
                    sit_down(&mut input.seats, &[false; MAX_PLAYERS], source);
                    self.asks.extend(slot_of(&input.seats, source).map(|person| Ask::Want { person, slot }));
                } else {
                    stand_up(&mut input.seats, source);
                    input.seats[slot] = Some(source);
                }
            }
            Deed::AddBot => {
                input.seats[slot] = Some(Source::Bot(slot, self.skill.unwrap_or(Skill::Medium)));
                // To say right away how well it plays.
                self.cursors[i].line = Some(0);
            }
            Deed::Skill(skill) => {
                self.skill = Some(next_skill(skill, true));
                input.seats[slot] = self.skill.map(|s| Source::Bot(slot, s));
                self.cursors[i].line = line;
            }
            Deed::Name => self.naming = there.map(|source| Naming::new(source, Some(slot), input, settings, now)),
            Deed::Move => self.cursors[i].carries = Some(slot),
            Deed::ChangePlaces => {
                if let Some(own) = player_of(hand, input).and_then(|s| slot_of(&input.seats, s)) {
                    self.swap(own, slot, input);
                }
            }
            Deed::Stop | Deed::TakeOut => there.into_iter().for_each(|source| stand_up(&mut input.seats, source)),
            Deed::RemoveBot => input.seats[slot] = None,
            Deed::Remove(_) if self.cursors[i].is_sure => {
                self.asks.push(Ask::Remove(slot));
                self.cursors[i].is_sure = false;
            }
            Deed::Remove(_) => (self.cursors[i].is_sure, self.cursors[i].line) = (true, line),
        }
    }

    fn put_down(&mut self, i: usize, to: usize, input: &mut Input) {
        if let Some(from) = self.cursors[i].carries.filter(|from| *from != to) {
            self.swap(from, to, input);
            self.cursors[i].at = Spot::Slot(to);
        }
    }

    fn swap(&mut self, a: usize, b: usize, input: &mut Input) {
        swap_places(&mut input.seats, a, b);
        self.asks.push(Ask::Swap(a, b));
    }

    /// For pictures: a table with everything on it.
    #[cfg(feature = "capture")]
    pub fn pose(&mut self, what: &str, input: &mut Input, party: &mut Party) {
        let name = boomboom_net::PlayerName::new;
        let wasd = Source::Keys(Keys::Wasd);
        (input.keys, input.connected[0], input.connected[1]) = (vec![Keys::Wasd], true, true);
        (input.seats, input.by_slot) = (default(), false);
        (input.seats[0], input.seats[1]) = (Some(wasd), Some(Source::Pad(0)));
        input.set_name(wasd, name("Zoë"));
        input.set_name(Source::Pad(0), name("Breathtaking"));
        for (slot, text) in [(2, "Anna"), (3, "Дмитро")] {
            party.names[slot] = name(text);
        }
        let mut lines = vec![(wasd, Spot::Slot(4), None), (Source::Pad(0), Spot::Slot(1), None), (Source::Pad(1), Spot::Slot(1), None)];
        if party.is_guest {
            (input.seats[0], input.seats[1]) = (Some(wasd), Some(Source::Pad(0)));
            (party.own[0], party.own[1]) = (Some(1), Some(4));
            party.names[0] = name("Host");
            (party.seats[4].owner, party.seats[4].index) = (party.you, 1);
            lines = vec![(wasd, Spot::Slot(1), Some(0)), (Source::Pad(0), Spot::Slot(6), Some(0))];
        } else {
            party.seats[1] = Seat { owner: THE_HOST, ..default() };
            (input.seats[0], input.seats[1], input.seats[5]) = (Some(wasd), Some(Source::Pad(0)), Some(Source::Bot(5, Skill::Hard)));
            party.latencies[1] = Latency::None;
            (party.seats[3].is_lost, party.latencies[3]) = (true, Latency::Lost);
            match what {
                "lists" => lines = vec![(wasd, Spot::Slot(3), Some(1)), (Source::Pad(0), Spot::Slot(5), Some(0)), (Source::Pad(1), Spot::Slot(6), Some(0))],
                _ => {}
            }
        }
        self.cursors = lines.into_iter().map(|(source, at, line)| Cursor { hand: Hand::Source(source), at, line, carries: None, used: Some(0.0), is_sure: false }).collect();
        if what == "move" {
            (self.cursors[0].carries, self.cursors[0].at) = (Some(2), Spot::Slot(6));
        }
        if what == "name" {
            self.naming = Some(Naming::new(wasd, Some(0), input, &Settings::default(), 0.0));
        }
    }

    // --- How it looks ----------------------------------------------------------------------------------

    #[allow(clippy::too_many_arguments)]
    pub fn draw(&self, canvas: &mut Canvas, atlas: &Atlas, fonts: &Fonts, input: &Input, settings: &Settings, party: &Party, now: f32) {
        let corner = canvas.corner();
        let font = &fonts.plain;
        let title = "Players";
        let scale = 0.92;
        fonts.fancy.draw_scaled(canvas, title, corner.x + 960.0 - fonts.fancy.width(title) * scale / 2.0, corner.y + 1050.0, scale, WHITE);

        let colour = |hand: Hand| match hand {
            Hand::Source(source) => slot_for(source, input, party).map_or(PALE, |slot| COLOURS[slot]),
            Hand::Desk => PALE,
        };
        // Who is idle is still to be seen, but does not get in the way.
        let is_shown = |c: &&Cursor| !c.is_idle(now) || matches!(c.at, Spot::Slot(_)) && c.hand != Hand::Desk;
        let shown: Vec<&Cursor> = self.cursors.iter().filter(is_shown).collect();
        let rings = |canvas: &mut Canvas, spot: Spot, area: Rect, radius: f32| {
            let on: Vec<&&Cursor> = shown.iter().filter(|c| c.at == spot && !c.is_idle(now)).collect();
            // One around the other, if there are several.
            for (i, c) in on.iter().enumerate().rev() {
                let wide = 5.0 + 6.0 * i as f32;
                canvas.fill_round(area.inflate(wide), radius + wide, colour(c.hand));
            }
        };

        for slot in 0..MAX_PLAYERS {
            let area = shifted(card(slot), corner);
            rings(canvas, Spot::Slot(slot), area, 18.0);
            let is_carried = self.cursors.iter().any(|c| c.carries == Some(slot));
            let is_on = shown.iter().any(|c| c.at == Spot::Slot(slot) && !c.is_idle(now));
            self.draw_card(canvas, atlas, font, input, settings, party, slot, area, is_carried, is_on, now);
            let open = self.cursors.iter().find(|c| c.at == Spot::Slot(slot) && c.line.is_some());
            if let Some(c) = open {
                self.draw_list(canvas, font, input, party, slot, c, corner, colour(c.hand), now);
            }
        }
        for w in self.widgets(input, party).iter().skip(MAX_PLAYERS) {
            if !w.is_off {
                rings(canvas, w.id, shifted(w.area, corner), 14.0);
            }
            ui::draw(canvas, font, w, corner, State { is_hot: self.mouse.is_some_and(|at| w.area.contains(at)), ring: None });
        }

        // --- What else there is to know ---
        let say = |canvas: &mut Canvas, text: &str, y: f32, colour| write(canvas, font, text, corner.x + 60.0, 1800.0, corner.y + y, 0.5, SMALL, colour);
        let rest: Vec<String> = input.known().filter(|s| slot_of(&input.seats, *s).is_none()).map(Source::name).collect();
        if !rest.is_empty() {
            say(canvas, &format!("Not playing:  {}", rest.join(",  ")), 122.0, PALE);
        }
        let carried = self.cursors.iter().find_map(|c| c.carries);
        let (text, ink) = match (&self.note, carried) {
            (Some((note, _)), _) => (note.as_str(), WARN),
            (_, Some(_)) => ("Choose where to.  Whoever is there comes here instead.", WHITE),
            _ if input.known().next().is_none() => ("Press any button of a controller, or a key such as W, A, S or D, to join.", WHITE),
            _ if party.is_guest => ("Choose a free place, or your own to change your name.", DIM),
            _ => ("Everybody can choose at the same time.  The bomb button opens a card, and the item button closes it again.", DIM),
        };
        say(canvas, text, 78.0, ink);

        if let Some(naming) = &self.naming {
            return naming.draw(canvas, fonts, input, settings, COLOURS);
        }
        self.draw_tags(canvas, font, input, party, &shown, corner, &colour, now);
        if let (true, Some(at), Some(slot)) = (self.is_dragging, self.mouse, carried) {
            draw_person(canvas, atlas, Person::posing(slot), corner + at - 80.0, Vec2::splat(160.0));
        }
    }

    /// Who is where, on the upper edge of the cards.
    #[allow(clippy::too_many_arguments)]
    fn draw_tags(&self, canvas: &mut Canvas, font: &Font, input: &Input, party: &Party, shown: &[&Cursor], corner: Vec2, colour: &impl Fn(Hand) -> Rgba, now: f32) {
        let spots = self.widgets(input, party);
        for w in &spots {
            let mut right = w.area.max.x - 14.0;
            for c in shown.iter().filter(|c| c.at == w.id) {
                let text = match c.carries.map(|slot| self.name(slot, input, party)) {
                    Some(name) => format!("Moving {name}"),
                    None => c.hand.name(),
                };
                let wide = font.width(&text) * TINY + 24.0;
                let area = shifted(Rect::new(right - wide, w.area.max.y - 14.0, right, w.area.max.y + 18.0), corner);
                let [r, g, b, _] = colour(c.hand);
                let part = if c.is_idle(now) { 0.45 } else { 1.0 };
                canvas.fill_round(area.inflate(2.0), 10.0, [0.0, 0.0, 0.0, 1.0]);
                canvas.fill_round(area, 8.0, [r * part, g * part, b * part, 1.0]);
                write(canvas, font, &text, area.min.x + 12.0, wide - 24.0, area.center().y, 0.5, TINY, [0.0, 0.0, 0.0, 1.0]);
                right -= wide + 8.0;
            }
        }
    }

    fn name(&self, slot: usize, input: &Input, party: &Party) -> String {
        let name = match who(slot, input, party) {
            Who::Here(source) => input.name(source),
            Who::Bot(skill) => return skill.name().into(),
            Who::Away(_) => party.names[slot],
            Who::Nobody => default(),
        };
        call(slot, &name)
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_card(&self, canvas: &mut Canvas, atlas: &Atlas, font: &Font, input: &Input, settings: &Settings, party: &Party, slot: usize, area: Rect, is_carried: bool, is_on: bool, now: f32) {
        let who = who(slot, input, party);
        let [r, g, b, _] = COLOURS[slot];
        let centre = area.center();
        if who == Who::Nobody {
            // Only a place where a card could be.
            ui::framed(canvas, area, 18.0, 2.0, if is_on { FAINT } else { [0.15, 0.16, 0.25, 1.0] }, [0.018, 0.02, 0.042, 1.0]);
            let ink = if is_on { PALE } else { FAINT };
            let plus = centre + Vec2::new(0.0, 26.0);
            canvas.fill_round(Rect::from_center_size(plus, Vec2::new(54.0, 8.0)), 4.0, ink);
            canvas.fill_round(Rect::from_center_size(plus, Vec2::new(8.0, 54.0)), 4.0, ink);
            write(canvas, font, "Free", area.min.x, area.width(), centre.y - 44.0, 0.5, TEXT, ink);
            write(canvas, font, &format!("Player {}", slot + 1), area.min.x + 20.0, 200.0, area.max.y - 32.0, 0.0, TINY, FAINT);
            return;
        }
        let shade = |part: f32| [r * part, g * part, b * part, 1.0];
        ui::framed(canvas, area, 18.0, 3.0, shade(1.0), shade(0.16));
        let head = Rect::new(area.min.x + 3.0, area.max.y - HEAD, area.max.x - 3.0, area.max.y - 3.0);
        canvas.fill_round(head, 15.0, shade(0.5));
        canvas.fill(head.min.x, head.min.y, head.width(), 20.0, shade(0.5));
        let middle = head.center().y;
        write(canvas, font, &(slot + 1).to_string(), head.min.x + 14.0, 30.0, middle, 0.5, TEXT, shade(1.0));
        write(canvas, font, &self.name(slot, input, party), head.min.x + 56.0, head.width() - 76.0, middle, 0.0, 0.62, WHITE);

        // --- Who that is ---
        let has_board = !party.is_guest;
        let person = Vec2::new(if has_board { area.min.x + 14.0 } else { centre.x - 90.0 }, area.min.y + 62.0);
        draw_person(canvas, atlas, Person::posing(slot), person, Vec2::splat(180.0));
        if has_board {
            draw_start(canvas, Rect::new(area.min.x + 206.0, area.min.y + 72.0, area.max.x - 20.0, area.max.y - 80.0), input, settings, party, slot);
        }
        let low = area.min.y + 32.0;
        let (left, wide) = (area.min.x + 22.0, area.width() - 44.0);
        let (text, note, colour) = match who {
            Who::Bot(_) => ("Computer".into(), String::new(), DIM),
            Who::Here(source) => (source.name(), if self.is_idle(source, now) { "Idle".into() } else { String::new() }, DIM),
            Who::Away(seat) if seat.device == Device::Bot => ("Computer".into(), String::new(), DIM),
            Who::Away(seat) if seat.is_lost => (Latency::Lost.text() + " ...", String::new(), WARN),
            Who::Away(seat) => (if seat.owner == THE_HOST { "Host" } else { "Other computer" }.into(), String::new(), DIM),
            Who::Nobody => return,
        };
        let is_lost = colour == WARN;
        write(canvas, font, &text, left, wide * 0.7, low, 0.0, SMALL, if is_lost { WARN } else { PALE });
        match (who, party.latencies[slot]) {
            (Who::Away(seat), Latency::Known(ping)) if seat.owner != THE_HOST => ui::latency(canvas, font, Some(ping as f64 / 10_000.0), left + wide, low, SMALL),
            _ => _ = write(canvas, font, &note, left, wide, low, 1.0, SMALL, colour),
        }
        if is_carried {
            canvas.fill_round(area, 18.0, [0.0, 0.0, 0.0, 0.6]);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_list(&self, canvas: &mut Canvas, font: &Font, input: &Input, party: &Party, slot: usize, cursor: &Cursor, corner: Vec2, colour: Rgba, now: f32) {
        let card = shifted(card(slot), corner);
        let below = Rect::new(card.min.x + 3.0, card.min.y + 3.0, card.max.x - 3.0, card.max.y - HEAD);
        canvas.fill_round(below, 15.0, [0.035, 0.038, 0.08, 1.0]);
        for (i, deed) in self.deeds(cursor.hand, slot, input, party, now).into_iter().enumerate() {
            let area = shifted(line(slot, i), corner);
            let is_selected = cursor.line == Some(i);
            let is_danger = matches!(deed, Deed::Remove(_) | Deed::RemoveBot | Deed::TakeOut | Deed::Stop);
            let face = match (is_selected, is_danger) {
                (true, false) => [0.13, 0.36, 0.86, 1.0],
                (true, true) => [0.62, 0.16, 0.18, 1.0],
                _ => [0.10, 0.11, 0.20, 1.0],
            };
            if is_selected {
                canvas.fill_round(area.inflate(3.0), 14.0, colour);
            }
            canvas.fill_round(area, 11.0, face);
            let text = match deed {
                Deed::Play => "Play Here".into(),
                Deed::AddBot => "Add a Bot".into(),
                Deed::Skill(skill) => skill.name().into(),
                Deed::Name if matches!(who(slot, input, party), Who::Here(source) if input.name(source).is_empty()) => "Enter a Name".into(),
                Deed::Name => "Change Name".into(),
                Deed::Move => "Move".into(),
                Deed::ChangePlaces => "Change Places".into(),
                Deed::Stop => "Stop Playing".into(),
                Deed::TakeOut => "Take Out".into(),
                Deed::RemoveBot => "Remove Bot".into(),
                Deed::Remove(_) if cursor.is_sure => "Press Again to Remove".into(),
                Deed::Remove(1) => "Remove from Game".into(),
                Deed::Remove(n) => format!("Remove All {n} at That Computer"),
            };
            let (left, wide, middle) = (area.min.x + 18.0, area.width() - 36.0, area.center().y);
            let ink = if is_selected { WHITE } else { PALE };
            if matches!(deed, Deed::Skill(_)) {
                write(canvas, font, "\u{2039}", left, 24.0, middle, 0.0, 0.62, ink);
                write(canvas, font, "\u{203a}", left + wide - 24.0, 24.0, middle, 1.0, 0.62, ink);
                write(canvas, font, &text, left + 30.0, wide - 60.0, middle, 0.5, TEXT, ink);
            } else {
                write(canvas, font, &text, left, wide, middle, 0.0, TEXT, ink);
            }
        }
    }
}

fn shifted(area: Rect, by: Vec2) -> Rect {
    Rect { min: area.min + by, max: area.max + by }
}

/// A small board that shows where this player starts, if everybody who is there plays.
fn draw_start(canvas: &mut Canvas, area: Rect, input: &Input, settings: &Settings, party: &Party, slot: usize) {
    let slots: Vec<usize> = (0..MAX_PLAYERS).filter(|i| who(*i, input, party) != Who::Nobody).collect();
    // One alone will not play, so there is always somebody else.
    let (width, height) = settings.board(slots.len().max(2));
    let starts = spawns(width, height, slots.len().min(most_players(width, height)));
    let tile = (area.size() / Vec2::new(width as f32, height as f32)).min_element();
    let size = Vec2::new(width as f32, height as f32) * tile;
    let corner = area.center() - size / 2.0;
    canvas.fill(corner.x - 3.0, corner.y - 3.0, size.x + 6.0, size.y + 6.0, [0.30, 0.32, 0.46, 1.0]);
    canvas.fill(corner.x, corner.y, size.x, size.y, [0.05, 0.055, 0.10, 1.0]);
    // On large boards they would only be noise.
    if tile >= 5.0 {
        for (x, y) in (1..width).step_by(2).flat_map(|x| (1..height).step_by(2).map(move |y| (x, y))) {
            canvas.fill(corner.x + x as f32 * tile, corner.y + y as f32 * tile, tile, tile, [0.17, 0.18, 0.28, 1.0]);
        }
    }
    let plain = Region { picture: Picture::Disc, rect: None };
    for (other, start) in slots.iter().zip(starts) {
        let at = corner + (Vec2::new(start.x as f32, start.y as f32) + 0.5) * tile;
        let is_this = *other == slot;
        let side = if is_this { (tile * 1.6).max(22.0) } else { (tile * 0.8).max(8.0) };
        // Not over the edge of the board.
        let low = (at - side / 2.0).clamp(corner - 4.0, corner + size + 4.0 - side);
        let [r, g, b, _] = COLOURS[*other];
        if is_this {
            canvas.draw(plain, low.x - 3.0, low.y - 3.0, side + 6.0, side + 6.0, WHITE);
        }
        canvas.draw(plain, low.x, low.y, side, side, if is_this { COLOURS[slot] } else { [r, g, b, 0.5] });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAD: Source = Source::Pad(0);
    const WASD: Source = Source::Keys(Keys::Wasd);

    struct Table {
        input: Input,
        party: Party,
        roster: Roster,
        settings: Settings,
        now: f32,
    }

    impl Table {
        /// Somebody at the keyboard, and somebody with a controller.
        fn new() -> Self {
            let mut input = Input::default();
            input.keys.push(Keys::Wasd);
            input.connected[0] = true;
            (input.seats[0], input.seats[1]) = (Some(WASD), Some(PAD));
            let mut t = Table { input, party: default(), roster: default(), settings: default(), now: 1.0 };
            t.wait(0.0);
            t
        }
        fn wait(&mut self, seconds: f32) {
            self.now += seconds;
            self.roster.update(&self.input, &self.party, self.now, seconds);
        }
        fn press(&mut self, hand: Hand, press: Press) -> bool {
            let is_done = self.roster.press(&mut self.input, &self.settings, &self.party, hand, press, self.now);
            self.wait(0.0);
            is_done
        }
        fn go(&mut self, hand: Hand, to: Spot) {
            let i = self.roster.cursor(whose(hand, &self.input), &self.input, &self.party);
            self.roster.cursors[i].go(to);
        }
        /// Opens the list of a slot, and chooses this if it is there.
        fn act(&mut self, hand: Hand, slot: usize, deed: Deed) -> bool {
            self.go(hand, Spot::Slot(slot));
            self.press(hand, Press::Bomb);
            let Some(line) = self.deeds(hand, slot).iter().position(|d| *d == deed) else { return false };
            for _ in 0..line {
                self.press(hand, Press::Move(Dir::Down));
            }
            self.press(hand, Press::Bomb);
            true
        }
        fn deeds(&self, hand: Hand, slot: usize) -> Vec<Deed> {
            self.roster.deeds(whose(hand, &self.input), slot, &self.input, &self.party, self.now)
        }
        fn mouse(&mut self, at: Vec2, is_down: bool) {
            self.roster.point(at, is_down, &mut self.input, &self.settings, &self.party, self.now);
        }
        /// Slot 3 belongs to one other computer, and slots 4 and 5 to another.
        fn host(mut self) -> Self {
            self.party.is_host = true;
            for (slot, owner, index) in [(0, THE_HOST, 0), (1, THE_HOST, 1), (3, 5, 0), (4, 6, 0), (5, 6, 1)] {
                self.party.seats[slot] = Seat { owner, index, ..default() };
            }
            self
        }
        /// The same from the second of them, with the keyboard in slot 4.
        fn guest(self) -> Self {
            let mut t = self.host();
            (t.party.is_host, t.party.is_guest, t.party.you) = (false, true, 6);
            t.party.own = std::array::from_fn(|i| (i < 2).then_some(i + 4));
            t
        }
    }

    const PAD_HAND: Hand = Hand::Source(PAD);

    #[test]
    fn nothing_overlaps_or_sticks_out() {
        let all: Vec<Rect> = (0..MAX_PLAYERS).map(card).chain([Spot::AddBot, Spot::BySlot, Spot::Done].map(place)).collect();
        for (i, a) in all.iter().enumerate() {
            assert!(a.min.min_element() >= 60.0 && a.max.x <= 1861.0 && a.max.y <= 1020.0, "{a:?}");
            assert!(all[..i].iter().all(|b| a.intersect(*b).is_empty()), "{i}");
        }
        // The longest list has four lines, and leaves the name to be seen.
        let lines: Vec<Rect> = (0..4).map(|i| line(6, i)).collect();
        assert!(lines.iter().all(|l| card(6).contains(l.min) && card(6).contains(l.max) && l.max.y < card(6).max.y - HEAD));
        assert!(lines.windows(2).all(|w| w[0].intersect(w[1]).is_empty()));
    }

    #[test]
    fn everything_can_be_reached() {
        let t = Table::new();
        let widgets = t.roster.widgets(&t.input, &t.party);
        let mut seen = vec![Spot::Slot(0)];
        for i in 0.. {
            let Some(from) = seen.get(i).copied() else { break };
            for to in Dir::ALL.into_iter().filter_map(|dir| ui::step(&widgets, from, dir)) {
                if !seen.contains(&to) {
                    seen.push(to);
                }
            }
        }
        assert_eq!(seen.len(), MAX_PLAYERS + 3);
    }

    #[test]
    fn two_presses_take_a_free_place() {
        let mut t = Table::new();
        t.press(PAD_HAND, Press::Move(Dir::Right));
        t.press(PAD_HAND, Press::Bomb);
        assert_eq!(t.input.seats[..3], [Some(WASD), Some(PAD), None], "the list is open now");
        t.press(PAD_HAND, Press::Bomb);
        assert_eq!(t.input.seats[..3], [Some(WASD), None, Some(PAD)]);
        // The item button only closes a list, and the menu button leaves once none is open.
        t.press(PAD_HAND, Press::Bomb);
        t.press(PAD_HAND, Press::Item);
        t.press(PAD_HAND, Press::Bomb);
        assert!(!t.press(PAD_HAND, Press::Menu));
        assert_eq!(t.input.seats[2], Some(PAD));
        assert!(t.press(PAD_HAND, Press::Menu));
        // Whoever stops can come back.
        assert!(t.act(PAD_HAND, 2, Deed::Stop));
        assert_eq!(t.input.seats[2], None);
        assert!(t.act(PAD_HAND, 6, Deed::Play));
        assert_eq!(t.input.seats[6], Some(PAD));
    }

    #[test]
    fn everybody_works_at_the_same_time() {
        let mut t = Table::new();
        t.go(PAD_HAND, Spot::Slot(4));
        t.press(PAD_HAND, Press::Bomb);
        // Not on the same card.
        t.go(Hand::Desk, Spot::Slot(4));
        t.press(Hand::Desk, Press::Enter);
        assert!(t.roster.note.take().is_some_and(|n| n.0.starts_with("Controller 1")));
        assert!(t.act(Hand::Desk, 5, Deed::Play));
        assert!(t.press(PAD_HAND, Press::Bomb) || t.input.seats[4] == Some(PAD));
        assert_eq!((t.input.seats[4], t.input.seats[5]), (Some(PAD), Some(WASD)));
    }

    #[test]
    fn only_the_idle_can_be_sent_away() {
        let mut t = Table::new();
        t.press(PAD_HAND, Press::Join);
        t.input.keys.push(Keys::Ijkl);
        let other = Hand::Source(Source::Keys(Keys::Ijkl));
        t.go(other, Spot::Slot(1));
        assert!(t.deeds(other, 1).is_empty());
        t.press(other, Press::Bomb);
        assert!(t.roster.note.take().is_some_and(|n| n.0 == "Controller 1 is in use."));
        // Whoever has a place can always change with somebody.
        assert_eq!(t.deeds(Hand::Source(WASD), 1), [Deed::ChangePlaces]);
        assert!(t.act(Hand::Source(WASD), 1, Deed::ChangePlaces));
        assert_eq!((t.input.seats[0], t.input.seats[1]), (Some(PAD), Some(WASD)));
        t.wait(PATIENCE + 0.1);
        assert!(t.act(other, 0, Deed::TakeOut));
        assert_eq!(t.input.seats[0], None);
    }

    #[test]
    fn bots_come_with_one_press() {
        let mut t = Table::new();
        t.go(PAD_HAND, Spot::AddBot);
        t.press(PAD_HAND, Press::Bomb);
        t.press(PAD_HAND, Press::Bomb);
        assert_eq!(t.input.seats[2..5], [Some(Source::Bot(2, Skill::Medium)), Some(Source::Bot(3, Skill::Medium)), None]);
        // From a card its kind can be chosen right away, and the next one is like that as well.
        assert!(t.act(PAD_HAND, 5, Deed::AddBot));
        t.press(PAD_HAND, Press::Bomb);
        assert_eq!(t.input.seats[5], Some(Source::Bot(5, Skill::Hard)));
        t.press(PAD_HAND, Press::Move(Dir::Left));
        t.press(PAD_HAND, Press::Move(Dir::Left));
        assert_eq!(t.input.seats[5], Some(Source::Bot(5, Skill::Easy)));
        t.press(PAD_HAND, Press::Item);
        t.go(PAD_HAND, Spot::AddBot);
        t.press(PAD_HAND, Press::Bomb);
        assert_eq!(t.input.seats[4], Some(Source::Bot(4, Skill::Easy)));
        assert_eq!(t.input.names()[4].to_string(), "Easy bot");
        // They go for people, or when they are told to.
        assert!(t.act(PAD_HAND, 4, Deed::Play));
        assert_eq!((t.input.seats[4], t.input.seats[1]), (Some(PAD), None));
        assert!(t.act(PAD_HAND, 5, Deed::RemoveBot));
        assert_eq!(t.input.seats[5], None);
    }

    #[test]
    fn names_are_one_line_away() {
        let mut t = Table::new();
        t.press(PAD_HAND, Press::Bomb);
        t.press(PAD_HAND, Press::Bomb);
        assert_eq!(t.roster.naming.take().map(|n| n.source), Some(PAD));
        // The mouse may help others.
        assert!(t.act(Hand::Desk, 1, Deed::Name) || t.deeds(Hand::Desk, 1) == [Deed::ChangePlaces]);
        t.wait(PATIENCE + 0.1);
        assert!(t.act(Hand::Desk, 1, Deed::Name));
        assert_eq!(t.roster.naming.take().map(|n| n.source), Some(PAD));
    }

    #[test]
    fn the_host_moves_and_removes_others() {
        let mut t = Table::new().host();
        assert_eq!((t.deeds(PAD_HAND, 3), t.deeds(PAD_HAND, 4)), (vec![Deed::Move, Deed::Remove(1)], vec![Deed::Move, Deed::Remove(2)]));
        t.act(PAD_HAND, 3, Deed::Move);
        t.press(PAD_HAND, Press::Move(Dir::Left));
        t.press(PAD_HAND, Press::Bomb);
        assert_eq!(std::mem::take(&mut t.roster.asks), [Ask::Swap(3, 2)]);
        // Together with those here, who change their places at once. Bots stay what they are.
        t.input.seats[7] = Some(Source::Bot(7, Skill::Hard));
        t.act(PAD_HAND, 7, Deed::Move);
        t.go(PAD_HAND, Spot::Slot(0));
        t.press(PAD_HAND, Press::Bomb);
        assert_eq!((t.input.seats[0], t.input.seats[7]), (Some(Source::Bot(0, Skill::Hard)), Some(WASD)));
        assert_eq!(std::mem::take(&mut t.roster.asks), [Ask::Swap(7, 0)]);
        t.act(PAD_HAND, 4, Deed::Move);
        t.press(PAD_HAND, Press::Item);
        assert!(t.roster.cursors.iter().all(|c| c.carries.is_none()));
        // Nobody is removed by accident.
        t.act(PAD_HAND, 4, Deed::Remove(2));
        assert_eq!(t.roster.asks, []);
        t.press(PAD_HAND, Press::Move(Dir::Up));
        t.press(PAD_HAND, Press::Move(Dir::Down));
        t.press(PAD_HAND, Press::Bomb);
        assert_eq!(t.roster.asks, []);
        t.press(PAD_HAND, Press::Bomb);
        assert_eq!(t.roster.asks, [Ask::Remove(4)]);
    }

    #[test]
    fn guests_only_choose_for_themselves() {
        let mut t = Table::new().guest();
        let who_is = |t: &Table, slot| who(slot, &t.input, &t.party);
        assert_eq!((who_is(&t, 4), who_is(&t, 5), who_is(&t, 2)), (Who::Here(WASD), Who::Here(PAD), Who::Nobody));
        assert!(matches!((who_is(&t, 0), who_is(&t, 3)), (Who::Away(_), Who::Away(_))));
        for slot in [0, 1, 3] {
            assert!(t.deeds(PAD_HAND, slot).is_empty());
            t.go(PAD_HAND, Spot::Slot(slot));
            t.press(PAD_HAND, Press::Bomb);
            assert!(t.roster.note.take().is_some_and(|n| n.0.starts_with("Only the host")));
        }
        assert!(t.act(PAD_HAND, 7, Deed::Play));
        assert_eq!(t.roster.asks, [Ask::Want { person: 1, slot: 7 }]);
        assert_eq!(t.input.seats[..3], [Some(WASD), Some(PAD), None], "it is up to the host");
        assert_eq!(t.deeds(PAD_HAND, 5), [Deed::Name, Deed::Stop]);
        assert!(!t.roster.widgets(&t.input, &t.party).iter().any(|w| matches!(w.id, Spot::AddBot | Spot::BySlot)));
    }

    #[test]
    fn cards_can_be_dragged() {
        let mut t = Table::new().host();
        t.mouse(card(3).center(), false);
        t.mouse(card(3).center() + 1.0, true);
        t.press(Hand::Desk, Press::Click);
        t.mouse(card(6).center(), true);
        assert!(t.roster.cursors.iter().any(|c| c.carries == Some(3)));
        t.mouse(card(6).center(), false);
        assert_eq!(std::mem::take(&mut t.roster.asks), [Ask::Swap(3, 6)]);
        // Beside the cards nothing happens. A plain click opens the list, and one beside it closes it again.
        t.mouse(card(4).center(), true);
        t.press(Hand::Desk, Press::Click);
        t.mouse(Vec2::new(30.0, 30.0), true);
        t.mouse(Vec2::new(30.0, 30.0), false);
        assert_eq!(t.roster.asks, []);
        t.mouse(card(4).center(), true);
        t.press(Hand::Desk, Press::Click);
        t.mouse(line(4, 1).center(), false);
        assert!(t.roster.cursors.iter().any(|c| c.line == Some(1)));
        t.press(Hand::Desk, Press::Click);
        t.press(Hand::Desk, Press::Click);
        assert_eq!(t.roster.asks, [Ask::Remove(4)]);
        t.mouse(place(Spot::Done).center(), false);
        assert!(t.press(Hand::Desk, Press::Click));
    }

    #[test]
    fn cursors_go_with_their_devices() {
        let mut t = Table::new();
        assert_eq!(t.roster.cursors.len(), 2);
        t.input.connected[0] = false;
        t.wait(0.1);
        assert_eq!(t.roster.cursors.len(), 1);
        // The mouse needs one of its own only if several share the keyboard.
        t.mouse(Vec2::ONE, false);
        t.mouse(card(2).center(), false);
        assert_eq!((t.roster.cursors.len(), t.roster.cursors[0].at), (1, Spot::Slot(2)));
        t.input.keys.push(Keys::Ijkl);
        t.mouse(card(3).center(), false);
        t.wait(0.1);
        assert_eq!(t.roster.cursors.len(), 3);
    }
}
