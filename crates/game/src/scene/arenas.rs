//! What is around those levels where everybody plays against everybody at a place of the co-op levels. Their boards can
//! have any size, so all of it is put together for the one at hand: rows of things along its sides, and whatever has to
//! be made to measure. The places themselves are beside those they come from, such as [`super::pirates::arena`].
//!
//! Here, unlike with [`Placed::at`], all places are in tiles from the lower left corner of the board.

use super::theme::{Draft, Fitted, Placed, RawModel, Scenery};
use bevy::prelude::*;
use boomboom_rules::{Pos, Terrain, World as Rules};

/// How large a board is.
pub fn size(rules: &Rules) -> Vec2 {
    Vec2::new(rules.width as f32, rules.height as f32)
}

/// Takes everything away that belongs to the board of the co-op level, and puts this there instead.
pub fn fitted(mut draft: Draft, stock: Vec<RawModel>, fit: fn(&Rules) -> Fitted) -> Draft {
    let around: &mut Scenery<RawModel> = draft.scenery.as_mut().expect("it has some");
    (around.pieces, around.stock, around.fit) = (vec![], stock, Some(fit));
    let land = around.land.as_mut().expect("they all have some");
    (land.beyond, land.gate) = (None, None);
    land.decks.clear();
    land.rocks.clear();
    draft
}

/// A model of the stock, and how much room it needs to each side.
pub fn thing(model: usize, clear: f32) -> Placed<usize> {
    Placed { model, at: Vec2::ZERO, turn: 0.0, size: 1.0, clear, opens: None }
}
impl<M> Placed<M> {
    pub fn turned(self, turn: f32) -> Self {
        Placed { turn, ..self }
    }
    pub fn scaled(self, size: f32) -> Self {
        Placed { size, ..self }
    }
    /// Only so far from its place in a row.
    pub fn off(self, x: f32, y: f32) -> Self {
        Placed { at: self.at + Vec2::new(x, y), ..self }
    }
    pub fn at(self, x: f32, y: f32) -> Self {
        // The place of a tile is that of its middle.
        self.off(x - 0.5, y - 0.5)
    }
}

/// As many of these as there is room for on the way from one place to the other. The first one is in the middle, and
/// the others follow to both sides. On long ways they come again.
pub fn row(things: &[Placed<usize>], from: Vec2, to: Vec2) -> Vec<Placed<usize>> {
    let long = from.distance(to);
    let mut line: Vec<&Placed<usize>> = vec![];
    let mut taken = 0.0;
    for (k, thing) in things.iter().cycle().take(200).enumerate() {
        if taken + 2.0 * thing.clear > long {
            // Something smaller may still fit.
            if k >= things.len() || line.len() > 2 { break } else { continue }
        }
        taken += 2.0 * thing.clear;
        line.insert(if k % 2 == 0 { line.len() } else { 0 }, thing);
    }
    let gap = (long - taken) / line.len().max(1) as f32;
    let mut along = 0.0;
    line.into_iter().map(|thing| {
        along += gap / 2.0 + thing.clear;
        let at = from.lerp(to, along / long);
        along += gap / 2.0 + thing.clear;
        thing.with(thing.model).at(at.x, at.y)
    }).collect()
}

/// A board that is higher than wide leaves much room to its sides. This fills it: columns of things that are so far
/// apart, the first of them at this distance from the board.
pub fn aside(size: Vec2, first: f32, apart: f32, things: &[Placed<usize>]) -> Vec<Placed<usize>> {
    let seen = (0.95 * (size.y + 4.0) - size.x / 2.0).max(0.0);
    let columns = (0..).map(|k| first + apart * k as f32).take_while(|x| *x < seen);
    columns.enumerate().flat_map(|(k, x)| [-x, size.x + x].into_iter().enumerate().flat_map(move |(side, x)| {
        // They never begin with the same one next to each other.
        let mut things: Vec<Placed<usize>> = things.iter().map(|t| t.with(t.model)).collect();
        let count = things.len();
        things.rotate_left((k * 2 + side + 1) % count);
        let shift = if k % 2 == 0 { 0.0 } else { 1.6 };
        row(&things, Vec2::new(x, shift - 1.5), Vec2::new(x, size.y + 1.0 + shift))
    })).collect()
}

/// The ground between those lines of water that go right across a board, each from its first tile to the one after its
/// last. The lines are columns, or else rows.
pub fn strips(rules: &Rules, columns: bool) -> Vec<(i32, i32)> {
    let (count, long) = if columns { (rules.width, rules.height) } else { (rules.height, rules.width) };
    let is_water = |line: i32| (0..long).all(|k| {
        let pos = if columns { Pos::new(line, k) } else { Pos::new(k, line) };
        rules.square(pos).is_some_and(|s| matches!(s.terrain, Terrain::Deep | Terrain::Bridge))
    });
    let mut strips: Vec<(i32, i32)> = vec![];
    for line in (0..count).filter(|line| !is_water(*line)) {
        match strips.last_mut() {
            Some((_, to)) if *to == line => *to += 1,
            _ => strips.push((line, line + 1)),
        }
    }
    strips
}

/// The tiles at the edge where nobody can walk: the middle of that edge, and which way leads out of the board.
pub fn mouths(rules: &Rules) -> Vec<(Vec2, Vec2)> {
    let is_deep = |p: Pos| rules.square(p).is_some_and(|s| s.terrain == Terrain::Deep);
    let ways = [(0, 1), (0, -1), (1, 0), (-1, 0)];
    let edges = rules.squares().map(|(p, _)| p).filter(|p| is_deep(*p)).flat_map(|p| ways.map(|way| (p, way)));
    edges
        .filter(|(p, (dx, dy))| rules.square(Pos::new(p.x + dx, p.y + dy)).is_none())
        .map(|(p, (dx, dy))| {
            let out = Vec2::new(dx as f32, dy as f32);
            (Vec2::new(p.x as f32, p.y as f32) + 0.5 + out * 0.5, out)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::theme::{apart, draft};
    use boomboom_rules::{Config, Level};

    #[test]
    fn rows_are_as_long_as_they_should_be() {
        let things = [thing(0, 2.0), thing(1, 1.0), thing(2, 0.5)];
        for long in 1..60 {
            let row = row(&things, Vec2::ZERO, Vec2::X * long as f32);
            assert_eq!(row.is_empty(), long < 1);
            for pair in row.windows(2) {
                assert!(pair[1].at.x - pair[0].at.x >= pair[0].clear + pair[1].clear - 0.001);
            }
            assert!(row.iter().all(|p| p.at.x + 0.5 >= p.clear - 0.001 && p.at.x + 0.5 <= long as f32 - p.clear + 0.001));
        }
    }

    /// For boards of every shape there is a floor below all tiles, and nothing stands on them.
    #[test]
    fn everything_fits_around_every_board() {
        for level in Level::ALL.into_iter().filter(|l| l.is_arena()) {
            let around = draft(level).scenery.unwrap();
            for (width, height) in [(3, 3), (5, 5), (9, 7), (21, 11), (11, 21), (13, 13), (31, 17), (45, 9), (7, 35)] {
                let rules = Rules::new(Config { level, players: 2, width, height, ..Config::default() }, 5);
                let fitted = around.fit.unwrap()(&rules);
                for p in apart(&fitted.spots) {
                    assert!(p.model < around.stock.len(), "{level:?}");
                    let at = p.at + 0.5;
                    let away = (-at).max(at - size(&rules)).max_element();
                    // What has no size may be in the water.
                    assert!(p.clear == 0.0 || away > 0.3, "{level:?} {width} by {height}: {} at {at}", p.model);
                }
                for (pos, _) in rules.squares().filter(|(_, s)| s.terrain == Terrain::Land) {
                    let middle = Vec2::new(pos.x as f32, pos.y as f32) + 0.5;
                    let is_on = |deck: &Vec<[Vec2; 2]>| deck.windows(2).any(|w| {
                        let share = (middle.x - w[0][0].x) / (w[1][0].x - w[0][0].x).max(0.001);
                        (0.0..=1.0).contains(&share) && (w[0][0].y.lerp(w[1][0].y, share) + 0.4..w[0][1].y.lerp(w[1][1].y, share) - 0.4).contains(&middle.y)
                    });
                    assert!(fitted.beyond.is_some() || fitted.decks.iter().any(is_on), "{level:?} {width} by {height}: {pos:?}");
                }
            }
        }
    }
}
