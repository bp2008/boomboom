//! The ground of the co-op levels that are drawn: hills and banks with water or lava between them, decks that stand on
//! nothing, large things that cover several tiles, bridges, and the one way on that opens when the work is done.

use super::{
    scenery::put,
    stage::Stage,
    theme::{Land, Model},
};
use bevy::{asset::RenderAssetUsages, image::ImageSampler, mesh::{Indices, PrimitiveTopology}, prelude::*, render::render_resource::{Extent3d, TextureDimension, TextureFormat}};
use boomboom_rules::{Pos, Terrain, World as Rules};
use std::f32::consts::PI;

/// Corners of the ground to a tile.
const FINE: i32 = 5;
/// So many tiles around the board it is still made of those. Nobody sees what is further away.
const MARGIN: i32 = 16;
/// Lower than this outside of the board, a tile that belongs to it is no ground but something built.
const BUILT: f32 = -0.5;

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Uneven, from -1 to 1. The same place always gives the same.
pub fn bumps(p: Vec2) -> f32 {
    let wave = |a: f32, b: f32, c: f32| (p.x * a + p.y * b + c).sin();
    0.40 * wave(1.31, 0.47, 0.3) * wave(-0.38, 1.17, 1.9) + 0.35 * wave(2.13, -1.71, 4.1) + 0.25 * wave(3.7, 3.1, 2.2) * wave(-2.9, 4.3, 0.7)
}

/// How high the ground is everywhere, in tiles from the lower left corner of the board.
pub struct Relief<'a> {
    land: &'a Land,
    size: (i32, i32),
    terrain: Vec<Option<Terrain>>,
}

impl<'a> Relief<'a> {
    pub fn new(rules: &Rules, land: &'a Land) -> Self {
        let terrain = rules.squares().map(|(_, s)| (!s.is_outside).then_some(s.terrain)).collect();
        Relief { land, size: (rules.width, rules.height), terrain }
    }
    fn at(&self, x: i32, y: i32) -> Option<Terrain> {
        if !(0..self.size.0).contains(&x) || !(0..self.size.1).contains(&y) {
            return None;
        }
        self.terrain[(x * self.size.1 + y) as usize]
    }
    /// Without the board.
    pub fn beyond(&self, p: Vec2) -> f32 {
        self.land.beyond.map_or(-9.0, |beyond| beyond(p))
    }
    fn is_ground(&self, x: i32, y: i32) -> bool {
        matches!(self.at(x, y), Some(Terrain::Land | Terrain::Rock)) && self.beyond(Vec2::new(x as f32 + 0.5, y as f32 + 0.5)) > BUILT
    }
    pub fn height(&self, p: Vec2) -> f32 {
        // How far it is to the next tile somebody can stand on.
        let (x, y) = (p.x.floor() as i32, p.y.floor() as i32);
        let mut away = 9.0f32;
        for i in x - 2..=x + 2 {
            for k in y - 2..=y + 2 {
                if self.is_ground(i, k) {
                    let corner = Vec2::new(i as f32, k as f32);
                    away = away.min((corner - p).max(p - corner - 1.0).max(Vec2::ZERO).length());
                }
            }
        }
        if away <= 0.0 {
            return 0.0;
        }
        let is_deep = matches!(self.at(x, y), Some(Terrain::Deep | Terrain::Bridge));
        // The banks are not straight, but leave the tiles alone.
        let away = away * (1.0 + 0.28 * bumps(p * 2.3));
        let to = if is_deep { -self.land.depth } else { self.beyond(p) };
        let bank = if to < 0.0 { self.land.bank } else { 1.6 };
        to * smooth(0.0, bank, away)
    }

    fn place(&self, p: Vec2) -> Vec2 {
        Vec2::new(p.x - self.size.0 as f32 / 2.0, self.size.1 as f32 / 2.0 - p.y)
    }

    /// The ground in one mesh, if there is any.
    fn hills(&self) -> Option<Mesh> {
        self.land.beyond?;
        let (nx, ny) = ((self.size.0 + 2 * MARGIN) * FINE, (self.size.1 + 2 * MARGIN) * FINE);
        let spot = |i: i32, k: i32| Vec2::new(i as f32, k as f32) / FINE as f32 - MARGIN as f32;
        let row = nx + 1;
        let heights: Vec<f32> = (0..=ny).flat_map(|k| (0..=nx).map(move |i| (i, k))).map(|(i, k)| self.height(spot(i, k))).collect();
        let high = |i: i32, k: i32| heights[(k.clamp(0, ny) * row + i.clamp(0, nx)) as usize];
        let (mut positions, mut normals, mut uvs) = (vec![], vec![], vec![]);
        for k in 0..=ny {
            for i in 0..=nx {
                let (h, at) = (high(i, k), self.place(spot(i, k)));
                let slope = Vec2::new(high(i + 1, k) - high(i - 1, k), high(i, k + 1) - high(i, k - 1)) * FINE as f32 / 2.0;
                positions.push([at.x, h, at.y]);
                normals.push(Vec3::new(-slope.x, 1.0, slope.y).normalize().to_array());
                // So that the pattern is not drawn out on steep banks.
                uvs.push([(at.x + 0.5) / 4.0, (at.y + 0.5 - h) / 4.0]);
            }
        }
        let mut indices = vec![];
        for k in 0..ny {
            for i in 0..nx {
                let a = (k * row + i) as u32;
                let (b, c, d) = (a + 1, a + row as u32, a + row as u32 + 1);
                // What is far below the surface cannot be seen.
                if [(i, k), (i + 1, k), (i, k + 1), (i + 1, k + 1)].iter().all(|(i, k)| high(*i, *k) < self.land.level - 0.25) {
                    continue;
                }
                indices.extend([a, b, d, a, d, c]);
            }
        }
        Some(mesh(positions, normals, uvs, indices))
    }

    /// A flat floor that is as wide as each of its bands says.
    fn deck(&self, band: &[[Vec2; 2]]) -> Mesh {
        let (mut positions, mut uvs, mut indices) = (vec![], vec![], vec![]);
        for (i, ends) in band.iter().enumerate() {
            for p in ends {
                let at = self.place(*p);
                positions.push([at.x, 0.0, at.y]);
                uvs.push([(at.x + 0.5) / 4.0, (at.y + 0.5) / 4.0]);
            }
            if i > 0 {
                let a = 2 * i as u32 - 2;
                indices.extend([a, a + 2, a + 3, a, a + 3, a + 1]);
            }
        }
        let normals = vec![[0.0, 1.0, 0.0]; positions.len()];
        mesh(positions, normals, uvs, indices)
    }

    pub fn meshes(&self) -> Vec<Mesh> {
        self.hills().into_iter().chain(self.land.decks.iter().map(|band| self.deck(band))).collect()
    }

    /// For what is in the water: how close it is to the shore (red), and whether it flows there (green). Then half the
    /// size of the part of the world that this is about.
    pub fn shore(&self) -> (Image, Vec2) {
        const DOTS: i32 = 4;
        let (w, h) = ((self.size.0 + 2 * MARGIN) * DOTS, (self.size.1 + 2 * MARGIN) * DOTS);
        // From the top, as pictures are.
        let spot = |i: i32, k: i32| Vec2::new((i as f32 + 0.5) / DOTS as f32 - MARGIN as f32, (self.size.1 + MARGIN) as f32 - (k as f32 + 0.5) / DOTS as f32);
        let is_dry = |p: Vec2| {
            let on_deck = self.land.decks.iter().any(|band| {
                band.windows(2).any(|w| {
                    let share = (p.x - w[0][0].x) / (w[1][0].x - w[0][0].x);
                    (0.0..=1.0).contains(&share) && {
                        let [a, b] = [0, 1].map(|k| w[0][k].y.lerp(w[1][k].y, share));
                        (a.min(b)..=a.max(b)).contains(&p.y)
                    }
                })
            });
            on_deck || self.land.beyond.is_some() && self.height(p) > self.land.level
        };
        let mut away: Vec<f32> = (0..h).flat_map(|k| (0..w).map(move |i| (i, k))).map(|(i, k)| if is_dry(spot(i, k)) { 0.0 } else { 99.0 }).collect();
        // Once over it from each corner gives how far away the next dry dot is.
        let mut look = |i: i32, k: i32, from: [(i32, i32, f32); 4]| {
            for (di, dk, far) in from {
                if (0..w).contains(&(i + di)) && (0..h).contains(&(k + dk)) {
                    let there = away[((k + dk) * w + i + di) as usize] + far;
                    let here = &mut away[(k * w + i) as usize];
                    *here = here.min(there);
                }
            }
        };
        let far = std::f32::consts::SQRT_2;
        for k in 0..h {
            (0..w).for_each(|i| look(i, k, [(-1, 0, 1.0), (0, -1, 1.0), (-1, -1, far), (1, -1, far)]));
            (0..w).rev().for_each(|i| look(i, k, [(1, 0, 1.0), (0, -1, 1.0), (-1, -1, far), (1, -1, far)]));
        }
        for k in (0..h).rev() {
            (0..w).for_each(|i| look(i, k, [(-1, 0, 1.0), (0, 1, 1.0), (-1, 1, far), (1, 1, far)]));
            (0..w).rev().for_each(|i| look(i, k, [(1, 0, 1.0), (0, 1, 1.0), (-1, 1, far), (1, 1, far)]));
        }
        let data = away
            .iter()
            .enumerate()
            .flat_map(|(n, away)| {
                let p = spot(n as i32 % w, n as i32 / w);
                let flows = self.land.flows.is_some_and(|flows| flows(p));
                [((1.0 - away / DOTS as f32 / 2.5).clamp(0.0, 1.0) * 255.0) as u8, u8::from(flows) * 255]
            })
            .collect();
        let extent = Extent3d { width: w as u32, height: h as u32, depth_or_array_layers: 1 };
        let mut image = Image::new(extent, TextureDimension::D2, data, TextureFormat::Rg8Unorm, RenderAssetUsages::default());
        image.sampler = ImageSampler::linear();
        (image, Vec2::new(w as f32, h as f32) / DOTS as f32 / 2.0)
    }
}

fn mesh(positions: Vec<[f32; 3]>, normals: Vec<[f32; 3]>, uvs: Vec<[f32; 2]>, indices: Vec<u32>) -> Mesh {
    let tangents = vec![[1.0f32, 0.0, 0.0, -1.0]; positions.len()];
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
        .with_inserted_attribute(Mesh::ATTRIBUTE_TANGENT, tangents)
        .with_inserted_indices(Indices::U32(indices))
}

/// Something as large as a few tiles: its lower left corner, and how wide and high it is.
pub fn rocks(rules: &Rules) -> Vec<(Pos, (i32, i32))> {
    let is_rock = |x: i32, y: i32| rules.square(Pos::new(x, y)).is_some_and(|s| s.terrain == Terrain::Rock);
    let corners = rules.squares().map(|(p, _)| p).filter(|p| is_rock(p.x, p.y) && !is_rock(p.x - 1, p.y) && !is_rock(p.x, p.y - 1));
    corners
        .map(|p| {
            let wide = (1..).find(|k| !is_rock(p.x + k, p.y)).unwrap_or(1);
            let high = (1..).find(|k| !is_rock(p.x, p.y + k)).unwrap_or(1);
            (p, (wide, high))
        })
        .collect()
}

/// The way on. It turns around its edge at the origin, away from the viewer, until it lies there.
#[derive(Component)]
pub struct Gate {
    home: Transform,
    lifted: f32,
}

/// How long it takes to come down.
const COMES_DOWN: f32 = 1.3;

/// Everything that stands on the ground because the drawing of the stage says so.
pub fn furnish(commands: &mut Commands, stage: &Stage, root: Entity, rules: &Rules, land: &Land) {
    for (corner, size) in rocks(rules) {
        let fits: Vec<&Model> = land.rocks.iter().filter(|(s, _)| *s == size).map(|(_, m)| m).collect();
        let (model, stretch) = match fits.len() {
            0 => (&land.rocks[0].1, Vec3::new(size.0 as f32 / land.rocks[0].0.0 as f32, 1.0, size.1 as f32 / land.rocks[0].0.1 as f32)),
            n => (fits[(corner.x + corner.y) as usize % n], Vec3::ONE),
        };
        let middle = Vec2::new(corner.x as f32 + (size.0 - 1) as f32 / 2.0, corner.y as f32 + (size.1 - 1) as f32 / 2.0);
        put(commands, root, model, Transform::from_translation(stage.place(middle)).with_scale(stretch), true, true);
    }
    let gate = land.gate.as_ref();
    let is_bridge = |p: Pos| rules.square(p).is_some_and(|s| !s.is_outside && s.terrain == Terrain::Bridge);
    if let Some(bridge) = &land.bridge {
        for (p, _) in rules.squares().filter(|(p, _)| is_bridge(*p)) {
            if gate.is_some_and(|g| g.covers.contains(Vec2::new(p.x as f32 + 0.5, p.y as f32 + 0.5))) {
                continue;
            }
            // From side to side, unless there is land above or below.
            let is_dry = |p: Pos| rules.square(p).is_some_and(|s| !s.is_outside && matches!(s.terrain, Terrain::Land | Terrain::Rock));
            let mut ends = [(1, 0), (0, 1)].map(|(dx, dy)| {
                let far = |way: i32| (1..9).find(|k| !is_bridge(Pos::new(p.x + dx * k * way, p.y + dy * k * way))).map(|k| Pos::new(p.x + dx * k * way, p.y + dy * k * way));
                [far(1), far(-1)].into_iter().flatten().filter(|p| is_dry(*p)).count()
            });
            ends[0] += 1;
            let turn = if ends[1] > ends[0] || ends[1] == 2 && ends[0] < 3 { PI / 2.0 } else { 0.0 };
            put(commands, root, bridge, Transform::from_translation(stage.middle(p)).with_rotation(Quat::from_rotation_y(turn)), true, true);
        }
    }
    if let Some(gate) = gate {
        let home = Transform::from_translation(stage.place(gate.at)).with_rotation(Quat::from_rotation_y(gate.turn));
        let entity = put(commands, root, &gate.model, home, true, true);
        commands.entity(entity).insert(Gate { home, lifted: gate.lifted });
    }
}

/// The way on comes down.
pub fn open(stage: Res<Stage>, round: Res<crate::round::Round>, mut gates: Query<(&Gate, &mut Transform)>) {
    let Some((rules, coop)) = round.rules.as_ref().and_then(|r| Some((r, r.coop.as_ref()?))) else { return };
    if !stage.is_shown() {
        return;
    }
    let t = coop.opened.map_or(0.0, |since| ((rules.now - since) as f32 / 1000.0 / COMES_DOWN).max(0.0));
    // Falls, and springs back a little.
    let down = if t < 1.0 { t * t } else { 1.0 - 0.07 * ((t - 1.0) * 14.0).sin().abs() * (-(t - 1.0) * 6.0).exp() };
    for (gate, mut place) in &mut gates {
        *place = gate.home * Transform::from_rotation(Quat::from_rotation_x(gate.lifted * (1.0 - down)));
    }
}
