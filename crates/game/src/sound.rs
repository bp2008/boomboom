//! Sounds and music.

use crate::{canvas::asset, conditions::Weather, round::{Dice, Round}, scene::{Noise, Stage}};
use bevy::prelude::*;
use boomboom_rules::{Event, Level, Sound, World, Werewolf, WolfPhase};
use rodio::{ChannelCount, Decoder, DeviceSinkBuilder, Player, Sample, SampleRate, Source, cpal, decoder::LoopedDecoder, mixer::Mixer};
use std::{
    collections::HashMap,
    io::Cursor,
    sync::{
        Arc, Mutex,
        mpsc::{Receiver, Sender, channel},
    },
    thread,
    time::{Duration, Instant},
};

const VOLUME: f32 = 0.4;
/// The same kind of sound starts at most this often, or crowds would be deafening.
const SPACING: Duration = Duration::from_millis(200);
/// But every bomb that is seen to go off is heard as well. Closer together they sound like one.
const BLAST_SPACING: Duration = Duration::from_millis(40);
/// For so long a blast makes those after it quieter, as together they would be too much.
const BLAST_LENGTH: Duration = Duration::from_millis(400);

macro_rules! files {
    ($folder:literal: $($file:literal),+ $(,)?) => {
        &[$(include_bytes!(asset!("sounds/", $folder, $file)) as &[u8]),+]
    };
}

/// The recordings to choose from.
fn recordings(sound: Sound) -> &'static [&'static [u8]] {
    match sound {
        Sound::FootstepsTile => files!["footsteps/tile/": "32639__carrigsound__Step_2.ogg", "32641__carrigsound__Step_4.ogg", "32642__carrigsound__Step_5.ogg", "32643__carrigsound__Step_6.ogg", "32644__carrigsound__Step_7.ogg"],
        Sound::FootstepsSnow => files!["footsteps/snow/": "9913__Snoman__snow1.ogg", "9914__Snoman__snow2.ogg", "9915__Snoman__snow3.ogg", "9916__Snoman__snow4.ogg"],
        Sound::FootstepsGravel => files!["footsteps/gravel/": "9908__Snoman__gravel1.ogg", "9909__Snoman__gravel2.ogg", "9910__Snoman__gravel3.ogg", "9911__Snoman__gravel4.ogg"],
        Sound::FootstepsGrass => files!["footsteps/grass/": "9904__Snoman__grass1.ogg", "9905__Snoman__grass2.ogg", "9906__Snoman__grass3.ogg", "9907__Snoman__grass4.ogg", "9912__Snoman__grass5.ogg"],
        Sound::Bomb => files!["bomb/": "110115__ryansnook__Small_Explosion.ogg", "31874__HardPCM__Chip037.ogg", "51464__smcameron__bombexplosion.ogg", "51466__smcameron__flak_hit.ogg"],
        Sound::Firecracker => files!["firecracker/": "111164__NoiseCollector__firecracker_eggnog.ogg"],
        Sound::HammerCreate => files!["hammer/": "96132__BMacZero__Bing1.ogg"],
        Sound::HammerDestroy => files!["hammer/": "19015__l0calh05t__anvil_strike_3.ogg", "19020__l0calh05t__anvil_strike_8.ogg"],
        Sound::HammerDestroyBlock => files!["hammer/": "103630__Benboncan__Large_Anvil_Steel_Hammer_2.ogg", "103632__Benboncan__Large_Anvil_Steel_Hammer_4.ogg"],
        Sound::Hurt => files!["hurt/": "104697__grunz__grunz_ow.ogg", "44428__thecheeseman__hurt1.ogg", "44429__thecheeseman__hurt2.ogg", "44430__thecheeseman__hurt3.ogg"],
        Sound::ItemHeal => files!["pickup/": "39026__wildweasel__KeyPickup.ogg"],
        Sound::UseHeal => files!["pickup/": "39041__wildweasel__itemup2.wav"],
        Sound::ItemOther => files!["pickup/": "49966__simon.rue__studs_moln_v4.ogg"],
        Sound::Zap => files!["zap/": "117740__Donalfonso__Kurzschluss.ogg"],
        Sound::AngelArrive => files!["angel/": "8067__annannienann__Low_D_Arh.ogg"],
        Sound::AngelFire => files!["angel/": "25073__FreqMan__whoosh04.ogg"],
        Sound::Freeze => files!["": "freeze.ogg"],
        Sound::Slip => files!["": "slip.ogg"],
        Sound::Earthquake => files!["": "earthquake.ogg"],
        // These come from tools/make-werewolf-sounds.py.
        Sound::Howl => files!["werewolf/": "howl.wav"],
        Sound::Growl => files!["werewolf/": "growl-1.wav", "growl-2.wav"],
        Sound::Leap => files!["werewolf/": "leap.wav"],
        Sound::Bite => files!["werewolf/": "bite-1.wav", "bite-2.wav"],
        Sound::Claw => files!["werewolf/": "claw-1.wav", "claw-2.wav"],
        Sound::Smash => files!["werewolf/": "smash-1.wav", "smash-2.wav"],
        Sound::WolfHurt => files!["werewolf/": "hurt-1.wav", "hurt-2.wav"],
        Sound::WolfDies => files!["werewolf/": "dies.wav"],
        Sound::Transform => files!["werewolf/": "transform.wav"],
        Sound::Dash => files!["werewolf/": "dash.wav"],
        Sound::TorchesOut => files!["werewolf/": "torches-out.wav"],
        Sound::TorchesLit => files!["werewolf/": "torches-lit.wav"],
        // These come from tools/make-coop-sounds.py.
        Sound::AliensCome => files!["coop/": "aliens-come-1.wav", "aliens-come-2.wav"],
        Sound::Resurrected => files!["coop/": "resurrected.wav"],
        Sound::StageLeft => files!["coop/": "stage-left.wav"],
        Sound::BossRoars => files!["coop/": "boss-roars.wav"],
        Sound::BossHurt => files!["coop/": "boss-hurt-1.wav", "boss-hurt-2.wav", "boss-hurt-3.wav"],
        // With a fanfare once it lies on the ground.
        Sound::BossDies => files!["coop/": "boss-dies.wav"],
        Sound::AllDead => files!["coop/": "all-dead.wav"],
        // These come from tools/make-saga-sounds.py.
        Sound::CannonFires => files!["saga/": "cannon-far.wav"],
        Sound::TentacleRises => files!["saga/": "tentacle-rises.wav"],
        Sound::TentacleSlams => files!["saga/": "tentacle-slams.wav"],
        Sound::RockCracks => files!["saga/": "rock-cracks.wav"],
        Sound::RockFalls => files!["saga/": "rock-falls.wav"],
        Sound::DragonBreathesIn => files!["saga/": "breathes-in.wav"],
        Sound::DragonBreathes => files!["saga/": "breathes.wav"],
        Sound::DragonHurt => files!["saga/": "dragon-hurt.wav"],
        Sound::DragonDies => files!["saga/": "dragon-dies.wav"],
        Sound::TrainWhistles => files!["saga/": "train-whistles.wav"],
        Sound::GantryPasses => files!["saga/": "gantry.wav"],
        Sound::TrainBrakes => files!["saga/": "brakes.wav"],
        Sound::TargetHit => files!["saga/": "target-hit.wav"],
        Sound::WayOpens => files!["saga/": "way-opens.wav"],
        Sound::TimeRunsOut => files!["saga/": "time-runs-out.wav"],
        Sound::RelicFound => files!["saga/": "relic.wav"],
        Sound::HandCannonFires => files!["saga/": "hand-cannon.wav"],
        Sound::Thunder => files!["saga/": "thunder.wav"],
        Sound::RevolverFires => files!["saga/": "revolver.wav"],
        Sound::RevolverLoads => files!["saga/": "revolver-loads.wav"],
        Sound::FoesCome => files!["saga/": "foes-come-1.wav", "foes-come-2.wav"],
        Sound::PirateHurt => files!["saga/": "grunt-1.wav", "grunt-2.wav", "grunt-3.wav"],
        Sound::PirateDies => files!["saga/": "falls-1.wav", "falls-2.wav"],
        Sound::Slash => files!["saga/": "slash-1.wav", "slash-2.wav"],
        Sound::GunAims => files!["saga/": "gun-aims.wav"],
        Sound::GunFires => files!["saga/": "gun-fires.wav"],
        Sound::BonesHurt => files!["saga/": "bones-hurt-1.wav", "bones-hurt-2.wav"],
        Sound::BonesFall => files!["saga/": "bones-fall.wav"],
        Sound::BonesRise => files!["saga/": "bones-rise.wav"],
        Sound::WhelpHurt => files!["saga/": "whelp-hurt.wav"],
        Sound::WhelpDies => files!["saga/": "whelp-dies.wav"],
        Sound::WhelpSpits => files!["saga/": "whelp-spits.wav"],
        Sound::RaptorsCall => files!["saga/": "raptors-call.wav"],
        Sound::RaptorLeaps => files!["saga/": "raptor-leaps.wav"],
        Sound::RaptorHurt => files!["saga/": "raptor-hurt.wav"],
        Sound::RaptorDies => files!["saga/": "raptor-dies.wav"],
        Sound::Spits => files!["saga/": "spits.wav"],
        Sound::NestHurt => files!["saga/": "nest-hurt.wav"],
        Sound::NestLost => files!["saga/": "nest-lost.wav"],
        Sound::RexSteps => files!["saga/": "rex-steps-1.wav", "rex-steps-2.wav"],
        Sound::RexRoars => files!["saga/": "rex-roars.wav"],
        Sound::RexBites => files!["saga/": "rex-bites.wav"],
        Sound::BeastSnarls => files!["saga/": "beast-snarls.wav"],
        Sound::BeastRuns => files!["saga/": "beast-runs.wav"],
        Sound::BeastCrashes => files!["saga/": "beast-crashes.wav"],
        Sound::BeastHurt => files!["saga/": "beast-hurt.wav"],
        Sound::BeastDies => files!["saga/": "beast-dies.wav"],
        Sound::LavaBombFalls => files!["saga/": "lava-falls.wav"],
        Sound::LavaBombLands => files!["saga/": "lava-lands.wav"],
        Sound::BoomerangFlies => files!["saga/": "boomerang.wav"],
        Sound::KeyPressed => files!["saga/": "key-pressed.wav"],
        Sound::WordTyped => files!["saga/": "word-typed.wav"],
        Sound::CatGrowls => files!["saga/": "cat-growls.wav"],
        Sound::CatSlams => files!["saga/": "cat-slams.wav"],
        Sound::ToysCome => files!["saga/": "toys-come-1.wav", "toys-come-2.wav"],
        Sound::CorkPops => files!["saga/": "cork-pops.wav"],
        Sound::TinHurt => files!["saga/": "tin-hurt-1.wav", "tin-hurt-2.wav"],
        Sound::TinDies => files!["saga/": "tin-dies.wav"],
        Sound::MouseSqueaks => files!["saga/": "mouse-squeaks.wav"],
        Sound::MouseWinds => files!["saga/": "mouse-winds.wav"],
        Sound::MouseDies => files!["saga/": "mouse-dies.wav"],
        Sound::PieceFound => files!["saga/": "piece-found.wav"],
        Sound::ToyTrainWhistles => files!["saga/": "toy-train-whistles.wav"],
        Sound::ToyTrainRolls => files!["saga/": "toy-train-rolls.wav"],
        Sound::ToyTrainHits => files!["saga/": "toy-train-hits.wav"],
        Sound::JackRattles => files!["saga/": "jack-rattles.wav"],
        Sound::JackPops => files!["saga/": "jack-pops.wav"],
        Sound::JackAims => files!["saga/": "jack-aims.wav"],
        Sound::JackPunches => files!["saga/": "jack-punches.wav"],
        Sound::JackHurt => files!["saga/": "jack-hurt.wav"],
        Sound::JackDies => files!["saga/": "jack-dies.wav"],
        Sound::BallFlies => files!["saga/": "ball-flies.wav"],
        Sound::BallLands => files!["saga/": "ball-lands.wav"],
        Sound::BubbleBlown => files!["saga/": "bubble-blown.wav"],
        Sound::BubblePops => files!["saga/": "bubble-pops.wav"],
        Sound::RobotsCome => files!["saga/": "robots-come-1.wav", "robots-come-2.wav"],
        Sound::RobotHurt => files!["saga/": "robot-hurt-1.wav", "robot-hurt-2.wav"],
        Sound::RobotDies => files!["saga/": "robot-dies-1.wav", "robot-dies-2.wav"],
        Sound::SawTurns => files!["saga/": "saw-turns.wav"],
        Sound::SawCuts => files!["saga/": "saw-cuts.wav"],
        Sound::DroneZaps => files!["saga/": "drone-zaps.wav"],
        Sound::RamHisses => files!["saga/": "ram-hisses.wav"],
        Sound::RamSlams => files!["saga/": "ram-slams.wav"],
        Sound::LiftCharges => files!["saga/": "lift-charges.wav"],
        Sound::CellTaken => files!["saga/": "cell-taken.wav"],
        Sound::CellPlaced => files!["saga/": "cell-placed.wav"],
        Sound::CellDropped => files!["saga/": "cell-dropped.wav"],
        Sound::GateBurns => files!["saga/": "gate-burns.wav"],
        Sound::RailGunFires => files!["saga/": "rail-gun.wav"],
        Sound::CoreOpens => files!["saga/": "core-opens.wav"],
        Sound::CoreSwallows => files!["saga/": "core-swallows.wav"],
        Sound::CoreShuts => files!["saga/": "core-shuts.wav"],
        Sound::CoreHurt => files!["saga/": "core-hurt.wav"],
        Sound::CoreDies => files!["saga/": "core-dies.wav"],
        Sound::BeltsTurn => files!["saga/": "belts-turn.wav"],
        Sound::BeamHums => files!["saga/": "beam-hums.wav"],
        Sound::SlagBoils => files!["saga/": "slag-boils.wav"],
        Sound::SlagFlows => files!["saga/": "slag-flows.wav"],
        Sound::WeldAims => files!["saga/": "weld-aims.wav"],
        Sound::WeldSparks => files!["saga/": "weld-sparks.wav"],
        Sound::AirTaken => files!["saga/": "air-taken.wav"],
        Sound::AirLow => files!["saga/": "air-low.wav"],
        Sound::AirGone => files!["saga/": "air-gone.wav"],
        Sound::MirrorTurns => files!["saga/": "mirror-turns.wav"],
        Sound::EyeLit => files!["saga/": "eye-lit.wav"],
        Sound::TurtleSings => files!["saga/": "turtle-sings-1.wav", "turtle-sings-2.wav"],
        Sound::TurtleHurt => files!["saga/": "turtle-hurt.wav"],
        Sound::TurtleLost => files!["saga/": "turtle-lost.wav"],
        Sound::SeaFolkCome => files!["saga/": "sea-folk-come.wav"],
        Sound::CrabPinches => files!["saga/": "crab-pinches-1.wav", "crab-pinches-2.wav"],
        Sound::CrabHurt => files!["saga/": "crab-hurt.wav"],
        Sound::CrabDies => files!["saga/": "crab-dies.wav"],
        Sound::JellyGlows => files!["saga/": "jelly-glows.wav"],
        Sound::JellyZaps => files!["saga/": "jelly-zaps.wav"],
        Sound::JellyDies => files!["saga/": "jelly-dies.wav"],
        Sound::TridentWave => files!["saga/": "trident-wave.wav"],
        Sound::CrystalRings => files!["saga/": "crystal-1.wav", "crystal-2.wav", "crystal-3.wav"],
        Sound::AnglerGrowls => files!["saga/": "angler-growls-1.wav", "angler-growls-2.wav"],
        Sound::AnglerRushes => files!["saga/": "angler-rushes.wav"],
        Sound::AnglerSucks => files!["saga/": "angler-sucks.wav"],
        Sound::AnglerSnaps => files!["saga/": "angler-snaps.wav"],
        Sound::AnglerDazzled => files!["saga/": "angler-dazzled.wav"],
        Sound::AnglerFalls => files!["saga/": "angler-falls.wav"],
        Sound::AnglerHurt => files!["saga/": "angler-hurt-1.wav", "angler-hurt-2.wav"],
        Sound::AnglerDies => files!["saga/": "angler-dies.wav"],
        Sound::WindRises => files!["saga/": "wind-rises.wav"],
        Sound::FireLit => files!["saga/": "fire-lit.wav"],
        Sound::FireOut => files!["saga/": "fire-out.wav"],
        Sound::SkyFolkCome => files!["saga/": "sky-folk-come.wav"],
        Sound::GremlinGnaws => files!["saga/": "gremlin-gnaws-1.wav", "gremlin-gnaws-2.wav"],
        Sound::GremlinHurt => files!["saga/": "gremlin-hurt.wav"],
        Sound::GremlinDies => files!["saga/": "gremlin-dies.wav"],
        Sound::BuzzardScreams => files!["saga/": "buzzard-screams-1.wav", "buzzard-screams-2.wav"],
        Sound::BuzzardDies => files!["saga/": "buzzard-dies.wav"],
        Sound::EngineStops => files!["saga/": "engine-stops.wav"],
        Sound::EngineStarts => files!["saga/": "engine-starts.wav"],
        Sound::ShipSinks => files!["saga/": "ship-sinks.wav"],
        Sound::ShipLost => files!["saga/": "ship-lost.wav"],
        Sound::GrapnelFires => files!["saga/": "grapnel-fires.wav"],
        Sound::GrapnelHolds => files!["saga/": "grapnel-holds.wav"],
        Sound::ShowFolkCome => files!["saga/": "showfolk-come.wav"],
        Sound::DuckQuacks => files!["saga/": "duck-quacks-1.wav", "duck-quacks-2.wav", "duck-quacks-3.wav"],
        Sound::DuckHit => files!["saga/": "duck-hit.wav"],
        Sound::GoldDuckHit => files!["saga/": "gold-duck-hit.wav"],
        Sound::MusicStops => files!["saga/": "music-stops.wav"],
        Sound::SeatTaken => files!["saga/": "seat-taken.wav"],
        Sound::CrowdCheers => files!["saga/": "crowd-cheers.wav"],
        Sound::Buzzer => files!["saga/": "buzzer.wav"],
        Sound::ClownHonks => files!["saga/": "clown-honks-1.wav", "clown-honks-2.wav"],
        Sound::PieFlies => files!["saga/": "pie-flies.wav"],
        Sound::PieSplats => files!["saga/": "pie-splats.wav"],
        Sound::ClownHurt => files!["saga/": "clown-hurt.wav"],
        Sound::ClownDies => files!["saga/": "clown-dies.wav"],
        Sound::HoundSqueaks => files!["saga/": "hound-squeaks-1.wav", "hound-squeaks-2.wav"],
        Sound::BalloonPops => files!["saga/": "balloon-pops.wav"],
        Sound::RabbitMade => files!["saga/": "rabbit-made.wav"],
        Sound::RabbitGone => files!["saga/": "rabbit-gone.wav"],
        Sound::WandWaved => files!["saga/": "wand-waved.wav"],
        Sound::HatsLand => files!["saga/": "hats-land.wav"],
        Sound::HatsSwap => files!["saga/": "hats-swap-1.wav", "hats-swap-2.wav"],
        Sound::HatEmpty => files!["saga/": "hat-empty.wav"],
        Sound::HoopLit => files!["saga/": "hoop-lit.wav"],
        Sound::HoopRolls => files!["saga/": "hoop-rolls.wav"],
        Sound::CardsFan => files!["saga/": "cards-fan.wav"],
        Sound::CardsFly => files!["saga/": "cards-fly.wav"],
        Sound::BallsJuggled => files!["saga/": "balls-juggled.wav"],
        Sound::RingmasterLaughs => files!["saga/": "ringmaster-laughs.wav"],
        Sound::RingmasterCaught => files!["saga/": "ringmaster-caught.wav"],
        Sound::RingmasterHurt => files!["saga/": "ringmaster-hurt-1.wav", "ringmaster-hurt-2.wav"],
        Sound::RingmasterVanishes => files!["saga/": "ringmaster-vanishes.wav"],
        Sound::RingmasterDies => files!["saga/": "ringmaster-dies.wav"],
        Sound::ClawLifted => files!["saga/": "claw-lifted.wav"],
        Sound::ClawSlams => files!["saga/": "claw-slams.wav"],
        Sound::TailSwings => files!["saga/": "tail-swings.wav"],
        Sound::TailSweeps => files!["saga/": "tail-sweeps.wav"],
        Sound::WingsSpread => files!["saga/": "wings-spread.wav"],
        Sound::WingsBeat => files!["saga/": "wings-beat.wav"],
        Sound::CaptainSwings => files!["saga/": "captain-swings.wav"],
        Sound::GatlingWinds => files!["saga/": "gatling-winds.wav"],
        Sound::GatlingFires => files!["saga/": "gatling-fires.wav"],
        Sound::DynamiteLit => files!["saga/": "dynamite-lit.wav"],
        Sound::RelicDropped => files!["saga/": "relic-dropped.wav"],
        Sound::HammerSwings => files!["saga/": "hammer-swings.wav"],
        Sound::HammerSlams => files!["saga/": "hammer-slams.wav"],
        Sound::BoltCrackles => files!["saga/": "bolt-crackles.wav"],
        Sound::BoltStrikes => files!["saga/": "bolt-strikes-1.wav", "bolt-strikes-2.wav"],
        Sound::RodCharged => files!["saga/": "rod-charged.wav"],
        Sound::RocScreams => files!["saga/": "roc-screams-1.wav", "roc-screams-2.wav"],
        Sound::RocBeats => files!["saga/": "roc-beats.wav"],
        Sound::RocDives => files!["saga/": "roc-dives.wav"],
        Sound::RocFalls => files!["saga/": "roc-falls.wav"],
        Sound::RocLands => files!["saga/": "roc-lands.wav"],
        Sound::RocHurt => files!["saga/": "roc-hurt-1.wav", "roc-hurt-2.wav"],
        Sound::RocDies => files!["saga/": "roc-dies.wav"],
        // These come from tools/make-idea-sounds.py.
        Sound::TimeStops => files!["ideas/": "time-stops.wav"],
        Sound::TimeGoesOn => files!["ideas/": "time-goes-on.wav"],
        Sound::FeastBegins => files!["ideas/": "feast-begins.wav"],
        Sound::CandyEaten => files!["ideas/": "munch-1.wav", "munch-2.wav", "munch-3.wav"],
        Sound::ChiliEaten => files!["ideas/": "chili.wav"],
        Sound::ImpEaten => files!["ideas/": "imp-eaten.wav"],
        Sound::GluttonCaught => files!["ideas/": "glutton-caught.wav"],
        Sound::FeastEnds => files!["ideas/": "feast-ends.wav"],
        Sound::FloorCracks => files!["ideas/": "cracks-1.wav", "cracks-2.wav"],
        Sound::FloorBreaks => files!["ideas/": "breaks.wav"],
        Sound::Fall => files!["ideas/": "fall.wav"],
        Sound::EggLaid => files!["ideas/": "egg-laid.wav"],
        Sound::EggHatches => files!["ideas/": "egg-hatches.wav"],
        Sound::Caught => files!["ideas/": "caught.wav"],
        Sound::AlienBorn => files!["ideas/": "alien-born.wav"],
        Sound::AlienBites => files!["ideas/": "alien-bites-1.wav", "alien-bites-2.wav"],
        Sound::AlienHurt => files!["ideas/": "alien-hurt.wav"],
        Sound::AlienDies => files!["ideas/": "alien-dies.wav"],
        Sound::Spray => files!["ideas/": "spray.wav"],
        Sound::Siren => files!["ideas/": "siren.wav"],
        Sound::Steal => files!["ideas/": "steal.wav"],
        Sound::MommetPlaced => files!["ideas/": "mommet.wav"],
        Sound::MommetGone => files!["ideas/": "mommet-gone.wav"],
        Sound::Clank => files!["ideas/": "clank-1.wav", "clank-2.wav"],
        Sound::DeadRise => files!["ideas/": "dead-rise.wav"],
        Sound::ZombieMoans => files!["ideas/": "moans-1.wav", "moans-2.wav", "moans-3.wav"],
        Sound::ZombieDies => files!["ideas/": "zombie-dies.wav"],
        Sound::BusterLaid => files!["ideas/": "buster-laid.wav"],
        Sound::BusterBlast => files!["ideas/": "buster-blast.wav"],
    }
}

/// The same for thunderstorms, and how loud. These come from tools/make-storm-sounds.py.
fn storm_recordings(noise: Noise) -> (&'static [&'static [u8]], f32) {
    match noise {
        // Louder than any bomb, if it is a good one.
        Noise::Crack { force } => (files!["storm/": "crack-1.wav", "crack-2.wav", "crack-3.wav", "crack-4.wav"], 0.5 + 0.9 * force),
        Noise::Thunder { force } => (files!["storm/": "thunder-1.wav", "thunder-2.wav", "thunder-3.wav"], 0.4 + 0.9 * force),
        Noise::Distant { force } => (files!["storm/": "far-1.wav", "far-2.wav"], 0.3 + 0.5 * force),
    }
}

/// Goes round for as long as there is a thunderstorm.
const RAIN: &[u8] = include_bytes!(asset!("sounds/storm/rain.wav"));
const RAIN_LOUDNESS: f32 = 0.30;

const FUSE: &[u8] = include_bytes!(asset!("sounds/fuse/8320__Ned_Bouhalassa__Sparkler.ogg"));
/// What a bunker buster has instead. As long as it takes to get through the floor.
const DRILL: &[u8] = include_bytes!(asset!("sounds/ideas/buster-drills.wav"));

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum Song {
    ChibiNinja,
    Underclocked,
    Ascending,
    ComeAndFindMe,
    Drawn,
    DizzySpells,
    Inzane,
    // These come from crates/music. More of them are in assets/music/library.
    Fog,
    /// The fog's tune, much faster, while the werewolf hunts.
    Hunt,
    /// While somebody is a glutton, and the same much faster and wilder while the imps can be eaten.
    Feast,
    Frenzy,
    Organ,
    Shamble,
    TwoMoons,
    /// One for each stage of the co-op levels.
    Landing,
    IntoTheCave,
    Lair,
    SkullBeach,
    Broadside,
    Flagship,
    CastleGate,
    BurningDepths,
    Dragon,
    LastCars,
    Roofs,
    Engine,
    Nest,
    Behind,
    Tyrant,
    Bedtime,
    CarpetLine,
    Jack,
    Bay,
    Line,
    Core,
    Mirrors,
    OldOne,
    Angler,
    Harbor,
    Airship,
    StormRoc,
    Midway,
    Carousel,
    BigTop,
}

impl Song {
    /// Goes round.
    fn file(self) -> &'static [u8] {
        match self {
            Song::ChibiNinja => include_bytes!(asset!("music/Eric_Skiff_-_03_-_Chibi_Ninja.mp3")),
            Song::Underclocked => include_bytes!(asset!("music/Eric_Skiff_-_02_-_Underclocked_underunderclocked_mix.mp3")),
            Song::Ascending => include_bytes!(asset!("music/Eric_Skiff_-_08_-_Ascending.mp3")),
            Song::ComeAndFindMe => include_bytes!(asset!("music/Eric_Skiff_-_05_-_Come_and_Find_Me.mp3")),
            Song::Drawn => include_bytes!(asset!("music/souleye_-_drawn.ogg")),
            Song::DizzySpells => include_bytes!(asset!("music/Eric_Skiff_-_01_-_A_Night_Of_Dizzy_Spells.mp3")),
            Song::Inzane => include_bytes!(asset!("music/souleye_-_inzane-loop.ogg")),
            Song::Fog => include_bytes!(asset!("music/library/woods-1-fog-between-the-trees.mp3")),
            Song::Hunt => include_bytes!(asset!("music/library/woods-4-the-hunt.mp3")),
            Song::Feast => include_bytes!(asset!("music/library/feast-1-table-manners.mp3")),
            Song::Frenzy => include_bytes!(asset!("music/library/feast-2-feeding-frenzy.mp3")),
            Song::Organ => include_bytes!(asset!("music/library/graveyard-1-organ-at-midnight.mp3")),
            Song::Shamble => include_bytes!(asset!("music/library/graveyard-2-shamble.mp3")),
            Song::TwoMoons => include_bytes!(asset!("music/library/planet-1-two-moons.mp3")),
            Song::Landing => include_bytes!(asset!("music/library/planet-4-the-landing.mp3")),
            Song::IntoTheCave => include_bytes!(asset!("music/library/planet-5-into-the-cave.mp3")),
            Song::Lair => include_bytes!(asset!("music/library/planet-6-the-lair.mp3")),
            Song::SkullBeach => include_bytes!(asset!("music/library/pirates-1-skull-beach.mp3")),
            Song::Broadside => include_bytes!(asset!("music/library/pirates-2-broadside.mp3")),
            Song::Flagship => include_bytes!(asset!("music/library/pirates-3-the-flagship.mp3")),
            Song::CastleGate => include_bytes!(asset!("music/library/dragon-1-the-castle-gate.mp3")),
            Song::BurningDepths => include_bytes!(asset!("music/library/dragon-2-burning-depths.mp3")),
            Song::Dragon => include_bytes!(asset!("music/library/dragon-3-the-dragon.mp3")),
            Song::LastCars => include_bytes!(asset!("music/library/train-1-the-last-cars.mp3")),
            Song::Roofs => include_bytes!(asset!("music/library/train-2-on-the-roofs.mp3")),
            Song::Engine => include_bytes!(asset!("music/library/train-3-full-steam.mp3")),
            Song::Nest => include_bytes!(asset!("music/library/valley-1-the-nest.mp3")),
            Song::Behind => include_bytes!(asset!("music/library/valley-2-something-behind-you.mp3")),
            Song::Tyrant => include_bytes!(asset!("music/library/valley-3-the-tyrant.mp3")),
            Song::Bedtime => include_bytes!(asset!("music/library/toys-1-past-bedtime.mp3")),
            Song::CarpetLine => include_bytes!(asset!("music/library/toys-2-the-carpet-line.mp3")),
            Song::Jack => include_bytes!(asset!("music/library/toys-3-pop-goes-the-jack.mp3")),
            Song::Bay => include_bytes!(asset!("music/library/robots-1-the-loading-bay.mp3")),
            Song::Line => include_bytes!(asset!("music/library/robots-2-the-assembly-line.mp3")),
            Song::Core => include_bytes!(asset!("music/library/robots-3-the-core.mp3")),
            Song::Mirrors => include_bytes!(asset!("music/library/temple-1-light-from-above.mp3")),
            Song::OldOne => include_bytes!(asset!("music/library/temple-2-the-old-one.mp3")),
            Song::Angler => include_bytes!(asset!("music/library/temple-3-something-below.mp3")),
            Song::Harbor => include_bytes!(asset!("music/library/sky-1-the-harbor-wakes.mp3")),
            Song::Airship => include_bytes!(asset!("music/library/sky-2-losing-height.mp3")),
            Song::StormRoc => include_bytes!(asset!("music/library/sky-3-the-storm-roc.mp3")),
            Song::Midway => include_bytes!(asset!("music/library/carnival-1-step-right-up.mp3")),
            Song::Carousel => include_bytes!(asset!("music/library/carnival-2-round-and-round.mp3")),
            Song::BigTop => include_bytes!(asset!("music/library/carnival-3-pick-a-hat.mp3")),
        }
    }

    /// What is played once before it.
    fn opening(self) -> Option<&'static [u8]> {
        (self == Song::Hunt).then_some(include_bytes!(asset!("music/library/woods-4-the-hunt-begins.mp3")))
    }
}

/// Every round has one of these. Co-op levels have some for each stage.
fn songs(level: Level, stage: u8) -> &'static [Song] {
    let (level, stage) = level.origin().unwrap_or((level, stage));
    match level {
        Level::Forest => &[Song::ChibiNinja],
        Level::Desert => &[Song::Underclocked],
        Level::Wasteland => &[Song::Ascending],
        Level::Temple => &[Song::ComeAndFindMe],
        Level::Retro => &[Song::Drawn],
        Level::Snow => &[Song::DizzySpells],
        Level::BoomBoom => &[Song::Inzane],
        Level::Woods => &[Song::Fog],
        Level::Graveyard => &[Song::Organ, Song::Shamble],
        Level::Planet => &[Song::TwoMoons],
        Level::PirateCoop => match stage {
            0 => &[Song::SkullBeach],
            1 => &[Song::Broadside],
            _ => &[Song::Flagship],
        },
        Level::DragonCoop => match stage {
            0 => &[Song::CastleGate],
            1 => &[Song::BurningDepths],
            _ => &[Song::Dragon],
        },
        Level::TrainCoop => match stage {
            0 => &[Song::LastCars],
            1 => &[Song::Roofs],
            _ => &[Song::Engine],
        },
        Level::ValleyCoop => match stage {
            0 => &[Song::Nest],
            1 => &[Song::Behind],
            _ => &[Song::Tyrant],
        },
        Level::ToyCoop => match stage {
            0 => &[Song::Bedtime],
            1 => &[Song::CarpetLine],
            _ => &[Song::Jack],
        },
        Level::FactoryCoop => match stage {
            0 => &[Song::Bay],
            1 => &[Song::Line],
            _ => &[Song::Core],
        },
        Level::TempleCoop => match stage {
            0 => &[Song::Mirrors],
            1 => &[Song::OldOne],
            _ => &[Song::Angler],
        },
        Level::SkyCoop => match stage {
            0 => &[Song::Harbor],
            1 => &[Song::Airship],
            _ => &[Song::StormRoc],
        },
        Level::CarnivalCoop => match stage {
            0 => &[Song::Midway],
            1 => &[Song::Carousel],
            _ => &[Song::BigTop],
        },
        Level::PlanetCoop => match stage {
            0 => &[Song::Landing],
            1 => &[Song::IntoTheCave],
            _ => &[Song::Lair],
        },
        // They have those of the places they are.
        Level::Cove | Level::Keep | Level::Express | Level::Valley | Level::Toys | Level::Works | Level::Sunken | Level::Harbor | Level::Carnival => &[],
    }
}

/// From the howl until the werewolf lands on the board, in milliseconds. The opening of the hunt is as long.
const ARRIVAL: i64 = Werewolf::HOWL_MS + Werewolf::STALK_MS + Werewolf::LURK_MS + Werewolf::LEAP_MS;

/// How much of that is over, once the werewolf has been called. Also when it is dead, as the hunt is heard for the
/// rest of the round. Players who become werewolves have nothing to do with it.
fn hunted_for(rules: &World) -> Option<i64> {
    if !rules.was_hunted {
        return None;
    }
    let coming = rules.wolf.as_ref().and_then(|wolf| {
        let before = match wolf.phase {
            WolfPhase::Howling => 0,
            WolfPhase::Stalking => Werewolf::HOWL_MS,
            WolfPhase::Lurking => Werewolf::HOWL_MS + Werewolf::STALK_MS,
            WolfPhase::Leaping => ARRIVAL - Werewolf::LEAP_MS,
            WolfPhase::Hunting | WolfPhase::Dead => return None,
        };
        Some(before + (rules.now - wolf.since).max(0))
    });
    // For those who come later, the opening is long over.
    Some(coming.unwrap_or(2 * ARRIVAL))
}

/// What is heard instead of the level's song, and how much of it should be over.
fn takes_over(rules: &World) -> Option<(Song, i64)> {
    if let Some(feast) = &rules.feast {
        return Some((if feast.is_scary(rules.now) { Song::Frenzy } else { Song::Feast }, 0));
    }
    hunted_for(rules).map(|time| (Song::Hunt, time))
}

/// A song that goes round and remembers where it is, so that another player can go on from there. The decoders
/// cannot jump to a position, so the one that is there already is kept.
#[derive(Clone)]
struct Tape(Arc<Mutex<Reel>>);

struct Reel {
    /// Until it is over.
    opening: Option<Decoder<Cursor<&'static [u8]>>>,
    song: LoopedDecoder<Cursor<&'static [u8]>>,
    /// How many samples have been taken, those of all channels together.
    played: u64,
}

impl Tape {
    fn new(song: Song) -> Self {
        let opening = song.opening().map(|file| Decoder::new(Cursor::new(file)).expect("the built-in music is valid"));
        let song = Decoder::new_looped(Cursor::new(song.file())).expect("the built-in music is valid");
        Tape(Arc::new(Mutex::new(Reel { opening, song, played: 0 })))
    }

    /// Leaves out so many milliseconds of the opening.
    fn wind_on(&self, time: i64) {
        self.reel(|reel| {
            let samples = time as u64 * u64::from(reel.song.sample_rate().get()) / 1000 * u64::from(reel.song.channels().get());
            while reel.opening.is_some() && reel.played < samples {
                reel.next();
            }
        });
    }

    fn reel<T>(&self, work: impl FnOnce(&mut Reel) -> T) -> T {
        work(&mut self.0.lock().unwrap())
    }

    /// For the next player. The last one may have stopped between left and right, and they would be swapped.
    fn resume(&self) -> Self {
        self.reel(|reel| {
            while !reel.played.is_multiple_of(reel.song.channels().get().into()) && reel.next().is_some() {}
        });
        self.clone()
    }
}

impl Reel {
    fn next(&mut self) -> Option<Sample> {
        self.played += 1;
        if let Some(opening) = &mut self.opening {
            let sample = opening.next();
            if sample.is_some() {
                return sample;
            }
            self.opening = None;
        }
        self.song.next()
    }
}

impl Iterator for Tape {
    type Item = Sample;

    fn next(&mut self) -> Option<Sample> {
        self.reel(Reel::next)
    }
}

impl Source for Tape {
    fn current_span_len(&self) -> Option<usize> {
        self.reel(|reel| reel.song.current_span_len())
    }
    fn channels(&self) -> ChannelCount {
        self.reel(|reel| reel.song.channels())
    }
    fn sample_rate(&self) -> SampleRate {
        self.reel(|reel| reel.song.sample_rate())
    }
    fn total_duration(&self) -> Option<Duration> {
        None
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

struct Music {
    song: Song,
    tape: Tape,
    /// None while there is no sound device, or it can't be heard.
    player: Option<Player>,
    /// From 0 to 1, while it takes turns with another song of the level.
    loudness: f32,
}

impl Music {
    fn new(song: Song) -> Self {
        Music { song, tape: Tape::new(song), player: None, loudness: 1.0 }
    }
}

/// Everything that can be heard. Without a sound device it is silent.
#[derive(Resource)]
pub struct Sounds {
    pub volume: f32,
    mixers: Mutex<Receiver<Option<Mixer>>>,
    mixer: Option<Mixer>,
    /// The first one is the round's. The hunt and the feast come on top of it.
    music: Vec<Music>,
    /// With the bomb whose fuse it is, if any.
    effects: Vec<(Option<u32>, Player)>,
    rain: Option<Player>,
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
            music: vec![],
            effects: vec![],
            rain: None,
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

    /// `loudness` is 1 for the usual.
    fn start(&self, source: impl Source + Send + 'static, loudness: f32) -> Option<Player> {
        let mixer = self.mixer.as_ref()?;
        let (player, queue) = Player::new();
        player.set_volume(self.volume * loudness);
        player.append(source);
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
        self.music.first().map(|music| {
            music.tape.reel(|Reel { song, played, .. }| {
                Duration::from_secs_f64(*played as f64 / f64::from(song.channels().get()) / f64::from(song.sample_rate().get()))
            })
        })
    }
    /// Reports what Windows does when another device becomes the default.
    pub fn disconnect(&self) {
        _ = self.errors.send(cpal::ErrorKind::StreamInvalidated.into());
    }
}

/// Moves to a new device. The music goes on there from where it was. Other sounds from the old one are
/// lost.
pub fn reconnect(mut sounds: ResMut<Sounds>) {
    let news = sounds.mixers.get_mut().ok().and_then(|m| m.try_iter().last());
    if let Some(mixer) = news {
        sounds.mixer = mixer;
        sounds.music.iter_mut().for_each(|music| music.player = None);
        sounds.effects.clear();
        sounds.rain = None;
    }
}

// --- What to play --------------------------------------------------------------------------------

/// What has started lately, to keep many sounds at once bearable.
#[derive(Default)]
pub struct Crowd {
    last: HashMap<Option<Sound>, Instant>,
    blasts: Vec<Instant>,
}

impl Crowd {
    /// How loud a new sound should be, if it should be heard at all. `None` is a fuse.
    fn admit(&mut self, sound: Option<Sound>, now: Instant) -> Option<f32> {
        let is_blast = matches!(sound, Some(Sound::Bomb | Sound::Firecracker | Sound::BusterBlast));
        // Fuses too, or one would burn in silence once that of an earlier bomb has stopped.
        let spacing = if is_blast || sound.is_none() { BLAST_SPACING } else { SPACING };
        if self.last.get(&sound).is_some_and(|t| now - *t < spacing) {
            return None;
        }
        self.last.insert(sound, now);
        if !is_blast {
            return Some(1.0);
        }
        self.blasts.retain(|t| now - *t < BLAST_LENGTH);
        self.blasts.push(now);
        Some((1.0 / (self.blasts.len() as f32).sqrt()).max(0.4))
    }
}

pub fn effects(
    mut sounds: ResMut<Sounds>,
    round: Res<Round>,
    mut dice: ResMut<Dice>,
    mut crowd: Local<Crowd>,
    mut number: Local<u32>,
) {
    if std::mem::replace(&mut *number, round.number) != round.number {
        // Fuses of the last round have nothing to do with this one.
        sounds.effects.retain(|(fuse, _)| fuse.is_none());
    }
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
            // Has a sound of its own.
            Event::Picked(..) => continue,
        };
        let Some(loudness) = crowd.admit(sound, Instant::now()) else { continue };
        if sounds.mixer.is_none() {
            continue;
        }
        let digs = round.rules.iter().flat_map(|r| &r.bombs).any(|b| Some(b.id) == bomb && b.digs);
        let file = sound.map_or(if digs { DRILL } else { FUSE }, |s| {
            let choice = recordings(s);
            choice[dice.below(choice.len())]
        });
        let file = Decoder::new(Cursor::new(file)).expect("the built-in sounds are valid");
        let started = sounds.start(file, loudness);
        sounds.effects.extend(started.map(|player| (bomb, player)));
    }
}

/// Thunderstorms, which only the 3D look has.
pub fn storm(mut sounds: ResMut<Sounds>, mut stage: ResMut<Stage>, mut dice: ResMut<Dice>) {
    let is_stormy = stage.is_shown() && stage.mood.weather == Weather::Storm;
    if !is_stormy {
        sounds.rain = None;
    } else if sounds.rain.is_none() && sounds.mixer.is_some() {
        let rain = Decoder::new_looped(Cursor::new(RAIN)).expect("the built-in sounds are valid");
        sounds.rain = sounds.start(rain, RAIN_LOUDNESS);
    }
    if stage.noises.is_empty() {
        return;
    }
    for noise in std::mem::take(&mut stage.noises) {
        if sounds.mixer.is_none() {
            continue;
        }
        let (choice, loudness) = storm_recordings(noise);
        let file = Decoder::new(Cursor::new(choice[dice.below(choice.len())])).expect("the built-in sounds are valid");
        // A little higher or lower every time, so that few recordings sound like many.
        let speed = 0.82 + 0.32 * dice.unit();
        let started = sounds.start(file.speed(speed), loudness);
        sounds.effects.extend(started.map(|player| (None, player)));
    }
}

/// How long songs of the same level take to give way to each other, in seconds. The hunt starts at once, as
/// its opening is quiet anyway.
const FOG_GOES: f32 = 0.9;
const FOG_RETURNS: f32 = 3.0;
const HUNT_ENDS: f32 = 1.6;
/// Nobody has time for that at a feast.
const FEAST_TAKES: f32 = 0.12;
/// How long it takes until nothing is heard when a stage of a co-op level is left, or won, or lost.
const STAGE_ENDS: f32 = 1.1;

/// The level's song, or the menu's. When the werewolf comes, the hunt takes over until the next round, where the
/// level's song goes on from where it was. A feast has songs of its own. On co-op levels every stage has one.
pub fn music(mut sounds: ResMut<Sounds>, round: Res<Round>, time: Res<Time<Real>>) {
    let level = round.rules.as_ref().map_or(Level::BoomBoom, |r| r.level);
    // Everybody in a network game has the same seed, and so hears the same song.
    let seed = round.plan.map_or(0, |plan| plan.seed);
    let coop = round.rules.as_ref().and_then(|r| r.coop.as_ref());
    let choice = songs(level, coop.map_or(0, |c| c.stage));
    // For the fanfare, or whatever else is heard then.
    let is_silent = coop.is_some_and(|c| c.leaving.is_some() || c.outcome.is_some() && !round.is_decided());
    let wanted = choice[(seed % choice.len() as u64) as usize];
    let Sounds { music, mixer, .. } = &mut *sounds;
    if music.first().is_none_or(|music| music.song != wanted) {
        *music = vec![Music::new(wanted)];
    }
    let on_top = round.rules.as_ref().and_then(takes_over);
    if let Some((song, time)) = on_top && !music[1..].iter().any(|music| music.song == song) {
        let new = Music::new(song);
        // Usually nothing. But guests may learn a little late that it comes.
        new.tape.wind_on(time);
        music.push(new);
    }
    if !round.is_halted() {
        let passed = time.delta_secs().min(0.1);
        let is_feast = round.rules.as_ref().is_some_and(|r| r.feast.is_some());
        for (i, music) in music.iter_mut().enumerate() {
            let is_wanted = on_top.map_or(i == 0 && !is_silent, |(song, _)| i > 0 && music.song == song);
            let takes = match (i > 0, is_wanted) {
                (true, true) => 0.1,
                (_, false) if is_feast => FEAST_TAKES,
                (true, false) => HUNT_ENDS,
                (false, false) if is_silent => STAGE_ENDS,
                (false, false) => FOG_GOES,
                (false, true) => FOG_RETURNS,
            };
            let step = passed / takes;
            music.loudness = (music.loudness + if is_wanted { step } else { -step }).clamp(0.0, 1.0);
            if music.loudness == 0.0 {
                // The tape stays where it is.
                music.player = None;
            }
        }
        let mut is_first = true;
        music.retain(|music| std::mem::take(&mut is_first) || music.loudness > 0.0);
    }
    let is_connected = mixer.is_some();
    for i in 0..sounds.music.len() {
        let Music { tape, player, loudness, .. } = &sounds.music[i];
        // Loudness is not felt in proportion, and so the change sounds even.
        let loudness = loudness * loudness;
        match player {
            Some(player) => player.set_volume(sounds.volume * loudness),
            None if is_connected && loudness > 0.0 => sounds.music[i].player = sounds.start(tape.resume(), loudness),
            None => {}
        }
    }
}

pub fn pause(round: Res<Round>, sounds: Res<Sounds>) {
    let is_paused = round.rules.is_some() && round.paused;
    // While the next level is chosen, the music goes on, and what was last heard dies away.
    let is_over = round.is_decided();
    // On the carousel everybody runs for a seat when it stops.
    let is_silent = round.rules.as_ref().and_then(|rules| rules.party()).is_some_and(|party| !party.plays());
    let music = sounds.music.iter().filter_map(|music| Some((music.player.as_ref()?, round.is_halted() || is_silent)));
    let effects = sounds.effects.iter().map(|(fuse, player)| (player, is_paused && (fuse.is_some() || !is_over)));
    let rain = sounds.rain.iter().map(|player| (player, is_paused && !is_over));
    for (player, is_paused) in music.chain(effects).chain(rain) {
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
    use rodio::mixer;
    use std::{collections::HashSet, num::NonZero};

    fn device() -> (Mixer, impl Iterator<Item = f32>) {
        mixer::mixer(NonZero::new(2).unwrap(), NonZero::new(44_100).unwrap())
    }

    #[test]
    fn songs_go_round() {
        thread::scope(|s| {
            for (level, song) in Level::ALL.into_iter().flat_map(|level| (0..level.stages().max(1) as u8).flat_map(move |stage| songs(level, stage)).collect::<HashSet<_>>().into_iter().map(move |song| (level, song.file()))) {
                s.spawn(move || {
                    let once = Decoder::new(Cursor::new(song)).unwrap();
                    assert_eq!(once.channels().get(), 2, "{level:?}");
                    let length = once.count();
                    assert!(length > 44_100 * 2 * 20, "{level:?} has only {length} samples");
                    let looped = Decoder::new_looped(Cursor::new(song)).unwrap();
                    assert!(looped.skip(length).take(200_000).any(|v| v.abs() > 0.01), "{level:?} ends");
                });
            }
        });
    }

    #[test]
    fn every_recording_can_be_played() {
        for (i, sound) in ALL_SOUNDS.into_iter().enumerate() {
            assert_eq!(sound as usize, i);
            for file in recordings(sound) {
                assert!(Decoder::new(Cursor::new(*file)).unwrap().count() > 100, "{sound:?}");
            }
        }
    }

    #[test]
    fn storms_can_be_heard() {
        for noise in [Noise::Crack { force: 1.0 }, Noise::Thunder { force: 1.0 }, Noise::Distant { force: 1.0 }] {
            for file in storm_recordings(noise).0 {
                assert!(Decoder::new(Cursor::new(*file)).unwrap().count() > 10_000, "{noise:?}");
            }
        }
        let rain: Vec<f32> = Decoder::new(Cursor::new(RAIN)).unwrap().collect();
        // No click where it goes round.
        let steps = rain.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f32::max);
        assert!((rain[0] - rain[rain.len() - 1]).abs() < steps);
    }

    const ALL_SOUNDS: [Sound; Sound::WeldSparks as usize + 1] = {
        use Sound::*;
        [
            FootstepsTile, FootstepsSnow, FootstepsGravel, FootstepsGrass, Bomb, Firecracker, HammerCreate, HammerDestroy,
            HammerDestroyBlock, Hurt, ItemHeal, UseHeal, ItemOther, Zap, AngelArrive, AngelFire, Freeze, Slip, Earthquake,
            Howl, Growl, Leap, Bite, Claw, Smash, WolfHurt, WolfDies, Transform, Dash, TorchesOut, TorchesLit,
            TimeStops, TimeGoesOn, FeastBegins, CandyEaten, ChiliEaten, ImpEaten, GluttonCaught, FeastEnds, FloorCracks, FloorBreaks, Fall,
            EggLaid, EggHatches, Caught, AlienBorn, AlienBites, AlienHurt, AlienDies, Spray, Siren, Steal, MommetPlaced,
            MommetGone, Clank, DeadRise, ZombieMoans, ZombieDies, BusterLaid,
            BusterBlast, AliensCome, Resurrected, StageLeft, BossRoars, BossHurt, BossDies, AllDead,
            CannonFires, TentacleRises, TentacleSlams, RockCracks, RockFalls, DragonBreathesIn, DragonBreathes,
            DragonHurt, DragonDies, TrainWhistles, GantryPasses, TrainBrakes, TargetHit, WayOpens, TimeRunsOut,
            RelicFound, HandCannonFires, Thunder, RevolverFires, RevolverLoads, FoesCome, PirateHurt, PirateDies, Slash,
            GunAims, GunFires, BonesHurt, BonesFall, BonesRise, WhelpHurt, WhelpDies, WhelpSpits,
            RaptorsCall, RaptorLeaps, RaptorHurt, RaptorDies, Spits, NestHurt, NestLost, RexSteps, RexRoars, RexBites,
            BeastSnarls, BeastRuns, BeastCrashes, BeastHurt, BeastDies, LavaBombFalls, LavaBombLands, BoomerangFlies,
            KeyPressed, WordTyped, CatGrowls, CatSlams, ToysCome, CorkPops, TinHurt, TinDies, MouseSqueaks, MouseWinds, MouseDies,
            PieceFound, ToyTrainWhistles, ToyTrainRolls, ToyTrainHits, JackRattles, JackPops, JackAims, JackPunches, JackHurt,
            JackDies, BallFlies, BallLands, BubbleBlown, BubblePops,
            RobotsCome, RobotHurt, RobotDies, SawTurns, SawCuts, DroneZaps, RamHisses, RamSlams, LiftCharges, CellTaken, CellPlaced,
            CellDropped, GateBurns, RailGunFires, CoreOpens, CoreSwallows, CoreShuts, CoreHurt, CoreDies, BeltsTurn, BeamHums,
            SlagBoils, SlagFlows, WeldAims, WeldSparks,
        ]
    };

    #[test]
    fn plays_on_whatever_device_there_is() {
        let (sender, mixers) = channel();
        let mut app = App::new();
        app.insert_resource(Sounds::listening(mixers))
            .insert_resource(Dice(boomboom_rules::Rng::new(1)))
            .init_resource::<Round>()
            .init_resource::<Time<Real>>()
            .add_systems(Update, (reconnect, effects, music, pause).chain());
        let has_music = |app: &App| app.world().resource::<Sounds>().music.first().is_some_and(|music| music.player.is_some());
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
        round.start(&default(), &std::array::from_fn(|i| (i < MAX_PLAYERS).then_some(crate::players::Source::Pad(i))), default(), &mut dice);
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
    fn music_goes_on_after_a_change_of_device() {
        let (sender, mixers) = channel();
        let mut app = App::new();
        app.insert_resource(Sounds::listening(mixers))
            .init_resource::<Round>()
            .init_resource::<Time<Real>>()
            .add_systems(Update, (reconnect, music, pause).chain());
        let song: Vec<f32> = Decoder::new(Cursor::new(Song::Inzane.file())).unwrap().map(|v| v * VOLUME).collect();
        let mut played = 0;
        // Odd numbers, so that they stop between left and right.
        for length in [400_001, 300_001, 200_001] {
            let (mixer, heard) = device();
            sender.send(Some(mixer)).unwrap();
            app.update();
            let heard: Vec<f32> = heard.take(length).collect();
            let is_here = |at: &usize| song[*at..].iter().zip(&heard[..5000]).all(|(a, b)| (a - b).abs() < 1e-4);
            // Close to where it was, as a device takes a little in advance.
            let start = (played..played + 100).find(is_here);
            assert!(start.is_some_and(|at| at % 2 == 0), "{start:?} after {played}");
            played += length;
            sender.send(None).unwrap();
            app.update();
            app.update();
        }
    }

    #[test]
    fn everybody_hears_one_of_the_songs_of_the_graveyard() {
        let mut app = App::new();
        app.init_resource::<Sounds>().init_resource::<Round>().init_resource::<Time<Real>>().add_systems(Update, music);
        let mut heard = |seed: u64| {
            let config = boomboom_rules::Config { level: Level::Graveyard, ..default() };
            let plan = crate::round::Plan { config, seed, conditions: default(), is_random: false };
            app.world_mut().resource_mut::<Round>().begin(plan, vec![0, 1], default(), default());
            app.update();
            app.world().resource::<Sounds>().music[0].song
        };
        let mut dice = boomboom_rules::Rng::new(3);
        let seeds: Vec<u64> = (0..200).map(|_| (dice.next_u32() as u64) << 32 | dice.next_u32() as u64).collect();
        let first: Vec<Song> = seeds.iter().map(|s| heard(*s)).collect();
        let organs = first.iter().filter(|s| **s == Song::Organ).count();
        assert!((70..130).contains(&organs) && first.iter().all(|s| [Song::Organ, Song::Shamble].contains(s)), "{organs}");
        // The same round sounds the same everywhere.
        assert!(seeds.iter().zip(&first).take(20).all(|(seed, song)| heard(*seed) == *song));
    }

    #[test]
    fn every_stage_of_a_co_op_level_has_its_own_song() {
        let mut app = App::new();
        app.init_resource::<Sounds>().init_resource::<Round>().init_resource::<Time<Real>>().add_systems(Update, music);
        let config = boomboom_rules::Config { level: Level::PlanetCoop, ..default() };
        let plan = crate::round::Plan { config, seed: 5, conditions: default(), is_random: false };
        app.world_mut().resource_mut::<Round>().begin(plan, vec![0, 1], default(), default());
        for song in [Song::Landing, Song::IntoTheCave, Song::Lair] {
            if song != Song::Landing {
                let mut round = app.world_mut().resource_mut::<Round>();
                let rules = round.rules.as_mut().unwrap();
                rules.skip_to_stage(rules.coop.as_ref().unwrap().stage + 1);
            }
            app.update();
            assert!(app.world().resource::<Sounds>().music[0].song == song);
        }
    }

    /// Plays a round in the woods as the game would, and listens to what comes out.
    #[test]
    fn the_hunt_starts_with_the_howl_and_is_at_its_loudest_when_the_werewolf_lands() {
        const FRAME: usize = 735; // of 60 in a second
        let (sender, mixers) = channel();
        let mut app = App::new();
        app.insert_resource(Sounds::listening(mixers)).init_resource::<Round>().init_resource::<Time<Real>>().add_systems(Update, (reconnect, music, pause).chain());
        let config = boomboom_rules::Config { level: Level::Woods, ..default() };
        let plan = crate::round::Plan { config, seed: 5, conditions: default(), is_random: false };
        app.world_mut().resource_mut::<Round>().begin(plan, vec![0, 1], default(), default());
        let (mixer, mut out) = device();
        sender.send(Some(mixer)).unwrap();
        let start = Instant::now();
        app.world_mut().resource_mut::<Time<Real>>().update_with_instant(start);
        let (mut heard, mut frame, mut game_time) = (vec![], 0u32, 0i64);
        let mut howl = None;
        let mut landed = None;
        let mut died = None;
        let songs_now = |app: &App| app.world().resource::<Sounds>().music.iter().map(|m| (m.song, m.player.is_some())).collect::<Vec<_>>();
        while died.is_none_or(|at| frame < at + 60 * 5) {
            frame += 1;
            app.world_mut().resource_mut::<Time<Real>>().update_with_instant(start + Duration::from_secs_f64(f64::from(frame) / 60.0));
            let mut round = app.world_mut().resource_mut::<Round>();
            let rules = round.rules.as_mut().unwrap();
            if frame == 60 * 3 {
                rules.close_eyes();
            }
            while game_time < i64::from(frame) * 1000 / 60 {
                rules.step(&[default(); 2]);
                game_time += boomboom_rules::TICK_MS;
            }
            rules.players.iter_mut().for_each(|p| p.health = 100);
            if howl.is_none() && rules.is_howling() {
                howl = Some(frame);
            }
            if landed.is_none() && rules.wolf.as_ref().is_some_and(Werewolf::is_on_board) {
                landed = Some(frame);
            }
            if landed.is_some_and(|at| frame == at + 60 * 4) {
                rules.wolf.as_mut().unwrap().phase = WolfPhase::Dead;
                died = Some(frame);
            }
            app.update();
            heard.extend(out.by_ref().take(FRAME * 2));
            if howl.is_some_and(|at| frame == at + 30) {
                assert_eq!(songs_now(&app), [(Song::Fog, true), (Song::Hunt, true)]);
            }
            if landed == Some(frame) {
                assert_eq!(songs_now(&app), [(Song::Fog, false), (Song::Hunt, true)]);
            }
        }
        // It is dead and gone, and the hunt goes on.
        assert!(app.world().resource::<Round>().rules.as_ref().unwrap().wolf.is_none());
        assert_eq!(songs_now(&app), [(Song::Fog, false), (Song::Hunt, true)]);
        // The next round is calm again.
        app.world_mut().resource_mut::<Round>().begin(plan, vec![0, 1], default(), default());
        for _ in 0..60 * 4 {
            frame += 1;
            app.world_mut().resource_mut::<Time<Real>>().update_with_instant(start + Duration::from_secs_f64(f64::from(frame) / 60.0));
            app.update();
        }
        assert_eq!(songs_now(&app), [(Song::Fog, true)]);
        let (howl, landed) = (howl.unwrap() as usize, landed.unwrap() as usize);
        assert!((482..=485).contains(&(landed - howl)), "{howl} {landed}");
        // The hunt itself starts within two frames of the landing.
        let hunt: Vec<f32> = Decoder::new(Cursor::new(Song::Hunt.file())).unwrap().take(20_000).map(|v| v * VOLUME).collect();
        let near = |at: usize| hunt[..4000].iter().zip(&heard[at..]).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max) < 0.002;
        let start = (landed - 4) * FRAME * 2;
        let at = (start..start + 8 * FRAME * 2).find(|at| near(*at)).expect("the hunt starts") as f64 / (FRAME * 2) as f64;
        assert!((at - landed as f64).abs() <= 2.0, "{at} instead of {landed}");
        let loud = |from: usize, frames: usize| {
            let part = &heard[from * FRAME * 2..(from + frames) * FRAME * 2];
            (part.iter().map(|v| v * v).sum::<f32>() / part.len() as f32).sqrt()
        };
        // Quiet while it crouches, which makes the leap all the louder.
        assert!(loud(landed, 60) > 2.0 * loud(landed - 75, 40), "{} {}", loud(landed, 60), loud(landed - 75, 40));
        assert!(loud(landed, 120) > 1.3 * loud(0, 120));
        #[cfg(feature = "capture")]
        if let Some(path) = std::env::var_os("BOOMBOOM_HEARD") {
            let bytes: Vec<u8> = heard.iter().flat_map(|v| v.to_le_bytes()).collect();
            std::fs::write(path, bytes).unwrap();
        }
    }

    #[test]
    fn whoever_picks_up_a_werewolf_head_changes_no_music() {
        for level in [Level::Woods, Level::Forest] {
            let mut app = App::new();
            app.init_resource::<Sounds>().init_resource::<Round>().init_resource::<Time<Real>>().add_systems(Update, music);
            let config = boomboom_rules::Config { level, ..default() };
            let plan = crate::round::Plan { config, seed: 5, conditions: default(), is_random: false };
            app.world_mut().resource_mut::<Round>().begin(plan, vec![0, 1], default(), default());
            for _ in 0..200 {
                let mut round = app.world_mut().resource_mut::<Round>();
                let rules = round.rules.as_mut().unwrap();
                if !rules.players[0].is_werewolf() {
                    rules.place_item(rules.players[0].pos, boomboom_rules::ItemKind::WerewolfHead);
                }
                rules.step(&[default(); 2]);
                app.update();
                let heard: Vec<Song> = app.world().resource::<Sounds>().music.iter().map(|m| m.song).collect();
                assert_eq!(heard, songs(level, 0));
            }
            assert!(app.world().resource::<Round>().rules.as_ref().unwrap().players[0].is_werewolf(), "{level:?}");
        }
    }

    #[test]
    fn every_blast_is_heard() {
        let (mut crowd, start) = (Crowd::default(), Instant::now());
        let mut at = |ms, sound| crowd.admit(sound, start + Duration::from_millis(ms));
        let (bomb, pop) = (Some(Sound::Bomb), Some(Sound::Firecracker));
        assert_eq!(at(0, pop), Some(1.0));
        assert_eq!(at(0, pop), None, "together they are one");
        // These were silent once, as were bombs just after a gunshot.
        for ms in [65, 130, 195] {
            assert!(at(ms, pop).is_some_and(|l| (0.4..1.0).contains(&l)), "{ms}");
        }
        assert!(at(200, bomb).is_some());
        assert_eq!(at(900, bomb), Some(1.0));
        // Even a whole board that goes off is not too loud.
        let sum: f32 = (0..100).filter_map(|i| at(2000 + i * 5, bomb)).sum();
        assert!((4.0..7.0).contains(&sum), "{sum}");
        // Fuses are as well, and steps are not.
        assert!(at(3000, None).is_some() && at(3070, None).is_some());
        assert!(at(3000, Some(Sound::FootstepsSnow)).is_some() && at(3070, Some(Sound::FootstepsSnow)).is_none());
    }

    #[test]
    fn crackles_do_not_count_as_disconnected() {
        use cpal::ErrorKind::*;
        assert!([StreamInvalidated, DeviceNotAvailable, BackendError].iter().all(|k| is_fatal(&(*k).into())));
        assert!([Xrun, DeviceChanged, RealtimeDenied].iter().all(|k| !is_fatal(&(*k).into())));
    }
}
