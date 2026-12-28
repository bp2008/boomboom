//! Choosing the next level, before the first round and after every other one.

use crate::{
    conditions::Kind,
    canvas::{Atlas, Canvas, Font, Fonts, Picture, Region, Rgba, WHITE},
    classic::{Look, draw_person, draw_sample},
    pointers::{boxed, colour},
    settings::{CoopLevels, Settings},
};
use bevy::prelude::*;
use boomboom_net::Pick;
use boomboom_rules::{Config, Dir, Level, World as Rules};

/// How long to hold a button to start, in seconds.
pub const HOLD: f32 = 0.667;
/// Whoever lets go of the item button sooner only wanted to let go of the menu.
pub const TAP: f32 = 0.25;

/// Random, and then all levels in their usual order.
pub const CHOICES: usize = Level::ALL.len() + 1;
const COLUMNS: usize = 6;
/// When there are two sections side by side.
const ROWS: usize = 4;

/// The board of the pictures. Its shape is that of the frames.
const SAMPLE: (i32, i32) = (13, 7);
const PICTURE: Vec2 = Vec2::new(290.0, 157.0);
/// With a section beside them there is less room for each.
const SMALLER: f32 = 0.59;
/// Between the two sections.
const APART: f32 = 74.0;
const GAP: f32 = 24.0;
/// Everything next to each other, with the edge around the selected one.
const WIDEST: f32 = 1920.0 - 2.0 * 36.0;
/// Room for the name, and for a smaller one.
const NAME: f32 = 58.0;
const SMALLER_NAME: f32 = 46.0;
/// Between a name and the picture below.
const BELOW: f32 = 12.0;
/// How much lower the pictures begin, so that there is room for a heading above each section.
const HEADING: f32 = 30.0;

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
    /// The only choice there is, when levels are played one after the other.
    pub only: Option<usize>,
    /// The host has been asked for the next round.
    pub is_asked: bool,
    /// For the classic look.
    samples: Vec<Rules>,
}

impl Selector {
    pub fn open(&mut self) {
        (self.hold, self.tapped, self.is_asked, self.other) = (None, None, false, None);
    }
    /// Whether this is a level that is not its turn, or "Random" while levels have turns.
    pub fn is_disabled(&self, choice: usize) -> bool {
        choice < CHOICES && self.only.is_some_and(|only| only != choice)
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
        None => "Another one every round.",
        Some(Level::Desert) => "The Angel of Death turns up more often here.",
        Some(Level::Woods) => "Something is watching you.",
        Some(Level::Graveyard) => "Some of the stones are cursed.",
        Some(Level::Planet) => "Some of the blocks have eggs in them.",
        Some(Level::PlanetCoop) => "All of you against the aliens.  Get through the cave to the one that leads them, and look out for eggs.",
        Some(Level::PirateCoop) => "All of you against the pirates.  From the beach to the captain's flagship.",
        Some(Level::DragonCoop) => "All of you against the dragon.  Through its castle and the fire below to its hoard.",
        Some(Level::TrainCoop) => "All of you against the outlaws.  Stop their train before the bridge.",
        Some(Level::ValleyCoop) => "All of you against the dinosaurs.  From a nest in the jungle to the foot of a volcano.",
        Some(Level::ToyCoop) => "All of you are as small as toys.  Across the desk and the carpet, down into the toy box.",
        Some(Level::FactoryCoop) => "All of you against the machines.  Take the lift into the works, and feed the core with bombs.",
        Some(Level::TempleCoop) => "All of you against the sea.  Wake a temple, guard a turtle, and light up the abyss.",
        Some(Level::SkyCoop) => "All of you against the storm.  Signal an airship, keep it in the air, and bring down the roc.",
        Some(Level::CarnivalCoop) => "All of you against the showfolk.  Shoot ducks, find a seat, and see through the ringmaster's tricks.",
        Some(Level::Cove) => "Two ships side by side, with planks between them and guns that fire across.",
        Some(Level::Keep) => "Rivers of lava in the caves of a castle, and a ceiling that comes down.",
        Some(Level::Express) => "On the roofs of a train.  Mind the gaps, and move when the whistle blows.",
        Some(Level::Valley) => "Pools of lava at the foot of a volcano that throws rocks.",
        Some(Level::Toys) => "A toy train goes round and round the carpet.  A bomb on the rails stops it.",
        Some(Level::Works) => "Belts carry you and your bombs, and gates of light go on and off.",
        Some(Level::Sunken) => "Breathe where bubbles rise.  Tentacles come up through the floor.",
        Some(Level::Harbor) => "Islands with bridges between them, in wind and lightning.",
        Some(Level::Carnival) => "Carousels that turn, and hoops of fire that roll across.",
        Some(_) => "",
    }
}

/// Rows of choices that belong together.
type Section = Vec<Vec<usize>>;

fn is_coop(choice: usize) -> bool {
    level(choice).is_some_and(|l| Level::ALL[l].is_coop())
}

/// What is on the screen: the usual levels, and those where everybody is on the same side. The last row of each may be
/// shorter. What is selected is always there, as somebody at another computer may have chosen it.
fn sections(coop: CoopLevels, selected: usize) -> [Section; 2] {
    let has = |choice: usize| level(choice).is_none_or(|l| coop.has(Level::ALL[l]));
    let coop = if selected < CHOICES && !has(selected) { CoopLevels::Shown } else { coop };
    let has = |choice: &usize| level(*choice).is_none_or(|l| coop.has(Level::ALL[l]));
    let (together, versus): (Vec<usize>, Vec<usize>) = (0..CHOICES).filter(has).partition(|c| is_coop(*c));
    if coop == CoopLevels::Only {
        let all: Vec<usize> = versus.into_iter().chain(together).collect();
        return [vec![], all.chunks(COLUMNS).map(<[usize]>::to_vec).collect()];
    }
    let across = if together.is_empty() { versus.len().div_ceil(ROWS - 1).max(COLUMNS) } else { versus.len().div_ceil(ROWS) };
    let columns = together.len().div_ceil(ROWS).max(1);
    [versus.chunks(across).map(<[usize]>::to_vec).collect(), together.chunks(columns).map(<[usize]>::to_vec).collect()]
}

/// The longest row.
fn columns(section: &Section) -> usize {
    section.iter().map(Vec::len).max().unwrap_or(0)
}
/// How large all pictures are, with so many next to each other in each section.
fn picture_size(columns: [usize; 2]) -> Vec2 {
    let all = columns[0] + columns[1];
    let (most, between) = if columns.contains(&0) { (1.0, (all - 1) as f32 * GAP) } else { (SMALLER, APART + (all - 2) as f32 * GAP) };
    (PICTURE * most.min((WIDEST - between) / all as f32 / PICTURE.x)).floor()
}

/// How high all rows are together at most, from the first picture to the last name.
fn depth() -> f32 {
    let beside = sections(CoopLevels::Shown, 0).each_ref().map(columns);
    (2.0 * (PICTURE.y + NAME + BELOW)).max(HEADING + ROWS as f32 * (picture_size(beside).y + SMALLER_NAME + BELOW))
}

/// The rows of both of them side by side.
fn rows(coop: CoopLevels, selected: usize) -> Vec<Vec<usize>> {
    let [mut rows, right] = sections(coop, selected);
    for (i, more) in right.into_iter().enumerate() {
        match rows.get_mut(i) {
            Some(row) => row.extend(more),
            None => rows.push(more),
        }
    }
    rows
}

/// Where a direction leads. Below the levels is one row with everything else, `rest` in number.
/// With an `only` one, the other levels cannot be reached.
pub fn step(from: usize, dir: Dir, rest: usize, only: Option<usize>, coop: CoopLevels) -> usize {
    let rows = rows(coop, only.unwrap_or(from));
    let place = |choice: usize| rows.iter().enumerate().find_map(|(r, row)| Some((r, row.iter().position(|c| *c == choice)?))).unwrap_or_default();
    if let Some(only) = only {
        match dir {
            Dir::Left | Dir::Right if from < CHOICES => return from,
            Dir::Up | Dir::Down if from < CHOICES => return CHOICES + place(only).1.min(rest - 1),
            Dir::Up | Dir::Down => return only,
            _ => {}
        }
    }
    let last: Vec<usize> = (CHOICES..CHOICES + rest).collect();
    let (row, column) = if from < CHOICES { place(from) } else { (rows.len(), from - CHOICES) };
    let across = rows.get(row).unwrap_or(&last);
    let below = |to: Option<usize>| {
        // Up and down never lead from one section into the other.
        let sections = sections(coop, from);
        let own = sections.iter().find_map(|s| Some((s.get(to?)?, s.get(row)?.iter().position(|c| *c == from)?)));
        let (row, column) = own.unwrap_or((to.and_then(|to| rows.get(to)).unwrap_or(&last), column));
        row[column.min(row.len() - 1)]
    };
    match dir {
        Dir::Left => across[(column + across.len() - 1) % across.len()],
        Dir::Right => across[(column + 1) % across.len()],
        Dir::Up => below(row.checked_sub(1)),
        Dir::Down => below((row < rows.len()).then_some(row + 1).or(Some(0))),
    }
}

/// Everything there is to show that is not in the selector itself.
pub struct Show<'a> {
    pub selected: usize,
    /// What the row below says.
    pub rest: &'a [String],
    /// About the one of them that is selected.
    pub note: String,
    /// All that it can be set to, and which of them it is.
    pub options: Option<(Vec<&'static str>, usize)>,
    /// Who chooses: their slot if they have one, and what to call them.
    pub who: Option<(Option<usize>, String)>,
    /// For the selection while nobody has the menu.
    pub idle: Rgba,
    /// After a round: who won, or `None` for a tie.
    pub result: Option<Option<(usize, String)>>,
    /// Several of them, and no person is left.
    pub have_bots_won: bool,
    /// After one where everybody was on the same side.
    pub is_won: Option<bool>,
    /// The one they have played.
    pub level: Option<Level>,
    pub now: f32,
    /// Below the bar with the health meters.
    pub top: f32,
}

fn foes_win(level: Option<Level>) -> &'static str {
    match level {
        Some(Level::PirateCoop) => "The pirates win!",
        Some(Level::DragonCoop) => "The dragon wins!",
        Some(Level::TrainCoop) => "The outlaws win!",
        Some(Level::ValleyCoop) => "The dinosaurs win!",
        Some(Level::ToyCoop) => "The toys win!",
        Some(Level::FactoryCoop) => "The machines win!",
        Some(Level::TempleCoop) => "The sea wins!",
        Some(Level::SkyCoop) => "The storm wins!",
        Some(Level::CarnivalCoop) => "The show goes on!",
        _ => "The aliens win!",
    }
}

/// Returns where everything is that can be chosen, for the mouse.
pub fn draw(selector: &mut Selector, canvas: &mut Canvas, atlas: &Atlas, fonts: &Fonts, settings: &Settings, show: Show) -> Vec<Rect> {
    if selector.samples.is_empty() {
        let config = |level| Config { level, players: 2, width: SAMPLE.0, height: SAMPLE.1, veteran: false, smooth: true, experiments: Default::default(), rates: Default::default(), bots: Default::default() };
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
        _ if show.is_won == Some(true) => _ = headline(canvas, "You all win!"),
        _ if show.is_won == Some(false) => _ = headline(canvas, foes_win(show.level)),
        Some(Some((winner, name))) => {
            let half = headline(canvas, &format!("{name} wins!"));
            for x in [middle - half - 120.0, middle + half + 30.0] {
                draw_person(canvas, atlas, Look::posing(*winner), Vec2::new(x, top - 72.0), Vec2::splat(90.0));
            }
        }
        Some(None) if show.have_bots_won => _ = headline(canvas, "The bots win!"),
        Some(None) => _ = headline(canvas, "Nobody wins!"),
        None if selector.only.is_some() => _ = headline(canvas, "Next Level"),
        None => _ = headline(canvas, "Choose a Level"),
    }
    let task = match (&show.who, selector.is_asked) {
        (_, true) => "Starting...".into(),
        (Some((_, name)), _) if selector.only.is_some() => format!("{name} starts the next level"),
        (None, _) if selector.only.is_some() => "Press any button to start the next level".into(),
        (Some((_, name)), _) => format!("{name} chooses {}level", if show.result.is_some() { "the next " } else { "the " }),
        (None, _) => "Press any button to choose the level".into(),
    };
    centred(canvas, &task, top - 74.0, 0.46, [0.8, 0.8, 0.85, 1.0]);

    let mark = match &show.who {
        Some((slot, _)) => colour(*slot),
        None => show.idle,
    };
    let progress = selector.progress();
    // What is not shown is nowhere.
    let mut lines = vec![Rect::EMPTY; CHOICES];
    let grid = top - 128.0;
    let sections = sections(settings.coop_levels, selector.only.unwrap_or(show.selected));
    let has_both = sections.iter().all(|s| !s.is_empty());
    let picture = picture_size(sections.each_ref().map(columns));
    let below = if has_both { SMALLER_NAME } else { NAME };
    let high = picture.y + below + BELOW;
    // Always as high as it can get, so that everything below stays where it is.
    let grid_end = grid - depth();
    let grid = grid - if has_both { HEADING } else { 0.0 };
    let wide = |columns: usize| columns as f32 * (picture.x + GAP) - GAP;
    let widths = sections.each_ref().map(|s| s.iter().map(|row| wide(row.len())).fold(0.0, f32::max));
    let first = middle - (widths[0] + widths[1] + if has_both { APART } else { 0.0 }) / 2.0;
    let centres = if has_both { [first + widths[0] / 2.0, first + widths[0] + APART + widths[1] / 2.0] } else { [middle; 2] };
    if has_both {
        let line = first + widths[0] + APART / 2.0;
        canvas.fill(line - 1.5, grid - ROWS as f32 * high + BELOW, 3.0, ROWS as f32 * high + 34.0, [0.35, 0.36, 0.5, 1.0]);
        for (title, centre) in ["Every Player for Themselves", "Co-op"].into_iter().zip(centres) {
            font.draw_scaled(canvas, title, centre - font.width(title) * 0.2, grid + 42.0, 0.4, [0.62, 0.64, 0.78, 1.0]);
        }
    }
    let places = sections.iter().zip(centres).flat_map(|(section, centre)| {
        section.iter().enumerate().flat_map(move |(row, choices)| {
            let left = centre - wide(choices.len()) / 2.0;
            choices.iter().enumerate().map(move |(column, choice)| {
                let corner = Vec2::new(left + column as f32 * (picture.x + GAP), grid - row as f32 * high - picture.y);
                (*choice, Rect::from_corners(corner, corner + picture))
            })
        })
    });
    for (choice, area) in places {
        lines[choice] = Rect::new(area.min.x, area.min.y - below, area.max.x, area.max.y);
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
                let pool = settings.levels_to_pick();
                let picked: Vec<&Rules> = selector.samples.iter().enumerate().filter(|(i, _)| pool.has(Kind::Level, *i)).map(|(_, r)| r).collect();
                let width = area.width() / picked.len() as f32;
                for (i, rules) in picked.into_iter().enumerate() {
                    let x = area.min.x + width * i as f32;
                    // Never the same two columns, so that it looks like one board.
                    let first = (i * 2 % (SAMPLE.0 as usize - 1)) as i32;
                    sample(canvas, atlas, rules, settings.scene, first..first + 2, Rect::new(x, area.min.y, x + width, area.max.y));
                }
                canvas.fill(area.min.x, area.min.y, area.width(), area.height(), [0.0, 0.0, 0.0, 0.35]);
                let scale = 2.6 * area.height() / PICTURE.y;
                let at = Vec2::new(area.center().x - title.width("?") * scale / 2.0, area.center().y + title.cap * scale / 2.0);
                title.draw_scaled(canvas, "?", at.x + 5.0, at.y - 5.0, scale, [0.0, 0.0, 0.0, 0.8]);
                title.draw_scaled(canvas, "?", at.x, at.y, scale, WHITE);
            }
        }
        if settings.scene && let Some(hour) = settings.hour {
            canvas.fill(area.min.x, area.min.y, area.width(), area.height(), hour.tint());
        }
        let is_disabled = selector.is_disabled(choice);
        if !is_selected {
            canvas.fill(area.min.x, area.min.y, area.width(), area.height(), [0.0, 0.0, 0.0, if is_disabled { 0.8 } else { 0.3 }]);
        } else if progress > 0.0 {
            // Fills from left to right until it starts.
            canvas.fill(area.min.x, area.min.y, area.width(), 34.0, [0.0, 0.0, 0.0, 0.75]);
            canvas.fill(area.min.x + 5.0, area.min.y + 5.0, (area.width() - 10.0) * progress, 24.0, WHITE);
            canvas.fill(area.min.x + 7.0, area.min.y + 7.0, ((area.width() - 10.0) * progress - 4.0).max(0.0), 20.0, mark);
        }
        // Its heading says so already.
        let name = name(choice);
        let name = name.strip_suffix(" Coop").filter(|_| has_both).unwrap_or(name);
        let colour = match (is_selected, is_disabled) {
            (true, _) => WHITE,
            (_, true) => [0.28, 0.28, 0.32, 1.0],
            _ => [0.65, 0.65, 0.7, 1.0],
        };
        let scale = font.fit(name, area.width() + GAP - 8.0, if has_both { 0.45 } else { 0.56 });
        font.draw_scaled(canvas, name, area.center().x - font.width(name) * scale / 2.0, area.min.y - 19.0, scale, colour);
    }

    // Whatever else changes the next round.
    let row = grid_end - 14.0;
    let most = 0.48;
    // Only by whether there is a value, and not by what it is, so that a change moves nothing.
    let width_of = |text: &String| if text.contains(": ") { 326.0 } else { 188.0 };
    let mut x = middle - (show.rest.iter().map(|t| width_of(t) + GAP).sum::<f32>() - GAP) / 2.0;
    for (i, text) in show.rest.iter().enumerate() {
        let width = width_of(text);
        let area = Rect::new(x, row - 62.0, x + width, row);
        let is_selected = show.selected == CHOICES + i;
        let edge = match is_selected {
            true if mark[..3].iter().sum::<f32>() < 0.3 => WHITE,
            true => mark,
            false => [0.35, 0.36, 0.5, 1.0],
        };
        boxed(canvas, area, edge, if is_selected { [0.2, 0.21, 0.34, 1.0] } else { [0.1, 0.11, 0.2, 1.0] });
        let scale = font.fit(text, width - 28.0, most);
        font.draw_scaled(canvas, text, area.center().x - font.width(text) * scale / 2.0, area.center().y + font.cap * scale / 2.0, scale, WHITE);
        lines.push(area);
        x += width + GAP;
    }

    let is_new_to_it = selector.tapped.is_some_and(|t| show.now - t < 2.0);
    let note = special(show.selected);
    let help = match (is_new_to_it, note.is_empty()) {
        (true, _) => "Keep holding the button to start!".into(),
        _ if !show.note.is_empty() => show.note,
        (false, true) => "Hold the bomb or item button to start.".into(),
        (false, false) => format!("{note}   Hold the bomb or item button to start."),
    };
    centred(canvas, &help, row - 160.0, 0.46, if is_new_to_it { [1.0, 0.85, 0.2, 1.0] } else { WHITE });
    if let (Some((options, now)), Some(button)) = (&show.options, lines.get(show.selected)) {
        draw_options(canvas, &fonts.plain, *button, options, *now, mark);
    }
    lines
}

/// All that a setting can be, above its button, so that nobody has to go through it to find out. The
/// next one is always the one below.
fn draw_options(canvas: &mut Canvas, font: &Font, button: Rect, options: &[&str], now: usize, mark: Rgba) {
    const LINE: f32 = 44.0;
    const SCALE: f32 = 0.46;
    let height = options.len() as f32 * LINE + 20.0;
    let area = Rect::new(button.min.x, button.max.y + 14.0, button.max.x, button.max.y + 14.0 + height);
    boxed(canvas, area, [0.35, 0.36, 0.5, 1.0], [0.05, 0.05, 0.11, 0.97]);
    for (i, option) in options.iter().enumerate() {
        let middle = area.max.y - 10.0 - LINE * (i as f32 + 0.5);
        if i == now {
            let [r, g, b, _] = mark;
            canvas.fill(area.min.x + 6.0, middle - LINE / 2.0, area.width() - 12.0, LINE, [0.2, 0.21, 0.34, 1.0]);
            canvas.fill(area.min.x + 6.0, middle - LINE / 2.0, 8.0, LINE, [r, g, b, 1.0]);
        }
        let colour = if i == now { WHITE } else { [0.62, 0.63, 0.72, 1.0] };
        let scale = font.fit(option, area.width() - 56.0, SCALE);
        font.draw_scaled(canvas, option, area.min.x + 32.0, middle + font.cap * scale / 2.0, scale, colour);
    }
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
    // The boards of co-op levels have a size of their own. Only the middle of them fits.
    let (left, top) = ((rules.width - SAMPLE.0) / 2, (rules.height - SAMPLE.1) / 2);
    draw_sample(canvas, atlas, rules, columns.start + left..columns.end + left, top..top + SAMPLE.1, area.min, tile);
}

/// The size of each picture in levels.jpg, which has two next to each other.
const SHEET: (f32, f32) = (624.0, 336.0);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn directions_lead_everywhere_and_back() {
        let together = Level::ALL.iter().filter(|l| l.is_coop()).count();
        for rest in 1..6 {
            for coop in CoopLevels::ALL {
                let rows = rows(coop, 0);
                let shown: Vec<usize> = rows.iter().flatten().copied().chain(CHOICES..CHOICES + rest).collect();
                assert_eq!(shown.len() - rest, match coop { CoopLevels::Shown => CHOICES, CoopLevels::Hidden => CHOICES - together, CoopLevels::Only => together + 1 });
                for from in shown.iter().copied() {
                    for (there, back) in [(Dir::Left, Dir::Right), (Dir::Right, Dir::Left), (Dir::Up, Dir::Down), (Dir::Down, Dir::Up)] {
                        let to = step(from, there, rest, None, coop);
                        assert!(shown.contains(&to), "{from} {there:?} {rest} {coop:?}");
                        let across = matches!(there, Dir::Left | Dir::Right);
                        // A shorter row has nothing below or above the last ones of the others.
                        let has_all = sections(coop, 0).iter().filter_map(|s| Some((s, s.iter().find_map(|r| r.iter().position(|c| *c == from))?))).any(|(s, column)| s.iter().all(|r| column < r.len()));
                        if across || (from < CHOICES && to < CHOICES && has_all) {
                            assert_eq!(step(to, back, rest, None, coop), from);
                        }
                    }
                }
            }
        }
        // Four rows of 5, with 3, 3, 3 and 1 co-op levels beside them.
        let step = |from, dir, rest, only| step(from, dir, rest, only, CoopLevels::Shown);
        assert_eq!((together, CHOICES), (10, 30));
        assert_eq!([(4, Dir::Right), (9, Dir::Right), (20, Dir::Right), (10, Dir::Left)].map(|(from, dir)| step(from, dir, 3, None)), [11, 14, 25, 19]);
        assert_eq!([11, 14, 17, 0, 4, 9].map(|from| step(from, Dir::Down, 3, None)), [14, 17, 20, 5, 9, 24]);
        assert_eq!([20, 17, 10].map(|from| step(from, Dir::Up, 3, None)), [17, 14, 5]);
        assert_eq!([25, 27, CHOICES].map(|from| step(from, Dir::Down, 3, None)), [CHOICES, CHOICES + 2, 0]);
        assert_eq!(step(2, Dir::Up, 3, None), CHOICES + 2);
        // With only one level, everything below it can still be reached, and it from there.
        for rest in 1..7 {
            for only in 0..CHOICES {
                let to = |from, dir| step(from, dir, rest, Some(only));
                assert_eq!((to(only, Dir::Left), to(only, Dir::Right)), (only, only));
                assert!((CHOICES..CHOICES + rest).contains(&to(only, Dir::Down)) && to(only, Dir::Up) == to(only, Dir::Down));
                assert!((CHOICES..CHOICES + rest).all(|i| to(i, Dir::Up) == only && to(i, Dir::Down) == only && to(i, Dir::Left) >= CHOICES));
            }
        }
    }

    #[test]
    fn all_levels_fit_on_the_screen() {
        for coop in CoopLevels::ALL {
            let columns = sections(coop, 0).each_ref().map(columns);
            let wide: f32 = columns.iter().filter(|c| **c > 0).map(|c| *c as f32 * (picture_size(columns).x + GAP) - GAP).sum();
            assert!(wide + if columns.contains(&0) { 0.0 } else { APART } <= WIDEST, "{columns:?}");
            assert!(sections(coop, 0).iter().all(|s| s.len() <= if columns.contains(&0) { ROWS - 1 } else { ROWS }));
        }
        // Even below the health meters there is room for the buttons, a hand and a line of text under all of this.
        assert!(1080.0 - crate::classic::BAR - 26.0 - 128.0 - depth() - 14.0 > 200.0, "{}", depth());
    }

    #[test]
    fn choices_are_settings() {
        for i in 0..CHOICES {
            assert_eq!(choice(level(i)), i);
        }
        assert_eq!((level(0), level(1), level(200), name(2)), (None, Some(0), None, "Ancient Desert"));
        // Whatever others choose can be seen.
        assert!(rows(CoopLevels::Hidden, 11).concat().contains(&11) && rows(CoopLevels::Only, 4).concat().contains(&4));
    }
}
