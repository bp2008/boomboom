//! The 3D look. It shows the same [`Round`] as the classic one and keeps nothing that matters to the
//! game, so the two can be swapped at any moment.
//!
//! [`stage`] follows the round and owns what belongs to a tile, [`people`] the players, [`things`]
//! bombs, missiles and the angel, and [`fx`] fire and smoke. [`kit`] has the shapes and materials, and
//! [`warm`] gets everything ready behind the menu.
//!
//! [`theme`] says what each level looks like, [`models`] has the things in it, made with [`shape`], and
//! [`scenery`] puts them around the board and moves them.
//! One tile is one unit; x points right, y up and z towards the viewer.

mod fx;
mod kit;
mod make;
mod models;
mod people;
mod scenery;
mod shape;
mod stage;
mod theme;
mod things;
mod view;
pub mod warm;

pub use stage::Stage;
#[cfg(feature = "capture")]
pub use warm::Warm;

use crate::{round::Round, settings::Settings};
use bevy::{
    asset::embedded_asset, core_pipeline::fullscreen_material::FullscreenMaterialPlugin,
    light::{DirectionalLightShadowMap, cluster::GlobalClusterSettings},
    prelude::*,
};
use std::f32::consts::TAU;

/// On everything that is part of the 3D look, to hide it all at once.
#[derive(Component, Default, Clone)]
#[require(Visibility)]
pub struct Belongs;

/// Chance for looks only.
pub struct Chance(u32);

impl Default for Chance {
    fn default() -> Self {
        Chance(0x1234_5678)
    }
}

impl Chance {
    pub fn new(seed: u32) -> Self {
        // Neighbouring seeds should not start alike.
        let mut chance = Chance(seed.wrapping_mul(0x9E37_79B1) | 1);
        (0..4).for_each(|_| _ = chance.unit());
        chance
    }
    /// From 0 up to 1.
    pub fn unit(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 & 0xFF_FFFF) as f32 / 0x100_0000 as f32
    }
    pub fn range(&mut self, from: f32, to: f32) -> f32 {
        from + (to - from) * self.unit()
    }
    pub fn direction(&mut self) -> Vec3 {
        let (y, turn) = (self.range(-1.0, 1.0), self.range(0.0, TAU));
        let r = (1.0 - y * y).sqrt();
        Vec3::new(r * turn.cos(), y, r * turn.sin())
    }
}

/// Whether the round is shown in 3D right now. Until that is ready, the classic look stands in.
pub fn is_shown(round: Res<Round>, settings: Res<Settings>, warm: Res<warm::Warm>) -> bool {
    settings.scene && round.rules.is_some() && warm.is_ready(&settings)
}

/// The shapes are ready.
pub fn is_ready(kit: Option<Res<kit::Kit>>) -> bool {
    kit.is_some()
}

pub struct ScenePlugin;

impl Plugin for ScenePlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "shaders/wet.wesl");
        embedded_asset!(app, "shaders/fx.wesl");
        embedded_asset!(app, "shaders/display.wesl");
        app.add_plugins((
            MaterialPlugin::<kit::Water>::default(),
            MaterialPlugin::<fx::FxMaterial>::default(),
            FullscreenMaterialPlugin::<view::DisplayMap>::default(),
        ))
        .add_plugins(warm::build)
        .insert_resource(GlobalAmbientLight::NONE)
        .insert_resource(DirectionalLightShadowMap { size: 4096 })
        .insert_resource(kit::Making::start())
        .init_resource::<Stage>()
        .init_resource::<fx::Fx>()
        .add_systems(Startup, (fx::set_up, view::set_up, make_room_for_lights))
        .add_systems(Update, kit::unpack.run_if(not(is_ready)));
    }
}

/// For all of them at once. Bevy starts with less, and then has a few frames with wrong lighting.
fn make_room_for_lights(settings: Option<ResMut<GlobalClusterSettings>>) {
    if let Some(gpu) = settings.and_then(|s| s.into_inner().gpu_clustering.as_mut()) {
        gpu.initial_index_list_capacity = gpu.initial_index_list_capacity.max(1 << 18);
    }
}

/// Everything that happens every frame, after the round has moved on.
pub fn systems() -> bevy::ecs::schedule::ScheduleConfigs<bevy::ecs::system::ScheduleSystem> {
    (
        warm::warm_up,
        stage::leave.run_if(not(is_shown)),
        (stage::keep_time, stage::follow, stage::move_blocks, scenery::animate, scenery::weather, stage::tumble, people::follow, people::pose, things::follow, stage::light)
            .chain()
            .run_if(is_shown),
        view::switch,
        (view::aim, fx::update, kit::ripple).chain().run_if(is_shown),
    )
        .chain()
        .into_configs()
}

/// Whether time stands still.
fn is_paused(round: &Round) -> bool {
    round.paused
}

#[cfg(test)]
mod tests {
    use super::{people::Person, stage::Debris, *};
    use crate::{input::Input, menu::{Menu, Screen}, round::Dice};
    use boomboom_rules::{Level, MAX_PLAYERS, Rng};

    #[allow(dead_code)]
    #[path = "../../../../rules/tests/common/mod.rs"]
    mod games;

    /// Plays at random on every level and compares what is shown with the rules after every frame.
    #[test]
    fn shows_what_the_rules_say() {
        let mut app = App::new();
        app.init_resource::<Assets<Mesh>>()
            .init_resource::<Assets<Image>>()
            .init_resource::<Assets<StandardMaterial>>()
            .init_resource::<Assets<kit::Water>>()
            .init_resource::<Assets<fx::FxMaterial>>()
            .init_resource::<Stage>()
            .init_resource::<fx::Fx>()
            .init_resource::<Round>()
            .init_resource::<Input>()
            .init_resource::<crate::online::Online>()
            .insert_resource(Time::<()>::default())
            .init_resource::<Menu>()
            .insert_resource(kit::Making::start())
            .insert_resource(warm::Warm::already(default()))
            .init_resource::<crate::settings::Scores>()
            .insert_resource(Settings::default())
            .init_resource::<warm::Pending>()
            .init_resource::<crate::canvas::Canvas>()
            .init_resource::<Time<Real>>()
            .add_systems(Startup, fx::set_up)
            .add_systems(Update, (kit::unpack.run_if(not(is_ready)), crate::round::play, systems()).chain());
        app.world_mut().resource_mut::<Menu>().screen = Screen::Playing;
        while !app.world().contains_resource::<kit::Kit>() {
            app.update();
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        let count = |app: &mut App| app.world_mut().query::<()>().iter(app.world()).count();
        let before = count(&mut app);
        let mut dice = Dice(Rng::new(3));
        let (mut fires, mut most_debris) = (0, 0);
        for (i, smooth) in (0..Level::ALL.len()).flat_map(|i| [(i, true), (i, false)]) {
            let players = 2 + i % (MAX_PLAYERS - 1);
            let settings = Settings { level: Some(i), smooth, width: 13, height: 9, ..default() };
            let sources = std::array::from_fn(|s| (s < players).then_some(crate::players::Source::Pad(s)));
            app.world_mut().resource_mut::<Round>().start(&settings, &sources, default(), &mut dice);
            let mut bots: [games::Pad; MAX_PLAYERS] = default();
            for frame in 0..1200 {
                let passed = std::time::Duration::from_millis(16);
                app.world_mut().resource_mut::<Time>().advance_by(passed);
                app.world_mut().resource_mut::<Time<Real>>().update_with_duration(passed);
                for (s, bot) in bots.iter_mut().enumerate().take(players) {
                    games::script(&mut dice.0, bot);
                    app.world_mut().resource_mut::<Input>().players[s] = bot.input;
                }
                if frame == 600 {
                    // Classic for a moment.
                    app.world_mut().resource_mut::<Settings>().scene = false;
                    app.update();
                    assert_eq!(count(&mut app), before, "something was left behind");
                    app.world_mut().resource_mut::<Settings>().scene = true;
                }
                app.update();
                let world = app.world_mut();
                let (people, debris) = (world.query::<&Person>().iter(world).count(), world.query::<&Debris>().iter(world).count());
                let (stage, round) = (world.resource::<Stage>(), world.resource::<Round>());
                let rules = round.rules.as_ref().unwrap();
                fires += rules.explosions.len();
                most_debris = most_debris.max(debris);
                assert!(stage.matches(rules), "level {i}, frame {frame}");
                assert_eq!((people, debris), (rules.players.len(), stage.debris()), "level {i}, frame {frame}");
            }
        }
        assert!(fires > 1000 && most_debris > 20, "{fires} fires, {most_debris} pieces");
        app.world_mut().resource_mut::<Round>().rules = None;
        app.update();
        assert_eq!(count(&mut app), before, "something was left behind");
    }
}
