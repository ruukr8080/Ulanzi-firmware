use super::Event::{self, Mapped, Pass};
use crate::model::{
    shortcut_codes, Action, Input, Media, Modifier as ShortcutModifier, Mouse, MouseTarget, Profile,
};
use anyhow::{bail, ensure, Result};
use evdev::{
    EventSummary, InputEvent, KeyCode as K, KeyEvent, RelativeAxisCode as R, RelativeAxisEvent,
    SynchronizationCode,
};
use std::collections::BTreeMap;

const WHEEL_UNITS_PER_STEP: i32 = 120;

const MEDIA: [(Media, K); 6] = [
    (Media::Up, K::KEY_VOLUMEUP),
    (Media::Down, K::KEY_VOLUMEDOWN),
    (Media::Mute, K::KEY_MUTE),
    (Media::Prev, K::KEY_PREVIOUSSONG),
    (Media::Play, K::KEY_PLAYPAUSE),
    (Media::Next, K::KEY_NEXTSONG),
];

#[derive(PartialEq, Eq, PartialOrd, Ord)]
enum Signal {
    Keys(Vec<K>),
    Wheel(i8),
}

fn mouse_code(button: Mouse) -> K {
    match button {
        Mouse::Left => K::BTN_LEFT,
        Mouse::Right => K::BTN_RIGHT,
        Mouse::Middle => K::BTN_MIDDLE,
        Mouse::Side1 => K::BTN_SIDE,
        Mouse::Side2 => K::BTN_EXTRA,
        Mouse::Side3 => K::BTN_FORWARD,
        Mouse::Side4 => K::BTN_BACK,
    }
}

pub(super) fn mouse_keys() -> evdev::AttributeSet<K> {
    MouseTarget::ALL
        .into_iter()
        .filter_map(|target| match target {
            MouseTarget::Click(button) => Some(mouse_code(button)),
            MouseTarget::WheelUp | MouseTarget::WheelDown => None,
        })
        .chain(ShortcutModifier::ALL.map(|m| K(m.code())))
        .collect()
}

fn signal(action: &Action) -> Result<Signal> {
    let keys = match action {
        Action::Shortcut(chord) => shortcut_codes(chord)?.into_iter().map(K).collect(),
        Action::Click(button) => vec![mouse_code(*button)],
        Action::Media(m) => vec![MEDIA.iter().find(|(a, _)| a == m).unwrap().1],
        Action::Wheel(dir @ (-1 | 1)) => return Ok(Signal::Wheel(*dir)),
        _ => bail!("가상 입력으로 지원하지 않는 동작"),
    };
    Ok(Signal::Keys(keys))
}

fn key_reports(keys: &[K]) -> [Vec<InputEvent>; 2] {
    [
        keys.iter().map(|k| *KeyEvent::new(*k, 1)).collect(),
        keys.iter().rev().map(|k| *KeyEvent::new(*k, 0)).collect(),
    ]
}

pub(super) fn frames(action: &Action) -> Result<Vec<Vec<InputEvent>>> {
    // Modified mouse actions are output-only, never physical signal routes.
    if let Action::ModifiedMouse { modifiers, target } = action {
        ShortcutModifier::validate_mouse_chord(modifiers)?;
        let keys: Vec<_> = modifiers.iter().map(|m| K(m.code())).collect();
        let [down, up] = key_reports(&keys);
        let mut reports = vec![down];
        reports.extend(frames(&target.action(vec![]))?);
        reports.push(up);
        return Ok(reports);
    }
    Ok(match signal(action)? {
        // Two representations of the same detent, followed by one SYN_REPORT.
        Signal::Wheel(dir) => vec![vec![
            *RelativeAxisEvent::new(R::REL_WHEEL, dir.into()),
            *RelativeAxisEvent::new(R::REL_WHEEL_HI_RES, i32::from(dir) * WHEEL_UNITS_PER_STEP),
        ]],
        Signal::Keys(keys) => key_reports(&keys).into(),
    })
}

#[derive(PartialEq)]
enum Modifier {
    Pending,
    Consumed,
    Forwarded,
}

fn modifier(key: K) -> Option<K> {
    Some(match key {
        K::KEY_RIGHTCTRL | K::KEY_LEFTCTRL => K::KEY_LEFTCTRL,
        K::KEY_RIGHTALT | K::KEY_LEFTALT => K::KEY_LEFTALT,
        K::KEY_RIGHTSHIFT | K::KEY_LEFTSHIFT => K::KEY_LEFTSHIFT,
        K::KEY_RIGHTMETA | K::KEY_LEFTMETA => K::KEY_LEFTMETA,
        _ => return None,
    })
}

pub(super) struct Codec {
    routes: BTreeMap<Signal, Input>,
    // Remember the press decision until the main key is released, even if
    // Ctrl is released first. None means an unrecognized raw key.
    held: BTreeMap<K, Option<Input>>,
    modifiers: Vec<(InputEvent, Modifier)>,
    remainder: i32,
}

impl Codec {
    pub fn new(profile: &Profile) -> Result<Self> {
        let mut routes = BTreeMap::new();
        for (name, action) in &profile.signals {
            let input = match name.as_str() {
                "cw" => Input::Turn(1),
                "ccw" => Input::Turn(-1),
                _ => Input::Down(name.clone()),
            };
            let mut source = signal(action)?;
            if let Signal::Keys(keys) = &mut source {
                let main = keys.len() - 1;
                keys[..main].sort_unstable();
            }
            routes
                .entry(source)
                .and_modify(|route| *route = Input::Raw(action.clone()))
                .or_insert(input);
        }
        // A previously recognized default may no longer be assigned. Keep
        // it in the ordered engine stream without guessing a button.
        for action in Profile::default().signals.into_values() {
            routes.entry(signal(&action)?).or_insert(Input::Raw(action));
        }
        Ok(Self {
            routes,
            held: BTreeMap::new(),
            modifiers: vec![],
            remainder: 0,
        })
    }

    pub fn frame(&mut self, events: &[InputEvent], out: &mut Vec<Event>) -> Result<()> {
        let coarse = events.iter().any(|e| {
            matches!(
                e.destructure(),
                EventSummary::RelativeAxis(_, R::REL_WHEEL, _)
            )
        });
        for &event in events {
            match event.destructure() {
                EventSummary::Synchronization(_, SynchronizationCode::SYN_DROPPED, _) => {
                    bail!("D100H 입력이 유실되어 연결을 다시 확인합니다")
                }
                EventSummary::Key(_, key, value) => self.key(event, key, value, out),
                EventSummary::RelativeAxis(_, R::REL_WHEEL, delta) => {
                    self.remainder = 0;
                    self.wheel(delta, out)?;
                }
                // A report can contain both representations of the same turn.
                EventSummary::RelativeAxis(_, R::REL_WHEEL_HI_RES, delta) => {
                    if !coarse {
                        ensure!(
                            delta.unsigned_abs() <= 64 * WHEEL_UNITS_PER_STEP as u32,
                            "휠 입력 범위 오류"
                        );
                        self.remainder += delta;
                        self.wheel(self.remainder / WHEEL_UNITS_PER_STEP, out)?;
                        self.remainder %= WHEEL_UNITS_PER_STEP;
                    }
                }
                EventSummary::RelativeAxis(_, _, _) => self.passthrough(event, out),
                _ => {}
            }
        }
        Ok(())
    }

    fn wheel(&self, delta: i32, out: &mut Vec<Event>) -> Result<()> {
        ensure!(delta.unsigned_abs() <= 64, "휠 입력 범위 오류");
        let dir = delta.signum() as i8;
        let input = self
            .routes
            .get(&Signal::Wheel(dir))
            .cloned()
            .unwrap_or(Input::Raw(Action::Wheel(dir)));
        for _ in 0..delta.unsigned_abs() {
            out.push(Mapped(input.clone()));
            if let Input::Down(button) = &input {
                out.push(Mapped(Input::Up(button.clone())));
            }
        }
        Ok(())
    }

    fn passthrough(&mut self, event: InputEvent, out: &mut Vec<Event>) {
        // A held Dial button may have consumed Ctrl. Don't reapply that
        // modifier to unrelated pointer motion or clicks.
        for (down, state) in &mut self.modifiers {
            if *state == Modifier::Pending
                || (*state == Modifier::Consumed && !super::for_pointer(&event))
            {
                *state = Modifier::Forwarded;
                out.push(Pass(*down));
            }
        }
        out.push(Pass(event));
    }

    fn key(&mut self, event: InputEvent, k: K, value: i32, out: &mut Vec<Event>) {
        if modifier(k).is_some() {
            // Delay modifiers until the chord is known. Keep the original
            // events in press order for chords that aren't Dial controls.
            let pos = self
                .modifiers
                .iter()
                .position(|(down, _)| down.code() == k.0);
            match (value, pos) {
                (1, None) => self.modifiers.push((event, Modifier::Pending)),
                (0, Some(index)) => match self.modifiers.remove(index) {
                    (_, Modifier::Forwarded) => out.push(Pass(event)),
                    (down, Modifier::Pending) => out.extend([Pass(down), Pass(event)]),
                    (_, Modifier::Consumed) => {}
                },
                _ => {}
            }
            return;
        }
        match value {
            1 if !self.held.contains_key(&k) => {
                let media = MEDIA.iter().find(|(_, key)| *key == k);
                let chord = media.is_none() && !(K::BTN_LEFT..=K::BTN_TASK).contains(&k);
                let mut keys = vec![];
                if chord {
                    keys.extend(
                        self.modifiers
                            .iter()
                            .filter_map(|(down, _)| modifier(K(down.code()))),
                    );
                    keys.sort_unstable();
                    keys.dedup();
                }
                keys.push(k);
                let input = self.routes.get(&Signal::Keys(keys)).cloned();
                if let Some(i) = &input {
                    if chord {
                        for (_, state) in &mut self.modifiers {
                            if *state == Modifier::Pending {
                                *state = Modifier::Consumed;
                            }
                        }
                    }
                    out.push(Mapped(i.clone()));
                } else {
                    self.passthrough(event, out);
                }
                self.held.insert(k, input);
            }
            2 => match self.held.get(&k) {
                Some(Some(
                    i @ (Input::Turn(_) | Input::Raw(Action::Media(Media::Up | Media::Down))),
                )) => out.push(Mapped(i.clone())),
                Some(None) => self.passthrough(event, out),
                _ => {}
            },
            0 => match self.held.remove(&k) {
                Some(Some(Input::Down(button))) => out.push(Mapped(Input::Up(button))),
                Some(None) => self.passthrough(event, out),
                _ => {}
            },
            _ => {}
        }
    }
}
