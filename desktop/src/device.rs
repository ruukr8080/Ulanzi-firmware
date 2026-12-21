//! Only the selected Bluetooth Dial's keyboard and mouse are input sources.
mod codec;
#[cfg(test)]
mod tests;
mod vendor;

use crate::model::{Action, Input, Profile};
use anyhow::{bail, ensure, Context, Result};
use codec::{frames, mouse_keys, Codec};
use evdev::{
    raw_stream::RawDevice, uinput::VirtualDevice, AttributeSet, BusType, EventSummary, EventType,
    InputEvent, InputId, KeyCode as K, RelativeAxisCode as R, SynchronizationCode as Syn,
};
use std::{
    collections::BTreeMap,
    fs, io,
    os::unix::fs::OpenOptionsExt,
    path::{Path, PathBuf},
    time::{Duration, SystemTime},
};

const KEYBOARD_NAME: &str = "Ulanzi Dial Keyboard";
const MOUSE_NAME: &str = "Ulanzi Dial Mouse";

pub struct DeviceInfo {
    pub id: String,
    pub name: String,
    keyboard: PathBuf,
    mouse: PathBuf,
}

pub fn discover() -> Result<Vec<DeviceInfo>> {
    scan(Path::new("/sys/class/input"))
}

fn scan(root: &Path) -> Result<Vec<DeviceInfo>> {
    let mut pairs = BTreeMap::<String, [Vec<PathBuf>; 2]>::new();
    for entry in fs::read_dir(root)
        .context("입력 장치 목록을 읽을 수 없습니다")?
        .flatten()
    {
        let Ok(file) = entry.file_name().into_string() else {
            continue;
        };
        if !file
            .strip_prefix("event")
            .is_some_and(|n| n.parse::<u32>().is_ok())
        {
            continue;
        }
        // Nodes can disappear between reads. An incomplete pair isn't selectable.
        let sys = entry.path().join("device");
        let read = |key: &str| fs::read_to_string(sys.join(key)).unwrap_or_default();
        let role = match read("name").trim_end() {
            KEYBOARD_NAME => 0,
            MOUSE_NAME => 1,
            _ => continue,
        };
        let id = read("uniq").trim().to_ascii_uppercase();
        if read("id/bustype").trim() != "0005"
            || id.len() != 17
            || !id
                .split(':')
                .all(|b| b.len() == 2 && b.bytes().all(|c| c.is_ascii_hexdigit()))
            || id == "00:00:00:00:00:00"
            || id == "FF:FF:FF:FF:FF:FF"
        {
            continue;
        }
        pairs.entry(id).or_default()[role].push(Path::new("/dev/input").join(file));
    }
    // Keep a single Dial's label short, but never conflate two paired Dials.
    let display_start = if pairs.len() > 1 { 0 } else { 12 };
    let mut result = vec![];
    for (id, [mut keyboards, mut mice]) in pairs {
        if keyboards.len() == 1 && mice.len() == 1 {
            result.push(DeviceInfo {
                name: format!("Ulanzi Dial · {}", &id[display_start..]),
                id,
                keyboard: keyboards.remove(0),
                mouse: mice.remove(0),
            });
        }
    }
    Ok(result)
}

fn matches_node(id: &str, role: &str, name: &str, bus: BusType, uniq: &str) -> bool {
    bus == BusType::BUS_BLUETOOTH && role == name && id.eq_ignore_ascii_case(uniq)
}

// Closing evdev descriptors releases EVIOCGRAB, including on partial failure.
fn grab_pair<T>(
    mut handles: [T; 2],
    mut grab: impl FnMut(&mut T) -> io::Result<()>,
) -> Result<[T; 2]> {
    for handle in &mut handles {
        grab(handle)
            .context("D100H 독점 실패 · xremap 등 다른 입력 처리기의 D100H 설정을 확인하세요")?;
    }
    Ok(handles)
}

fn select(id: Option<&str>, devices: Vec<DeviceInfo>) -> Result<DeviceInfo> {
    let id = id.context("먼저 D100H를 선택하세요")?;
    devices
        .into_iter()
        .find(|d| d.id.eq_ignore_ascii_case(id))
        .context("선택한 D100H의 Bluetooth 연결 대기 중")
}

fn endpoint(id: &str, role: &str, path: &Path) -> Result<RawDevice> {
    let file = fs::OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NONBLOCK | libc::O_NOFOLLOW)
        .open(path)
        .with_context(|| format!("{role} 입력 권한과 연결을 확인하세요"))?;
    let device = RawDevice::from_fd(file.into())?;
    ensure!(
        matches_node(
            id,
            role,
            device.name().unwrap_or_default(),
            device.input_id().bus_type(),
            device.unique_name().unwrap_or_default()
        ),
        "D100H 주소나 장치 이름이 달라 입력을 중지했습니다"
    );
    ensure!(
        device.get_key_state()?.iter().next().is_none(),
        "D100H에서 누른 키를 놓으면 다시 연결합니다"
    );
    Ok(device)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    Mapped(Input),
    Pass(InputEvent),
}

pub struct Capture(Option<Session>);

struct Session {
    sources: [RawDevice; 2],
    dial: DeviceInfo,
    vendor: Option<vendor::Vendor>,
    next_probe: u64,
    vendor_unavailable: bool,
    reports: Reports,
    codec: Codec,
    output: Output,
}

impl Capture {
    pub fn open(profile: &Profile) -> Result<Self> {
        profile.validate()?;
        let codec = Codec::new(profile)?;
        let d = select(profile.device.as_deref(), discover()?)?;
        // Check both opened fds before grabbing either. The event numbers in
        // sysfs can already have been reassigned by the time open() returns.
        let mut sources = grab_pair(
            [
                endpoint(&d.id, KEYBOARD_NAME, &d.keyboard)?,
                endpoint(&d.id, MOUSE_NAME, &d.mouse)?,
            ],
            RawDevice::grab,
        )?;
        for source in &mut sources {
            // Don't replay events that other clients saw before EVIOCGRAB.
            match source.fetch_events() {
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => {}
                Err(e) => return Err(e.into()),
                Ok(_) => bail!("D100H 입력이 끝난 뒤 다시 연결합니다"),
            }
            ensure!(
                source.get_key_state()?.iter().next().is_none(),
                "D100H에서 누른 키를 놓으면 다시 연결합니다"
            );
        }
        let output =
            Output::new(&sources).context("/dev/uinput 권한과 가상 입력 장치 지원을 확인하세요")?;
        // The optional port must not break a working evdev installation.
        let vendor = vendor::Vendor::open(&d.id, &d.keyboard);
        Ok(Self(Some(Session {
            sources,
            dial: d,
            vendor_unavailable: vendor.is_err(),
            vendor: vendor.unwrap_or(None),
            next_probe: 1_000,
            reports: Reports::default(),
            codec,
            output,
        })))
    }

    pub(crate) fn mode(&self) -> &'static str {
        if self.0.as_ref().is_some_and(|s| s.vendor_unavailable) {
            return " · 표준 모드 (전용 연결 실패)";
        }
        match self.0.as_ref().and_then(|s| s.vendor.as_ref()) {
            None => "",
            Some(v) if v.ready() => " · D100H 전용 모드",
            Some(_) => " · 전용 모드 연결 중",
        }
    }

    /// Polling never emits events. Dispatch both variants in order and
    /// advance gesture timers to now_ms only after processing the batch.
    pub fn poll_ordered(&mut self, now_ms: u64) -> Result<Vec<(u64, Event)>> {
        connected(&mut self.0, |s| s.poll(now_ms))
    }

    pub fn forward(&mut self, event: InputEvent) -> Result<()> {
        let node = if for_pointer(&event) {
            OutputNode::Mouse
        } else {
            OutputNode::Keyboard
        };
        connected(&mut self.0, |s| s.output.send(node, &[event]))
    }

    pub fn emit(&mut self, action: &Action) -> Result<()> {
        connected(&mut self.0, |s| {
            emit_action(action, |node, report| s.output.send(node, report))
        })
    }
}

// A failed output write can leave a modifier down. Dropping the whole session
// destroys both virtual devices, releases both grabs and clears all input state.
fn connected<T, R>(session: &mut Option<T>, f: impl FnOnce(&mut T) -> Result<R>) -> Result<R> {
    let result = f(session.as_mut().context("D100H 연결이 종료됐습니다")?);
    if result.is_err() {
        *session = None;
    }
    result
}

impl Session {
    fn poll(&mut self, now_ms: u64) -> Result<Vec<(u64, Event)>> {
        // udev may grant access slightly after evdev appears on reconnect.
        // Start a fresh session so no legacy press or timer crosses modes.
        if self.vendor.is_none() && now_ms >= self.next_probe {
            self.next_probe = now_ms + 2_000;
            match vendor::Vendor::open(&self.dial.id, &self.dial.keyboard) {
                Ok(Some(_)) => bail!("D100H 전용 모드로 다시 연결합니다"),
                Ok(None) => self.vendor_unavailable = false,
                Err(_) => self.vendor_unavailable = true,
            }
        }
        let realtime = SystemTime::now();
        for (index, source) in self.sources.iter_mut().enumerate() {
            loop {
                let mut events = match source.fetch_events() {
                    Ok(events) => events.peekable(),
                    Err(e) if e.kind() == io::ErrorKind::WouldBlock => break,
                    Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                    Err(e) => return Err(e).context("D100H 연결이 끊어졌습니다"),
                };
                ensure!(events.peek().is_some(), "D100H 연결이 끊어졌습니다");
                for event in events {
                    // During the handshake, a detent can still arrive as volume.
                    // Keep both grabs, but never dispatch two input streams.
                    if self.vendor.is_none() {
                        self.reports.push(index, event)?;
                    }
                }
            }
        }
        if let Some(v) = &mut self.vendor {
            match v.poll(now_ms) {
                // Nothing reached the engine before the first ACK. Stop sending
                // and let the dial return to standard reports for this session.
                Err(_) if !v.ready() => {
                    self.vendor = None;
                    self.vendor_unavailable = true;
                    self.next_probe = u64::MAX;
                    return Ok(Vec::new());
                }
                result => return result,
            }
        }
        self.reports.decode_timed(&mut self.codec, now_ms, realtime)
    }
}

// Keep split reports between reads. Merge the two endpoints in timestamp
// order so an entire press/turn/release can occur between daemon polls.
#[derive(Default)]
struct Reports {
    partial: [Vec<InputEvent>; 2],
    ready: Vec<Vec<InputEvent>>,
    last_report: [Option<SystemTime>; 2],
    last_poll_ms: u64,
}
impl Reports {
    fn decode_timed(
        &mut self,
        codec: &mut Codec,
        now_ms: u64,
        realtime: SystemTime,
    ) -> Result<Vec<(u64, Event)>> {
        let mut batch = vec![];
        let mut inputs = vec![];
        for report in self.take() {
            // evdev defaults to CLOCK_REALTIME. Use only the age, never a wall
            // timestamp as an engine deadline. Events can arrive during read.
            let age = match realtime.duration_since(report[0].timestamp()) {
                Ok(age) if age <= Duration::from_secs(5) => age,
                Err(ahead) if ahead.duration() <= Duration::from_millis(100) => Duration::ZERO,
                _ => bail!("D100H 입력 시각이 맞지 않아 다시 연결합니다"),
            };
            let at = now_ms
                .saturating_sub(age.as_millis() as u64)
                .max(self.last_poll_ms.min(now_ms));
            codec.frame(&report, &mut batch)?;
            inputs.extend(batch.drain(..).map(|event| (at, event)));
        }
        self.last_poll_ms = now_ms;
        Ok(inputs)
    }

    fn push(&mut self, index: usize, event: InputEvent) -> Result<()> {
        let report = &mut self.partial[index];
        match event.destructure() {
            EventSummary::Synchronization(_, Syn::SYN_DROPPED, _) => {
                bail!("D100H 입력이 유실됐습니다")
            }
            EventSummary::Synchronization(_, Syn::SYN_REPORT, _) => {
                if let Some(first) = report.first() {
                    // Sorting after a clock step could otherwise put a
                    // release before the press on the same endpoint.
                    let at = first.timestamp();
                    ensure!(
                        self.last_report[index].is_none_or(|previous| previous <= at),
                        "D100H 입력 시각이 역전되어 다시 연결합니다"
                    );
                    self.last_report[index] = Some(at);
                    ensure!(self.ready.len() < 512, "D100H 입력이 너무 많습니다");
                    self.ready.push(std::mem::take(report));
                }
            }
            _ => {
                ensure!(report.len() < 256, "D100H 입력 프레임 오류");
                report.push(event);
            }
        }
        Ok(())
    }

    fn take(&mut self) -> Vec<Vec<InputEvent>> {
        self.ready.sort_by_key(|r| r[0].timestamp());
        std::mem::take(&mut self.ready)
    }
}

fn for_pointer(event: &InputEvent) -> bool {
    event.event_type() == EventType::RELATIVE
        || (K::BTN_LEFT..=K::BTN_TASK).contains(&K(event.code()))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum OutputNode {
    Keyboard,
    Mouse,
}

fn emit_action(
    action: &Action,
    mut send: impl FnMut(OutputNode, &[InputEvent]) -> Result<()>,
) -> Result<()> {
    // libinput can drain both keyboard reports before reading the pointer
    // node. Keep the whole chord (including modifiers) on one evdev queue.
    let node = match action {
        Action::Click(_) | Action::Wheel(_) | Action::ModifiedMouse { .. } => OutputNode::Mouse,
        _ => OutputNode::Keyboard,
    };
    for report in frames(action)? {
        send(node, &report)?;
    }
    Ok(())
}

struct Output {
    keyboard: VirtualDevice,
    mouse: VirtualDevice,
}

// The Dial also exposes REL_HWHEEL_HI_RES. If only that high-resolution
// axis is advertised, libinput can suppress vertical ScrollWheel events.
const MOUSE_AXES: [R; 5] = [
    R::REL_X,
    R::REL_Y,
    R::REL_WHEEL,
    R::REL_WHEEL_HI_RES,
    R::REL_HWHEEL,
];

impl Output {
    fn new(sources: &[RawDevice; 2]) -> io::Result<Self> {
        // Only the four chord modifiers are also advertised on the mouse.
        let mut keys = AttributeSet::from_iter((1..=K::KEY_F24.0).map(K));
        let mut mouse_keys = mouse_keys();
        let mut axes = AttributeSet::from_iter(MOUSE_AXES);
        for source in sources {
            for k in source.supported_keys().into_iter().flatten() {
                if (K::BTN_LEFT..=K::BTN_TASK).contains(&k) {
                    mouse_keys.insert(k);
                } else {
                    keys.insert(k);
                }
            }
            for axis in source.supported_relative_axes().into_iter().flatten() {
                axes.insert(axis);
            }
        }
        let keyboard = VirtualDevice::builder()?
            .name("Neuzot Dial Keyboard")
            .input_id(InputId::new(BusType::BUS_VIRTUAL, 0, 1, 1))
            .with_keys(&keys)?
            .build()?;
        let mouse = VirtualDevice::builder()?
            .name("Neuzot Dial Mouse")
            .input_id(InputId::new(BusType::BUS_VIRTUAL, 0, 2, 1))
            .with_keys(&mouse_keys)?
            .with_relative_axes(&axes)?
            .build()?;
        Ok(Self { keyboard, mouse })
    }

    fn send(&mut self, node: OutputNode, report: &[InputEvent]) -> Result<()> {
        let out = match node {
            OutputNode::Mouse => &mut self.mouse,
            OutputNode::Keyboard => &mut self.keyboard,
        };
        out.emit(report).context("가상 입력 출력에 실패했습니다")
    }
}
