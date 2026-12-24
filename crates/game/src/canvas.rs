//! Draws flat pictures in the order they are asked for, like the original's SpriteBatch.
//!
//! Coordinates are those of the original: 1920 x 1080 with (0, 0) at the bottom left. Windows of
//! another shape are wider or higher than that, never less.  Systems add to [`Canvas`] every frame and [`flush`] shows the result.

use bevy::{
    asset::{RenderAssetUsages, embedded_asset},
    camera::{Hdr, ScalingMode},
    core_pipeline::{
        Core2d, Core2dSystems,
        fullscreen_material::{FullscreenMaterial, FullscreenMaterialPlugin},
        tonemapping::{DebandDither, Tonemapping},
    },
    ecs::{
        schedule::{ScheduleConfigs, ScheduleLabel},
        system::BoxedSystem,
    },
    image::{CompressedImageFormats, ImageFilterMode, ImageSampler, ImageSamplerDescriptor, ImageType},
    prelude::*,
    render::{RenderApp, extract_component::ExtractComponent, render_resource::ShaderType},
    shader::ShaderRef,
};
use std::collections::HashMap;

pub const WIDTH: f32 = 1920.0;
pub const HEIGHT: f32 = 1080.0;

pub type Rgba = [f32; 4];
pub const WHITE: Rgba = [1.0; 4];

/// Red, green and blue from 0 to 255.
pub const fn rgb(r: u8, g: u8, b: u8) -> Rgba {
    [r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, 1.0]
}

/// A fully saturated colour. `hue` goes round once per whole number.
pub fn rainbow(hue: f32) -> Rgba {
    let h = hue.rem_euclid(1.0) * 6.0;
    let f = h.fract();
    match h as i32 {
        0 => [1.0, f, 0.0, 1.0],
        1 => [1.0 - f, 1.0, 0.0, 1.0],
        2 => [0.0, 1.0, f, 1.0],
        3 => [0.0, 1.0 - f, 1.0, 1.0],
        4 => [f, 0.0, 1.0, 1.0],
        _ => [1.0, 0.0, 1.0 - f, 1.0],
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Picture {
    /// A plain rectangle.
    Plain,
    /// Pixel art, with hard pixel edges.
    Atlas,
    /// The same file for the parts with fine detail, which hard edges would make jagged.
    AtlasSmooth,
    Font,
    Background,
    Logo,
    Light,
    /// A pointing hand, to be coloured, and the line around it.
    Hand,
    HandEdge,
    /// Pictures of the levels in 3D, side by side. See levels.rs.
    Levels,
    /// The letters of [`Fonts::plain`].
    Print,
    /// For what can be written on.
    Pencil,
    /// For round corners.
    Disc,
}

/// Part of a picture, in pixels from its top left corner.
#[derive(Clone, Copy, Debug)]
pub struct Region {
    pub picture: Picture,
    pub rect: Option<Rect>,
}

struct Quad {
    region: Region,
    centre: Vec2,
    size: Vec2,
    turn: f32,
    colour: Rgba,
}

#[derive(Resource)]
pub struct Canvas {
    quads: Vec<Quad>,
    /// At least [`WIDTH`] x [`HEIGHT`], and in the shape of the window.
    pub size: Vec2,
    /// So much at the bottom is taken by something, and the round has to be shown above that.
    pub foot: f32,
    /// Over 1 shrinks everything towards the middle, for televisions that cut off the edges.
    pub zoom_out: f32,
}

impl Default for Canvas {
    fn default() -> Self {
        Canvas { quads: vec![], size: Vec2::new(WIDTH, HEIGHT), foot: 0.0, zoom_out: 1.0 }
    }
}

impl Canvas {
    /// The bottom left corner of a 1920 x 1080 area in the middle.
    pub fn corner(&self) -> Vec2 {
        (self.size - Vec2::new(WIDTH, HEIGHT)) / 2.0
    }
    /// Which point of the canvas is at `cursor`, counted from the top left of a window this size.
    pub fn point_at(&self, cursor: Vec2, window: Vec2) -> Vec2 {
        let part = Vec2::new(cursor.x / window.x, 1.0 - cursor.y / window.y) - 0.5;
        self.size * (0.5 + part * self.zoom_out)
    }
    /// The whole canvas, cutting off what does not fit rather than stretching it.
    pub fn backdrop(&mut self) {
        let size = Vec2::new(WIDTH, HEIGHT) * (self.size / Vec2::new(WIDTH, HEIGHT)).max_element();
        let at = (self.size - size) / 2.0;
        self.whole(Picture::Background, at.x, at.y, size.x, size.y, WHITE);
    }
    /// `x` and `y` are the bottom left corner.
    pub fn draw(&mut self, region: Region, x: f32, y: f32, w: f32, h: f32, colour: Rgba) {
        self.draw_turned(region, x, y, w, h, 0.0, colour);
    }
    /// Turned anticlockwise around its middle by `turn` degrees.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_turned(&mut self, region: Region, x: f32, y: f32, w: f32, h: f32, turn: f32, colour: Rgba) {
        let size = Vec2::new(w, h);
        self.quads.push(Quad { region, centre: Vec2::new(x, y) + size / 2.0, size, turn, colour });
    }
    pub fn fill(&mut self, x: f32, y: f32, w: f32, h: f32, colour: Rgba) {
        self.draw(Region { picture: Picture::Plain, rect: None }, x, y, w, h, colour);
    }
    /// A rectangle with round corners. Best with whole numbers, or one may see where its parts meet.
    pub fn fill_round(&mut self, area: Rect, radius: f32, colour: Rgba) {
        let r = radius.min(area.width() / 2.0).min(area.height() / 2.0);
        let (low, high, size) = (area.min, area.max, area.size());
        self.fill(low.x + r, low.y, size.x - 2.0 * r, size.y, colour);
        self.fill(low.x, low.y + r, r, size.y - 2.0 * r, colour);
        self.fill(high.x - r, low.y + r, r, size.y - 2.0 * r, colour);
        // The picture is counted from its top.
        for (x, y, u, v) in [(low.x, low.y, 0.0, 64.0), (high.x - r, low.y, 64.0, 64.0), (low.x, high.y - r, 0.0, 0.0), (high.x - r, high.y - r, 64.0, 0.0)] {
            let rect = Some(Rect::new(u, v, u + 64.0, v + 64.0));
            self.draw(Region { picture: Picture::Disc, rect }, x, y, r, r, colour);
        }
    }
    /// Where everything is, to see whether it stays there. Colours may change.
    #[cfg(test)]
    pub fn drawn(&self) -> Vec<(Picture, Rect)> {
        self.quads.iter().map(|q| (q.region.picture, Rect::from_center_size(q.centre, q.size))).collect()
    }
    pub fn whole(&mut self, picture: Picture, x: f32, y: f32, w: f32, h: f32, colour: Rgba) {
        self.draw(Region { picture, rect: None }, x, y, w, h, colour);
    }
}

// --- The picture files ---------------------------------------------------------------------------

/// The path of a file in the folder `assets`, all of which end up inside the program.
macro_rules! asset {
    ($($path:expr),+) => {
        concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/", $($path),+)
    };
}
pub(crate) use asset;

/// For comparisons with the original, which had hard pixel edges everywhere.
pub fn exact() -> bool {
    cfg!(feature = "capture") && std::env::var_os("BOOMBOOM_EXACT").is_some()
}

/// Named parts of the atlas, each a list of frames.
#[derive(Resource)]
pub struct Atlas(HashMap<&'static str, Vec<Region>>);

impl Atlas {
    /// Reads libGDX's text format: a name, then indented "key: value" lines.
    pub fn parse(text: &'static str) -> Self {
        let mut found: HashMap<&str, Vec<(i32, Region)>> = HashMap::new();
        let mut name = "";
        let mut corner = Vec2::ZERO;
        let mut size = Vec2::ZERO;
        for line in text.lines() {
            let Some((key, value)) = line.trim().split_once(": ") else {
                name = line.trim();
                continue;
            };
            let pair = || {
                let (a, b) = value.split_once(", ").expect("two numbers");
                Vec2::new(a.parse().expect("a number"), b.parse().expect("a number"))
            };
            match key {
                "xy" => corner = pair(),
                "size" if line.starts_with(' ') => size = pair(),
                "index" => {
                    let mut rect = Rect::from_corners(corner, corner + size);
                    let mut picture = Picture::Atlas;
                    if size.x > 20.0 && !exact() {
                        // Stay half a pixel inside so that smoothing does not mix in the neighbours.
                        picture = Picture::AtlasSmooth;
                        rect = rect.inflate(-0.5);
                    }
                    let index = value.parse().expect("a number");
                    found.entry(name).or_default().push((index, Region { picture, rect: Some(rect) }));
                }
                _ => {}
            }
        }
        let sorted = found.into_iter().map(|(name, mut frames)| {
            frames.sort_by_key(|f| f.0);
            (name, frames.into_iter().map(|f| f.1).collect())
        });
        Atlas(sorted.collect())
    }

    pub fn frame(&self, name: &str, index: usize) -> Region {
        self.0[name][index]
    }
}

struct Glyph {
    rect: Rect,
    offset: Vec2,
    advance: f32,
}

/// All texts are drawn with one of these.
#[derive(Resource)]
pub struct Fonts {
    /// That of the original, for titles and scores.
    pub fancy: Font,
    /// A clear one that is easy to read when small, for everything else.
    pub plain: Font,
}

impl Fonts {
    pub fn new() -> Self {
        Fonts {
            fancy: Font::parse(include_str!(asset!("fonts/Andy.fnt")), Picture::Font),
            plain: Font::parse(include_str!(asset!("fonts/Menu.fnt")), Picture::Print),
        }
    }
}

pub struct Font {
    picture: Picture,
    glyphs: HashMap<u32, Glyph>,
    kerning: HashMap<(u32, u32), f32>,
    line_height: f32,
    base: f32,
    /// Height of a capital letter.
    pub cap: f32,
}

impl Font {
    fn parse(text: &str, picture: Picture) -> Self {
        let mut font =
            Font { picture, glyphs: HashMap::new(), kerning: HashMap::new(), line_height: 0.0, base: 0.0, cap: 0.0 };
        for line in text.lines() {
            let number = |key: &str| -> f32 {
                let found = line.split_whitespace().filter_map(|w| w.split_once('=')).find(|(k, _)| *k == key);
                found.and_then(|(_, v)| v.parse().ok()).unwrap_or(0.0)
            };
            if line.starts_with("common ") {
                font.line_height = number("lineHeight");
                font.base = number("base");
            } else if line.starts_with("char ") {
                let corner = Vec2::new(number("x"), number("y"));
                let size = Vec2::new(number("width"), number("height"));
                let offset = Vec2::new(number("xoffset"), number("yoffset"));
                if number("id") as u32 == 'M' as u32 {
                    font.cap = size.y;
                }
                let glyph = Glyph { rect: Rect::from_corners(corner, corner + size), offset, advance: number("xadvance") };
                font.glyphs.insert(number("id") as u32, glyph);
            } else if line.starts_with("kerning ") {
                font.kerning.insert((number("first") as u32, number("second") as u32), number("amount"));
            }
        }
        font
    }

    /// Calls `each` for every glyph with its distance from the start of its line, and returns the width.
    fn lay_out(&self, line: &str, mut each: impl FnMut(&Glyph, f32)) -> f32 {
        let mut pen = 0.0;
        let mut before = 0;
        for c in line.chars() {
            let Some(glyph) = self.glyphs.get(&(c as u32)) else { continue };
            pen += self.kerning.get(&(before, c as u32)).copied().unwrap_or(0.0);
            each(glyph, pen);
            pen += glyph.advance;
            before = c as u32;
        }
        pen
    }

    pub fn width(&self, text: &str) -> f32 {
        text.lines().map(|l| self.lay_out(l, |_, _| {})).fold(0.0, f32::max)
    }
    /// Whether it can show this one. Others are left out.
    pub fn has(&self, c: char) -> bool {
        self.glyphs.contains_key(&(c as u32))
    }
    /// The scale for a text that must not be wider than this.
    pub fn fit(&self, text: &str, width: f32, scale: f32) -> f32 {
        scale.min(width / self.width(text).max(1.0))
    }
    /// Breaks lines so that they are at most this wide.
    pub fn wrap(&self, text: &str, width: f32) -> String {
        let mut wrapped = String::new();
        for line in text.lines() {
            let mut start = wrapped.len();
            for word in line.split_whitespace() {
                if wrapped.len() > start {
                    let before = wrapped.len();
                    wrapped.push(' ');
                    wrapped.push_str(word);
                    if self.width(&wrapped[start..]) <= width {
                        continue;
                    }
                    wrapped.truncate(before);
                    wrapped.push('\n');
                    start = wrapped.len();
                }
                wrapped.push_str(word);
            }
            wrapped.push('\n');
        }
        wrapped.pop();
        wrapped
    }

    /// `top` is the top of the capital letters of the first line.
    pub fn draw(&self, canvas: &mut Canvas, text: &str, left: f32, top: f32, colour: Rgba) {
        self.draw_scaled(canvas, text, left, top, 1.0, colour);
    }
    #[allow(clippy::too_many_arguments)]
    pub fn draw_scaled(&self, canvas: &mut Canvas, text: &str, left: f32, top: f32, scale: f32, colour: Rgba) {
        for (i, line) in text.lines().enumerate() {
            let ceiling = top.round() + (self.base - self.cap - i as f32 * self.line_height) * scale;
            self.lay_out(line, |glyph, pen| {
                let size = glyph.rect.size() * scale;
                if size.x > 0.0 {
                    let region = Region { picture: self.picture, rect: Some(glyph.rect) };
                    let x = left.round() + (pen + glyph.offset.x) * scale;
                    canvas.draw(region, x, ceiling - glyph.offset.y * scale - size.y, size.x, size.y, colour);
                }
            });
        }
    }
}

#[derive(Resource)]
pub struct Pictures([Handle<Image>; 13]);

fn load(app: &mut App) {
    app.insert_resource(Atlas::parse(include_str!(asset!("pictures/sprites.pack"))));
    app.insert_resource(Fonts::new());
    let mut images = app.world_mut().resource_mut::<Assets<Image>>();
    let [edge, inside, pencil, disc] = crate::pointers::pictures().map(|image| images.add(image));
    let mut add = |png: &[u8], magnify: ImageFilterMode| {
        let magnify = if exact() { ImageFilterMode::Nearest } else { magnify };
        let sampler =
            ImageSampler::Descriptor(ImageSamplerDescriptor { mag_filter: magnify, ..ImageSamplerDescriptor::linear() });
        let kind = ImageType::Extension(if png.starts_with(b"\x89PNG") { "png" } else { "jpg" });
        // "Not sRGB": keep the stored values as they are. See gamma.wesl.
        let formats = CompressedImageFormats::NONE;
        let image = Image::from_buffer(png, kind, formats, false, sampler, RenderAssetUsages::RENDER_WORLD);
        images.add(image.expect("the built-in pictures are valid"))
    };
    let atlas = include_bytes!(asset!("pictures/sprites.png"));
    let handles = [
        Handle::default(),
        add(atlas, ImageFilterMode::Nearest),
        add(atlas, ImageFilterMode::Linear),
        add(include_bytes!(asset!("fonts/Andy.png")), ImageFilterMode::Linear),
        add(include_bytes!(asset!("pictures/background.png")), ImageFilterMode::Linear),
        add(include_bytes!(asset!("pictures/logo.png")), ImageFilterMode::Linear),
        add(include_bytes!(asset!("pictures/light.png")), ImageFilterMode::Linear),
        inside,
        edge,
        add(include_bytes!(asset!("pictures/levels.jpg")), ImageFilterMode::Linear),
        add(include_bytes!(asset!("fonts/Menu.png")), ImageFilterMode::Linear),
        pencil,
        disc,
    ];
    app.insert_resource(Pictures(handles));
}

// --- Showing it ----------------------------------------------------------------------------------

pub struct CanvasPlugin;

impl Plugin for CanvasPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "gamma.wesl");
        load(app);
        app.add_plugins(FullscreenMaterialPlugin::<ToLight>::default())
            .insert_resource(ClearColor(Color::BLACK))
            .init_resource::<Canvas>()
            .add_systems(Startup, |mut commands: Commands| {
                commands.spawn((
                    Camera2d,
                    // Over the 3D look, if that is on.
                    Camera { order: 1, ..default() },
                    Hdr,
                    Msaa::Off,
                    (Tonemapping::None, DebandDither::Disabled),
                    Projection::Orthographic(OrthographicProjection {
                        scaling_mode: ScalingMode::Fixed { width: WIDTH, height: HEIGHT },
                        ..OrthographicProjection::default_2d()
                    }),
                    Transform::from_xyz(WIDTH / 2.0, HEIGHT / 2.0, 0.0),
                    ToLight::default(),
                ));
            });
    }
}

#[derive(Component, ExtractComponent, Clone, Copy, ShaderType, Default)]
#[extract_app(RenderApp)]
pub struct ToLight {
    /// 1 while the display shows HDR.
    pub hdr: Vec4,
}

impl FullscreenMaterial for ToLight {
    fn fragment_shader() -> ShaderRef {
        "embedded://boomboom/gamma.wesl".into()
    }
    fn schedule() -> impl ScheduleLabel + Clone {
        Core2d
    }
    fn schedule_configs(system: ScheduleConfigs<BoxedSystem>) -> ScheduleConfigs<BoxedSystem> {
        system.in_set(Core2dSystems::PostProcess)
    }
}

/// The smallest area in the shape of the window that has room for the original's.
fn fit(window: Vec2) -> Vec2 {
    window / (window / Vec2::new(WIDTH, HEIGHT)).min_element()
}

/// Goes before everything that draws or looks at the mouse.
pub fn measure(mut canvas: ResMut<Canvas>, window: Single<&Window>) {
    let window = window.physical_size();
    if window.x > 0 && window.y > 0 {
        canvas.size = fit(window.as_vec2());
    }
}

/// Turns this frame's drawing into sprites, reusing those of the last frame.
pub fn flush(
    mut commands: Commands,
    mut canvas: ResMut<Canvas>,
    pictures: Res<Pictures>,
    camera: Single<(&mut Transform, &mut Projection), (With<Camera2d>, Without<Sprite>)>,
    mut sprites: Query<(&mut Sprite, &mut Transform, &mut Visibility)>,
    mut pool: Local<Vec<Entity>>,
) {
    let (mut camera, mut projection) = camera.into_inner();
    camera.translation = (canvas.size / 2.0).extend(0.0);
    if let Projection::Orthographic(p) = &mut *projection {
        p.scaling_mode = ScalingMode::Fixed { width: canvas.size.x, height: canvas.size.y };
        p.scale = canvas.zoom_out;
    }
    for (i, quad) in canvas.quads.iter().enumerate() {
        let [r, g, b, a] = quad.colour;
        let sprite = Sprite {
            image: pictures.0[quad.region.picture as usize].clone(),
            rect: quad.region.rect,
            custom_size: Some(quad.size),
            color: Color::linear_rgba(r, g, b, a),
            ..default()
        };
        // Later means nearer.
        let mut place = Transform::from_translation(quad.centre.extend(i as f32 * 0.01));
        place.rotation = Quat::from_rotation_z(quad.turn.to_radians());
        match pool.get(i).and_then(|e| sprites.get_mut(*e).ok()) {
            Some(mut old) => (*old.0, *old.1, *old.2) = (sprite, place, Visibility::Visible),
            None => pool.push(commands.spawn((sprite, place, Visibility::Visible)).id()),
        }
    }
    for unused in pool.iter().skip(canvas.quads.len()) {
        if let Ok((_, _, mut visibility)) = sprites.get_mut(*unused) {
            visibility.set_if_neq(Visibility::Hidden);
        }
    }
    canvas.quads.clear();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_atlas() {
        let atlas = Atlas::parse(include_str!(asset!("pictures/sprites.pack")));
        for world in 0..7 {
            assert_eq!(atlas.0[format!("World{world}").as_str()].len(), 9);
        }
        for (name, frames) in [("Items", 29), ("Bomb", 3), ("Explosion", 24), ("Rocket", 4), ("Char_Old_Man_4_C1", 15)] {
            assert!(atlas.0[name].len() >= frames, "{name} has only {}", atlas.0[name].len());
        }
    }

    /// If one was there twice, all those after it would be pictures of something else.
    #[test]
    fn every_item_has_a_picture_of_its_own() {
        let atlas = Atlas::parse(include_str!(asset!("pictures/sprites.pack")));
        let places: std::collections::HashSet<String> = atlas.0["Items"].iter().map(|r| format!("{:?}", r.rect)).collect();
        assert_eq!(places.len(), atlas.0["Items"].len());
    }

    #[test]
    fn keeps_the_picture_in_shape() {
        for (window, canvas) in [((1920, 1080), (1920, 1080)), ((5120, 2160), (2560, 1080)), ((960, 1080), (1920, 2160))] {
            let vec = |(x, y)| Vec2::new(x as f32, y as f32);
            assert_eq!(fit(vec(window)), vec(canvas));
        }
    }

    #[test]
    fn finds_what_is_under_the_mouse() {
        let window = Vec2::new(5120.0, 2160.0);
        let mut canvas = Canvas { size: fit(window), ..default() };
        assert_eq!(canvas.point_at(Vec2::ZERO, window), Vec2::new(0.0, 1080.0));
        assert_eq!(canvas.point_at(window, window), Vec2::new(2560.0, 0.0));
        // Shrunk by half, the corner of the window is half a canvas outside.
        canvas.zoom_out = 2.0;
        assert_eq!(canvas.point_at(window, window), Vec2::new(3840.0, -540.0));
    }

    #[test]
    fn rainbow_goes_round() {
        assert_eq!(rainbow(0.0), [1.0, 0.0, 0.0, 1.0]);
        assert_eq!(rainbow(0.5), [0.0, 1.0, 1.0, 1.0]);
        assert_eq!(rainbow(3.0), rainbow(0.0));
    }
}
