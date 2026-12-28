//! Which games of others this computer was in: with what password, so that nobody has to type that again, and with whom, so
//! that they get their players back after the game was closed or has crashed.
//!
//! This has a file of its own. Several copies of the game may run at one computer, and each writes its settings as a whole, so
//! whatever another one has noted there would be gone. Here everything is read again before it is changed.

use crate::players::{Keys, Source};
use boomboom_rules::MAX_PLAYERS;
use std::{fs, path::PathBuf};

/// Of each kind. The oldest ones are forgotten.
const MOST: usize = 40;
/// Hosts keep places for half a minute, but not while they have paused the game. In seconds.
const PLACES_KEEP: u64 = 24 * 60 * 60;
/// So many copies of the game at one computer may have been in the same game.
const MOST_TOKENS: usize = 8;

/// Who plays at this computer, by slot, bots left out.
pub type People = [Option<Source>; MAX_PLAYERS];

/// One stay in a game.
#[derive(Clone, PartialEq, Debug)]
pub struct Visit {
    /// The number of the game, see [`boomboom_net::Found::host`].
    pub game: u64,
    /// Its address, or the number that the relay server has given it.
    pub place: String,
    /// What the host knows us by.
    pub token: u64,
    pub people: People,
}

#[derive(Clone, PartialEq, Debug)]
struct Password {
    game: u64,
    place: String,
    password: String,
}

/// The newest ones come first.
#[derive(Default, PartialEq, Debug)]
struct Notes {
    /// With when that was, in seconds since 1970.
    visits: Vec<(u64, Visit)>,
    passwords: Vec<Password>,
}

/// Without a file only as long as the program runs.
#[derive(Default)]
pub struct Visits {
    file: Option<PathBuf>,
    text: String,
}

fn is_same(a: (u64, &str), b: (u64, &str)) -> bool {
    a.0 == b.0 || a.1 == b.1
}

fn key(source: Source) -> Option<String> {
    Some(match source {
        Source::Keys(keys) => format!("keys{}", Keys::ALL.iter().position(|k| *k == keys)?),
        Source::Pad(n) => format!("pad{n}"),
        Source::Bot(..) => return None,
    })
}
fn source(key: &str) -> Option<Source> {
    if let Some(n) = key.strip_prefix("keys") {
        return Keys::ALL.get(n.parse::<usize>().ok()?).copied().map(Source::Keys);
    }
    key.strip_prefix("pad")?.parse().ok().filter(|n| *n < MAX_PLAYERS).map(Source::Pad)
}

impl Notes {
    fn text(&self) -> String {
        let visits = self.visits.iter().map(|(at, v)| {
            let people: Vec<String> = v.people.iter().map(|s| s.and_then(key).unwrap_or("-".into())).collect();
            format!("visit={} {} {} {at} {}\n", v.game, v.place, v.token, people.join(","))
        });
        visits.chain(self.passwords.iter().map(|p| format!("password={} {} {}\n", p.game, p.place, p.password))).collect()
    }

    fn parse(text: &str) -> Self {
        let mut notes = Notes::default();
        for (name, value) in text.lines().filter_map(|l| l.split_once('=')) {
            let visit = || {
                let [game, place, token, at, people] = value.split(' ').collect::<Vec<_>>().try_into().ok()?;
                let mut all = People::default();
                all.iter_mut().zip(people.split(',')).for_each(|(slot, key)| *slot = source(key));
                Some((at.parse().ok()?, Visit { game: game.parse().ok()?, place: place.into(), token: token.parse().ok()?, people: all }))
            };
            let password = || {
                let mut parts = value.splitn(3, ' ');
                Some(Password { game: parts.next()?.parse().ok()?, place: parts.next()?.into(), password: parts.next()?.into() })
            };
            match name {
                "visit" => notes.visits.extend(visit()),
                "password" => notes.passwords.extend(password()),
                _ => {}
            }
        }
        notes
    }
}

fn today() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |t| t.as_secs())
}

impl Visits {
    pub fn at(file: Option<PathBuf>) -> Self {
        Visits { file, text: String::new() }
    }

    fn read(&self) -> Notes {
        let text = self.file.as_ref().map(|f| fs::read_to_string(f).unwrap_or_default());
        let mut notes = Notes::parse(text.as_deref().unwrap_or(&self.text));
        let now = today();
        notes.visits.retain(|v| now.saturating_sub(v.0) < PLACES_KEEP);
        notes
    }

    fn change(&mut self, change: impl FnOnce(&mut Notes)) {
        let mut notes = self.read();
        let before = notes.text();
        change(&mut notes);
        notes.visits.truncate(MOST);
        notes.passwords.truncate(MOST);
        let text = notes.text();
        if text == before {
            return;
        }
        let Some(file) = &self.file else {
            self.text = text;
            return;
        };
        // To one side first, where no other copy of the game writes.
        let new = file.with_extension(format!("{}.new", std::process::id()));
        let folder = file.parent().map_or(Ok(()), fs::create_dir_all);
        if let Err(e) = folder.and_then(|()| fs::write(&new, text)).and_then(|()| fs::rename(&new, file)) {
            bevy::log::warn!("Could not save {}: {e}", file.display());
        }
    }

    /// Somebody from here is in this game now, or somebody else than before.
    pub fn note(&mut self, visit: &Visit) {
        self.change(|n| {
            n.visits.retain(|v| v.1.token != visit.token);
            n.visits.insert(0, (today(), visit.clone()));
        });
    }
    /// They have left, or the host does not keep their place.
    pub fn forget(&mut self, token: u64) {
        self.change(|n| n.visits.retain(|v| v.1.token != token));
    }
    /// What the host of this game may still know us by. Only it can tell which of them are not in the game any more.
    pub fn tokens(&self, game: u64, place: &str) -> Vec<u64> {
        let visits = self.read().visits.into_iter().map(|v| v.1);
        visits.filter(|v| is_same((v.game, &v.place), (game, place))).map(|v| v.token).take(MOST_TOKENS).collect()
    }
    /// Who was in this game last.
    pub fn people(&self, game: u64, place: &str) -> Option<People> {
        self.read().visits.into_iter().map(|v| v.1).find(|v| is_same((v.game, &v.place), (game, place))).map(|v| v.people)
    }

    pub fn password(&self, game: u64, place: &str) -> Option<String> {
        let passwords = self.read().passwords;
        // Another game may have the same address now.
        let find = |is: &dyn Fn(&Password) -> bool| passwords.iter().find(|p| is(p)).map(|p| p.password.clone());
        find(&|p| p.game == game).or_else(|| find(&|p| p.place == place))
    }
    pub fn note_password(&mut self, game: u64, place: &str, password: &str) {
        let new = Password { game, place: place.into(), password: password.into() };
        self.change(|n| {
            if n.passwords.first() != Some(&new) {
                n.passwords.retain(|p| !is_same((p.game, &p.place), (game, place)));
                n.passwords.insert(0, new);
            }
        });
    }
    /// It was wrong.
    pub fn forget_password(&mut self, game: u64, place: &str) {
        self.change(|n| n.passwords.retain(|p| !is_same((p.game, &p.place), (game, place))));
    }
}

/// A file for a test, which is gone again when this is.
#[cfg(test)]
pub struct TestFile(pub PathBuf);

#[cfg(test)]
impl TestFile {
    pub fn new(name: &str) -> Self {
        TestFile(std::env::temp_dir().join(format!("boomboom-visits-{}-{name}.txt", std::process::id())))
    }
}

#[cfg(test)]
impl Drop for TestFile {
    fn drop(&mut self) {
        _ = fs::remove_file(&self.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn visit(game: u64, place: &str, token: u64) -> Visit {
        let mut people = People::default();
        (people[0], people[2]) = (Some(Source::Keys(Keys::Ijkl)), Some(Source::Pad(1)));
        Visit { game, place: place.into(), token, people }
    }

    #[test]
    fn copies_of_the_game_keep_what_the_others_noted() {
        let file = TestFile::new("copies");
        let open = || Visits::at(Some(file.0.clone()));
        let (mut a, mut b) = (open(), open());
        a.note(&visit(5, "192.168.1.5:26260", 100));
        b.note(&visit(5, "10.0.0.5:26260", 200));
        b.note_password(5, "10.0.0.5:26260", "tiger 4 = 2");
        a.note_password(6, "relay:77", "lion");
        // Whichever way the game is found, and by a new copy.
        let mut c = open();
        assert_eq!(c.tokens(5, "somewhere:1"), [200, 100]);
        assert_eq!(c.tokens(0, "192.168.1.5:26260"), [100]);
        assert!(c.tokens(8, "relay:8").is_empty());
        assert_eq!(c.people(5, "").unwrap(), visit(0, "", 0).people);
        assert_eq!((c.password(5, "").as_deref(), c.password(1, "relay:77").as_deref(), c.password(1, "")), (Some("tiger 4 = 2"), Some("lion"), None));
        c.forget(200);
        c.forget_password(1, "relay:77");
        assert_eq!((a.tokens(5, ""), a.password(6, "")), (vec![100], None));
        a.note_password(5, "10.0.0.5:26260", "tiger 5");
        assert_eq!((b.password(5, "").as_deref(), b.read().passwords.len()), (Some("tiger 5"), 1));
        // Whatever else is in the file does no harm.
        assert_eq!(Notes::parse("visit=1 2\npassword=\nvisit=\nnonsense\npassword=x y z\n"), Notes::default());
    }
}
