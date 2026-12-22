//! Scores and options, kept in a small text file in the user's own settings folder.

use bevy::prelude::*;
use boomboom_rules::{Level, MAX_PLAYERS, most_players};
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

/// Board sizes to choose from. Any other can be typed in.
pub const GRIDS: [(&str, i32, i32); 5] =
    [("Small", 13, 7), ("Classic", 21, 11), ("Wide", 27, 11), ("Large", 25, 13), ("Huge", 35, 19)];
pub const SIDES: std::ops::RangeInclusive<i32> = 5..=99;

#[derive(Resource, Clone, PartialEq, Debug)]
pub struct Settings {
    pub scores: Scores,
    /// Index into [`Level::ALL`], or `None` for a random one each round. What was chosen last.
    pub level: Option<usize>,
    pub veteran: bool,
    /// Glide between tiles instead of jumping.
    pub smooth: bool,
    /// 0 to 100. How far to shrink the picture for televisions that cut off the edges.
    pub overscan: u32,
    pub show_scores: bool,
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
    /// The relay server for online games, or [`SERVER`] if empty.
    pub server: String,
    /// Whether games hosted there are listed for everybody.
    pub is_public: bool,
}

/// The usual relay server. There is none yet, so everybody has to type one.
pub const SERVER: &str = "";

impl Default for Settings {
    fn default() -> Self {
        Settings {
            scores: default(),
            level: None,
            veteran: false,
            smooth: true,
            overscan: 0,
            show_scores: true,
            scene: true,
            quality: default(),
            hdr: true,
            width: 21,
            height: 11,
            display: default(),
            window: (1280, 720),
            address: String::new(),
            server: String::new(),
            is_public: true,
        }
    }
}

/// How rounds went. As a resource, those since the game was started.
#[derive(Resource, Default, Clone, PartialEq, Debug)]
pub struct Scores {
    /// By slot.
    pub wins: [u32; MAX_PLAYERS],
    pub losses: [u32; MAX_PLAYERS],
    pub tied: [u32; MAX_PLAYERS],
    /// Rounds that nobody won.
    pub ties: u32,
}

impl Scores {
    pub fn count(&mut self, slots: &[usize], winner: Option<usize>) {
        for slot in slots {
            let list = match winner {
                None => &mut self.tied,
                Some(w) if w == *slot => &mut self.wins,
                Some(_) => &mut self.losses,
            };
            list[*slot] += 1;
        }
        self.ties += winner.is_none() as u32;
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
            "ties={}\nlevel={level}\nveteran={}\nsmooth_movement={}\noverscan={}\nshow_scores={}\nboard_width={}\nboard_height={}\n\
             display={}\nscene={}\nhigh_quality={}\nhdr={}\nwindow_width={}\nwindow_height={}\njoin_address={}\nonline_server={}\nlist_online_games={}\n",
            self.scores.ties,
            self.veteran,
            self.smooth,
            self.overscan,
            self.show_scores,
            self.width,
            self.height,
            self.display.key(),
            self.scene,
            self.quality == Quality::High,
            self.hdr,
            self.window.0,
            self.window.1,
            self.address,
            self.server,
            self.is_public
        );
        let s = &self.scores;
        for i in 0..MAX_PLAYERS {
            text += &format!("wins_{n}={}\nlosses_{n}={}\nties_{n}={}\n", s.wins[i], s.losses[i], s.tied[i], n = i + 1);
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
            match key {
                "ties" => read(value, &mut s.scores.ties),
                "level" => read(value, &mut level),
                "veteran" => read(value, &mut s.veteran),
                "smooth_movement" => read(value, &mut s.smooth),
                "overscan" => read(value, &mut s.overscan),
                "show_scores" => read(value, &mut s.show_scores),
                "scene" => read(value, &mut s.scene),
                "high_quality" => read(value, &mut high),
                "hdr" => read(value, &mut s.hdr),
                "board_width" => read(value, &mut s.width),
                "board_height" => read(value, &mut s.height),
                "display" => s.display = Display::ALL.into_iter().find(|d| d.key() == value.trim()).unwrap_or_default(),
                "join_address" => s.address = value.trim().into(),
                "online_server" => s.server = value.trim().into(),
                "list_online_games" => read(value, &mut s.is_public),
                "window_width" => read(value, &mut s.window.0),
                "window_height" => read(value, &mut s.window.1),
                _ => {}
            }
        }
        s.level = usize::try_from(level).ok().filter(|l| *l < Level::ALL.len());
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

    pub fn relay(&self) -> &str {
        if self.server.is_empty() { SERVER } else { &self.server }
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
        let s = Settings {
            scores: Scores { wins: [1, 2, 3, 4, 5, 6, 7, 8], losses: [9; 8], tied: [0, 1, 2, 3, 4, 5, 6, 7], ties: 5 },
            level: Some(3),
            veteran: true,
            smooth: false,
            overscan: 7,
            show_scores: false,
            scene: false,
            quality: Quality::Low,
            hdr: false,
            width: 25,
            height: 13,
            display: Display::Window,
            window: (1000, 700),
            address: "192.168.1.5:26261".into(),
            server: "relay.example.com:7".into(),
            is_public: false,
        };
        assert_eq!(Settings::parse(&s.text()), s);
        assert_eq!(Settings::parse(&Settings::default().text()), Settings::default());
    }

    #[test]
    fn puts_up_with_nonsense() {
        let s = Settings::parse("wins_1=many\nwins_9=4\nwins_0=4\nlevel=99\nboard_width=12\nboard_height=-4\noverscan=1000\nhello\n");
        assert_eq!((s.scores.wins[0], s.level, s.width, s.height, s.overscan), (0, None, 13, 5, 100));
    }

    #[test]
    fn takes_over_java_scores() {
        let s = Settings::parse_java("10\n20\n1\n2\n3\n-1\n1\n0\n1\n25\n13").unwrap();
        assert_eq!((s.scores.wins, s.scores.ties, s.level, s.veteran, s.width, s.height), ([10, 20, 1, 2, 0, 0, 0, 0], 3, None, true, 25, 13));
        assert_eq!(Settings::parse_java("wins_1=3"), None);
    }

    #[test]
    fn small_boards_grow_for_more_players() {
        let s = Settings { width: 5, height: 7, ..default() };
        assert_eq!([2, 4, 5, 6, 8].map(|n| s.board(n)), [(5, 7), (5, 7), (9, 7), (9, 7), (13, 7)]);
        assert_eq!(Settings::default().board(8), (21, 11));
    }
}
