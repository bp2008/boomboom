//! What floats above the board for as long as it matters: how much health is left in eggs, mommets and aliens, and
//! how long something lasts. On co-op levels, also what there is to be done, and how much is left of the boss.

use crate::{
    canvas::{Canvas, Fonts, Rgba, rgb},
    classic::{self, BAR},
    eye::Eye,
    round::Round,
    scene::Stage,
};
use bevy::prelude::*;
use boomboom_rules::{BROOD_MS, BURNS_MS, CHARGED_MS, Coop, FAR, FULL_AIR, Feast, HIGH as HIGH_UP, HUG_MS, Hunt, LOW_AIR, Level, Mood, NpcKind, Pos, SWIMS_MS, Soars, Task, ThingKind, Trick, Waits, World as Rules};

const HOLLOW: Rgba = [0.0, 0.0, 0.0, 0.62];
const HIGH: f32 = 11.0;

/// Finds places on the screen, in either look.
pub struct Above {
    size: Vec2,
    zoom_out: f32,
    view: Option<Mat4>,
    tile: Vec2,
    corner: Vec2,
    /// Of the board.
    half: Vec2,
}

impl Above {
    pub fn new(canvas: &Canvas, rules: &Rules, eye: &Eye, stage: Option<&Stage>, camera: Option<(&Transform, &Projection)>) -> Self {
        let view = stage.filter(|s| s.is_shown()).and(camera).map(|(place, lens)| lens.get_clip_from_view() * place.to_matrix().inverse());
        let (tile, corner) = classic::fit_board(canvas.size, rules, eye);
        let half = Vec2::new((rules.width - 1) as f32, (rules.height - 1) as f32) / 2.0;
        Above { size: canvas.size, zoom_out: canvas.zoom_out, view, tile, corner, half }
    }
    /// The middle of something this high above a spot. In the classic look, that is the top of the tile.
    pub fn at(&self, spot: Vec2, high: f32) -> Vec2 {
        match self.view {
            Some(view) => {
                let on = view.project_point3(Vec3::new(spot.x - self.half.x, high, self.half.y - spot.y)).xy();
                self.size * (0.5 + on * 0.5 * self.zoom_out)
            }
            None => self.corner + (spot + Vec2::new(0.5, 1.0)) * self.tile,
        }
    }
    /// Right below somebody's feet.
    pub fn below(&self, spot: Vec2) -> Vec2 {
        if self.view.is_some() { self.at(spot - Vec2::Y * 0.52, 0.0) - Vec2::Y * 6.0 } else { self.corner + (spot + Vec2::new(0.5, 0.0)) * self.tile - Vec2::Y * 9.0 }
    }
    /// How wide a tile is there.
    pub fn wide(&self, spot: Vec2) -> f32 {
        (self.at(spot + Vec2::X * 0.5, 0.5).x - self.at(spot - Vec2::X * 0.5, 0.5).x).abs()
    }
}

fn bar(canvas: &mut Canvas, middle: Vec2, wide: f32, share: f32, colour: Rgba) {
    thick_bar(canvas, middle, Vec2::new(wide, HIGH), share, colour);
}
pub fn thick_bar(canvas: &mut Canvas, middle: Vec2, size: Vec2, share: f32, colour: Rgba) {
    let wide = size.x.round();
    let left = Vec2::new((middle.x - wide / 2.0).round(), middle.y.round());
    let whole = Rect::from_corners(left, left + Vec2::new(wide, size.y));
    canvas.fill_round(whole, size.y / 2.0, HOLLOW);
    let inner = whole.inflate(-2.0);
    if share > 0.0 {
        // Never shorter than it is high, so that it stays round.
        let long = (inner.width() * share.min(1.0)).max(inner.height());
        canvas.fill_round(Rect { max: Vec2::new(inner.min.x + long, inner.max.y), ..inner }, inner.height() / 2.0, colour);
    }
}

/// So long after a stage has begun it can be read what there is to do.
const TOLD_MS: i64 = 9_000;
/// And so long that somebody has become a rabbit.
const RABBIT_MS: f32 = 1_800.0;

/// What there is to be done on a stage: its name, and what to do.
fn task(level: Level, stage: u8) -> [&'static str; 2] {
    match (level, stage) {
        (Level::PirateCoop, 0) => ["Skull Beach", "Destroy the signal beacons to have the gangplank lowered, then board the ship"],
        (Level::PirateCoop, 1) => ["Broadside!", "Silence the guns of the enemy ship, then leave in the boat at its stern"],
        (Level::PirateCoop, _) => ["The Flagship", "Defeat the captain.  Stay clear of the kraken"],
        (Level::DragonCoop, 0) => ["The Castle Gate", "Destroy the winches to bring down the drawbridge, then get in"],
        (Level::DragonCoop, 1) => ["The Burning Depths", "Cross the rivers of lava to the far end.  Look out for falling rocks"],
        (Level::DragonCoop, _) => ["The Dragon", "It can't guard every side at once.  Bombs next to it hurt it, and so do the ballistas"],
        (Level::TrainCoop, 0) => ["The Last Cars", "Fight your way through the train"],
        (Level::TrainCoop, 1) => ["On the Roofs", "Get to the engine.  Change sides when the whistle blows"],
        (Level::TrainCoop, _) => ["The Engine", "Destroy all brake valves before the train gets to the broken bridge.  Mind the raiders"],
        (Level::ValleyCoop, 0) => ["The Nest", "Keep the raptors away from the eggs until help arrives, then cross the ravine"],
        (Level::ValleyCoop, 1) => ["Run!", "Get to the far end of the canyon.  A bomb right in front of its nose holds it up"],
        (Level::ValleyCoop, _) => ["The Tyrant", "Stand in front of basalt when it runs at you, and get out of its way.  Then use bombs"],
        (Level::ToyCoop, 0) => ["The Desk", "Step on the letters that the monitor shows, one after the other.  Keep away from the paws"],
        (Level::ToyCoop, 1) => ["The Carpet", "Find all the pieces of the puzzle to build the bridge.  A bomb on the rails stops the train"],
        (Level::ToyCoop, _) => ["The Toy Box", "Blow up the jack-in-the-box when it is out.  The hatch it comes from rattles first"],
        (Level::FactoryCoop, 0) => ["The Loading Bay", "Stand on the lift until it is charged.  It stops while a robot is on it.  Look out for the rams"],
        (Level::FactoryCoop, 1) => ["The Assembly Line", "Carry the power cells to their sockets.  The gates of light go on and off"],
        (Level::FactoryCoop, _) => ["The Core", "Put bombs on the belts while its mouths are open, and it swallows them"],
        (Level::TempleCoop, 0) => ["The Sunken Gate", "Bombs turn the mirrors.  Lead the light to the eye, and breathe where bubbles rise"],
        (Level::TempleCoop, 1) => ["The Drowned Halls", "Bring the turtle through.  It only swims if somebody is near, and it has air for you"],
        (Level::TempleCoop, _) => ["The Abyss", "Hit the crystals, and they shine.  Enough of them at once will dazzle the angler"],
        (Level::SkyCoop, 0) => ["The Harbor", "Bombs light the signal fires.  Wind blows them out, unless something stands before them"],
        (Level::SkyCoop, 1) => ["The Airship", "Keep the engines running.  Stand beside one that has stopped to repair it"],
        (Level::SkyCoop, _) => ["The Storm Roc", "Lure its lightning to the rods.  Enough of them charged at once will bring it down"],
        (Level::CarnivalCoop, 0) => ["The Midway", "Bomb the ducks on the belts.  A golden one counts for three, and a black one explodes"],
        (Level::CarnivalCoop, 1) => ["The Carousel", "Whenever the music stops, find a seat in the light before the clowns do"],
        (Level::CarnivalCoop, _) => ["The Big Top", "Keep an eye on the hat that the ringmaster hides in, and blow it up"],
        (_, 0) => ["The Landing", "Power up, then meet in the mouth of the cave"],
        (_, 1) => ["Into the Cave", "Fight your way through to the far end"],
        _ => ["The Lair", "Defeat the alien"],
    }
}

/// What there is to do on this stage, for whoever wants to read it again: its name, the task, and how far that is.
pub fn objective(rules: &Rules) -> Option<([&'static str; 2], Option<String>)> {
    let coop = rules.coop.as_ref()?;
    let is_open = coop.opened.is_some_and(|at| at > coop.since);
    Some((task(rules.level, coop.stage), next(rules, coop).or(is_open.then(|| "The way on is open!".into()))))
}

/// What the targets of a stage are called: one, and several of them.
fn targets(level: Level, stage: u8) -> [&'static str; 2] {
    match (level, stage) {
        (Level::PirateCoop, 0) => ["beacon", "beacons"],
        (Level::PirateCoop, _) => ["gun", "guns"],
        (Level::DragonCoop, _) => ["winch", "winches"],
        _ => ["brake valve", "brake valves"],
    }
}

/// The next thing to do, once everybody has read about the stage.
fn next(rules: &Rules, coop: &Coop) -> Option<String> {
    let waiting = rules.things.iter().filter(|t| t.is_waiting_target()).count();
    if coop.dragon.is_some() {
        return Some(match waiting {
            0 => "The ballistas are being loaded".into(),
            1 => "1 ballista is ready".into(),
            n => format!("{n} ballistas are ready"),
        });
    }
    if waiting > 0 && !rules.is_deep_down() {
        let [one, many] = targets(rules.level, coop.stage);
        return Some(format!("{waiting} {} left", if waiting == 1 { one } else { many }));
    }
    // Whoever that is, it is more urgent than anything else.
    if rules.is_deep_down() && rules.players.iter().any(|p| p.is_alive() && p.air < LOW_AIR) {
        return Some("Somebody is running out of air!  Get to the bubbles".into());
    }
    if let Some(light) = rules.light().filter(|_| coop.opened.is_none()) {
        return Some(if light.lit.is_some() { "The eye opens!".into() } else { "The light has to reach the eye.  Bombs turn the mirrors".into() });
    }
    if let (Some(turtle), Some(ward)) = (rules.turtle().filter(|t| !t.is_there()), coop.ward()) {
        let gone = turtle.step * 100 / (turtle.path.len() - 1);
        return Some(match turtle.waits {
            _ if rules.now < ward.hurt_at + 2_000 => "They are after the turtle!".into(),
            Some(Waits::Alone) => "The turtle waits for somebody to come along".into(),
            Some(Waits::Blocked) => "Something is in the way of the turtle".into(),
            None => format!("The turtle has come {gone}% of the way"),
        });
    }
    if let Some(angler) = &coop.angler {
        return Some(match angler.hunt {
            Hunt::Falls | Hunt::Dazzled => "It is dazzled!  Now is the time".into(),
            Hunt::Sucks => "It breathes in!  It would choke on a bomb".into(),
            _ => format!("{} of {} crystals shine", rules.shining(), angler.needs),
        });
    }
    if rules.level == Level::SkyCoop && coop.stage == 0 && coop.opened.is_none() {
        let (burning, needed) = (rules.burning(), rules.fires_needed());
        return Some(match rules.gust() {
            Some(_) if burning > 0 => format!("A gust of wind!  {burning} of {needed} signal fires burn"),
            _ => format!("{burning} of {needed} signal fires burn"),
        });
    }
    if let Some(flight) = rules.flight().filter(|_| coop.opened.is_none()) {
        let gone = flight.way * 100 / FAR;
        return Some(match rules.engines() {
            (0, _) => "The ship is going down!  Repair the engines".into(),
            (running, all) if running < all => format!("{} of {all} engines stand still!  {gone}% of the way", all - running),
            _ => format!("The ship has come {gone}% of the way"),
        });
    }
    if let Some(roc) = rules.roc() {
        return Some(match roc.mood {
            Soars::Falls | Soars::Stunned => "It is down!  Now is the time".into(),
            Soars::Calls => "It calls the lightning!  Lead it to the rods".into(),
            Soars::Beats => "Its wings bring wind!  Get behind something".into(),
            _ => format!("{} of {} rods are charged", rules.charged(), roc.needs),
        });
    }
    if let Some(gallery) = rules.gallery().filter(|_| coop.opened.is_none()) {
        return Some(format!("{} of {} points at the gallery", gallery.score, gallery.wanted));
    }
    if let Some(party) = rules.party().filter(|_| coop.opened.is_none()) {
        return Some(match party.last {
            _ if !party.plays() => "The music has stopped!  Take a seat".into(),
            Some((is_good, at)) if rules.now < at + 2_500 => if is_good { "Well done!".into() } else { "Too many were left standing!".into() },
            _ => format!("{} of {} rounds won.  Listen to the music", party.won, party.needs),
        });
    }
    if let Some(show) = rules.show() {
        return Some(match show.trick {
            Trick::Hides => "Which hat is he under?".into(),
            Trick::Shuffles => "Watch that hat!".into(),
            Trick::Waits => "Blow up the right hat!".into(),
            Trick::Caught => "You have found him!  Now is the time".into(),
            Trick::Laughs => "That was the wrong one, or too late!".into(),
            Trick::Bows => "Ladies and gentlemen!".into(),
        });
    }
    if let Some(ward) = coop.ward().filter(|_| rules.turtle().is_none()) {
        let share = ward.health * 100 / ward.max_health;
        return Some(if rules.now < ward.hurt_at + 2_500 { "They are at the eggs!".into() } else { format!("{share}% of the nest is left") });
    }
    if let Some(chase) = &coop.chase {
        // How far behind the last of them it is.
        let last = rules.players.iter().filter(|p| p.is_alive()).map(|p| p.pos.x).min()?;
        let gap = last - chase.front();
        return Some(if chase.is_held(rules.now) { "That has stopped it for a moment!".into() } else if gap <= 4 { "It is right behind you!".into() } else { format!("{gap} tiles ahead of it") });
    }
    if let Some(typing) = coop.typing.as_ref().filter(|t| t.next().is_some()) {
        let (word, done) = typing.word();
        return Some(format!("Type {word}:  {}  is next", word.chars().nth(done)?));
    }
    if let Some(puzzle) = coop.puzzle.as_ref().filter(|p| p.found < p.total) {
        return Some(match puzzle.total - puzzle.found { 1 => "1 piece of the puzzle is missing".into(), n => format!("{n} pieces of the puzzle are missing") });
    }
    if let Some(lift) = &coop.lift {
        let share = (lift.charged() * 100.0) as i32;
        return Some(match lift.crew {
            _ if lift.is_full() => "Going up!".into(),
            _ if lift.is_blocked => "There is a robot on the lift!".into(),
            0 => format!("The lift is {share}% charged.  Stand on it"),
            _ => format!("The lift is {share}% charged"),
        });
    }
    if let Some(line) = rules.hazards.line.as_ref().filter(|l| l.missing() > 0) {
        return Some(match line.missing() { 1 => "1 socket needs a power cell".into(), n => format!("{n} sockets need a power cell") });
    }
    if let Some(overseer) = &coop.overseer {
        return match overseer.task {
            Task::Eats => Some("Its mouths are open!  Bombs on the belts".into()),
            Task::Spits => Some("The belts run the other way!".into()),
            _ => None,
        };
    }
    if let Some(beast) = &coop.beast {
        return (beast.mood == Mood::Dazed && beast.until > rules.now + 1_300).then(|| "It is dazed!  Now is the time".into());
    }
    // Only where there was none before.
    let is_told = coop.opened.is_some_and(|at| at > coop.since && rules.now < at + TOLD_MS);
    is_told.then(|| "The way on is open!".into())
}

/// How much is left of the boss, below the cards, and what there is to do, at the lower edge.
fn tell(canvas: &mut Canvas, fonts: &Fonts, rules: &Rules, light: f32) {
    let Some(coop) = &rules.coop else { return };
    let size = canvas.size;
    let foe = rules.boss().map(|b| (b.health, b.max_health)).or(coop.dragon.as_ref().map(|d| (d.health, d.max_health))).or(coop.beast.as_ref().map(|b| (b.health, b.max_health))).or(coop.jack.as_ref().map(|j| (j.health, j.max_health))).or(coop.overseer.as_ref().map(|o| (o.health, o.max_health))).or(coop.angler.as_ref().map(|a| (a.health, a.max_health))).or(coop.roc.as_ref().map(|r| (r.health, r.max_health))).or(rules.show().map(|s| (s.health, s.max_health)));
    if let Some((health, whole)) = foe {
        let share = health.max(0) as f32 / whole as f32;
        let wide = (size.x * 0.42).min(760.0);
        thick_bar(canvas, Vec2::new(size.x / 2.0, size.y - BAR - 32.0), Vec2::new(wide, 20.0), share, [0.86 * light, 0.20 * light, 0.12 * light, 1.0]);
    }
    if coop.outcome.is_some() {
        return;
    }
    if let Some(ends) = coop.ends {
        countdown(canvas, fonts, ends - rules.now, light);
    }
    if let Some(flight) = rules.flight().filter(|_| coop.opened.is_none()) {
        // How far it has come, and how high it still is.
        let at = Vec2::new(size.x / 2.0, size.y - BAR - 32.0);
        let wide = (size.x * 0.42).min(760.0);
        let high = flight.height as f32 / HIGH_UP as f32;
        thick_bar(canvas, at, Vec2::new(wide, 20.0), flight.way as f32 / FAR as f32, [0.36 * light, 0.78 * light, 1.0 * light, 1.0]);
        if high < 0.995 {
            let is_low = high < 0.4 && rules.now / 220 % 2 == 0;
            thick_bar(canvas, at - Vec2::Y * 26.0, Vec2::new(wide, 16.0), high, if is_low { [light, 0.85 * light, 0.80 * light, 1.0] } else { [0.95 * light, 0.34 * light, 0.16 * light, 1.0] });
        }
    }
    let mut line = |name: &str, what: &str, alpha: f32| {
        let font = &fonts.plain;
        let gap = if name.is_empty() { 0.0 } else { 34.0 };
        let long = font.width(name) + gap + font.width(what);
        // In narrow windows it has to be smaller.
        let scale = 0.66_f32.min((size.x - 80.0) / long);
        let left = (size.x - long * scale) / 2.0;
        let area = Rect::new(left - 26.0, 14.0, left + long * scale + 26.0, 66.0);
        canvas.fill_round(area, 12.0, [0.02, 0.02, 0.05, 0.72 * alpha]);
        let base = area.center().y + font.cap * scale / 2.0;
        font.draw_scaled(canvas, name, left, base, scale, [light, 0.86 * light, 0.40 * light, alpha]);
        font.draw_scaled(canvas, what, left + (font.width(name) + gap) * scale, base, scale, [light, light, light, alpha]);
    };
    let since = rules.now - coop.since;
    let there = coop.exit().map_or(0, |exit| rules.players.iter().filter(|p| p.is_alive() && exit.has(p.pos)).count());
    let alive = rules.players.iter().filter(|p| p.is_alive() && !p.is_boss()).count();
    if since < TOLD_MS {
        let alpha = (since as f32 / 500.0).min((TOLD_MS - since) as f32 / 900.0).clamp(0.0, 1.0);
        let [name, what] = task(rules.level, coop.stage);
        line(name, what, alpha);
    } else if there > 0 && there < alive && coop.lift.as_ref().is_none_or(|l| l.is_full()) {
        line("", &format!("{there} of {alive} are ready to go on"), 1.0);
    } else if let Some(what) = next(rules, coop) {
        line("", &what, 1.0);
    }
}

/// How much time is left on a stage that has to be over by then. The last ten seconds are red, and beat.
fn countdown(canvas: &mut Canvas, fonts: &Fonts, left: i64, light: f32) {
    let left = left.max(0);
    let seconds = (left as u64).div_ceil(1000);
    let is_late = seconds <= 10;
    let beat = if is_late { 0.20 * (1.0 - (left % 1000) as f32 / 1000.0).powi(5) } else { 0.0 };
    let (text, scale, font) = (format!("{}:{:02}", seconds / 60, seconds % 60), 1.10 + beat, &fonts.plain);
    let middle = Vec2::new(canvas.size.x / 2.0, canvas.size.y - BAR - 44.0);
    canvas.fill_round(Rect::from_center_size(middle, Vec2::new(210.0, 66.0)), 16.0, [0.02, 0.02, 0.05, 0.66]);
    let colour = if is_late { [1.0 * light, 0.24 * light, 0.16 * light, 1.0] } else { [light, light, light, 1.0] };
    font.draw_scaled(canvas, &text, middle.x - font.width(&text) * scale / 2.0, middle.y + font.cap * scale / 2.0, scale, colour);
}

/// How long a feast goes on, in the middle below the cards, with who hunts whom.
fn feast_clock(canvas: &mut Canvas, fonts: &Fonts, feast: &Feast, now: i64, light: f32) {
    let left = (feast.until - now).max(0);
    let is_scary = feast.is_scary(now);
    let [r, g, b, _] = if is_scary { rgb(96, 150, 255) } else { rgb(255, 84, 62) };
    let colour = [r * light, g * light, b * light, 1.0];
    let font = &fonts.plain;
    let (text, what) = ((left as u64).div_ceil(1000).to_string(), if is_scary { "Eat the imps!" } else { "Imps are hunting!" });
    let wide = (canvas.size.x * 0.5).min(700.0);
    let middle = Vec2::new(canvas.size.x / 2.0, canvas.size.y - BAR - 62.0);
    canvas.fill_round(Rect::from_center_size(middle, Vec2::new(wide, 92.0)), 20.0, [0.02, 0.02, 0.05, 0.62]);
    // The last seconds beat.
    let beat = if left < 4_000 { 0.22 * (1.0 - (left % 1000) as f32 / 1000.0).powi(6) + 0.10 * (left % 1000) as f32 / 1000.0 } else { 0.0 };
    let scale = 1.55 + beat;
    let from = middle.x - wide / 2.0;
    font.draw_scaled(canvas, &text, from + 82.0 - font.width(&text) * scale / 2.0, middle.y + font.cap * scale / 2.0, scale, colour);
    let small = 0.70_f32.min((wide - 200.0) / font.width(what));
    font.draw_scaled(canvas, what, from + 164.0, middle.y + 14.0 + font.cap * small / 2.0, small, [light, light, light, 1.0]);
    let bar = Vec2::new(wide - 192.0, 16.0);
    thick_bar(canvas, Vec2::new(from + 164.0 + bar.x / 2.0, middle.y - 30.0), bar, left as f32 / Feast::LASTS_MS as f32, colour);
}

pub fn draw(
    mut canvas: ResMut<Canvas>,
    round: Res<Round>,
    fonts: Res<Fonts>,
    eye: Res<Eye>,
    stage: Option<Res<Stage>>,
    camera: Query<(&Transform, &Projection), With<Camera3d>>,
) {
    let Some(rules) = &round.rules else { return };
    if !round.is_decided() {
        let light = stage.as_deref().filter(|stage| stage.is_shown()).map_or(1.0, |stage| stage.mood.bar.max(0.75));
        tell(&mut canvas, &fonts, rules, light);
    }
    let ward = rules.coop.as_ref().and_then(|c| c.ward());
    if ward.is_none() && rules.things.is_empty() && rules.npcs.is_empty() && rules.stopwatch.is_none() && rules.feast.is_none() && rules.players.iter().all(|p| p.alien.is_none()) {
        return;
    }
    let stage = stage.as_deref().filter(|stage| stage.is_shown());
    let above = Above::new(&canvas, rules, &eye, stage, camera.single().ok());
    // They should not be the brightest things in a dark place.
    let light = stage.map_or(1.0, |stage| stage.mood.bar.max(0.6));
    let lit = |[r, g, b, a]: Rgba| [r * light, g * light, b * light, a];
    let place = |pos: Pos| Vec2::new(pos.x as f32, pos.y as f32);
    let spots = round.spots();

    for thing in &rules.things {
        let spot = place(thing.pos);
        let (high, colour) = match thing.kind {
            ThingKind::Egg => (0.98, rgb(168, 232, 70)),
            ThingKind::Mommet => (1.20, rgb(196, 110, 255)),
            ThingKind::Target if thing.health < thing.kind.health() && thing.hit_at.is_none() => (1.55, rgb(255, 196, 60)),
            ThingKind::Fire | ThingKind::Engine | ThingKind::Rod => {
                // How long it still burns or is charged, or how far it has been repaired.
                let Some(since) = thing.hit_at.map(|at| (rules.now - at) as f32) else { continue };
                let is_over = rules.coop.as_ref().is_some_and(|c| c.opened.is_some());
                let (share, high, colour) = match thing.kind {
                    ThingKind::Fire if !is_over => (1.0 - since / BURNS_MS as f32, 1.75, rgb(255, 160, 50)),
                    ThingKind::Rod if rules.roc().is_some_and(|r| r.body().is_none() && r.health > 0) => (1.0 - since / CHARGED_MS as f32, 1.85, rgb(120, 200, 255)),
                    ThingKind::Engine => (thing.mended(), 1.45, rgb(110, 230, 90)),
                    _ => continue,
                };
                bar(&mut canvas, above.at(spot, high), above.wide(spot) * 0.72, share, lit(colour));
                continue;
            }
            ThingKind::Target | ThingKind::Mirror | ThingKind::Crystal => continue,
        };
        bar(&mut canvas, above.at(spot, high), above.wide(spot) * 0.72, thing.health as f32 / thing.kind.health() as f32, lit(colour));
    }
    if let Some(ward) = rules.coop.as_ref().and_then(|c| c.ward()) {
        let spot = match rules.turtle() {
            Some(t) => place(t.path[t.step]).lerp(place(*t.path.get(t.step + 1).unwrap_or(&t.path[t.step])), t.along as f32 / SWIMS_MS as f32),
            None => (place(ward.area.from) + place(ward.area.to)) / 2.0,
        };
        let share = ward.health as f32 / ward.max_health as f32;
        let colour = if share > 0.5 { rgb(150, 232, 110) } else if share > 0.25 { rgb(255, 196, 60) } else { rgb(255, 84, 62) };
        thick_bar(&mut canvas, above.at(spot + Vec2::Y * 1.2, 1.3), Vec2::new(above.wide(spot) * 2.4, 18.0), share, lit(colour));
    }
    for (npc, spot) in &spots.walkers(rules) {
        let (high, colour) = match npc.kind {
            NpcKind::Alien => (1.62, rgb(150, 232, 110)),
            NpcKind::Raider | NpcKind::Brute | NpcKind::Pirate | NpcKind::Gunner | NpcKind::Skeleton | NpcKind::Whelp | NpcKind::Outlaw | NpcKind::Bandit | NpcKind::Raptor | NpcKind::Spitter | NpcKind::Soldier | NpcKind::Mouse | NpcKind::Sawbot | NpcKind::Drone | NpcKind::Crab | NpcKind::Jelly | NpcKind::Gremlin | NpcKind::Buzzard | NpcKind::Clown | NpcKind::Hound if npc.fallen.is_some() || npc.is_entering(rules.now) || npc.health >= npc.max_health => continue,
            NpcKind::Raider => (1.60, rgb(255, 184, 70)),
            NpcKind::Brute => (1.85, rgb(255, 104, 84)),
            NpcKind::Pirate | NpcKind::Gunner | NpcKind::Outlaw | NpcKind::Bandit => (1.62, rgb(255, 150, 74)),
            NpcKind::Skeleton => (1.55, rgb(214, 220, 236)),
            NpcKind::Whelp | NpcKind::Raptor | NpcKind::Spitter => (1.60, rgb(255, 120, 60)),
            NpcKind::Soldier => (1.95, rgb(255, 120, 110)),
            NpcKind::Mouse => (1.15, rgb(120, 200, 255)),
            NpcKind::Sawbot | NpcKind::Drone => (1.45, rgb(255, 150, 60)),
            NpcKind::Crab => (1.05, rgb(255, 130, 90)),
            NpcKind::Jelly => (1.45, rgb(230, 150, 255)),
            NpcKind::Gremlin => (1.05, rgb(150, 220, 90)),
            NpcKind::Buzzard => (1.45, rgb(255, 140, 110)),
            NpcKind::Clown => (1.62, rgb(255, 196, 60)),
            NpcKind::Hound => (1.20, rgb(120, 210, 255)),
            NpcKind::Rabbit => {
                // Everybody should know what the wand has done.
                let age = (rules.now - npc.since) as f32 / RABBIT_MS;
                if age < 1.0 {
                    let (at, scale) = (above.at(*spot, 2.3 + 0.6 * age), 0.56);
                    let (text, font) = ("Rabbit!", &fonts.plain);
                    let left = at.x - font.width(text) * scale / 2.0;
                    let alpha = ((1.0 - age) * 4.0).min(1.0);
                    for (x, y) in [(-2.0, -2.0), (2.0, -2.0), (-2.0, 2.0), (2.0, 2.0)] {
                        font.draw_scaled(&mut canvas, text, left + x, at.y + y, scale, [0.06, 0.0, 0.10, alpha]);
                    }
                    font.draw_scaled(&mut canvas, text, left, at.y, scale, [0.94 * light, 0.66 * light, light, alpha]);
                }
                continue;
            }
            // Only if there is something to be told.
            NpcKind::Zombie if npc.health < npc.kind.health() => (1.22, rgb(178, 206, 120)),
            _ => continue,
        };
        let wide = match npc.kind { NpcKind::Alien | NpcKind::Brute => 0.95, NpcKind::Zombie | NpcKind::Facehugger => 0.55, _ => 0.70 };
        bar(&mut canvas, above.at(*spot, high), above.wide(*spot) * wide, npc.health as f32 / npc.max_health as f32, lit(colour));
    }

    // --- What runs out ---
    if rules.is_deep_down() {
        for (player, spot) in rules.players.iter().zip(&spots.players).filter(|(p, _)| p.is_alive() && p.air < FULL_AIR * 95 / 100) {
            let is_low = player.air < LOW_AIR;
            // It blinks before it is too late.
            let colour = if !is_low { rgb(110, 214, 255) } else if rules.now / 220 % 2 == 0 { rgb(255, 84, 62) } else { rgb(255, 220, 210) };
            bar(&mut canvas, above.at(*spot, 1.42), above.wide(*spot) * if is_low { 0.95 } else { 0.70 }, player.air as f32 / FULL_AIR as f32, lit(colour));
        }
    }
    let mut time = |spot: Vec2, high: f32, seconds: f32, colour: Rgba| {
        let text = format!("{:.0}", seconds.max(0.0).ceil());
        let font = &fonts.plain;
        let scale = 0.56;
        let at = above.at(spot, high) + Vec2::new(-font.width(&text) * scale / 2.0, font.cap * scale + 5.0);
        for (x, y) in [(-2.0, 0.0), (2.0, 0.0), (0.0, -2.0), (0.0, 2.0)] {
            font.draw_scaled(&mut canvas, &text, at.x + x, at.y + y, scale, [0.0, 0.0, 0.0, 0.7]);
        }
        font.draw_scaled(&mut canvas, &text, at.x, at.y, scale, lit(colour));
    };
    if let Some(watch) = &rules.stopwatch {
        time(spots.players[watch.owner], 1.22, watch.left as f32 / 1000.0, rgb(255, 255, 255));
    }
    if let Some(feast) = &rules.feast {
        if feast.is_scary(rules.now) {
            time(spots.players[feast.glutton], 1.75, (feast.scared_until - rules.now) as f32 / 1000.0, rgb(110, 160, 255));
        }
        return feast_clock(&mut canvas, &fonts, feast, rules.now, light);
    }
    for (player, spot) in rules.players.iter().zip(&spots.players) {
        // Until it gets out, or lets go.
        let Some(since) = player.alien.filter(|_| player.is_alive()) else { continue };
        let left = [since + HUG_MS, since + BROOD_MS].into_iter().find(|t| *t > rules.now);
        if let Some(until) = left {
            time(*spot, 1.22, (until - rules.now) as f32 / 1000.0, rgb(168, 232, 70));
        }
    }
}
