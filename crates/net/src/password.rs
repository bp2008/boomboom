//! Passwords of games. They are for keeping strangers out of a party, not for keeping secrets.
//!
//! Nobody sends the password itself, only something that takes the password to make. The number that goes
//! into that is another one for every computer that wants to join, so what somebody else has overheard is of
//! no use. Whoever overhears it can still try all short passwords on their own. See docs/network-play.md.

use crate::secret;
use sha2::{Digest, Sha256};

/// In letters.
pub const LONGEST_PASSWORD: usize = 24;

pub type Proof = [u8; 32];

/// People tell each other passwords, so neither capital letters nor spaces around them matter.
fn plain(password: &str) -> String {
    password.trim().to_lowercase()
}

/// Shows the host that somebody knows the password. `salt` comes from the host, and `nonce` from the guest.
pub fn proof(password: &str, salt: u64, nonce: u64) -> Proof {
    let mut sum = Sha256::new();
    sum.update(b"BoomBoom password");
    sum.update(salt.to_le_bytes());
    sum.update(nonce.to_le_bytes());
    sum.update(plain(password).as_bytes());
    sum.finalize().into()
}

fn mask(bytes: &[u8], old: &str, token: u64) -> Vec<u8> {
    let key = proof(old, token, !token);
    let block = |i: usize| Sha256::new().chain_update(key).chain_update([i as u8]).finalize();
    bytes.chunks(32).enumerate().flat_map(|(i, part)| part.iter().zip(block(i)).map(|(a, b)| a ^ b).collect::<Vec<u8>>()).collect()
}

/// Hides a password on its way to somebody who is in the game already. `old` is the one they got in with, so whoever
/// listens and does not know that one learns nothing. Where there was none, everybody was welcome, and this only keeps
/// it from being read by accident.
pub fn seal(password: &str, old: Option<&str>, token: u64) -> Vec<u8> {
    let mut bytes = vec![proof(password, token, 0)[0]];
    bytes.extend(mask(password.as_bytes(), old.unwrap_or(""), token));
    bytes
}
/// The way back, if `old` is the right one.
pub fn unseal(bytes: &[u8], old: Option<&str>, token: u64) -> Option<String> {
    let (sum, hidden) = bytes.split_first()?;
    String::from_utf8(mask(hidden, old.unwrap_or(""), token)).ok().filter(|text| proof(text, token, 0)[0] == *sum)
}

/// Nothing but spaces is no password.
pub fn is_password(text: &str) -> bool {
    !plain(text).is_empty()
}

#[rustfmt::skip]
const WORDS: [&str; 56] = [
    "apple", "arrow", "bagel", "banjo", "beach", "berry", "candy", "castle", "cherry", "cloud", "cobra", "cookie", "coral", "eagle",
    "ember", "ferry", "fiddle", "frost", "ginger", "globe", "guitar", "hammer", "honey", "island", "jelly", "jungle", "kettle", "koala",
    "lemon", "lunar", "mango", "maple", "melon", "ninja", "noodle", "ocean", "olive", "otter", "panda", "pepper", "piano", "planet",
    "puzzle", "rabbit", "radio", "river", "robot", "rocket", "salsa", "tiger", "toast", "tulip", "violin", "waffle", "winter", "zebra",
];

/// A short one that is easy to say, such as "tiger482".
pub fn random_password() -> String {
    let n = secret();
    format!("{}{}", WORDS[(n >> 32) as usize % WORDS.len()], 100 + (n as u32) % 900)
}

/// How often somebody can guess: a few times at once, and then once per second. All who guess share it, as
/// one computer can look like many.
pub(crate) struct Guesses {
    left: f64,
    at: f64,
}

impl Guesses {
    const MOST: f64 = 12.0;
    pub fn new() -> Self {
        Guesses { left: Self::MOST, at: 0.0 }
    }
    pub fn may(&mut self, now: f64) -> bool {
        self.left = (self.left + (now - self.at).max(0.0)).min(Self::MOST);
        self.at = now;
        self.left >= 1.0
    }
    pub fn miss(&mut self) {
        self.left -= 1.0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_password_makes_the_proof() {
        let right = proof("Tiger482", 1, 2);
        assert_eq!(proof(" tiger482 ", 1, 2), right, "as people type it");
        for wrong in [proof("tiger483", 1, 2), proof("tiger482", 2, 2), proof("tiger482", 1, 3), proof("", 1, 2)] {
            assert_ne!(wrong, right);
        }
        assert!(is_password("a") && !is_password("  ") && !is_password(""));
    }

    #[test]
    fn only_those_who_are_in_can_read_the_new_password() {
        let new = "Ünlocked 7 passwords, long";
        let hidden = seal(new, Some("tiger482"), 9);
        assert!(!hidden.windows(8).any(|w| w == b"password"));
        assert_eq!(unseal(&hidden, Some(" TIGER482"), 9).as_deref(), Some(new));
        for wrong in [unseal(&hidden, Some("tiger483"), 9), unseal(&hidden, None, 9), unseal(&hidden, Some("tiger482"), 8), unseal(&[], None, 9)] {
            assert_ne!(wrong.as_deref(), Some(new));
        }
        assert_eq!(unseal(&seal(new, None, 9), None, 9).as_deref(), Some(new));
    }

    #[test]
    fn made_up_passwords_are_short_and_differ() {
        let all: Vec<String> = (0..50).map(|_| random_password()).collect();
        assert!(all.iter().all(|p| p.len() <= 9 && p.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())), "{all:?}");
        assert!(all.iter().collect::<std::collections::HashSet<_>>().len() > 40);
    }

    #[test]
    fn guessing_gets_slow() {
        let mut guesses = Guesses::new();
        let mut tried = 0;
        for tenth in 0..600 {
            if guesses.may(tenth as f64 / 10.0) {
                guesses.miss();
                tried += 1;
            }
        }
        assert!((60..=72).contains(&tried), "{tried} in a minute");
    }
}
