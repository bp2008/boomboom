//! The licences of the game and of everything in it. They are inside the program, as it is handed around alone.
use std::{fs, io, path::{Path, PathBuf}};

/// Made by `crates/notices`, which also tells when it is out of date.
const NOTICES: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../licences/BoomBoom.txt"));
const OURS: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../LICENSE"));
const FONT: &str = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/fonts/Menu-LICENSE.txt"));

/// Writes them to a file, for another program to show.
pub fn save(folder: &Path) -> io::Result<PathBuf> {
    let path = folder.join("BoomBoom-licences.txt");
    let line = "=".repeat(100);
    let text = format!("{NOTICES}\n{line}\nThe licence of the font Fira Sans\n\n{FONT}\n{line}\nThe licence of BoomBoom itself\n\n{OURS}");
    fs::write(&path, text.replace("\r\n", "\n").replace('\n', "\r\n"))?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_file_has_all_licences() {
        let folder = std::env::temp_dir().join(format!("boomboom licences {}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let path = save(&folder).unwrap();
        save(&folder).expect("it can be replaced");
        let text = fs::read_to_string(&path).unwrap();
        fs::remove_dir_all(&folder).unwrap();
        for part in ["bevy_pbr", "Mozilla Public License Version 2.0", "Independent JPEG Group", "SIL OPEN FONT LICENSE", "GNU GENERAL PUBLIC LICENSE"] {
            assert!(text.contains(part), "{part}");
        }
        assert_eq!(text.matches('\n').count(), text.matches("\r\n").count());
    }
}
