//! Choosing the next level, before the first round and after every other one.

use crate::{
    canvas::{Atlas, Canvas, Fonts, Picture, Region, Rgba, WHITE},
    classic::{Look, draw_person, draw_sample},
    pointers::{boxed, colour},
    settings::Settings,
};
use bevy::prelude::*;
use boomboom_net::Pick;
use boomboom_rules::{Config, Dir, Level, World as Rules};

/// How long to hold a button to start, in seconds.
pub const HOLD: f32 = 0.7;
/// Whoever lets go of the item button sooner only wanted to let go of the menu.
pub const TAP: f32 = 0.25;

/// Random, and then all levels in their usual order.
pub const CHOICES: usize = Level::ALL.len() + 1;
const COLUMNS: usize = 4;

/// The board of the pictures. Its shape is that of the frames.
const SAMPLE: (i32, i32) = (13, 7);
const PICTURE: Vec2 = Vec2::new(416.0, 224.0);
const GAP: f32 = 24.0;
/// Room for the name.
const NAME: f32 = 58.0;

/// A button that is held down.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Hold {
    /// On this choice.
    pub on: usize,
    pub is_item: bool,
    pub seconds: f32,
}

#[derive(Default)]
pub struct Selector {
    pub hold: Option<Hold>,
    /// When somebody let go too early, to tell them.
    pub tapped: Option<f32>,
    /// For which round the winner has got the menu.
    pub given: u32,
    /// Until when the menu is kept for a winner at another computer.
    pub reserved: f32,
    /// Somebody at another computer chooses.
    pub other: Option<Pick>,
    /// The host has been asked for the next round.
    pub is_asked: bool,
    /// For the classic look.
    samples: Vec<Rules>,
}

impl Selector {
    pub fn open(&mut self) {
        (self.hold, self.tapped, self.is_asked, self.other) = (None, None, false, None);
    }
    /// From 0 to 1.
    pub fn progress(&self) -> f32 {
        match self.other {
            Some(pick) => f32::from(pick.hold) / 255.0,
            None => self.hold.map_or(0.0, |h| (h.seconds / HOLD).min(1.0)),
        }
    }
}

/// The setting that goes with a choice, and back.
pub fn level(choice: usize) -> Option<usize> {
    choice.checked_sub(1).filter(|l| *l < Level::ALL.len())
}
pub fn choice(level: Option<usize>) -> usize {
    level.map_or(0, |l| l + 1)
}

pub fn name(choice: usize) -> &'static str {
    level(choice).map_or("Random", |l| Level::ALL[l].name())
}

/// What is special about a level, besides its looks.
fn special(choice: usize) -> &'static str {
    match level(choice).map(|l| Level::ALL[l]) {
        None => "A different level every round.",
        Some(Level::Desert) => "The Angel of Death turns up more often here.",
        Some(_) => "",
    }
}

/// Where a direction leads. Below the levels is one row with everything else, `rest` in number.
pub fn step(from: usize, dir: Dir, rest: usize) -> usize {
    let rows = CHOICES / COLUMNS;
    let (row, column, columns) = if from < CHOICES { (from / COLUMNS, from % COLUMNS, COLUMNS) } else { (rows, from - CHOICES, rest) };
    let to_row = |row: usize| if row == rows { CHOICES + column.min(rest - 1) } else { row * COLUMNS + column.min(COLUMNS - 1) };
    match dir {
        Dir::Left => from - column + (column + columns - 1) % columns,
        Dir::Right => from - column + (column + 1) % columns,
        Dir::Up => to_row((row + rows) % (rows + 1)),
        Dir::Down => to_row((row + 1) % (rows + 1)),
    }
}

/// Everything there is to show that is not in the selector itself.
pub struct Show<'a> {
    pub selected: usize,
    /// What the row below says.
    pub rest: &'a [String],
    /// Who chooses: their slot if they have one, and what to call them.
    pub who: Option<(Option<usize>, String)>,
    /// For the selection while nobody has the menu.
    pub idle: Rgba,
    /// After a round: who won, or `None` for a tie.
    pub result: Option<Option<(usize, String)>>,
    pub now: f32,
    /// Below the bar with the health meters.
    pub top: f32,
}

/// Returns where everything is that can be chosen, for the mouse.
pub fn draw(selector: &mut Selector, canvas: &mut Canvas, atlas: &Atlas, fonts: &Fonts, settings: &Settings, show: Show) -> Vec<Rect> {
    if selector.samples.is_empty() {
        let config = |level| Config { level, players: 2, width: SAMPLE.0, height: SAMPLE.1, veteran: false, smooth: true };
        selector.samples = Level::ALL.map(|level| Rules::new(config(level), 11)).into();
    }
    let corner = canvas.corner();
    let middle = corner.x + 960.0;
    let (font, title) = (&fonts.plain, &fonts.fancy);
    let centred = |canvas: &mut Canvas, text: &str, top: f32, scale: f32, colour: Rgba| {
        font.draw_scaled(canvas, text, middle - font.width(text) * scale / 2.0, top, scale, colour);
    };

    let top = corner.y + 1080.0 - show.top - 26.0;
    // Not all names can be written with the other font.
    let headline = |canvas: &mut Canvas, text: &str| {
        let (font, scale) = if text.chars().all(|c| title.has(c)) { (title, 1.0) } else { (font, title.cap / font.cap) };
        font.draw_scaled(canvas, text, middle - font.width(text) * scale / 2.0, top, scale, WHITE);
        font.width(text) * scale / 2.0
    };
    match &show.result {
        Some(Some((winner, name))) => {
            let half = headline(canvas, &format!("{name} wins!"));
            for x in [middle - half - 120.0, middle + half + 30.0] {
                draw_person(canvas, atlas, Look::posing(*winner), Vec2::new(x, top - 72.0), Vec2::splat(90.0));
            }
        }
        Some(None) => _ = headline(canvas, "Nobody wins!"),
        None => _ = headline(canvas, "Choose a Level"),
    }
    let task = match (&show.who, selector.is_asked) {
        (_, true) => "Starting...".into(),
        (Some((_, name)), _) => format!("{name} chooses {}level", if show.result.is_some() { "the next " } else { "the " }),
        (None, _) => "Press any button to choose the level".into(),
    };
    centred(canvas, &task, top - 74.0, 0.46, [0.8, 0.8, 0.85, 1.0]);

    let mark = match &show.who {
        Some((slot, _)) => colour(*slot),
        None => show.idle,
    };
    let progress = selector.progress();
    let mut lines = vec![];
    let grid = top - 128.0;
    let left = middle - (COLUMNS as f32 * PICTURE.x + (COLUMNS - 1) as f32 * GAP) / 2.0;
    for choice in 0..CHOICES {
        let (column, row) = ((choice % COLUMNS) as f32, (choice / COLUMNS) as f32);
        let area = Rect::from_center_size(
            Vec2::new(left + column * (PICTURE.x + GAP) + PICTURE.x / 2.0, grid - row * (PICTURE.y + NAME + 12.0) - PICTURE.y / 2.0),
            PICTURE,
        );
        lines.push(Rect::new(area.min.x, area.min.y - NAME, area.max.x, area.max.y));
        let is_selected = choice == show.selected;
        if is_selected {
            // White around it, as some players are nearly black.
            for (more, colour) in [(12.0, WHITE), (9.0, mark)] {
                let edge = area.inflate(more);
                canvas.fill(edge.min.x, edge.min.y, edge.width(), edge.height(), colour);
            }
        }
        canvas.fill(area.min.x, area.min.y, area.width(), area.height(), [0.0, 0.0, 0.0, 1.0]);
        match level(choice) {
            Some(level) => sample(canvas, atlas, &selector.samples[level], settings.scene, 0..SAMPLE.0, area),
            None => {
                // A strip of each.
                let width = area.width() / Level::ALL.len() as f32;
                for (i, rules) in selector.samples.iter().enumerate() {
                    let x = area.min.x + width * i as f32;
                    // Never the same two columns, so that it looks like one board.
                    let first = (i * 2).min(SAMPLE.0 as usize - 2) as i32;
                    sample(canvas, atlas, rules, settings.scene, first..first + 2, Rect::new(x, area.min.y, x + width, area.max.y));
                }
                canvas.fill(area.min.x, area.min.y, area.width(), area.height(), [0.0, 0.0, 0.0, 0.35]);
                let scale = 2.6;
                let at = Vec2::new(area.center().x - title.width("?") * scale / 2.0, area.center().y + title.cap * scale / 2.0);
                title.draw_scaled(canvas, "?", at.x + 5.0, at.y - 5.0, scale, [0.0, 0.0, 0.0, 0.8]);
                title.draw_scaled(canvas, "?", at.x, at.y, scale, WHITE);
            }
        }
        if !is_selected {
            canvas.fill(area.min.x, area.min.y, area.width(), area.height(), [0.0, 0.0, 0.0, 0.3]);
        } else if progress > 0.0 {
            // Fills from left to right until it starts.
            canvas.fill(area.min.x, area.min.y, area.width(), 34.0, [0.0, 0.0, 0.0, 0.75]);
            canvas.fill(area.min.x + 5.0, area.min.y + 5.0, (area.width() - 10.0) * progress, 24.0, WHITE);
            canvas.fill(area.min.x + 7.0, area.min.y + 7.0, ((area.width() - 10.0) * progress - 4.0).max(0.0), 20.0, mark);
        }
        let name = name(choice);
        let colour = if is_selected { WHITE } else { [0.65, 0.65, 0.7, 1.0] };
        font.draw_scaled(canvas, name, area.center().x - font.width(name) * 0.28, area.min.y - 19.0, 0.56, colour);
    }

    // Room for more of these: the time of day, the weather and so on.
    let row = grid - 2.0 * (PICTURE.y + NAME + 12.0) - 8.0;
    let scale = 0.48;
    // All the same, and not by what they say, so that a change moves nothing.
    let width = 330.0;
    let mut x = middle - (width * show.rest.len() as f32 + GAP * (show.rest.len().max(1) - 1) as f32) / 2.0;
    for (i, text) in show.rest.iter().enumerate() {
        let area = Rect::new(x, row - 62.0, x + width, row);
        let is_selected = show.selected == CHOICES + i;
        let edge = match is_selected {
            true if mark[..3].iter().sum::<f32>() < 0.3 => WHITE,
            true => mark,
            false => [0.35, 0.36, 0.5, 1.0],
        };
        boxed(canvas, area, edge, if is_selected { [0.2, 0.21, 0.34, 1.0] } else { [0.1, 0.11, 0.2, 1.0] });
        font.draw_scaled(canvas, text, area.center().x - font.width(text) * scale / 2.0, area.center().y + font.cap * scale / 2.0, scale, WHITE);
        lines.push(area);
        x += width + GAP;
    }

    let is_new_to_it = selector.tapped.is_some_and(|t| show.now - t < 2.0);
    let note = special(show.selected);
    let help = match (is_new_to_it, note.is_empty()) {
        (true, _) => "Keep holding the button to start!".into(),
        (false, true) => "Hold the bomb or item button to start.".into(),
        (false, false) => format!("{note}   Hold the bomb or item button to start."),
    };
    centred(canvas, &help, row - 160.0, 0.46, if is_new_to_it { [1.0, 0.85, 0.2, 1.0] } else { WHITE });
    lines
}

/// Some columns of a level.
fn sample(canvas: &mut Canvas, atlas: &Atlas, rules: &Rules, is_3d: bool, columns: std::ops::Range<i32>, area: Rect) {
    if is_3d {
        let size = Vec2::new(SHEET.0, SHEET.1);
        let place = rules.level as usize;
        let corner = Vec2::new((place % 2) as f32, (place / 2) as f32) * size;
        // By the middle of the columns, in the right shape.
        let width = size.y * area.width() / area.height();
        let centre = size.x * (columns.start + columns.end) as f32 / 2.0 / SAMPLE.0 as f32;
        let left = (centre - width / 2.0).clamp(0.0, (size.x - width).max(0.0));
        let part = Rect::new(corner.x + left, corner.y, corner.x + left + width.min(size.x), corner.y + size.y).inflate(-0.5);
        canvas.draw(Region { picture: Picture::Levels, rect: Some(part) }, area.min.x, area.min.y, area.width(), area.height(), WHITE);
        return;
    }
    if rules.level == Level::BoomBoom {
        // One looks through its floor.
        canvas.fill(area.min.x, area.min.y, area.width(), area.height(), [0.05, 0.02, 0.12, 1.0]);
    }
    let tile = area.size() / Vec2::new((columns.end - columns.start) as f32, SAMPLE.1 as f32);
    draw_sample(canvas, atlas, rules, columns, area.min, tile);
}

/// The size of each picture in levels.jpg, which has two next to each other.
const SHEET: (f32, f32) = (624.0, 336.0);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn directions_lead_everywhere_and_back() {
        for rest in 1..5 {
            for from in 0..CHOICES + rest {
                for (there, back) in [(Dir::Left, Dir::Right), (Dir::Right, Dir::Left), (Dir::Up, Dir::Down), (Dir::Down, Dir::Up)] {
                    let to = step(from, there, rest);
                    assert!(to < CHOICES + rest, "{from} {there:?} {rest}");
                    let across = matches!(there, Dir::Left | Dir::Right);
                    if across || (from < CHOICES && to < CHOICES) {
                        assert_eq!(step(to, back, rest), from);
                    }
                }
            }
        }
        assert_eq!(step(0, Dir::Down, 3), 4);
        assert_eq!(step(5, Dir::Down, 3), 9);
        assert_eq!(step(7, Dir::Down, 3), 10);
        assert_eq!(step(9, Dir::Down, 3), 1);
        assert_eq!(step(2, Dir::Up, 3), 10);
    }

    #[test]
    fn choices_are_settings() {
        for i in 0..CHOICES {
            assert_eq!(choice(level(i)), i);
        }
        assert_eq!((level(0), level(1), level(200), name(2)), (None, Some(0), None, "Ancient Desert"));
    }
}
