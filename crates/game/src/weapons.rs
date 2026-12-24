//! What there is to know about the special weapon in somebody's hand, right below them: how long until it can be used
//! again, and how many shots are left in a revolver. While they are putting it down, that is what it says instead.

use crate::{
    canvas::{Canvas, Fonts, Rgba},
    eye::Eye,
    marks::{Above, thick_bar},
    round::Round,
    scene::Stage,
};
use bevy::prelude::*;
use boomboom_rules::{CHAMBERS, Player};

/// The colour of what is getting ready, of shots, and of a weapon that is about to be let go.
const CHARGE: [f32; 3] = [0.42, 0.80, 1.0];
const SHOT: [f32; 3] = [1.0, 0.80, 0.30];
const LETS_GO: [f32; 3] = [1.0, 0.56, 0.20];
/// Nobody wants to read that whenever two buttons are down at once by chance.
const SHOWN_FROM: f32 = 0.12;

/// What is shown of a weapon. Also on the card of its holder, see [`crate::hud`].
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Gauge {
    /// It is ready, and there is nothing else to know.
    Ready,
    /// How much of the way until it is ready again is over.
    Charging(f32),
    /// Shots that are left.
    Shots(i32),
}
impl Gauge {
    pub fn of(player: &Player, now: i64) -> Self {
        match (player.chambers(now), player.relic_wait(now)) {
            (Some(left), _) if left > 0 => Gauge::Shots(left),
            (_, wait) if wait > 0.0 => Gauge::Charging(1.0 - wait),
            _ => Gauge::Ready,
        }
    }
}

/// A little box for each of them, with the shots in it that are left.
pub fn draw_chambers(canvas: &mut Canvas, middle: Vec2, wide: f32, left: i32, light: f32) {
    let step = wide / CHAMBERS as f32;
    let size = Vec2::new((step - 2.0).max(3.0), (step * 1.25).max(5.0)).round();
    for k in 0..CHAMBERS {
        let corner = Vec2::new(middle.x - wide / 2.0 + step * k as f32 + 1.0, middle.y).round();
        let place = Rect::from_corners(corner, corner + size);
        canvas.fill_round(place.inflate(1.5), 3.0, [0.0, 0.0, 0.0, 0.78]);
        if k < left {
            canvas.fill_round(place, 2.0, lit(SHOT, light));
        }
    }
}
fn lit([r, g, b]: [f32; 3], light: f32) -> Rgba {
    [r * light, g * light, b * light, 1.0]
}

pub fn draw(mut canvas: ResMut<Canvas>, round: Res<Round>, fonts: Res<Fonts>, stage: Option<Res<Stage>>, eye: Res<Eye>, camera: Query<(&Transform, &Projection), With<Camera3d>>) {
    let Some(rules) = &round.rules else { return };
    let holders = rules.players.iter().enumerate().filter(|(_, p)| p.item.kind.is_relic() && p.is_alive() && !p.is_boss());
    let stage = stage.filter(|s| s.is_shown());
    let above = Above::new(&canvas, rules, &eye, stage.as_deref(), camera.single().ok());
    let light = stage.map_or(1.0, |s| s.mood.bar.max(0.75));
    for (i, player) in holders {
        let spot = round.spots().players[i];
        let wide = (above.wide(spot) * 0.92).clamp(34.0, 90.0);
        if let Some(share) = player.letting_go(rules.now).filter(|s| *s > SHOWN_FROM) {
            let (text, font, scale) = ("Dropping Weapon", &fonts.plain, 0.42);
            let long = font.width(text) * scale;
            let at = above.at(spot, 1.05) + Vec2::Y * 10.0;
            let at = Vec2::new(at.x.clamp(long / 2.0 + 14.0, canvas.size.x - long / 2.0 - 14.0), at.y);
            canvas.fill_round(Rect::new(at.x - long / 2.0 - 10.0, at.y - 7.0, at.x + long / 2.0 + 10.0, at.y + 46.0), 9.0, [0.02, 0.02, 0.05, 0.74]);
            thick_bar(&mut canvas, at, Vec2::new(long, 13.0), share, lit(LETS_GO, light));
            font.draw_scaled(&mut canvas, text, at.x - long / 2.0, at.y + 38.0, scale, lit([1.0; 3], light));
            continue;
        }
        let at = above.below(spot);
        match Gauge::of(player, rules.now) {
            Gauge::Ready => {}
            Gauge::Charging(share) => thick_bar(&mut canvas, at, Vec2::new(wide, 11.0), share, lit(CHARGE, light)),
            Gauge::Shots(left) => draw_chambers(&mut canvas, at, wide, left, light),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use boomboom_rules::{Config, Item, ItemKind, Level, PlayerInput, World};

    #[test]
    fn a_revolver_shows_its_shots_and_then_how_far_it_is_loaded() {
        let mut world = World::new(Config { level: Level::TrainCoop, ..default() }, 3);
        world.players[0].item = Item::new(ItemKind::Revolver, 0);
        let mut seen = vec![Gauge::of(&world.players[0], world.now)];
        for _ in 0..1_200 {
            world.step(&[PlayerInput { use_item: true, ..default() }]);
            let gauge = Gauge::of(&world.players[0], world.now);
            if std::mem::discriminant(&gauge) != std::mem::discriminant(seen.last().unwrap()) || matches!(gauge, Gauge::Shots(_)) && gauge != *seen.last().unwrap() {
                seen.push(gauge);
            }
        }
        let shots: Vec<_> = seen.iter().take(6).copied().collect();
        assert_eq!(shots, [6, 5, 4, 3, 2, 1].map(Gauge::Shots));
        assert!(matches!(seen[6], Gauge::Charging(share) if share < 0.1), "{seen:?}");
        // It is fired again as soon as it is loaded.
        assert_eq!(seen[7], Gauge::Shots(CHAMBERS - 1));
    }
}
