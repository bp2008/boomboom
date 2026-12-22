//! Throwaway prototype. Question it answers: can Bevy give BoomBoom ray-traced lighting, real
//! puddle reflections and HDR at 5120x2160, at a high frame rate, in a small download?

mod fx;
mod procedural;
mod tour;
mod world;

use bevy::{
    anti_alias::taa::TemporalAntiAliasing,
    asset::embedded_asset,
    camera::{CameraMainTextureUsages, Exposure, Hdr},
    core_pipeline::{
        Core3dSystems,
        fullscreen_material::{FullscreenMaterial, FullscreenMaterialPlugin},
        prepass::{DeferredPrepass, DepthPrepass, MotionVectorPrepass},
        tonemapping::{DebandDither, Tonemapping, tonemapping},
    },
    diagnostic::{DiagnosticPath, DiagnosticsStore, FrameTimeDiagnosticsPlugin},
    ecs::{schedule::ScheduleConfigs, system::BoxedSystem},
    light::PointLightShadowMap,
    pbr::{ScreenSpaceAmbientOcclusion, ScreenSpaceReflections},
    post_process::bloom::Bloom,
    prelude::*,
    render::{
        RenderApp,
        diagnostic::RenderDiagnosticsPlugin,
        extract_component::ExtractComponent,
        render_resource::{ShaderType, TextureUsages},
        view::screenshot::{Screenshot, save_to_disk},
    },
    shader::ShaderRef,
    solari::prelude::{SolariLighting, SolariPlugins},
    window::{DisplayTarget, MonitorSelection, PresentMode, WindowMode, WindowResolution, WindowSurfaceColorSpaces},
};

#[cfg(feature = "dlss")]
use bevy::anti_alias::dlss::{Dlss, DlssPerfQualityMode, DlssProjectId, DlssRayReconstructionFeature, DlssRayReconstructionSupported};

/// How the scene is drawn. All of them show the same running game and can be switched at any time.
#[derive(Resource, Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    Raster,
    RtUltraPerformance,
    RtPerformance,
    RtBalanced,
    RtQuality,
    RtNative,
    RtNoisy,
}

impl Mode {
    pub const ALL: [(KeyCode, Mode, &str); 7] = [
        (KeyCode::Digit1, Mode::Raster, "Conventional (no ray tracing)"),
        (KeyCode::Digit2, Mode::RtUltraPerformance, "Ray traced, DLSS Ultra Performance"),
        (KeyCode::Digit3, Mode::RtPerformance, "Ray traced, DLSS Performance"),
        (KeyCode::Digit4, Mode::RtBalanced, "Ray traced, DLSS Balanced"),
        (KeyCode::Digit5, Mode::RtQuality, "Ray traced, DLSS Quality"),
        (KeyCode::Digit6, Mode::RtNative, "Ray traced, DLAA (full resolution)"),
        (KeyCode::Digit7, Mode::RtNoisy, "Ray traced, no denoiser (full resolution)"),
    ];
    pub fn ray_traced(self) -> bool {
        self != Mode::Raster
    }
    pub fn needs_dlss(self) -> bool {
        !matches!(self, Mode::Raster | Mode::RtNoisy)
    }
    pub fn label(self) -> &'static str {
        Self::ALL.iter().find(|m| m.1 == self).unwrap().2
    }
}

#[derive(Resource, Clone, Copy)]
pub struct Look {
    pub hdr: bool,
    pub paper_white: f32,
    pub peak: f32,
    pub restir: bool,
    pub close_up: bool,
    pub hud: bool,
}

/// Scene brightness to display brightness. See shaders/display.wesl.
#[derive(Component, ExtractComponent, Clone, Copy, ShaderType, Default)]
#[extract_app(RenderApp)]
pub struct DisplayMap {
    peak: f32,
    exposure: f32,
    saturation: f32,
    vignette: f32,
}

impl FullscreenMaterial for DisplayMap {
    fn fragment_shader() -> ShaderRef {
        "embedded://boomboom_prototype_3d/shaders/display.wesl".into()
    }
    fn schedule_configs(system: ScheduleConfigs<BoxedSystem>) -> ScheduleConfigs<BoxedSystem> {
        system.in_set(Core3dSystems::PostProcess).after(tonemapping)
    }
}

#[derive(Component)]
struct Hud;

fn main() {
    let args = tour::Args::parse();
    let mut app = App::new();
    #[cfg(feature = "dlss")]
    app.insert_resource(DlssProjectId(bevy::asset::uuid::uuid!("b9c0a1de-51f4-4c1f-9d3e-8f2f6d0c7a43")));

    let window = Window {
        title: "BoomBoom 3D prototype".into(),
        resolution: WindowResolution::new(args.size.0, args.size.1).with_scale_factor_override(1.0),
        mode: if args.windowed { WindowMode::Windowed } else { WindowMode::BorderlessFullscreen(MonitorSelection::Primary) },
        present_mode: if args.automated() { PresentMode::AutoNoVsync } else { PresentMode::AutoVsync },
        ..default()
    };
    app.add_plugins(DefaultPlugins.set(WindowPlugin { primary_window: Some(window), ..default() }))
        .add_plugins((
            SolariPlugins,
            RenderDiagnosticsPlugin,
            FrameTimeDiagnosticsPlugin::default(),
            MaterialPlugin::<world::WetFloor>::default(),
            MaterialPlugin::<fx::FxMaterial>::default(),
            FullscreenMaterialPlugin::<DisplayMap>::default(),
        ));
    embedded_asset!(app, "shaders/floor.wesl");
    embedded_asset!(app, "shaders/fx.wesl");
    embedded_asset!(app, "shaders/display.wesl");

    app.insert_resource(ClearColor(Color::BLACK))
        .insert_resource(GlobalAmbientLight::NONE)
        .insert_resource(PointLightShadowMap { size: 1024 })
        .insert_resource(args.start_mode)
        .insert_resource(Look { hdr: !args.no_hdr, paper_white: 203.0, peak: 1000.0, restir: false, close_up: args.close_up, hud: !args.no_hud })
        .init_resource::<fx::Fx>()
        .insert_resource(args)
        .add_systems(Startup, (world::setup, fx::setup, setup_hud))
        .add_systems(
            Update,
            (
                controls,
                rebuild_camera,
                (world::drive_players, world::run_bombs, world::grow_blocks, world::burn, world::tumble).chain(),
                world::stand_in_lights,
                world::ripple,
                aim_camera,
                display_output,
                hud,
                tour::run,
            )
                .chain(),
        )
        .add_systems(PostUpdate, (world::light_list, fx::update).chain().before(TransformSystems::Propagate))
        .run();
}

#[cfg(feature = "dlss")]
type DlssReady<'w> = Option<Res<'w, DlssRayReconstructionSupported>>;
#[cfg(not(feature = "dlss"))]
type DlssReady<'w> = Option<Res<'w, NeverPresent>>;
#[cfg(not(feature = "dlss"))]
#[derive(Resource)]
struct NeverPresent;

/// Changing mode replaces the camera and nothing else. The game carries on underneath.
fn rebuild_camera(
    mut commands: Commands,
    mut mode: ResMut<Mode>,
    look: Res<Look>,
    old: Query<Entity, With<Camera3d>>,
    mut images: ResMut<Assets<Image>>,
    mut sky: Local<Option<EnvironmentMapLight>>,
    mut built: Local<Option<(Mode, bool)>>,
    dlss: DlssReady,
) {
    if mode.needs_dlss() && dlss.is_none() {
        warn!("DLSS is not available, using the unfiltered ray-traced mode instead of {:?}", *mode);
        *mode = Mode::RtNoisy;
    }
    if *built == Some((*mode, look.restir)) {
        return;
    }
    *built = Some((*mode, look.restir));
    for e in &old {
        commands.entity(e).despawn();
    }
    let sky = sky
        .get_or_insert_with(|| {
            let mut light = EnvironmentMapLight::hemispherical_gradient(
                &mut images,
                Color::linear_rgb(0.10, 0.17, 0.42),
                Color::linear_rgb(0.20, 0.18, 0.30),
                Color::linear_rgb(0.01, 0.015, 0.02),
            )
            .with_intensity(45.0);
            light.specular_map = procedural::night_sky(&mut images, world::MOON.normalize());
            light
        })
        .clone();
    let mut camera = commands.spawn((
        Camera3d::default(),
        Projection::Perspective(PerspectiveProjection { fov: 28f32.to_radians(), near: 0.1, ..default() }),
        Transform::default(),
        Hdr,
        Msaa::Off,
        Exposure::INDOOR,
        (Tonemapping::None, DebandDither::Disabled),
        Bloom { intensity: 0.10, ..Bloom::NATURAL },
        DisplayMap { peak: 1.0, exposure: 1.0, saturation: 1.08, vignette: 0.55 },
        sky,
        (DepthPrepass, DeferredPrepass, MotionVectorPrepass),
        CameraMainTextureUsages::default().with(TextureUsages::STORAGE_BINDING),
    ));
    if mode.ray_traced() {
        camera.insert(SolariLighting { restir: look.restir, world_cache_max_temporal_samples: 10.0, ..default() });
        #[cfg(feature = "dlss")]
        if mode.needs_dlss() {
            camera.insert(Dlss::<DlssRayReconstructionFeature> {
                perf_quality_mode: match *mode {
                    Mode::RtUltraPerformance => DlssPerfQualityMode::UltraPerformance,
                    Mode::RtPerformance => DlssPerfQualityMode::Performance,
                    Mode::RtBalanced => DlssPerfQualityMode::Balanced,
                    Mode::RtQuality => DlssPerfQualityMode::Quality,
                    _ => DlssPerfQualityMode::Dlaa,
                },
                ..default()
            });
        }
    } else {
        camera.insert((ScreenSpaceAmbientOcclusion::default(), ScreenSpaceReflections::default(), TemporalAntiAliasing::default()));
    }
}

fn aim_camera(
    look: Res<Look>,
    board: Res<world::Board>,
    time: Res<Time>,
    window: Single<&Window>,
    mut cameras: Query<&mut Transform, With<Camera3d>>,
) {
    let aspect = window.width() / window.height().max(1.0);
    let mut t = if look.close_up {
        Transform::from_xyz(-8.6, 1.9, 10.6).looking_at(Vec3::new(-10.0, 0.25, 3.6), Vec3::Y)
    } else {
        // Fit the board's width on narrow screens and its height on wide ones.
        let distance = 23.5f32.max(23.5 * 2.2 / aspect);
        let pitch = 54f32.to_radians();
        Transform::from_translation(Vec3::new(0.0, pitch.sin(), pitch.cos()) * distance + Vec3::new(0.0, 0.0, -0.4))
            .looking_at(Vec3::new(0.0, 0.0, -0.4), Vec3::Y)
    };
    // A short shake after each blast.
    let since = time.elapsed_secs() - board.last_blast;
    if since < 0.35 {
        let amount = 0.035 * (1.0 - since / 0.35).powi(2);
        t.translation += Vec3::new((since * 91.0).sin(), (since * 77.0).cos(), 0.0) * amount;
    }
    for mut cam in &mut cameras {
        *cam = t;
    }
}

/// Asks the window for HDR and tells the display shader what it got.
fn display_output(
    look: Res<Look>,
    mut commands: Commands,
    window: Single<(Entity, &mut DisplayTarget, Option<&WindowSurfaceColorSpaces>), With<Window>>,
    mut maps: Query<&mut DisplayMap>,
) {
    let (_, mut target, got) = window.into_inner();
    let _ = &mut commands;
    let wanted = DisplayTarget {
        hdr: look.hdr,
        paper_white_nits: look.hdr.then_some(look.paper_white),
        peak_luminance_nits: look.hdr.then_some(look.peak),
        ..default()
    };
    target.set_if_neq(wanted);
    let is_hdr = look.hdr && got.is_some_and(|g| g.resolved.is_hdr());
    for mut m in &mut maps {
        m.peak = if is_hdr { look.peak / look.paper_white } else { 1.0 };
    }
}

fn controls(keys: Res<ButtonInput<KeyCode>>, mut mode: ResMut<Mode>, mut look: ResMut<Look>, mut exit: MessageWriter<AppExit>, mut commands: Commands) {
    for (key, m, _) in Mode::ALL {
        if keys.just_pressed(key) {
            *mode = m;
        }
    }
    if keys.just_pressed(KeyCode::Tab) {
        *mode = if mode.ray_traced() { Mode::Raster } else { Mode::RtPerformance };
    }
    if keys.just_pressed(KeyCode::KeyH) {
        look.hdr = !look.hdr;
    }
    if keys.just_pressed(KeyCode::KeyR) {
        look.restir = !look.restir;
    }
    if keys.just_pressed(KeyCode::KeyC) {
        look.close_up = !look.close_up;
    }
    if keys.just_pressed(KeyCode::F1) {
        look.hud = !look.hud;
    }
    for (key, step) in [(KeyCode::BracketLeft, -100.0), (KeyCode::BracketRight, 100.0)] {
        if keys.just_pressed(key) {
            look.peak = (look.peak + step).clamp(300.0, 4000.0);
        }
    }
    for (key, step) in [(KeyCode::Minus, -20.0), (KeyCode::Equal, 20.0)] {
        if keys.just_pressed(key) {
            look.paper_white = (look.paper_white + step).clamp(80.0, 500.0);
        }
    }
    if keys.just_pressed(KeyCode::F12) {
        std::fs::create_dir_all("captures").ok();
        commands.spawn(Screenshot::primary_window()).observe(save_to_disk("captures/manual.png"));
    }
    if keys.just_pressed(KeyCode::Escape) {
        exit.write(AppExit::Success);
    }
}

fn setup_hud(mut commands: Commands) {
    commands.spawn((
        Hud,
        Text::default(),
        TextFont { font_size: FontSize::Px(20.0), ..default() },
        TextColor(Color::srgb(0.85, 0.85, 0.85)),
        Node { position_type: PositionType::Absolute, left: px(16), top: px(12), ..default() },
        Visibility::default(),
    ));
}

/// Total GPU time of the passes that were timed this frame.
pub fn gpu_ms(diagnostics: &DiagnosticsStore) -> Vec<(String, f64)> {
    diagnostics
        .iter()
        .filter(|d| d.path().as_str().ends_with("/elapsed_gpu"))
        // Passes that belong to another mode keep their old numbers; leave them out.
        .filter(|d| d.measurement().is_some_and(|m| m.time.elapsed().as_secs_f32() < 0.5))
        .filter_map(|d| {
            let name = d.path().as_str().trim_start_matches("render/").trim_end_matches("/elapsed_gpu").to_string();
            d.average().map(|v| (name, v))
        })
        .collect()
}

fn hud(
    mode: Res<Mode>,
    look: Res<Look>,
    fx: Res<fx::Fx>,
    diagnostics: Res<DiagnosticsStore>,
    window: Single<(&Window, Option<&WindowSurfaceColorSpaces>)>,
    mut text: Single<(&mut Text, &mut Visibility), With<Hud>>,
) {
    *text.1 = if look.hud { Visibility::Visible } else { Visibility::Hidden };
    if !look.hud {
        return;
    }
    let read = |p: &DiagnosticPath| diagnostics.get(p).and_then(|d| d.smoothed()).unwrap_or(0.0);
    let output = match window.1 {
        Some(c) if c.resolved.is_hdr() => format!("HDR ({:?}), white {:.0} nits, peak {:.0} nits", c.resolved, look.paper_white, look.peak),
        _ if look.hdr => "SDR (HDR asked for, but Windows did not offer it)".into(),
        _ => "SDR".into(),
    };
    text.0.0 = format!(
        "{}{}\n{:.0} fps  {:.2} ms   {}x{}   {} particles\n{output}\n\n1-7 graphics mode   Tab swap old/new   H HDR   [ ] peak   - = white\nC close-up   R ReSTIR   F1 hide this   F12 screenshot   Esc quit\nWASD / gamepad: take over player 1, Space / A: bomb",
        mode.label(),
        if look.restir && mode.ray_traced() { " + ReSTIR" } else { "" },
        read(&FrameTimeDiagnosticsPlugin::FPS),
        read(&FrameTimeDiagnosticsPlugin::FRAME_TIME),
        window.0.physical_width(),
        window.0.physical_height(),
        fx.count(),
    );
}
