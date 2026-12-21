use super::service::{manage, unit_text, MARKER};
use super::*;
use crate::model::{Input, Modifier, Mouse, MouseTarget};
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

fn accept(listener: &UnixListener, command: &str) -> UnixStream {
    let (peer, _) = listener.accept().unwrap();
    let mut request = String::new();
    BufReader::new(&peer).read_line(&mut request).unwrap();
    assert_eq!(request, command);
    peer
}

fn with_session(app: &'static str, test: impl FnOnce(&Session<'_>)) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("comp");
    let listener = UnixListener::bind(&path).unwrap();
    let server = thread::spawn(move || {
        let mut peer = accept(&listener, "hold-unlocked\n");
        peer.write_all(b"ok\n").unwrap();
        let mut focus = accept(&listener, "focused\n");
        writeln!(focus, "{{\"app_id\":\"{app}\"}}").unwrap();
        peer
    });
    let session = Session::acquire(&path).unwrap();
    test(&session);
    server.join().unwrap();
}

#[test]
fn invalid_session_replies_are_not_unlocks() {
    for reply in [b"no\n".as_slice(), b"ok\nextra", b"ok\r\n"] {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("comp");
        let listener = UnixListener::bind(&path).unwrap();
        let server = thread::spawn(move || {
            let mut peer = accept(&listener, "hold-unlocked\n");
            peer.write_all(reply).unwrap();
            peer
        });
        assert!(Session::acquire(&path).is_err());
        server.join().unwrap();
    }
}

#[test]
fn revocation_blocks_every_kind_of_output() {
    let (unlocked, peer) = UnixStream::pair().unwrap();
    unlocked.set_nonblocking(true).unwrap();
    let session = Session {
        socket: Path::new("/unused"),
        unlocked,
    };
    session.check().unwrap();
    drop(peer);
    let mut sim = Sim::default();
    for action in [
        Action::Wheel(1),
        MouseTarget::WheelUp.action(vec![Modifier::Ctrl]),
        Action::Window(Window::Maximize),
        Action::Launch("/no/such/file".into()),
    ] {
        let mut note = None;
        assert!(dispatch(&mut sim, vec![action], &session, &mut note).is_err());
        assert!(note.is_none());
    }
    assert!(sim.output.is_empty());
}

#[test]
fn dial_and_button_deliver_mouse_shortcuts_in_order_on_the_active_layer() {
    let mut profile = Profile::default();
    let zoom_in = MouseTarget::WheelUp.action(vec![Modifier::Ctrl]);
    let side = Action::Click(Mouse::Side4);
    profile.layers[1]
        .bindings
        .insert("cw".into(), zoom_in.clone());
    profile.layers[1].bindings.insert("b1".into(), side.clone());
    let mut engine = Engine::new(profile);
    let mut sim = Sim {
        batch: vec![
            (0, Input::Turn(1)),
            (1, Input::Down("b1".into())),
            (2, Input::Up("b1".into())),
            (3, Input::Turn(1)),
        ],
        ..Default::default()
    };
    with_session("firefox", |session| {
        let note = pump(&mut sim, &mut engine, 4, session, true, &mut true).unwrap();
        assert_eq!(note, None);
    });
    assert_eq!(sim.output, [zoom_in.clone(), side, zoom_in]);
}

#[test]
fn held_turns_send_one_workspace_request_each_and_only_plain_turns_scroll() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("comp");
    let listener = UnixListener::bind(&path).unwrap();
    let server = thread::spawn(move || {
        let mut peer = accept(&listener, "hold-unlocked\n");
        peer.write_all(b"ok\n").unwrap();
        // Each focused query starts a new input batch. The final marker makes
        // a missing last command fail immediately instead of blocking accept.
        for cmd in [
            "focused\n",
            "focused\n",
            "ws next\n",
            "focused\n",
            "ws prev\n",
            "focused\n",
            "done\n",
        ] {
            let mut stream = accept(&listener, cmd);
            if cmd == "focused\n" {
                stream.write_all(b"{\"app_id\":\"firefox\"}\n").unwrap();
            } else {
                stream.write_all(b"ok\n").unwrap();
            }
        }
    });
    let session = Session::acquire(&path).unwrap();
    let mut profile = Profile::default();
    let base = &mut profile.layers[0].bindings;
    base.insert("cw".into(), Action::Wheel(1));
    base.insert("ccw".into(), Action::Wheel(-1));
    base.insert("tap".into(), Action::Shortcut("Space".into()));
    base.insert("tap-cw".into(), Action::Workspace(0));
    base.insert("tap-ccw".into(), Action::Workspace(-1));
    let mut engine = Engine::new(profile);
    let mut initial = true;
    for (at, input, output) in [
        (0, Input::Turn(1), vec![Action::Wheel(1)]),
        (10, Input::HeldTurn(1), vec![]),
        (20, Input::HeldTurn(-1), vec![]),
        (30, Input::Turn(-1), vec![Action::Wheel(-1)]),
    ] {
        let mut sim = Sim {
            batch: vec![(at, input)],
            ..Default::default()
        };
        let note = pump(&mut sim, &mut engine, at, &session, false, &mut initial).unwrap();
        assert_eq!(note, None);
        assert_eq!(sim.output, output);
    }
    assert!(engine.tick(1000).is_empty());
    assert_eq!(request(&path, "done").unwrap(), "ok");
    server.join().unwrap();
}

#[test]
fn lock_during_focus_query_discards_the_entire_batch_including_passthrough() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("comp");
    let listener = UnixListener::bind(&path).unwrap();
    let server = thread::spawn(move || {
        let mut peer = accept(&listener, "hold-unlocked\n");
        peer.write_all(b"ok\n").unwrap();
        let mut focus = accept(&listener, "focused\n");
        drop(peer);
        focus.write_all(b"{\"app_id\":\"firefox\"}\n").unwrap();
    });
    let session = Session::acquire(&path).unwrap();
    let mut profile = Profile::default();
    profile.layers[1]
        .bindings
        .insert("b3".into(), Action::TogglePin);
    let mut engine = Engine::new(profile);
    let mut sim = Sim {
        batch: vec![(0, Input::Down("b3".into()))],
        raw_after: true,
        ..Default::default()
    };
    assert!(pump(&mut sim, &mut engine, 5, &session, false, &mut false).is_err());
    server.join().unwrap();
    assert!(sim.output.is_empty());
    assert!(!engine.pinned());
}

#[test]
fn idle_polls_wait_for_the_long_press_deadline_before_querying_focus() {
    let mut p = Profile::default();
    p.layers[1]
        .bindings
        .insert("b2-long".into(), Action::Shortcut("Ctrl+V".into()));
    let mut engine = Engine::new(p);
    engine.focus("firefox");
    engine.feed(Input::Down("b2".into()), 0);
    with_session("code", |session| {
        for now in [5, 100, 499, 500] {
            let mut sim = Sim::default();
            pump(&mut sim, &mut engine, now, session, false, &mut false).unwrap();
            assert!(sim.output.is_empty());
            assert_eq!(engine.active(), if now == 500 { 2 } else { 1 });
        }
    });
}

#[test]
fn fresh_focus_is_required_before_a_batch_or_a_due_timer() {
    let mut p = Profile::default();
    p.layers[1].bindings.insert("b2-dbl".into(), Action::Ignore);
    for batch in [vec![], vec![(20, Input::Turn(1))]] {
        let mut sim = Sim {
            batch,
            ..Default::default()
        };
        let mut engine = Engine::new(p.clone());
        engine.focus("firefox");
        engine.feed(Input::Down("b2".into()), 0);
        engine.feed(Input::Up("b2".into()), 10);
        let now = if sim.batch.is_empty() { 310 } else { 20 };
        with_session("code", |session| {
            pump(&mut sim, &mut engine, now, session, false, &mut false).unwrap();
            assert_eq!(engine.active(), 2);
        });
        if now == 310 {
            assert!(sim.output.is_empty());
        } else {
            assert_eq!(sim.output, [Action::Shortcut("Ctrl+Y".into())]);
        }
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
    with_session("firefox", |session| {
        pump(&mut sim, &mut engine, 0, session, false, &mut false).unwrap();
        assert_eq!(sim.output, [Action::Wheel(1)]);
        assert!(pump(&mut sim, &mut engine, 1000, session, false, &mut false).is_err());
    });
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
    with_session("firefox", |session| {
        let note = pump(&mut sim, &mut engine, 0, session, false, &mut false)
            .unwrap()
            .unwrap();
        assert!(note.contains("실행"));
    });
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
    with_session("firefox", |session| {
        pump(&mut sim, &mut engine, 580, session, false, &mut false).unwrap();
    });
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
    with_session("firefox", |session| {
        pump(&mut sim, &mut engine, 8, session, false, &mut false).unwrap();
    });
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
