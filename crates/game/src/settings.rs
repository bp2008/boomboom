//! Scores and options, kept in a small text file in the user's own settings folder.

use crate::conditions::{Hour, Kind, Pool, Weather};
use bevy::prelude::*;
use boomboom_net::{Names, PlayerName};
use boomboom_rules::{Experiment, Experiments, Level, Loot, MAX_PLAYERS, Rates, Standing, most_players};
use std::{env, fs, path::PathBuf};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Display {
    Window,
    /// A window without a frame that covers the whole screen.
    #[default]
    FullscreenWindow,
    Fullscreen,
}

impl Display {
    pub const ALL: [Display; 3] = [Display::Window, Display::FullscreenWindow, Display::Fullscreen];
    pub fn name(self) -> &'static str {
        ["Window", "Fullscreen Window", "Fullscreen"][self as usize]
    }
    fn key(self) -> &'static str {
        ["window", "fullscreen_window", "fullscreen"][self as usize]
    }
}

/// Of the 3D look.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Quality {
    Low,
    #[default]
    High,
}

/// Whether levels where everybody is on the same side can be chosen, and the others.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum CoopLevels {
    #[default]
    Shown,
    Hidden,
    Only,
}

impl CoopLevels {
    pub const ALL: [CoopLevels; 3] = [CoopLevels::Shown, CoopLevels::Hidden, CoopLevels::Only];
    pub fn name(self) -> &'static str {
        ["Shown", "Hidden", "Nothing Else"][self as usize]
    }
    fn key(self) -> &'static str {
        ["shown", "hidden", "only"][self as usize]
    }
    pub fn has(self, level: Level) -> bool {
        match self {
            CoopLevels::Shown => true,
            CoopLevels::Hidden => !level.is_coop(),
            CoopLevels::Only => level.is_coop(),
        }
    }
}

/// Board sizes to choose from. Any other can be typed in.
pub const GRIDS: [(&str, i32, i32); 5] =
    [("Small", 13, 7), ("Classic", 21, 11), ("Wide", 27, 11), ("Large", 25, 13), ("Huge", 35, 19)];
pub const SIDES: std::ops::RangeInclusive<i32> = 5..=99;

#[derive(Resource, Clone, PartialEq, Debug)]
pub struct Settings {
    pub scores: Scores,
    /// Index into [`Level::ALL`], or `None` for a random one each round. What was chosen last.
    pub level: Option<usize>,
    /// Play the levels one after the other instead, of those that "Random" may pick.
    pub sequential: bool,
    /// Where that goes on. Not the level itself, as that may have been left out by now.
    pub next_level: usize,
    pub coop_levels: CoopLevels,
    /// `None` for a random one each round, too.
    pub hour: Option<Hour>,
    pub weather: Option<Weather>,
    /// What random ones are picked from.
    pub pool: Pool,
    /// Ideas that are part of the game for now. See experiment.rs.
    pub experiments: Experiments,
    /// How often everything comes out of blocks.
    pub rates: Rates,
    pub veteran: bool,
    /// Glide between tiles instead of jumping.
    pub smooth: bool,
    /// 0 to 100. How far to shrink the picture for televisions that cut off the edges.
    pub overscan: u32,
    pub show_scores: bool,
    /// Whether everybody here sees what they hold, below their health.
    pub show_items: bool,
    /// Whether a message names what they pick up.
    pub show_pickups: bool,
    /// Boxes around everything that nothing can break.
    pub show_outlines: bool,
    /// The 3D look instead of the classic one.
    pub scene: bool,
    pub quality: Quality,
    /// Brighter highlights in the 3D look, on displays that can show them.
    pub hdr: bool,
    /// The board, in tiles.
    pub width: i32,
    pub height: i32,
    pub display: Display,
    /// Size of the window when it is one.
    pub window: (u32, u32),
    /// The host that was typed in last.
    pub address: String,
    /// The relay servers that somebody has added, and which one is used. If empty, that is [`SERVER`].
    pub relays: Vec<String>,
    pub server: String,
    /// Whether games of others were last looked for on the internet.
    pub is_online_tab: bool,
    /// Whether games hosted here take a password, and which one. It is kept even if they do not.
    pub is_locked: bool,
    pub password: String,
    /// The network adapters that others can't join through.
    pub adapters_off: Vec<String>,
    /// Names belong to the player slots, instead of what somebody plays with.
    pub names_by_slot: bool,
    /// Who was in each slot last.
    pub slot_names: Names,
}

/// In the file, instead of a time of day or weather.
const RANDOM: &str = "random";

/// The usual relay server. The game only ever calls it that, and never shows where it is.
pub const SERVER: &str = "bbrelay.bp2008.org";
pub const DEFAULT_RELAY: &str = "Default Relay Server";
/// More of their own don't fit on the screen.
pub const MOST_RELAYS: usize = 5;

impl Default for Settings {
    fn default() -> Self {
        Settings {
            scores: default(),
            level: None,
            sequential: false,
            next_level: 0,
            coop_levels: default(),
            hour: Some(default()),
            weather: Some(default()),
            pool: default(),
            experiments: default(),
            rates: default(),
            veteran: false,
            smooth: true,
            overscan: 0,
            show_scores: true,
            show_items: true,
            show_pickups: true,
            show_outlines: false,
            scene: true,
            quality: default(),
            hdr: true,
            width: 21,
            height: 11,
            display: default(),
            window: (1280, 720),
            address: String::new(),
            relays: vec![],
            server: String::new(),
            is_online_tab: false,
            is_locked: false,
            password: String::new(),
            adapters_off: vec![],
            names_by_slot: false,
            slot_names: default(),
        }
    }
}

/// The rounds of somebody with a name, in whatever slot they were.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Record {
    pub name: PlayerName,
    pub wins: u32,
    pub losses: u32,
    pub tied: u32,
    /// Has played at this computer.
    pub is_local: bool,
}

/// More names than this are not kept. Those who have not played for the longest time go first.
const MOST_NAMES: usize = 200;

/// How rounds went. As a resource, those since the game was started.
#[derive(Resource, Default, Clone, PartialEq, Debug)]
pub struct Scores {
    /// Everybody with a name. Who played last comes first.
    pub named: Vec<Record>,
    /// By slot, of those without a name.
    pub wins: [u32; MAX_PLAYERS],
    pub losses: [u32; MAX_PLAYERS],
    pub tied: [u32; MAX_PLAYERS],
    /// Rounds that nobody won.
    pub ties: u32,
}

impl Scores {
    /// `results` has the slots of those who played, `names` is by slot, and `is_local` whether somebody is here.
    /// With `only_named`, slots without a name do not count.
    pub fn count(&mut self, results: &[(usize, Standing)], names: &Names, is_local: &[bool; MAX_PLAYERS], only_named: bool) {
        for (slot, standing) in results.iter().copied() {
            let name = names[slot];
            let [wins, losses, tied] = if !name.is_empty() {
                let r = self.meet(name, is_local[slot]);
                [&mut r.wins, &mut r.losses, &mut r.tied]
            } else if !only_named {
                [&mut self.wins[slot], &mut self.losses[slot], &mut self.tied[slot]]
            } else {
                continue;
            };
            *match standing {
                Standing::Won => wins,
                Standing::Tied => tied,
                Standing::Lost => losses,
            } += 1;
        }
        self.ties += (results.iter().all(|r| r.1 != Standing::Won) && !only_named) as u32;
    }

    /// The record of this name, which comes first from now on.
    pub fn meet(&mut self, name: PlayerName, is_local: bool) -> &mut Record {
        let mut record = match self.named.iter().position(|r| r.name.is_same(&name)) {
            Some(i) => self.named.remove(i),
            None => Record::default(),
        };
        // As it was written last.
        (record.name, record.is_local) = (name, record.is_local || is_local);
        self.named.insert(0, record);
        self.named.truncate(MOST_NAMES);
        &mut self.named[0]
    }

    pub fn wins_of(&self, slot: usize, name: &PlayerName) -> u32 {
        if name.is_empty() {
            return self.wins[slot];
        }
        self.named.iter().find(|r| r.name.is_same(name)).map_or(0, |r| r.wins)
    }
}

fn folder() -> Option<PathBuf> {
    let var = |name| env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from);
    let base = if cfg!(windows) {
        var("APPDATA")
    } else if cfg!(target_os = "macos") {
        var("HOME").map(|h| h.join("Library/Application Support"))
    } else {
        var("XDG_CONFIG_HOME").or_else(|| var("HOME").map(|h| h.join(".config")))
    };
    base.map(|b| b.join("BoomBoom"))
}

/// Where logs and replays go. Tests have their own place.
pub fn data_folder() -> Option<PathBuf> {
    if cfg!(any(test, feature = "capture")) { Some(PathBuf::from("target/test-data")) } else { folder() }
}

/// Boards have odd sides, or the barriers would not line up.
pub fn side(n: i32) -> i32 {
    n.clamp(*SIDES.start(), *SIDES.end()) | 1
}

impl Settings {
    /// Whether nothing has been saved yet.
    #[cfg_attr(feature = "capture", allow(dead_code))]
    pub fn is_first_start() -> bool {
        !folder().is_some_and(|f| f.join("settings.txt").exists())
    }

    pub fn load() -> Self {
        if let Some(text) = folder().and_then(|f| fs::read_to_string(f.join("settings.txt")).ok()) {
            return Self::parse(&text);
        }
        // First start: take over the scores of the Java version if its file is at hand.
        let beside = env::current_exe().ok().and_then(|exe| Some(exe.parent()?.to_path_buf()));
        let places = [env::current_dir().ok(), beside];
        let old = places.into_iter().flatten().find_map(|f| Self::parse_java(&fs::read_to_string(f.join("settings.txt")).ok()?));
        old.unwrap_or_default()
    }

    pub fn save(&self) {
        if cfg!(any(test, feature = "capture")) {
            return; // tests must not touch anybody's scores
        }
        let Some(folder) = folder() else { return };
        // Written to one side first, so that a crash cannot leave half a file behind.
        let (new, file) = (folder.join("settings.new"), folder.join("settings.txt"));
        let saved = fs::create_dir_all(&folder).and_then(|()| fs::write(&new, self.text())).and_then(|()| fs::rename(&new, &file));
        if let Err(e) = saved {
            warn!("Could not save {}: {e}", file.display());
        }
    }

    fn text(&self) -> String {
        let level = self.level.map_or(-1, |l| l as i32);
        let mut text = format!(
            "ties={}\nlevel={level}\nveteran={}\nsmooth_movement={}\noverscan={}\nshow_scores={}\nshow_held_items={}\nshow_item_names={}\nshow_outlines={}\nboard_width={}\nboard_height={}\n\
             display={}\nscene={}\nhigh_quality={}\nhdr={}\nwindow_width={}\nwindow_height={}\njoin_address={}\nonline_server={}\n",
            self.scores.ties,
            self.veteran,
            self.smooth,
            self.overscan,
            self.show_scores,
            self.show_items,
            self.show_pickups,
            self.show_outlines,
            self.width,
            self.height,
            self.display.key(),
            self.scene,
            self.quality == Quality::High,
            self.hdr,
            self.window.0,
            self.window.1,
            self.address,
            self.server
        );
        text += &format!("relay_servers={}\nlook_online={}\nhost_with_password={}\nhost_password={}\n", self.relays.join(" "), self.is_online_tab, self.is_locked, self.password);
        text += &format!("network_adapters_off={}\n", self.adapters_off.join(" "));
        text += &format!("time_of_day={}\nweather={}\nnever_random={}\n", self.hour.map_or(RANDOM, Hour::key), self.weather.map_or(RANDOM, Weather::key), self.pool.text());
        text += &format!("sequential_levels={}\nnext_level={}\ncoop_levels={}\n", self.sequential, self.next_level, self.coop_levels.key());
        let on = Experiment::ALL.into_iter().filter(|e| self.experiments.has(*e)).map(Experiment::key).collect::<Vec<_>>();
        text += &format!("experiments={}\n", on.join(" "));
        let rates = self.rates.changes().map(|(what, rate)| format!("{}:{rate}", what.key())).collect::<Vec<_>>();
        text += &format!("item_rates={}\n", rates.join(" "));
        let s = &self.scores;
        for i in 0..MAX_PLAYERS {
            text += &format!("wins_{n}={}\nlosses_{n}={}\nties_{n}={}\n", s.wins[i], s.losses[i], s.tied[i], n = i + 1);
        }
        // Who has not finished a round yet may only have made a typing mistake.
        for r in s.named.iter().filter(|r| r.wins + r.losses + r.tied > 0) {
            text += &format!("player={} {} {} {} {}\n", r.wins, r.losses, r.tied, if r.is_local { "here" } else { "elsewhere" }, r.name);
        }
        text += &format!("names_by_player_number={}\n", self.names_by_slot);
        for (i, name) in self.slot_names.iter().enumerate() {
            text += &format!("player_name_{}={name}\n", i + 1);
        }
        text
    }

    /// Anything missing or unreadable keeps its default.
    fn parse(text: &str) -> Self {
        fn read<T: std::str::FromStr>(value: &str, into: &mut T) {
            if let Ok(v) = value.trim().parse() {
                *into = v;
            }
        }
        let mut s = Settings::default();
        let mut level = -1i32;
        let mut high = true;
        for (key, value) in text.lines().filter_map(|l| l.split_once('=')) {
            let key = key.trim();
            for (prefix, list) in [("wins_", &mut s.scores.wins), ("losses_", &mut s.scores.losses), ("ties_", &mut s.scores.tied)] {
                let n: Option<usize> = key.strip_prefix(prefix).and_then(|n| n.parse().ok());
                if let Some(count) = n.and_then(|n| list.get_mut(n.checked_sub(1)?)) {
                    read(value, count);
                }
            }
            if let Some(name) = key.strip_prefix("player_name_").and_then(|n| s.slot_names.get_mut(n.parse::<usize>().ok()?.checked_sub(1)?)) {
                *name = PlayerName::new(value);
            }
            match key {
                "ties" => read(value, &mut s.scores.ties),
                "level" => read(value, &mut level),
                "sequential_levels" => read(value, &mut s.sequential),
                "next_level" => read(value, &mut s.next_level),
                "coop_levels" => s.coop_levels = CoopLevels::ALL.into_iter().find(|c| c.key() == value.trim()).unwrap_or_default(),
                "time_of_day" => s.hour = Some(value.trim()).filter(|v| *v != RANDOM).map(|v| Hour::ALL.into_iter().find(|h| h.key() == v).unwrap_or_default()),
                "weather" => s.weather = Some(value.trim()).filter(|v| *v != RANDOM).map(|v| Weather::ALL.into_iter().find(|w| w.key() == v).unwrap_or_default()),
                "never_random" => s.pool = Pool::parse(value),
                "experiments" => s.experiments = Experiment::ALL.into_iter().filter(|e| value.split_whitespace().any(|w| w == e.key())).fold(Experiments::NONE, Experiments::with),
                "item_rates" => {
                    for (name, rate) in value.split_whitespace().filter_map(|w| w.split_once(':')) {
                        if let (Some(what), Ok(rate)) = (Loot::ALL.into_iter().find(|l| l.key() == name), rate.parse()) {
                            s.rates.set(what, rate);
                        }
                    }
                }
                "veteran" => read(value, &mut s.veteran),
                "smooth_movement" => read(value, &mut s.smooth),
                "overscan" => read(value, &mut s.overscan),
                "show_scores" => read(value, &mut s.show_scores),
                "show_held_items" => read(value, &mut s.show_items),
                "show_item_names" => read(value, &mut s.show_pickups),
                "show_outlines" => read(value, &mut s.show_outlines),
                "scene" => read(value, &mut s.scene),
                "high_quality" => read(value, &mut high),
                "hdr" => read(value, &mut s.hdr),
                "board_width" => read(value, &mut s.width),
                "board_height" => read(value, &mut s.height),
                "display" => s.display = Display::ALL.into_iter().find(|d| d.key() == value.trim()).unwrap_or_default(),
                "join_address" => s.address = value.trim().into(),
                "online_server" => s.server = value.trim().into(),
                "relay_servers" => s.relays = value.split_whitespace().map(String::from).collect(),
                "look_online" => read(value, &mut s.is_online_tab),
                "host_with_password" => read(value, &mut s.is_locked),
                "host_password" => s.password = value.trim().into(),
                "network_adapters_off" => s.adapters_off = value.split_whitespace().map(String::from).collect(),
                "window_width" => read(value, &mut s.window.0),
                "window_height" => read(value, &mut s.window.1),
                "player" => {
                    let mut parts = value.trim_start().splitn(5, ' ');
                    let mut part = || parts.next().unwrap_or_default();
                    let mut r = Record::default();
                    [&mut r.wins, &mut r.losses, &mut r.tied].into_iter().for_each(|n| read(part(), n));
                    (r.is_local, r.name) = (part() == "here", PlayerName::new(part()));
                    if !r.name.is_empty() && s.scores.named.len() < MOST_NAMES && s.scores.named.iter().all(|o| !o.name.is_same(&r.name)) {
                        s.scores.named.push(r);
                    }
                }
                "names_by_player_number" => read(value, &mut s.names_by_slot),
                _ => {}
            }
        }
        if !s.server.is_empty() && !s.relays.contains(&s.server) {
            // Earlier versions knew only one.
            s.relays.insert(0, s.server.clone());
        }
        s.relays.truncate(MOST_RELAYS);
        s.level = usize::try_from(level).ok().filter(|l| *l < Level::ALL.len());
        s.next_level %= Level::ALL.len();
        s.quality = if high { Quality::High } else { Quality::Low };
        s.overscan = s.overscan.min(100);
        (s.width, s.height) = (side(s.width), side(s.height));
        s.window = (s.window.0.clamp(320, 16_384), s.window.1.clamp(180, 16_384));
        s
    }

    /// The Java version's file is a bare list of numbers.
    fn parse_java(text: &str) -> Option<Self> {
        let n: Vec<i32> = text.lines().map(|l| l.trim().parse().ok()).collect::<Option<_>>()?;
        if n.len() < 9 {
            return None;
        }
        let count = |i: usize| n[i].max(0) as u32;
        Some(Settings {
            scores: Scores { wins: std::array::from_fn(|i| if i < 4 { count(i) } else { 0 }), ties: count(4), ..default() },
            level: usize::try_from(n[5]).ok().filter(|l| *l < Level::ALL.len()),
            veteran: n[6] == 1,
            overscan: count(7).min(100),
            show_scores: n[8] == 1,
            width: side(*n.get(9).unwrap_or(&21)),
            height: side(*n.get(10).unwrap_or(&11)),
            ..default()
        })
    }

    /// The level that is next, when they are played one after the other.
    pub fn next_in_sequence(&self) -> usize {
        let from = |i| (self.next_level + i) % Level::ALL.len();
        let pool = self.levels_to_pick();
        (0..Level::ALL.len()).map(from).find(|l| pool.has(Kind::Level, *l)).unwrap_or(0)
    }
    /// What "Random" and "Sequential" pick from.
    pub fn levels_to_pick(&self) -> Pool {
        self.pool.of_levels(|l| self.coop_levels.has(l))
    }
    /// What was chosen last, unless it cannot be chosen any more.
    pub fn chosen_level(&self) -> Option<usize> {
        self.level.filter(|l| self.coop_levels.has(Level::ALL[*l]))
    }
    /// Goes on to the one after it.
    pub fn advance_sequence(&mut self) {
        self.next_level = (self.next_in_sequence() + 1) % Level::ALL.len();
    }
    /// The level of the next round, or `None` for a random one.
    pub fn level_to_play(&self) -> Option<usize> {
        if self.sequential { Some(self.next_in_sequence()) } else { self.chosen_level() }
    }

    /// The address of the relay server that is used. Not for the screen, see [`Settings::relay_name`].
    pub fn relay(&self) -> &str {
        if self.server.is_empty() { SERVER } else { &self.server }
    }
    pub fn relay_name(&self) -> &str {
        if self.server.is_empty() { DEFAULT_RELAY } else { &self.server }
    }
    /// The addresses of all that can be chosen, the usual one first.
    pub fn all_relays(&self) -> impl Iterator<Item = &str> + Clone {
        std::iter::once(SERVER).chain(self.relays.iter().map(String::as_str))
    }
    /// What others need to get into games hosted here.
    pub fn host_password(&self) -> Option<String> {
        Some(self.password.trim().to_string()).filter(|p| self.is_locked && !p.is_empty())
    }

    /// The size of the board, made wide enough for this many players.
    pub fn board(&self, players: usize) -> (i32, i32) {
        let mut width = self.width;
        while most_players(width, self.height) < players {
            width += 2;
        }
        (width, self.height)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn survives_saving_and_loading() {
        let mut rates = Rates::default();
        [Loot::Egg, Loot::ALL[0], Loot::ALL[7]].into_iter().for_each(|l| rates.set(l, 0));
        let s = Settings {
            scores: Scores { wins: [1, 2, 3, 4, 5, 6, 7, 8], losses: [9; 8], tied: [0, 1, 2, 3, 4, 5, 6, 7], ties: 5, named: vec![
                Record { name: PlayerName::new("Zoë = 1 # 2"), wins: 4, losses: 5, tied: 6, is_local: true },
                Record { name: PlayerName::new("Дмитро"), losses: 1, ..default() },
            ] },
            level: Some(3),
            sequential: true,
            next_level: 5,
            coop_levels: CoopLevels::Only,
            hour: None,
            weather: Some(Weather::Storm),
            pool: Pool::parse("level:retro time:midnight"),
            experiments: Experiments::NONE.with(Experiment::Holes).with(Experiment::Ghost),
            rates,
            veteran: true,
            smooth: false,
            overscan: 7,
            show_scores: false,
            show_items: false,
            show_pickups: false,
            show_outlines: true,
            scene: false,
            quality: Quality::Low,
            hdr: false,
            width: 25,
            height: 13,
            display: Display::Window,
            window: (1000, 700),
            address: "192.168.1.5:26261".into(),
            relays: vec!["other.example.com".into(), "relay.example.com:7".into()],
            server: "relay.example.com:7".into(),
            is_online_tab: true,
            is_locked: true,
            password: "tiger482 = 5".into(),
            adapters_off: vec!["{4D36E972-E325-11CE-BFC1-08002BE10318}".into()],
            names_by_slot: true,
            slot_names: ["Anna", "", "", "Дмитро", "", "", "", "Ben 2"].map(PlayerName::new),
        };
        assert_eq!(Settings::parse(&s.text()), s);
        assert_eq!(Settings::parse(&Settings::default().text()), Settings::default());
    }

    #[test]
    fn a_server_from_an_earlier_version_is_kept() {
        let s = Settings::parse("online_server=relay.example.com\nlist_online_games=false\n");
        assert_eq!((s.relays.as_slice(), s.relay(), s.relay_name()), (&["relay.example.com".to_string()][..], "relay.example.com", "relay.example.com"));
        assert_eq!(Settings::parse(&s.text()), s);
        // Where the usual one is does not get into the file either.
        let s = Settings::parse("online_server=\n");
        assert_eq!((s.relays.len(), s.relay(), s.relay_name()), (0, SERVER, DEFAULT_RELAY));
        assert!(!s.text().contains(SERVER) && !DEFAULT_RELAY.contains(SERVER));
        assert_eq!(s.host_password(), None);
        assert_eq!(Settings { is_locked: true, password: " ".into(), ..default() }.host_password(), None);
        assert_eq!(Settings { is_locked: true, password: "tiger482 ".into(), ..default() }.host_password().as_deref(), Some("tiger482"));
    }

    #[test]
    fn coop_levels_can_be_left_out_or_be_everything() {
        let coop = Level::ALL.iter().position(|l| l.is_coop()).unwrap();
        let after = Level::ALL.iter().position(|l| l.is_arena()).unwrap();
        let mut s = Settings { level: Some(coop), sequential: true, next_level: coop, ..default() };
        assert_eq!((s.chosen_level(), s.next_in_sequence()), (Some(coop), after));
        s.coop_levels = CoopLevels::Hidden;
        assert_eq!((s.chosen_level(), s.next_in_sequence()), (None, after));
        s.coop_levels = CoopLevels::Only;
        assert_eq!((s.chosen_level(), s.next_in_sequence()), (Some(coop), coop));
        s.level = Some(2);
        assert_eq!(s.chosen_level(), None);
        // Through all of them, and then again.
        for level in (0..Level::ALL.len()).filter(|l| Level::ALL[*l].is_coop()).skip(1).chain([coop]) {
            s.advance_sequence();
            assert_eq!(s.next_in_sequence(), level);
        }
    }

    #[test]
    fn rounds_count_for_names() {
        use Standing::{Lost, Tied, Won};
        let mut s = Scores::default();
        let names = |list: [&str; 3]| -> Names { std::array::from_fn(|i| PlayerName::new(list.get(i).copied().unwrap_or(""))) };
        let here = std::array::from_fn(|i| i < 2);
        s.count(&[(0, Won), (1, Lost), (2, Lost)], &names(["Anna", "", "Ben"]), &here, false);
        // The same person somewhere else, and without capitals.
        s.count(&[(1, Lost), (2, Won)], &names(["", "anna", ""]), &here, false);
        s.count(&[(0, Tied), (1, Tied)], &names(["ANNA", "", ""]), &here, true);
        let anna = s.named[0];
        assert_eq!((anna.name.to_string().as_str(), anna.wins, anna.losses, anna.tied, anna.is_local), ("ANNA", 1, 1, 1, true));
        assert_eq!((s.named.len(), s.named[1].losses, s.named[1].is_local), (2, 1, false));
        assert_eq!((s.wins, s.losses, s.tied, s.ties), ([0, 0, 1, 0, 0, 0, 0, 0], [0, 1, 0, 0, 0, 0, 0, 0], [0; 8], 0));
        assert_eq!((s.wins_of(2, &PlayerName::new("aNNa")), s.wins_of(2, &default()), s.wins_of(2, &PlayerName::new("Cleo"))), (1, 1, 0));
        // Names without a round are not worth keeping.
        s.meet(PlayerName::new("Typo"), true);
        let kept = Settings::parse(&Settings { scores: s, ..default() }.text()).scores;
        assert_eq!(kept.named.iter().map(|r| r.name.to_string()).collect::<Vec<_>>(), ["ANNA", "Ben"]);
        let mut many = Scores::default();
        (0..500).for_each(|i| _ = many.meet(PlayerName::new(&i.to_string()), false));
        assert_eq!((many.named.len(), many.named[0].name.to_string().as_str()), (MOST_NAMES, "499"));
    }

    #[test]
    fn puts_up_with_nonsense() {
        let s = Settings::parse("wins_1=many\nwins_9=4\nwins_0=4\nlevel=99\nnext_level=99\ntime_of_day=teatime\nweather=\nboard_width=12\nboard_height=-4\noverscan=1000\nhello\nplayer=\nplayer=x y\nplayer=1 2 3 here  \nplayer=-1 2 3 here \u{202e}Eve\nplayer=9 9 9 here eve\n");
        assert_eq!(s.scores.named, [Record { name: PlayerName::new("Eve"), wins: 0, losses: 2, tied: 3, is_local: true }]);
        assert_eq!((s.hour, s.weather), (Some(Hour::Usual), Some(Weather::Usual)));
        assert_eq!((s.scores.wins[0], s.level, s.width, s.height, s.overscan), (0, None, 13, 5, 100));
    }

    #[test]
    fn takes_over_java_scores() {
        let s = Settings::parse_java("10\n20\n1\n2\n3\n-1\n1\n0\n1\n25\n13").unwrap();
        assert_eq!((s.scores.wins, s.scores.ties, s.level, s.veteran, s.width, s.height), ([10, 20, 1, 2, 0, 0, 0, 0], 3, None, true, 25, 13));
        assert_eq!(Settings::parse_java("wins_1=3"), None);
    }

    #[test]
    fn levels_follow_one_another() {
        let mut s = Settings { sequential: true, level: Some(4), ..default() };
        let play = |s: &mut Settings, count: usize| -> Vec<usize> {
            (0..count).map(|_| (s.level_to_play().unwrap(), s.advance_sequence()).0).collect()
        };
        let versus: Vec<usize> = (0..Level::ALL.len()).filter(|l| !Level::ALL[*l].is_coop()).chain([0]).collect();
        assert_eq!(play(&mut s, versus.len()), versus);
        (0..Level::ALL.len()).filter(|l| Level::ALL[*l].is_arena()).for_each(|l| s.pool.toggle(Kind::Level, l));
        // Only those that "Random" may pick, and that can change at any time.
        for level in [0, 2, 3, 6] {
            s.pool.toggle(Kind::Level, level);
        }
        assert_eq!(play(&mut s, 7), [1, 4, 5, 7, 8, 9, 1]);
        s.pool.toggle(Kind::Level, 6);
        assert_eq!(play(&mut s, 3), [4, 5, 6]);
        for level in [1, 4, 6, 7, 8, 9] {
            s.pool.toggle(Kind::Level, level);
        }
        assert_eq!(play(&mut s, 3), [5, 5, 5]);
        // What was chosen before is still there afterwards.
        s.sequential = false;
        assert_eq!(s.level_to_play(), Some(4));
    }

    #[test]
    fn small_boards_grow_for_more_players() {
        let s = Settings { width: 5, height: 7, ..default() };
        assert_eq!([2, 4, 5, 6, 8].map(|n| s.board(n)), [(5, 7), (5, 7), (9, 7), (9, 7), (13, 7)]);
        assert_eq!(Settings::default().board(8), (21, 11));
    }
}
