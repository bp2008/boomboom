//! Outlines around everything on the board that nothing can break, for whoever can't tell from how it looks. Off unless
//! somebody asks for it. They are simple boxes, and blocks side by side share one.

use super::stage::Stage;
use crate::{round::Round, settings::Settings};
use bevy::{asset::RenderAssetUsages, light::{NotShadowCaster, NotShadowReceiver}, mesh::{Indices, PrimitiveTopology}, prelude::*};
use boomboom_rules::{Pos, Tile, World as Rules};
use std::collections::HashSet;

/// How high the boxes are, how far they stay away from the edge of their tiles, and how wide the lines are, in tiles.
const HIGH: f32 = 1.0;
const INSET: f32 = 0.02;
const LINE: f32 = 0.034;
pub const COLOUR: [f32; 3] = [0.36, 0.86, 1.0];
/// Of the sides, and of the lines along their edges.
pub const FAINT: f32 = 0.17;
pub const CLEAR: f32 = 0.85;

/// All tiles with something permanent on them. During a feast that is also so where there is water otherwise.
pub fn permanent(rules: &Rules) -> HashSet<Pos> {
    (0..rules.width).flat_map(|x| (0..rules.height).map(move |y| Pos::new(x, y))).filter(|p| rules.is_permanent(*p) || rules.feast.is_some() && rules.square(*p).is_some_and(|s| s.tile == Tile::Barrier)).collect()
}

/// A mesh of boxes with flat sides that nothing shines on.
#[derive(Default)]
struct Boxes {
    points: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    corners: Vec<u32>,
}
impl Boxes {
    fn side(&mut self, [a, b, c, d]: [Vec3; 4]) {
        let first = self.points.len() as u32;
        let normal = (b - a).cross(d - a).normalize_or(Vec3::Y);
        self.points.extend([a, b, c, d].map(|p| p.to_array()));
        self.normals.extend([normal.to_array(); 4]);
        self.corners.extend([0, 1, 2, 0, 2, 3].map(|k| first + k));
    }
    /// A line that is as thick as it is wide.
    fn line(&mut self, from: Vec3, to: Vec3) {
        let (low, high) = (from.min(to) - LINE / 2.0, from.max(to) + LINE / 2.0);
        let at = |x: usize, y: usize, z: usize| Vec3::new([low.x, high.x][x], [low.y, high.y][y], [low.z, high.z][z]);
        self.side([at(0, 1, 1), at(1, 1, 1), at(1, 1, 0), at(0, 1, 0)]);
        self.side([at(0, 0, 1), at(1, 0, 1), at(1, 1, 1), at(0, 1, 1)]);
        self.side([at(1, 0, 0), at(0, 0, 0), at(0, 1, 0), at(1, 1, 0)]);
        self.side([at(1, 0, 1), at(1, 0, 0), at(1, 1, 0), at(1, 1, 1)]);
        self.side([at(0, 0, 0), at(0, 0, 1), at(0, 1, 1), at(0, 1, 0)]);
    }
    fn mesh(self) -> Mesh {
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.points)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals)
            .with_inserted_indices(Indices::U32(self.corners))
    }
}

/// The sides of the boxes, and the lines along their edges. `place` says where the middle of a tile is.
fn boxes(all: &HashSet<Pos>, place: impl Fn(Pos) -> Vec3) -> [Boxes; 2] {
    let (mut sides, mut lines) = (Boxes::default(), Boxes::default());
    for p in all {
        let has = |x: i32, y: i32| all.contains(&Pos::new(p.x + x, p.y + y));
        let middle = place(*p);
        // How far it reaches to each side: all the way if it goes on there.
        let reach = |x: i32, y: i32| if has(x, y) { 0.5 } else { 0.5 - INSET };
        let [left, right, down, up] = [(-1, 0), (1, 0), (0, -1), (0, 1)].map(|(x, y)| reach(x, y));
        let at = |x: f32, y: f32, high: f32| middle + Vec3::new(x, high, -y);
        sides.side([at(-left, -down, HIGH), at(right, -down, HIGH), at(right, up, HIGH), at(-left, up, HIGH)]);
        // Each side with its two ends, from left to right as seen from there.
        for ((x, y), from, to) in [((0, -1), (-left, -down), (right, -down)), ((0, 1), (right, up), (-left, up)), ((-1, 0), (-left, up), (-left, -down)), ((1, 0), (right, -down), (right, up))] {
            if has(x, y) {
                continue;
            }
            let end = |(x, y): (f32, f32), high: f32| at(x, y, high);
            sides.side([end(from, 0.0), end(to, 0.0), end(to, HIGH), end(from, HIGH)]);
            for high in [0.03, HIGH] {
                lines.line(end(from, high), end(to, high));
            }
        }
        // Upright ones, wherever two sides meet.
        for (x, y) in [(-1, -1), (1, -1), (-1, 1), (1, 1)] {
            let (beside, above) = (has(x, 0), has(0, y));
            if beside == above && !(beside && has(x, y)) {
                let corner = (if x < 0 { -left } else { right }, if y < 0 { -down } else { up });
                lines.line(at(corner.0, corner.1, 0.0), at(corner.0, corner.1, HIGH));
            }
        }
    }
    [sides, lines]
}

/// What is shown now: around which tiles, on which stage.
#[derive(Default)]
pub struct Shown {
    root: Option<Entity>,
    tiles: HashSet<Pos>,
    parts: Vec<Entity>,
    paints: Option<[Handle<StandardMaterial>; 2]>,
}

pub fn follow(mut commands: Commands, mut shown: Local<Shown>, stage: Res<Stage>, round: Res<Round>, settings: Res<Settings>, mut meshes: ResMut<Assets<Mesh>>, mut paints: ResMut<Assets<StandardMaterial>>) {
    let shown = &mut *shown;
    if shown.root != stage.root {
        // They went with the last stage.
        *shown = Shown { root: stage.root, paints: shown.paints.take(), ..default() };
    }
    let (Some(rules), Some(root)) = (&round.rules, stage.root) else { return };
    let tiles = if settings.show_outlines { permanent(rules) } else { default() };
    if tiles == shown.tiles {
        return;
    }
    shown.parts.drain(..).for_each(|e| commands.entity(e).despawn());
    let paints = shown.paints.get_or_insert_with(|| {
        let [r, g, b] = COLOUR;
        [FAINT, CLEAR].map(|alpha| {
            paints.add(StandardMaterial { base_color: Color::srgba(r, g, b, alpha), unlit: true, fog_enabled: false, alpha_mode: AlphaMode::Blend, ..default() })
        })
    });
    if !tiles.is_empty() {
        let both = boxes(&tiles, |p| stage.middle(p));
        shown.parts = (both.into_iter().zip(paints))
            .map(|(boxes, paint)| commands.spawn((Mesh3d(meshes.add(boxes.mesh())), MeshMaterial3d(paint.clone()), Transform::default(), NotShadowCaster, NotShadowReceiver, ChildOf(root))).id())
            .collect();
    }
    shown.tiles = tiles;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn count(tiles: &[(i32, i32)]) -> [usize; 2] {
        let all = tiles.iter().map(|(x, y)| Pos::new(*x, *y)).collect();
        // Four points for a side, and five sides for a line.
        let [sides, lines] = boxes(&all, |p| Vec3::new(p.x as f32, 0.0, -p.y as f32));
        [sides.points.len() / 4, lines.points.len() / 20]
    }

    #[test]
    fn blocks_side_by_side_share_a_box() {
        // A cube without its bottom has five sides and twelve edges.
        assert_eq!(count(&[(1, 1)]), [5, 12]);
        // Nothing is between two of them: each has three sides left, whose edges are above and below, and four are upright.
        assert_eq!(count(&[(1, 1), (2, 1)]), [2 + 6, 12 + 4]);
        // One corner that goes inwards.
        assert_eq!(count(&[(1, 1), (2, 1), (1, 2)]), [3 + 8, 16 + 6]);
        assert_eq!(count(&[(1, 1), (2, 1), (1, 2), (2, 2)]), [4 + 8, 16 + 4]);
    }
}
