//! Pure D100H gesture recognition. The caller supplies monotonic milliseconds.
use crate::model::{Action, Input, Profile, CONTROLS};

const DOUBLE_MS: u64 = 300;
const LONG_MS: u64 = 500;

pub struct Engine {
    profile: Profile,
    focused: Option<String>,
    held: Vec<Press>,
    pending: Vec<Pending>,
}

// Keep the originating layer even when focus changes before the release.
struct Press {
    key: String,
    layer: usize,
    momentary: Option<usize>,
    turns: [Option<Action>; 2],
    long: Option<Action>,
    long_at: u64,
    tap: Tap,
}

enum Tap {
    Send(Action),
    WaitForSecond,
    Consumed,
}

struct Pending {
    key: String,
    layer: usize,
    due: u64,
}

impl Press {
    fn can_modify(&self) -> bool {
        self.momentary.is_some() || self.turns.iter().any(Option::is_some)
    }

    fn long_due(&self, now: u64) -> bool {
        now >= self.long_at && self.long.is_some() && !matches!(self.tap, Tap::Consumed)
    }

    fn take_long(&mut self, now: u64) -> Option<Action> {
        if !self.long_due(now) {
            return None;
        }
        let action = self.long.take()?;
        self.tap = Tap::Consumed;
        Some(action)
    }
}

impl Engine {
    pub fn new(profile: Profile) -> Self {
        Self {
            profile,
            focused: None,
            held: Vec::new(),
            pending: Vec::new(),
        }
    }

    pub fn pinned(&self) -> bool {
        self.profile.pinned
    }

    pub fn active(&self) -> usize {
        self.held
            .iter()
            .rev()
            .find_map(|p| p.momentary)
            .unwrap_or(self.profile.active)
    }

    /// The first observation after applying a manual selection anchors that selection.
    pub fn focus(&mut self, app: &str) {
        let app = app.trim();
        // Neuzot may briefly have no focused window during a same-app switch.
        if app.is_empty() {
            return;
        }
        match &self.focused {
            None => self.focused = Some(app.into()),
            Some(old) if !old.eq_ignore_ascii_case(app) => self.sync_focus(app),
            _ => {}
        }
    }

    /// At daemon startup match the current app without waiting for a switch.
    pub fn sync_focus(&mut self, app: &str) {
        let app = app.trim();
        if self
            .focused
            .as_ref()
            .is_some_and(|old| !old.eq_ignore_ascii_case(app))
        {
            // Held modifiers still apply until release, but a tap or long press
            // started in another app must never be delivered to this one.
            self.pending.clear();
            for press in &mut self.held {
                press.tap = Tap::Consumed;
            }
        }
        self.focused = Some(app.into());
        self.follow_app();
    }

    fn follow_app(&mut self) {
        if let (false, Some(app)) = (self.profile.pinned, &self.focused) {
            self.profile.active = self
                .profile
                .layers
                .iter()
                .position(|layer| layer.apps.iter().any(|id| id.eq_ignore_ascii_case(app)))
                .unwrap_or(0);
        }
    }

    pub fn disconnect(&mut self) {
        self.held.clear();
        self.pending.clear();
    }

    pub fn feed(&mut self, input: Input, now: u64) -> Vec<Action> {
        let mut out = self.tick(now);
        match input {
            Input::Down(key) => self.down(key, now, &mut out),
            Input::Up(key) => self.up(&key, now, &mut out),
            Input::Turn(1) => self.turn(0, &mut out),
            Input::Turn(-1) => self.turn(1, &mut out),
            Input::HeldTurn(1) => self.held_turn(0, &mut out),
            Input::HeldTurn(-1) => self.held_turn(1, &mut out),
            Input::Raw(
                a @ (Action::Shortcut(_) | Action::Media(_) | Action::Click(_) | Action::Wheel(_)),
            ) => out.push(a),
            _ => {}
        }
        out
    }

    pub(crate) fn timer_due(&self, now: u64) -> bool {
        self.pending.iter().any(|p| now >= p.due)
            || self.held.iter().any(|p| !p.can_modify() && p.long_due(now))
    }

    pub fn tick(&mut self, now: u64) -> Vec<Action> {
        let mut ready = Vec::new();
        self.pending.retain(|p| {
            if now < p.due {
                return true;
            }
            ready.push((p.due, p.key.clone(), self.profile.resolve(p.layer, &p.key)));
            false
        });
        for press in &mut self.held {
            // A late turn can still supersede a long press right up to release.
            if !press.can_modify() {
                if let Some(action) = press.take_long(now) {
                    ready.push((press.long_at, press.key.clone(), action));
                }
            }
        }
        ready.sort_by_key(|(due, ..)| *due);
        let mut out = Vec::new();
        for (_, key, action) in ready {
            self.dispatch(&key, action, &mut out);
        }
        out
    }

    fn down(&mut self, key: String, now: u64, out: &mut Vec<Action>) {
        if !CONTROLS[2..].contains(&key.as_str()) || self.held.iter().any(|p| p.key == key) {
            return;
        }
        let layer = self.use_layer();
        let gesture = |suffix: &str| {
            self.profile
                .binding(layer, &format!("{key}-{suffix}"))
                .cloned()
        };
        let mut long = gesture("long");
        let tap = match gesture("dbl") {
            None => Tap::Send(self.profile.resolve(layer, &key)),
            Some(double) => {
                if let Some(i) = self
                    .pending
                    .iter()
                    .position(|p| p.key == key && p.layer == layer)
                {
                    self.pending.remove(i);
                    long = None;
                    Tap::Send(double)
                } else {
                    Tap::WaitForSecond
                }
            }
        };
        let mut press = Press {
            momentary: self.profile.momentary(layer, &key),
            turns: [gesture("cw"), gesture("ccw")],
            key,
            layer,
            long,
            long_at: now.saturating_add(LONG_MS),
            tap,
        };
        if !press.can_modify() && press.long.is_none() {
            if let Tap::Send(action) = press.tap {
                self.dispatch(&press.key, action, out);
                press.tap = Tap::Consumed;
            }
        }
        self.held.push(press);
    }

    fn up(&mut self, key: &str, now: u64, out: &mut Vec<Action>) {
        let Some(i) = self.held.iter().position(|p| p.key == key) else {
            return;
        };
        let mut press = self.held.remove(i);
        if let Some(action) = press.take_long(now) {
            self.dispatch(key, action, out);
            return;
        }
        match press.tap {
            Tap::Send(action) => self.dispatch(key, action, out),
            Tap::WaitForSecond => self.pending.push(Pending {
                key: press.key,
                layer: press.layer,
                due: now.saturating_add(DOUBLE_MS),
            }),
            Tap::Consumed => {}
        }
    }

    // Only an input that actually uses the temporary layer suppresses its tap.
    fn use_layer(&mut self) -> usize {
        if let Some(press) = self.held.iter_mut().rfind(|p| p.momentary.is_some()) {
            press.tap = Tap::Consumed;
        }
        self.active()
    }

    fn turn(&mut self, direction: usize, out: &mut Vec<Action>) {
        let key = CONTROLS[direction];
        let held = self.held.iter_mut().rev().find_map(|press| {
            let action = press.turns[direction].clone()?;
            press.tap = Tap::Consumed;
            Some(action)
        });
        let action = held.unwrap_or_else(|| {
            let layer = self.use_layer();
            self.profile.resolve(layer, key)
        });
        self.dispatch(key, action, out);
    }

    fn held_turn(&mut self, direction: usize, out: &mut Vec<Action>) {
        let layer = self.use_layer();
        let key = CONTROLS[direction];
        let gesture = ["tap-cw", "tap-ccw"][direction];
        let action = self
            .profile
            .binding(layer, gesture)
            .cloned()
            .unwrap_or_else(|| self.profile.resolve(layer, key));
        self.dispatch(key, action, out);
    }

    fn dispatch(&mut self, key: &str, action: Action, out: &mut Vec<Action>) {
        match action {
            Action::Pass => out.extend(self.profile.signals.get(key).cloned()),
            Action::Ignore => {}
            Action::Layer(i) => self.profile.active = i,
            Action::TogglePin => {
                self.profile.pinned = !self.profile.pinned;
                self.follow_app();
            }
            action => out.push(action),
        }
    }
}

#[cfg(test)]
mod tests;
