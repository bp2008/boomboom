//! What people call themselves. Names come from other computers too, so there is no way to have one
//! that has not been through [`PlayerName::new`].

use std::fmt;

/// In letters.
pub const LONGEST_NAME: usize = 12;

/// Empty for somebody who has not said.
#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub struct PlayerName([char; LONGEST_NAME]);

/// Letters of the alphabets that the font of the menus has, digits, and what is on every keyboard.
/// None of them is invisible, joins with its neighbours or changes the direction of a text.
pub fn is_allowed(c: char) -> bool {
    matches!(c,
        ' '..='~'
        // Latin, also for Vietnamese.
        | 'À'..='Ö' | 'Ø'..='ö' | 'ø'..='ň' | 'Ŋ'..='ž' | 'Ơ' | 'ơ' | 'Ư' | 'ư' | 'Ș'..='ț' | 'ẞ' | 'Ạ'..='ỹ'
        // Greek and Cyrillic.
        | 'Ά' | 'Έ'..='Ί' | 'Ό' | 'Ύ'..='Ρ' | 'Σ'..='ώ' | 'Ѐ'..='џ' | 'Ґ' | 'ґ')
}

impl PlayerName {
    /// Leaves out what is not allowed, spaces that nobody would see, and what is too long.
    pub fn new(text: &str) -> Self {
        let mut name = PlayerName::default();
        let mut length = 0;
        for c in text.chars().filter(|c| is_allowed(*c)) {
            let is_seen = c != ' ' || length > 0 && name.0[length - 1] != ' ';
            if is_seen && length < LONGEST_NAME {
                name.0[length] = c;
                length += 1;
            }
        }
        if length > 0 && name.0[length - 1] == ' ' {
            name.0[length - 1] = '\0';
        }
        name
    }
    pub fn is_empty(&self) -> bool {
        self.0[0] == '\0'
    }
    pub fn letters(&self) -> impl Iterator<Item = char> {
        self.0.into_iter().take_while(|c| *c != '\0')
    }
    /// Whether both mean the same person: capital letters make no difference.
    pub fn is_same(&self, other: &PlayerName) -> bool {
        self.letters().flat_map(char::to_lowercase).eq(other.letters().flat_map(char::to_lowercase))
    }
    /// Another one if somebody has this one already.
    pub fn apart_from(self, others: &[PlayerName]) -> Self {
        let is_free = |name: &PlayerName| name.is_empty() || others.iter().all(|o| !o.is_same(name));
        let numbered = (2..).map(|n| {
            let end = format!(" {n}");
            let start: String = self.letters().take(LONGEST_NAME - end.len()).collect();
            PlayerName::new(&(start + &end))
        });
        std::iter::once(self).chain(numbered).find(is_free).expect("there are endless numbers")
    }
}

impl fmt::Display for PlayerName {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        self.letters().try_for_each(|c| fmt::Write::write_char(f, c))
    }
}

impl fmt::Debug for PlayerName {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{:?}", self.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cleaned(text: &str) -> String {
        PlayerName::new(text).to_string()
    }

    #[test]
    fn names_are_clean() {
        for good in ["Brian", "Zoë", "Søren", "Żółć", "Ελένη", "Дмитро", "Nguyễn", "x_X-2000", "O'Neil", "Ștefan", "abcdefghijkl"] {
            assert_eq!(cleaned(good), good);
        }
        assert_eq!(cleaned("  a   b  "), "a b");
        assert_eq!(cleaned("abcdefghijklmnop"), "abcdefghijkl");
        assert_eq!(cleaned("abcdefghijk lmn"), "abcdefghijk");
        // Line breaks, zero width, from right to left, a pile of accents, and pictures.
        assert_eq!(cleaned("a\nb\0c\u{200b}d\u{202e}e\u{301}\u{301}\u{7f}\u{85}😀f"), "abcdef");
        for empty in ["", "   ", "\u{200d}", "名前", "\0"] {
            assert!(PlayerName::new(empty).is_empty());
        }
    }

    #[test]
    fn capital_letters_make_no_difference() {
        let same = |a, b| PlayerName::new(a).is_same(&PlayerName::new(b));
        assert!(same("Brian", "bRIAN") && same("ДМИТРО", "дмитро") && same("", ""));
        assert!(!same("Brian", "Bria") && !same("Bria", "Brian") && !same("Zoe", "Zoë"));
    }

    #[test]
    fn nobody_shares_a_name() {
        let names = ["Brian", "brian 2", "abcdefghijkl"].map(PlayerName::new);
        let apart = |text| PlayerName::new(text).apart_from(&names).to_string();
        assert_eq!([apart("BRIAN"), apart("abcdefghijkl"), apart("Anna"), apart("")], ["BRIAN 3", "abcdefghij 2", "Anna", ""]);
    }
}
