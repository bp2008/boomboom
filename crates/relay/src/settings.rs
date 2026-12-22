//! What whoever runs the server can choose, in a small text file.

use boomboom_net::relay::RELAY_PORT;
use std::{net::Ipv4Addr, path::Path};

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Settings {
    /// Where to listen. 0.0.0.0 means on every network.
    pub address: Ipv4Addr,
    pub port: u16,
    pub most_games: usize,
    /// From one address, behind which there may be a whole household or school.
    pub most_games_per_address: usize,
}

impl Default for Settings {
    fn default() -> Self {
        Settings { address: Ipv4Addr::UNSPECIFIED, port: RELAY_PORT, most_games: 500, most_games_per_address: 10 }
    }
}

impl Settings {
    /// Every line has to make sense, as nobody would notice otherwise that a setting does nothing.
    pub fn parse(text: &str) -> Result<Self, String> {
        let mut s = Settings::default();
        for line in text.lines().map(|l| l.trim_start_matches('\u{feff}').trim()).filter(|l| !l.is_empty() && !l.starts_with('#')) {
            let (name, value) = line.split_once('=').ok_or(format!("There is no = in \"{line}\""))?;
            let (name, value) = (name.trim(), value.trim());
            let bad = || format!("\"{value}\" does not work for {name}");
            match name {
                "address" => s.address = value.parse().map_err(|_| bad())?,
                "port" => s.port = value.parse().ok().filter(|p| *p > 0).ok_or_else(bad)?,
                "most_games" => s.most_games = value.parse().ok().filter(|n| (1..=5000).contains(n)).ok_or_else(bad)?,
                "most_games_per_address" => s.most_games_per_address = value.parse().ok().filter(|n| *n > 0).ok_or_else(bad)?,
                _ => return Err(format!("There is no setting called \"{name}\"")),
            }
        }
        Ok(s)
    }

    pub fn write(&self) -> String {
        format!(
            "# Settings of the BoomBoom relay server. They count from its next start.\n\n\
             # Where to listen. 0.0.0.0 means on every network.\naddress = {}\n\
             # Players need this UDP port to get through the firewall.\nport = {}\n\
             # How many games there can be at once, altogether and from one address.\nmost_games = {}\nmost_games_per_address = {}\n",
            self.address, self.port, self.most_games, self.most_games_per_address
        )
    }

    /// Uses the defaults if there is no such file.
    pub fn load(path: &Path) -> Result<Self, String> {
        match std::fs::read_to_string(path) {
            Ok(text) => Self::parse(&text).map_err(|e| format!("{e}, in {}", path.display())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(format!("{} cannot be read: {e}", path.display())),
        }
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        if let Some(folder) = path.parent() {
            std::fs::create_dir_all(folder)?;
        }
        std::fs::write(path, self.write())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_survive_saving_and_mistakes_are_noticed() {
        let s = Settings { address: Ipv4Addr::LOCALHOST, port: 5, most_games: 6, most_games_per_address: 7 };
        assert_eq!(Settings::parse(&s.write()), Ok(s));
        assert_eq!(Settings::parse("\u{feff}\r\n# nothing\r\n"), Ok(Settings::default()));
        for bad in ["port", "port = 0", "port = 70000", "prot = 5", "most_games = 0", "address = home"] {
            assert!(Settings::parse(bad).is_err(), "{bad}");
        }
    }
}
