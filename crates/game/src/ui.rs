//! What the screens for playing with others are made of: buttons, switches, text fields and lists that look and
//! work the way everybody knows them, with the mouse, the keyboard and gamepads.

use crate::{
    canvas::{Canvas, Font, Picture, Region, Rgba, WHITE},
    field::TextField,
};
use bevy::prelude::*;
use boomboom_rules::Dir;

pub const TEXT: f32 = 0.5;
pub const SMALL: f32 = 0.42;
pub const TINY: f32 = 0.36;

pub const PALE: Rgba = [0.80, 0.82, 0.90, 1.0];
pub const DIM: Rgba = [0.56, 0.58, 0.72, 1.0];
pub const FAINT: Rgba = [0.40, 0.42, 0.55, 1.0];
pub const GOOD: Rgba = [0.36, 0.86, 0.48, 1.0];
pub const FAIR: Rgba = [0.98, 0.76, 0.26, 1.0];
pub const BAD: Rgba = [0.98, 0.40, 0.34, 1.0];
/// Something to note.
pub const WARN: Rgba = [1.0, 0.78, 0.42, 1.0];

const PANEL: Rgba = [0.045, 0.05, 0.105, 1.0];
const EDGE: Rgba = [0.20, 0.22, 0.36, 1.0];
const WELL: Rgba = [0.015, 0.018, 0.045, 1.0];
const MAIN: Rgba = [0.13, 0.36, 0.86, 1.0];
const MAIN_HOT: Rgba = [0.19, 0.44, 0.98, 1.0];

/// How much a button wants to be chosen.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tone {
    /// What most people came for. Only one of them on a screen.
    Main,
    Plain,
    /// Ends something.
    Danger,
}

/// One of the games in the list.
#[derive(Clone, PartialEq, Debug)]
pub struct Entry {
    pub name: String,
    pub is_locked: bool,
    /// Only of those on this network.
    pub address: Option<String>,
    pub players: String,
    pub state: &'static str,
    /// Whether one can join.
    pub is_open: bool,
    pub ping: Option<f64>,
}

#[derive(Clone, PartialEq, Debug)]
pub enum Look {
    Button { text: String, tone: Tone },
    Tab { text: &'static str, is_on: bool },
    /// The text is somewhere else.
    Field { hint: &'static str, is_search: bool },
    /// With something about it on the right.
    Switch { text: String, note: &'static str, is_on: bool },
    /// One of several.
    Choice { text: String, note: String, is_on: bool, ping: Option<f64>, trouble: Option<&'static str> },
    /// Can be copied. What it says on the right once that has happened.
    Copy { text: String, is_copied: bool },
    Entry(Entry),
    /// Beside a list that has more than fits: how much there is, from where, and how much of it is seen.
    Bar { all: usize, first: usize, seen: usize },
}

#[derive(Clone, PartialEq, Debug)]
pub struct Widget<I> {
    pub id: I,
    /// Within the 1920 x 1080 in the middle, like everything on these screens.
    pub area: Rect,
    pub look: Look,
    /// Cannot be used now.
    pub is_off: bool,
}

pub fn widget<I>(id: I, area: Rect, look: Look) -> Widget<I> {
    Widget { id, area, look, is_off: false }
}
pub fn button<I>(id: I, area: Rect, text: &str, tone: Tone) -> Widget<I> {
    widget(id, area, Look::Button { text: text.into(), tone })
}

impl<I> Widget<I> {
    pub fn off(self, is_off: bool) -> Self {
        Widget { is_off, ..self }
    }
    pub fn is_field(&self) -> bool {
        matches!(self.look, Look::Field { .. })
    }
    /// The bar is only for the mouse.
    pub fn has_focus(&self) -> bool {
        !self.is_off && !matches!(self.look, Look::Bar { .. })
    }
}

/// The nearest one in this direction, if there is one.
pub fn step<I: Copy + PartialEq>(widgets: &[Widget<I>], from: I, dir: Dir) -> Option<I> {
    let from = widgets.iter().find(|w| w.id == from)?.area;
    let score = |to: Rect| {
        let by = to.center() - from.center();
        let (along, across, apart) = match dir {
            Dir::Left => (from.min.x - to.max.x, by.y.abs(), (to.min.y - from.max.y).max(from.min.y - to.max.y)),
            Dir::Right => (to.min.x - from.max.x, by.y.abs(), (to.min.y - from.max.y).max(from.min.y - to.max.y)),
            Dir::Up => (to.min.y - from.max.y, by.x.abs(), (to.min.x - from.max.x).max(from.min.x - to.max.x)),
            Dir::Down => (from.min.y - to.max.y, by.x.abs(), (to.min.x - from.max.x).max(from.min.x - to.max.x)),
        };
        // Sideways only to what is beside it. Up and down leads somewhere from everywhere.
        let is_there = along >= -1.0 && (matches!(dir, Dir::Up | Dir::Down) || apart < 0.0);
        is_there.then_some(along + 2.0 * apart.max(0.0) + 0.1 * across)
    };
    let all = widgets.iter().filter(|w| w.has_focus()).filter_map(|w| Some((w.id, score(w.area)?)));
    all.min_by(|a, b| a.1.total_cmp(&b.1)).map(|w| w.0)
}

/// Whether every part of what was typed begins a word of the name, each another one.
pub fn matches(filter: &str, name: &str) -> bool {
    fn fits(parts: &[&str], words: &mut Vec<&str>) -> bool {
        let Some((part, rest)) = parts.split_first() else { return true };
        for i in 0..words.len() {
            if words[i].starts_with(part) {
                let word = words.remove(i);
                if fits(rest, words) {
                    return true;
                }
                words.insert(i, word);
            }
        }
        false
    }
    let (filter, name) = (filter.to_lowercase(), name.to_lowercase());
    fits(&filter.split_whitespace().collect::<Vec<_>>(), &mut name.split_whitespace().collect())
}

/// How good a connection is, for the colour.
pub fn quality(ping: f64) -> Rgba {
    match ping * 1000.0 {
        ms if ms < 60.0 => GOOD,
        ms if ms < 130.0 => FAIR,
        _ => BAD,
    }
}

fn fade([r, g, b, a]: Rgba, part: f32) -> Rgba {
    [r, g, b, a * part]
}
fn whole(area: Rect) -> Rect {
    Rect { min: area.min.round(), max: area.max.round() }
}

/// With a line around it. Both have to be opaque.
pub fn framed(canvas: &mut Canvas, area: Rect, radius: f32, line: f32, edge: Rgba, face: Rgba) {
    let area = whole(area);
    canvas.fill_round(area, radius, edge);
    canvas.fill_round(area.inflate(-line), radius - line, face);
}

pub fn panel(canvas: &mut Canvas, area: Rect) {
    framed(canvas, area, 18.0, 2.0, EDGE, PANEL);
}
/// Between two parts of a panel.
pub fn divide(canvas: &mut Canvas, left: f32, right: f32, y: f32) {
    canvas.fill(left, y.round(), right - left, 2.0, [0.14, 0.155, 0.26, 1.0]);
}

/// Writes on one line around `middle`. Along from 0 for the left end to 1 for the right one. What is too long
/// gets smaller. Returns how wide it is.
#[allow(clippy::too_many_arguments)]
pub fn write(canvas: &mut Canvas, font: &Font, text: &str, left: f32, width: f32, middle: f32, along: f32, scale: f32, colour: Rgba) -> f32 {
    let scale = font.fit(text, width, scale);
    let wide = font.width(text) * scale;
    font.draw_scaled(canvas, text, left + (width - wide) * along, middle + font.cap * scale / 2.0, scale, colour);
    wide
}

pub fn lock(canvas: &mut Canvas, centre: Vec2, colour: Rgba, behind: Rgba) {
    let c = centre.round();
    canvas.fill_round(Rect::new(c.x - 7.0, c.y - 4.0, c.x + 7.0, c.y + 13.0), 7.0, colour);
    canvas.fill_round(Rect::new(c.x - 4.0, c.y - 4.0, c.x + 4.0, c.y + 10.0), 4.0, behind);
    canvas.fill_round(Rect::new(c.x - 11.0, c.y - 12.0, c.x + 11.0, c.y + 3.0), 3.0, colour);
}

fn magnifier(canvas: &mut Canvas, centre: Vec2, colour: Rgba, behind: Rgba) {
    let c = centre.round();
    canvas.draw_turned(Region { picture: Picture::Plain, rect: None }, c.x + 1.0, c.y - 11.0, 14.0, 4.0, -45.0, colour);
    canvas.fill_round(Rect::from_center_size(c + Vec2::new(-3.0, 3.0), Vec2::splat(22.0)), 11.0, colour);
    canvas.fill_round(Rect::from_center_size(c + Vec2::new(-3.0, 3.0), Vec2::splat(15.0)), 7.5, behind);
}

/// A dot in the colour of the quality, and the number in front of it. `right` is where it ends.
pub fn latency(canvas: &mut Canvas, font: &Font, ping: Option<f64>, right: f32, middle: f32, scale: f32) {
    let Some(ping) = ping else {
        write(canvas, font, "...", right - 60.0, 60.0, middle, 1.0, scale, DIM);
        return;
    };
    let dot = Rect::from_center_size(Vec2::new(right - 6.0, middle).round(), Vec2::splat(12.0));
    canvas.fill_round(dot, 6.0, quality(ping));
    write(canvas, font, &crate::online::show_ping(ping), right - 144.0, 124.0, middle, 1.0, scale, PALE);
}

/// How something is at the moment.
#[derive(Clone, Copy, Default)]
pub struct State {
    /// The mouse is on it.
    pub is_hot: bool,
    /// The keyboard or a gamepad is, in this colour.
    pub ring: Option<Rgba>,
}

fn ring(canvas: &mut Canvas, area: Rect, state: State, radius: f32) {
    if let Some(colour) = state.ring {
        canvas.fill_round(whole(area).inflate(4.0), radius + 4.0, colour);
    }
}

/// Everything but text fields, see [`draw_field`]. `corner` is that of the 1920 x 1080 in the middle.
pub fn draw<I>(canvas: &mut Canvas, font: &Font, w: &Widget<I>, corner: Vec2, state: State) {
    let area = whole(Rect { min: w.area.min + corner, max: w.area.max + corner });
    let state = if w.is_off { State::default() } else { state };
    let middle = area.center().y;
    let light = if w.is_off { 0.4 } else { 1.0 };
    match &w.look {
        Look::Button { text, tone } => {
            let (edge, face) = match (tone, state.is_hot) {
                _ if w.is_off => ([0.12, 0.13, 0.2, 1.0], [0.07, 0.075, 0.13, 1.0]),
                (Tone::Main, false) => ([0.24, 0.48, 0.98, 1.0], MAIN),
                (Tone::Main, true) => ([0.45, 0.65, 1.0, 1.0], MAIN_HOT),
                (Tone::Plain, false) => ([0.27, 0.29, 0.46, 1.0], [0.115, 0.125, 0.225, 1.0]),
                (Tone::Plain, true) => ([0.42, 0.45, 0.66, 1.0], [0.17, 0.185, 0.32, 1.0]),
                (Tone::Danger, false) => ([0.52, 0.2, 0.22, 1.0], [0.24, 0.085, 0.105, 1.0]),
                (Tone::Danger, true) => ([0.75, 0.3, 0.3, 1.0], [0.36, 0.12, 0.14, 1.0]),
            };
            let round = (area.height() / 4.0).min(14.0);
            ring(canvas, area, state, round);
            framed(canvas, area, round, 2.0, edge, face);
            let scale = if area.height() < 50.0 { TINY + 0.03 } else { TEXT };
            write(canvas, font, text, area.min.x + 14.0, area.width() - 28.0, middle, 0.5, scale, fade(WHITE, light));
        }
        Look::Tab { text, is_on } => {
            let (edge, face, ink) = match (is_on, state.is_hot) {
                (true, _) => (MAIN_HOT, [0.10, 0.17, 0.36, 1.0], WHITE),
                (_, true) => ([0.42, 0.45, 0.66, 1.0], [0.12, 0.13, 0.24, 1.0], WHITE),
                _ => (EDGE, [0.06, 0.066, 0.13, 1.0], DIM),
            };
            ring(canvas, area, state, 14.0);
            framed(canvas, area, 14.0, 2.0, edge, face);
            write(canvas, font, text, area.min.x + 14.0, area.width() - 28.0, middle, 0.5, TEXT, ink);
        }
        Look::Switch { text, note, is_on } => {
            ring(canvas, area, state, 12.0);
            canvas.fill_round(area, 12.0, if state.is_hot { [0.13, 0.14, 0.25, 1.0] } else { [0.08, 0.088, 0.165, 1.0] });
            let track = Rect::new(area.min.x + 16.0, middle - 17.0, area.min.x + 80.0, middle + 17.0);
            canvas.fill_round(whole(track), 17.0, if *is_on { GOOD } else { [0.24, 0.25, 0.36, 1.0] });
            let knob = Vec2::new(if *is_on { track.max.x - 17.0 } else { track.min.x + 17.0 }, middle);
            canvas.fill_round(whole(Rect::from_center_size(knob, Vec2::splat(26.0))), 13.0, WHITE);
            let left = track.max.x + 18.0;
            let end = area.max.x - 20.0;
            let used = if note.is_empty() { 0.0 } else { write(canvas, font, note, end - 340.0, 340.0, middle, 1.0, TINY, DIM) + 20.0 };
            write(canvas, font, text, left, end - left - used, middle, 0.0, TEXT, if *is_on { WHITE } else { PALE });
        }
        Look::Choice { text, note, is_on, ping, trouble } => {
            ring(canvas, area, state, 12.0);
            let face = match (is_on, state.is_hot) {
                (true, _) => [0.10, 0.17, 0.36, 1.0],
                (_, true) => [0.13, 0.14, 0.25, 1.0],
                _ => [0.08, 0.088, 0.165, 1.0],
            };
            canvas.fill_round(area, 12.0, face);
            let spot = Vec2::new(area.min.x + 34.0, middle).round();
            let disc = |canvas: &mut Canvas, size: f32, colour| canvas.fill_round(Rect::from_center_size(spot, Vec2::splat(size)), size / 2.0, colour);
            disc(canvas, 28.0, if *is_on { MAIN_HOT } else { FAINT });
            disc(canvas, 22.0, WELL);
            if *is_on {
                disc(canvas, 12.0, WHITE);
            }
            let (left, right) = (area.min.x + 64.0, area.max.x - 22.0);
            match trouble {
                Some(trouble) => _ = write(canvas, font, trouble, right - 160.0, 160.0, middle, 1.0, SMALL, WARN),
                None => latency(canvas, font, *ping, right, middle, SMALL),
            }
            let room = right - 170.0 - left;
            if note.is_empty() {
                write(canvas, font, text, left, room, middle, 0.0, TEXT, if *is_on { WHITE } else { PALE });
            } else {
                write(canvas, font, text, left, room * 0.5 - 12.0, middle, 0.0, TEXT, if *is_on { WHITE } else { PALE });
                write(canvas, font, note, left + room * 0.5, room * 0.5, middle, 0.0, SMALL, DIM);
            }
        }
        Look::Copy { text, is_copied } => {
            ring(canvas, area, state, 8.0);
            if state.is_hot || state.ring.is_some() {
                canvas.fill_round(area, 8.0, [0.12, 0.13, 0.23, 1.0]);
            }
            write(canvas, font, text, area.min.x + 98.0, area.width() - 230.0, middle, 0.0, SMALL + 0.03, fade(PALE, light));
            let (note, ink) = if *is_copied { ("Copied", GOOD) } else { ("Copy", DIM) };
            if *is_copied || state.is_hot || state.ring.is_some() {
                write(canvas, font, note, area.max.x - 120.0, 100.0, middle, 1.0, SMALL, ink);
            }
        }
        Look::Entry(entry) => draw_entry(canvas, font, entry, area, state),
        Look::Bar { all, first, seen } => {
            canvas.fill_round(area, area.width() / 2.0, WELL);
            canvas.fill_round(whole(thumb(area, *all, *first, *seen)), area.width() / 2.0, if state.is_hot { [0.42, 0.45, 0.66, 1.0] } else { [0.27, 0.29, 0.46, 1.0] });
        }
        Look::Field { .. } => {}
    }
}

/// The part of a bar that moves.
pub fn thumb(bar: Rect, all: usize, first: usize, seen: usize) -> Rect {
    let height = (bar.height() * seen as f32 / all.max(1) as f32).max(40.0).min(bar.height());
    let hidden = all.saturating_sub(seen).max(1);
    let top = bar.max.y - (bar.height() - height) * first as f32 / hidden as f32;
    Rect::new(bar.min.x, top - height, bar.max.x, top)
}
/// The first line that is seen when the middle of that part is here.
pub fn scroll_to(bar: Rect, all: usize, seen: usize, y: f32) -> usize {
    let height = thumb(bar, all, 0, seen).height();
    let part = (bar.max.y - height / 2.0 - y) / (bar.height() - height).max(1.0);
    (part.clamp(0.0, 1.0) * all.saturating_sub(seen) as f32).round() as usize
}

/// Where the columns of the list begin and end, from its left end.
pub struct Columns {
    pub name: (f32, f32),
    pub address: (f32, f32),
    pub players: (f32, f32),
    pub state: (f32, f32),
    pub ping: (f32, f32),
}
/// With addresses there is a button beside each line, and without them all the more room for the rest.
const LOCAL: Columns = Columns { name: (60.0, 480.0), address: (500.0, 750.0), players: (762.0, 862.0), state: (890.0, 1050.0), ping: (1050.0, 1180.0) };
const ONLINE: Columns = Columns { name: (60.0, 760.0), address: (0.0, 0.0), players: (800.0, 900.0), state: (960.0, 1130.0), ping: (1160.0, 1290.0) };

pub fn columns(has_address: bool) -> &'static Columns {
    if has_address { &LOCAL } else { &ONLINE }
}

fn draw_entry(canvas: &mut Canvas, font: &Font, entry: &Entry, area: Rect, state: State) {
    ring(canvas, area, state, 10.0);
    let face = if state.is_hot || state.ring.is_some() { [0.14, 0.155, 0.28, 1.0] } else { [0.08, 0.088, 0.165, 1.0] };
    canvas.fill_round(area, 10.0, face);
    let (left, middle) = (area.min.x, area.center().y);
    let mut cell = |text: &str, (from, to): (f32, f32), along: f32, scale: f32, colour: Rgba| write(canvas, font, text, left + from, to - from, middle, along, scale, colour);
    let ink = if entry.is_open { WHITE } else { DIM };
    let columns = columns(entry.address.is_some());
    let (from, to) = columns.name;
    let to = if entry.is_locked {
        cell("Password", (to - 110.0, to), 1.0, TINY, WARN);
        to - 124.0
    } else {
        to
    };
    cell(&entry.name, (from, to), 0.0, TEXT + 0.02, ink);
    if let Some(address) = &entry.address {
        cell(address, columns.address, 0.0, SMALL, DIM);
    }
    cell(&entry.players, columns.players, 0.5, SMALL + 0.03, if entry.is_open { PALE } else { DIM });
    let colour = match entry.state {
        "In Lobby" => GOOD,
        "Playing" => FAIR,
        _ => DIM,
    };
    cell(entry.state, columns.state, 0.0, SMALL, colour);
    if entry.is_locked {
        lock(canvas, Vec2::new(left + 32.0, middle), WARN, face);
    }
    latency(canvas, font, entry.ping, left + columns.ping.1, middle, SMALL);
}

/// How a text field looks, besides its text.
#[derive(Clone, Copy)]
pub struct Writing {
    pub state: State,
    /// Somebody is writing in it. Whether the line at that place is to be seen just now, as it blinks.
    pub caret: Option<bool>,
}

/// Returns where every letter that is shown begins and the last one ends, for the mouse.
pub fn draw_field<I>(canvas: &mut Canvas, font: &Font, w: &Widget<I>, field: &mut TextField, corner: Vec2, how: Writing) -> Vec<f32> {
    let Look::Field { hint, is_search } = w.look else { return vec![] };
    let area = whole(Rect { min: w.area.min + corner, max: w.area.max + corner });
    let is_writing = how.caret.is_some() && !w.is_off;
    if !w.is_off && !is_writing {
        ring(canvas, area, how.state, 12.0);
    }
    let edge = match (is_writing, how.state.is_hot && !w.is_off) {
        (true, _) => MAIN_HOT,
        (_, true) => [0.42, 0.45, 0.66, 1.0],
        _ if w.is_off => [0.12, 0.13, 0.2, 1.0],
        _ => [0.27, 0.29, 0.46, 1.0],
    };
    framed(canvas, area, 12.0, if is_writing { 3.0 } else { 2.0 }, edge, WELL);
    let middle = area.center().y;
    let mut left = area.min.x + 20.0;
    if is_search {
        magnifier(canvas, Vec2::new(area.min.x + 34.0, middle), DIM, WELL);
        left += 40.0;
    }
    let room = area.max.x - 20.0 - left;
    let scale = TEXT + 0.02;
    let width = |letters: &[char]| font.width(&letters.iter().collect::<String>()) * scale;
    let shown = field.view(room, width);
    let letters = field.letters().to_vec();
    let stops: Vec<f32> = (shown.start..=shown.end).map(|i| left + width(&letters[shown.start..i])).collect();
    let marked = field.marked();
    if is_writing && !marked.is_empty() {
        let at = |i: usize| stops[i.clamp(shown.start, shown.end) - shown.start];
        let (from, to) = (at(marked.start), at(marked.end));
        canvas.fill(from, middle - 20.0, to - from, 40.0, [0.16, 0.36, 0.78, 1.0]);
    }
    if letters.is_empty() {
        write(canvas, font, hint, left, room, middle, 0.0, scale, FAINT);
    } else {
        let text: String = letters[shown.clone()].iter().collect();
        font.draw_scaled(canvas, &text, left, middle + font.cap * scale / 2.0, scale, if w.is_off { FAINT } else { WHITE });
    }
    if how.caret == Some(true) && !w.is_off && marked.is_empty() {
        canvas.fill(stops[field.caret() - shown.start].round() - 1.0, middle - 19.0, 3.0, 38.0, WHITE);
    }
    stops.into_iter().map(|x| x - corner.x).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_found_by_how_their_words_begin() {
        let name = "Fearless Badgers";
        for good in ["", " ", "f", "fe", "ba", "Fearless Bad", "fe ba", "FEARLESS BADGERS", "fearless ", " b  f "] {
            assert!(matches(good, name), "{good}");
        }
        for bad in ["earless", "adgers", "fearlessb", "fe bo", "f f", "fe ba x", "badgers badgers"] {
            assert!(!matches(bad, name), "{bad}");
        }
        // The first word that fits need not be the right one.
        assert!(matches("b ba", "Badgers Bombs") && matches("ba b", "Bombs Badgers"));
    }

    #[test]
    fn the_nearest_one_is_next() {
        let at = |id: u8, x: f32, y: f32, w: f32| button(id, Rect::new(x, y, x + w, y + 50.0), "", Tone::Plain);
        // One wide above two small ones, and one that cannot be used.
        let all = [at(1, 0.0, 200.0, 400.0), at(2, 0.0, 100.0, 180.0), at(3, 220.0, 100.0, 180.0), at(4, 420.0, 100.0, 180.0).off(true), at(5, 700.0, 0.0, 100.0)];
        let go = |from, dir| step(&all, from, dir);
        assert_eq!([go(1, Dir::Down).is_some(), go(1, Dir::Up).is_some(), go(3, Dir::Right).is_some()], [true, false, false]);
        assert_eq!((go(2, Dir::Up), go(3, Dir::Up), go(2, Dir::Right), go(3, Dir::Left)), (Some(1), Some(1), Some(3), Some(2)));
        assert_eq!((go(3, Dir::Down), go(5, Dir::Up)), (Some(5), Some(3)));
    }

    #[test]
    fn the_bar_leads_everywhere() {
        let bar = Rect::new(0.0, 100.0, 10.0, 600.0);
        assert_eq!((thumb(bar, 20, 0, 5).max.y, thumb(bar, 20, 15, 5).min.y), (600.0, 100.0));
        for first in 0..=15 {
            assert_eq!(scroll_to(bar, 20, 5, thumb(bar, 20, first, 5).center().y), first);
        }
        assert_eq!((scroll_to(bar, 20, 5, 9999.0), scroll_to(bar, 20, 5, -9.0)), (0, 15));
    }
}
