//! What everybody has, at the top of the screen: a card for each player and nothing in between, so that the
//! scenery can be seen behind it.

use crate::{
    canvas::{Atlas, Canvas, Fonts, Rgba, WHITE, rgb},
    classic::{BAR, item_frame},
    online::{Latency, Party},
    round::Round,
    settings::{Scores, Settings},
    ui::{WARN, quality, write},
    weapons::{Gauge, draw_chambers},
};
use bevy::prelude::*;
use boomboom_rules::{Item, ItemKind, MAX_PLAYERS, NpcKind, Player, World as Rules};

/// The colours of the players, all of them light enough to be read on a dark card.
pub const COLOURS: [Rgba; MAX_PLAYERS] = [
    rgb(74, 128, 255),
    // Their clothes are black.
    rgb(196, 200, 212),
    rgb(56, 206, 84),
    rgb(240, 76, 58),
    rgb(244, 208, 40),
    rgb(176, 96, 250),
    rgb(30, 212, 222),
    rgb(255, 128, 196),
];

/// Behind everything that is to be read.
const CARD: Rgba = [0.02, 0.02, 0.05, 0.60];
/// Places on a card where something can be.
const HOLLOW: Rgba = [1.0, 1.0, 1.0, 0.13];
const PALE: Rgba = [0.93, 0.94, 0.97, 1.0];
const DIM: Rgba = [0.66, 0.68, 0.76, 1.0];
/// How large latencies are.
const FAR: f32 = 0.34;
/// The number of uses that are left.
const USES: Rgba = rgb(255, 225, 120);

const HEIGHT: f32 = 58.0;
const ROUND: f32 = 12.0;
/// Between two cards, and around what is on them.
const GAP: f32 = 12.0;
const INSIDE: f32 = 9.0;
/// Cards don't get wider than this, however much room there is.
const WIDEST: f32 = 400.0;
const WINS: f32 = 46.0;
/// Cards narrower than this leave less room around the number, for the sake of the name.
const NARROW: f32 = 260.0;
const TIES: f32 = 76.0;
const HAND: f32 = 42.0;
const METER: f32 = 12.0;
/// The picture of what werewolves can do.
const DASH: usize = 30;

/// Where the cards are, from left to right, and the one for the ties.
struct Places {
    cards: Vec<Rect>,
    ties: Option<Rect>,
}

impl Places {
    fn new(canvas: Vec2, players: usize, has_scores: bool) -> Self {
        let ties = if has_scores { TIES + GAP } else { 0.0 };
        let room = canvas.x - 2.0 * GAP - ties + GAP;
        // Whole numbers, or the parts of a card would not fit together.
        let wide = (room / players as f32 - GAP).min(WIDEST).floor();
        let all = players as f32 * (wide + GAP) - GAP + ties;
        let left = ((canvas.x - all) / 2.0).round();
        let low = (canvas.y - BAR + (BAR - HEIGHT) / 2.0).round();
        let card = |x: f32, wide: f32| Rect::new(x, low, x + wide, low + HEIGHT);
        Places {
            cards: (0..players).map(|i| card(left + i as f32 * (wide + GAP), wide)).collect(),
            ties: has_scores.then(|| card(left + all - TIES, TIES)),
        }
    }
}

/// `party` is empty without other computers. `light` is how bright everything is, as the dark
/// has to stay dark.
#[allow(clippy::too_many_arguments)]
pub fn draw(canvas: &mut Canvas, atlas: &Atlas, fonts: &Fonts, round: &Round, rules: &Rules, settings: &Settings, session: &Scores, party: &Party, light: f32) {
    let font = &fonts.plain;
    // Those who only wait are there as well. If somebody has left, the next one may have their slot already.
    let is_waiting = |slot: usize| party.waiting.iter().any(|w| w.0 == slot);
    let mut cards: Vec<(usize, Option<(usize, &Player)>)> = vec![];
    for (i, player) in rules.players.iter().enumerate().take(rules.people()) {
        cards.extend(round.slot(i).filter(|slot| !(player.is_gone && is_waiting(*slot))).map(|slot| (slot, Some((i, player)))));
    }
    cards.extend(party.waiting.iter().map(|w| (w.0, None)));
    cards.sort_by_key(|c| c.0);
    let places = Places::new(canvas.size, cards.len(), settings.show_scores);
    let lit = |[r, g, b, a]: Rgba, part: f32| [r * light, g * light, b * light, a * part];
    for ((slot, player), card) in cards.into_iter().zip(&places.cards) {
        let colour = COLOURS[slot];
        // Without anything that only somebody has who plays.
        let is_lost = party.latencies[slot] == Latency::Lost && !round.is_settled;
        let message = match player {
            None => Some("Waiting for the next round"),
            Some((_, player)) if player.is_gone => Some("Has left the game"),
            Some(_) if is_lost => Some("Connection lost, waiting ..."),
            Some(_) => None,
        };
        let (i, player) = match player.filter(|(_, p)| !p.is_gone) {
            Some(there) => there,
            None => {
                canvas.fill_round(*card, ROUND, CARD);
                let name = party.waiting.iter().find(|w| w.0 == slot && player.is_none()).map_or_else(|| round.name(slot), |w| w.1.clone());
                let (left, wide) = (card.min.x + INSIDE + 5.0, card.width() - 2.0 * INSIDE - 10.0);
                let part = if player.is_none() { 0.8 } else { 0.45 };
                write(canvas, font, &name, left, wide, card.max.y - 17.0, 0.0, 0.42, lit(colour, part));
                write(canvas, font, message.unwrap_or_default(), left, wide, card.min.y + 17.0, 0.0, 0.36, lit(PALE, part));
                continue;
            }
        };
        // Those who are out step back.
        let part: f32 = if player.is_alive() { 1.0 } else { 0.45 };
        canvas.fill_round(*card, ROUND, CARD);

        let (wins_room, inside) = if card.width() < NARROW { (34.0, 6.0) } else { (WINS, INSIDE) };
        let (mut left, mut right) = (card.min.x + inside + 3.0, card.max.x - inside - 3.0);
        let middle = card.center().y;
        if settings.show_scores {
            let wins = round.wins(session, slot).to_string();
            let scale = font.fit(&wins, wins_room - 6.0, 0.86);
            let x = left + (wins_room - 8.0 - font.width(&wins) * scale) / 2.0;
            font.draw_scaled(canvas, &wins, x, middle + font.cap * scale / 2.0, scale, lit(colour, part.max(0.7)));
            left += wins_room;
        }
        // What people at other computers have is a secret, so there is no place for it either.
        if let Some(item) = round.hand(i).filter(|_| settings.show_items) {
            right = card.max.x - (HEIGHT - HAND) / 2.0;
            let place = Rect::new(right - HAND, middle - HAND / 2.0, right, middle + HAND / 2.0);
            canvas.fill_round(place, 8.0, lit(HOLLOW, 1.0));
            if player.is_werewolf() && player.is_alive() {
                draw_picture(canvas, atlas, DASH, place, lit(WHITE, 1.0));
                // Covered until it can be used again, less and less.
                cover(canvas, place, player.dash_pause(rules.now));
            } else {
                draw_item(canvas, atlas, fonts, item, place, light);
                match Gauge::of(player, rules.now) {
                    Gauge::Charging(share) if item.kind.is_relic() => cover(canvas, place, 1.0 - share),
                    Gauge::Shots(left) if item.kind.is_relic() => draw_chambers(canvas, Vec2::new(place.center().x, place.min.y - 3.0), HAND, left, light),
                    _ => {}
                }
            }
            right -= HAND + inside;
        }

        // --- Name and health ---
        let wide = (right - left).floor();
        let row = card.max.y - 17.0;
        // How far away they are, at the end of the same line.
        let latency = if round.is_settled || is_lost { Latency::None } else { party.latencies[slot] };
        let far = latency.text();
        let far_wide = font.width(&far) * FAR;
        if !far.is_empty() {
            let ink = match latency {
                Latency::Known(ping) => quality(ping as f64 / 10_000.0),
                _ => DIM,
            };
            font.draw_scaled(canvas, &far, right - far_wide, row + font.cap * FAR / 2.0, FAR, lit(ink, part));
        }
        let name = round.name(slot);
        let scale = font.fit(&name, if far.is_empty() { wide } else { wide - far_wide - 10.0 }, 0.42);
        font.draw_scaled(canvas, &name, left, row + font.cap * scale / 2.0, scale, lit(PALE, part));
        let low = card.min.y + 10.0;
        if let Some(message) = message {
            // Instead of how they are, as nobody plays them at the moment.
            write(canvas, font, message, left, wide, low + METER / 2.0, 0.0, 0.36, lit(WARN, 1.0));
            continue;
        }
        let meter = Rect::new(left, low, left + wide, low + METER);
        canvas.fill_round(meter, METER / 2.0, lit(HOLLOW, 1.0));
        if player.health > 0 {
            let part = (player.health as f32 / full_health(player) as f32).min(1.0);
            // Never shorter than it is high, so that it stays round.
            let long = (wide * part).max(METER).round();
            canvas.fill_round(Rect { max: Vec2::new(left + long, meter.max.y), ..meter }, METER / 2.0, lit(colour, 1.0));
        }
    }
    if let Some(card) = places.ties {
        canvas.fill_round(card, ROUND, CARD);
        let mut centred = |text: &str, middle: f32, scale: f32, colour: Rgba| {
            let scale = font.fit(text, TIES - 14.0, scale);
            font.draw_scaled(canvas, text, card.center().x - font.width(text) * scale / 2.0, middle + font.cap * scale / 2.0, scale, lit(colour, 1.0));
        };
        centred("Ties", card.max.y - 16.0, 0.34, [0.66, 0.68, 0.76, 1.0]);
        centred(&session.ties.to_string(), card.min.y + 20.0, 0.56, PALE);
    }
}

/// Zombies have less.
pub fn full_health(player: &Player) -> i32 {
    if player.undead.is_some() { NpcKind::Zombie.health() } else { player.max_health }
}

fn draw_picture(canvas: &mut Canvas, atlas: &Atlas, frame: usize, place: Rect, colour: Rgba) {
    // The pictures have an empty edge, a tenth of their size.
    let area = Rect::from_center_size(place.center(), place.size() / 0.8 * 0.96);
    canvas.draw(atlas.frame("Items", frame), area.min.x, area.min.y, area.width(), area.height(), colour);
}

/// From the top down, as much of a picture as it takes until something can be used again.
fn cover(canvas: &mut Canvas, place: Rect, share: f32) {
    let inner = place.inflate(-1.0);
    canvas.fill(inner.min.x, inner.max.y - inner.height() * share, inner.width(), inner.height() * share, [0.0, 0.0, 0.0, 0.72]);
}

/// An empty hand is a hollow, so that nothing moves when there is something in it.
fn draw_item(canvas: &mut Canvas, atlas: &Atlas, fonts: &Fonts, item: Item, place: Rect, light: f32) {
    if item.kind == ItemKind::None {
        return;
    }
    let lit = |[r, g, b, a]: Rgba| [r * light, g * light, b * light, a];
    draw_picture(canvas, atlas, item_frame(item.kind), place, lit(WHITE));
    // How often it can still be used, if it could be more than once.
    if item.kind.starting_charges() > 1 {
        let (font, left) = (&fonts.plain, item.charges.to_string());
        let size = Vec2::new(font.width(&left) * 0.36 + 8.0, 18.0);
        let badge = Rect::from_corners(Vec2::new(place.max.x + 3.0, place.min.y - 3.0), Vec2::new((place.max.x + 3.0 - size.x).floor(), place.min.y - 3.0 + size.y));
        canvas.fill_round(badge, 6.0, [0.0, 0.0, 0.0, 0.85]);
        font.draw_scaled(canvas, &left, badge.min.x + 4.0, badge.center().y + font.cap * 0.18, 0.36, lit(USES));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cards_fit_side_by_side() {
        for size in [Vec2::new(1920.0, 1080.0), Vec2::new(2560.0, 1080.0), Vec2::new(1920.0, 2160.0)] {
            for players in 2..=MAX_PLAYERS {
                for has_scores in [true, false] {
                    let places = Places::new(size, players, has_scores);
                    let all: Vec<Rect> = places.cards.iter().copied().chain(places.ties).collect();
                    assert!(all.windows(2).all(|w| w[1].min.x - w[0].max.x >= GAP - 0.01));
                    let (left, right) = (all[0].min.x, size.x - all[all.len() - 1].max.x);
                    assert!((left - right).abs() <= 1.0 && left >= GAP - 1.0, "{players}: {left} {right}");
                    assert!(all.iter().all(|r| r.min.y >= size.y - BAR && r.max.y <= size.y && r.min == r.min.round()));
                    // Room for a name and a meter that says something, beside the score and the hand.
                    assert!(places.cards.iter().all(|c| c.width() - WINS - HAND - 4.0 * INSIDE > 80.0), "{players}");
                }
            }
        }
    }
}
