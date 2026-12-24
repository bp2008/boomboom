//! Writes the songs as WAV files, and gives MP3 files what they need to go round without a gap.
//!
//! boomboom-music write FOLDER
//! boomboom-music glue IN.mp3 OUT.mp3 SAMPLES

mod glue;
mod instruments;
mod songs;
mod tape;
mod temple;
mod robots;
mod sky;
mod carnival;
mod toys;
mod valley;
mod voyages;

use instruments::RATE;
use std::{fs, io::Write, path::Path, thread};
use tape::{Heard, Loud, Mix};

fn main() {
    let words: Vec<String> = std::env::args().skip(1).collect();
    match words.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["write", folder] => write(Path::new(folder)),
        ["glue", from, to, samples] => {
            let mp3 = fs::read(from).expect("the file can be read");
            fs::write(to, glue::glue(&mp3, samples.parse().expect("a number"))).expect("the file can be written");
        }
        _ => panic!("write FOLDER, or glue IN.mp3 OUT.mp3 SAMPLES"),
    }
}

fn write(folder: &Path) {
    fs::create_dir_all(folder).expect("the folder can be made");
    thread::scope(|s| {
        for song in &songs::SONGS {
            s.spawn(move || {
                let tape = (song.write)();
                let parts = tape.balance();
                let mix = tape.finish(Loud::Average(song.loud));
                // It goes on with its own start.
                save(folder, song.name, &parts, &mix, mix.sound.len());
                if let Some((write, bars)) = song.opening {
                    let tape = write();
                    let parts = tape.balance();
                    let length = tape.samples(bars);
                    let mix = tape.finish(Loud::Like(mix.by));
                    save(folder, &format!("{}-begins", song.name), &parts, &mix, length);
                }
            });
        }
    });
}

/// The encoder of Windows forgets the last few samples. So it gets this many more, of what comes next.
const MORE: usize = 3456;

fn save(folder: &Path, name: &str, parts: &str, Mix { sound, heard, .. }: &Mix, length: usize) {
    let bytes: Vec<u8> = sound.iter().cycle().take(length + MORE).flatten().flat_map(|v| ((v * 32767.0) as i16).to_le_bytes()).collect();
    let mut file = fs::File::create(folder.join(name).with_extension("wav")).unwrap();
    let rate = RATE as u32;
    file.write_all(b"RIFF").unwrap();
    file.write_all(&(36 + bytes.len() as u32).to_le_bytes()).unwrap();
    file.write_all(b"WAVEfmt \x10\0\0\0\x01\0\x02\0").unwrap();
    file.write_all(&rate.to_le_bytes()).unwrap();
    file.write_all(&(rate * 4).to_le_bytes()).unwrap();
    file.write_all(b"\x04\0\x10\0data").unwrap();
    file.write_all(&(bytes.len() as u32).to_le_bytes()).unwrap();
    file.write_all(&bytes).unwrap();
    println!("{} {} samples, {:.0} s, {parts}{}", name, length, length as f32 / RATE, rubs(heard));
}

/// Notes a half tone apart that sound together for long, which is most often a mistake.
fn rubs(heard: &[Heard]) -> String {
    let mut out = String::new();
    for (i, a) in heard.iter().enumerate() {
        for b in &heard[i + 1..] {
            let together = a.to.min(b.to) - a.from.max(b.from);
            if together > 0.3 && matches!((a.key - b.key).abs(), 1 | 13) && a.loud.min(b.loud) > 0.04 {
                out += &format!("\n    {:.1} s: {:?} {} and {:?} {} for {together:.1} s", a.from.max(b.from), a.sound, a.key, b.sound, b.key);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_song_goes_round_and_is_neither_too_loud_nor_too_quiet() {
        thread::scope(|s| {
            for song in &songs::SONGS {
                s.spawn(move || {
                    let sound = (song.write)().finish(Loud::Average(song.loud)).sound;
                    assert!((70.0..110.0).contains(&(sound.len() as f32 / RATE)), "{}", song.name);
                    assert!(sound.iter().flatten().all(|v| v.abs() <= 0.951), "{}", song.name);
                    let loud = (sound.iter().flatten().map(|v| v * v).sum::<f32>() / (2 * sound.len()) as f32).sqrt();
                    assert!((loud - song.loud).abs() < 0.01, "{} {loud}", song.name);
                    // From the last sample to the first it is no further than between any others.
                    let step = |a: [f32; 2], b: [f32; 2]| (a[0] - b[0]).abs().max((a[1] - b[1]).abs());
                    let most = sound.windows(2).map(|w| step(w[0], w[1])).fold(0.0, f32::max);
                    assert!(step(sound[sound.len() - 1], sound[0]) <= most, "{}", song.name);
                });
            }
        });
    }

    #[test]
    fn every_instrument_is_in_tune() {
        use instruments::{Dice, Sound::*};
        for sound in [Chip(0.25), Triangle, Pad(1500.0), Strings, Organ, Flute, Pedal, MusicBox, Damped, Glass, Bones, Pizzicato, Contrabass, Pluck, Tuba, Clarinet, Theremin, Choir, Bell, Acid(2000.0)] {
            for key in [33, 45, 57, 64, 72, 81] {
                let f = tape::pitch(key);
                let x = sound.play(f, 0.7, None, &mut Dice::new(5));
                // How much there is of a pitch so many hundredths of a half tone away.
                let there = |cents: i32| {
                    let f = f * 2f32.powf(cents as f32 / 1200.0);
                    let (mut a, mut b) = (0.0, 0.0);
                    for (i, v) in x.iter().take((0.7 * RATE) as usize).enumerate() {
                        let turn = std::f32::consts::TAU * (f * i as f32 / RATE).fract();
                        let window = (std::f32::consts::PI * i as f32 / (0.7 * RATE)).sin();
                        a += (v[0] + v[1]) * turn.cos() * window;
                        b += (v[0] + v[1]) * turn.sin() * window;
                    }
                    a.hypot(b)
                };
                let best = (-60..=60).step_by(4).max_by(|a, b| there(*a).total_cmp(&there(*b))).unwrap();
                // Nobody hears less, and deep notes are too short to be measured better.
                let allowed = if key < 50 { 24 } else { 12 };
                assert!(best.abs() <= allowed, "{sound:?} {key} is off by {best}");
            }
        }
    }

    #[test]
    fn the_hunt_begins_when_the_werewolf_lands() {
        let (write, bars) = songs::SONGS.iter().find(|s| s.name == "woods-4-the-hunt").unwrap().opening.unwrap();
        // 4200 + 2400 + 900 + 550 ms, see `Werewolf` in the rules.
        assert!((write().samples(bars) as f32 / RATE - 8.05).abs() < 0.001);
    }

    /// Otherwise `tools/make-music.ps1` has to be run again.
    #[test]
    fn the_files_in_the_library_are_as_long_as_the_songs() {
        let library = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/music/library");
        let length = |name: &str| {
            let file = fs::read(library.join(name)).unwrap_or_else(|e| panic!("{name}: {e}"));
            rodio::Decoder::new(std::io::Cursor::new(file)).unwrap().count() / 2
        };
        for song in &songs::SONGS {
            assert_eq!(length(&format!("{}.mp3", song.name)), (song.write)().samples_in_all(), "{}", song.name);
            if let Some((write, bars)) = song.opening {
                assert_eq!(length(&format!("{}-begins.mp3", song.name)), write().samples(bars), "{}", song.name);
            }
        }
    }

    #[test]
    fn names_of_notes() {
        assert_eq!([tape::key("c4"), tape::key("a4"), tape::key("bb3"), tape::key("f#5")], [60, 69, 58, 78]);
        assert!((tape::pitch(69) - 440.0).abs() < 1e-3);
    }
}
