//! Neuzot session integration. Only the daemon owns evdev and uinput.
mod service;
#[cfg(test)]
mod tests;

use crate::{
    device::Event,
    engine::Engine,
    model::{Action, Profile, Window},
    profile,
};
use anyhow::{ensure, Context, Result};
pub use service::{apply_if_current, service_unit, stop};
use std::{
    env,
    fs::{self, File, OpenOptions},
    io::{BufRead, BufReader, Read, Seek, Write},
    os::unix::{
        fs::{MetadataExt, OpenOptionsExt, PermissionsExt},
        net::UnixStream,
    },
    path::{Path, PathBuf},
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

fn ipc_command(action: &Action) -> Option<String> {
    Some(match action {
        Action::Window(Window::Maximize) => "toggle-maximized".into(),
        Action::Window(Window::SwapLeft) => "move-tile left".into(),
        Action::Window(Window::SwapRight) => "move-tile right".into(),
        Action::Workspace(-1) => "ws prev".into(),
        Action::Workspace(0) => "ws next".into(),
        Action::Workspace(n @ 1..=9) => format!("ws {n}"),
        _ => return None,
    })
}

fn connect(path: &Path) -> Result<UnixStream> {
    use socket2::{Domain, SockAddr, Socket, Type};
    // A full AF_UNIX accept queue can block connect itself. The read and
    // write timeouts below take effect only after connecting.
    let socket = Socket::new(Domain::UNIX, Type::STREAM, None)?;
    socket.set_nonblocking(true)?;
    socket
        .connect(&SockAddr::unix(path)?)
        .context("Neuzot 연결 실패")?;
    socket.set_nonblocking(false)?;
    let stream = UnixStream::from(std::os::fd::OwnedFd::from(socket));
    let timeout = Some(Duration::from_millis(60));
    stream.set_write_timeout(timeout)?;
    stream.set_read_timeout(timeout)?;
    Ok(stream)
}

const SESSION_WAIT: &str = "Neuzot 화면 잠금 해제를 확인할 수 없습니다";

// The compositor closes this socket on lock. Unlocking requires a new session.
struct Session<'a> {
    socket: &'a Path,
    unlocked: UnixStream,
}

impl<'a> Session<'a> {
    fn acquire(socket: &'a Path) -> Result<Self> {
        let mut unlocked = connect(socket)?;
        unlocked.write_all(b"hold-unlocked\n")?;
        let mut reply = [0; 3];
        unlocked.read_exact(&mut reply)?;
        ensure!(&reply == b"ok\n", "Neuzot 세션 확인 실패");
        unlocked.set_nonblocking(true)?;
        let session = Self { socket, unlocked };
        session.check()?;
        Ok(session)
    }

    fn check(&self) -> Result<()> {
        ensure!(
            (&self.unlocked)
                .read(&mut [0])
                .is_err_and(|e| e.kind() == std::io::ErrorKind::WouldBlock),
            "화면 잠금 또는 Neuzot 연결 종료"
        );
        Ok(())
    }
}

fn request(path: &Path, cmd: &str) -> Result<String> {
    let mut stream = connect(path)?;
    writeln!(stream, "{cmd}")?;
    let mut line = String::new();
    BufReader::new(stream.take(65536)).read_line(&mut line)?;
    ensure!(line.ends_with('\n'), "Neuzot 응답이 불완전합니다");
    line.pop();
    Ok(line)
}

fn focused(path: &Path) -> Result<String> {
    #[derive(serde::Deserialize)]
    struct Focus {
        app_id: String,
    }
    let focus: Option<Focus> = serde_json::from_str(&request(path, "focused")?)?;
    Ok(focus.map(|f| f.app_id).unwrap_or_default())
}

fn lock_file(path: &Path) -> Result<File> {
    Ok(OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .mode(0o600)
        .custom_flags(libc::O_NOFOLLOW)
        .open(path)?)
}

fn claim(path: &Path) -> Result<File> {
    let file = lock_file(path)?;
    file.try_lock().context("키맵 작업이 이미 실행 중입니다")?;
    Ok(file)
}

fn runtime_dir() -> Result<PathBuf> {
    env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .context("로그인 세션을 찾을 수 없습니다")
}
fn lock_path() -> Result<PathBuf> {
    Ok(runtime_dir()?.join("neuzot-dial-desktop.lock"))
}
fn write_status(file: &mut File, text: &str) -> Result<()> {
    file.rewind()?;
    file.write_all(text.as_bytes())?;
    file.set_len(text.len() as u64)?;
    Ok(())
}
fn running_status(path: &Path) -> Option<String> {
    let file = File::open(path).ok()?;
    if !matches!(file.try_lock(), Err(fs::TryLockError::WouldBlock)) {
        return None;
    }
    let mut s = String::new();
    file.take(4096).read_to_string(&mut s).ok()?;
    Some(s)
}

pub fn status() -> String {
    lock_path()
        .ok()
        .and_then(|p| running_status(&p))
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "PC 제어 꺼짐".into())
}

trait Source: Sized {
    fn open(profile: &Profile) -> Result<Self>;
    fn mode(&self) -> &'static str {
        ""
    }
    fn poll(&mut self, now: u64) -> Result<Vec<(u64, Event)>>;
    fn forward(&mut self, event: evdev::InputEvent) -> Result<()>;
    fn emit(&mut self, action: &Action) -> Result<()>;
}
fn launch(path: &str) -> Result<()> {
    let file = fs::metadata(path).context("앱 실행 파일을 찾을 수 없습니다")?;
    ensure!(
        Path::new(path).is_absolute() && file.is_file() && file.permissions().mode() & 0o111 != 0,
        "앱 실행 권한이 없습니다"
    );
    let mut child = app_command(path)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .context("앱 실행 실패")?;
    thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}

// Drain the device before advancing timers. A disconnect must beat a due single tap.
fn pump(
    source: &mut impl Source,
    engine: &mut Engine,
    now: u64,
    session: &Session<'_>,
    refresh: bool,
    initial: &mut bool,
) -> Result<Option<String>> {
    session.check()?;
    let events = source.poll(now).inspect_err(|_| engine.disconnect())?;
    if refresh || !events.is_empty() || engine.timer_due(now) {
        let app = focused(session.socket).context("포커스 앱 확인 실패")?;
        // A lock during the IPC round trip must also cancel internal layer changes.
        session.check()?;
        if std::mem::take(initial) {
            engine.sync_focus(&app);
        } else {
            engine.focus(&app);
        }
    }
    let mut note = None;
    for (at, input) in events {
        let actions = match input {
            Event::Mapped(i) => engine.feed(i, at),
            Event::Pass(event) => {
                dispatch(source, engine.tick(at), session, &mut note)?;
                session.check()?;
                source.forward(event)?;
                continue;
            }
        };
        dispatch(source, actions, session, &mut note)?;
    }
    dispatch(source, engine.tick(now), session, &mut note)?;
    Ok(note)
}

fn dispatch(
    source: &mut impl Source,
    actions: Vec<Action>,
    session: &Session<'_>,
    note: &mut Option<String>,
) -> Result<()> {
    for action in actions {
        session.check()?;
        let result = if let Some(command) = ipc_command(&action) {
            request(session.socket, &command).and_then(|reply| {
                ensure!(reply == "ok", "Neuzot 명령 거부");
                Ok(())
            })
        } else if let Action::Launch(path) = action {
            launch(&path)
        } else {
            source.emit(&action)?;
            Ok(())
        };
        if let Err(e) = result {
            *note = Some(e.to_string());
        }
    }
    Ok(())
}

fn socket_path() -> Result<PathBuf> {
    Ok(env::var_os("NEUZOT_COMP_SOCK")
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .unwrap_or(runtime_dir()?.join("neuzot-comp.sock")))
}

pub fn current_app() -> Result<String> {
    let path = socket_path()?;
    let session = Session::acquire(&path).context(SESSION_WAIT)?;
    let app = focused(&path)?;
    session.check()?;
    Ok(app)
}

fn revision(path: &Path) -> Option<(u64, i64, i64)> {
    fs::metadata(path)
        .ok()
        .map(|m| (m.ino(), m.mtime(), m.mtime_nsec()))
}

fn serve<S: Source>(
    profile: &Profile,
    lock: &mut File,
    engine: &mut Engine,
    changed: impl Fn() -> bool,
    initial: &mut bool,
) -> Result<()> {
    let socket = socket_path()?;
    let session = Session::acquire(&socket).context(SESSION_WAIT)?;
    let mut source = S::open(profile)?;
    let origin = Instant::now();
    let mut last = String::new();
    let mut check = 0;
    let mut alert = None;
    loop {
        let now = origin.elapsed().as_millis() as u64;
        let refresh = now >= check;
        if refresh {
            if changed() {
                return Ok(());
            }
            check = now + 160;
        }
        if let Some(error) = pump(&mut source, engine, now, &session, refresh, initial)? {
            alert = Some((now + 4000, error));
        }
        let layer = &profile.layers[engine.active()].name;
        let pin = if engine.pinned() { " · 고정" } else { "" };
        let text = match &alert {
            Some((until, note)) if now < *until => note.clone(),
            _ => format!("PC 적용 중 · {layer}{pin}{}", source.mode()),
        };
        if last != text {
            write_status(lock, &text)?;
            last = text;
        }
        thread::sleep(Duration::from_millis(5));
    }
}

fn run_owner<S: Source>() -> Result<()> {
    let mut lock = claim(&lock_path()?)?;
    write_status(&mut lock, "PC 연결 준비 중")?;
    let path = profile::path()?;
    let mut applying = lock_file(&runtime_dir()?.join("neuzot-dial-apply.lock"))?;
    loop {
        // Type=simple starts before systemctl returns. Don't grab a device
        // until service registration has succeeded or the profile rolled back.
        applying.lock()?;
        let stamp = revision(&path);
        let p = profile::load()?;
        let mut first = !service::take_manual(&mut applying)?;
        applying.unlock()?;
        if p.device.is_none() {
            return Ok(());
        }
        let changed = || revision(&path) != stamp;
        reconnect(&p, |engine| {
            if changed() {
                return Ok(false);
            }
            if let Err(e) = serve::<S>(&p, &mut lock, engine, changed, &mut first) {
                engine.disconnect();
                write_status(&mut lock, &format!("연결 대기 · {e}"))?;
                for _ in 0..10 {
                    if changed() {
                        break;
                    }
                    thread::sleep(Duration::from_millis(150));
                }
            }
            Ok(!changed())
        })?;
    }
}

impl Source for crate::device::Capture {
    fn mode(&self) -> &'static str {
        self.mode()
    }
    fn open(p: &Profile) -> Result<Self> {
        Self::open(p)
    }
    fn poll(&mut self, now: u64) -> Result<Vec<(u64, Event)>> {
        self.poll_ordered(now)
    }
    fn forward(&mut self, event: evdev::InputEvent) -> Result<()> {
        self.forward(event)
    }
    fn emit(&mut self, a: &Action) -> Result<()> {
        self.emit(a)
    }
}

pub fn daemon() -> Result<()> {
    run_owner::<crate::device::Capture>()
}

fn reconnect(
    profile: &Profile,
    mut session: impl FnMut(&mut Engine) -> Result<bool>,
) -> Result<()> {
    let mut engine = Engine::new(profile.clone());
    while session(&mut engine)? {
        engine.disconnect();
    }
    Ok(())
}
// Do not leave a user application in the remapper service's control group.
fn app_command(path: &str) -> Command {
    let mut cmd = Command::new("systemd-run");
    cmd.args([
        "--user",
        "--scope",
        "--quiet",
        "--expand-environment=no",
        "--",
        path,
    ]);
    cmd
}
