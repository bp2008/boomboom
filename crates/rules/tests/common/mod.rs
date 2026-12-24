//! Scripted rounds, shared by the comparison with the Java game and the game's screenshot tool.

use boomboom_rules::{Config, Dir, Event, ItemKind, Level, PlayerInput, Pos, Rng, World};

struct Fnv(u64);
impl Fnv {
    fn add(&mut self, v: u64) {
        for b in v.to_le_bytes() {
            self.0 = (self.0 ^ b as u64).wrapping_mul(0x100_0000_01b3);
        }
    }
}

#[derive(Default)]
pub struct Pad {
    pub input: PlayerInput,
    ticks_left: i32,
}

/// Mashes buttons at random. The original was played with the same choices.
pub fn script(bot: &mut Rng, p: &mut Pad) {
    p.input.tapped = None;
    p.ticks_left -= 1;
    if p.ticks_left < 0 {
        p.ticks_left = 20 + bot.below(120) as i32;
        p.input = PlayerInput::default();
        if bot.below(5) == 0 {
            p.input.stick_x = 25 * (bot.below(9) as i8 - 4);
            p.input.stick_y = 25 * (bot.below(9) as i8 - 4);
        } else {
            let dir = bot.below(5) as usize;
            if dir < 4 {
                p.input.held[dir] = true;
                p.input.tapped = Some(Dir::ALL[dir]);
            }
            if bot.below(4) == 0 {
                p.input.held[bot.below(4) as usize] = true;
            }
        }
        p.input.face = (bot.below(8) == 0).then(|| Dir::ALL[bot.below(4) as usize]);
        p.input.use_held = bot.below(2) == 0;
    }
    p.input.bomb = bot.below(100) == 0;
    p.input.use_item = bot.below(60) == 0;
}

/// Calls `each` with the step number, the running checksum and the game after every step.
pub fn play(line: &str, mut each: impl FnMut(usize, u64, &World)) {
    let n: Vec<u64> = line.split(" |").next().unwrap().split(' ').map(|v| v.parse().unwrap()).collect();
    let [seed, level, players, veteran, extras, width, height, ticks] = n[..] else { panic!("bad line: {line}") };
    let mut world = World::new(
        Config {
            level: Level::ALL[level as usize],
            players: players as usize,
            width: width as i32,
            height: height as i32,
            veteran: veteran == 1,
            smooth: false,
            experiments: Default::default(),
            rates: Default::default(),
            bots: Default::default(),
        },
        seed,
    );
    world.follow_original();
    let mut bot = Rng::new(!seed);
    let mut pads: Vec<Pad> = (0..players).map(|_| Pad::default()).collect();
    let mut running = Fnv(0xcbf2_9ce4_8422_2325);
    for tick in 1..=ticks as usize {
        pads.iter_mut().for_each(|p| script(&mut bot, p));
        if extras == 1 && tick % 100 == 0 {
            let pos = Pos::new(bot.below(width as u32) as i32, bot.below(height as u32) as i32);
            world.place_item(pos, ItemKind::ALL[1 + bot.below(25) as usize]);
        }
        if extras == 1 && tick % 2000 == 0 {
            world.players.iter_mut().for_each(|p| p.health = 100);
        }
        let inputs: Vec<PlayerInput> = pads.iter().map(|p| p.input).collect();
        world.step(&inputs);
        running.add(world.checksum());
        for e in &world.events {
            match e {
                Event::Sound(s) => running.add(*s as u64),
                Event::FuseLit(_) => running.add(100),
                Event::FuseOut(_) | Event::Picked(..) => {}
            }
        }
        each(tick, running.0, &world);
    }
}

pub const GAMES: &str = include_str!("../java_games.txt");
