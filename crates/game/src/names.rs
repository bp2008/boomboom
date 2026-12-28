//! Where somebody says who they are: by typing, with letters to point at for those with a controller,
//! or by picking one of the names that have played here. On top of the players' screen.

use crate::{
    canvas::{Canvas, Fonts, Rgba, WHITE},
    input::{Input, Press},
    menu::Menu,
    players::{Hand, Keys, PATIENCE, Source},
    round::Round,
    settings::Settings,
    ui::{self, DIM, FAINT, PALE, SMALL, TEXT, WARN, write},
};
use bevy::prelude::*;
use boomboom_net::{LONGEST_NAME, PlayerName, is_allowed};
use boomboom_rules::{Dir, MAX_PLAYERS};

/// The letters on the screen, with what the button says that leads to them. A keyboard can also type
/// those that are not here.
const PAGES: [(&str, &str); 4] = [
    ("ABC", "ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789-'._"),
    ("ÀÉÖ", "ÀÁÂÃÄÅÆÇÈÉÊËÌÍÎÏÑÒÓÔÕÖØÙÚÛÜÝẞĄĆĘŁŃŚŹŻČŠŽ"),
    ("ΑΒΓ", "ΑΒΓΔΕΖΗΘΙΚΛΜΝΞΟΠΡΣΤΥΦΧΨΩΆΈΉΊΌΎΏ"),
    ("АБВ", "АБВГДЕЁЖЗИЙКЛМНОПРСТУФХЦЧШЩЪЫЬЭЮЯҐЄІЇЎЈ"),
];
const COLUMNS: usize = 10;
/// Names to pick from that fit on the screen.
const KNOWN: usize = 8;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Key {
    Letter(usize),
    Shift,
    Space,
    Erase,
    /// More letters.
    Page,
    Done,
    Cancel,
    /// One of the names that have played here.
    Known(usize),
    Nobody,
}

/// How it ended.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Answer {
    Cancel,
    Name(PlayerName),
}

pub struct Naming {
    /// Whose name it is.
    pub source: Source,
    /// Where they are, as everybody knows it.
    slot: Option<usize>,
    text: String,
    /// The name is the one from before, and typing starts a new one.
    is_old: bool,
    selected: Key,
    page: usize,
    shift: bool,
    /// When anybody last did something here.
    used: f32,
    mouse: Option<Vec2>,
    /// Why a name does not work.
    note: Option<String>,
}

const PANEL: Rect = Rect { min: Vec2::new(180.0, 110.0), max: Vec2::new(1740.0, 970.0) };
const FIELD: Rect = Rect { min: Vec2::new(220.0, 772.0), max: Vec2::new(1192.0, 862.0) };

impl Key {
    /// Within the 1920 x 1080 in the middle.
    fn place(self) -> Rect {
        let cell = |x: f32, top: f32, width: f32, height: f32| Rect::new(x, top - height, x + width, top);
        match self {
            Key::Letter(i) => cell(220.0 + 98.0 * (i % COLUMNS) as f32, 744.0 - 90.0 * (i / COLUMNS) as f32, 90.0, 82.0),
            Key::Shift => cell(220.0, 384.0, 237.0, 82.0),
            Key::Space => cell(465.0, 384.0, 237.0, 82.0),
            Key::Erase => cell(710.0, 384.0, 237.0, 82.0),
            Key::Page => cell(955.0, 384.0, 237.0, 82.0),
            Key::Done => cell(465.0, 284.0, 727.0, 82.0),
            Key::Cancel => cell(220.0, 284.0, 237.0, 82.0),
            Key::Known(i) => cell(1240.0, 812.0 - 62.0 * i as f32, 460.0, 56.0),
            Key::Nobody => cell(1240.0, 284.0, 460.0, 82.0),
        }
    }
}

impl Naming {
    pub fn new(source: Source, slot: Option<usize>, input: &Input, settings: &Settings, now: f32) -> Self {
        let name = input.name(source);
        let mut naming = Naming {
            source,
            slot,
            text: name.to_string(),
            is_old: true,
            selected: Key::Done,
            page: 0,
            shift: false,
            used: now,
            mouse: None,
            note: None,
        };
        if name.is_empty() && source.is_pad() {
            naming.selected = if naming.known(input, settings).is_empty() { Key::Letter(0) } else { Key::Known(0) };
        }
        naming
    }

    /// Names of people who have played here and are not here now, whoever played last first. While
    /// somebody types, those that begin like that.
    fn known(&self, input: &Input, settings: &Settings) -> Vec<PlayerName> {
        let start = if self.is_old { String::new() } else { self.text.to_lowercase() };
        let mut known: Vec<PlayerName> = vec![];
        let played = settings.scores.named.iter().filter(|r| r.is_local).map(|r| r.name);
        for name in played.chain(settings.slot_names) {
            let is_new = !name.is_empty() && !known.iter().any(|k| k.is_same(&name));
            if is_new && name.to_string().to_lowercase().starts_with(&start) && self.other(&name, input).is_none() {
                known.push(name);
            }
        }
        known.truncate(KNOWN);
        known
    }

    /// Somebody else who plays under this name here.
    fn other(&self, name: &PlayerName, input: &Input) -> Option<Source> {
        input.seats.iter().flatten().copied().find(|s| *s != self.source && !name.is_empty() && input.name(*s).is_same(name))
    }

    fn keys(&self, known: usize) -> Vec<Key> {
        let letters = (0..PAGES[self.page].1.chars().count()).map(Key::Letter);
        let others = [Key::Shift, Key::Space, Key::Erase, Key::Page, Key::Cancel, Key::Done, Key::Nobody];
        letters.chain(others).chain((0..known).map(Key::Known)).collect()
    }

    /// The nearest one in this direction, if there is one.
    fn step(&self, dir: Dir, known: usize) -> Key {
        let from = self.selected.place();
        let score = |key: &Key| {
            let to = key.place();
            let by = to.center() - from.center();
            let (along, across, apart) = match dir {
                Dir::Left | Dir::Right => (by.x.abs(), by.y.abs(), (to.min.y - from.max.y).max(from.min.y - to.max.y)),
                Dir::Up | Dir::Down => (by.y.abs(), by.x.abs(), (to.min.x - from.max.x).max(from.min.x - to.max.x)),
            };
            along + 3.0 * apart.max(0.0) + 0.1 * across
        };
        let is_there = |key: &Key| {
            let to = key.place();
            match dir {
                Dir::Left => to.max.x <= from.min.x,
                Dir::Right => to.min.x >= from.max.x,
                Dir::Up => to.min.y >= from.max.y,
                Dir::Down => to.max.y <= from.min.y,
            }
        };
        let keys = self.keys(known);
        keys.into_iter().filter(is_there).min_by(|a, b| score(a).total_cmp(&score(b))).unwrap_or(self.selected)
    }

    /// Names begin with a capital letter, unless somebody wants it otherwise.
    fn is_capital(&self) -> bool {
        (self.is_old || self.text.is_empty() || self.text.ends_with([' ', '-'])) != self.shift
    }
    fn letter(&self, i: usize) -> char {
        let c = PAGES[self.page].1.chars().nth(i).unwrap_or(' ');
        if self.is_capital() { c } else { c.to_lowercase().next().unwrap_or(c) }
    }

    fn add(&mut self, c: char) {
        if std::mem::take(&mut self.is_old) {
            self.text.clear();
        }
        let is_seen = c != ' ' || !(self.text.is_empty() || self.text.ends_with(' '));
        if is_allowed(c) && is_seen && self.text.chars().count() < LONGEST_NAME {
            self.text.push(c);
        }
        self.shift = false;
    }
    fn erase(&mut self) {
        self.is_old = false;
        self.text.pop();
    }

    /// `at` counts from the corner of the 1920 x 1080 in the middle. A mouse that lies still does not
    /// get in the way of others.
    pub fn point(&mut self, at: Vec2, known: usize) {
        if self.mouse.replace(at).is_none_or(|before| before == at) {
            return;
        }
        if let Some(key) = self.under(at, known) {
            self.selected = key;
        }
    }
    fn under(&self, at: Vec2, known: usize) -> Option<Key> {
        self.keys(known).into_iter().find(|k| k.place().contains(at))
    }
    pub fn count_known(&self, input: &Input, settings: &Settings) -> usize {
        self.known(input, settings).len()
    }

    pub fn press(&mut self, input: &Input, settings: &Settings, hand: Hand, press: Press, now: f32) -> Option<Answer> {
        // Anybody may help out, or get rid of it once whoever it is about has gone away.
        if hand != Hand::Desk && hand != Hand::Source(self.source) && now - self.used < PATIENCE {
            return None;
        }
        self.used = now;
        self.note = None;
        let known = self.known(input, settings);
        match press {
            Press::Move(dir) => self.selected = self.step(dir, known.len()),
            Press::Text(c) => {
                self.add(c);
                // So that Enter is all that is left to press.
                self.selected = Key::Done;
            }
            Press::Erase => {
                self.erase();
                self.selected = Key::Done;
            }
            Press::Item => self.erase(),
            // The button that starts games also ends typing, as it does everywhere else.
            Press::Menu if hand == Hand::Source(self.source) && self.source.is_pad() => {
                self.selected = Key::Done;
                return self.choose(&known, input);
            }
            Press::Menu => return Some(Answer::Cancel),
            Press::Click => {
                self.selected = self.mouse.and_then(|at| self.under(at, known.len()))?;
                return self.choose(&known, input);
            }
            Press::Bomb | Press::Enter => return self.choose(&known, input),
            _ => {}
        }
        None
    }

    fn choose(&mut self, known: &[PlayerName], input: &Input) -> Option<Answer> {
        match self.selected {
            Key::Letter(i) => self.add(self.letter(i)),
            Key::Shift => self.shift = !self.shift,
            Key::Space => self.add(' '),
            Key::Erase => self.erase(),
            Key::Page => self.page = (self.page + 1) % PAGES.len(),
            Key::Known(i) => return known.get(i).map(|name| Answer::Name(*name)),
            Key::Nobody => return Some(Answer::Name(PlayerName::default())),
            Key::Cancel => return Some(Answer::Cancel),
            Key::Done => {
                let name = PlayerName::new(&self.text);
                match self.other(&name, input) {
                    Some(other) => self.note = Some(format!("{} plays as {name} already.", other.name())),
                    None => return Some(Answer::Name(name)),
                }
            }
        }
        None
    }

    /// `colours` are those of the slots.
    pub fn draw(&self, canvas: &mut Canvas, fonts: &Fonts, input: &Input, settings: &Settings, colours: [Rgba; MAX_PLAYERS]) {
        let corner = canvas.corner();
        let shifted = |r: Rect| Rect::from_corners(r.min + corner, r.max + corner);
        let font = &fonts.plain;
        let own = self.slot.map_or(PALE, |slot| colours[slot]);
        let (width, height) = (canvas.size.x, canvas.size.y);
        canvas.fill(0.0, 0.0, width, height, [0.0, 0.0, 0.0, 0.7]);
        ui::panel(canvas, shifted(PANEL));
        let left = |canvas: &mut Canvas, text: &str, x: f32, middle: f32, width: f32, scale: f32, colour: Rgba| write(canvas, font, text, corner.x + x, width, corner.y + middle, 0.0, scale, colour);
        let title = match self.slot {
            Some(slot) => format!("Who is Player {}?", slot + 1),
            None => format!("Who plays with {}?", self.source.name()),
        };
        left(canvas, &title, FIELD.min.x, 914.0, FIELD.width(), 0.62, WHITE);
        left(canvas, "Has played here", Key::Known(0).place().min.x, 844.0, 460.0, SMALL, DIM);

        ui::framed(canvas, shifted(FIELD), 14.0, 3.0, own, [0.015, 0.018, 0.045, 1.0]);
        let scale = font.fit(&"W".repeat(LONGEST_NAME), FIELD.width() - 90.0, 0.8);
        let text = if self.is_old { self.text.clone() } else { format!("{}_", self.text) };
        let (text, shade) = if text.is_empty() { ("_".to_string(), WHITE) } else { (text, if self.is_old { DIM } else { WHITE }) };
        left(canvas, &text, FIELD.min.x + 30.0, FIELD.center().y, FIELD.width() - 60.0, scale, shade);

        let known = self.known(input, settings);
        if known.is_empty() {
            left(canvas, "Nobody else yet", Key::Known(0).place().min.x, 784.0, 460.0, SMALL, FAINT);
        }
        for key in self.keys(known.len()) {
            let area = shifted(key.place());
            let is_selected = key == self.selected;
            let (edge, face) = match key {
                Key::Done => ([0.24, 0.48, 0.98, 1.0], [0.13, 0.36, 0.86, 1.0]),
                Key::Shift if self.shift => ([0.98, 0.76, 0.26, 1.0], [0.3, 0.26, 0.12, 1.0]),
                _ => ([0.27, 0.29, 0.46, 1.0], if is_selected { [0.2, 0.22, 0.4, 1.0] } else { [0.115, 0.125, 0.225, 1.0] }),
            };
            if is_selected {
                canvas.fill_round(area.inflate(5.0), 17.0, own);
            }
            ui::framed(canvas, area, 12.0, 2.0, edge, face);
            let text = match key {
                Key::Letter(i) => self.letter(i).to_string(),
                Key::Shift => "Shift".into(),
                Key::Space => "Space".into(),
                Key::Erase => "Backspace".into(),
                Key::Page => PAGES[(self.page + 1) % PAGES.len()].0.into(),
                Key::Done => "Done".into(),
                Key::Cancel => "Cancel".into(),
                Key::Known(i) => known[i].to_string(),
                Key::Nobody => "No Name".into(),
            };
            write(canvas, font, &text, area.min.x + 12.0, area.width() - 24.0, area.center().y, 0.5, if matches!(key, Key::Letter(_)) { 0.6 } else { TEXT }, WHITE);
        }
        let help = self.note.as_deref().unwrap_or(match self.source.is_pad() {
            true => "Bomb button: choose.  Item button: erase.  Menu button: done.",
            false => "Type a name and press Enter.  Escape leaves it as it was.",
        });
        left(canvas, help, FIELD.min.x, 155.0, 1480.0, SMALL, if self.note.is_some() { WARN } else { DIM });
    }
}

/// Gives this name to somebody here. If somebody who does not play has it, they lose it.
pub fn give(input: &mut Input, settings: &mut Settings, source: Source, name: PlayerName) {
    assign(input, source, name);
    if !name.is_empty() {
        settings.scores.meet(name, true);
    }
    remember(input, settings);
}

fn assign(input: &mut Input, source: Source, name: PlayerName) {
    if input.by_slot {
        input.slot_names.iter_mut().filter(|n| n.is_same(&name)).for_each(|n| *n = PlayerName::default());
    } else {
        for other in input.known().chain(Keys::ALL.map(Source::Keys)).collect::<Vec<_>>() {
            if other != source && input.name(other).is_same(&name) {
                input.forget_name(other);
            }
        }
    }
    input.set_name(source, name);
}

fn remember(input: &Input, settings: &mut Settings) {
    (settings.names_by_slot, settings.slot_names) = (input.by_slot, input.slot_names);
    settings.save();
}

/// Keeps the names of the slots until the next time the game is started. A name that was there from last time
/// stays with its slot at first, as controllers are not always switched on in the same order, and people
/// may have to change places. Once they have played a round with it, it is theirs and goes along with them.
pub fn keep(mut input: ResMut<Input>, mut settings: ResMut<Settings>, menu: Res<Menu>, round: Res<Round>) {
    if menu.is_playing() && round.rules.is_some() && !input.by_slot {
        for source in input.sources.into_iter().flatten() {
            let name = input.name(source);
            if !name.is_empty() && !input.has_own_name(source) {
                assign(&mut input, source, name);
            }
        }
    }
    input.name_slots();
    if settings.slot_names != input.slot_names {
        remember(&input, &mut settings);
    }
}

/// Lets names belong to the slots, or again to what somebody plays with. Those who are there and have a
/// name keep it.
pub fn swap_owner(input: &mut Input, settings: &mut Settings) {
    let here: Vec<(Source, PlayerName)> = input.seats.iter().flatten().map(|s| (*s, input.name(*s))).filter(|n| !n.1.is_empty()).collect();
    input.by_slot = !input.by_slot;
    for (source, name) in here {
        assign(input, source, name);
    }
    remember(input, settings);
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAD: Source = Source::Pad(0);
    const WASD: Source = Source::Keys(Keys::Wasd);

    fn two() -> (Input, Settings) {
        let mut input = Input::default();
        (input.seats[0], input.seats[1]) = (Some(WASD), Some(PAD));
        (input.keys, input.connected[0]) = (vec![Keys::Wasd], true);
        (input, Settings::default())
    }
    fn type_text(naming: &mut Naming, input: &Input, settings: &Settings, text: &str) {
        for c in text.chars() {
            assert_eq!(naming.press(input, settings, Hand::Desk, Press::Text(c), 0.0), None);
        }
    }

    #[test]
    fn everything_fits_and_can_be_reached() {
        let (input, settings) = two();
        for page in 0..PAGES.len() {
            for known in [0, 3, KNOWN] {
                let mut naming = Naming { page, ..Naming::new(WASD, None, &input, &settings, 0.0) };
                let keys = naming.keys(known);
                for (i, key) in keys.iter().enumerate() {
                    let area = key.place();
                    assert!(PANEL.contains(area.min) && PANEL.contains(area.max), "{key:?}");
                    assert!(keys[..i].iter().chain([]).all(|k| k.place().intersect(area).is_empty()), "{key:?}");
                    assert!(FIELD.intersect(area).is_empty(), "{key:?}");
                }
                let mut seen = vec![Key::Done];
                for i in 0.. {
                    let Some(from) = seen.get(i) else { break };
                    naming.selected = *from;
                    for dir in Dir::ALL {
                        let to = naming.step(dir, known);
                        if !seen.contains(&to) {
                            seen.push(to);
                        }
                    }
                }
                assert_eq!(seen.len(), keys.len(), "page {page}, {known} names");
            }
        }
    }

    #[test]
    fn all_letters_are_allowed_and_can_be_drawn() {
        let font = &Fonts::new().plain;
        for (label, page) in PAGES {
            assert!(page.chars().count() <= 4 * COLUMNS);
            for c in label.chars().chain(page.chars()).flat_map(|c| [c, c.to_lowercase().next().unwrap()]) {
                assert_eq!(PlayerName::new(&c.to_string()).to_string(), c.to_string());
            }
        }
        let missing: String = (0..0x3000).filter_map(char::from_u32).filter(|c| is_allowed(*c) && !font.has(*c)).collect();
        assert_eq!(missing, "");
    }

    #[test]
    fn names_are_typed() {
        let (input, settings) = two();
        let mut naming = Naming::new(WASD, None, &input, &settings, 0.0);
        type_text(&mut naming, &input, &settings, "  zoë\u{202e}  Müller-Lüdenscheidt");
        assert_eq!(naming.text, "zoë Müller-L");
        naming.press(&input, &settings, Hand::Desk, Press::Erase, 0.0);
        naming.press(&input, &settings, Hand::Desk, Press::Erase, 0.0);
        let answer = naming.press(&input, &settings, Hand::Desk, Press::Enter, 0.0);
        assert_eq!(answer, Some(Answer::Name(PlayerName::new("zoë Müller"))));
        assert_eq!(naming.press(&input, &settings, Hand::Desk, Press::Menu, 0.0), Some(Answer::Cancel));
    }

    #[test]
    fn a_controller_can_spell() {
        let (input, settings) = two();
        let mut naming = Naming::new(PAD, None, &input, &settings, 0.0);
        let press = |naming: &mut Naming, press| naming.press(&input, &settings, Hand::Source(PAD), press, 0.0);
        // A, then b, as only the first one is a capital letter.
        press(&mut naming, Press::Bomb);
        press(&mut naming, Press::Move(Dir::Right));
        press(&mut naming, Press::Bomb);
        press(&mut naming, Press::Bomb);
        press(&mut naming, Press::Item);
        assert_eq!(naming.text, "Ab");
        naming.selected = Key::Shift;
        press(&mut naming, Press::Bomb);
        naming.selected = Key::Letter(2);
        press(&mut naming, Press::Bomb);
        press(&mut naming, Press::Bomb);
        assert_eq!(naming.text, "AbCc");
        // Others have to wait.
        assert_eq!(naming.press(&input, &settings, Hand::Source(Source::Pad(1)), Press::Menu, 1.0), None);
        assert_eq!(naming.press(&input, &settings, Hand::Source(Source::Pad(1)), Press::Menu, 1.0 + PATIENCE), Some(Answer::Cancel));
    }

    #[test]
    fn a_controller_is_done_with_one_button() {
        let (input, settings) = two();
        let press = |naming: &mut Naming, hand, press| naming.press(&input, &settings, hand, press, 0.0);
        let mut naming = Naming::new(PAD, Some(1), &input, &settings, 0.0);
        type_text(&mut naming, &input, &settings, "Bo");
        assert_eq!(press(&mut naming, Hand::Source(PAD), Press::Menu), Some(Answer::Name(PlayerName::new("Bo"))));
        // Escape leaves everything as it was.
        assert_eq!(press(&mut naming, Hand::Desk, Press::Menu), Some(Answer::Cancel));
        naming.selected = Key::Cancel;
        assert_eq!(press(&mut naming, Hand::Source(PAD), Press::Bomb), Some(Answer::Cancel));
    }

    #[test]
    fn known_names_can_be_picked_but_not_shared() {
        let (mut input, mut settings) = two();
        for name in ["Anna", "Ben", "Bea"] {
            settings.scores.meet(PlayerName::new(name), true);
        }
        settings.scores.meet(PlayerName::new("Elsewhere"), false);
        give(&mut input, &mut settings, WASD, PlayerName::new("ben"));
        let mut naming = Naming::new(PAD, None, &input, &settings, 0.0);
        let show = |n: &Naming, i: &Input, s: &Settings| n.known(i, s).iter().map(|n| n.to_string()).collect::<Vec<_>>();
        assert_eq!(show(&naming, &input, &settings), ["Bea", "Anna"]);
        assert_eq!(naming.selected, Key::Known(0));
        type_text(&mut naming, &input, &settings, "BE");
        assert_eq!(show(&naming, &input, &settings), ["Bea"]);
        type_text(&mut naming, &input, &settings, "N");
        assert_eq!(naming.press(&input, &settings, Hand::Desk, Press::Enter, 0.0), None);
        assert_eq!(naming.note.as_deref(), Some("Keyboard WASD plays as BEN already."));
        // Unless that one only remembers it from last time.
        input.seats[0] = None;
        assert_eq!(naming.press(&input, &settings, Hand::Desk, Press::Enter, 0.0), Some(Answer::Name(PlayerName::new("BEN"))));
        give(&mut input, &mut settings, PAD, PlayerName::new("BEN"));
        assert!(input.name(WASD).is_empty() && settings.slot_names[0].is_empty());
    }

    #[test]
    fn names_can_belong_to_the_slots() {
        let (mut input, mut settings) = two();
        let show = |input: &Input| input.names()[..3].iter().map(|n| n.to_string()).collect::<Vec<_>>().join(",");
        give(&mut input, &mut settings, PAD, PlayerName::new("Anna"));
        // They go along with the controller.
        input.seats.swap(1, 2);
        assert_eq!(show(&input), ",,Anna");
        // Nobody loses theirs by the change, but from now on it stays where it is.
        swap_owner(&mut input, &mut settings);
        assert_eq!((show(&input).as_str(), settings.names_by_slot), (",,Anna", true));
        input.seats.swap(1, 2);
        assert_eq!(show(&input), ",,");
        assert_eq!(input.slot_names[2], PlayerName::new("Anna"));
        // A name is only there once, also if nobody has that slot now.
        give(&mut input, &mut settings, PAD, PlayerName::new("ANNA"));
        assert_eq!((show(&input).as_str(), input.slot_names[2].is_empty()), (",ANNA,", true));
        input.seats[2] = Some(Source::Pad(1));
        give(&mut input, &mut settings, Source::Pad(1), PlayerName::new("Ben"));
        // Both are there the next time, whatever they play with then.
        let mut later = Input::with_names(&Settings { ..settings.clone() });
        (later.seats[1], later.seats[2]) = (Some(Source::Pad(4)), Some(WASD));
        assert_eq!(show(&later), ",ANNA,Ben");
        // And back again.
        swap_owner(&mut input, &mut settings);
        input.seats.swap(0, 2);
        input.name_slots();
        assert_eq!((show(&input).as_str(), settings.names_by_slot), ("Ben,ANNA,", false));
    }

    #[test]
    fn slots_are_called_like_last_time() {
        let show = |input: &Input| input.names()[..4].iter().map(|n| n.to_string()).collect::<Vec<_>>().join(",");
        let (mut input, mut settings) = two();
        give(&mut input, &mut settings, WASD, PlayerName::new("Anna"));
        give(&mut input, &mut settings, PAD, PlayerName::new("Ben"));
        // Whoever goes is still remembered, but nobody is in two places.
        input.seats[0] = None;
        input.seats.swap(1, 2);
        input.name_slots();
        assert_eq!(input.slot_names[..3], ["Anna", "", "Ben"].map(PlayerName::new));
        remember(&input, &mut settings);

        // The next time it does not matter what anybody plays with.
        let mut later = Input::with_names(&settings);
        let pads = [0, 1, 2].map(Source::Pad);
        (later.seats[0], later.seats[2]) = (Some(pads[0]), Some(WASD));
        assert_eq!(show(&later), "Anna,,Ben,");
        // They were in the wrong places. One steps aside so that they can change.
        later.seats = default();
        later.seats[3] = Some(pads[0]);
        later.name_slots();
        assert_eq!(show(&later), ",,,");
        (later.seats[0], later.seats[2], later.seats[3]) = (Some(WASD), Some(pads[0]), None);
        later.name_slots();
        assert_eq!(show(&later), "Anna,,Ben,");
        // Who wants no name has none, and that is remembered as well.
        give(&mut later, &mut settings, WASD, PlayerName::default());
        assert_eq!((show(&later).as_str(), settings.slot_names[0].is_empty()), (",,Ben,", true));
    }

    #[test]
    fn a_mouse_that_lies_still_is_no_trouble() {
        let (input, settings) = two();
        let mut naming = Naming::new(PAD, None, &input, &settings, 0.0);
        let at = Key::Page.place().center();
        naming.point(at, 0);
        naming.point(at, 0);
        assert_eq!(naming.selected, Key::Letter(0));
        naming.point(at + 1.0, 0);
        assert_eq!(naming.selected, Key::Page);
        naming.press(&input, &settings, Hand::Desk, Press::Click, 0.0);
        assert_eq!(naming.page, 1);
    }
}
