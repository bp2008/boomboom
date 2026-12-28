//! BoomBoom. The rules live in their own library, crates/rules; this is everything around them.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod adapters;
mod canvas;
#[cfg(feature = "capture")]
mod capture;
mod classic;
mod clipboard;
mod clock;
mod conditions;
mod crash;
mod eye;
mod field;
mod hud;
mod input;
mod lan;
mod levels;
mod licences;
mod line;
mod lounge;
mod marks;
mod menu;
mod names;
mod online;
mod pickups;
mod players;
mod pointers;
mod roster;
mod record;
mod relays;
mod round;
mod scene;
mod settings;
mod sound;
mod theater;
mod ui;
mod visits;
mod weapons;
mod wire;

use bevy::{
    prelude::*,
    log::LogPlugin,
    render::{
        RenderPlugin,
        renderer::RenderAdapterInfo,
        settings::{VulkanSwapchainKind, WgpuSettings},
    },
    window::{MonitorSelection, PresentMode, VideoModeSelection, WindowMode, WindowResized, WindowResizeConstraints, WindowResolution},
};
use settings::{Display, Settings};

fn mode(display: Display, monitor: MonitorSelection) -> WindowMode {
    match display {
        Display::Window => WindowMode::Windowed,
        Display::FullscreenWindow => WindowMode::BorderlessFullscreen(monitor),
        Display::Fullscreen => WindowMode::Fullscreen(monitor, VideoModeSelection::Current),
    }
}

/// Bevy prefers to show its pictures through DirectX on Windows. That cannot switch HDR on or off in
/// exclusive fullscreen, which used to end the game when the look was swapped. Vulkan's own way can.
fn graphics() -> RenderPlugin {
    let kind = VulkanSwapchainKind::from_env().unwrap_or(VulkanSwapchainKind::Native);
    RenderPlugin { render_creation: WgpuSettings { vulkan_swapchain_kind: kind, ..default() }.into(), ..default() }
}

fn main() {
    if !crash::prepare() {
        return;
    }
    record::begin();
    let settings = Settings::load();
    let input = input::Input::with_names(&settings);
    #[allow(unused_mut)]
    let mut window = Window {
        title: "BoomBoom".into(),
        resolution: WindowResolution::new(settings.window.0, settings.window.1),
        mode: mode(settings.display, MonitorSelection::Primary),
        resize_constraints: WindowResizeConstraints { min_width: 480.0, min_height: 270.0, ..default() },
        present_mode: PresentMode::AutoVsync,
        ..default()
    };
    #[cfg(feature = "capture")]
    capture::place_window(&mut window);
    let mut app = App::new();
    app.add_plugins(
            DefaultPlugins
                .set(WindowPlugin { primary_window: Some(window), ..default() })
                .set(LogPlugin { custom_layer: crash::log, ..default() })
                .set(graphics()),
        )
        .add_plugins((canvas::CanvasPlugin, scene::ScenePlugin))
        .insert_resource(settings)
        .insert_resource(crash::graphics_errors())
        .insert_resource(round::Dice::from_clock())
        .insert_resource(sound::Sounds::connect())
        .init_resource::<settings::Scores>()
        .insert_resource(input)
        .init_resource::<round::Round>()
        .init_resource::<eye::Eye>()
        .init_resource::<menu::Menu>()
        .insert_resource(online::Online::new(visits::Visits::at(settings::data_folder().map(|f| f.join("visits.txt")))))
        .init_resource::<menu::Lights>()
        .init_resource::<pickups::Messages>()
        .init_resource::<record::Making>()
        .init_resource::<theater::Theater>()
        .add_systems(
            Update,
            (
                (canvas::measure, window_mode, swap_look, input::read, names::keep, menu::point, online::listen, theater::control, menu::control, round::play, online::tell, theater::play, eye::follow, record::follow, online::stay_awake).chain(),
                (sound::reconnect, sound::effects, sound::storm, sound::music, sound::pause).chain(),
                scene::systems(),
                (menu::move_lights, classic::draw, marks::draw, weapons::draw, pickups::follow, pickups::draw, theater::draw, menu::draw, canvas::flush).chain(),
                crash::watch,
            )
                .chain(),
        )
        .add_systems(Last, (record::quit, online::quit).chain())
        .add_systems(Last, |mut exit: MessageReader<AppExit>, settings: Res<Settings>| {
            if exit.read().count() > 0 {
                settings.save(); // for the size of the window
            }
        });
    crash::test(&mut app);
    #[cfg(feature = "capture")]
    capture::set_up(&mut app);
    #[cfg(not(feature = "capture"))]
    if Settings::is_first_start() {
        app.add_systems(Startup, suit_graphics);
    }
    crash::finish(app.run());
}

/// Graphics built into the processor start with the simpler 3D look.
#[cfg_attr(feature = "capture", allow(dead_code))]
fn suit_graphics(adapter: Option<Res<RenderAdapterInfo>>, mut settings: ResMut<Settings>) {
    // By name, as Bevy does not pass the type itself on.
    if adapter.is_some_and(|a| format!("{:?}", a.device_type) != "DiscreteGpu") {
        settings.quality = settings::Quality::Low;
    }
}

/// F2 swaps the classic look and the 3D one at any time.
fn swap_look(keys: Res<ButtonInput<KeyCode>>, mut settings: ResMut<Settings>) {
    if keys.just_pressed(KeyCode::F2) {
        settings.scene = !settings.scene;
        settings.save();
    }
}

/// Follows the setting, which F11 and Alt+Enter change too, and remembers the size of the window.
fn window_mode(
    keys: Res<ButtonInput<KeyCode>>,
    mut window: Single<&mut Window>,
    mut settings: ResMut<Settings>,
    mut resized: MessageReader<WindowResized>,
    mut shown: Local<Option<Display>>,
    mut full: Local<Display>,
    mut settled: Local<u32>,
) {
    let alt = keys.any_pressed([KeyCode::AltLeft, KeyCode::AltRight]);
    if keys.just_pressed(KeyCode::F11) || (alt && keys.just_pressed(KeyCode::Enter)) {
        settings.display = if settings.display == Display::Window { *full } else { Display::Window };
        settings.save();
    }
    if settings.display != Display::Window {
        *full = settings.display;
    }
    let before = *shown.get_or_insert(settings.display);
    if settings.display != before {
        *shown = Some(settings.display);
        *settled = 0;
        window.mode = mode(settings.display, MonitorSelection::Current);
        if settings.display == Display::Window {
            window.resolution.set(settings.window.0 as f32, settings.window.1 as f32);
        }
    }
    // While the mode changes, sizes of the old one still come in.
    *settled += 1;
    let size = resized.read().last().map(|r| (r.width as u32, r.height as u32));
    if let Some(size) = size.filter(|s| s.0 > 0 && s.1 > 0)
        && settings.display == Display::Window
        && *settled > 30
    {
        settings.window = size;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn f11_goes_to_the_last_fullscreen_mode_and_back() {
        let mut app = App::new();
        app.add_message::<WindowResized>()
            .init_resource::<ButtonInput<KeyCode>>()
            .insert_resource(Settings { window: (900, 500), ..default() })
            .add_systems(Update, window_mode);
        let window = app.world_mut().spawn(Window::default()).id();
        let mut step = |display: Option<Display>, size: Option<(f32, f32)>| {
            if let Some(display) = display {
                app.world_mut().resource_mut::<Settings>().display = display;
            } else if size.is_none() {
                app.world_mut().resource_mut::<ButtonInput<KeyCode>>().press(KeyCode::F11);
            }
            for _ in 0..40 {
                app.update();
                app.world_mut().resource_mut::<ButtonInput<KeyCode>>().reset_all();
            }
            if let Some((width, height)) = size {
                app.world_mut().write_message(WindowResized { window, width, height });
                app.update();
            }
            let shown = app.world().get::<Window>(window).unwrap();
            (shown.mode, app.world().resource::<Settings>().window, (shown.width(), shown.height()))
        };
        // Sizes only count while it is a window.
        assert_eq!(step(Some(Display::FullscreenWindow), Some((3840.0, 2160.0))).1, (900, 500));
        let (mode, _, size) = step(None, None);
        assert_eq!((mode, size), (WindowMode::Windowed, (900.0, 500.0)));
        assert_eq!(step(Some(Display::Window), Some((1000.0, 600.0))).1, (1000, 600));
        assert_eq!(step(None, None).0, WindowMode::BorderlessFullscreen(MonitorSelection::Current));
        let exclusive = WindowMode::Fullscreen(MonitorSelection::Current, VideoModeSelection::Current);
        assert_eq!(step(Some(Display::Fullscreen), None).0, exclusive);
        assert_eq!(step(None, None).0, WindowMode::Windowed);
        assert_eq!(step(None, None).0, exclusive);
    }
}
