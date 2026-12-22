//! Turns gamepads and the keyboard into presses for the menus and inputs for the rules.

use crate::{
    menu::{Menu, Screen},
    players::{Keys, Source, Sources, resolve},
    round::Round,
    settings::Settings,
};
use bevy::{input::keyboard::Key, prelude::*};
use boomboom_rules::{Dir, MAX_PLAYERS, PlayerInput};

/// Sticks rarely rest at exactly zero.
const DEAD_ZONE: f32 = 0.2;
const FACE_ZONE: f32 = 0.25;
const MENU_ZONE: f32 = 0.6;

/// In menus, seconds until a held direction repeats, and between repeats.
const REPEAT_AFTER: f32 = 0.4;
const REPEAT_EVERY: f32 = 0.07;

struct Layout {
    /// In the order of [`Dir::ALL`].
    walk: [&'static [KeyCode]; 4],
    face: [KeyCode; 4],
    bomb: &'static [KeyCode],
    item: &'static [KeyCode],
    menu: KeyCode,
}

const fn layout(keys: Keys) -> Layout {
    use KeyCode::*;
    match keys {
        Keys::Wasd => Layout {
            walk: [&[KeyW], &[KeyS], &[KeyA], &[KeyD]],
            face: [KeyZ, KeyX, KeyC, KeyV],
            bomb: &[KeyQ],
            item: &[KeyE],
            menu: KeyR,
        },
        Keys::Numpad => Layout {
            walk: [&[Numpad8], &[Numpad5], &[Numpad4], &[Numpad6]],
            face: [NumpadMultiply, Numpad2, Numpad1, Numpad3],
            bomb: &[Numpad7, Numpad0],
            item: &[Numpad9, NumpadDecimal],
            menu: NumpadAdd,
        },
        Keys::Ijkl => Layout {
            walk: [&[KeyI], &[KeyK], &[KeyJ], &[KeyL]],
            face: [KeyB, KeyN, KeyM, Comma],
            bomb: &[KeyU],
            item: &[KeyO],
            menu: KeyP,
        },
    }
}
const ARROWS: [KeyCode; 4] = [KeyCode::ArrowUp, KeyCode::ArrowDown, KeyCode::ArrowLeft, KeyCode::ArrowRight];
const DIGITS: [[KeyCode; 2]; 10] = {
    use KeyCode::*;
    [
        [Digit0, Numpad0],
        [Digit1, Numpad1],
        [Digit2, Numpad2],
        [Digit3, Numpad3],
        [Digit4, Numpad4],
        [Digit5, Numpad5],
        [Digit6, Numpad6],
        [Digit7, Numpad7],
        [Digit8, Numpad8],
        [Digit9, Numpad9],
    ]
};

const BOMB_BUTTONS: [GamepadButton; 3] = [GamepadButton::South, GamepadButton::East, GamepadButton::RightTrigger];
const ITEM_BUTTONS: [GamepadButton; 3] = [GamepadButton::West, GamepadButton::North, GamepadButton::LeftTrigger];
const MENU_BUTTONS: [GamepadButton; 2] = [GamepadButton::Start, GamepadButton::Select];
const PAD: [GamepadButton; 4] =
    [GamepadButton::DPadUp, GamepadButton::DPadDown, GamepadButton::DPadLeft, GamepadButton::DPadRight];

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Press {
    Move(Dir),
    Bomb(Source),
    Item(Source),
    /// The menu button, and the player slot it belongs to if there is one.
    Menu(Option<usize>),
    /// Enter: the bomb button in menus, and "next round" once a round is over.
    Enter,
    Digit(u8),
    /// The dot or colon of an address.
    Mark(char),
    Erase,
    /// The mouse, on the selected line.
    Click,
    RightClick,
    /// Upwards?
    Wheel(bool),
}

/// What everybody is doing this frame.
#[derive(Resource, Default)]
pub struct Input {
    /// By player slot.
    pub players: [PlayerInput; MAX_PLAYERS],
    pub presses: Vec<Press>,
    /// Who plays with what. Stays the same during a round.
    pub sources: Sources,
    /// Other computers take part as well, so one person here is enough.
    pub is_online: bool,
    /// Which gamepads are there.
    pub connected: [bool; MAX_PLAYERS],
    /// In the order of their first press. Before that they do not count, because some keyboards and
    /// mice also call themselves gamepads. A gamepad that comes back takes the first empty place.
    pads: Vec<Entity>,
    stick_was: [Option<Dir>; MAX_PLAYERS],
    /// The direction held in a menu, and when it repeats.
    repeat: Option<(Dir, f32)>,
}

impl Input {
    /// Changes how many people are expected here.
    pub fn set_online(&mut self, is_online: bool, settings: &Settings) {
        self.is_online = is_online;
        self.find_sources(settings);
    }
    pub fn find_sources(&mut self, settings: &Settings) {
        self.sources = resolve(&settings.controls, &self.connected, if self.is_online { 1 } else { 2 });
    }
}

/// The direction a stick is pushed furthest, if far enough.
fn pushed(stick: Vec2, zone: f32) -> Option<Dir> {
    let (across, up) = (stick.x.abs(), stick.y.abs());
    if across.max(up) < zone {
        None
    } else if up > across {
        Some(if stick.y > 0.0 { Dir::Up } else { Dir::Down })
    } else {
        Some(if stick.x > 0.0 { Dir::Right } else { Dir::Left })
    }
}

fn walk_force(v: f32) -> i8 {
    if v.abs() > DEAD_ZONE { (v.clamp(-1.0, 1.0) * 100.0).round() as i8 } else { 0 }
}

#[allow(clippy::too_many_arguments)]
pub fn read(
    mut input: ResMut<Input>,
    keys: Res<ButtonInput<KeyCode>>,
    letters: Res<ButtonInput<Key>>,
    pads: Query<(Entity, &Gamepad)>,
    settings: Res<Settings>,
    round: Res<Round>,
    menu: Res<Menu>,
    time: Res<Time<Real>>,
) {
    let input = &mut *input;
    input.players = default();
    input.presses.clear();

    let new = join(input, &pads);
    input.connected = std::array::from_fn(|i| input.pads.get(i).is_some_and(|e| pads.contains(*e)));
    if round.rules.is_none() {
        input.find_sources(&settings);
    }
    let sources = input.sources;
    let slot_of = |source: Source| sources.iter().position(|s| *s == Some(source));
    let playing = menu.is_playing();
    let typing = menu.is_typing();
    let mut held = None;

    let alt = keys.any_pressed([KeyCode::AltLeft, KeyCode::AltRight]);
    if keys.just_pressed(KeyCode::Escape) {
        input.presses.push(Press::Menu(None));
    }
    if keys.any_just_pressed([KeyCode::Enter, KeyCode::NumpadEnter, KeyCode::Space]) && !alt {
        input.presses.push(Press::Enter);
    }
    for (key, dir) in ARROWS.into_iter().zip(Dir::ALL) {
        if keys.just_pressed(key) {
            input.presses.push(Press::Move(dir));
        }
        if keys.pressed(key) {
            held = Some(dir);
        }
    }
    if typing {
        for (digit, either) in DIGITS.into_iter().enumerate() {
            if keys.any_just_pressed(either) {
                input.presses.push(Press::Digit(digit as u8));
            }
        }
        for key in letters.get_just_pressed() {
            // Numpads have a comma in some countries.
            match key {
                Key::Character(c) if c == "." || c == "," => input.presses.push(Press::Mark('.')),
                Key::Character(c) if c == ":" => input.presses.push(Press::Mark(':')),
                _ => {}
            }
        }
        if keys.just_pressed(KeyCode::Backspace) {
            input.presses.push(Press::Erase);
        }
    }

    for part in Keys::ALL {
        let source = Source::Keys(part);
        let slot = slot_of(source);
        // In menus everything works, during a round only what somebody plays with.
        if (playing && slot.is_none()) || (typing && part == Keys::Numpad) {
            continue;
        }
        let k = layout(part);
        let mut p = PlayerInput::default();
        for dir in Dir::ALL {
            let walk = k.walk[dir as usize].iter().copied();
            if keys.any_pressed(walk.clone()) {
                p.held[dir as usize] = true;
                held = Some(dir);
            }
            if keys.any_just_pressed(walk) {
                p.tapped = Some(dir);
                input.presses.push(Press::Move(dir));
            }
            if keys.pressed(k.face[dir as usize]) {
                p.face = Some(dir);
            }
        }
        p.use_held = keys.any_pressed(k.item.iter().copied());
        if keys.any_just_pressed(k.bomb.iter().copied()) {
            p.bomb = true;
            input.presses.push(Press::Bomb(source));
        }
        if keys.any_just_pressed(k.item.iter().copied()) {
            p.use_item = true;
            input.presses.push(Press::Item(source));
        }
        if keys.just_pressed(k.menu) {
            input.presses.push(Press::Menu(slot));
        }
        if let Some(slot) = slot {
            input.players[slot] = p;
        }
    }

    for i in 0..input.pads.len() {
        let Ok((entity, pad)) = pads.get(input.pads[i]) else { continue };
        let source = Source::Pad(i);
        let slot = slot_of(source);
        if new.contains(&entity) {
            // That press was for joining, or for joining as the selected player.
            if menu.screen == Screen::Players && BOMB_BUTTONS.iter().any(|b| pad.just_pressed(*b)) {
                input.presses.push(Press::Bomb(source));
            }
            continue;
        }
        if playing && slot.is_none() {
            continue;
        }
        let mut p = PlayerInput::default();
        for dir in Dir::ALL {
            if pad.pressed(PAD[dir as usize]) {
                p.held[dir as usize] = true;
                held = Some(dir);
            }
            if pad.just_pressed(PAD[dir as usize]) {
                p.tapped = Some(dir);
                input.presses.push(Press::Move(dir));
            }
        }
        let stick = pad.left_stick();
        (p.stick_x, p.stick_y) = (walk_force(stick.x), walk_force(stick.y));
        let push = pushed(stick, MENU_ZONE);
        if push != input.stick_was[i] {
            input.stick_was[i] = push;
            input.presses.extend(push.map(Press::Move));
        }
        held = push.or(held);
        p.face = pushed(pad.right_stick(), FACE_ZONE);
        p.use_held = ITEM_BUTTONS.iter().any(|b| pad.pressed(*b));
        if BOMB_BUTTONS.iter().any(|b| pad.just_pressed(*b)) {
            p.bomb = true;
            input.presses.push(Press::Bomb(source));
        }
        if ITEM_BUTTONS.iter().any(|b| pad.just_pressed(*b)) {
            p.use_item = true;
            input.presses.push(Press::Item(source));
        }
        if MENU_BUTTONS.iter().any(|b| pad.just_pressed(*b)) {
            input.presses.push(Press::Menu(slot));
        }
        if let Some(slot) = slot {
            input.players[slot] = p;
        }
    }

    let now = time.elapsed_secs();
    input.repeat = match (held.filter(|_| !playing), input.repeat) {
        (Some(dir), Some((before, at))) if dir == before => {
            if now >= at {
                input.presses.push(Press::Move(dir));
                Some((dir, now + REPEAT_EVERY))
            } else {
                input.repeat
            }
        }
        (Some(dir), _) => Some((dir, now + REPEAT_AFTER)),
        (None, _) => None,
    };
}

/// Lets in gamepads whose buttons were pressed, and returns them.
fn join(input: &mut Input, pads: &Query<(Entity, &Gamepad)>) -> Vec<Entity> {
    let buttons = [&BOMB_BUTTONS[..], &ITEM_BUTTONS, &MENU_BUTTONS, &PAD].concat();
    let mut new: Vec<Entity> = Vec::new();
    for (entity, pad) in pads {
        if !input.pads.contains(&entity) && buttons.iter().any(|b| pad.just_pressed(*b)) {
            new.push(entity);
        }
    }
    new.sort();
    for entity in &new {
        match input.pads.iter().position(|old| !pads.contains(*old)) {
            Some(empty) => input.pads[empty] = *entity,
            None if input.pads.len() < MAX_PLAYERS => input.pads.push(*entity),
            None => {}
        }
    }
    new
}
