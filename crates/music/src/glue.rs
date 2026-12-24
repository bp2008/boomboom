//! An MP3 file starts and ends with a little silence that nobody wrote, so music in it stumbles whenever it
//! goes round. LAME puts a frame in front which says how much there is, and players cut it off. The encoder of
//! Windows does not, so this adds the frame.

/// How many samples too early the sound starts with the encoder of Windows, which `examples/check.rs` measured.
const EARLY: u32 = 1201;
/// What decoders add on top of it.
const DECODER: u32 = 529;
const FRAME: u32 = 1152;

/// Where the first frame starts, after what is known about the title and the like.
fn first(mp3: &[u8]) -> usize {
    let tag = if mp3.starts_with(b"ID3") { 10 + mp3[6..10].iter().fold(0, |n, b| n << 7 | *b as usize) } else { 0 };
    (tag..mp3.len()).find(|&i| mp3[i] == 0xFF && mp3[i + 1] & 0xE0 == 0xE0).expect("there is music in it")
}

/// Of MPEG 1, layer 3 with 44100 samples a second.
fn length(head: &[u8]) -> usize {
    assert!(head[0] == 0xFF && head[1] & 0xFE == 0xFA && head[2] >> 2 & 3 == 0, "not an MP3 file of the usual kind");
    let kilobits = [0, 32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320][(head[2] >> 4) as usize];
    144_000 * kilobits / 44_100 + (head[2] >> 1 & 1) as usize
}

/// The check sum LAME uses.
fn check(bytes: &[u8]) -> u16 {
    bytes.iter().fold(0, |mut sum, b| {
        sum ^= *b as u16;
        for _ in 0..8 {
            sum = if sum & 1 == 1 { sum >> 1 ^ 0xA001 } else { sum >> 1 };
        }
        sum
    })
}

/// The same file, with how much of it is music.
pub fn glue(mp3: &[u8], samples: u32) -> Vec<u8> {
    let music = &mp3[first(mp3)..];
    let (mut frames, mut at) = (0, 0);
    // One more than it takes, as some players look ahead.
    let enough = (EARLY + samples).div_ceil(FRAME) + 1;
    while frames < enough && at + 4 <= music.len() && music[at] == 0xFF {
        at += length(&music[at..]);
        frames += 1;
    }
    let end = at.min(music.len());
    let spare = (frames * FRAME).checked_sub(EARLY + samples).expect("all of it is there");
    // One frame of silence, with the same settings as the others but no check sum.
    let head = [0xFF, music[1] | 1, music[2] & !2, music[3]];
    let mut out = vec![0; length(&head)];
    out[..4].copy_from_slice(&head);
    let mut put = |at: usize, bytes: &[u8]| out[36 + at..][..bytes.len()].copy_from_slice(bytes);
    put(0, b"Info");
    put(4, &3u32.to_be_bytes());
    put(8, &(frames).to_be_bytes());
    put(12, &((end + length(&head)) as u32).to_be_bytes());
    put(16, b"LAME3.100");
    let trim = (EARLY - DECODER) << 12 | (spare + DECODER);
    assert!(spare + DECODER < 4096, "{spare} samples too many");
    put(16 + 21, &trim.to_be_bytes()[1..]);
    let sum = check(&out[..36 + 16 + 34]);
    out[36 + 16 + 34..][..2].copy_from_slice(&sum.to_be_bytes());
    out.extend_from_slice(&music[..end]);
    out
}
