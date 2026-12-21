#[derive(Clone, Default)]
pub(super) struct Selection {
    pub key: String,
    pub cols: [usize; 2],
    pub matrix: bool,
    pub pinned_layer: Option<usize>,
}

pub fn rotation(control: &str) -> bool {
    matches!(control, "cw" | "ccw")
}
pub fn unit(key: &str) -> &str {
    key.split('-').next().unwrap_or(key)
}

impl Selection {
    pub fn cell(&mut self, layer: usize, key: &str) {
        if !self.cols.contains(&layer) {
            self.cols = [0, if layer == 0 { self.cols[1] } else { layer }];
        }
        self.key = key.to_string();
    }
    pub fn input_key(&self, control: &str) -> String {
        if !rotation(control) {
            if let Some((_, suffix)) = self.key.split_once('-') {
                return format!("{control}-{suffix}");
            }
        }
        control.to_owned()
    }
}
use crate::model::*;
use anyhow::{ensure, Result};

#[derive(Clone, Debug, PartialEq)]
pub enum Pick {
    Inherit,
    Direct(Action),
    Held(Option<usize>),
    InheritHeld,
}
impl Pick {
    pub fn held(p: &Profile, l: usize, k: &str) -> Self {
        let layer = &p.layers[l];
        match layer.momentary.get(k) {
            Some(&i) => Self::Held(Some(i)),
            None if l == 0 || layer.disabled_momentary.contains(k) => Self::Held(None),
            None => Self::InheritHeld,
        }
    }

    pub fn accepts(&self, l: usize, k: &str) -> bool {
        match self {
            Self::Inherit => l != 0 || k.contains('-'),
            Self::Held(_) => CONTROLS[2..].contains(&k),
            Self::InheritHeld => l != 0 && CONTROLS[2..].contains(&k),
            Self::Direct(_) => true,
        }
    }
    pub fn label(&self, p: &Profile) -> String {
        match self {
            Self::Inherit => "기본값 상속".into(),
            Self::Held(Some(i)) => format!("누르는 동안 {}", p.layers[*i].name),
            Self::Held(None) => "임시 레이어 해제".into(),
            Self::InheritHeld => "임시 기본값 상속".into(),
            Self::Direct(Action::Layer(i)) => format!("{} 레이어", p.layers[*i].name),
            Self::Direct(a) => a.label(),
        }
    }
}
pub struct Editor {
    pub draft: Profile,
    pub selected: Selection,
    pub history: Vec<(Profile, Selection)>,
    pub msg: String,
    pub trial_hit: Option<bool>,
    pub dedicated: bool,
}
impl Editor {
    pub fn new(draft: Profile) -> Self {
        let mut selected = Selection {
            key: "cw".into(),
            cols: [0, 1],
            matrix: false,
            pinned_layer: draft.pinned.then_some(draft.active),
        };
        selected.cell(draft.active, "cw");
        Self {
            draft,
            selected,
            history: vec![],
            msg: String::new(),
            trial_hit: None,
            dedicated: false,
        }
    }
    pub fn trial(&self) -> Self {
        Self {
            selected: self.selected.clone(),
            trial_hit: Some(false),
            dedicated: self.dedicated,
            ..Self::new(self.pending_profile().into_owned())
        }
    }
    /// The tab is the edit target. Applying or testing must preserve a different pinned layer.
    pub fn pending_profile(&self) -> std::borrow::Cow<'_, Profile> {
        let mut p = std::borrow::Cow::Borrowed(&self.draft);
        if let Some(target) = self.selected.pinned_layer {
            if target != self.draft.active {
                p.to_mut().active = target;
            }
        }
        p
    }
    pub fn input_key(&self, k: &str) -> String {
        if self.trial_hit.is_some() && unit(&self.selected.key) != k {
            k.to_owned()
        } else {
            self.selected.input_key(k)
        }
    }
    pub fn select(&mut self, l: usize, k: &str) {
        self.draft.active = l;
        self.selected.cell(l, k);
        self.msg.clear();
    }
    pub fn set(&mut self, p: Profile) {
        if p == self.draft {
            return;
        }
        if self.history.len() == 40 {
            self.history.remove(0);
        }
        self.history
            .push((std::mem::replace(&mut self.draft, p), self.selected.clone()));
        self.selected.pinned_layer = if self.draft.pinned {
            Some(self.selected.pinned_layer.unwrap_or(self.draft.active))
        } else {
            None
        };
        self.msg.clear();
    }
    pub fn undo(&mut self) {
        if let Some((p, s)) = self.history.pop() {
            self.draft = p;
            self.selected = s;
            self.msg = "한 단계 되돌렸습니다.".into();
        }
    }
    pub fn pair(&mut self) {
        let mut p = self.draft.clone();
        let map = &mut p.layers[p.active].bindings;
        map.insert("cw".into(), Action::Wheel(1));
        map.insert("ccw".into(), Action::Wheel(-1));
        self.set(p);
    }
    pub fn assign(&mut self, l: usize, k: &str, pick: Pick) {
        if !pick.accepts(l, k) {
            self.msg = "이 조작에는 지정할 수 없습니다.".into();
            return;
        }
        let mut p = self.draft.clone();
        p.active = l;
        let layer = &mut p.layers[l];
        match pick {
            Pick::Direct(a) => {
                layer.bindings.insert(k.into(), a);
            }
            Pick::Inherit => {
                layer.bindings.remove(k);
            }
            Pick::Held(Some(i)) => {
                layer.disabled_momentary.remove(k);
                layer.momentary.insert(k.into(), i);
            }
            Pick::Held(None) | Pick::InheritHeld => {
                layer.momentary.remove(k);
                if l != 0 && matches!(pick, Pick::Held(None)) {
                    layer.disabled_momentary.insert(k.into());
                } else {
                    layer.disabled_momentary.remove(k);
                }
            }
        }
        self.set(p);
        self.select(l, k);
    }
}

pub struct Import {
    pub pages: Vec<Page>,
    pub page: usize,
    pub checked: Vec<bool>,
    pub target: Option<usize>,
    pub name: String,
    previous: std::collections::BTreeMap<usize, (String, Vec<bool>)>,
}
impl Import {
    pub fn new(pages: Vec<Page>) -> Self {
        let mut s = Self {
            pages,
            page: 0,
            checked: Vec::new(),
            target: None,
            name: String::new(),
            previous: Default::default(),
        };
        s.initialize();
        s
    }
    pub fn switch(&mut self, i: usize) {
        self.previous.insert(
            self.page,
            (
                std::mem::take(&mut self.name),
                std::mem::take(&mut self.checked),
            ),
        );
        self.page = i;
        if let Some((name, checked)) = self.previous.remove(&i) {
            self.name = name;
            self.checked = checked;
        } else {
            self.initialize();
        }
    }
    fn initialize(&mut self) {
        let page = &self.pages[self.page];
        self.name = page.name.clone();
        self.checked = page
            .rows
            .iter()
            .map(|r| {
                r.reason.is_none()
                    && r.key.is_some()
                    && r.action.is_some()
                    && page.rows.iter().filter(|other| r.key == other.key).count() == 1
            })
            .collect();
    }
    pub fn merge(&self, e: &mut Editor) -> Result<()> {
        let mut p = e.draft.clone();
        let i = self.target.unwrap_or_else(|| {
            p.layers.push(Layer::new(self.name.trim()));
            p.layers.len() - 1
        });
        let mut chosen = std::collections::BTreeMap::new();
        for (r, _) in self.pages[self.page]
            .rows
            .iter()
            .zip(&self.checked)
            .filter(|(_, b)| **b)
        {
            let (Some(k), Some(a)) = (&r.key, &r.action) else {
                anyhow::bail!("입력과 동작을 선택하세요.")
            };
            ensure!(
                !matches!(a, Action::Launch(_)),
                "앱은 이 PC에서 직접 선택하세요."
            );
            ensure!(
                chosen.insert(k.clone(), a.clone()).is_none(),
                "{}에 한 항목만 선택하세요.",
                input_label(k)
            );
        }
        let key = chosen
            .keys()
            .next()
            .ok_or_else(|| anyhow::anyhow!("가져올 항목을 선택하세요."))?
            .clone();
        p.layers[i].bindings.extend(chosen);
        p.active = i;
        p.validate()?;
        e.set(p);
        e.select(i, &key);
        Ok(())
    }
}

type Signals = std::collections::BTreeMap<String, Action>;
pub fn duplicate(map: &Signals, k: &str) -> Option<&'static str> {
    CONTROLS
        .into_iter()
        .find(|&other| other != k && map[other].same_signal(&map[k]))
}
pub fn held_turn(key: &str) -> Option<&str> {
    key.split_once('-')
        .map(|(_, suffix)| suffix)
        .filter(|s| rotation(s))
}
pub fn signal_label(p: &Profile, key: &str) -> String {
    let first = p.signals[unit(key)].label();
    if let Some(turn) = held_turn(key) {
        format!("{first} + {}", p.signals[turn].label())
    } else {
        first
    }
}
pub fn pulse_button(p: &Profile, key: &str) -> bool {
    !rotation(unit(key)) && matches!(p.signals[unit(key)], Action::Wheel(_))
}
pub fn proposed_signals(p: &Profile, layer: usize) -> Signals {
    let mut result = p.signals.clone();
    for k in &CONTROLS[3..] {
        let Some(a) = p.binding(layer, k) else {
            continue;
        };
        match a {
            Action::Shortcut(s)
                if matches!(s.as_str(), "Ctrl+C" | "Ctrl+V" | "Ctrl+Z" | "Ctrl+Y") => {}
            Action::Media(Media::Play | Media::Mute | Media::Prev | Media::Next) => (),
            _ => continue,
        }
        result.insert((*k).into(), a.clone());
    }
    result
}

// Exercise the production recognizer with a virtual clock. No dispatch to the device or PC.
pub fn simulate(e: &mut Editor, k: &str, app: &str) -> Vec<Action> {
    let mut engine = crate::engine::Engine::new(e.draft.clone());
    engine.focus(app);
    let (u, g) = k.split_once('-').unwrap_or((k, ""));
    // A collision bypasses only the ambiguous signal. The other half of a
    // held turn may still emit a normal press or a normal turn on its own.
    let signals = &e.draft.signals;
    let input = |control: &str| {
        if !e.dedicated && duplicate(signals, control).is_some() {
            Input::Raw(signals[control].clone())
        } else if rotation(control) {
            Input::Turn(if control == "cw" { 1 } else { -1 })
        } else {
            Input::Down(control.to_owned())
        }
    };
    let held_dial = e.dedicated && u == "tap" && rotation(g);
    let first = if held_dial {
        Input::HeldTurn(if g == "cw" { 1 } else { -1 })
    } else {
        input(u)
    };
    let mut out = engine.feed(first.clone(), 0);
    let button = matches!(first, Input::Down(_));
    let pulse = button
        && if e.dedicated {
            u == "tap"
        } else {
            pulse_button(&e.draft, u)
        };
    if pulse {
        out.extend(engine.feed(Input::Up(u.into()), 0));
    }
    if rotation(g) && !held_dial {
        out.extend(engine.feed(input(g), 20));
    }
    if button && !pulse {
        out.extend(engine.feed(Input::Up(u.into()), if g == "long" { 800 } else { 50 }));
    }
    if g == "dbl" {
        out.extend(engine.feed(first, 140));
        if button {
            out.extend(engine.feed(Input::Up(u.into()), if pulse { 140 } else { 190 }));
        }
    }
    out.extend(engine.tick(1400));
    e.draft.active = engine.active();
    e.draft.pinned = engine.pinned();
    out
}
