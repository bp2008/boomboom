//! The shapes and materials things are made of.

use super::{
    beast::Pelt,
    critters,
    ideas::Looks,
    make::{self, traceable},
    sky,
    tracks,
    woods,
    theme::{self, Coat, Draft, Gate, Ground, Lamp, Land, Model, Part, Prop, RawModel, Rubble, Scenery, Skin, Theme},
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
#[derive(Asset, AsBindGroup, Reflect, Debug, Clone, Default, PartialEq)]
pub struct Wet {
    /// Time, how much is under water, strength of the ripples, and glow.
    #[uniform(100)]
    pub params: Vec4,
    /// What else the ground is, and how strongly. Then how wet everything is from rain, and how much
    /// snow lies on it.
    #[uniform(100)]
    pub look: Vec4,
    /// Half the size of the board, and 1 if there is a map of it with water that was spilt.
    #[uniform(100)]
    pub board: Vec4,
    /// See [`super::flood`].
    #[texture(101)]
    #[sampler(102)]
    pub flood: Option<Handle<Image>>,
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
    /// What everything they are made of is covered with.
    coats: HashMap<Skin, Coat>,
    /// How the ground of each level is by itself, on the board and around it.
    pub grounds: Vec<[Wet; 2]>,
    /// What gets wet or snowed on otherwise.
    pub weathered: Vec<Handle<Water>>,
    /// What shines a little by itself, and how strongly: items and ice.
    pub faint: Vec<(Metal, LinearRgba)>,
    /// See [`sky::skies`].
    pub skies: Vec<Handle<Image>>,
    /// The burning end of a torch.
    pub ember: Metal,
    /// Faeries of each colour, the wings of glowbugs, and what glows on them.
    pub faeries: Vec<Metal>,
    pub gauze: Metal,
    pub lantern: Metal,
    /// Footprints in snow.
    pub track: Metal,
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
    /// The eyes in the bushes of the spooky woods, and what makes them glow.
    pub glare: Handle<Mesh>,
    pub glaring: Metal,
    /// What werewolves are made of.
    pub pelt: Pelt,
    /// What only the experiments and the graveyard have.
    pub ideas: Looks,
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
    /// Something that is only made when it is needed.
    pub fn model(&self, raw: RawModel, meshes: &mut Assets<Mesh>) -> Model {
        coated_with(&self.coats, raw, meshes)
    }
}

fn coated_with(coats: &HashMap<Skin, Coat>, raw: RawModel, meshes: &mut Assets<Mesh>) -> Model {
    let parts = raw.parts.into_iter().map(|p| Part { mesh: meshes.add(p.mesh), skin: coats[&p.skin].clone(), at: p.at, motion: p.motion });
    Model { parts: parts.collect(), lights: raw.lights }
}

/// How many pictures there are of items, with some that are not used.
const ITEM_PICTURES: usize = 55;

/// The slow part of the work, done in the background while the menu is already there.
struct Made {
    themes: Vec<Draft>,
    skies: Vec<Image>,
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
    let items = (0..ITEM_PICTURES).map(|i| make::relief(pixels, size, part("Items", i), true)).collect();
    let peel = make::relief(pixels, size, part("BananaPeel", 0), false);
    Made {
        themes: Level::ALL.into_iter().map(theme::draft).chain(theme::further()).collect(),
        skies: sky::skies(),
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

/// In the light of its lamp, in cd/m2.
const POOL_GLOW: f32 = 150.0;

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
    let faeries = critters::FAERIES.map(|c| glowing(c.x, c.y, c.z, 1500.0)).into();
    let lantern = glowing(critters::GLOWBUG.x, critters::GLOWBUG.y, critters::GLOWBUG.z, 1000.0);

    // The same marble without puddles, for everything but the floor.
    let marble = mats.add(grounds[0].clone());
    let mut wet = |base: StandardMaterial, params: Vec4| water.add(Water { base, extension: Wet { params, ..default() } });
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
        base_color: Color::linear_rgb(0.66, 0.95, 1.0),
        base_color_texture: Some(colours.clone()),
        emissive: LinearRgba::rgb(0.0, 0.34, 0.50) * 14.0,
        emissive_texture: Some(colours.clone()),
        emissive_exposure_weight: 1.0,
        perceptual_roughness: 0.04,
        reflectance: 0.9,
        // What is behind it shows, bent and a little blue.
        specular_transmission: 0.92,
        ior: 1.31,
        thickness: 0.30,
        attenuation_color: Color::linear_rgb(0.30, 0.80, 0.97),
        attenuation_distance: 0.55,
        ..default()
    });
    let glow = |colour: Vec3, strength: f32| StandardMaterial {
        base_color: Color::BLACK,
        emissive: LinearRgba::rgb(colour.x, colour.y, colour.z) * strength,
        emissive_exposure_weight: 1.0,
        ..default()
    };
    coated(Skin::Canopy, StandardMaterial {
        base_color: Color::linear_rgba(1.0, 1.0, 1.0, 0.55),
        base_color_texture: Some(colours.clone()),
        perceptual_roughness: 0.9,
        // The torches below shine through the leaves.
        diffuse_transmission: 0.5,
        alpha_mode: AlphaMode::Blend,
        // They hang above all fog and smoke, which is one large mesh that would else come at any time.
        depth_bias: 200.0,
        ..default()
    });
    coated(Skin::Glimmer, StandardMaterial {
        base_color_texture: Some(colours.clone()),
        emissive: LinearRgba::rgb(0.10, 0.85, 0.62) * 22.0,
        emissive_exposure_weight: 1.0,
        perceptual_roughness: 0.6,
        ..default()
    });
    coated(Skin::Crystal, StandardMaterial {
        // Clear, so that what is behind them can be seen. Their colour is that of their glow, as painted.
        base_color: Color::linear_rgb(0.9, 0.9, 0.9),
        emissive: LinearRgba::WHITE * 25.0,
        emissive_texture: Some(colours.clone()),
        emissive_exposure_weight: 1.0,
        perceptual_roughness: 0.06,
        reflectance: 0.8,
        specular_transmission: 0.92,
        // Less than real ones, or nobody could tell what is behind them.
        ior: 1.22,
        thickness: 0.14,
        ..default()
    });
    coated(Skin::Ember, glow(Vec3::new(1.0, 0.40, 0.06), 420.0));
    coated(Skin::Warning, StandardMaterial { base_color_texture: Some(colours.clone()), ..glow(Vec3::new(1.0, 0.16, 0.035), 95.0) });
    coated(Skin::Ooze, StandardMaterial { perceptual_roughness: 0.08, ..glow(Vec3::new(0.32, 1.0, 0.05), 36.0) });
    coated(Skin::Scorch, StandardMaterial {
        base_color_texture: Some(images.add(make::soot())),
        perceptual_roughness: 0.96,
        reflectance: 0.1,
        alpha_mode: AlphaMode::Blend,
        // Right on the ground, below everything else that can be seen through.
        depth_bias: -100.0,
        ..default()
    });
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
    for (i, colour) in theme::BULBS.into_iter().enumerate() {
        coated(Skin::Bulb(i), glow(colour, 620.0));
    }
    // What stands outside gets wet and snowed on. Broken pieces of it do not lie there long enough.
    let weathered: HashMap<Skin, Handle<Water>> = [Skin::Painted, Skin::Brick, Skin::Block(0), Skin::Block(1), Skin::Block(2), Skin::Masonry, Skin::Mosaic]
        .into_iter()
        .map(|skin| (skin, water.add(Water { base: mats.get(&skins[&skin]).expect("just made").clone(), extension: default() })))
        .collect();
    let coat = |skin: Skin| match weathered.get(&skin) {
        Some(material) => Coat::Wet(material.clone()),
        None if skin == Skin::Pool => Coat::Wet(pool.clone()),
        None if matches!(skin, Skin::Canopy | Skin::Scorch) => Coat::Sheer(skins[&skin].clone()),
        None => Coat::Solid(skins[&skin].clone()),
    };
    let coats: HashMap<Skin, Coat> = skins.keys().map(|skin| (*skin, coat(*skin))).chain([(Skin::Pool, coat(Skin::Pool))]).collect();
    let grounds_as_made = made.themes.iter().map(|t| [&t.floor, &t.ground].map(|g| Wet { params: g.params, look: g.look, ..default() })).collect();
    let mut ground = |g: Ground<usize>| {
        let mut base = g.texture.map_or_else(StandardMaterial::default, |t| grounds[t].clone());
        base.base_color = Color::linear_rgb(g.tint.x, g.tint.y, g.tint.z);
        base.reflectance = g.shine;
        // Its glow is set in the shader.
        base.emissive_exposure_weight = 1.0;
        if g.texture.is_none() {
            base.perceptual_roughness = if g.look.x == 1.0 { 0.16 } else { 0.03 };
        }
        water.add(Water { base, extension: Wet { params: g.params, look: g.look, ..default() } })
    };
    let themes = made
        .themes
        .into_iter()
        .map(|draft| {
            let mut model = |raw: RawModel| coated_with(&coats, raw, &mut meshes);
            let scenery = draft.scenery.map(|s| Scenery {
                border: s.border.into_iter().map(&mut model).collect(),
                wall: s.wall.into_iter().map(&mut model).collect(),
                pieces: s.pieces.into_iter().map(|p| p.with_own(&mut model)).collect(),
                gap: s.gap,
                carpet: s.carpet.map(|kinds| kinds.into_iter().map(&mut model).collect()),
                props: s.props.into_iter().map(|p| Prop { model: model(p.model), high: p.high, wide: p.wide, share: p.share }).collect(),
                fullness: s.fullness,
                passing: s.passing.into_iter().map(&mut model).collect(),
                lamp: s.lamp.map(|l| Lamp { model: model(l.model), at: l.at, colour: l.colour, strength: l.strength, flame: l.flame }),
                back: s.back.into_iter().map(&mut model).collect(),
                drop: s.drop,
                fit: s.fit,
                stock: s.stock.into_iter().map(&mut model).collect(),
                land: s.land.map(|l| Land {
                    beyond: l.beyond,
                    level: l.level,
                    depth: l.depth,
                    bank: l.bank,
                    flows: l.flows,
                    decks: l.decks,
                    rocks: l.rocks.into_iter().map(|(size, m)| (size, model(m))).collect(),
                    bridge: l.bridge.map(&mut model),
                    gate: l.gate.map(|g| Gate { model: model(g.model), at: g.at, turn: g.turn, lifted: g.lifted, covers: g.covers }),
                    speed: l.speed,
                }),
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
                drift: draft.drift,
                critters: draft.critters,
                scenery,
            }
        })
        .collect();

    let art_lit = mats.add(StandardMaterial {
        base_color_texture: Some(art.clone()),
        // So that they can be told apart in the dark.
        emissive: LinearRgba::WHITE * 45.0,
        emissive_exposure_weight: 1.0,
        emissive_texture: Some(art.clone()),
        perceptual_roughness: 0.35,
        ..default()
    });
    let faint = [&art_lit, &skins[&Skin::Ice]].map(|m| (m.clone(), mats.get(m).expect("just made").emissive)).into();
    let kit = Kit {
        themes,
        coats,
        grounds: grounds_as_made,
        weathered: weathered.into_values().collect(),
        faint,
        skies: made.skies.into_iter().map(|image| images.add(image)).collect(),
        ember: skins[&Skin::Ember].clone(),
        faeries,
        gauze: mats.add(StandardMaterial {
            base_color: Color::linear_rgb(0.80, 0.88, 0.95),
            emissive: LinearRgba::rgb(0.7, 0.85, 1.0) * 60.0,
            emissive_exposure_weight: 1.0,
            perceptual_roughness: 0.3,
            ..default()
        }),
        lantern,
        track: mats.add(tracks::material(&mut images)),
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
        pelt: Pelt::new(&mut meshes, &mut mats, &skins[&Skin::Painted]),
        ideas: Looks::new(&mut meshes, &mut mats, &skins[&Skin::Painted]),
        glare: meshes.add(woods::eyes().finish()),
        glaring: mats.add(glow(Vec3::new(1.0, 0.030, 0.012), 130.0)),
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
        art: mats.add(StandardMaterial { base_color_texture: Some(art), perceptual_roughness: 0.6, ..default() }),
        art_lit,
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

/// Lets water ripple, and makes everything as wet, white or faintly glowing as the weather and the time
/// of day want it.
pub fn ripple(
    stage: Res<super::Stage>,
    settings: Res<Settings>,
    kit: Res<Kit>,
    mut water: ResMut<Assets<Water>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
) {
    let (theme, mood) = (&kit.themes[stage.look], &stage.mood);
    let snow = stage.snow();
    let half = stage.half();
    let board = Vec4::new(half.x, half.y, if stage.flood.is_some() { 1.0 } else { 0.0 }, 0.0);
    let flood = stage.flood.as_ref().map(|flood| flood.map.clone());
    // Falling drops take a lot of work.
    let rings = |z: f32| if settings.quality == Quality::High { z.abs() } else { -z.abs() };
    let shore = stage.shore.as_ref().map(|(map, half)| (Vec4::new(half.x, half.y, 1.0, 0.0), Some(map.clone())));
    let speed = theme.scenery.as_ref().and_then(|s| s.land.as_ref()).map_or(0.0, |l| l.speed);
    for (k, handle) in [&theme.floor, &theme.ground].into_iter().enumerate() {
        let Some(mut m) = water.get_mut(handle) else { continue };
        let own = &kit.grounds[stage.look][k];
        let mut now = own.clone();
        now.params.x = stage.clock;
        if k == 0 {
            (now.board, now.flood) = (board, flood.clone());
        } else if let Some((board, map)) = shore.clone() {
            (now.board, now.flood) = (board, map);
        }
        if k == 1 && speed != 0.0 {
            // One picture of the ground is four tiles wide.
            m.base.uv_transform.translation.x = (stage.ride * speed / 4.0).fract();
        }
        // The lights far below the club are no ground.
        if own.look.x != 2.0 && own.look.x < 4.0 {
            if mood.wet > 0.0 && own.params.y < 1.0 {
                now.params.y = own.params.y.max(0.40 + 0.06 * mood.wet);
                now.params.z = own.params.z.max(1.3);
            }
            (now.look.z, now.look.w) = (mood.wet, snow);
        }
        if own.look.x == 3.0 || own.look.x >= 7.0 {
            now.look.y *= mood.daylight;
            // The picture gets brighter the darker it is, and clouds must not be brighter than the ground above them.
            if own.look.x >= 7.0 {
                now.look.y *= mood.daylight.sqrt();
            }
        }
        // Lights to look at rather than to see by.
        if own.look.x == 1.0 || own.look.x == 2.0 {
            now.look.y *= if own.look.x == 2.0 && mood.is_dark { mood.glow.max(0.2) } else { mood.lamps };
        }
        now.params.z = rings(now.params.z);
        m.extension = now;
    }
    if let Some(mut m) = water.get_mut(&kit.pool) {
        m.extension.params.x = stage.clock;
        (m.extension.board, m.extension.flood) = (board, flood);
        m.extension.params.z = rings(m.extension.params.z);
        m.extension.params.w = POOL_GLOW * (0.3 + 0.7 * mood.glow);
    }
    // These rarely change.
    let weathered = Wet { params: Vec4::ZERO, look: Vec4::new(0.0, 0.0, mood.wet, snow), ..default() };
    for handle in &kit.weathered {
        if water.get(handle).is_some_and(|m| m.extension != weathered)
            && let Some(mut m) = water.get_mut(handle)
        {
            m.extension = weathered.clone();
        }
    }
    for ((handle, emissive), share) in kit.faint.iter().zip([mood.glow, mood.ice]) {
        let wanted = *emissive * share;
        if mats.get(handle).is_some_and(|m| m.emissive != wanted)
            && let Some(mut m) = mats.get_mut(handle)
        {
            m.emissive = wanted;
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

/// The same for somebody who may be on their way in any direction. They turn towards that, but only so far that
/// one can still see which of the four ways they look, because that is where they aim.
pub fn turn_along(dir: boomboom_rules::Dir, went: Vec2) -> f32 {
    let looks = turn_to(dir);
    if went.length() < 1e-4 {
        return looks;
    }
    let aside = super::stage::turn_between(looks, went.x.atan2(-went.y));
    // Whoever looks elsewhere on purpose goes on doing so.
    if aside.abs() < 1.0 { looks + 0.65 * aside } else { looks }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn there_is_a_picture_of_every_item() {
        assert!(ItemKind::ALL[1..].iter().all(|kind| item_frame(*kind) < ITEM_PICTURES));
    }
}
