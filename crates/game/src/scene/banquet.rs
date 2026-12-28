//! What every level looks like during a feast. The usual blocks, bushes and stones have many colours, and candy is easily
//! lost between them. So there is a dark floor then, dark blocks with an edge that glows, and nothing else at all.
//!
//! Whatever nobody can walk on is such a block, also where there is water or a gap otherwise.

use super::{
    kit::stage_height,
    models::{self as m, STILL, v},
    shape::{Paint, Shape},
    theme::{Air, Draft, Drift, Facing, Ground, HERE, RawModel, Skin, Theme, day, dry, painted, rgb, rubble, scenery},
};
use bevy::prelude::*;
use boomboom_rules::Level;

/// The feast counts as this level for everything that only some of them have: snow, wells, or a moon.
pub const PLACE: Level = Level::Retro;

/// Which of the light tubes.
const EDGE: Skin = Skin::Neon(1);
const HALF: f32 = 0.44;

fn block() -> RawModel {
    let high = stage_height() - 0.10;
    let mut body = Shape::default();
    body.brick(v(0.0, high / 2.0, 0.0), v(HALF, high / 2.0, HALF), 0.04, STILL, Paint::Navy, (0.0, 0.16));
    let mut edge = Shape::default();
    let corners = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].map(|(x, z)| v(x, 0.0, z) * (HALF - 0.03) + Vec3::Y * high);
    for k in 0..4 {
        edge.rod(corners[k], corners[(k + 1) % 4], (0.022, 0.022), 6, Paint::White8, (1.0, 1.0));
        edge.ball(corners[k], Vec3::splat(0.022), STILL, 5, Paint::White8, (1.0, 1.0));
    }
    painted(body).and(edge.finish(), EDGE, HERE, None)
}

pub fn draft() -> Draft {
    let air = Air {
        sun: Vec3::new(-4.0, 10.0, 4.0),
        sunlight: rgb(1.0, 0.97, 0.92),
        lux: 900.0,
        above: rgb(0.62, 0.68, 0.92),
        around: rgb(0.50, 0.52, 0.70),
        below: rgb(0.10, 0.10, 0.18),
        strength: 130.0,
        smoke: rgb(0.30, 0.31, 0.40),
        exposure: 1.0,
        saturation: 1.12,
        vignette: 0.30,
    };
    let mut around = scenery(vec![]);
    around.border = vec![painted(m::club_border().all_in(Paint::Navy)).and(m::light_tube().finish(), EDGE, HERE, None)];
    around.gap = 0.12;
    Theme {
        // There are none, as all of them have become something to eat.
        blocks: [0; 3].map(|_| block()),
        barriers: [0; 3].map(|_| block()),
        hammered: block(),
        facing: Facing::Viewer,
        rubble: [0; 5].map(|_| rubble(&[24], 1.0)),
        floor: Ground { shine: 0.12, ..dry(0, rgb(0.022, 0.024, 0.066)) },
        ground: Ground { shine: 0.12, ..dry(0, rgb(0.010, 0.011, 0.030)) },
        sky: day(&air),
        air,
        drift: Drift::Nothing,
        critters: None,
        scenery: Some(around),
    }
}
