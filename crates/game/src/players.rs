//! Who plays, and with what. Every player slot is one character, whether or not anybody uses it.

use boomboom_rules::MAX_PLAYERS;

/// A part of the keyboard that is enough for one player.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Keys {
    Wasd,
    Numpad,
    /// For keyboards without a numpad.
    Ijkl,
}

impl Keys {
    pub const ALL: [Keys; 3] = [Keys::Wasd, Keys::Numpad, Keys::Ijkl];

    pub fn name(self) -> &'static str {
        match self {
            Keys::Wasd => "Keyboard WASD",
            Keys::Numpad => "Keyboard Numpad",
            Keys::Ijkl => "Keyboard IJKL",
        }
    }
    /// One keyboard is for two players at most, and these two are both for the right hand.
    fn same_half(self, other: Keys) -> bool {
        (self == Keys::Wasd) == (other == Keys::Wasd)
    }
}

/// Something one player holds. Gamepads are numbered from 0 in the order they joined.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Source {
    Keys(Keys),
    Pad(usize),
}

/// The setting of one player slot.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Control {
    /// The next gamepad nobody else has. Without enough of those, a part of the keyboard.
    #[default]
    Auto,
    Nobody,
    Fixed(Source),
}

pub type Controls = [Control; MAX_PLAYERS];
/// What each slot is really played with. Slots with `None` do not take part.
pub type Sources = [Option<Source>; MAX_PLAYERS];

impl Control {
    fn clashes(self, other: Control) -> bool {
        match (self, other) {
            (Control::Fixed(Source::Keys(a)), Control::Fixed(Source::Keys(b))) => a.same_half(b),
            (Control::Fixed(a), Control::Fixed(b)) => a == b,
            _ => false,
        }
    }

    pub fn save(self) -> String {
        match self {
            Control::Auto => "auto".into(),
            Control::Nobody => "nobody".into(),
            Control::Fixed(Source::Keys(Keys::Wasd)) => "wasd".into(),
            Control::Fixed(Source::Keys(Keys::Numpad)) => "numpad".into(),
            Control::Fixed(Source::Keys(Keys::Ijkl)) => "ijkl".into(),
            Control::Fixed(Source::Pad(n)) => format!("gamepad{}", n + 1),
        }
    }

    pub fn load(text: &str) -> Option<Self> {
        Some(match text.trim() {
            "auto" => Control::Auto,
            "nobody" => Control::Nobody,
            "wasd" => Control::Fixed(Source::Keys(Keys::Wasd)),
            "numpad" => Control::Fixed(Source::Keys(Keys::Numpad)),
            "ijkl" => Control::Fixed(Source::Keys(Keys::Ijkl)),
            other => {
                let n: usize = other.strip_prefix("gamepad")?.parse().ok()?;
                Control::Fixed(Source::Pad(n.checked_sub(1).filter(|n| *n < MAX_PLAYERS)?))
            }
        })
    }
}

/// Gives `control` to a slot. Whoever had it before goes back to automatic.
pub fn assign(controls: &mut Controls, slot: usize, control: Control) {
    for other in controls.iter_mut() {
        if other.clashes(control) {
            *other = Control::Auto;
        }
    }
    controls[slot] = control;
}

/// The next choice for a slot, leaving out what other slots have.
pub fn next(controls: &Controls, slot: usize, pads: &[bool; MAX_PLAYERS], forward: bool) -> Control {
    let now = controls[slot];
    let mut choices = vec![Control::Auto, Control::Nobody];
    choices.extend(Keys::ALL.map(|k| Control::Fixed(Source::Keys(k))));
    choices.extend((0..MAX_PLAYERS).filter(|n| pads[*n]).map(|n| Control::Fixed(Source::Pad(n))));
    let taken = |c: &Control| controls.iter().enumerate().any(|(i, other)| i != slot && other.clashes(*c));
    choices.retain(|c| !taken(c));
    let place = choices.iter().position(|c| *c == now).unwrap_or(0);
    choices[(place + if forward { 1 } else { choices.len() - 1 }) % choices.len()]
}

/// Those on automatic get a part of the keyboard only while there are fewer than `least` players.
pub fn resolve(controls: &Controls, pads: &[bool; MAX_PLAYERS], least: usize) -> Sources {
    let mut sources: Sources = controls.map(|c| match c {
        Control::Fixed(Source::Pad(n)) if !pads[n] => None,
        Control::Fixed(source) => Some(source),
        _ => None,
    });
    let free = |sources: &Sources| (0..MAX_PLAYERS).find(|i| controls[*i] == Control::Auto && sources[*i].is_none());
    for n in (0..MAX_PLAYERS).filter(|n| pads[*n]) {
        if !sources.contains(&Some(Source::Pad(n)))
            && let Some(slot) = free(&sources)
        {
            sources[slot] = Some(Source::Pad(n));
        }
    }
    for keys in [Keys::Wasd, Keys::Numpad] {
        let taken = sources.iter().flatten().any(|s| matches!(s, Source::Keys(k) if k.same_half(keys)));
        if !taken
            && sources.iter().flatten().count() < least
            && let Some(slot) = free(&sources)
        {
            sources[slot] = Some(Source::Keys(keys));
        }
    }
    sources
}

#[cfg(test)]
mod tests {
    use super::*;
    use Control::*;

    const WASD: Source = Source::Keys(Keys::Wasd);
    const NUMPAD: Source = Source::Keys(Keys::Numpad);
    const IJKL: Source = Source::Keys(Keys::Ijkl);

    fn pads(n: usize) -> [bool; MAX_PLAYERS] {
        std::array::from_fn(|i| i < n)
    }
    fn playing(controls: &Controls, n: usize) -> Vec<(usize, Source)> {
        resolve(controls, &pads(n), 2).into_iter().enumerate().filter_map(|(i, s)| Some((i, s?))).collect()
    }

    #[test]
    fn automatic_prefers_gamepads() {
        let auto = Controls::default();
        assert_eq!(playing(&auto, 0), [(0, WASD), (1, NUMPAD)]);
        assert_eq!(playing(&auto, 1), [(0, Source::Pad(0)), (1, WASD)]);
        assert_eq!(playing(&auto, 2), [(0, Source::Pad(0)), (1, Source::Pad(1))]);
        assert_eq!(playing(&auto, 8).len(), 8);
    }

    #[test]
    fn one_person_is_enough_to_play_with_other_computers() {
        let playing = |n| resolve(&Controls::default(), &pads(n), 1).into_iter().flatten().collect::<Vec<_>>();
        assert_eq!((playing(0), playing(1)), (vec![WASD], vec![Source::Pad(0)]));
        assert_eq!(playing(3).len(), 3);
    }

    #[test]
    fn slots_can_be_chosen_freely() {
        let mut c = Controls::default();
        assign(&mut c, 0, Nobody);
        assign(&mut c, 2, Fixed(Source::Pad(1)));
        assign(&mut c, 5, Fixed(IJKL));
        assert_eq!(playing(&c, 2), [(1, Source::Pad(0)), (2, Source::Pad(1)), (5, IJKL)]);
        // Without the gamepads there are only two halves of a keyboard.
        assert_eq!(playing(&c, 0), [(1, WASD), (5, IJKL)]);
    }

    #[test]
    fn nothing_is_used_twice() {
        let mut c = Controls::default();
        assign(&mut c, 0, Fixed(NUMPAD));
        assign(&mut c, 1, Fixed(IJKL));
        assert_eq!((c[0], c[1]), (Auto, Fixed(IJKL)));
        assign(&mut c, 2, Fixed(Source::Pad(0)));
        assign(&mut c, 3, Fixed(Source::Pad(0)));
        assert_eq!((c[2], c[3]), (Auto, Fixed(Source::Pad(0))));
    }

    #[test]
    fn choices_go_round_both_ways() {
        let mut c = Controls::default();
        assign(&mut c, 1, Fixed(WASD));
        let mut seen = vec![];
        for _ in 0..5 {
            seen.push(c[0]);
            c[0] = next(&c, 0, &pads(1), true);
        }
        assert_eq!(seen, [Auto, Nobody, Fixed(NUMPAD), Fixed(IJKL), Fixed(Source::Pad(0))]);
        assert_eq!((c[0], next(&c, 0, &pads(1), false)), (Auto, Fixed(Source::Pad(0))));
    }

    #[test]
    fn survives_saving() {
        for control in [Auto, Nobody, Fixed(WASD), Fixed(NUMPAD), Fixed(IJKL), Fixed(Source::Pad(7))] {
            assert_eq!(Control::load(&control.save()), Some(control));
        }
        assert_eq!([Control::load("gamepad0"), Control::load("gamepad9"), Control::load("x")], [None; 3]);
    }
}
