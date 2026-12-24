//! The wells of the temple: light comes out of them, and explosions throw out water, which stays on the
//! ground and makes the puddles grow.

use super::{
    critters::Critters,
    fx::Fx,
    stage::Stage,
};
use bevy::{
    asset::RenderAssetUsages,
    image::ImageSampler,
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};

/// Points of the map to a tile, in both directions.
const FINE: usize = 8;

/// A map of the board: how much water has been spilt, and how upset the water in the wells is.
#[derive(Default)]
pub struct Flood {
    pub map: Handle<Image>,
    size: UVec2,
    spilt: Vec<f32>,
    /// Which wells are upset, and how much.
    upset: Vec<(usize, f32)>,
    has_changed: bool,
}

/// From the middle of a well to the inside of its rim, and how high the water stands.
const WELL: f32 = 0.33;
const SURFACE: f32 = 0.30;

/// An explosion next to wells throws water out of them.
pub fn splash(stage: &mut Stage, fx: &mut Fx, fire: usize, plenty: f32) {
    let from = stage.middle_of(fire);
    for (x, z) in [(-1, -1), (0, -1), (1, -1), (-1, 0), (1, 0), (-1, 1), (0, 1), (1, 1)] {
        let push = Vec3::new(x as f32, 0.0, z as f32);
        let Some(well) = stage.tile_at(from + push).filter(|tile| stage.is_home(*tile, Critters::Faeries)) else { continue };
        let Some(flood) = &mut stage.flood else { return };
        // The same explosion reaches it from more than one tile.
        let force = if x * z == 0 { 1.0 } else { 0.5 };
        let calm = match flood.upset.iter_mut().find(|(tile, _)| *tile == well) {
            Some((_, upset)) => std::mem::replace(upset, upset.max(force)),
            None => {
                flood.upset.push((well, force));
                0.0
            }
        };
        let force = force * (1.0 - calm).max(0.0);
        let middle = from + push + Vec3::Y * SURFACE;
        for _ in 0..(80.0 * force * plenty) as usize {
            let c = &mut fx.chance;
            let at = middle + Vec3::new(c.range(-WELL, WELL), 0.0, c.range(-WELL, WELL)) * 0.85;
            // Up, a little away from the blast, and over all sides.
            let mut out = c.direction() * c.range(0.4, 2.3) + push.normalize() * c.range(-0.5, 0.9);
            out.y = c.range(1.4, 4.0);
            // Many small ones, and a few large ones.
            let size = 0.006 + 0.016 * c.unit().powi(3);
            fx.water(at, out * (0.6 + 0.4 * force), size);
        }
        for _ in 0..(5.0 * force * plenty) as usize {
            let c = &mut fx.chance;
            let at = middle + Vec3::new(c.range(-0.2, 0.2), 0.05, c.range(-0.2, 0.2));
            let up = Vec3::new(c.range(-0.3, 0.3), c.range(0.9, 1.7), c.range(-0.3, 0.3)) + push * 0.3;
            let (size, life) = (c.range(0.12, 0.2), c.range(0.35, 0.6));
            fx.dust(at, up, size, life, 0.30, Vec3::new(1.0, 1.5, 1.8));
        }
    }
}

/// A soft light above each well.
pub fn glow(stage: Res<Stage>, mut fx: ResMut<Fx>) {
    if !stage.has_wells() {
        return;
    }
    let strength = 0.55 + 0.45 * stage.mood.glow;
    for well in stage.homes(Critters::Faeries) {
        let at = stage.middle_of(well);
        let breath = 0.92 + 0.08 * (stage.clock * 0.9 + at.x * 1.7 + at.z * 2.3).sin();
        fx.halos.push((at + Vec3::Y * 0.42, 0.78, Vec3::new(0.012, 0.15, 0.24) * strength * breath));
    }
}

/// What has come down stays there.
pub fn settle(mut stage: ResMut<Stage>, mut fx: ResMut<Fx>, mut images: ResMut<Assets<Image>>) {
    let landed = std::mem::take(&mut fx.landed);
    if !stage.has_wells() {
        return;
    }
    let half = stage.half();
    let dt = stage.dt;
    let mut flood = stage.flood.take().unwrap_or_else(|| {
        let size = (half * 2.0).as_uvec2() * FINE as u32;
        let extent = Extent3d { width: size.x, height: size.y, depth_or_array_layers: 1 };
        let mut image = Image::new_fill(extent, TextureDimension::D2, &[0, 0], TextureFormat::Rg8Unorm, RenderAssetUsages::default());
        image.sampler = ImageSampler::linear();
        Flood { map: images.add(image), size, spilt: vec![0.0; (size.x * size.y) as usize], ..default() }
    });
    let (w, h) = (flood.size.x as i32, flood.size.y as i32);
    for (at, size) in landed {
        // Not what falls back into a well or onto a block.
        if !stage.tile_at(at).is_some_and(|tile| stage.is_free(tile)) {
            continue;
        }
        let middle = (at.xz() + half) * FINE as f32;
        let r = 3.6;
        for y in ((middle.y - r) as i32).max(0)..((middle.y + r) as i32 + 1).min(h) {
            for x in ((middle.x - r) as i32).max(0)..((middle.x + r) as i32 + 1).min(w) {
                let away = Vec2::new(x as f32 + 0.5, y as f32 + 0.5).distance(middle) / r;
                let here = &mut flood.spilt[(y * w + x) as usize];
                *here = (*here + (0.05 + size * 5.0) * (1.0 - away * away).max(0.0)).min(1.0);
            }
        }
        flood.has_changed = true;
    }
    if (flood.has_changed || !flood.upset.is_empty())
        && let Some(mut image) = images.get_mut(&flood.map)
        && let Some(data) = &mut image.data
    {
        for (texel, spilt) in data.chunks_exact_mut(2).zip(&flood.spilt) {
            texel.copy_from_slice(&[(spilt * 255.0) as u8, 0]);
        }
        for (well, upset) in &flood.upset {
            let corner = ((stage.middle_of(*well).xz() + half - 0.5) * FINE as f32).round().as_uvec2();
            let corner = (corner.x as usize, corner.y as usize);
            for y in corner.1..corner.1 + FINE {
                for x in corner.0..corner.0 + FINE {
                    data[(y * w as usize + x) * 2 + 1] = (upset * 255.0) as u8;
                }
            }
        }
        // One more time without them once all is calm.
        flood.has_changed = !flood.upset.is_empty();
        flood.upset.iter_mut().for_each(|(_, upset)| *upset *= (-dt * 1.5).exp());
        flood.upset.retain(|(_, upset)| *upset > 0.02);
    }
    stage.flood = Some(flood);
}
