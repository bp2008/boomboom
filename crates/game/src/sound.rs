//! Sounds and music.

use crate::{canvas::data, round::Dice, round::Round};
use bevy::prelude::*;
use boomboom_rules::{Event, Level, Sound};
use rodio::{Decoder, DeviceSinkBuilder, Player, cpal, mixer::Mixer};
use std::{
    collections::HashMap,
    io::Cursor,
    sync::{
        Mutex,
        mpsc::{Receiver, Sender, channel},
    },
    thread,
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

// --- The sound device ----------------------------------------------------------------------------

/// How long to wait before trying again when there is nothing to play on.
const RETRY: Duration = Duration::from_secs(1);
/// Windows needs a moment to settle after a change.
const SETTLE: Duration = Duration::from_millis(200);

/// Whether the sound stopped for good, and not just for a crackle.
fn is_fatal(error: &cpal::Error) -> bool {
    use cpal::ErrorKind::*;
    !matches!(error.kind(), Xrun | RealtimeDenied | DeviceChanged)
}

/// Keeps a connection to the default sound device. Every new one is sent to `mixers`, and `None`
/// when it is lost: the device was switched off, or another one became the default.
fn keep_connected(errors: Sender<cpal::Error>, trouble: Receiver<cpal::Error>, mixers: Sender<Option<Mixer>>) {
    let mut said = false;
    loop {
        while trouble.try_recv().is_ok() {} // about the connection before this one
        let errors = errors.clone();
        let report = move |e| _ = errors.send(e);
        let opened = DeviceSinkBuilder::from_default_device()
            .and_then(|device| device.with_error_callback(report).open_sink_or_fallback());
        match opened {
            Ok(mut device) => {
                info!("Sound is connected");
                said = false;
                device.log_on_drop(false);
                if mixers.send(Some(device.mixer().clone())).is_err() {
                    return; // the game is over
                }
                while let Ok(error) = trouble.recv() {
                    if is_fatal(&error) {
                        info!("Sound was disconnected: {error}");
                        break;
                    }
                }
                if mixers.send(None).is_err() {
                    return;
                }
                thread::sleep(SETTLE);
            }
            Err(error) => {
                if !std::mem::replace(&mut said, true) {
                    warn!("No sound for now: {error}");
                }
                thread::sleep(RETRY);
            }
        }
    }
}

/// Everything that can be heard. Without a sound device it stays empty.
#[derive(Resource)]
pub struct Sounds {
    pub volume: f32,
    mixers: Mutex<Receiver<Option<Mixer>>>,
    mixer: Option<Mixer>,
    music: Option<(Level, Player)>,
    /// With the bomb whose fuse it is, if any.
    effects: Vec<(Option<u32>, Player)>,
    #[cfg(feature = "capture")]
    errors: Sender<cpal::Error>,
}

impl Default for Sounds {
    /// Silent.
    fn default() -> Self {
        Self::listening(channel().1)
    }
}

impl Sounds {
    fn listening(mixers: Receiver<Option<Mixer>>) -> Self {
        Sounds {
            volume: VOLUME,
            mixers: Mutex::new(mixers),
            mixer: None,
            music: None,
            effects: vec![],
            #[cfg(feature = "capture")]
            errors: channel().0,
        }
    }

    pub fn connect() -> Self {
        let (errors, trouble) = channel();
        let (sender, mixers) = channel();
        #[allow(unused_mut)]
        let mut sounds = Self::listening(mixers);
        #[cfg(feature = "capture")]
        {
            sounds.errors = errors.clone();
        }
        // On a thread of its own, because opening a device can take longer than a frame.
        let thread = thread::Builder::new().name("sound device".into());
        if let Err(e) = thread.spawn(move || keep_connected(errors, trouble, sender)) {
            warn!("No sound: {e}");
        }
        sounds
    }

    fn start(&self, file: &'static [u8], again: bool) -> Option<Player> {
        let mixer = self.mixer.as_ref()?;
        let (player, queue) = Player::new();
        let file = Cursor::new(file);
        player.set_volume(self.volume);
        if again {
            player.append(Decoder::new_looped(file).expect("the built-in music is valid"));
        } else {
            player.append(Decoder::new(file).expect("the built-in sounds are valid"));
        }
        // Not before it has something to play, or the mixer takes it for 48 kHz mono.
        mixer.add(queue);
        Some(player)
    }
}

/// For tests.
#[cfg(feature = "capture")]
impl Sounds {
    pub fn effects(&self) -> usize {
        self.effects.len()
    }
    /// How far the music has played. Only moves while a device takes the sound.
    pub fn heard(&self) -> Option<Duration> {
        self.music.as_ref().map(|(_, player)| player.get_pos())
    }
    /// Reports what Windows does when another device becomes the default.
    pub fn disconnect(&self) {
        _ = self.errors.send(cpal::ErrorKind::StreamInvalidated.into());
    }
}

/// Moves to a new device. What was playing on the old one is lost, but the music starts again.
pub fn reconnect(mut sounds: ResMut<Sounds>) {
    let news = sounds.mixers.get_mut().ok().and_then(|m| m.try_iter().last());
    if let Some(mixer) = news {
        sounds.mixer = mixer;
        sounds.music = None;
        sounds.effects.clear();
    }
}

// --- What to play --------------------------------------------------------------------------------

pub fn effects(
    mut sounds: ResMut<Sounds>,
    round: Res<Round>,
    mut dice: ResMut<Dice>,
    mut last: Local<HashMap<Option<Sound>, Instant>>,
) {
    if round.rules.is_none() {
        sounds.effects.clear();
        return;
    }
    sounds.effects.retain(|(_, player)| !player.empty());
    for event in &round.events {
        let (sound, bomb) = match event {
            Event::Sound(sound) => (Some(*sound), None),
            Event::FuseLit(bomb) => (None, Some(*bomb)),
            Event::FuseOut(bomb) => {
                sounds.effects.retain(|(fuse, _)| *fuse != Some(*bomb));
                continue;
            }
        };
        let now = Instant::now();
        if last.get(&sound).is_some_and(|t| now - *t < SPACING) {
            continue;
        }
        last.insert(sound, now);
        let file = sound.map_or(FUSE, |s| {
            let choice = recordings(s);
            choice[dice.below(choice.len())]
        });
        let started = sounds.start(file, false);
        sounds.effects.extend(started.map(|player| (bomb, player)));
    }
}

/// The level's song, or the menu's.
pub fn music(mut sounds: ResMut<Sounds>, round: Res<Round>) {
    let wanted = round.rules.as_ref().map_or(Level::BoomBoom, |r| r.level);
    if sounds.music.as_ref().is_none_or(|(level, _)| *level != wanted) {
        sounds.music = sounds.start(song(wanted), true).map(|player| (wanted, player));
    }
}

pub fn pause(round: Res<Round>, sounds: Res<Sounds>) {
    let is_paused = round.rules.is_some() && round.paused;
    let music = sounds.music.iter().map(|(_, player)| player);
    for player in music.chain(sounds.effects.iter().map(|(_, player)| player)) {
        match (is_paused, player.is_paused()) {
            (true, false) => player.pause(),
            (false, true) => player.play(),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use boomboom_rules::MAX_PLAYERS;
    use rodio::{Source, mixer};
    use std::num::NonZero;

    fn device() -> (Mixer, impl Iterator<Item = f32>) {
        mixer::mixer(NonZero::new(2).unwrap(), NonZero::new(44_100).unwrap())
    }

    #[test]
    fn songs_go_round() {
        thread::scope(|s| {
            for level in Level::ALL {
                s.spawn(move || {
                    let once = Decoder::new(Cursor::new(song(level))).unwrap();
                    assert_eq!(once.channels().get(), 2, "{level:?}");
                    let length = once.count();
                    assert!(length > 44_100 * 2 * 20, "{level:?} has only {length} samples");
                    let looped = Decoder::new_looped(Cursor::new(song(level))).unwrap();
                    assert!(looped.skip(length).take(200_000).any(|v| v.abs() > 0.01), "{level:?} ends");
                });
            }
        });
    }

    #[test]
    fn every_recording_can_be_played() {
        for sound in (0..=Sound::Earthquake as usize).map(|i| ALL_SOUNDS[i]) {
            for file in recordings(sound) {
                assert!(Decoder::new(Cursor::new(*file)).unwrap().count() > 100, "{sound:?}");
            }
        }
    }

    const ALL_SOUNDS: [Sound; Sound::Earthquake as usize + 1] = {
        use Sound::*;
        [
            FootstepsTile, FootstepsSnow, FootstepsGravel, FootstepsGrass, Bomb, Firecracker, HammerCreate, HammerDestroy,
            HammerDestroyBlock, Hurt, ItemHeal, UseHeal, ItemOther, Zap, AngelArrive, AngelFire, Freeze, Slip, Earthquake,
        ]
    };

    #[test]
    fn plays_on_whatever_device_there_is() {
        let (sender, mixers) = channel();
        let mut app = App::new();
        app.insert_resource(Sounds::listening(mixers))
            .insert_resource(Dice(boomboom_rules::Rng::new(1)))
            .init_resource::<Round>()
            .add_systems(Update, (reconnect, effects, music, pause).chain());
        let has_music = |app: &App| app.world().resource::<Sounds>().music.is_some();
        // No device yet, then one, then none, then another.
        app.update();
        assert!(!has_music(&app));
        let (first, mut heard) = device();
        sender.send(Some(first)).unwrap();
        app.update();
        assert!(has_music(&app));
        assert!(heard.by_ref().take(400_000).any(|v| v != 0.0));
        sender.send(None).unwrap();
        app.update();
        assert!(!has_music(&app));
        let (second, mut heard) = device();
        sender.send(Some(second)).unwrap();
        let mut dice = Dice(boomboom_rules::Rng::new(1));
        let mut round = Round::default();
        round.start(&default(), &std::array::from_fn(|i| (i < MAX_PLAYERS).then_some(crate::players::Source::Pad(i))), &mut dice);
        round.events = vec![Event::FuseLit(7), Event::Sound(Sound::Hurt)];
        app.insert_resource(round);
        app.update();
        assert!(has_music(&app));
        assert!(heard.by_ref().take(400_000).any(|v| v != 0.0));
        // The fuse stops with its bomb.
        assert!(app.world().resource::<Sounds>().effects.iter().any(|(bomb, _)| *bomb == Some(7)));
        app.world_mut().resource_mut::<Round>().events = vec![Event::FuseOut(7)];
        app.update();
        assert!(app.world().resource::<Sounds>().effects.iter().all(|(bomb, _)| *bomb != Some(7)));
    }

    #[test]
    fn crackles_do_not_count_as_disconnected() {
        use cpal::ErrorKind::*;
        assert!([StreamInvalidated, DeviceNotAvailable, BackendError].iter().all(|k| is_fatal(&(*k).into())));
        assert!([Xrun, DeviceChanged, RealtimeDenied].iter().all(|k| !is_fatal(&(*k).into())));
    }
}
