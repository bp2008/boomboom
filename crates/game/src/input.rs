//! Turns gamepads and the keyboard into presses for the menus and inputs for the rules.

use crate::{
    field::Edit,
    menu::{Menu, Screen},
    players::{Control, Hand, Keys, Source, Sources, sit_down, slot_of, stand_up},
    round::Round,
    settings::Settings,
};
use bevy::{input::keyboard::{Key, KeyboardInput}, prelude::*};
use boomboom_net::{Names, PlayerName, is_allowed};
use boomboom_rules::{Dir, MAX_PLAYERS, PlayerInput};

/// Sticks rarely rest at exactly zero.
const DEAD_ZONE: f32 = 0.2;
const FACE_ZONE: f32 = 0.25;
const MENU_ZONE: f32 = 0.6;

/// In menus, seconds until a held direction repeats, and between repeats.
const REPEAT_AFTER: f32 = 0.4;
const REPEAT_EVERY: f32 = 0.07;
/// On the players' screen there are fewer steps to take.
const REPEAT_SLOWLY: f32 = 0.16;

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
    /// Confirms, in menus.
    Bomb,
    /// Lets go of the menus.
    Item,
    /// The menu button or Escape.
    Menu,
    /// The same as the bomb button in menus.
    Enter,
    Digit(u8),
    /// Of a name, just as it was typed.
    Text(char),
    Erase,
    /// In a text field.
    Edit(Edit),
    /// To the next thing on the screen, or the one before.
    Tab(bool),
    /// The mouse, on the selected line.
    Click,
    RightClick,
    /// Upwards?
    Wheel(bool),
    /// The first press of something new. It gets a player slot for that, and that is all.
    Join,
}

/// What one hand does with the menus, besides presses.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Reach {
    pub hand: Hand,
    /// Where to, up to a length of 1.
    pub push: Vec2,
    /// The bomb button, the item button, or their stand-ins.
    pub bomb: bool,
    pub item: bool,
}

/// What everybody is doing this frame.
#[derive(Resource, Default)]
pub struct Input {
    /// By player slot.
    pub players: [PlayerInput; MAX_PLAYERS],
    pub presses: Vec<(Hand, Press)>,
    /// Everybody whose hands are on something.
    pub reaches: Vec<Reach>,
    /// Who sits where. Changes at any time.
    pub seats: Sources,
    /// What those who hold something are called. Without an entry they have not said, and are called like
    /// whoever sat in their place last.
    names: Vec<(Source, PlayerName)>,
    /// Names belong to the slots instead, whoever sits there.
    pub by_slot: bool,
    /// The names of the slots, which are kept until the next time. Otherwise that is who sat there last.
    pub slot_names: Names,
    /// Slots of players at other computers.
    pub guests: [bool; MAX_PLAYERS],
    /// Who plays the current round. Stays the same until that is over.
    pub sources: Sources,
    /// Which gamepads are there.
    pub connected: [bool; MAX_PLAYERS],
    /// Who works the menus.
    pub control: Control,
    /// In the order of their first press. Before that they do not count, because some keyboards and
    /// mice also call themselves gamepads. A gamepad that comes back takes the first empty place.
    pads: Vec<Entity>,
    /// The slots of gamepads that are gone for now.
    homes: [Option<usize>; MAX_PLAYERS],
    /// Parts of the keyboard that have been used.
    pub keys: Vec<Keys>,
    /// Gamepads that have been seen with their stick at rest. Others may have it stuck.
    rested: Vec<Entity>,
    stick_was: [Option<Dir>; MAX_PLAYERS],
    /// The directions held in a menu, by whom, and when they repeat.
    repeat: Vec<(Hand, Dir, f32)>,
}

impl Input {
    /// Everything that somebody has used, whether or not it has a slot.
    pub fn known(&self) -> impl Iterator<Item = Source> {
        let pads = (0..MAX_PLAYERS).filter(|i| self.connected[*i]).map(Source::Pad);
        self.keys.iter().map(|k| Source::Keys(*k)).chain(pads)
    }
    /// Starts with the names that the slots had last time.
    pub fn with_names(settings: &Settings) -> Self {
        Input { by_slot: settings.names_by_slot, slot_names: settings.slot_names, ..default() }
    }
    /// Empty if they have none.
    pub fn name(&self, source: Source) -> PlayerName {
        if let Source::Bot(_, skill) = source {
            return PlayerName::new(skill.name());
        }
        let own = self.names.iter().find(|n| n.0 == source && !self.by_slot).map(|n| n.1);
        own.or_else(|| Some(self.slot_names[slot_of(&self.seats, source)?])).unwrap_or_default()
    }
    pub fn set_name(&mut self, source: Source, name: PlayerName) {
        if !source.is_person() {
            return;
        }
        if self.by_slot {
            if let Some(slot) = slot_of(&self.seats, source) {
                self.slot_names[slot] = name;
            }
            return;
        }
        self.forget_name(source);
        self.names.push((source, name));
        self.name_slots();
    }
    /// Whether it goes along with them, instead of being the one of their place.
    pub fn has_own_name(&self, source: Source) -> bool {
        self.names.iter().any(|n| n.0 == source)
    }
    /// As if whoever holds this had never said.
    pub fn forget_name(&mut self, source: Source) {
        self.names.retain(|n| n.0 != source);
    }
    /// Notes who sits where. Whoever has gone still counts, unless they sit somewhere else now.
    pub fn name_slots(&mut self) {
        if self.by_slot {
            return;
        }
        let own = |s: Option<Source>| self.names.iter().find(|n| Some(n.0) == s).map(|n| n.1);
        let own = self.seats.map(own);
        for (slot, kept) in self.slot_names.iter_mut().enumerate() {
            match own[slot] {
                Some(name) => *kept = name,
                None if own.iter().flatten().any(|n| n.is_same(kept)) => *kept = PlayerName::default(),
                None => {}
            }
        }
    }
    /// By slot, of those here.
    pub fn names(&self) -> Names {
        self.seats.map(|s| s.map_or(PlayerName::default(), |s| self.name(s)))
    }
    /// With bots.
    pub fn seated(&self) -> usize {
        self.seats.iter().flatten().count()
    }
    pub fn people(&self) -> usize {
        self.seats.iter().flatten().filter(|s| s.is_person()).count()
    }
    /// The same people as in an earlier copy of the game, unless somebody plays here already. Nobody has to press anything
    /// before they are back in their places.
    pub fn sit_again(&mut self, people: &Sources) {
        if self.people() > 0 {
            return;
        }
        let mut pads = self.pads.len()..MAX_PLAYERS;
        for (slot, source) in people.iter().enumerate() {
            let source = match source {
                Some(Source::Keys(keys)) => {
                    if !self.keys.contains(keys) {
                        self.keys.push(*keys);
                    }
                    Source::Keys(*keys)
                }
                // Gamepads get their numbers anew, in the order in which they are used.
                Some(Source::Pad(_)) => match pads.next() {
                    Some(pad) => Source::Pad(pad),
                    None => continue,
                },
                _ => continue,
            };
            self.seats[slot] = Some(source);
        }
    }
    /// Somebody has to play in a game with other computers.
    pub fn seat_somebody(&mut self) {
        if self.people() == 0 {
            self.meet(Keys::Wasd);
        }
    }
    fn meet(&mut self, keys: Keys) {
        self.keys.push(keys);
        sit_down(&mut self.seats, &self.guests, Source::Keys(keys));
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

/// What one device does.
#[derive(Default)]
struct Use {
    input: PlayerInput,
    /// For menus: the bomb, item and menu buttons were just pressed, and the first two are down.
    just: [bool; 3],
    down: [bool; 2],
    /// Just pushed in this direction, and still held there.
    moved: Vec<Dir>,
    held: Option<Dir>,
    push: Vec2,
}

fn use_keys(keys: &ButtonInput<KeyCode>, part: Keys) -> Use {
    let k = layout(part);
    let mut u = Use::default();
    for dir in Dir::ALL {
        let walk = k.walk[dir as usize].iter().copied();
        if keys.any_pressed(walk.clone()) {
            u.input.held[dir as usize] = true;
            u.held = Some(dir);
            u.push += toward(dir);
        }
        if keys.any_just_pressed(walk) {
            u.input.tapped = Some(dir);
            u.moved.push(dir);
        }
        if keys.pressed(k.face[dir as usize]) {
            u.input.face = Some(dir);
        }
    }
    u.just = [keys.any_just_pressed(k.bomb.iter().copied()), keys.any_just_pressed(k.item.iter().copied()), keys.just_pressed(k.menu)];
    u.down = [keys.any_pressed(k.bomb.iter().copied()), keys.any_pressed(k.item.iter().copied())];
    u
}

fn use_pad(pad: &Gamepad, stick_was: &mut Option<Dir>) -> Use {
    let mut u = Use::default();
    for dir in Dir::ALL {
        if pad.pressed(PAD[dir as usize]) {
            u.input.held[dir as usize] = true;
            u.held = Some(dir);
            u.push += toward(dir);
        }
        if pad.just_pressed(PAD[dir as usize]) {
            u.input.tapped = Some(dir);
            u.moved.push(dir);
        }
    }
    let stick = pad.left_stick();
    (u.input.stick_x, u.input.stick_y) = (walk_force(stick.x), walk_force(stick.y));
    if stick.length() > DEAD_ZONE {
        u.push += stick;
    }
    let push = pushed(stick, MENU_ZONE);
    if push != *stick_was {
        *stick_was = push;
        u.moved.extend(push);
    }
    u.held = push.or(u.held);
    u.input.face = pushed(pad.right_stick(), FACE_ZONE);
    let any = |list: &[GamepadButton], what: &dyn Fn(GamepadButton) -> bool| list.iter().any(|b| what(*b));
    let just = |b| pad.just_pressed(b);
    let down = |b| pad.pressed(b);
    u.just = [any(&BOMB_BUTTONS, &just), any(&ITEM_BUTTONS, &just), any(&MENU_BUTTONS, &just)];
    u.down = [any(&BOMB_BUTTONS, &down), any(&ITEM_BUTTONS, &down)];
    u
}

fn toward(dir: Dir) -> Vec2 {
    match dir {
        Dir::Up => Vec2::Y,
        Dir::Down => Vec2::NEG_Y,
        Dir::Left => Vec2::NEG_X,
        Dir::Right => Vec2::X,
    }
}

pub fn read(
    mut input: ResMut<Input>,
    keys: Res<ButtonInput<KeyCode>>,
    mut texts: MessageReader<KeyboardInput>,
    pads: Query<(Entity, &Gamepad)>,
    round: Res<Round>,
    menu: Res<Menu>,
    time: Res<Time<Real>>,
) {
    let input = &mut *input;
    input.players = default();
    input.presses.clear();
    input.reaches.clear();

    let new = join(input, &pads);
    for i in 0..MAX_PLAYERS {
        let is_there = input.pads.get(i).is_some_and(|e| pads.contains(*e));
        let source = Source::Pad(i);
        match (input.connected[i], is_there) {
            (true, false) => {
                input.homes[i] = slot_of(&input.seats, source);
                stand_up(&mut input.seats, source);
            }
            // Where it was before, if that is still free.
            (false, true) => match input.homes[i].take().filter(|h| input.seats[*h].is_none()) {
                Some(home) => input.seats[home] = Some(source),
                None => sit_down(&mut input.seats, &input.guests, source),
            },
            _ => {}
        }
        input.connected[i] = is_there;
    }
    let playing = menu.is_playing();
    let typing = menu.is_typing();
    let mut held: Vec<(Hand, Dir)> = vec![];

    desk(input, &keys, typing, &menu, &mut held);
    // These come as often as a key repeats, and put together, if it takes two for a letter.
    for typed in texts.read().filter(|t| t.state.is_pressed()) {
        if menu.is_editing() {
            input.presses.extend(edit(typed, &keys).into_iter().map(|e| (Hand::Desk, Press::Edit(e))));
        } else if !menu.is_naming() {
            continue;
        } else if typed.logical_key == Key::Backspace {
            input.presses.push((Hand::Desk, Press::Erase));
        } else if let Some(text) = &typed.text {
            input.presses.extend(text.chars().filter(|c| is_allowed(*c)).map(|c| (Hand::Desk, Press::Text(c))));
        }
    }

    let mut uses: Vec<(Source, Use, bool)> = vec![];
    for part in Keys::ALL {
        if typing && part == Keys::Numpad || menu.is_writing() {
            continue;
        }
        let u = use_keys(&keys, part);
        let is_new = !input.keys.contains(&part);
        if is_new {
            // During a round it is more likely that somebody missed a key.
            if playing || !(u.just.contains(&true) || !u.moved.is_empty()) {
                continue;
            }
            input.meet(part);
        }
        uses.push((Source::Keys(part), u, is_new));
    }
    for i in 0..input.pads.len() {
        let Ok((entity, pad)) = pads.get(input.pads[i]) else { continue };
        let u = use_pad(pad, &mut input.stick_was[i]);
        uses.push((Source::Pad(i), u, new.contains(&entity)));
    }
    // Between rounds there is nothing to mix up.
    if round.rules.is_none() || menu.is_choosing() {
        input.sources = input.seats;
    }

    for (source, u, is_new) in uses {
        let hand = Hand::Source(source);
        if is_new {
            input.presses.push((hand, Press::Join));
            continue;
        }
        let slot = slot_of(&input.sources, source);
        // During a round, only what somebody plays with works.
        if playing && slot.is_none() {
            continue;
        }
        if let Some(slot) = slot {
            let player = round.rules.as_ref().filter(|_| playing).and_then(|r| r.players.iter().zip(&round.slots).find(|(_, s)| **s == slot)).map(|(p, _)| p);
            let use_held = match player {
                Some(p) if p.is_werewolf() => u.down[0],
                // Both of them, to let go of it.
                Some(p) if p.item.kind.is_relic() => u.down[0] && u.down[1],
                _ => u.down[1],
            };
            input.players[slot] = PlayerInput { bomb: u.just[0], use_item: u.just[1], use_held, ..u.input };
        }
        input.presses.extend(u.moved.iter().map(|d| (hand, Press::Move(*d))));
        for (just, press) in u.just.into_iter().zip([Press::Bomb, Press::Item, Press::Menu]) {
            if just {
                input.presses.push((hand, press));
            }
        }
        held.extend(u.held.map(|d| (hand, d)));
        let reach = Reach { hand, push: u.push.clamp_length_max(1.0), bomb: u.down[0], item: u.down[1] };
        if reach.push != Vec2::ZERO || reach.bomb || reach.item {
            input.reaches.push(reach);
        }
    }

    let now = time.elapsed_secs();
    // Whoever has the menus counts, or if that is nobody, the first who holds a direction. On the players' screen all do.
    let is_for_all = menu.screen == Screen::Players;
    let held: Vec<(Hand, Dir)> = match input.control.holder() {
        _ if playing => vec![],
        _ if is_for_all => held,
        Some(holder) => held.into_iter().find(|h| h.0.owner(&input.seats) == holder.owner(&input.seats)).into_iter().collect(),
        None => held.into_iter().take(1).collect(),
    };
    let before = std::mem::take(&mut input.repeat);
    for (hand, dir) in held {
        let at = match before.iter().find(|b| (b.0, b.1) == (hand, dir)) {
            Some((.., at)) if now >= *at => {
                input.presses.push((hand, Press::Move(dir)));
                now + if is_for_all { REPEAT_SLOWLY } else { REPEAT_EVERY }
            }
            Some((.., at)) => *at,
            None => now + REPEAT_AFTER,
        };
        input.repeat.push((hand, dir, at));
    }

    for reach in &input.reaches {
        input.control.keep(reach.hand, &input.seats, now);
    }
    let connected = input.connected;
    input.control.expire(now, |hand| if let Hand::Source(Source::Pad(i)) = hand { connected[i] } else { true });
}

/// What a key does in a text field. These come as often as a key repeats, with what the keyboard makes of them
/// in every country.
fn edit(typed: &KeyboardInput, keys: &ButtonInput<KeyCode>) -> Vec<Edit> {
    let down = |a, b| keys.any_pressed([a, b]);
    let shift = down(KeyCode::ShiftLeft, KeyCode::ShiftRight);
    let alt = down(KeyCode::AltLeft, KeyCode::AltRight);
    let ctrl = if cfg!(target_os = "macos") { down(KeyCode::SuperLeft, KeyCode::SuperRight) } else { down(KeyCode::ControlLeft, KeyCode::ControlRight) };
    // Both together are how some keyboards write "@".
    let command = ctrl && !alt;
    let one = match (&typed.logical_key, typed.key_code) {
        (Key::ArrowLeft, _) => Some(Edit::Left { word: command, select: shift }),
        (Key::ArrowRight, _) => Some(Edit::Right { word: command, select: shift }),
        (Key::Home, _) => Some(Edit::Home { select: shift }),
        (Key::End, _) => Some(Edit::End { select: shift }),
        (Key::Backspace, _) => Some(Edit::Backspace { word: command }),
        (Key::Delete, _) if shift => Some(Edit::Cut),
        (Key::Delete, _) => Some(Edit::Delete { word: command }),
        (Key::Insert, _) if shift => Some(Edit::Paste),
        (Key::Insert, _) if command => Some(Edit::Copy),
        (Key::Character(c), code) if command => match (c.to_ascii_lowercase().as_str(), code) {
            ("a", _) => Some(Edit::SelectAll),
            ("c", _) => Some(Edit::Copy),
            ("x", _) => Some(Edit::Cut),
            ("v", _) => Some(Edit::Paste),
            ("z", _) => Some(Edit::Undo),
            // Where letters are others, the places of the keys still count.
            (_, KeyCode::KeyA) if !c.is_ascii() => Some(Edit::SelectAll),
            (_, KeyCode::KeyC) if !c.is_ascii() => Some(Edit::Copy),
            (_, KeyCode::KeyX) if !c.is_ascii() => Some(Edit::Cut),
            (_, KeyCode::KeyV) if !c.is_ascii() => Some(Edit::Paste),
            (_, KeyCode::KeyZ) if !c.is_ascii() => Some(Edit::Undo),
            _ => None,
        },
        _ => None,
    };
    if one.is_some() || command {
        return one.into_iter().collect();
    }
    typed.text.iter().flat_map(|t| t.chars()).filter(|c| !c.is_control()).map(Edit::Insert).collect()
}

/// Keys that belong to no player.
fn desk(input: &mut Input, keys: &ButtonInput<KeyCode>, typing: bool, menu: &Menu, held: &mut Vec<(Hand, Dir)>) {
    let (naming, editing) = (menu.is_naming(), menu.is_editing());
    let mut press = |press| input.presses.push((Hand::Desk, press));
    let alt = keys.any_pressed([KeyCode::AltLeft, KeyCode::AltRight]);
    const ENTER: [KeyCode; 3] = [KeyCode::Enter, KeyCode::NumpadEnter, KeyCode::Space];
    if keys.just_pressed(KeyCode::Escape) {
        press(Press::Menu);
    }
    // Space is a letter like any other there.
    let enter = if naming || editing { &ENTER[..2] } else { &ENTER }.iter().copied();
    if keys.any_just_pressed(enter) && !alt {
        press(Press::Enter);
    }
    if keys.just_pressed(KeyCode::Tab) && !alt {
        press(Press::Tab(keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight])));
    }
    // The other two move within the text.
    let arrows = ARROWS.into_iter().zip(Dir::ALL).filter(|(_, d)| !editing || matches!(d, Dir::Up | Dir::Down));
    for (key, dir) in arrows {
        if keys.just_pressed(key) {
            press(Press::Move(dir));
        }
        if keys.pressed(key) {
            held.push((Hand::Desk, dir));
        }
    }
    if typing && !naming && !editing {
        for (digit, either) in DIGITS.into_iter().enumerate() {
            if keys.any_just_pressed(either) {
                press(Press::Digit(digit as u8));
            }
        }
        if keys.just_pressed(KeyCode::Backspace) {
            press(Press::Erase);
        }
    }
    let is_down = keys.any_pressed(ENTER) && !alt;
    if is_down || keys.any_pressed(ARROWS) || editing && keys.get_pressed().next().is_some() {
        input.reaches.push(Reach { hand: Hand::Desk, push: Vec2::ZERO, bomb: is_down, item: false });
    }
}

/// Lets in gamepads whose buttons were pressed or whose stick was pushed, and returns them.
fn join(input: &mut Input, pads: &Query<(Entity, &Gamepad)>) -> Vec<Entity> {
    let buttons = [&BOMB_BUTTONS[..], &ITEM_BUTTONS, &MENU_BUTTONS, &PAD].concat();
    let mut new: Vec<Entity> = Vec::new();
    for (entity, pad) in pads {
        if input.pads.contains(&entity) {
            continue;
        }
        let stick = pad.left_stick();
        let is_pushed = pushed(stick, MENU_ZONE).is_some() && input.rested.contains(&entity);
        // Exactly zero is what it says before it has said anything.
        if stick != Vec2::ZERO && stick.length() < DEAD_ZONE && !input.rested.contains(&entity) {
            input.rested.push(entity);
        }
        if is_pushed || buttons.iter().any(|b| pad.just_pressed(*b)) {
            new.push(entity);
        }
    }
    new.sort();
    input.rested.retain(|e| !new.contains(e));
    for entity in &new {
        match input.pads.iter().position(|old| !pads.contains(*old)) {
            Some(empty) => input.pads[empty] = *entity,
            None if input.pads.len() < MAX_PLAYERS => input.pads.push(*entity),
            None => {}
        }
    }
    new
}
