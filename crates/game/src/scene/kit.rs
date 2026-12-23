//! The shapes and materials things are made of.

use super::{
    make::{self, traceable},
    theme::{self, Coat, Draft, Ground, Lamp, Model, Part, Prop, RawModel, Rubble, Scenery, Skin, Theme},
};
use crate::{
    canvas::{Atlas, asset},
    classic::{PLAYER_COLOURS, item_frame},
    settings::{Quality, Settings},
};
use bevy::{
    asset::RenderAssetUsages,
    image::{CompressedImageFormats, ImageSampler, ImageType},
    pbr::{ExtendedMaterial, MaterialExtension},
    prelude::*,
    render::render_resource::AsBindGroup,
    shader::ShaderRef,
};
use boomboom_rules::{ItemKind, Level, MAX_PLAYERS};
use std::{
    collections::HashMap,
    f32::consts::PI,
    sync::{Mutex, mpsc},
};

/// Direction of the moon. Behind the board, so that wet floor glints towards the viewer.
pub const MOON: Vec3 = Vec3::new(-6.0, 12.0, -4.5);

pub type Metal = Handle<StandardMaterial>;
pub type Water = ExtendedMaterial<StandardMaterial, Wet>;

/// Puddles and ripples on top of a normal material. See shaders/wet.wesl.
#[derive(Asset, AsBindGroup, Reflect, Debug, Clone, Default)]
pub struct Wet {
    /// Time, how much is under water, strength of the ripples, and glow.
    #[uniform(100)]
    pub params: Vec4,
    /// What else the ground is, and how strongly.
    #[uniform(100)]
    pub look: Vec4,
}

impl MaterialExtension for Wet {
    fn fragment_shader() -> ShaderRef {
        "embedded://boomboom/scene/shaders/wet.wesl".into()
    }
    fn deferred_fragment_shader() -> ShaderRef {
        "embedded://boomboom/scene/shaders/wet.wesl".into()
    }
}

/// The old man, in the colours of one player.
#[derive(Clone)]
pub struct Clothes {
    pub coat: Metal,
    pub trim: Metal,
    pub hat: Metal,
}

#[derive(Resource)]
pub struct Kit {
    /// One for each level.
    pub themes: Vec<Theme>,
    // The temple.
    pub pool: Handle<Water>,
    pub marble: Metal,
    /// Without any pattern, to stand out from the floor.
    pub pale: Metal,
    pub gold: Metal,
    pub chunk: Handle<Mesh>,
    pub kerb: Handle<Mesh>,
    pub column: [Handle<Mesh>; 3],
    pub bowl: Handle<Mesh>,
    // Things.
    pub ball: Handle<Mesh>,
    pub cap: Handle<Mesh>,
    pub iron: Metal,
    pub steel: Metal,
    pub red: Metal,
    pub putty: Metal,
    pub screen: Metal,
    pub blink: Metal,
    pub hull: Handle<Mesh>,
    pub fin: Handle<Mesh>,
    pub rod: Handle<Mesh>,
    pub beam: Metal,
    pub items: Vec<Handle<Mesh>>,
    pub peel: Handle<Mesh>,
    pub art: Metal,
    pub art_lit: Metal,
    // People.
    pub clothes: Vec<Clothes>,
    pub skin: Metal,
    pub sick_skin: Metal,
    pub hair: Metal,
    pub dark: Metal,
    pub leather: Metal,
    pub teeth: Metal,
    pub wood: Metal,
    pub eyes: Metal,
    pub halo_gold: Metal,
    pub ice: Metal,
    pub fur: Metal,
    pub torso: Handle<Mesh>,
    pub belt: Handle<Mesh>,
    pub crook: Handle<Mesh>,
    pub ring: Handle<Mesh>,
    pub hat: Handle<Mesh>,
    pub robe: Handle<Mesh>,
    pub white: Metal,
    pub wing: Handle<Mesh>,
}

impl Kit {
    pub fn item(&self, kind: ItemKind) -> Handle<Mesh> {
        self.items[item_frame(kind)].clone()
    }
}

/// The slow part of the work, done in the background while the menu is already there.
struct Made {
    themes: Vec<Draft>,
    ground: Vec<make::TextureSet>,
    chart: [Image; 2],
    brick: make::TextureSet,
    block: make::TextureSet,
    mosaic: make::TextureSet,
    gold: make::TextureSet,
    art: Image,
    items: Vec<Mesh>,
    peel: Mesh,
}

#[derive(Resource)]
pub struct Making(Mutex<mpsc::Receiver<Made>>);

impl Making {
    pub fn start() -> Self {
        let (sender, receiver) = mpsc::channel();
        std::thread::spawn(move || sender.send(make_all()));
        Making(Mutex::new(receiver))
    }
}

fn make_all() -> Made {
    let atlas = Atlas::parse(include_str!(asset!("pictures/sprites.pack")));
    let art = Image::from_buffer(
        include_bytes!(asset!("pictures/sprites.png")),
        ImageType::Extension("png"),
        CompressedImageFormats::NONE,
        true,
        ImageSampler::nearest(),
        RenderAssetUsages::RENDER_WORLD,
    )
    .expect("the built-in pictures are valid");
    let size = art.size();
    let pixels = art.data.as_ref().expect("just loaded");
    let part = |name: &str, frame: usize| atlas.frame(name, frame).rect.expect("part of the atlas");
    let items = (0..29).map(|i| make::relief(pixels, size, part("Items", i), true)).collect();
    let peel = make::relief(pixels, size, part("BananaPeel", 0), false);
    Made {
        themes: Level::ALL.map(theme::draft).into(),
        ground: theme::ground_textures(),
        chart: super::shape::chart(),
        brick: make::brick_texture(),
        block: make::block_texture(),
        mosaic: make::mosaic_texture(),
        gold: make::gold_texture(),
        items,
        peel,
        art,
    }
}

fn linear([r, g, b, _]: crate::canvas::Rgba) -> Color {
    // The classic colours are stored values, as in image files.
    Color::srgb(r, g, b)
}

const POOL_GLOW: f32 = 170.0;

pub fn unpack(
    mut commands: Commands,
    making: Res<Making>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    mut water: ResMut<Assets<Water>>,
    mut images: ResMut<Assets<Image>>,
) {
    let Some(made) = making.0.lock().ok().and_then(|m| m.try_recv().ok()) else { return };
    let grounds: Vec<StandardMaterial> = made.ground.into_iter().map(|t| t.material(&mut images)).collect();
    let block = made.block.material(&mut images);
    let art = images.add(made.art);

    let mut flat = |r: f32, g: f32, b: f32, rough: f32| {
        mats.add(StandardMaterial { base_color: Color::srgb(r, g, b), perceptual_roughness: rough, ..default() })
    };
    let skin = flat(0.90, 0.64, 0.50, 0.42);
    let sick_skin = flat(0.45, 0.78, 0.30, 0.42);
    let hair = flat(0.72, 0.72, 0.73, 0.85);
    let dark = flat(0.10, 0.10, 0.11, 0.5);
    let leather = flat(0.22, 0.22, 0.24, 0.45);
    let teeth = flat(0.95, 0.95, 0.90, 0.3);
    let wood = flat(0.66, 0.42, 0.10, 0.4);
    let red = flat(0.75, 0.05, 0.04, 0.35);
    let putty = flat(0.42, 0.39, 0.26, 0.7);
    let fur = flat(0.95, 0.95, 0.97, 0.95);
    let white = flat(0.93, 0.93, 0.96, 0.7);
    let clothes = (0..MAX_PLAYERS)
        .map(|i| {
            let [coat, trim, hat] = PLAYER_COLOURS[i].map(|c| {
                mats.add(StandardMaterial { base_color: linear(c), perceptual_roughness: 0.65, ..default() })
            });
            Clothes { coat, trim, hat }
        })
        .collect();
    let mut glowing = |r: f32, g: f32, b: f32, strength: f32| {
        let emissive = LinearRgba::rgb(r, g, b) * strength;
        mats.add(StandardMaterial { base_color: Color::linear_rgb(r * 0.3, g * 0.3, b * 0.3), emissive, emissive_exposure_weight: 1.0, ..default() })
    };
    let eyes = glowing(0.05, 0.9, 1.0, 1500.0);
    let halo_gold = glowing(1.0, 0.75, 0.15, 900.0);
    let beam = glowing(0.12, 1.0, 0.04, 1400.0);
    let screen = glowing(1.0, 0.55, 0.05, 300.0);
    let blink = glowing(1.0, 0.04, 0.02, 3000.0);

    // The same marble without puddles, for everything but the floor.
    let marble = mats.add(grounds[0].clone());
    let mut wet = |base: StandardMaterial, params: Vec4| water.add(Water { base, extension: Wet { params, look: Vec4::ZERO } });
    let dark_water = StandardMaterial {
        base_color: Color::linear_rgb(0.006, 0.030, 0.036),
        perceptual_roughness: 0.03,
        reflectance: 0.95,
        // Its glow is set in the shader.
        emissive_exposure_weight: 1.0,
        ..default()
    };
    let sphere = |radius: f32| traceable(Sphere::new(radius).mesh().uv(40, 28));
    let torus = |minor: f32, major: f32| {
        traceable(Torus { minor_radius: minor, major_radius: major }.mesh().minor_resolution(12).major_resolution(40))
    };

    let pool = wet(dark_water, Vec4::new(0.0, 2.0, 1.2, POOL_GLOW));
    let [colours, surfaces] = made.chart.map(|image| images.add(image));
    let mut skins: HashMap<Skin, Metal> = HashMap::new();
    let mut coated = |skin: Skin, material: StandardMaterial| _ = skins.insert(skin, mats.add(material));
    coated(Skin::Painted, StandardMaterial {
        base_color_texture: Some(colours.clone()),
        metallic_roughness_texture: Some(surfaces),
        perceptual_roughness: 1.0,
        metallic: 1.0,
        ..default()
    });
    coated(Skin::Brick, made.brick.material(&mut images));
    coated(Skin::Ice, StandardMaterial {
        // Lighter and darker sides, as painted.
        base_color: Color::linear_rgb(0.06, 0.62, 0.78),
        base_color_texture: Some(colours.clone()),
        emissive: LinearRgba::rgb(0.0, 0.34, 0.50) * 70.0,
        emissive_texture: Some(colours.clone()),
        emissive_exposure_weight: 1.0,
        perceptual_roughness: 0.07,
        reflectance: 0.9,
        ..default()
    });
    let glow = |colour: Vec3, strength: f32| StandardMaterial {
        base_color: Color::BLACK,
        emissive: LinearRgba::rgb(colour.x, colour.y, colour.z) * strength,
        emissive_exposure_weight: 1.0,
        ..default()
    };
    coated(Skin::Ember, glow(Vec3::new(1.0, 0.40, 0.06), 420.0));
    coated(Skin::Lamp, glow(Vec3::new(1.0, 0.62, 0.22), 900.0));
    for (i, colour) in theme::NEON.into_iter().enumerate() {
        coated(Skin::Neon(i), glow(colour, 480.0));
    }
    for (i, (r, g, b)) in [(0.92, 0.72, 0.86), (1.06, 0.74, 0.74), (0.78, 0.72, 0.98)].into_iter().enumerate() {
        coated(Skin::Block(i), StandardMaterial { base_color: Color::linear_rgb(r, g, b), ..block.clone() });
    }
    coated(Skin::Masonry, StandardMaterial { base_color: Color::linear_rgb(3.4, 2.4, 1.1), ..block });
    coated(Skin::Mosaic, made.mosaic.material(&mut images));
    for (i, ([r, g, b], rough, metallic)) in theme::PLAIN.into_iter().enumerate() {
        coated(Skin::Plain(i), StandardMaterial { base_color: Color::srgb(r, g, b), perceptual_roughness: rough, metallic, ..default() });
    }
    let coat = |skin: Skin| if skin == Skin::Pool { Coat::Wet(pool.clone()) } else { Coat::Solid(skins[&skin].clone()) };
    let mut ground = |g: Ground<usize>| {
        let mut base = g.texture.map_or_else(StandardMaterial::default, |t| grounds[t].clone());
        base.base_color = Color::linear_rgb(g.tint.x, g.tint.y, g.tint.z);
        base.reflectance = g.shine;
        // Its glow is set in the shader.
        base.emissive_exposure_weight = 1.0;
        if g.texture.is_none() {
            base.perceptual_roughness = if g.look.x == 1.0 { 0.16 } else { 0.03 };
        }
        water.add(Water { base, extension: Wet { params: g.params, look: g.look } })
    };
    let themes = made
        .themes
        .into_iter()
        .map(|draft| {
            let mut model = |raw: RawModel| Model {
                parts: raw
                    .parts
                    .into_iter()
                    .map(|p| Part { mesh: meshes.add(p.mesh), skin: coat(p.skin), at: p.at, motion: p.motion })
                    .collect(),
            };
            let scenery = draft.scenery.map(|s| Scenery {
                border: s.border.into_iter().map(&mut model).collect(),
                gap: s.gap,
                carpet: s.carpet.map(|kinds| kinds.into_iter().map(&mut model).collect()),
                props: s.props.into_iter().map(|p| Prop { model: model(p.model), high: p.high, wide: p.wide, share: p.share }).collect(),
                fullness: s.fullness,
                passing: s.passing.into_iter().map(&mut model).collect(),
                lamp: s.lamp.map(|l| Lamp { model: model(l.model), at: l.at, colour: l.colour, strength: l.strength, flame: l.flame }),
                back: s.back.into_iter().map(&mut model).collect(),
                drop: s.drop,
            });
            let air = &draft.air;
            let colour = |c: Vec3| Color::linear_rgb(c.x, c.y, c.z);
            let gradient =
                EnvironmentMapLight::hemispherical_gradient(&mut images, colour(air.above), colour(air.around), colour(air.below));
            Theme {
                blocks: draft.blocks.map(&mut model),
                barriers: draft.barriers.map(&mut model),
                hammered: model(draft.hammered),
                facing: draft.facing,
                rubble: draft.rubble.map(|r| Rubble { skins: r.skins.iter().map(|s| skins[s].clone()).collect(), flat: r.flat }),
                floor: ground(draft.floor),
                ground: ground(draft.ground),
                sky: EnvironmentMapLight { specular_map: images.add(draft.sky), ..gradient.with_intensity(air.strength) },
                air: draft.air,
                weather: draft.weather,
                scenery,
            }
        })
        .collect();

    let kit = Kit {
        themes,
        pool,
        marble,
        pale: mats.add(StandardMaterial { base_color: Color::linear_rgb(0.80, 0.70, 0.54), perceptual_roughness: 0.42, ..default() }),
        gold: mats.add(made.gold.material(&mut images)),
        chunk: meshes.add(make::rounded_box(Vec3::ONE, 0.12)),
        kerb: meshes.add(make::rounded_box(Vec3::new(1.0, 0.5, 0.35), 0.05)),
        column: [
            meshes.add(make::lathe(
                &[(0.0, 0.0), (0.56, 0.0), (0.58, 0.06), (0.56, 0.14), (0.47, 0.18), (0.49, 0.26), (0.42, 0.30), (0.0, 0.30)],
                48,
                None,
            )),
            meshes.add(make::lathe(&[(0.40, 0.0), (0.38, 1.6), (0.33, 3.3)], 96, Some((16, 0.045)))),
            meshes.add(make::lathe(
                &[(0.0, 0.0), (0.36, 0.0), (0.40, 0.08), (0.36, 0.14), (0.52, 0.34), (0.60, 0.40), (0.60, 0.52), (0.0, 0.52)],
                48,
                None,
            )),
        ],
        bowl: meshes.add(make::lathe(
            &[
                (0.0, 0.0), (0.17, 0.0), (0.09, 0.08), (0.08, 0.55), (0.20, 0.66), (0.33, 0.82), (0.36, 0.92), (0.31, 0.92),
                (0.24, 0.80), (0.0, 0.74),
            ],
            48,
            None,
        )),
        ball: meshes.add(sphere(1.0)),
        cap: meshes.add(make::lathe(&[(0.0, 0.0), (0.10, 0.0), (0.11, 0.03), (0.10, 0.10), (0.06, 0.12), (0.0, 0.12)], 32, None)),
        iron: mats.add(StandardMaterial {
            base_color: Color::linear_rgb(0.012, 0.013, 0.018),
            perceptual_roughness: 0.13,
            reflectance: 0.8,
            ..default()
        }),
        steel: mats.add(StandardMaterial {
            base_color: Color::linear_rgb(0.30, 0.31, 0.34),
            perceptual_roughness: 0.3,
            metallic: 0.8,
            ..default()
        }),
        // Standing up, nose at the top.
        hull: meshes.add(make::lathe(
            &[(0.0, -0.26), (0.10, -0.26), (0.08, -0.20), (0.115, -0.14), (0.12, 0.12), (0.10, 0.22), (0.06, 0.30), (0.0, 0.34)],
            32,
            None,
        )),
        fin: meshes.add(make::rounded_box(Vec3::new(0.40, 0.14, 0.025), 0.01)),
        rod: meshes.add(make::lathe(&[(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)], 16, None)),
        beam,
        items: made.items.into_iter().map(|m| meshes.add(m)).collect(),
        peel: meshes.add(made.peel),
        art: mats.add(StandardMaterial { base_color_texture: Some(art.clone()), perceptual_roughness: 0.6, ..default() }),
        art_lit: mats.add(StandardMaterial {
            base_color_texture: Some(art.clone()),
            // So that they can be told apart in the dark.
            emissive: LinearRgba::WHITE * 45.0,
            emissive_exposure_weight: 1.0,
            emissive_texture: Some(art),
            perceptual_roughness: 0.35,
            ..default()
        }),
        clothes,
        skin,
        sick_skin,
        hair,
        dark,
        leather,
        teeth,
        wood,
        red,
        putty,
        screen,
        blink,
        eyes,
        halo_gold,
        fur,
        white,
        ice: mats.add(StandardMaterial {
            base_color: Color::linear_rgba(0.25, 0.6, 1.0, 0.45),
            emissive: LinearRgba::rgb(0.03, 0.12, 0.25) * 300.0,
            emissive_exposure_weight: 1.0,
            perceptual_roughness: 0.08,
            reflectance: 0.9,
            alpha_mode: AlphaMode::Blend,
            ..default()
        }),
        torso: meshes.add(make::lathe(
            &[
                (0.0, 0.0), (0.25, 0.0), (0.28, 0.02), (0.29, 0.06), (0.287, 0.12), (0.275, 0.18), (0.25, 0.25), (0.215, 0.31),
                (0.17, 0.36), (0.12, 0.395), (0.06, 0.41), (0.0, 0.412),
            ],
            40,
            None,
        )),
        belt: meshes.add(make::lathe(&[(0.20, 0.0), (0.215, 0.02), (0.15, 0.075), (0.11, 0.08)], 40, None)),
        crook: meshes.add(torus(0.022, 0.06)),
        ring: meshes.add(torus(0.022, 0.17)),
        hat: meshes.add(make::lathe(&[(0.245, 0.0), (0.235, 0.08), (0.15, 0.22), (0.05, 0.34), (0.0, 0.36)], 32, None)),
        robe: meshes.add(make::lathe(
            &[(0.0, 0.0), (0.42, 0.0), (0.44, 0.05), (0.30, 0.45), (0.22, 0.85), (0.24, 1.0), (0.14, 1.15), (0.0, 1.18)],
            48,
            Some((9, 0.03)),
        )),
        wing: meshes.add(make::rounded_box(Vec3::ONE, 0.2)),
    };
    commands.insert_resource(kit);
}

/// Low enough to look over at what is behind it.
pub const fn stage_height() -> f32 {
    0.66
}

pub fn ripple(stage: Res<super::Stage>, settings: Res<Settings>, kit: Res<Kit>, mut water: ResMut<Assets<Water>>) {
    let theme = &kit.themes[stage.level];
    for handle in [&theme.floor, &theme.ground, &kit.pool] {
        if let Some(mut m) = water.get_mut(handle) {
            let params = &mut m.extension.params;
            params.x = stage.clock;
            // Falling drops take a lot of work.
            params.z = if settings.quality == Quality::High { params.z.abs() } else { -params.z.abs() };
        }
    }
}

/// Which way a model that faces the viewer has to turn to look there.
pub fn turn_to(dir: boomboom_rules::Dir) -> f32 {
    use boomboom_rules::Dir::*;
    match dir {
        Down => 0.0,
        Right => PI / 2.0,
        Up => PI,
        Left => -PI / 2.0,
    }
}
