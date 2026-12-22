//! Finds the way for heat-seeking missiles.
//!
//! Many routes are equally short, and which one a missile takes should match the original. That
//! depends on the order in which its search looked at tiles, so the search and its heap are kept
//! step for step the same as in the original (PathFinderFast, by Gustavo Franco).

use crate::{Pos, Tile, World};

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

/// The tiles from `start` to `end`, including both. Just `[start]` if there is no way.
pub fn find(world: &World, start: Pos, end: Pos) -> Vec<Pos> {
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
            let step = match world.square(next).map(|s| s.tile) {
                Some(Tile::Empty) => 1,
                Some(Tile::Block | Tile::Hammered) => BLOCK_COST,
                Some(Tile::Barrier) | None => continue,
            };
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
