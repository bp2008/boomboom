//! Listens to songs the way the game does: how long and loud they are, and what is in them.
//! With a WAV file as well, how far apart both are.
use rodio::{Decoder, Source};
use std::{fs, io::Cursor};

fn load(path: &str) -> Vec<f32> {
    Decoder::new(Cursor::new(fs::read(path).unwrap())).unwrap().collect()
}

fn main() {
    let files: Vec<String> = std::env::args().skip(1).collect();
    if let [mp3, wav] = &files[..] && mp3.ends_with(".mp3") && wav.ends_with(".wav") {
        let (a, b) = (load(mp3), load(wav));
        // Left only.
        let left = |x: &[f32]| x.iter().step_by(2).copied().collect::<Vec<_>>();
        let (a, mut b) = (left(&a), left(&b));
        // See `MORE` in main.rs.
        b.truncate(b.len() - 2304);
        let part = &b[200_000..220_000];
        let best = (-4000i32..4000).map(|d| {
            let from = (200_000 + d) as usize;
            (a[from..].iter().zip(part).map(|(x, y)| (x - y) * (x - y)).sum::<f32>(), d)
        }).min_by(|x, y| x.0.total_cmp(&y.0)).unwrap();
        println!("{mp3}: {} samples, the original has {}; late by {}, difference {:.5}", a.len(), b.len(), best.1, (best.0 / 20_000.0).sqrt());
        // Around the seam, twice.
        let looped: Vec<f32> = Decoder::new_looped(Cursor::new(fs::read(mp3).unwrap())).unwrap().take(b.len() * 4 + 40_000).collect();
        let looped = left(&looped);
        for turn in 1..=2 {
            let seam = turn * b.len();
            if seam + 3000 < looped.len() {
                let off: f32 = (0..6000).map(|i| (looped[seam - 3000 + i] - b[(b.len() - 3000 + i) % b.len()]).powi(2)).sum();
                println!("    difference around seam {turn}: {:.5}", (off / 6000.0).sqrt());
            }
        }
        return;
    }
    for path in files {
        let song = Decoder::new(Cursor::new(fs::read(&path).unwrap())).unwrap();
        let (rate, channels) = (song.sample_rate().get() as f32, song.channels().get() as usize);
        let x: Vec<f32> = song.collect();
        let mono: Vec<f32> = x.chunks(channels).map(|c| c.iter().sum::<f32>() / channels as f32).collect();
        let rms = |x: &[f32]| (x.iter().map(|v| v * v).sum::<f32>() / x.len().max(1) as f32).sqrt();
        let peak = x.iter().fold(0.0f32, |a, v| a.max(v.abs()));
        // Shares of the loudness below 150, 600, 2500 and 8000 Hz, and above.
        let mut bands = [0.0f32; 5];
        let mut rest = mono.clone();
        for (band, cut) in bands.iter_mut().zip([150.0, 600.0, 2500.0, 8000.0, 0.0]) {
            let k = 1.0 - (-std::f32::consts::TAU * cut / rate).exp();
            let (mut a, mut b) = (0.0, 0.0);
            let low: Vec<f32> = rest.iter().map(|v| { a += (v - a) * k; b += (a - b) * k; if cut > 0.0 { b } else { *v } }).collect();
            *band = rms(&low);
            rest.iter_mut().zip(&low).for_each(|(v, l)| *v -= l);
        }
        let parts: Vec<String> = (0..16).map(|i| format!("{:2.0}", 100.0 * rms(&mono[i * mono.len() / 16..(i + 1) * mono.len() / 16]))).collect();
        let name = path.rsplit(['/', '\\']).next().unwrap();
        println!("{name:46.46} {:5.1} s  rms {:.3}  peak {peak:.2}  bands {}  over time {}", mono.len() as f32 / rate, rms(&x),
            bands.map(|b| format!("{:3.0}", b * 1000.0)).join(" "), parts.join(" "));
    }
}
