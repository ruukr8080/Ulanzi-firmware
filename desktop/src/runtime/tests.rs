use super::service::{manage, unit_text, MARKER};
use super::*;
use crate::model::Input;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixListener;

#[test]
fn ipc_is_a_closed_set() {
    for (action, command) in [
        (Action::Window(Window::Maximize), "toggle-maximized"),
        (Action::Window(Window::SwapLeft), "move-tile left"),
        (Action::Window(Window::SwapRight), "move-tile right"),
        (Action::Workspace(0), "ws next"),
        (Action::Workspace(-1), "ws prev"),
        (Action::Workspace(7), "ws 7"),
    ] {
        assert_eq!(ipc_command(&action).as_deref(), Some(command));
    }
    for a in [
        Action::Workspace(10),
        Action::Launch("ws 1".into()),
        Action::Shortcut("ws 1".into()),
    ] {
        assert!(ipc_command(&a).is_none());
    }
}
#[test]
fn second_owner_cannot_truncate_or_take_over() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("running");
    let mut first = claim(&path).unwrap();
    first.write_all(b"live").unwrap();
    assert!(claim(&path).is_err());
    assert_eq!(std::fs::read(&path).unwrap(), b"live");
    drop(first);
    assert!(claim(&path).is_ok());
}
#[test]
fn session_unit_quotes_path_and_stops_at_logout() {
    let unit = unit_text(Path::new("/home/example/My Apps/100% $app")).unwrap();
    assert!(unit.contains("PartOf=neuzot-session.target"));
    assert!(unit.contains("WantedBy=neuzot-session.target"));
    assert!(unit.contains("ExecStart=\"/home/example/My Apps/100%% $$app\" --daemon"));
    assert!(!unit.contains("sh -c"));
    assert!(unit_text(Path::new("/tmp/foo\nExecStart=bad")).is_err());
}
#[test]
fn focused_discards_title_and_reads_only_one_line() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("comp");
    let listener = UnixListener::bind(&path).unwrap();
    let server = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut line = String::new();
        BufReader::new(&stream).read_line(&mut line).unwrap();
        assert_eq!(line, "focused\n");
        stream
            .write_all(b"{\"app_id\":\"org.mozilla.firefox\",\"title\":\"sample\"}\nextra\n")
            .unwrap();
    });
    assert_eq!(focused(&path).unwrap(), "org.mozilla.firefox");
    server.join().unwrap();
}

#[test]
fn no_device_needs_no_service_and_foreign_unit_is_preserved() {
    let dir = tempfile::tempdir().unwrap();
    let unit = dir.path().join("neuzot-dial-desktop.service");
    manage(&unit, false, |_| panic!("no service")).unwrap();
    assert!(!unit.exists());
    std::fs::write(&unit, "not ours").unwrap();
    for enabled in [true, false] {
        assert!(manage(&unit, enabled, |_| panic!("foreign service")).is_err());
        assert_eq!(std::fs::read_to_string(&unit).unwrap(), "not ours");
    }
}

#[test]
fn explicit_enable_and_disable_control_a_user_service() {
    let dir = tempfile::tempdir().unwrap();
    let unit = dir.path().join("test.service");
    let mut calls = Vec::new();
    let mut run = |args: &[&str]| {
        calls.push(args.join(" "));
        Ok(())
    };
    manage(&unit, true, &mut run).unwrap();
    assert!(std::fs::read_to_string(&unit).unwrap().starts_with(MARKER));
    manage(&unit, false, &mut run).unwrap();
    assert!(!unit.exists());
    assert!(calls.contains(&"enable --now neuzot-dial-desktop.service".into()));
    assert!(calls.contains(&"disable --now neuzot-dial-desktop.service".into()));
}

#[test]
fn status_exists_only_during_lock_ownership() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("test.lock");
    assert!(running_status(&path).is_none());
    let mut owner = claim(&path).unwrap();
    write_status(&mut owner, "연결 대기").unwrap();
    assert_eq!(running_status(&path).as_deref(), Some("연결 대기"));
    write_status(&mut owner, "활성").unwrap();
    assert_eq!(running_status(&path).as_deref(), Some("활성"));
    drop(owner);
    assert!(running_status(&path).is_none());
}

#[derive(Default)]
struct Sim {
    output: Vec<Action>,
    attempts: usize,
    batch: Vec<(u64, Input)>,
    raw_after: bool,
}
impl Source for Sim {
    fn open(_: &Profile) -> Result<Self> {
        Ok(Self::default())
    }
    fn poll(&mut self, _: u64) -> Result<Vec<(u64, Event)>> {
        self.attempts += 1;
        anyhow::ensure!(self.attempts <= 1, "disconnect");
        let mut events: Vec<_> = std::mem::take(&mut self.batch)
            .into_iter()
            .map(|(at, i)| (at, Event::Mapped(i)))
            .collect();
        if self.raw_after {
            events.push((
                5,
                Event::Pass(*evdev::KeyEvent::new(evdev::KeyCode::KEY_LEFTCTRL, 1)),
            ));
        }
        Ok(events)
    }
    fn forward(&mut self, _: evdev::InputEvent) -> Result<()> {
        self.output.push(Action::Pass);
        Ok(())
    }
    fn emit(&mut self, a: &Action) -> Result<()> {
        self.output.push(a.clone());
        Ok(())
    }
}
#[test]
fn output_is_remapped_once_and_disconnection_cancels_timers() {
    use crate::model::Input;
    let mut p = Profile::default();
    p.layers[1].bindings.insert("cw".into(), Action::Wheel(1));
    p.layers[1].bindings.insert("b1-dbl".into(), Action::Ignore);
    let mut engine = crate::engine::Engine::new(p);
    let mut sim = Sim {
        batch: vec![
            (0, Input::Turn(1)),
            (0, Input::Down("b1".into())),
            (0, Input::Up("b1".into())),
        ],
        ..Default::default()
    };
    let path = Path::new("/no-such-socket");
    pump(&mut sim, &mut engine, 0, path).unwrap();
    assert_eq!(sim.output, [Action::Wheel(1)]);
    assert!(pump(&mut sim, &mut engine, 1000, path).is_err());
    assert_eq!(sim.output, [Action::Wheel(1)]);
    assert!(engine.tick(1100).is_empty());
}
#[test]
fn missing_local_app_is_reported_without_losing_input() {
    let mut p = Profile::default();
    p.layers[1]
        .bindings
        .insert("tap".into(), Action::Launch("/no/such/program".into()));
    let mut engine = crate::engine::Engine::new(p);
    let mut sim = Sim {
        batch: vec![(0, Input::Down("tap".into()))],
        ..Default::default()
    };
    let note = pump(&mut sim, &mut engine, 0, Path::new("/unused"))
        .unwrap()
        .unwrap();
    assert!(note.contains("실행"));
    assert!(sim.output.is_empty());
}

#[test]
fn a_partially_enabled_service_is_undone_before_deleting_the_unit() {
    let dir = tempfile::tempdir().unwrap();
    let unit = dir.path().join("neuzot-dial-desktop.service");
    let mut disabled = false;
    let result = manage(&unit, true, |args| {
        if args[0] == "enable" {
            anyhow::bail!("systemctl started to enable before it failed")
        }
        if args[0] == "disable" {
            disabled = unit.exists();
        }
        Ok(())
    });
    assert!(result.is_err());
    assert!(!unit.exists());
    assert!(disabled);
}

#[test]
fn delayed_reports_keep_their_press_duration() {
    let mut p = Profile::default();
    p.layers[1]
        .bindings
        .insert("b1-long".into(), Action::Wheel(1));
    let mut engine = Engine::new(p);
    let mut sim = Sim {
        batch: vec![
            (30, Input::Down("b1".into())),
            (535, Input::Up("b1".into())),
        ],
        ..Default::default()
    };
    pump(&mut sim, &mut engine, 580, Path::new("/no-such-socket")).unwrap();
    assert_eq!(sim.output, [Action::Wheel(1)]);
}

#[test]
fn reconnection_retains_manual_choice_but_clears_the_temporary_layer() {
    let mut p = Profile::default();
    p.layers[0].bindings.insert("b3".into(), Action::Layer(2));
    p.layers[0].bindings.insert("b2".into(), Action::TogglePin);
    p.layers[0].momentary.insert("tap".into(), 3);
    let mut again = false;
    reconnect(&p, |engine| {
        if again {
            assert!(engine.pinned());
            assert_eq!(engine.active(), 2);
            return Ok(false);
        }
        engine.feed(Input::Down("b3".into()), 0);
        engine.feed(Input::Down("b2".into()), 1);
        engine.feed(Input::Down("tap".into()), 2);
        assert_eq!(engine.active(), 3);
        again = true;
        Ok(true)
    })
    .unwrap();
}

#[test]
fn stale_editors_cannot_undo_stop_or_overwrite_another_profile() {
    let old = Profile {
        device: Some("AA:BB:CC:DD:EE:FF".into()),
        ..Default::default()
    };
    let current = Profile::default();
    assert!(service::check_current(&current, &old).is_err());
    let mut renamed = current.clone();
    renamed.layers[0].name = "다른 편집기".into();
    assert!(service::check_current(&renamed, &current).is_err());
    assert!(service::check_current(&current, &current).is_ok());
}
#[test]
fn explicit_layer_applies_once_and_unpin_resumes_app_matching() {
    let mut guard = tempfile::tempfile().unwrap();
    let mut old = Profile::default();
    let mut next = old.clone();
    next.active = 3;
    service::record_selection(&mut guard, &old, &next).unwrap();
    assert!(service::take_manual(&mut guard).unwrap());
    assert!(!service::take_manual(&mut guard).unwrap());
    old.pinned = true;
    service::record_selection(&mut guard, &old, &next).unwrap();
    assert!(!service::take_manual(&mut guard).unwrap());
}
#[test]
fn user_app_runs_outside_remapper_service_without_an_interpreter() {
    let path = "/tmp/앱 (2) $HOME %i";
    let launcher = app_command(path);
    assert_eq!(launcher.get_program(), "systemd-run");
    let args: Vec<_> = launcher.get_args().collect();
    assert!(args.contains(&std::ffi::OsStr::new("--user")));
    assert!(args.contains(&std::ffi::OsStr::new("--scope")));
    assert_eq!(args[args.len() - 2], "--");
    assert_eq!(args.last().unwrap(), &path);
}
#[test]
fn unrecognized_keys_follow_the_preceding_mapped_key() {
    let mut p = Profile::default();
    p.layers[1]
        .bindings
        .insert("cw".into(), Action::Shortcut("Enter".into()));
    let mut engine = Engine::new(p);
    let mut sim = Sim {
        batch: vec![(1, Input::Turn(1))],
        raw_after: true,
        ..Default::default()
    };
    pump(&mut sim, &mut engine, 8, Path::new("/no-such-socket")).unwrap();
    assert_eq!(sim.output, [Action::Shortcut("Enter".into()), Action::Pass]);
}

#[test]
fn full_compositor_queue_cannot_stall_input_owner() {
    use socket2::{Domain, SockAddr, Socket, Type};
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("full");
    let server = Socket::new(Domain::UNIX, Type::STREAM, None).unwrap();
    server.bind(&SockAddr::unix(&path).unwrap()).unwrap();
    server.listen(0).unwrap();
    let _pending = UnixStream::connect(&path).unwrap();
    let (done, received) = std::sync::mpsc::channel();
    let handle = std::thread::spawn(move || {
        let _ = done.send(focused(&path).is_err());
    });
    let rejected = received.recv_timeout(Duration::from_millis(350));
    drop(server);
    handle.join().unwrap();
    assert_eq!(rejected, Ok(true));
}
