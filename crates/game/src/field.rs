//! Text that somebody types: with a place to write at that can be moved, and parts that can be marked, copied
//! and replaced, as everybody knows it from elsewhere. What is there always counts, so nothing gets lost when
//! somebody goes on to something else.

use crate::clipboard;

/// What a key does in a text.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Edit {
    Insert(char),
    /// Backwards, one letter or a whole word.
    Backspace { word: bool },
    Delete { word: bool },
    Left { word: bool, select: bool },
    Right { word: bool, select: bool },
    Home { select: bool },
    End { select: bool },
    SelectAll,
    Copy,
    Cut,
    Paste,
    Undo,
}

#[derive(Clone, Debug)]
pub struct TextField {
    text: Vec<char>,
    /// Where to write, and where the marked part begins. The same if nothing is marked.
    caret: usize,
    anchor: usize,
    most: usize,
    is_allowed: fn(char) -> bool,
    /// How it was before the last changes.
    past: Vec<(Vec<char>, usize)>,
    /// Several letters in a row count as one change.
    is_typing: bool,
    /// The first letter that is shown, if there is no room for all of them.
    pub first: usize,
}

const MOST_UNDO: usize = 50;

impl TextField {
    pub fn new(most: usize, is_allowed: fn(char) -> bool) -> Self {
        TextField { text: vec![], caret: 0, anchor: 0, most, is_allowed, past: vec![], is_typing: false, first: 0 }
    }
    #[cfg(test)]
    pub fn with(mut self, text: &str) -> Self {
        self.set(text);
        self
    }

    pub fn text(&self) -> String {
        self.text.iter().collect()
    }
    pub fn letters(&self) -> &[char] {
        &self.text
    }
    pub fn is_empty(&self) -> bool {
        self.text.is_empty()
    }
    pub fn caret(&self) -> usize {
        self.caret
    }
    /// The marked part.
    pub fn marked(&self) -> std::ops::Range<usize> {
        self.caret.min(self.anchor)..self.caret.max(self.anchor)
    }

    /// Something else, instead of all that was there.
    pub fn set(&mut self, text: &str) {
        self.text = text.chars().filter(|c| (self.is_allowed)(*c)).take(self.most).collect();
        (self.caret, self.anchor, self.first, self.is_typing) = (self.text.len(), self.text.len(), 0, false);
        self.past.clear();
    }

    pub fn select_all(&mut self) {
        (self.anchor, self.caret) = (0, self.text.len());
        self.is_typing = false;
    }

    /// The mouse, at the gap before this letter.
    pub fn go(&mut self, to: usize, select: bool) {
        self.caret = to.min(self.text.len());
        self.is_typing = false;
        if !select {
            self.anchor = self.caret;
        }
    }
    pub fn select_word(&mut self, at: usize) {
        let at = at.min(self.text.len());
        let is_word = |i: usize| self.text.get(i).is_some_and(|c| c.is_alphanumeric());
        let start = (0..at).rev().take_while(|i| is_word(*i)).last().unwrap_or(at);
        let end = (at..self.text.len()).take_while(|i| is_word(*i)).last().map_or(at, |i| i + 1);
        (self.anchor, self.caret, self.is_typing) = (start, end, false);
    }

    fn word_before(&self) -> usize {
        let mut at = self.caret;
        while at > 0 && !self.text[at - 1].is_alphanumeric() {
            at -= 1;
        }
        while at > 0 && self.text[at - 1].is_alphanumeric() {
            at -= 1;
        }
        at
    }
    fn word_after(&self) -> usize {
        let mut at = self.caret;
        while at < self.text.len() && self.text[at].is_alphanumeric() {
            at += 1;
        }
        while at < self.text.len() && !self.text[at].is_alphanumeric() {
            at += 1;
        }
        at
    }

    fn remember(&mut self) {
        self.past.push((self.text.clone(), self.caret));
        if self.past.len() > MOST_UNDO {
            self.past.remove(0);
        }
    }

    fn replace(&mut self, new: &[char]) {
        let marked = self.marked();
        let room = self.most - (self.text.len() - marked.len());
        let new = &new[..new.len().min(room)];
        self.caret = marked.start + new.len();
        self.anchor = self.caret;
        self.text.splice(marked, new.iter().copied());
    }

    /// Returns whether the text is another one now.
    pub fn edit(&mut self, edit: Edit) -> bool {
        let before = self.text.clone();
        let was_typing = std::mem::take(&mut self.is_typing);
        let marked = self.marked();
        let end = self.text.len();
        match edit {
            Edit::Insert(c) => {
                if (self.is_allowed)(c) {
                    if !was_typing || !marked.is_empty() {
                        self.remember();
                    }
                    self.is_typing = true;
                    self.replace(&[c]);
                }
            }
            Edit::Backspace { word } | Edit::Delete { word } => {
                if marked.is_empty() {
                    self.anchor = match edit {
                        Edit::Backspace { .. } if word => self.word_before(),
                        Edit::Backspace { .. } => self.caret.saturating_sub(1),
                        _ if word => self.word_after(),
                        _ => (self.caret + 1).min(end),
                    };
                }
                if self.caret != self.anchor {
                    self.remember();
                    self.replace(&[]);
                }
            }
            // Without the shift key, first of all nothing is marked any more.
            Edit::Left { word: false, select: false } if !marked.is_empty() => self.go(marked.start, false),
            Edit::Right { word: false, select: false } if !marked.is_empty() => self.go(marked.end, false),
            Edit::Left { word, select } => self.go(if word { self.word_before() } else { self.caret.saturating_sub(1) }, select),
            Edit::Right { word, select } => self.go(if word { self.word_after() } else { self.caret + 1 }, select),
            Edit::Home { select } => self.go(0, select),
            Edit::End { select } => self.go(end, select),
            Edit::SelectAll => self.select_all(),
            Edit::Copy | Edit::Cut => {
                let is_copied = !marked.is_empty() && clipboard::copy(&self.text[marked].iter().collect::<String>());
                if is_copied && edit == Edit::Cut {
                    self.remember();
                    self.replace(&[]);
                }
            }
            Edit::Paste => {
                // The end of a line is often copied along with it.
                let text = clipboard::paste().unwrap_or_default();
                let new: Vec<char> = text.trim().lines().next().unwrap_or_default().chars().filter(|c| (self.is_allowed)(*c)).collect();
                if !new.is_empty() {
                    self.remember();
                    self.replace(&new);
                }
            }
            Edit::Undo => {
                if let Some((text, caret)) = self.past.pop() {
                    (self.text, self.caret, self.anchor) = (text, caret, caret);
                }
            }
        }
        self.text != before
    }

    /// The letters that are shown in a room this wide, so that the place to write at is among them. `width` is
    /// that of some letters.
    pub fn view(&mut self, room: f32, width: impl Fn(&[char]) -> f32) -> std::ops::Range<usize> {
        self.first = self.first.min(self.caret);
        while width(&self.text[self.first..self.caret]) > room {
            self.first += 1;
        }
        // No empty room on the right while there is something on the left.
        while self.first > 0 && width(&self.text[self.first - 1..]) <= room {
            self.first -= 1;
        }
        let mut end = self.text.len();
        while end > self.caret && width(&self.text[self.first..end]) > room {
            end -= 1;
        }
        self.first..end
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn field(text: &str) -> TextField {
        TextField::new(20, |c| !c.is_control()).with(text)
    }
    fn write(f: &mut TextField, text: &str) {
        text.chars().for_each(|c| _ = f.edit(Edit::Insert(c)));
    }
    const LEFT: Edit = Edit::Left { word: false, select: false };
    const RIGHT: Edit = Edit::Right { word: false, select: false };

    #[test]
    fn one_can_write_anywhere() {
        let mut f = field("");
        write(&mut f, "bager");
        f.edit(LEFT);
        f.edit(LEFT);
        f.edit(LEFT);
        assert!(f.edit(Edit::Insert('d')));
        assert_eq!((f.text().as_str(), f.caret()), ("badger", 3));
        f.edit(Edit::Home { select: false });
        assert!(!f.edit(LEFT) && !f.edit(Edit::Backspace { word: false }));
        f.edit(Edit::Delete { word: false });
        f.edit(Edit::End { select: false });
        f.edit(Edit::Backspace { word: false });
        f.edit(RIGHT);
        assert_eq!((f.text().as_str(), f.caret()), ("adge", 4));
        // Everything can go, and stays away.
        for _ in 0..9 {
            f.edit(Edit::Backspace { word: false });
        }
        assert!(f.is_empty());
    }

    #[test]
    fn parts_can_be_marked_and_replaced() {
        let mut f = field("fearless badgers");
        f.edit(Edit::Left { word: true, select: true });
        assert_eq!(f.marked(), 9..16);
        write(&mut f, "cats");
        assert_eq!(f.text(), "fearless cats");
        f.edit(Edit::SelectAll);
        f.edit(LEFT);
        assert_eq!((f.caret(), f.marked()), (0, 0..0));
        f.edit(Edit::Right { word: true, select: false });
        assert_eq!(f.caret(), 9);
        f.edit(Edit::Backspace { word: true });
        assert_eq!(f.text(), "cats");
        f.edit(Edit::Delete { word: true });
        assert!(f.is_empty());
        for text in ["cats", "fearless cats", "fearless badgers"] {
            f.edit(Edit::Undo);
            assert_eq!(f.text(), text);
        }
        assert!(!f.edit(Edit::Undo));
        f.select_word(3);
        assert_eq!(f.marked(), 0..8);
        f.go(4, false);
        f.go(6, true);
        assert_eq!(f.marked(), 4..6);
    }

    #[test]
    fn text_can_be_copied_and_pasted() {
        let _clipboard = clipboard::IN_USE.lock().unwrap_or_else(|e| e.into_inner());
        let mut f = field("10.0.0.5");
        assert!(!f.edit(Edit::Copy));
        f.edit(Edit::SelectAll);
        assert!(!f.edit(Edit::Copy) && f.edit(Edit::Cut) && f.is_empty());
        f.edit(Edit::Paste);
        f.edit(Edit::Paste);
        assert_eq!(f.text(), "10.0.0.510.0.0.5");
        // Only what is allowed and has room, and only one line.
        clipboard::copy("  play.example.com and\tmore than fits\r\nsecond\n");
        let mut f = TextField::new(20, |c| c != ' ' && !c.is_control());
        f.edit(Edit::Paste);
        assert_eq!(f.text(), "play.example.comandm");
        assert!(!f.edit(Edit::Insert('x')) && !f.edit(Edit::Insert(' ')));
    }

    #[test]
    fn long_texts_move_along() {
        let width = |t: &[char]| t.len() as f32;
        let mut f = field("abcdefghijklmnop");
        assert_eq!(f.view(5.0, width), 11..16);
        f.edit(LEFT);
        assert_eq!(f.view(5.0, width), 11..16);
        f.go(8, false);
        assert_eq!(f.view(5.0, width), 8..13);
        f.edit(Edit::Home { select: false });
        assert_eq!(f.view(5.0, width), 0..5);
        f.set("abc");
        assert_eq!(f.view(5.0, width), 0..3);
        f.edit(Edit::End { select: false });
        assert_eq!(f.view(5.0, width), 0..3);
    }
}
