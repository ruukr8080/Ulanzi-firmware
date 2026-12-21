//! Shared language for the editor, Studio converter and the device owner.
use anyhow::{bail, ensure, Result};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};

pub const CONTROLS: [&str; 10] = ["cw", "ccw", "tap", "b1", "b2", "b3", "b4", "b5", "b6", "b7"];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Mouse {
    Left,
    Middle,
    Right,
    Side1,
    Side2,
    Side3,
    Side4,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum MouseTarget {
    Click(Mouse),
    WheelUp,
    WheelDown,
}

impl MouseTarget {
    pub const ALL: [Self; 9] = [
        Self::Click(Mouse::Left),
        Self::Click(Mouse::Right),
        Self::Click(Mouse::Middle),
        Self::WheelUp,
        Self::WheelDown,
        Self::Click(Mouse::Side1),
        Self::Click(Mouse::Side2),
        Self::Click(Mouse::Side3),
        Self::Click(Mouse::Side4),
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Click(Mouse::Left) => "왼쪽 클릭",
            Self::Click(Mouse::Middle) => "가운데 클릭",
            Self::Click(Mouse::Right) => "오른쪽 클릭",
            Self::Click(Mouse::Side1) => "사이드 버튼 1",
            Self::Click(Mouse::Side2) => "사이드 버튼 2",
            Self::Click(Mouse::Side3) => "사이드 버튼 3",
            Self::Click(Mouse::Side4) => "사이드 버튼 4",
            Self::WheelUp => "휠 위",
            Self::WheelDown => "휠 아래",
        }
    }

    /// Bare mouse actions share the existing profile format and signal identity.
    pub fn action(self, modifiers: Vec<Modifier>) -> Action {
        if !modifiers.is_empty() {
            return Action::ModifiedMouse {
                modifiers,
                target: self,
            };
        }
        match self {
            Self::Click(button) => Action::Click(button),
            Self::WheelUp => Action::Wheel(1),
            Self::WheelDown => Action::Wheel(-1),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Modifier {
    Ctrl,
    Alt,
    Shift,
    Super,
}

impl Modifier {
    pub const ALL: [Self; 4] = [Self::Ctrl, Self::Alt, Self::Shift, Self::Super];

    pub(crate) fn validate_mouse_chord(modifiers: &[Self]) -> Result<()> {
        ensure!(
            (1..=Self::ALL.len()).contains(&modifiers.len()),
            "마우스 보조 키 개수 오류"
        );
        for (i, key) in modifiers.iter().enumerate() {
            ensure!(!modifiers[..i].contains(key), "중복된 보조 키");
        }
        Ok(())
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Ctrl => "Ctrl",
            Self::Alt => "Alt",
            Self::Shift => "Shift",
            Self::Super => "Super",
        }
    }

    pub fn code(self) -> u16 {
        match self {
            Self::Ctrl => 29,
            Self::Alt => 56,
            Self::Shift => 42,
            Self::Super => 125,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Media {
    Up,
    Down,
    Mute,
    Prev,
    Play,
    Next,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Window {
    Maximize,
    SwapLeft,
    SwapRight,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Action {
    Pass,
    Ignore,
    Shortcut(String),
    Wheel(i8),
    Click(Mouse),
    ModifiedMouse {
        modifiers: Vec<Modifier>,
        target: MouseTarget,
    },
    Media(Media),
    Layer(usize),
    TogglePin,
    Launch(String),
    Window(Window),
    Workspace(i8),
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Input {
    Down(String),
    Up(String),
    Turn(i8),
    /// A dedicated press-and-turn report, independent of button down/up.
    HeldTurn(i8),
    Raw(Action),
}

#[derive(Clone, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Layer {
    pub name: String,
    pub apps: Vec<String>,
    pub bindings: BTreeMap<String, Action>,
    pub momentary: BTreeMap<String, usize>,
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub disabled_momentary: BTreeSet<String>,
}
impl Layer {
    pub fn new(name: &str) -> Self {
        Self {
            name: name.into(),
            ..Self::default()
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Profile {
    pub version: u32,
    pub layers: Vec<Layer>,
    pub active: usize,
    pub pinned: bool,
    pub device: Option<String>,
    pub signals: BTreeMap<String, Action>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Page {
    pub name: String,
    pub rows: Vec<Row>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub source: String,
    pub key: Option<String>,
    pub action: Option<Action>,
    pub reason: Option<String>,
}

impl Default for Profile {
    fn default() -> Self {
        use Action::{Media as M, Shortcut as S};
        let shortcut = |s: &str| S(s.to_owned());
        let signals: BTreeMap<_, _> = CONTROLS
            .into_iter()
            .map(String::from)
            .zip([
                M(Media::Up),
                M(Media::Down),
                M(Media::Mute),
                shortcut("Ctrl+C"),
                shortcut("Ctrl+V"),
                M(Media::Prev),
                M(Media::Play),
                M(Media::Next),
                shortcut("Ctrl+Y"),
                shortcut("Ctrl+Z"),
            ])
            .collect();
        let mut base = Layer::new("기본");
        base.bindings = signals.clone();
        let mut browser = Layer::new("브라우저");
        browser.apps = vec![
            "firefox".into(),
            "org.mozilla.firefox".into(),
            "chromium".into(),
            "google-chrome".into(),
        ];
        for (k, c) in [("b4", "Ctrl+T"), ("b6", "Ctrl+PgUp"), ("b7", "Ctrl+PgDown")] {
            browser.bindings.insert(k.into(), shortcut(c));
        }
        let mut code = Layer::new("코드");
        code.apps = vec![
            "code".into(),
            "code-oss".into(),
            "com.visualstudio.code".into(),
        ];
        for (k, c) in [
            ("cw", "Ctrl+Y"),
            ("ccw", "Ctrl+Z"),
            ("b1", "Ctrl+Shift+P"),
            ("b4", "Ctrl+F"),
        ] {
            code.bindings.insert(k.into(), shortcut(c));
        }
        let mut music = Layer::new("음악");
        music.apps = vec!["spotify".into(), "com.spotify.client".into()];
        for (k, a) in [
            ("tap", Media::Play),
            ("b1", Media::Prev),
            ("b2", Media::Next),
        ] {
            music.bindings.insert(k.into(), M(a));
        }
        Self {
            version: 1,
            layers: vec![base, browser, code, music],
            active: 1,
            pinned: false,
            device: None,
            signals,
        }
    }
}

pub fn valid_input(key: &str) -> bool {
    match key.split_once('-') {
        Some((control, gesture)) => {
            CONTROLS[2..].contains(&control) && matches!(gesture, "dbl" | "long" | "cw" | "ccw")
        }
        None => CONTROLS.contains(&key),
    }
}
pub fn input_label(key: &str) -> String {
    let (u, g) = key.split_once('-').unwrap_or((key, ""));
    let first = match u {
        "cw" => "시계 방향".into(),
        "ccw" => "반시계 방향".into(),
        "tap" => "다이얼 누름".into(),
        _ => format!("버튼 {}", u.trim_start_matches('b')),
    };
    let suffix = match g {
        "dbl" => "두 번 누르기",
        "long" => "길게 누르기",
        "cw" => "누른 채 시계 방향",
        "ccw" => "누른 채 반시계 방향",
        _ => return first,
    };
    format!("{first} · {suffix}")
}
impl Profile {
    pub fn binding(&self, l: usize, k: &str) -> Option<&Action> {
        self.layers
            .get(l)?
            .bindings
            .get(k)
            .or_else(|| self.layers.first()?.bindings.get(k))
    }
    pub fn resolve(&self, l: usize, k: &str) -> Action {
        self.binding(l, k).cloned().unwrap_or(Action::Pass)
    }
    pub fn momentary(&self, l: usize, k: &str) -> Option<usize> {
        let layer = self.layers.get(l)?;
        if layer.disabled_momentary.contains(k) {
            return None;
        }
        layer
            .momentary
            .get(k)
            .or_else(|| self.layers.first()?.momentary.get(k))
            .copied()
    }
    pub fn validate(&self) -> Result<()> {
        ensure!(self.version == 1, "지원하지 않는 프로필 버전");
        let n = self.layers.len();
        ensure!(
            (1..=64).contains(&n) && self.active < n,
            "잘못된 레이어 번호"
        );
        if let Some(id) = &self.device {
            ensure!(
                id.len() == 17
                    && id.split(':').count() == 6
                    && id
                        .split(':')
                        .all(|s| s.len() == 2 && s.bytes().all(|b| b.is_ascii_hexdigit())),
                "장치 주소를 확인하세요"
            );
        }
        ensure!(
            self.signals.len() == CONTROLS.len(),
            "원래 장치 신호가 부족합니다"
        );
        for key in CONTROLS {
            let a = self
                .signals
                .get(key)
                .ok_or_else(|| anyhow::anyhow!("알 수 없는 입력"))?;
            ensure!(
                matches!(
                    a,
                    Action::Shortcut(_) | Action::Click(_) | Action::Media(_) | Action::Wheel(_)
                ),
                "잘못된 장치 신호"
            );
            a.validate(n)?;
        }
        let mut ids = std::collections::HashSet::new();
        for (index, layer) in self.layers.iter().enumerate() {
            ensure!(
                !layer.name.trim().is_empty() && layer.name.len() <= 256,
                "레이어 이름을 확인하세요"
            );
            for id in &layer.apps {
                ensure!(
                    !id.trim().is_empty()
                        && id.trim() == id
                        && id.len() <= 256
                        && ids.insert(id.to_ascii_lowercase()),
                    "앱 ID가 중복되었거나 올바르지 않습니다"
                );
            }
            for (k, a) in &layer.bindings {
                ensure!(valid_input(k), "잘못된 입력 {k}");
                a.validate(n)?;
            }
            for (k, &target) in &layer.momentary {
                ensure!(
                    CONTROLS[2..].contains(&k.as_str()) && target < n,
                    "임시 레이어를 확인하세요"
                );
            }
            for k in &layer.disabled_momentary {
                ensure!(
                    index != 0
                        && CONTROLS[2..].contains(&k.as_str())
                        && !layer.momentary.contains_key(k),
                    "임시 레이어 해제 설정을 확인하세요"
                );
            }
        }
        Ok(())
    }
}
impl Action {
    pub fn validate(&self, layer_count: usize) -> Result<()> {
        match self {
            Self::Shortcut(s) => {
                shortcut_codes(s)?;
            }
            Self::ModifiedMouse { modifiers, .. } => Modifier::validate_mouse_chord(modifiers)?,
            Self::Wheel(v) => ensure!(matches!(v, -1 | 1), "휠 방향 오류"),
            Self::Layer(i) => ensure!(*i < layer_count, "레이어 번호 오류"),
            Self::Launch(path) => ensure!(
                Path::new(path).is_absolute()
                    && !path.contains(char::is_control)
                    && path.len() <= 4096,
                "실행 파일 경로 오류"
            ),
            Self::Workspace(i) => ensure!((-1..=9).contains(i), "작업공간 번호 오류"),
            _ => (),
        }
        Ok(())
    }
    pub fn label(&self) -> String {
        match self {
            Self::Pass => "장치 신호 그대로",
            Self::Ignore => "입력 무시",
            Self::Shortcut(s) => return s.clone(),
            Self::Wheel(1) => MouseTarget::WheelUp.label(),
            Self::Wheel(_) => MouseTarget::WheelDown.label(),
            Self::Click(m) => MouseTarget::Click(*m).label(),
            Self::ModifiedMouse { modifiers, target } => {
                return modifiers
                    .iter()
                    .map(|m| m.label())
                    .chain([target.label()])
                    .collect::<Vec<_>>()
                    .join("+");
            }
            Self::Media(m) => match m {
                Media::Up => "음량 높이기",
                Media::Down => "음량 낮추기",
                Media::Mute => "음소거 전환",
                Media::Prev => "이전 곡",
                Media::Play => "재생 / 일시정지",
                Media::Next => "다음 곡",
            },
            Self::Layer(i) => return format!("레이어 {}", i.saturating_add(1)),
            Self::TogglePin => "레이어 고정 전환",
            Self::Launch(path) => {
                return format!(
                    "{} 열기",
                    Path::new(path)
                        .file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                )
            }
            Self::Window(w) => match w {
                Window::Maximize => "최대화 전환",
                Window::SwapLeft => "왼쪽 타일 교환",
                Window::SwapRight => "오른쪽 타일 교환",
            },
            Self::Workspace(-1) => "이전 작업공간",
            Self::Workspace(0) => "다음 작업공간",
            Self::Workspace(i) => return format!("작업공간 {i}"),
        }
        .into()
    }
}

pub fn shortcut_codes(chord: &str) -> Result<Vec<u16>> {
    ensure!(chord.len() <= 48, "단축키가 너무 깁니다");
    let mut parts = chord.split('+');
    let key = parts.next_back().unwrap_or_default();
    let mut codes = vec![];
    for m in parts {
        let code = Modifier::ALL
            .into_iter()
            .find(|key| key.label() == m)
            .ok_or_else(|| anyhow::anyhow!("지원하지 않는 보조 키"))?
            .code();
        ensure!(!codes.contains(&code), "중복된 보조 키");
        codes.push(code);
    }
    let code = match key {
        "Space" => 57,
        "Enter" => 28,
        "Esc" => 1,
        "Tab" => 15,
        "Backspace" => 14,
        "PgUp" => 104,
        "PgDown" => 109,
        "Left" => 105,
        "Right" => 106,
        "Up" => 103,
        "Down" => 108,
        "Home" => 102,
        "End" => 107,
        "Delete" => 111,
        _ if key.len() == 1 => {
            let (idx, start) = [
                ("1234567890", 2),
                ("QWERTYUIOP", 16),
                ("ASDFGHJKL", 30),
                ("ZXCVBNM", 44),
            ]
            .into_iter()
            .find_map(|(row, base)| row.find(key).map(|n| (n, base)))
            .ok_or_else(|| anyhow::anyhow!("지원하지 않는 키"))?;
            start + idx as u16
        }
        _ if key.starts_with('F') => {
            let n = key[1..].parse::<u16>()?;
            match n {
                1..=10 => 58 + n,
                11..=12 => 76 + n,
                13..=24 => 170 + n,
                _ => bail!("지원하지 않는 기능 키"),
            }
        }
        _ => bail!("지원하지 않는 키"),
    };
    codes.push(code);
    Ok(codes)
}
impl Action {
    pub fn same_signal(&self, other: &Self) -> bool {
        if self == other {
            return true;
        }
        let (Self::Shortcut(a), Self::Shortcut(b)) = (self, other) else {
            return false;
        };
        let normalized = |s: &str| -> Option<Vec<u16>> {
            let mut codes = shortcut_codes(s).ok()?;
            let last = codes.len() - 1;
            codes[..last].sort_unstable();
            Some(codes)
        };
        normalized(a).is_some_and(|a| Some(a) == normalized(b))
    }
}
