//! Where somebody says who they are: by typing, with letters to point at for those with a controller,
//! or by picking one of the names that have played here. On top of the players' screen.

use crate::{
    canvas::{Canvas, Font, Fonts, Rgba, WHITE},
    input::{Input, Press},
    players::{Hand, PATIENCE, Source, slot_of},
    pointers::{boxed, colour},
    settings::Settings,
};
use bevy::prelude::*;
use boomboom_net::{LONGEST_NAME, PlayerName, is_allowed};
use boomboom_rules::Dir;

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
            Key::Done => cell(220.0, 284.0, 972.0, 82.0),
            Key::Known(i) => cell(1240.0, 812.0 - 62.0 * i as f32, 460.0, 56.0),
            Key::Nobody => cell(1240.0, 284.0, 460.0, 82.0),
        }
    }
}

impl Naming {
    pub fn new(source: Source, input: &Input, settings: &Settings, now: f32) -> Self {
        let name = input.name(source);
        let mut naming = Naming {
            source,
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
        for name in played.chain(settings.keyboard_names) {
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
        let others = [Key::Shift, Key::Space, Key::Erase, Key::Page, Key::Done, Key::Nobody];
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

    pub fn draw(&self, canvas: &mut Canvas, fonts: &Fonts, input: &Input, settings: &Settings) {
        let corner = canvas.corner();
        let shifted = |r: Rect| Rect::from_corners(r.min + corner, r.max + corner);
        let font = &fonts.plain;
        let own = colour(slot_of(&input.seats, self.source));
        let edge: Rgba = [0.35, 0.36, 0.5, 1.0];
        let (width, height) = (canvas.size.x, canvas.size.y);
        canvas.fill(0.0, 0.0, width, height, [0.0, 0.0, 0.0, 0.7]);
        boxed(canvas, shifted(PANEL), edge, [0.05, 0.05, 0.11, 1.0]);

        let left = |canvas: &mut Canvas, text: &str, x: f32, middle: f32, width: f32, scale: f32, colour: Rgba| {
            let scale = font.fit(text, width, scale);
            font.draw_scaled(canvas, text, corner.x + x, corner.y + middle + font.cap * scale / 2.0, scale, colour);
        };
        let title = format!("Who plays with {}?", self.source.name());
        left(canvas, &title, FIELD.min.x, 914.0, FIELD.width(), 0.6, WHITE);
        let grey = [0.62, 0.62, 0.7, 1.0];
        left(canvas, "Has played here", Key::Known(0).place().min.x, 844.0, 460.0, 0.42, grey);

        let field = shifted(FIELD);
        boxed(canvas, field, own, [0.0, 0.0, 0.0, 1.0]);
        let scale = font.fit(&"W".repeat(LONGEST_NAME), FIELD.width() - 90.0, 0.8);
        let text = if self.is_old { self.text.clone() } else { format!("{}_", self.text) };
        let (text, shade) = if text.is_empty() { ("_".to_string(), WHITE) } else { (text, if self.is_old { grey } else { WHITE }) };
        left(canvas, &text, FIELD.min.x + 30.0, FIELD.center().y, FIELD.width() - 60.0, scale, shade);

        let known = self.known(input, settings);
        for key in self.keys(known.len()) {
            let area = shifted(key.place());
            let is_selected = key == self.selected;
            let face = match key {
                _ if is_selected => [0.24, 0.25, 0.42, 1.0],
                Key::Shift if self.shift => [0.3, 0.3, 0.2, 1.0],
                _ => [0.1, 0.11, 0.2, 1.0],
            };
            if is_selected {
                // White around it, as some players are nearly black.
                boxed(canvas, area.inflate(5.0), WHITE, own);
            }
            boxed(canvas, area, if is_selected { own } else { edge }, face);
            let text = match key {
                Key::Letter(i) => self.letter(i).to_string(),
                Key::Shift => "Shift".into(),
                Key::Space => "Space".into(),
                Key::Erase => "Erase".into(),
                Key::Page => PAGES[(self.page + 1) % PAGES.len()].0.into(),
                Key::Done => "Done".into(),
                Key::Known(i) => known[i].to_string(),
                Key::Nobody => "No Name".into(),
            };
            write_in(canvas, font, &text, area, if matches!(key, Key::Letter(_)) { 0.6 } else { 0.48 });
        }
        let help = self.note.as_deref().unwrap_or(match self.source.is_pad() {
            true => "Bomb button: choose.  Item button: erase.  Menu button: leave it as it was.",
            false => "Type a name and press Enter.  Escape leaves it as it was.",
        });
        left(canvas, help, FIELD.min.x, 155.0, 1480.0, 0.44, if self.note.is_some() { WHITE } else { grey });
    }
}

/// In the middle of an area, and smaller if it does not fit.
fn write_in(canvas: &mut Canvas, font: &Font, text: &str, area: Rect, scale: f32) {
    let scale = font.fit(text, area.width() - 24.0, scale);
    let at = Vec2::new(area.center().x - font.width(text) * scale / 2.0, area.center().y + font.cap * scale / 2.0);
    font.draw_scaled(canvas, text, at.x, at.y, scale, WHITE);
}

/// Gives this name to somebody here. If somebody who does not play has it, they lose it.
pub fn give(input: &mut Input, settings: &mut Settings, source: Source, name: PlayerName) {
    for other in input.known().chain(crate::players::Keys::ALL.map(Source::Keys)).collect::<Vec<_>>() {
        if other != source && input.name(other).is_same(&name) {
            input.set_name(other, PlayerName::default());
        }
    }
    input.set_name(source, name);
    if !name.is_empty() {
        settings.scores.meet(name, true);
    }
    settings.keyboard_names = crate::players::Keys::ALL.map(|k| input.name(Source::Keys(k)));
    settings.save();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::players::Keys;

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
                let mut naming = Naming { page, ..Naming::new(WASD, &input, &settings, 0.0) };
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
        let mut naming = Naming::new(WASD, &input, &settings, 0.0);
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
        let mut naming = Naming::new(PAD, &input, &settings, 0.0);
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
    fn known_names_can_be_picked_but_not_shared() {
        let (mut input, mut settings) = two();
        for name in ["Anna", "Ben", "Bea"] {
            settings.scores.meet(PlayerName::new(name), true);
        }
        settings.scores.meet(PlayerName::new("Elsewhere"), false);
        give(&mut input, &mut settings, WASD, PlayerName::new("ben"));
        let mut naming = Naming::new(PAD, &input, &settings, 0.0);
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
        assert!(input.name(WASD).is_empty() && settings.keyboard_names[0].is_empty());
    }

    #[test]
    fn a_mouse_that_lies_still_is_no_trouble() {
        let (input, settings) = two();
        let mut naming = Naming::new(PAD, &input, &settings, 0.0);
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
