//! Making recordings, a piece at a time.

use crate::{
    End, Inputs, Meta, Replay, Summary,
    coder::Encoder,
    fields::{FORMAT, MAGIC, NO_MARK, META, STEPS, SUMMARY, write_meta, write_part, write_steps, write_summary},
    stream::{Change, Stream, expected},
};
use boomboom_rules::World;
use std::{
    fs::{self, File, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
    sync::mpsc::{Receiver, Sender, channel},
    thread::JoinHandle,
    time::Duration,
};

pub const EXTENSION: &str = "bbreplay";
/// While it is being made.
const PART: &str = "bbpart";

/// Collects what everybody does, and has a thread of its own write it to a file, so that slow disks
/// do not hold up the game.
pub struct Recorder {
    path: PathBuf,
    /// Started with the first piece, so that rounds nobody plays leave nothing behind.
    writer: Option<Writer>,
    head: Vec<u8>,
    stream: Stream,
    last: Inputs,
    /// Steps since the last piece, and what was new in them.
    count: u32,
    changes: Vec<(u32, Change)>,
}

struct Writer {
    jobs: Sender<Job>,
    thread: JoinHandle<io::Result<PathBuf>>,
}

enum Job {
    Write(Vec<u8>),
    /// The last piece.
    Finish(Vec<u8>),
    /// Answer when everything before this is done.
    Tell(Sender<()>),
}

/// A recording that is being completed.
pub struct Finishing(JoinHandle<io::Result<PathBuf>>);

impl Finishing {
    pub fn is_done(&self) -> bool {
        self.0.is_finished()
    }
    /// Where the recording is.
    pub fn wait(self) -> io::Result<PathBuf> {
        self.0.join().unwrap_or_else(|_| Err(io::Error::other("the thread that writes has crashed")))
    }
}

fn with(path: &Path, extension: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(".");
    name.push(extension);
    name.into()
}

impl Recorder {
    /// `path` without an extension. Nothing is written yet.
    pub fn new(path: PathBuf, meta: &Meta) -> Self {
        let mut head = MAGIC.to_vec();
        head.push(FORMAT);
        write_part(&mut head, META, &write_meta(meta));
        Recorder { path, writer: None, head, stream: Stream::new(meta.config.players), last: Inputs::default(), count: 0, changes: vec![] }
    }

    /// To be called for every step of the round, with what it was played with.
    pub fn step(&mut self, inputs: &Inputs) {
        if *inputs != expected(&self.last) {
            self.changes.push((self.count, Change::Inputs(*inputs)));
        }
        self.last = *inputs;
        self.count += 1;
    }

    /// From the next step on.
    pub fn set_smooth(&mut self, smooth: bool) {
        self.changes.push((self.count, Change::Smooth(smooth)));
    }

    /// Writes what is new. `checksum` is that of the round after the last step, if it is at hand.
    pub fn save(&mut self, checksum: Option<u64>) {
        if self.count > 0 {
            let mut out = std::mem::take(&mut self.head);
            self.add_steps(&mut out, checksum);
            self.send(Job::Write(out));
        }
    }

    /// Writes what is new and waits until that is done, but not for longer than this.
    pub fn save_now(&mut self, longest: Duration) {
        self.save(None);
        if self.writer.is_some() {
            let (tell, done) = channel();
            self.send(Job::Tell(tell));
            _ = done.recv_timeout(longest);
        }
    }

    fn add_steps(&mut self, out: &mut Vec<u8>, checksum: Option<u64>) {
        let mut encoder = Encoder::default();
        // A change that waits for a step to come stays for the next piece.
        let ready = self.changes.partition_point(|c| c.0 < self.count);
        self.stream.code(&mut encoder, self.count, &self.changes[..ready], |_, _| {});
        self.changes.drain(..ready);
        self.changes.iter_mut().for_each(|c| c.0 = 0);
        write_part(out, STEPS, &write_steps(self.count, checksum.unwrap_or(NO_MARK), &encoder.finish()));
        self.count = 0;
    }

    fn send(&mut self, job: Job) {
        let writer = self.writer.get_or_insert_with(|| {
            let (jobs, list) = channel();
            let path = self.path.clone();
            Writer { jobs, thread: std::thread::spawn(move || write(&path, list)) }
        });
        // If the thread is gone, that shows at the end.
        _ = writer.jobs.send(job);
    }

    /// Writes the rest. Nothing comes of it if nothing was played.
    pub fn finish(mut self, summary: &Summary) -> Option<Finishing> {
        let mut out = std::mem::take(&mut self.head);
        if self.count > 0 {
            self.add_steps(&mut out, Some(summary.checksum));
        } else if self.writer.is_none() {
            return None;
        }
        write_part(&mut out, SUMMARY, &write_summary(summary));
        self.send(Job::Finish(out));
        self.writer.map(|w| Finishing(w.thread))
    }
}

/// If there already is one of that name, because two copies of the game run or the clock was changed,
/// it gets a number. Also returns the name that was free.
fn create(path: &Path) -> io::Result<(File, PathBuf)> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    let mut free = path.to_path_buf();
    for number in 2.. {
        if !with(&free, EXTENSION).exists() {
            match OpenOptions::new().write(true).create_new(true).open(with(&free, PART)) {
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists && number < 100 => {}
                Err(e) => return Err(e),
                Ok(file) => {
                    // Tells other copies of the game that somebody is still working on it.
                    _ = file.try_lock();
                    return Ok((file, free));
                }
            }
        }
        free = with(path, &format!("{number}"));
    }
    unreachable!()
}

fn write(path: &Path, jobs: Receiver<Job>) -> io::Result<PathBuf> {
    let (mut file, path) = match create(path) {
        Ok((file, path)) => (Ok(file), path),
        Err(e) => (Err(e), path.to_path_buf()),
    };
    let part = with(&path, PART);
    let mut is_whole = false;
    for job in jobs {
        match (job, &mut file) {
            (Job::Tell(done), _) => _ = done.send(()),
            // There is no use in going on after something is missing.
            (Job::Write(_) | Job::Finish(_), Err(_)) => {}
            (Job::Write(bytes), Ok(f)) => {
                if let Err(e) = f.write_all(&bytes) {
                    file = Err(e);
                }
            }
            (Job::Finish(bytes), Ok(f)) => {
                f.write_all(&bytes)?;
                f.sync_data()?;
                is_whole = true;
            }
        }
    }
    drop(file?);
    if !is_whole {
        return Ok(part); // for "recover"
    }
    let whole = with(&path, EXTENSION);
    fs::rename(part, &whole)?;
    Ok(whole)
}

/// Finishes recordings that a crash or a power cut has left behind. `rules` is the version of the
/// rules this program has. Returns how many there were.
pub fn recover(folder: &Path, rules: u64) -> io::Result<usize> {
    let mut count = 0;
    let mut folders = vec![folder.to_path_buf()];
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(folder)?.flatten() {
            let path = entry.path();
            if entry.file_type().is_ok_and(|t| t.is_dir()) {
                folders.push(path);
            } else if path.extension().is_some_and(|e| e == PART) && recover_one(&path, rules).is_ok_and(|done| done) {
                count += 1;
            }
        }
    }
    Ok(count)
}

fn recover_one(path: &Path, rules: u64) -> io::Result<bool> {
    let mut file = OpenOptions::new().read(true).write(true).open(path)?;
    if file.try_lock().is_err() {
        return Ok(false); // still being made
    }
    let mut bytes = vec![];
    io::Read::read_to_end(&mut file, &mut bytes)?;
    let Ok(replay) = Replay::parse(&bytes) else {
        // Not even the start is there.
        drop(file);
        fs::rename(path, path.with_extension("damaged"))?;
        return Ok(false);
    };
    if replay.info.summary.is_none() {
        let known = (replay.info.meta.rules == rules).then(|| replay.check().ok()).flatten();
        let summary = known.map_or_else(|| Summary { steps: replay.steps, end: End::Crashed, ..Default::default() }, |world: World| Summary::of(&world, End::Crashed));
        let mut out = vec![];
        write_part(&mut out, SUMMARY, &write_summary(&summary));
        file.set_len(replay.good as u64)?;
        io::Seek::seek(&mut file, io::SeekFrom::End(0))?;
        file.write_all(&out)?;
        file.sync_data()?;
    }
    drop(file);
    fs::rename(path, path.with_extension(EXTENSION))?;
    Ok(true)
}
