//! Finds the way for heat-seeking missiles.
//!
//! Many routes are equally short, and which one a missile takes should match the original. That
//! depends on the order in which its search looked at tiles, so the search and its heap are kept
//! step for step the same as in the original (PathFinderFast, by Gustavo Franco).

use crate::{Dir, Pos, Square, Tile, World};
use std::{cmp::Reverse, collections::BinaryHeap};

/// Going through a block costs as much as a detour of this many tiles.
const BLOCK_COST: i32 = 15;

#[derive(Clone, Copy, PartialEq)]
enum Mark {
    New,
    Open,
    Closed,
}

#[derive(Clone, Copy)]
struct Node {
    total: i32,
    cost: i32,
    parent: Pos,
    mark: Mark,
}

fn missile_cost(square: &Square) -> Option<i32> {
    match square.tile {
        Tile::Empty => Some(1),
        Tile::Block | Tile::Hammered => Some(BLOCK_COST),
        Tile::Barrier => None,
    }
}

/// The tiles from `start` to `end`, including both. Just `[start]` if there is no way.
pub fn find(world: &World, start: Pos, end: Pos) -> Vec<Pos> {
    find_by(world, start, end, missile_cost)
}

/// The same, but of all the ways that are equally short this is one with the fewest turns, counting the one from
/// `heading` if there is one. Smooth missiles get faster on straight stretches, so they look for them.
pub fn straightest(world: &World, start: Pos, end: Pos, heading: Option<Dir>) -> Vec<Pos> {
    if start == end {
        return vec![start];
    }
    // Each tile once for every direction that one can come from.
    let index = |p: Pos, way: usize| (p.y * world.width + p.x) as usize * 4 + way;
    const FAR: u64 = u64::MAX;
    // A tile more is worse than any number of turns.
    const TILE: u64 = 1 << 20;
    let mut best = vec![(FAR, start, 0usize); (world.width * world.height) as usize * 4];
    let mut open = BinaryHeap::new();
    for (way, dir) in Dir::ALL.into_iter().enumerate() {
        let turn = u64::from(heading.is_some_and(|h| h != dir));
        best[index(start, way)].0 = turn;
        open.push(Reverse((turn, start.y, start.x, way)));
    }
    while let Some(Reverse((cost, y, x, way))) = open.pop() {
        let here = Pos::new(x, y);
        if cost > best[index(here, way)].0 {
            continue;
        }
        if here == end {
            let (mut path, mut at, mut way) = (vec![end], end, way);
            while at != start {
                (_, at, way) = best[index(at, way)];
                path.push(at);
            }
            path.reverse();
            return path;
        }
        for (to, dir) in Dir::ALL.into_iter().enumerate() {
            let next = here + dir;
            // At the start each direction has been counted already.
            if here == start && to != way {
                continue;
            }
            let Some(step) = world.square(next).and_then(missile_cost) else { continue };
            let cost = cost + step as u64 * TILE + u64::from(to != way);
            if cost < best[index(next, to)].0 {
                best[index(next, to)] = (cost, here, way);
                open.push(Reverse((cost, next.y, next.x, to)));
            }
        }
    }
    vec![start]
}

/// The same for something that has its own idea of what a tile costs. Nothing costs less than 1, and
/// `None` can't be entered at all.
pub fn find_by(world: &World, start: Pos, end: Pos, cost: impl Fn(&Square) -> Option<i32>) -> Vec<Pos> {
    find_at(world, start, end, |_, square| cost(square))
}

/// The same if it also matters where the tile is.
pub fn find_at(world: &World, start: Pos, end: Pos, cost: impl Fn(Pos, &Square) -> Option<i32>) -> Vec<Pos> {
    let index = |p: Pos| (p.y * world.width + p.x) as usize;
    let mut nodes = vec![Node { total: 0, cost: 0, parent: start, mark: Mark::New }; (world.width * world.height) as usize];
    nodes[index(start)] = Node { total: 1, cost: 0, parent: start, mark: Mark::Open };
    let mut open = Heap(vec![start]);

    while let Some(here) = open.pop(|p| nodes[index(p)].total) {
        if nodes[index(here)].mark == Mark::Closed {
            continue;
        }
        if here == end {
            let mut path = vec![end];
            let mut at = end;
            while at != start {
                at = nodes[index(at)].parent;
                path.push(at);
            }
            path.reverse();
            return path;
        }
        for (dx, dy) in [(0, -1), (1, 0), (0, 1), (-1, 0)] {
            let next = Pos::new(here.x + dx, here.y + dy);
            let Some(step) = world.square(next).and_then(|s| cost(next, s)) else { continue };
            let cost = nodes[index(here)].cost + step;
            let node = &mut nodes[index(next)];
            if node.mark != Mark::New && node.cost <= cost {
                continue;
            }
            let guess = (next.x - end.x).abs().max((next.y - end.y).abs());
            *node = Node { total: cost + guess, cost, parent: here, mark: Mark::Open };
            open.push(next, |p| nodes[index(p)].total);
        }
        nodes[index(here)].mark = Mark::Closed;
    }
    vec![start]
}

/// The first step on the shortest way to the nearest tile that `is_goal` likes, through tiles that `enter` lets
/// through. `None` if there is no such tile, or it is this one.
pub fn nearest(world: &World, start: Pos, enter: impl Fn(Pos) -> bool, is_goal: impl Fn(Pos) -> bool) -> Option<Dir> {
    if is_goal(start) {
        return None;
    }
    search(world, start, enter, |p| is_goal(p).then_some(0)).filter(|(best, _)| *best == 0).map(|(_, dir)| dir)
}

/// The first step on the way to `end`, or if there is no way, to where one gets closest to it.
pub fn toward(world: &World, start: Pos, end: Pos, enter: impl Fn(Pos) -> bool) -> Option<Dir> {
    if start == end {
        return None;
    }
    let (best, dir) = search(world, start, enter, |p| Some(p.distance(end)))?;
    (best < start.distance(end)).then_some(dir)
}

/// Looks at all tiles that can be reached, the closest first. Gives the one with the lowest score and the way there,
/// and is done at once with a score of 0.
fn search(world: &World, start: Pos, enter: impl Fn(Pos) -> bool, score: impl Fn(Pos) -> Option<i32>) -> Option<(i32, Dir)> {
    let index = |p: Pos| (p.x * world.height + p.y) as usize;
    let mut first: Vec<Option<Dir>> = vec![None; (world.width * world.height) as usize];
    let mut queue = vec![start];
    let mut best: Option<(i32, Dir)> = None;
    let mut at = 0;
    while let Some(here) = queue.get(at).copied() {
        at += 1;
        for dir in Dir::ALL {
            let next = here + dir;
            if next == start || world.square(next).is_none() || first[index(next)].is_some() || !enter(next) {
                continue;
            }
            let way = first[index(here)].unwrap_or(dir);
            first[index(next)] = Some(way);
            if let Some(score) = score(next)
                && best.is_none_or(|(b, _)| score < b)
            {
                best = Some((score, way));
                if score == 0 {
                    return best;
                }
            }
            queue.push(next);
        }
    }
    best
}

/// A binary heap, smallest first. The standard library's breaks ties differently.
struct Heap(Vec<Pos>);

impl Heap {
    fn push(&mut self, p: Pos, key: impl Fn(Pos) -> i32) {
        self.0.push(p);
        let mut i = self.0.len() - 1;
        while i > 0 {
            let up = (i - 1) / 2;
            if key(self.0[i]) >= key(self.0[up]) {
                break;
            }
            self.0.swap(i, up);
            i = up;
        }
    }

    fn pop(&mut self, key: impl Fn(Pos) -> i32) -> Option<Pos> {
        let last = self.0.len().checked_sub(1)?;
        self.0.swap(0, last);
        let top = self.0.pop();
        let mut i = 0;
        loop {
            let mut least = i;
            for child in [2 * i + 1, 2 * i + 2] {
                if child < self.0.len() && key(self.0[least]) > key(self.0[child]) {
                    least = child;
                }
            }
            if least == i {
                return top;
            }
            self.0.swap(i, least);
            i = least;
        }
    }
}
