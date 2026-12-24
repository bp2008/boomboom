//! The players' screen, where every device has a pointer of its own and can take a slot with it, and
//! the hand that shows who works the other menus.

use crate::{
    canvas::{Atlas, Canvas, Font, Fonts, Picture, Rgba, WHITE},
    classic::{Look, METER_COLOURS, draw_person},
    input::{Input, Press},
    names::Naming,
    online::Party,
    players::{Hand, PATIENCE, Source, is_bot, slot_of, stand_up},
    round::call,
    settings::Settings,
};
use bevy::{asset::RenderAssetUsages, image::ImageSampler, prelude::*, render::render_resource::{Extent3d, TextureDimension, TextureFormat}};
use boomboom_rules::{MAX_PLAYERS, Skill, most_players, spawns};

/// Per second, with a stick pushed all the way.
const SPEED: f32 = 1100.0;
const NOTE_SECONDS: f32 = 2.5;

struct Pointer {
    source: Source,
    /// Within the 1920 x 1080 in the middle of the canvas, like everything here.
    at: Vec2,
    /// When it was last moved, if ever.
    used: Option<f32>,
}

/// What a pointer can be on.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Spot {
    Slot(usize),
    /// The button on a card that leads to a name, or that puts a bot there.
    Name(usize),
    /// The box for names that belong to the slots.
    BySlot,
    Bench,
    Done,
}

#[derive(Default)]
pub struct Roster {
    pointers: Vec<Pointer>,
    mouse: Option<Vec2>,
    /// Why something did not work, and until when to say so.
    note: Option<(String, f32)>,
    /// Pressing once more removes this player of another computer.
    doomed: Option<(usize, f32)>,
    /// That has happened, for somebody else to see to.
    pub removed: Option<usize>,
    /// Names are to belong to something else, which is for somebody else to see to as well.
    pub is_swapped: bool,
    /// Somebody says who they are. Everything else waits meanwhile.
    pub naming: Option<Naming>,
}

const CARD: Vec2 = Vec2::new(420.0, 322.0);
const GAP: f32 = 24.0;

fn card(slot: usize) -> Rect {
    let (column, row) = ((slot % 4) as f32, (slot / 4) as f32);
    let left = (1920.0 - 4.0 * CARD.x - 3.0 * GAP) / 2.0 + column * (CARD.x + GAP);
    let top = 958.0 - row * (CARD.y + GAP);
    Rect::new(left, top - CARD.y, left + CARD.x, top)
}
/// For the name, in the head of a card.
fn button(slot: usize) -> Rect {
    let card = card(slot);
    Rect::new(card.max.x - 150.0, card.max.y - 57.0, card.max.x - 10.0, card.max.y - 9.0)
}
fn by_slot() -> Rect {
    Rect::new(card(3).min.x - 90.0, 978.0, card(3).max.x, 1036.0)
}
fn bench() -> Rect {
    Rect::new(card(0).min.x, 96.0, card(6).max.x, 266.0)
}
fn done() -> Rect {
    Rect::new(card(7).min.x, 96.0, card(7).max.x, 266.0)
}

fn spot(at: Vec2) -> Option<Spot> {
    if done().contains(at) {
        Some(Spot::Done)
    } else if bench().contains(at) {
        Some(Spot::Bench)
    } else if by_slot().contains(at) {
        Some(Spot::BySlot)
    } else {
        let slot = (0..MAX_PLAYERS).find(|i| card(*i).contains(at))?;
        Some(if button(slot).contains(at) { Spot::Name(slot) } else { Spot::Slot(slot) })
    }
}

impl Roster {
    /// Nobody has moved yet.
    pub fn open(&mut self) {
        *self = Roster::default();
    }
    #[cfg(test)]
    pub fn go_to_name(&mut self, source: Source, slot: usize) {
        self.pointers.iter_mut().filter(|p| p.source == source).for_each(|p| p.at = button(slot).center());
    }
    /// `at` counts from the corner of the 1920 x 1080 in the middle.
    pub fn point(&mut self, at: Vec2, input: &Input, settings: &Settings) {
        self.mouse = Some(at);
        if let Some(naming) = &mut self.naming {
            let known = naming.count_known(input, settings);
            naming.point(at, known);
        }
    }

    fn is_idle(&self, source: Source, now: f32) -> bool {
        self.pointers.iter().find(|p| p.source == source).and_then(|p| p.used).is_none_or(|used| now - used > PATIENCE)
    }

    /// Moves the pointers. They come and go with their devices.
    pub fn update(&mut self, input: &Input, now: f32, seconds: f32) {
        self.pointers.retain(|p| input.known().any(|s| s == p.source));
        for source in input.known() {
            if !self.pointers.iter().any(|p| p.source == source) {
                let at = match slot_of(&input.seats, source) {
                    // Where it hides the least.
                    Some(slot) => card(slot).center() + Vec2::new(100.0, -52.0),
                    None => bench().center() + Vec2::new(90.0 * (self.pointers.len() as f32 - 3.5), 0.0),
                };
                self.pointers.push(Pointer { source, at, used: None });
            }
        }
        self.naming.take_if(|n| !input.known().any(|s| s == n.source));
        for pointer in &mut self.pointers {
            if self.naming.is_some() {
                // Nobody has gone away, they only wait.
                pointer.used = pointer.used.map(|used| used + seconds);
                continue;
            }
            let Some(reach) = input.reaches.iter().find(|r| r.hand == Hand::Source(pointer.source)) else { continue };
            pointer.used = Some(now);
            pointer.at = (pointer.at + reach.push * SPEED * seconds).clamp(Vec2::ZERO, Vec2::new(1919.0, 1079.0));
        }
        self.note.take_if(|n| now > n.1);
        self.doomed.take_if(|d| now > d.1);
    }

    /// Does what was asked for. True to leave the screen.
    pub fn press(&mut self, input: &mut Input, settings: &Settings, party: &Party, hand: Hand, press: Press, now: f32) -> bool {
        let Hand::Source(source) = hand else {
            return match press {
                Press::Menu | Press::Enter => true,
                Press::Click => self.mouse.and_then(spot).is_some_and(|spot| self.choose(input, settings, party, None, spot, now)),
                _ => false,
            };
        };
        let Some(pointer) = self.pointers.iter_mut().find(|p| p.source == source) else { return false };
        pointer.used = Some(now);
        let at = pointer.at;
        match press {
            Press::Menu => return true,
            Press::Item => stand_up(&mut input.seats, source),
            Press::Bomb => return spot(at).is_some_and(|spot| self.choose(input, settings, party, Some(source), spot, now)),
            _ => {}
        }
        false
    }

    /// `who` is `None` for the mouse, which has no slot of its own.
    fn choose(&mut self, input: &mut Input, settings: &Settings, party: &Party, who: Option<Source>, spot: Spot, now: f32) -> bool {
        match (spot, who) {
            (Spot::Done, _) => return true,
            (Spot::Bench, Some(who)) => stand_up(&mut input.seats, who),
            (Spot::Bench, None) => {}
            (Spot::BySlot, _) => self.is_swapped = true,
            (Spot::Name(slot), _) if can_have_bot(input, party, slot) => input.seats[slot] = next_bot(slot, input.seats[slot]),
            (Spot::Slot(slot), None) if is_bot(&input.seats, slot) => input.seats[slot] = next_bot(slot, input.seats[slot]),
            // Only the mouse may speak for others.
            (Spot::Name(slot), None) if input.seats[slot].is_some() => {
                self.naming = input.seats[slot].map(|source| Naming::new(source, input, settings, now));
            }
            (Spot::Slot(slot) | Spot::Name(slot), _) => match (input.seats[slot], who) {
                (Some(there), Some(who)) if there == who => {
                    if matches!(spot, Spot::Name(_)) {
                        self.naming = Some(Naming::new(who, input, settings, now));
                    } else {
                        // Too easy to do by accident, right after taking the place.
                        self.note = Some(("This is your place.  To change your name, point at \"Name\" on it.".into(), now + NOTE_SECONDS));
                    }
                }
                (Some(there), Some(who)) if !there.is_person() => {
                    stand_up(&mut input.seats, who);
                    input.seats[slot] = Some(who);
                }
                (Some(there), _) if self.is_idle(there, now) => stand_up(&mut input.seats, there),
                (Some(there), _) => self.note = Some((format!("{} is in use.", there.name()), now + NOTE_SECONDS)),
                (None, _) if party.is_host && party.seats[slot].is_some() => {
                    if self.doomed.take().is_some_and(|d| d.0 == slot) {
                        (self.removed, self.note) = (Some(slot), None);
                    } else {
                        self.doomed = Some((slot, now + NOTE_SECONDS));
                        self.note = Some(("Press again to remove everybody at that computer from the game.".into(), now + NOTE_SECONDS));
                    }
                }
                (None, Some(who)) => {
                    stand_up(&mut input.seats, who);
                    input.seats[slot] = Some(who);
                }
                (None, None) => {}
            },
        }
        false
    }

    pub fn draw(&self, canvas: &mut Canvas, atlas: &Atlas, fonts: &Fonts, input: &Input, settings: &Settings, party: &Party, now: f32) {
        let corner = canvas.corner();
        let middle = corner.x + 960.0;
        let font = &fonts.plain;
        let title = "Players";
        fonts.fancy.draw(canvas, title, middle - fonts.fancy.width(title) / 2.0, corner.y + 1046.0, WHITE);
        let hovered: Vec<(Spot, Rgba)> = self
            .pointers
            .iter()
            .filter(|p| !self.is_idle(p.source, now))
            .filter_map(|p| Some((spot(p.at)?, colour(slot_of(&input.seats, p.source)))))
            .chain(self.mouse.and_then(spot).map(|s| (s, WHITE)))
            .collect();
        let frame = |canvas: &mut Canvas, area: Rect, spot: Spot, is_dim: bool| {
            let is_on = |s: Spot| s == spot || matches!((s, spot), (Spot::Name(a), Spot::Slot(b)) if a == b);
            let edge = hovered.iter().find(|h| is_on(h.0)).map_or([0.35, 0.36, 0.5, 1.0], |h| if h.1[..3].iter().sum::<f32>() < 0.3 { WHITE } else { h.1 });
            let face = if is_dim { [0.03, 0.03, 0.06, 1.0] } else { [0.1, 0.11, 0.2, 1.0] };
            boxed(canvas, area, edge, face);
        };
        let own_names = input.names();
        for slot in 0..MAX_PLAYERS {
            let area = card(slot);
            let area = Rect::from_corners(area.min + corner, area.max + corner);
            let remote = party.seats[slot].as_deref().filter(|_| party.is_host && input.seats[slot].is_none());
            let (who, is_idle) = match (input.seats[slot], remote) {
                (Some(Source::Bot(..)), _) => ("Computer".into(), false),
                (Some(source), _) => (source.name(), self.is_idle(source, now)),
                (None, Some(remote)) => (format!("Other computer ({remote})"), false),
                (None, None) => ("Free".into(), false),
            };
            let is_free = input.seats[slot].is_none() && remote.is_none();
            frame(canvas, area, Spot::Slot(slot), is_free);
            let light = if is_free { 0.35 } else { 1.0 };
            canvas.fill(area.min.x + 4.0, area.max.y - 62.0, CARD.x - 8.0, 58.0, fade(METER_COLOURS[slot], light));
            let is_here = input.seats[slot].is_some();
            let name = call(slot, if is_here { &own_names[slot] } else if remote.is_some() { &party.names[slot] } else { &input.slot_names[slot] });
            let middle_of_head = area.max.y - 33.0;
            let label = match input.seats[slot] {
                _ if can_have_bot(input, party, slot) => Some("Bot"),
                Some(_) => Some("Name"),
                None => None,
            };
            let scale = font.fit(&name, if label.is_some() { 238.0 } else { 380.0 }, 0.52);
            font.draw_scaled(canvas, &name, area.min.x + 20.0, middle_of_head + font.cap * scale / 2.0, scale, fade(WHITE, light.max(0.6)));
            if let Some(label) = label {
                let is_on = hovered.iter().any(|h| h.0 == Spot::Name(slot));
                let button = button(slot);
                let button = Rect::from_corners(button.min + corner, button.max + corner);
                let (edge, face, ink) = if is_on { ([0.0, 0.0, 0.0, 1.0], WHITE, [0.0, 0.0, 0.0, 1.0]) } else { ([0.8, 0.8, 0.86, 1.0], [0.07, 0.07, 0.13, 1.0], WHITE) };
                boxed(canvas, button, edge, face);
                if label == "Name" {
                    let pencil = crate::canvas::Region { picture: Picture::Pencil, rect: None };
                    canvas.draw(pencil, button.min.x + 12.0, button.center().y - 14.0, 28.0, 28.0, ink);
                } else {
                    // A plus, or an arrow to the next kind.
                    let middle = Vec2::new(button.min.x + 26.0, button.center().y);
                    if is_here {
                        let plain = crate::canvas::Region { picture: Picture::Plain, rect: None };
                        for (turn, side) in [(45.0, 4.5), (-45.0, -4.5)] {
                            canvas.draw_turned(plain, middle.x - 9.0, middle.y - 2.5 - side, 18.0, 5.0, turn, ink);
                        }
                    } else {
                        canvas.fill(middle.x - 11.0, middle.y - 2.5, 22.0, 5.0, ink);
                        canvas.fill(middle.x - 2.5, middle.y - 11.0, 5.0, 22.0, ink);
                    }
                }
                font.draw_scaled(canvas, label, button.min.x + 48.0, button.center().y + font.cap * 0.42 / 2.0, 0.42, ink);
            }
            let person = Vec2::new(area.min.x + 14.0, area.min.y + 64.0);
            if is_free {
                // As a shadow, so that everybody sees who is still to be had.
                draw_person(canvas, atlas, Look::posing(slot), person, Vec2::splat(180.0));
                canvas.fill(person.x, person.y, 180.0, 180.0, [0.03, 0.03, 0.06, 0.6]);
            } else {
                draw_person(canvas, atlas, Look::posing(slot), person, Vec2::splat(180.0));
            }
            draw_start(canvas, Rect::new(area.min.x + 206.0, area.min.y + 74.0, area.max.x - 18.0, area.max.y - 76.0), input, settings, party, slot);
            let grey = [0.62, 0.62, 0.66, 1.0];
            font.draw_scaled(canvas, &who, area.min.x + 20.0, area.min.y + 42.0, 0.44, if is_free { grey } else { WHITE });
            if is_idle {
                let text = "idle";
                font.draw_scaled(canvas, text, area.max.x - 20.0 - font.width(text) * 0.44, area.min.y + 42.0, 0.44, grey);
            }
        }

        let area = |r: Rect| Rect::from_corners(r.min + corner, r.max + corner);
        let choice = area(by_slot());
        let tick = Rect::from_corners(choice.min + 11.0, choice.min + Vec2::new(47.0, 47.0));
        frame(canvas, choice, Spot::BySlot, true);
        boxed(canvas, tick, [0.8, 0.8, 0.86, 1.0], [0.0, 0.0, 0.0, 1.0]);
        if input.by_slot {
            // Two strokes of a tick.
            for (from, to) in [(Vec2::new(8.0, 18.0), Vec2::new(15.0, 10.0)), (Vec2::new(14.0, 10.0), Vec2::new(28.0, 27.0))] {
                let (way, middle) = (to - from, tick.min + (from + to) / 2.0);
                let size = Vec2::new(way.length() + 3.0, 5.0);
                let plain = crate::canvas::Region { picture: Picture::Plain, rect: None };
                canvas.draw_turned(plain, middle.x - size.x / 2.0, middle.y - size.y / 2.0, size.x, size.y, way.to_angle().to_degrees(), WHITE);
            }
        }
        font.draw_scaled(canvas, "Names follow player numbers", tick.max.x + 14.0, choice.center().y + font.cap * 0.44 / 2.0, 0.44, WHITE);

        let (rest, out) = (area(bench()), area(done()));
        frame(canvas, rest, Spot::Bench, true);
        font.draw_scaled(canvas, "Not Playing", rest.min.x + 20.0, rest.max.y - 20.0, 0.5, WHITE);
        let idlers: Vec<String> = input.known().filter(|s| slot_of(&input.seats, *s).is_none()).map(Source::name).collect();
        let idlers = idlers.join(",  ");
        font.draw_scaled(canvas, &idlers, rest.min.x + 20.0, rest.min.y + 48.0, font.fit(&idlers, rest.width() - 40.0, 0.42), [0.75, 0.75, 0.8, 1.0]);
        frame(canvas, out, Spot::Done, false);
        font.draw_scaled(canvas, "Done", out.center().x - font.width("Done") * 0.4, out.center().y + font.cap * 0.4, 0.8, WHITE);

        let help = match &self.note {
            Some((note, _)) => note.as_str(),
            None if party.is_guest => "The host decides who gets which character.",
            None if input.known().next().is_none() => "Press any button of a controller, or a key such as W, A, S or D.",
            None => "Bomb button: take a place, press \"Name\" on yours, press \"Bot\" on a free one, or free that of an idle device.  Item button: leave.",
        };
        font.draw_scaled(canvas, help, middle - font.width(help) * 0.22, corner.y + 60.0, 0.44, WHITE);

        if let Some(naming) = &self.naming {
            return naming.draw(canvas, fonts, input, settings);
        }

        // Idle ones first, so that the others are on top.
        let mut pointers: Vec<&Pointer> = self.pointers.iter().collect();
        pointers.sort_by(|a, b| a.used.unwrap_or(f32::MIN).total_cmp(&b.used.unwrap_or(f32::MIN)));
        for p in pointers {
            let strength = if self.is_idle(p.source, now) { 0.4 } else { 1.0 };
            draw_hand(canvas, font, corner + p.at, Points::Up, colour(slot_of(&input.seats, p.source)), &p.source.name(), strength);
        }
    }
}

/// Only the host of a game has bots, or whoever plays without others.
fn can_have_bot(input: &Input, party: &Party, slot: usize) -> bool {
    let is_free = input.seats[slot].is_none() && !(party.is_host && party.seats[slot].is_some());
    !party.is_guest && (is_free || is_bot(&input.seats, slot))
}

/// From nobody through all of them back to nobody.
fn next_bot(slot: usize, now: Option<Source>) -> Option<Source> {
    let next = match now {
        Some(Source::Bot(_, skill)) => skill as usize + 1,
        _ => 0,
    };
    Skill::ALL.get(next).map(|skill| Source::Bot(slot, *skill))
}

fn fade(colour: Rgba, strength: f32) -> Rgba {
    [colour[0], colour[1], colour[2], colour[3] * strength]
}

/// That of a player, or grey for somebody without a slot.
pub fn colour(slot: Option<usize>) -> Rgba {
    slot.map_or([0.7, 0.7, 0.7, 1.0], |s| METER_COLOURS[s])
}

pub fn boxed(canvas: &mut Canvas, area: Rect, edge: Rgba, face: Rgba) {
    let size = area.size();
    canvas.fill(area.min.x, area.min.y, size.x, size.y, edge);
    canvas.fill(area.min.x + 4.0, area.min.y + 4.0, size.x - 8.0, size.y - 8.0, face);
}

/// A small board that shows where this player starts, if everybody who is there plays.
fn draw_start(canvas: &mut Canvas, area: Rect, input: &Input, settings: &Settings, party: &Party, slot: usize) {
    let plays = |i: usize| i == slot || input.seats[i].is_some() || (party.is_host && party.seats[i].is_some());
    let slots: Vec<usize> = (0..MAX_PLAYERS).filter(|i| plays(*i)).collect();
    // One alone will not play, so there is always somebody else.
    let (width, height) = settings.board(slots.len().max(2));
    let starts = spawns(width, height, slots.len().min(most_players(width, height)));
    let tile = (area.size() / Vec2::new(width as f32, height as f32)).min_element();
    let size = Vec2::new(width as f32, height as f32) * tile;
    let corner = area.center() - size / 2.0;
    canvas.fill(corner.x - 4.0, corner.y - 4.0, size.x + 8.0, size.y + 8.0, [0.4, 0.42, 0.55, 1.0]);
    canvas.fill(corner.x, corner.y, size.x, size.y, [0.16, 0.17, 0.24, 1.0]);
    // On large boards they would only be noise.
    if tile >= 5.0 {
        for (x, y) in (1..width).step_by(2).flat_map(|x| (1..height).step_by(2).map(move |y| (x, y))) {
            canvas.fill(corner.x + x as f32 * tile, corner.y + y as f32 * tile, tile, tile, [0.3, 0.32, 0.42, 1.0]);
        }
    }
    for (other, start) in slots.iter().zip(starts) {
        let at = corner + (Vec2::new(start.x as f32, start.y as f32) + 0.5) * tile;
        let is_this = *other == slot;
        let side = if is_this { (tile * 1.5).max(22.0) } else { (tile * 0.8).max(8.0) };
        // Not over the edge of the board.
        let low = (at - side / 2.0).clamp(corner - 4.0, corner + size + 4.0 - side);
        if is_this {
            canvas.fill(low.x - 3.0, low.y - 3.0, side + 6.0, side + 6.0, WHITE);
        }
        canvas.fill(low.x, low.y, side, side, if is_this { METER_COLOURS[*other] } else { fade(METER_COLOURS[*other], 0.45) });
    }
}

// --- The hand ------------------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq)]
pub enum Points {
    /// And a little to the left, like the pointer of a mouse. The name is below.
    Up,
    /// At a line of a menu. The name is on the left.
    Right,
}

const HAND: f32 = 88.0;
/// The tip of the finger, from the middle of the picture, in parts of its size.
const TIP: Vec2 = Vec2::new(-0.11, 0.44);

/// A hand whose finger ends at `tip`, with a name beside it if there is one.
pub fn draw_hand(canvas: &mut Canvas, font: &Font, tip: Vec2, points: Points, colour: Rgba, name: &str, strength: f32) {
    let turn: f32 = if points == Points::Up { 14.0 } else { -90.0 };
    let middle = tip - Vec2::from_angle(turn.to_radians()).rotate(TIP) * HAND;
    let at = middle - HAND / 2.0;
    let whole = |picture| crate::canvas::Region { picture, rect: None };
    canvas.draw_turned(whole(Picture::HandEdge), at.x, at.y, HAND, HAND, turn, fade(WHITE, strength));
    canvas.draw_turned(whole(Picture::Hand), at.x, at.y, HAND, HAND, turn, fade(colour, strength));
    if name.is_empty() {
        return;
    }
    let (width, scale) = (font.width(name) * 0.42, 0.42);
    let (left, top) = match points {
        Points::Up => (middle.x - width / 2.0 + 6.0, middle.y - HAND * 0.52),
        Points::Right => ((middle.x - HAND * 0.6 - width).max(14.0), middle.y + font.cap * scale / 2.0),
    };
    let height = font.cap * scale;
    canvas.fill(left - 12.0, top - height - 12.0, width + 24.0, height + 24.0, [0.0, 0.0, 0.0, 0.72 * strength]);
    canvas.fill(left - 12.0, top - height - 16.0, width + 24.0, 5.0, fade(colour, strength));
    font.draw_scaled(canvas, name, left, top, scale, fade(WHITE, strength));
}

/// How far a point is outside a rounded bar.
fn bar(p: Vec2, a: Vec2, b: Vec2, radius: f32) -> f32 {
    let along = ((p - a).dot(b - a) / (b - a).length_squared().max(1e-6)).clamp(0.0, 1.0);
    p.distance(a + (b - a) * along) - radius
}

/// Draws the hand, as nobody else has: once for the outline and once for what is inside. And a pencil, and a disc.
pub fn pictures() -> [Image; 4] {
    const SIZE: usize = 128;
    let v = Vec2::new;
    // Seen from the back, the finger up, with the other fingers folded and the thumb to the left.
    // Counted from the top left, in 128 parts.
    let finger = |p: Vec2| bar(p, v(50.0, 17.0), v(50.0, 72.0), 9.5);
    let folded = |p: Vec2, i: usize| {
        let x = 67.0 + 15.5 * i as f32;
        let top = [52.0, 55.0, 61.0][i];
        bar(p, v(x, top), v(x, 78.0), 8.5)
    };
    let palm = |p: Vec2| bar(p, v(60.0, 88.0), v(80.0, 88.0), 21.0).min(bar(p, v(66.0, 98.0), v(76.0, 98.0), 20.0));
    let thumb = |p: Vec2| bar(p, v(27.0, 70.0), v(50.0, 94.0), 8.5);
    let shape = |p: Vec2| {
        let fingers = (0..3).map(|i| folded(p, i)).fold(finger(p), f32::min);
        fingers.min(palm(p)).min(thumb(p))
    };
    // Lines between the fingers.
    let lines = |p: Vec2| {
        (0..3).map(|i| bar(p, v(59.2 + 15.5 * i as f32, 58.0 + 3.0 * i as f32), v(59.2 + 15.5 * i as f32, 77.0), 1.3)).fold(f32::MAX, f32::min)
    };
    let draw = |cover: &dyn Fn(Vec2) -> (f32, f32)| {
        let mut data = Vec::with_capacity(SIZE * SIZE * 4);
        for y in 0..SIZE {
            for x in 0..SIZE {
                let (light, alpha) = cover(v(x as f32 + 0.5, y as f32 + 0.5));
                let light = (light.clamp(0.0, 1.0) * 255.0) as u8;
                data.extend([light, light, light, (alpha.clamp(0.0, 1.0) * 255.0) as u8]);
            }
        }
        let size = Extent3d { width: SIZE as u32, height: SIZE as u32, depth_or_array_layers: 1 };
        let mut image = Image::new(size, TextureDimension::D2, data, TextureFormat::Rgba8Unorm, RenderAssetUsages::RENDER_WORLD);
        image.sampler = ImageSampler::linear();
        image
    };
    let edge = draw(&|p| (1.0, 5.0 - shape(p)));
    let inside = draw(&|p| (0.45 + 0.55 * (lines(p) + 0.5).clamp(0.0, 1.0), 0.5 - shape(p)));
    // From its tip at the bottom left to the rubber, with gaps between the parts.
    let pencil = draw(&|p| {
        let way = v(1.0, -1.0).normalize();
        let (along, across) = ((p - v(10.0, 118.0)).dot(way), (p - v(10.0, 118.0)).perp_dot(way).abs());
        let part = |from: f32, to: f32| (from - along).max(along - to).max(across - 17.0);
        let tip = (along - 33.0).max((across - along * 0.5) * 0.9);
        (1.0, 0.5 - tip.min(part(39.0, 112.0)).min(part(118.0, 138.0)))
    });
    // Its edge is soft, as it is always drawn much smaller.
    let disc = draw(&|p| (1.0, (64.0 - p.distance(v(64.0, 64.0))) / 5.0));
    [edge, inside, pencil, disc]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::players::{Keys, sit_down};

    const PAD: Source = Source::Pad(0);
    const WASD: Source = Source::Keys(Keys::Wasd);

    fn two() -> (Input, Roster) {
        let mut input = Input::default();
        input.keys.push(Keys::Wasd);
        input.connected[0] = true;
        sit_down(&mut input.seats, &[false; 8], WASD);
        sit_down(&mut input.seats, &[false; 8], PAD);
        let mut roster = Roster::default();
        roster.update(&input, 0.0, 0.0);
        (input, roster)
    }
    fn go(roster: &mut Roster, source: Source, to: Vec2) {
        roster.pointers.iter_mut().find(|p| p.source == source).unwrap().at = to;
    }

    #[test]
    fn nothing_overlaps_or_sticks_out() {
        let all: Vec<Rect> = (0..MAX_PLAYERS).map(card).chain([bench(), done(), by_slot()]).collect();
        assert!((0..MAX_PLAYERS).all(|i| card(i).union(button(i)) == card(i)));
        for (i, a) in all.iter().enumerate() {
            assert!(a.min.min_element() >= 0.0 && a.max.x <= 1920.0 && a.max.y <= 1080.0, "{a:?}");
            assert!(all[..i].iter().all(|b| a.intersect(*b).is_empty()), "{i}");
        }
    }

    #[test]
    fn devices_choose_for_themselves() {
        let (mut input, mut roster) = two();
        let party = Party::default();
        let press = |input: &mut Input, roster: &mut Roster, source, what, now| roster.press(input, &Settings::default(), &party, Hand::Source(source), what, now);
        go(&mut roster, PAD, card(5).center());
        assert!(!press(&mut input, &mut roster, PAD, Press::Bomb, 1.0));
        assert_eq!((input.seats[1], input.seats[5]), (None, Some(PAD)));
        // Somebody who is there cannot be sent away. Somebody idle can.
        go(&mut roster, WASD, card(5).center());
        press(&mut input, &mut roster, WASD, Press::Bomb, 2.0);
        assert_eq!(input.seats[5], Some(PAD));
        assert!(roster.note.is_some());
        press(&mut input, &mut roster, WASD, Press::Bomb, 2.0 + PATIENCE);
        assert_eq!((input.seats[5], input.seats[0]), (None, Some(WASD)));
        press(&mut input, &mut roster, WASD, Press::Bomb, 7.0);
        assert_eq!((input.seats[5], input.seats[0]), (Some(WASD), None));
        press(&mut input, &mut roster, WASD, Press::Item, 7.0);
        assert_eq!(input.seated(), 0);
        go(&mut roster, PAD, done().center());
        assert!(press(&mut input, &mut roster, PAD, Press::Bomb, 8.0));
    }

    #[test]
    fn only_the_button_leads_to_a_name() {
        let (mut input, mut roster) = two();
        let mut press = |roster: &mut Roster, at: Vec2| {
            go(roster, PAD, at);
            roster.press(&mut input, &Settings::default(), &Party::default(), Hand::Source(PAD), Press::Bomb, 1.0);
            roster.naming.take().map(|n| n.source)
        };
        let beside = Vec2::new(card(1).min.x + 30.0, button(1).center().y);
        assert_eq!([card(1).center(), beside].map(|at| press(&mut roster, at)), [None, None]);
        assert_eq!(press(&mut roster, button(1).center()), Some(PAD));
        // Not for others.
        assert_eq!(press(&mut roster, button(0).center()), None);
        assert!(!roster.is_swapped);
        assert_eq!(press(&mut roster, by_slot().center()), None);
        assert!(roster.is_swapped);
        assert_eq!(input.seats[1], Some(PAD));
    }

    #[test]
    fn free_places_can_have_bots() {
        let (mut input, mut roster) = two();
        let mut press = |input: &mut Input, party: &Party, hand: Hand, at: Vec2| {
            go(&mut roster, PAD, at);
            roster.point(at, input, &Settings::default());
            roster.press(input, &Settings::default(), party, hand, if hand == Hand::Desk { Press::Click } else { Press::Bomb }, 9.0);
            input.seats[4]
        };
        let (pad, alone) = (Hand::Source(PAD), Party::default());
        let kinds = [0; 4].map(|_| press(&mut input, &alone, pad, button(4).center()));
        assert_eq!(kinds, [Some(Skill::Easy), Some(Skill::Medium), Some(Skill::Hard), None].map(|s| s.map(|s| Source::Bot(4, s))));
        // The mouse can press anywhere on it.
        press(&mut input, &alone, Hand::Desk, button(4).center());
        assert_eq!(press(&mut input, &alone, Hand::Desk, card(4).center()), Some(Source::Bot(4, Skill::Medium)));
        assert_eq!(input.names()[4].to_string(), "Medium bot");
        // Whoever wants the place gets it.
        assert_eq!(press(&mut input, &alone, pad, card(4).center()), Some(PAD));
        assert_eq!(input.seats[1], None);
        // Guests have no say in it.
        input.seats[4] = None;
        press(&mut input, &Party { is_guest: true, ..default() }, Hand::Desk, button(4).center());
        assert_eq!(input.seats[4], None);
    }

    #[test]
    fn removing_somebody_takes_two_presses() {
        let (mut input, mut roster) = two();
        let mut party = Party { is_host: true, ..default() };
        (party.seats[4], party.seats[5]) = (Some("50 ms".into()), Some("60 ms".into()));
        let mut press = |roster: &mut Roster, slot: usize, now| {
            go(roster, PAD, card(slot).center());
            roster.update(&input, now, 0.0);
            roster.press(&mut input, &Settings::default(), &party, Hand::Source(PAD), Press::Bomb, now);
            roster.removed.take()
        };
        assert_eq!(press(&mut roster, 4, 1.0), None);
        assert_eq!(press(&mut roster, 5, 1.5), None, "that is somebody else");
        assert_eq!(press(&mut roster, 5, 1.5 + NOTE_SECONDS * 2.0), None, "too long ago");
        assert_eq!(press(&mut roster, 5, 2.5 + NOTE_SECONDS * 2.0), Some(5));
        assert_eq!(press(&mut roster, 5, 3.0 + NOTE_SECONDS * 2.0), None);
        assert_eq!(input.seats[1], Some(PAD), "nobody has moved");
    }

    #[test]
    fn only_the_owner_moves_a_pointer() {
        let (mut input, mut roster) = two();
        let before: Vec<Vec2> = roster.pointers.iter().map(|p| p.at).collect();
        input.reaches.push(crate::input::Reach { hand: Hand::Source(PAD), push: Vec2::X, bomb: false, item: false });
        roster.update(&input, 1.0, 0.1);
        for (pointer, before) in roster.pointers.iter().zip(before) {
            assert_eq!(pointer.at - before, if pointer.source == PAD { Vec2::X * SPEED * 0.1 } else { Vec2::ZERO });
        }
        // Unplugged.
        input.connected[0] = false;
        roster.update(&input, 1.0, 0.1);
        assert_eq!(roster.pointers.len(), 1);
    }

    #[test]
    fn the_mouse_frees_places_too() {
        let (mut input, mut roster) = two();
        roster.point(card(1).center(), &input, &Settings::default());
        assert!(!roster.press(&mut input, &Settings::default(), &Party::default(), Hand::Desk, Press::Click, 9.0));
        assert_eq!(input.seats[1], None);
        roster.point(done().center(), &input, &Settings::default());
        assert!(roster.press(&mut input, &Settings::default(), &Party::default(), Hand::Desk, Press::Click, 9.0));
    }
}
