//! Messages above players who pick something up, so that newcomers learn what the items are.

use crate::{
    canvas::{Canvas, Fonts, Rgba},
    classic::BAR,
    eye::Eye,
    marks::Above,
    menu::describe,
    round::Round,
    scene::Stage,
    settings::Settings,
};
use bevy::prelude::*;
use boomboom_rules::{Event, ItemKind, Player};

/// Seconds that a message lasts, and how many of them it spends fading.
const LIFE: f32 = 1.7;
const FADES: f32 = 0.5;
/// The same for special weapons, which say what they do.
const LONG_LIFE: f32 = 5.0;
/// How far it floats up, in the units of the canvas.
const RISES: f32 = 58.0;
const SIZE: f32 = 0.44;
const LINE: f32 = 32.0;
/// Of the top of somebody's head in the 3D look.
const HEAD: f32 = 1.05;

struct Message {
    /// Where the player was, in tiles.
    spot: Vec2,
    name: &'static str,
    /// What a lasting improvement adds up to by now.
    total: String,
    age: f32,
    life: f32,
    /// How far newer ones below have pushed it up.
    pushed: f32,
}

#[derive(Resource, Default)]
pub struct Messages {
    list: Vec<Message>,
    round: u32,
}

/// What somebody has now, for everything that stays with them until the end of the round, or what a special weapon does.
fn total(kind: ItemKind, player: &Player) -> String {
    match kind {
        ItemKind::Bomb => format!("{} Bombs", player.max_bombs),
        // The tile of the bomb counts as well.
        ItemKind::Power => format!("Range {}", player.power - 1),
        ItemKind::Rollerskates => format!("Speed +{}", player.speed_ups),
        ItemKind::Foot => format!("Strength {}", player.kick),
        ItemKind::HandCannon => "Fires balls that explode".into(),
        ItemKind::StormHammer => "Breaks blocks and strikes enemies around you".into(),
        ItemKind::Revolver => "Six quick shots straight ahead".into(),
        ItemKind::Boomerang => "Flies through enemies and back".into(),
        ItemKind::BubbleBlaster => "Catches enemies.  Touch the bubbles".into(),
        ItemKind::RailGun => "Shoots through everything but walls".into(),
        ItemKind::Trident => "Sweeps enemies away with a wave".into(),
        ItemKind::Grapnel => "Pulls you to walls, and enemies to you".into(),
        ItemKind::MagicWand => "Turns the nearest enemy into a rabbit".into(),
        _ => String::new(),
    }
}

/// Goes after the round.
pub fn follow(round: Res<Round>, settings: Res<Settings>, time: Res<Time<Real>>, mut messages: ResMut<Messages>) {
    let messages = &mut *messages;
    let Some(rules) = round.rules.as_ref().filter(|_| settings.show_pickups) else {
        messages.list.clear();
        return;
    };
    if std::mem::replace(&mut messages.round, round.number) != round.number {
        messages.list.clear();
    }
    if !round.paused {
        messages.list.iter_mut().for_each(|m| m.age += time.delta_secs());
        messages.list.retain(|m| m.age < m.life);
    }
    for event in &round.events {
        // What people at other computers have is a secret.
        if let Event::Picked(player, kind) = *event
            && round.slot(player).is_some_and(|s| round.is_local[s])
        {
            let (spot, total) = (round.spots().players[player], total(kind, &rules.players[player]));
            messages.list.push(Message { spot, name: describe(kind).0, total, age: 0.0, life: if kind.is_relic() { LONG_LIFE } else { LIFE }, pushed: 0.0 });
        }
    }
}

/// How far up each has to go so that none covers another, the newest being the last. `None` if there is no room.
fn stack(wanted: &[Rect], top: f32) -> Vec<Option<f32>> {
    let mut placed: Vec<Rect> = vec![];
    let mut ways: Vec<Option<f32>> = wanted
        .iter()
        .rev()
        .map(|rect| {
            let mut at = *rect;
            // Each one in the way pushes it above itself, where the next one may be.
            while let Some(below) = placed.iter().find(|p| !p.intersect(at).is_empty()) {
                let up = below.max.y - at.min.y;
                (at.min.y, at.max.y) = (at.min.y + up, at.max.y + up);
            }
            (at.max.y <= top).then(|| {
                placed.push(at);
                at.min.y - rect.min.y
            })
        })
        .collect();
    ways.reverse();
    ways
}

/// Goes over the round, and below the menus.
pub fn draw(
    mut canvas: ResMut<Canvas>,
    mut messages: ResMut<Messages>,
    round: Res<Round>,
    fonts: Res<Fonts>,
    time: Res<Time<Real>>,
    stage: Option<Res<Stage>>,
    eye: Res<Eye>,
    camera: Query<(&Transform, &Projection), With<Camera3d>>,
) {
    let Some(rules) = round.rules.as_ref().filter(|_| !messages.list.is_empty()) else { return };
    let stage = stage.filter(|stage| stage.is_shown());
    let size = canvas.size;
    let above = Above::new(&canvas, rules, &eye, stage.as_deref(), camera.single().ok());
    let font = &fonts.plain;
    let top = size.y - BAR - 4.0;
    let gap = |m: &Message| if m.total.is_empty() { 0.0 } else { 10.0 };
    let wanted: Vec<Rect> = messages
        .list
        .iter()
        .map(|m| {
            let width = (font.width(m.name) + font.width(&m.total)) * SIZE + gap(m);
            let along = 1.0 - (1.0 - (m.age / LIFE).min(1.0)).powi(2);
            let at = above.at(m.spot, HEAD) + Vec2::new(-width / 2.0, 6.0 + RISES * along);
            // All of it stays in the picture, and off the bar.
            let corner = Vec2::new(at.x.min(size.x - width - 8.0).max(8.0), at.y.min(top - LINE));
            Rect::from_corners(corner, corner + Vec2::new(width, LINE))
        })
        .collect();
    let ways = stack(&wanted, top);
    let ease = 1.0 - (-time.delta_secs() * 14.0).exp();
    // It should not be the brightest thing in a dark place.
    let light = stage.map_or(1.0, |stage| stage.mood.bar.max(0.75));
    for ((m, rect), way) in messages.list.iter_mut().zip(&wanted).zip(ways) {
        match way {
            Some(way) => m.pushed += (way - m.pushed) * ease,
            // Makes way at once, as the new one is right on top of it.
            None => m.age = m.age.max(m.life - FADES * 0.2),
        }
        let alpha = ((m.life - m.age) / FADES).clamp(0.0, 1.0);
        let start = rect.min + Vec2::Y * m.pushed.min(top - rect.max.y);
        let mut write = |text: &str, left: f32, [r, g, b]: [f32; 3]| {
            let at = Vec2::new(left, start.y + LINE - 6.0);
            // A dark edge, to be read on snow as well.
            for (x, y) in [(-2.0, 0.0), (2.0, 0.0), (0.0, -2.0), (0.0, 2.0)] {
                let edge: Rgba = [0.0, 0.0, 0.0, 0.7 * alpha * alpha];
                font.draw_scaled(&mut canvas, text, at.x + x, at.y + y, SIZE, edge);
            }
            font.draw_scaled(&mut canvas, text, at.x, at.y, SIZE, [r * light, g * light, b * light, alpha]);
        };
        write(m.name, start.x, [1.0, 1.0, 1.0]);
        write(&m.total, start.x + font.width(m.name) * SIZE + gap(m), [1.0, 0.80, 0.25]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{players::Source, round::Dice};
    use boomboom_rules::{MAX_PLAYERS, PlayerInput, Rng};

    #[test]
    fn says_what_was_picked_up_but_not_by_others() {
        let mut app = App::new();
        let mut round = Round::default();
        round.start(&Settings::default(), &std::array::from_fn(|i| (i < 2).then_some(Source::Pad(i))), default(), &mut Dice(Rng::new(1)));
        app.insert_resource(round).init_resource::<Settings>().init_resource::<Time<Real>>().init_resource::<Messages>();
        app.add_systems(Update, follow);
        let pick = |app: &mut App, kind: ItemKind| {
            let mut round = app.world_mut().resource_mut::<Round>();
            let rules = round.rules.as_mut().unwrap();
            for player in 0..2 {
                rules.place_item(rules.players[player].pos, kind);
            }
            rules.step(&[PlayerInput::default(); MAX_PLAYERS][..2]);
            round.events = round.rules.as_ref().unwrap().events.clone();
            app.update();
            let said = app.world().resource::<Messages>().list.iter().map(|m| format!("{} {}", m.name, m.total)).collect::<Vec<_>>();
            app.world_mut().resource_mut::<Messages>().list.clear();
            said
        };
        assert_eq!(pick(&mut app, ItemKind::Hammer), ["Hammer ", "Hammer "]);
        app.world_mut().resource_mut::<Round>().is_local[1] = false;
        assert_eq!(pick(&mut app, ItemKind::Laser), ["Laser "]);
        assert_eq!(pick(&mut app, ItemKind::Bomb), ["Extra Bomb 2 Bombs"]);
        assert_eq!(pick(&mut app, ItemKind::Bomb), ["Extra Bomb 3 Bombs"]);
        assert_eq!(pick(&mut app, ItemKind::Power), ["Power Range 3"]);
        assert_eq!(pick(&mut app, ItemKind::Rollerskates), ["Rollerskates Speed +1"]);
        app.world_mut().resource_mut::<Settings>().show_pickups = false;
        assert_eq!(pick(&mut app, ItemKind::Hammer), [""; 0]);
    }

    #[test]
    fn messages_never_cover_each_other() {
        let at = |x: f32, y: f32| Rect::new(x, y, x + 100.0, y + 30.0);
        // Two in a row, with a third one that only the second is in the way of, and one elsewhere.
        assert_eq!(stack(&[at(0.0, 20.0), at(50.0, 10.0), at(400.0, 0.0), at(20.0, 0.0)], 500.0), [Some(40.0), Some(20.0), Some(0.0), Some(0.0)]);
        // No room below the bar.
        assert_eq!(stack(&[at(0.0, 60.0), at(0.0, 60.0)], 100.0), [None, Some(0.0)]);
    }
}
