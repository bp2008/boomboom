//! Sounds and music.

use crate::{canvas::data, menu::Menu, round::Dice, round::Round};
use bevy::{audio::Volume, prelude::*};
use boomboom_rules::{Event, Level, Sound};
use std::{
    collections::HashMap,
    time::{Duration, Instant},
};

const VOLUME: f32 = 0.4;
/// The same kind of sound starts at most this often, or crowds would be deafening.
const SPACING: Duration = Duration::from_millis(200);

macro_rules! files {
    ($folder:literal: $($file:literal),+ $(,)?) => {
        &[$(include_bytes!(data!("Sounds/", $folder, $file)) as &[u8]),+]
    };
}

/// The recordings to choose from.
fn recordings(sound: Sound) -> &'static [&'static [u8]] {
    match sound {
        Sound::FootstepsTile => files!["Footsteps/Tile/": "32639__carrigsound__Step_2.ogg", "32641__carrigsound__Step_4.ogg", "32642__carrigsound__Step_5.ogg", "32643__carrigsound__Step_6.ogg", "32644__carrigsound__Step_7.ogg"],
        Sound::FootstepsSnow => files!["Footsteps/Snow/": "9913__Snoman__snow1.ogg", "9914__Snoman__snow2.ogg", "9915__Snoman__snow3.ogg", "9916__Snoman__snow4.ogg"],
        Sound::FootstepsGravel => files!["Footsteps/Gravel/": "9908__Snoman__gravel1.ogg", "9909__Snoman__gravel2.ogg", "9910__Snoman__gravel3.ogg", "9911__Snoman__gravel4.ogg"],
        Sound::FootstepsGrass => files!["Footsteps/Grass/": "9904__Snoman__grass1.ogg", "9905__Snoman__grass2.ogg", "9906__Snoman__grass3.ogg", "9907__Snoman__grass4.ogg", "9912__Snoman__grass5.ogg"],
        Sound::Bomb => files!["Bomb/": "110115__ryansnook__Small_Explosion.ogg", "31874__HardPCM__Chip037.ogg", "51464__smcameron__bombexplosion.ogg", "51466__smcameron__flak_hit.ogg"],
        Sound::Firecracker => files!["Firecracker/": "111164__NoiseCollector__firecracker_eggnog.ogg"],
        Sound::HammerCreate => files!["Hammer/": "96132__BMacZero__Bing1.ogg"],
        Sound::HammerDestroy => files!["Hammer/": "19015__l0calh05t__anvil_strike_3.ogg", "19020__l0calh05t__anvil_strike_8.ogg"],
        Sound::HammerDestroyBlock => files!["Hammer/": "103630__Benboncan__Large_Anvil_Steel_Hammer_2.ogg", "103632__Benboncan__Large_Anvil_Steel_Hammer_4.ogg"],
        Sound::Hurt => files!["Hurt/": "104697__grunz__grunz_ow.ogg", "44428__thecheeseman__hurt1.ogg", "44429__thecheeseman__hurt2.ogg", "44430__thecheeseman__hurt3.ogg"],
        Sound::ItemHeal => files!["Item Pickup/": "39026__wildweasel__KeyPickup.ogg"],
        Sound::UseHeal => files!["Item Pickup/": "39041__wildweasel__itemup2.wav"],
        Sound::ItemOther => files!["Item Pickup/": "49966__simon.rue__studs_moln_v4.ogg"],
        Sound::Zap => files!["Zap/": "117740__Donalfonso__Kurzschluss.ogg"],
        Sound::AngelArrive => files!["Angel/": "8067__annannienann__Low_D_Arh.ogg"],
        Sound::AngelFire => files!["Angel/": "25073__FreqMan__whoosh04.ogg"],
        Sound::Freeze => files!["": "Freeze.ogg"],
        Sound::Slip => files!["": "Slip.ogg"],
        Sound::Earthquake => files!["": "Earthquake.ogg"],
    }
}

const FUSE: &[u8] = include_bytes!(data!("Sounds/Fuse/8320__Ned_Bouhalassa__Sparkler.ogg"));

fn song(level: Level) -> &'static [u8] {
    match level {
        Level::Forest => include_bytes!(data!("Music/Eric_Skiff_-_03_-_Chibi_Ninja.mp3")),
        Level::Desert => include_bytes!(data!("Music/Eric_Skiff_-_02_-_Underclocked_underunderclocked_mix.mp3")),
        Level::Wasteland => include_bytes!(data!("Music/Eric_Skiff_-_08_-_Ascending.mp3")),
        Level::Temple => include_bytes!(data!("Music/Eric_Skiff_-_05_-_Come_and_Find_Me.mp3")),
        Level::Retro => include_bytes!(data!("Music/souleye_-_drawn.ogg")),
        Level::Snow => include_bytes!(data!("Music/Eric_Skiff_-_01_-_A_Night_Of_Dizzy_Spells.mp3")),
        Level::BoomBoom => include_bytes!(data!("Music/souleye_-_inzane-loop.ogg")),
    }
}

#[derive(Component)]
pub struct Music(Level);
#[derive(Component)]
pub struct Effect;

/// Files already handed to Bevy, by address.
#[derive(Default)]
pub struct Loaded(HashMap<usize, Handle<AudioSource>>);

impl Loaded {
    fn get(&mut self, file: &'static [u8], sources: &mut Assets<AudioSource>) -> Handle<AudioSource> {
        let add = || sources.add(AudioSource { bytes: file.into() });
        self.0.entry(file.as_ptr() as usize).or_insert_with(add).clone()
    }
}

pub fn effects(
    mut commands: Commands,
    round: Res<Round>,
    mut dice: ResMut<Dice>,
    mut sources: ResMut<Assets<AudioSource>>,
    playing: Query<Entity, With<Effect>>,
    mut loaded: Local<Loaded>,
    mut last: Local<HashMap<Option<Sound>, Instant>>,
    mut fuses: Local<HashMap<u32, Entity>>,
) {
    if round.rules.is_none() {
        fuses.clear();
        playing.iter().for_each(|e| commands.entity(e).despawn());
        return;
    }
    let mut start = |sound: Option<Sound>, commands: &mut Commands| {
        let now = Instant::now();
        if last.get(&sound).is_some_and(|t| now - *t < SPACING) {
            return None;
        }
        last.insert(sound, now);
        let file = sound.map_or(FUSE, |s| {
            let choice = recordings(s);
            choice[dice.below(choice.len())]
        });
        let settings = PlaybackSettings::DESPAWN.with_volume(Volume::Linear(VOLUME));
        Some(commands.spawn((Effect, AudioPlayer(loaded.get(file, &mut sources)), settings)).id())
    };
    for event in &round.events {
        match event {
            Event::Sound(sound) => {
                start(Some(*sound), &mut commands);
            }
            Event::FuseLit(bomb) => {
                fuses.extend(start(None, &mut commands).map(|entity| (*bomb, entity)));
            }
            Event::FuseOut(bomb) => {
                if let Some(entity) = fuses.remove(bomb)
                    && let Ok(mut fuse) = commands.get_entity(entity)
                {
                    fuse.try_despawn();
                }
            }
        }
    }
}

/// The level's song, or the menu's.
pub fn music(
    mut commands: Commands,
    round: Res<Round>,
    mut sources: ResMut<Assets<AudioSource>>,
    playing: Query<(Entity, &Music)>,
) {
    let wanted = round.rules.as_ref().map_or(Level::BoomBoom, |r| r.level);
    if playing.iter().any(|(_, m)| m.0 == wanted) {
        return;
    }
    playing.iter().for_each(|(e, _)| commands.entity(e).despawn());
    // Not kept after use: songs are megabytes each.
    let source = sources.add(AudioSource { bytes: song(wanted).into() });
    let settings = PlaybackSettings::LOOP.with_volume(Volume::Linear(VOLUME));
    commands.spawn((Music(wanted), AudioPlayer(source), settings));
}

pub fn pause(menu: Res<Menu>, sinks: Query<&AudioSink>) {
    for sink in &sinks {
        match (menu.is_paused(), sink.is_paused()) {
            (true, false) => sink.pause(),
            (false, true) => sink.play(),
            _ => {}
        }
    }
}
