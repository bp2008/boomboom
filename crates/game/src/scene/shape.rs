//! Modelling in code. Everything built with [`Shape`] shares one material, whose texture is a chart of
//! paints from dark to light, so that whole forests are drawn in one go.

use bevy::{
    asset::RenderAssetUsages,
    image::{ImageFilterMode, ImageSampler, ImageSamplerDescriptor},
    mesh::{Indices, PrimitiveTopology},
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};
use std::{collections::HashMap, f32::consts::TAU};

struct Look {
    dark: [u8; 3],
    light: [u8; 3],
    rough: f32,
    metal: f32,
}

macro_rules! paints {
    ($($name:ident $dark:tt $light:tt $rough:literal $metal:literal)*) => {
        #[derive(Clone, Copy, PartialEq, Debug)]
        pub enum Paint { $($name),* }
        const LOOKS: &[Look] = &[$(Look { dark: $dark, light: $light, rough: $rough, metal: $metal }),*];
    };
}

paints! {
    // Forest.
    LeafBright [30, 78, 8] [168, 226, 70] 0.6 0.0
    LeafDeep [6, 50, 28] [52, 158, 92] 0.55 0.0
    LeafTeal [14, 74, 62] [128, 214, 182] 0.55 0.0
    LeafWarm [96, 62, 8] [236, 186, 52] 0.6 0.0
    Grass [34, 74, 6] [138, 186, 34] 0.7 0.0
    Bark [44, 24, 12] [138, 90, 52] 0.9 0.0
    Rings [138, 66, 18] [250, 204, 130] 0.6 0.0
    Moss [38, 62, 10] [128, 152, 40] 0.95 0.0
    Petal [216, 206, 220] [255, 255, 255] 0.6 0.0
    Berry [120, 6, 10] [232, 36, 30] 0.25 0.0
    Pink [170, 26, 92] [255, 128, 184] 0.5 0.0
    Yellow [214, 140, 10] [255, 226, 70] 0.5 0.0
    Violet [70, 40, 160] [160, 130, 250] 0.5 0.0
    // Stone.
    Stone [58, 58, 60] [158, 156, 150] 0.85 0.0
    Coal [22, 21, 22] [92, 88, 88] 0.7 0.0
    Rust [74, 28, 8] [206, 108, 48] 0.9 0.0
    Plum [36, 12, 48] [118, 62, 138] 0.75 0.0
    Amethyst [90, 20, 150] [226, 150, 255] 0.12 0.0
    Sandstone [116, 62, 30] [238, 174, 110] 0.9 0.0
    Hollow [4, 3, 3] [20, 14, 12] 1.0 0.0
    // Desert.
    Gold [150, 92, 18] [255, 222, 128] 0.34 0.45
    Cactus [8, 48, 16] [84, 160, 62] 0.6 0.0
    Spine [200, 180, 130] [255, 246, 214] 0.7 0.0
    Bone [150, 134, 104] [250, 240, 214] 0.7 0.0
    Straw [104, 70, 28] [214, 168, 88] 0.9 0.0
    // Snow.
    Snow [190, 212, 244] [255, 255, 255] 0.75 0.0
    Needle [8, 44, 30] [58, 122, 72] 0.7 0.0
    Facet [60, 104, 128] [255, 255, 255] 0.1 0.0
    Carrot [190, 74, 8] [255, 150, 40] 0.6 0.0
    // Retro, in the colours of old home computers.
    Brick8 [84, 84, 86] [176, 176, 178] 0.7 0.0
    Green8 [0, 92, 0] [70, 200, 50] 0.8 0.0
    Brown8 [110, 60, 20] [170, 104, 44] 0.8 0.0
    Red8 [176, 20, 20] [250, 70, 50] 0.6 0.0
    White8 [196, 196, 206] [255, 255, 255] 0.7 0.0
    Coin8 [214, 150, 0] [255, 222, 60] 0.35 0.6
    // The club.
    Mirror [0, 0, 0] [0, 0, 0] 0.16 0.55
    Cabinet [40, 24, 14] [128, 84, 48] 0.45 0.0
    Cone [34, 22, 14] [120, 88, 58] 0.6 0.0
    Rubber [10, 10, 12] [54, 52, 56] 0.45 0.0
    Copper [150, 60, 20] [255, 176, 110] 0.16 1.0
    Chrome [120, 124, 136] [240, 244, 255] 0.18 1.0
}

const SHADES: usize = 64;
/// Rows per paint, so that neighbours never mix.
const ROWS: usize = 4;

/// The chart of all paints: their colours, and how rough and metallic they are.
pub fn chart() -> [Image; 2] {
    let (mut colour, mut surface) = (vec![], vec![]);
    for (i, look) in LOOKS.iter().enumerate() {
        for _ in 0..ROWS {
            for s in 0..SHADES {
                let t = s as f32 / (SHADES - 1) as f32;
                let c: [u8; 3] = if i == Paint::Mirror as usize {
                    // From teal over blue and purple to magenta, with a little gold, as in the original.
                    const STOPS: [[f32; 3]; 6] =
                        [[0.35, 0.80, 0.78], [0.62, 0.70, 0.98], [0.52, 0.36, 0.86], [0.94, 0.36, 0.92], [0.98, 0.78, 0.94], [0.92, 0.80, 0.42]];
                    let (i, f) = ((t * 4.999) as usize, (t * 4.999).fract());
                    std::array::from_fn(|k| (STOPS[i][k].lerp(STOPS[i + 1][k], f) * 255.0) as u8)
                } else {
                    std::array::from_fn(|k| (look.dark[k] as f32).lerp(look.light[k] as f32, t) as u8)
                };
                colour.extend([c[0], c[1], c[2], 255]);
                surface.extend([0, (look.rough * 255.0) as u8, (look.metal * 255.0) as u8, 255]);
            }
        }
    }
    let image = |data, format| {
        let size = Extent3d { width: SHADES as u32, height: (LOOKS.len() * ROWS) as u32, depth_or_array_layers: 1 };
        let mut image = Image::new(size, TextureDimension::D2, data, format, RenderAssetUsages::RENDER_WORLD);
        image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
            mag_filter: ImageFilterMode::Linear,
            min_filter: ImageFilterMode::Linear,
            ..default()
        });
        image
    };
    [image(colour, TextureFormat::Rgba8UnormSrgb), image(surface, TextureFormat::Rgba8Unorm)]
}

fn on_chart(paint: Paint, shade: f32) -> [f32; 2] {
    let s = SHADES as f32;
    [(0.5 + shade.clamp(0.0, 1.0) * (s - 1.0)) / s, (paint as usize as f32 + 0.5) / LOOKS.len() as f32]
}

/// Light from above, with a little darkness towards the ground.
pub fn lit(low: f32, high: f32, normal: Vec3) -> f32 {
    low + (high - low) * (normal.y * 0.5 + 0.5)
}

#[derive(Default, Clone)]
pub struct Shape {
    positions: Vec<Vec3>,
    normals: Vec<Vec3>,
    uvs: Vec<[f32; 2]>,
    indices: Vec<u32>,
}

impl Shape {
    /// Three or four corners, counterclockwise as seen from the front.
    fn face(&mut self, corners: &[Vec3], normals: &[Vec3], paint: Paint, shades: &[f32]) {
        let base = self.positions.len() as u32;
        self.positions.extend(corners);
        self.normals.extend(normals);
        self.uvs.extend(shades.iter().map(|s| on_chart(paint, *s)));
        for k in 1..corners.len() as u32 - 1 {
            // Those with two corners in one place are not worth drawing.
            let [a, b, c] = [0, k, k + 1].map(|i| corners[i as usize]);
            if (b - a).cross(c - a).length_squared() > 1e-14 {
                self.indices.extend([base, base + k, base + k + 1]);
            }
        }
    }

    pub fn flat(&mut self, corners: &[Vec3], paint: Paint, shade: f32) {
        let normal = (corners[1] - corners[0]).cross(corners[2] - corners[0]).normalize_or(Vec3::Y);
        self.face(corners, &vec![normal; corners.len()], paint, &vec![shade; corners.len()]);
    }

    /// Everything of another shape, somewhere.
    pub fn add(&mut self, other: &Shape, place: Transform) {
        let base = self.positions.len() as u32;
        let inverse = place.scale.recip();
        self.positions.extend(other.positions.iter().map(|p| place.transform_point(*p)));
        self.normals.extend(other.normals.iter().map(|n| (place.rotation * (*n * inverse)).normalize_or(Vec3::Y)));
        self.uvs.extend(&other.uvs);
        self.indices.extend(other.indices.iter().map(|i| i + base));
    }

    /// A bent sheet: `at` gives the place for `u` (round, or to the right) and `v` (up), both from 0 to 1.
    /// `paint` gets those too, with the place and the normal, and chooses the paint for whole faces.
    pub fn sheet(
        &mut self,
        around: usize,
        up: usize,
        at: impl Fn(f32, f32) -> Vec3,
        paint: impl Fn(f32, f32, Vec3, Vec3) -> (Paint, f32),
    ) {
        let uv = |i: usize, j: usize| (i as f32 / around as f32, j as f32 / up as f32);
        let places: Vec<Vec3> = (0..=up).flat_map(|j| (0..=around).map(move |i| (i, j))).map(|(i, j)| at(uv(i, j).0, uv(i, j).1)).collect();
        let index = |i: usize, j: usize| j * (around + 1) + i;
        // Corners in the same place share a normal, so that seams and poles are smooth.
        let key = |p: Vec3| (p * 5000.0).round().as_ivec3().to_array();
        let mut sums: HashMap<[i32; 3], Vec3> = HashMap::new();
        let quads = || (0..up).flat_map(|j| (0..around).map(move |i| (i, j)));
        for (i, j) in quads() {
            let [a, b, c, d] = [index(i, j), index(i, j + 1), index(i + 1, j + 1), index(i + 1, j)].map(|k| places[k]);
            let normal = (c - a).cross(d - b);
            for p in [a, b, c, d] {
                *sums.entry(key(p)).or_default() += normal;
            }
        }
        for (i, j) in quads() {
            let spots = [(i, j), (i, j + 1), (i + 1, j + 1), (i + 1, j)];
            let corners = spots.map(|(i, j)| places[index(i, j)]);
            let normals = corners.map(|p| sums[&key(p)].normalize_or(Vec3::Y));
            let (u, v) = ((i as f32 + 0.5) / around as f32, (j as f32 + 0.5) / up as f32);
            let (this, _) = paint(u, v, corners.iter().sum::<Vec3>() / 4.0, normals.iter().sum::<Vec3>().normalize_or(Vec3::Y));
            let shades: [f32; 4] = std::array::from_fn(|k| {
                let (u, v) = uv(spots[k].0, spots[k].1);
                paint(u, v, corners[k], normals[k]).1
            });
            self.face(&corners, &normals, this, &shades);
        }
    }

    /// Spins a profile of (radius, height) round the Y axis. The outside is to the right of the way up.
    pub fn turned(&mut self, profile: &[(f32, f32)], around: usize, paint: impl Fn(f32, f32, Vec3, Vec3) -> (Paint, f32)) {
        let last = profile.len() - 1;
        self.sheet(
            around,
            last,
            |u, v| {
                let (r, y) = profile[(v * last as f32).round() as usize];
                let (sin, cos) = if u >= 1.0 { (0.0, 1.0) } else { (u * TAU).sin_cos() };
                Vec3::new(r * cos, y, r * sin)
            },
            paint,
        );
    }

    /// Along a path of places and radii. `bulge` changes the radius by angle and by how far along it is.
    pub fn tube(
        &mut self,
        path: &[(Vec3, f32)],
        around: usize,
        bulge: impl Fn(f32, f32) -> f32,
        paint: impl Fn(f32, f32, Vec3, Vec3) -> (Paint, f32),
    ) {
        let last = path.len() - 1;
        let mut side = Vec3::ZERO;
        let frames: Vec<(Vec3, Vec3)> = (0..=last)
            .map(|i| {
                let (from, to) = (path[i.saturating_sub(1)].0, path[(i + 1).min(last)].0);
                let along = (to - from).normalize_or(Vec3::Y);
                let old = if side == Vec3::ZERO { if along.x.abs() < 0.8 { Vec3::X } else { Vec3::Y } } else { side };
                side = (old - along * old.dot(along)).normalize_or(Vec3::Z);
                (side, side.cross(along))
            })
            .collect();
        self.sheet(
            around,
            last,
            |u, v| {
                let i = (v * last as f32).round() as usize;
                let (sin, cos) = if u >= 1.0 { (0.0, 1.0) } else { (u * TAU).sin_cos() };
                let (a, b) = frames[i];
                path[i].0 + (a * cos + b * sin) * path[i].1 * bulge(if u >= 1.0 { 0.0 } else { u * TAU }, v)
            },
            paint,
        );
    }

    /// A plain rod between two places, with closed ends.
    pub fn rod(&mut self, from: Vec3, to: Vec3, radius: (f32, f32), around: usize, paint: Paint, shades: (f32, f32)) {
        let path = [(from, 0.0), (from, radius.0), (to, radius.1), (to, 0.0)];
        // The ends would have no direction of their own.
        let along = (to - from).normalize_or(Vec3::Y) * 1e-3;
        let path = [(path[0].0 - along, 0.0), path[1], path[2], (path[3].0 + along, 0.0)];
        self.tube(&path, around, |_, _| 1.0, |_, _, _, n| (paint, lit(shades.0, shades.1, n)));
    }

    /// An egg, or a ball.
    pub fn ball(&mut self, at: Vec3, radii: Vec3, turn: Quat, detail: usize, paint: Paint, shades: (f32, f32)) {
        self.sheet(
            detail * 2,
            detail,
            |u, v| at + turn * (on_ball(u, v) * radii),
            |_, _, _, n| (paint, lit(shades.0, shades.1, n)),
        );
    }

    /// A box with flat sides, lighter on top.
    pub fn cuboid(&mut self, at: Vec3, half: Vec3, turn: Quat, paint: Paint, shades: (f32, f32)) {
        for (normal, u) in [
            (Vec3::X, Vec3::NEG_Z),
            (Vec3::NEG_X, Vec3::Z),
            (Vec3::Y, Vec3::X),
            (Vec3::NEG_Y, Vec3::X),
            (Vec3::Z, Vec3::X),
            (Vec3::NEG_Z, Vec3::NEG_X),
        ] {
            let v = normal.cross(u);
            let corner = |a: f32, b: f32| at + turn * ((normal + u * a + v * b) * half);
            let corners = [corner(-1.0, -1.0), corner(1.0, -1.0), corner(1.0, 1.0), corner(-1.0, 1.0)];
            self.flat(&corners, paint, lit(shades.0, shades.1, turn * normal));
        }
    }

    /// A box without edges sharp enough to cut yourself: slanted all round by `bevel`.
    pub fn brick(&mut self, at: Vec3, half: Vec3, bevel: f32, turn: Quat, paint: Paint, shades: (f32, f32)) {
        let place = |x: f32, y: f32, z: f32| at + turn * Vec3::new(x, y, z);
        let ring = |w: f32, y: f32| {
            let (x, z) = (half.x - w, half.z - w);
            [place(-x, y, z), place(x, y, z), place(x, y, -z), place(-x, y, -z)]
        };
        let rings = [ring(bevel, -half.y), ring(0.0, bevel - half.y), ring(0.0, half.y - bevel), ring(bevel, half.y)];
        for (k, pair) in rings.windows(2).enumerate() {
            for i in 0..4 {
                let (a, b) = (i, (i + 1) % 4);
                let corners = [pair[0][a], pair[0][b], pair[1][b], pair[1][a]];
                let shade = [0.0, 0.35, 0.8][k];
                self.flat(&corners, paint, shades.0.lerp(shades.1, shade));
            }
        }
        self.flat(&rings[3], paint, shades.1);
    }

    /// A six-sided crystal that grows from `from` to its point at `to`.
    pub fn crystal(&mut self, from: Vec3, to: Vec3, radius: f32, paint: Paint, shades: (f32, f32)) {
        let along = (to - from).normalize_or(Vec3::Y);
        let side = along.any_orthonormal_vector();
        let other = side.cross(along);
        let ring = |t: f32, r: f32| -> Vec<Vec3> {
            (0..6)
                .map(|k| {
                    let (sin, cos) = (k as f32 / 6.0 * TAU).sin_cos();
                    from.lerp(to, t) + (side * cos + other * sin) * r
                })
                .collect()
        };
        let (low, high) = (ring(0.0, radius * 0.8), ring(0.72, radius));
        for i in 0..6 {
            let k = (i + 1) % 6;
            let shade = |n: usize| shades.0.lerp(shades.1, [0.2, 0.75, 0.4, 1.0, 0.55, 0.85][n]);
            self.flat(&[low[i], high[i], high[k], low[k]], paint, shade(i));
            self.flat(&[high[i], to, high[k]], paint, shade((i + 3) % 6));
        }
    }

    /// A pointed leaf, seen from both sides. `soft` is where its light comes from, usually away from the
    /// middle of the plant, which makes many of them look like one soft thing.
    pub fn leaf(&mut self, from: Vec3, along: Vec3, width: f32, soft: Vec3, paint: Paint, shades: (f32, f32)) {
        let side = along.cross(soft).normalize_or(Vec3::X) * width * 0.5;
        let middle = from + along * 0.45;
        let corners = [from, middle + side, from + along, middle - side];
        let half = shades.0.lerp(shades.1, 0.5);
        let shades = [shades.0, half, shades.1, half];
        let normals = [soft.normalize_or(Vec3::Y); 4];
        self.face(&corners, &normals, paint, &shades);
        let back = [corners[0], corners[3], corners[2], corners[1]];
        self.face(&back, &normals, paint, &shades);
    }

    pub fn finish(self) -> Mesh {
        // Nothing uses them without a texture for bumps, but every mesh here has the same parts.
        let tangents: Vec<[f32; 4]> = self.normals.iter().map(|n| n.any_orthonormal_vector().extend(1.0).to_array()).collect();
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.positions)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.uvs)
            .with_inserted_attribute(Mesh::ATTRIBUTE_TANGENT, tangents)
            .with_inserted_indices(Indices::U32(self.indices))
    }

    /// How much of its surface can be seen from above, from 0 to 1.
    #[cfg(test)]
    pub fn faces_up(&self) -> f32 {
        let corner = |i: u32| self.positions[i as usize];
        let ups: Vec<f32> = self.indices.chunks(3).map(|t| (corner(t[1]) - corner(t[0])).cross(corner(t[2]) - corner(t[0])).y).collect();
        ups.iter().map(|y| y.max(0.0)).sum::<f32>() / ups.iter().map(|y| y.abs()).sum::<f32>()
    }

    #[cfg(test)]
    pub fn check(&self, name: &str) {
        let faces = self.indices.len() / 3;
        assert!(faces > 0 && faces < 9000, "{name} has {faces} faces");
        assert!(self.positions.iter().chain(&self.normals).all(|p| p.is_finite()), "{name}");
        assert!(self.normals.iter().all(|n| (n.length() - 1.0).abs() < 1e-3), "{name}");
    }
}

/// `v` goes from the bottom to the top.
pub fn on_ball(u: f32, v: f32) -> Vec3 {
    let (sin, cos) = if u >= 1.0 { (0.0, 1.0) } else { (u * TAU).sin_cos() };
    let (y, r) = match v {
        v if v <= 0.0 => (-1.0, 0.0),
        v if v >= 1.0 => (1.0, 0.0),
        v => (-(v * TAU / 2.0).cos(), (v * TAU / 2.0).sin()),
    };
    Vec3::new(r * cos, y, r * sin)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn faces_outwards(shape: &Shape, inside: Vec3) {
        for t in shape.indices.chunks(3) {
            let [a, b, c] = [0, 1, 2].map(|k| shape.positions[t[k] as usize]);
            let face = (b - a).cross(c - a).normalize();
            assert!(face.dot(a - inside) > 0.0, "faces inwards at {a}");
            assert!(face.dot(shape.normals[t[0] as usize]) > 0.0, "normal disagrees at {a}");
        }
    }

    #[test]
    fn solid_things_face_outwards() {
        let white = |_: f32, _: f32, _: Vec3, _: Vec3| (Paint::Snow, 1.0);
        let make = |f: &dyn Fn(&mut Shape)| {
            let mut shape = Shape::default();
            f(&mut shape);
            faces_outwards(&shape, Vec3::Y * 0.5);
        };
        make(&|s| s.ball(Vec3::Y * 0.5, Vec3::new(0.3, 0.4, 0.5), Quat::from_rotation_x(0.4), 8, Paint::Snow, (0.0, 1.0)));
        make(&|s| s.cuboid(Vec3::Y * 0.5, Vec3::new(0.3, 0.4, 0.5), Quat::from_rotation_y(0.4), Paint::Snow, (0.0, 1.0)));
        make(&|s| s.brick(Vec3::Y * 0.5, Vec3::new(0.3, 0.4, 0.5), 0.05, Quat::IDENTITY, Paint::Snow, (0.0, 1.0)));
        make(&|s| s.crystal(Vec3::ZERO, Vec3::Y, 0.2, Paint::Snow, (0.0, 1.0)));
        make(&|s| s.rod(Vec3::ZERO, Vec3::Y, (0.2, 0.3), 9, Paint::Snow, (0.0, 1.0)));
        make(&|s| s.rod(Vec3::new(-0.5, 0.5, 0.0), Vec3::new(0.5, 0.5, 0.0), (0.2, 0.2), 9, Paint::Snow, (0.0, 1.0)));
        make(&|s| s.turned(&[(0.0, 0.0), (0.4, 0.0), (0.4, 1.0), (0.0, 1.0)], 12, white));
        make(&|s| s.tube(&[(Vec3::ZERO, 0.3), (Vec3::Y, 0.2)], 12, |a, _| 1.0 + 0.1 * (a * 5.0).cos(), white));
    }

    #[test]
    fn paints_keep_to_their_rows() {
        let row = |paint, shade| (on_chart(paint, shade)[1] * (LOOKS.len() * ROWS) as f32 * 100.0).round() / 100.0;
        assert_eq!(row(Paint::LeafBright, 0.3), 2.0);
        assert_eq!(row(Paint::LeafDeep, 0.9), 6.0);
        assert_eq!(chart()[0].size(), UVec2::new(64, LOOKS.len() as u32 * 4));
    }
}
