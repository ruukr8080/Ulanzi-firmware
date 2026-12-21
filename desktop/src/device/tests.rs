use super::*;

const ID: &str = "02:01:02:03:04:A5";
const OTHER: &str = "02:01:02:03:04:B6";
const KEYBOARD: &str = "Ulanzi Dial Keyboard";
const MOUSE: &str = "Ulanzi Dial Mouse";

fn node(dir: &Path, event: &str, name: &str, bus: &str, id: &str) -> Result<()> {
    let path = dir.join(event).join("device");
    fs::create_dir_all(path.join("id"))?;
    fs::write(path.join("name"), format!("{name}\n"))?;
    fs::write(path.join("id/bustype"), bus)?;
    fs::write(path.join("uniq"), format!("{id}\n"))?;
    Ok(())
}

#[test]
fn only_matched_bluetooth_keyboard_mouse_pairs_are_selectable() -> Result<()> {
    let sys = tempfile::tempdir()?;
    let root = sys.path();
    node(root, "event1", KEYBOARD, "0005", ID)?;
    node(root, "event2", MOUSE, "0005", OTHER)?;
    node(root, "event3", KEYBOARD, "0006", OTHER)?;
    node(root, "event4", "Ulanzi Dial", "0005", ID)?;
    node(root, "event5", "Regular Mouse", "0005", ID)?;
    node(root, "event6", MOUSE, "0003", ID)?;
    node(root, "event7", KEYBOARD, "0005", "")?;
    node(root, "event8", MOUSE, "0005", "")?;
    node(root, "event9", MOUSE, "0005", "invalid")?;
    node(root, "event10", KEYBOARD, "0005", "invalid")?;
    assert!(scan(root)?.is_empty());
    node(root, "event11", MOUSE, "0005", &ID.to_ascii_lowercase())?;
    let devices = scan(root)?;
    assert_eq!(devices.len(), 1);
    assert_eq!(devices[0].id, ID);
    assert_eq!(devices[0].keyboard, Path::new("/dev/input/event1"));
    assert_eq!(devices[0].mouse, Path::new("/dev/input/event11"));
    node(root, "event12", MOUSE, "0005", ID)?;
    assert!(scan(root)?.is_empty(), "ambiguous duplicate endpoint");
    Ok(())
}

#[test]
fn reused_event_node_must_still_match_its_role_address_and_bus() {
    let bt = BusType::BUS_BLUETOOTH;
    assert!(matches_node(ID, KEYBOARD, KEYBOARD, bt, ID));
    assert!(!matches_node(ID, KEYBOARD, KEYBOARD, bt, OTHER));
    assert!(!matches_node(ID, KEYBOARD, MOUSE, bt, ID));
    assert!(!matches_node(ID, KEYBOARD, "USB keyboard", bt, ID));
    assert!(!matches_node(
        ID,
        KEYBOARD,
        KEYBOARD,
        BusType::BUS_VIRTUAL,
        ID
    ));
}

#[test]
fn partial_grab_failure_closes_both_descriptors() {
    let handles = [std::rc::Rc::new(1), std::rc::Rc::new(2)];
    let first = std::rc::Rc::downgrade(&handles[0]);
    let second = std::rc::Rc::downgrade(&handles[1]);
    let busy = grab_pair(handles, |handle| {
        if **handle == 2 {
            Err(io::Error::from_raw_os_error(libc::EBUSY))
        } else {
            Ok(())
        }
    });
    assert!(busy.is_err());
    assert!(first.upgrade().is_none() && second.upgrade().is_none());
}

#[test]
fn sysfs_discovery_only_returns_identified_dials() -> Result<()> {
    assert!(discover()?.iter().all(|d| !d.id.is_empty()));
    Ok(())
}

use super::codec::{frames, Codec};
use crate::model::{Action, Input, Media, Modifier, Mouse, MouseTarget, Profile};
use evdev::{
    InputEvent, KeyCode as K, KeyEvent, RelativeAxisCode as R, RelativeAxisEvent,
    SynchronizationCode, SynchronizationEvent,
};

fn key(k: K, value: i32) -> InputEvent {
    *KeyEvent::new(k, value)
}

fn rel(r: R, value: i32) -> InputEvent {
    *RelativeAxisEvent::new(r, value)
}

fn mapped(events: Vec<Event>) -> Vec<Input> {
    events
        .into_iter()
        .map(|event| match event {
            Event::Mapped(input) => input,
            Event::Pass(raw) => panic!("unexpected passthrough {raw:?}"),
        })
        .collect()
}

fn decode(profile: &Profile, events: &[InputEvent]) -> Result<Vec<Event>> {
    let mut batch = Vec::new();
    Codec::new(profile)?.frame(events, &mut batch)?;
    Ok(batch)
}

#[test]
fn control_chords_survive_modifier_release_order_and_ignore_repeat() -> Result<()> {
    for (code, control) in [
        (K::KEY_C, "b1"),
        (K::KEY_V, "b2"),
        (K::KEY_Y, "b6"),
        (K::KEY_Z, "b7"),
    ] {
        let mut codec = Codec::new(&Profile::default())?;
        let mut batch = Vec::new();
        codec.frame(&[key(K::KEY_RIGHTCTRL, 1)], &mut batch)?;
        codec.frame(&[key(code, 1), key(code, 2)], &mut batch)?;
        codec.frame(&[key(K::KEY_RIGHTCTRL, 0), key(code, 0)], &mut batch)?;
        assert_eq!(
            mapped(batch),
            [Input::Down(control.into()), Input::Up(control.into())]
        );
    }
    Ok(())
}

#[test]
fn volume_repeat_only_turns_while_key_is_held_and_tap_does_not_repeat() -> Result<()> {
    let got = decode(
        &Profile::default(),
        &[
            key(K::KEY_VOLUMEUP, 2),
            key(K::KEY_VOLUMEUP, 1),
            key(K::KEY_VOLUMEUP, 2),
            key(K::KEY_VOLUMEUP, 0),
            key(K::KEY_VOLUMEDOWN, 1),
            key(K::KEY_VOLUMEDOWN, 0),
            key(K::KEY_MUTE, 1),
            key(K::KEY_MUTE, 2),
            key(K::KEY_MUTE, 0),
        ],
    )?;
    assert_eq!(
        mapped(got),
        [
            Input::Turn(1),
            Input::Turn(1),
            Input::Turn(-1),
            Input::Down("tap".into()),
            Input::Up("tap".into())
        ]
    );
    Ok(())
}

#[test]
fn held_copy_does_not_mask_turn_and_different_chord_is_forwarded() -> Result<()> {
    let got = decode(
        &Profile::default(),
        &[
            key(K::KEY_LEFTCTRL, 1),
            key(K::KEY_C, 1),
            key(K::KEY_VOLUMEUP, 1),
            key(K::KEY_C, 0),
            key(K::KEY_LEFTCTRL, 0),
        ],
    )?;
    assert_eq!(
        mapped(got),
        [
            Input::Down("b1".into()),
            Input::Turn(1),
            Input::Up("b1".into())
        ]
    );
    let original = [
        key(K::KEY_LEFTCTRL, 1),
        key(K::KEY_X, 1),
        key(K::KEY_X, 0),
        key(K::KEY_LEFTCTRL, 0),
        key(K::BTN_LEFT, 1),
        key(K::BTN_LEFT, 0),
        rel(R::REL_X, 8),
    ];
    let got = decode(&Profile::default(), &original)?;
    assert_eq!(got, original.map(Event::Pass));
    Ok(())
}

#[test]
fn duplicate_signals_and_unassigned_media_pass_once() -> Result<()> {
    let mut p = Profile::default();
    p.signals.insert("b1".into(), Action::Media(Media::Play));
    p.signals.insert("tap".into(), Action::Media(Media::Up));
    let got = decode(
        &p,
        &[
            key(K::KEY_PLAYPAUSE, 1),
            key(K::KEY_PLAYPAUSE, 0),
            key(K::KEY_MUTE, 1),
            key(K::KEY_MUTE, 0),
            key(K::KEY_VOLUMEUP, 1),
            key(K::KEY_VOLUMEUP, 0),
        ],
    )?;
    assert_eq!(
        mapped(got),
        [
            Input::Raw(Action::Media(Media::Play)),
            Input::Raw(Action::Media(Media::Mute)),
            Input::Raw(Action::Media(Media::Up))
        ]
    );
    Ok(())
}

#[test]
fn configured_chords_match_modifiers_in_any_order_and_duplicate_equivalents_pass() -> Result<()> {
    let mut p = Profile::default();
    p.signals
        .insert("b1".into(), Action::Shortcut("Ctrl+Shift+P".into()));
    let events = [
        key(K::KEY_LEFTSHIFT, 1),
        key(K::KEY_LEFTCTRL, 1),
        key(K::KEY_P, 1),
        key(K::KEY_P, 0),
        key(K::KEY_LEFTCTRL, 0),
        key(K::KEY_LEFTSHIFT, 0),
    ];
    let got = decode(&p, &events)?;
    assert_eq!(
        mapped(got),
        [Input::Down("b1".into()), Input::Up("b1".into())]
    );
    p.signals
        .insert("b2".into(), Action::Shortcut("Shift+Ctrl+P".into()));
    let got = decode(&p, &events)?;
    assert!(matches!(
        mapped(got).as_slice(),
        [Input::Raw(Action::Shortcut(_))]
    ));
    Ok(())
}

#[test]
fn wheel_deduplicates_high_resolution_twins_and_respects_signal_direction() -> Result<()> {
    let mut p = Profile::default();
    p.signals.insert("cw".into(), Action::Wheel(-1));
    p.signals.insert("ccw".into(), Action::Wheel(1));
    p.signals.insert("tap".into(), Action::Click(Mouse::Middle));
    let mut c = Codec::new(&p)?;
    let mut b = Vec::new();
    c.frame(
        &[
            key(K::BTN_MIDDLE, 1),
            rel(R::REL_WHEEL, -2),
            rel(R::REL_WHEEL_HI_RES, -240),
        ],
        &mut b,
    )?;
    c.frame(&[rel(R::REL_WHEEL_HI_RES, 60)], &mut b)?;
    c.frame(&[rel(R::REL_WHEEL_HI_RES, 60)], &mut b)?;
    c.frame(&[key(K::BTN_MIDDLE, 0)], &mut b)?;
    assert_eq!(
        mapped(b),
        [
            Input::Down("tap".into()),
            Input::Turn(1),
            Input::Turn(1),
            Input::Turn(-1),
            Input::Up("tap".into())
        ]
    );
    assert_eq!(
        mapped(decode(&Profile::default(), &[rel(R::REL_WHEEL, 1)])?),
        [Input::Raw(Action::Wheel(1))]
    );
    Ok(())
}

#[test]
fn dropped_sync_and_unbounded_wheel_are_rejected() {
    let p = Profile::default();
    assert!(decode(
        &p,
        &[*SynchronizationEvent::new(
            SynchronizationCode::SYN_DROPPED,
            0
        )]
    )
    .is_err());
    assert!(decode(&p, &[rel(R::REL_WHEEL, i32::MIN)]).is_err());
}

#[test]
fn virtual_output_chords_release_in_reverse_order_in_a_separate_report() -> Result<()> {
    assert_eq!(
        frames(&Action::Shortcut("Ctrl+Shift+P".into()))?,
        [
            vec![
                key(K::KEY_LEFTCTRL, 1),
                key(K::KEY_LEFTSHIFT, 1),
                key(K::KEY_P, 1)
            ],
            vec![
                key(K::KEY_P, 0),
                key(K::KEY_LEFTSHIFT, 0),
                key(K::KEY_LEFTCTRL, 0)
            ],
        ]
    );
    assert_eq!(
        frames(&Action::Click(Mouse::Middle))?,
        [vec![key(K::BTN_MIDDLE, 1)], vec![key(K::BTN_MIDDLE, 0)]]
    );
    assert_eq!(
        frames(&Action::Media(Media::Next))?,
        [vec![key(K::KEY_NEXTSONG, 1)], vec![key(K::KEY_NEXTSONG, 0)]]
    );
    assert!(frames(&Action::Launch("/bin/false".into())).is_err());
    Ok(())
}

fn wheel_step(dir: i32) -> Vec<InputEvent> {
    vec![rel(R::REL_WHEEL, dir), rel(R::REL_WHEEL_HI_RES, dir * 120)]
}

#[test]
fn volume_dial_maps_to_one_complete_wheel_report_per_step() -> Result<()> {
    let mut profile = Profile::default();
    profile.layers[0]
        .bindings
        .insert("cw".into(), Action::Wheel(-1));
    profile.layers[0]
        .bindings
        .insert("ccw".into(), Action::Wheel(1));
    let mut engine = crate::engine::Engine::new(profile.clone());
    let mut sent = Vec::new();
    for (i, code) in [K::KEY_VOLUMEUP, K::KEY_VOLUMEDOWN].into_iter().enumerate() {
        for input in mapped(decode(&profile, &[key(code, 1), key(code, 0)])?) {
            for action in engine.feed(input, i as u64) {
                emit_action(&action, |node, report| {
                    assert_eq!(node, OutputNode::Mouse);
                    for event in report {
                        assert!(MOUSE_AXES.contains(&R(event.code())));
                    }
                    sent.push(report.to_vec());
                    Ok(())
                })?;
            }
        }
    }
    assert_eq!(sent, [wheel_step(-1), wheel_step(1)]);
    Ok(())
}

#[test]
fn side_buttons_are_available_without_physical_support_and_match_raw_signals() -> Result<()> {
    let buttons = mouse_keys();
    for (button, code) in [
        (Mouse::Side1, K::BTN_SIDE),
        (Mouse::Side2, K::BTN_EXTRA),
        (Mouse::Side3, K::BTN_FORWARD),
        (Mouse::Side4, K::BTN_BACK),
    ] {
        let action = Action::Click(button);
        let events = [key(code, 1), key(code, 0)];
        assert!(buttons.contains(code));
        assert!(events.iter().all(for_pointer));
        assert_eq!(frames(&action)?, events.map(|event| vec![event]));
        let mut profile = Profile::default();
        assert_eq!(decode(&profile, &events)?, events.map(Event::Pass));
        profile.signals.insert("tap".into(), action.clone());
        assert_eq!(
            mapped(decode(&profile, &events)?),
            [Input::Down("tap".into()), Input::Up("tap".into())]
        );
        profile.signals.insert("b1".into(), action.clone());
        assert_eq!(mapped(decode(&profile, &events)?), [Input::Raw(action)]);
    }
    Ok(())
}

#[test]
fn modified_pointer_brackets_all_reports_on_one_mouse_node() -> Result<()> {
    let keys = mouse_keys();
    for key in [
        K::KEY_LEFTCTRL,
        K::KEY_LEFTALT,
        K::KEY_LEFTSHIFT,
        K::KEY_LEFTMETA,
    ] {
        assert!(keys.contains(key));
    }
    assert!(!keys.contains(K::KEY_C));
    for (target, pointer) in [
        (MouseTarget::WheelUp, vec![wheel_step(1)]),
        (MouseTarget::WheelDown, vec![wheel_step(-1)]),
        (
            MouseTarget::Click(Mouse::Left),
            vec![vec![key(K::BTN_LEFT, 1)], vec![key(K::BTN_LEFT, 0)]],
        ),
        (
            MouseTarget::Click(Mouse::Right),
            vec![vec![key(K::BTN_RIGHT, 1)], vec![key(K::BTN_RIGHT, 0)]],
        ),
        (
            MouseTarget::Click(Mouse::Side4),
            vec![vec![key(K::BTN_BACK, 1)], vec![key(K::BTN_BACK, 0)]],
        ),
    ] {
        let action = target.action(vec![Modifier::Ctrl, Modifier::Shift]);
        let mut sent = vec![];
        emit_action(&action, |node, report| {
            assert_eq!(node, OutputNode::Mouse);
            sent.push(report.to_vec());
            Ok(())
        })?;
        let mut expected = vec![vec![key(K::KEY_LEFTCTRL, 1), key(K::KEY_LEFTSHIFT, 1)]];
        expected.extend(pointer);
        expected.push(vec![key(K::KEY_LEFTSHIFT, 0), key(K::KEY_LEFTCTRL, 0)]);
        assert_eq!(sent, expected);
    }
    Ok(())
}

#[test]
fn modified_mouse_requires_valid_modifiers_and_cannot_be_a_physical_route() {
    let target = MouseTarget::WheelUp;
    for modifiers in [vec![], vec![Modifier::Ctrl, Modifier::Ctrl]] {
        let action = Action::ModifiedMouse { modifiers, target };
        assert!(emit_action(&action, |_, _| panic!("invalid chord emitted")).is_err());
    }
    let mut profile = Profile::default();
    profile
        .signals
        .insert("b1".into(), target.action(vec![Modifier::Ctrl]));
    assert!(Codec::new(&profile).is_err());
}

#[test]
fn plain_actions_keep_their_original_output_nodes() -> Result<()> {
    for (action, expected) in [
        (Action::Click(Mouse::Side1), OutputNode::Mouse),
        (Action::Wheel(-1), OutputNode::Mouse),
        (Action::Shortcut("Ctrl+C".into()), OutputNode::Keyboard),
        (Action::Media(Media::Mute), OutputNode::Keyboard),
    ] {
        let mut sent = vec![];
        emit_action(&action, |node, report| {
            assert_eq!(node, expected);
            sent.push(report.to_vec());
            Ok(())
        })?;
        assert_eq!(sent, frames(&action)?);
    }
    Ok(())
}

#[test]
fn no_implicit_selection_even_with_one_dial() {
    let devices = || {
        vec![DeviceInfo {
            id: ID.to_owned(),
            name: "Dial".into(),
            keyboard: "/dev/input/event123".into(),
            mouse: "/dev/input/event124".into(),
        }]
    };
    assert!(select(None, devices()).is_err());
    assert!(select(Some(OTHER), devices()).is_err());
    assert!(select(Some(ID), devices()).is_ok());
}

#[test]
fn interleaved_reports_preserve_physical_press_turn_release_order() -> Result<()> {
    let mut reports = Reports::default();
    let sync = *SynchronizationEvent::new(SynchronizationCode::SYN_REPORT, 0);
    let later = evdev::InputEvent::new_now(evdev::EventType::RELATIVE.0, R::REL_WHEEL.0, 1);
    reports.push(1, later)?;
    reports.push(1, sync)?;
    reports.push(0, key(K::KEY_MUTE, 1))?;
    reports.push(0, sync)?;
    reports.push(0, key(K::KEY_MUTE, 0))?;
    assert_eq!(reports.take(), [vec![key(K::KEY_MUTE, 1)], vec![later]]);
    reports.push(0, sync)?;
    assert_eq!(reports.take(), [vec![key(K::KEY_MUTE, 0)]]);
    assert!(reports
        .push(
            1,
            *SynchronizationEvent::new(SynchronizationCode::SYN_DROPPED, 0)
        )
        .is_err());
    Ok(())
}

#[test]
fn fatal_io_error_invalidates_session_without_waiting_for_the_caller_to_drop_it() {
    let mut session = Some(std::rc::Rc::new(()));
    let weak = std::rc::Rc::downgrade(session.as_ref().unwrap());
    let failed: Result<()> = connected(&mut session, |_| anyhow::bail!("disconnect"));
    assert!(failed.is_err());
    assert!(weak.upgrade().is_none());
    assert!(connected(&mut session, |_| Ok(())).is_err());
}

#[test]
fn pointer_and_keyboard_use_distinct_virtual_devices() {
    assert!(for_pointer(&key(K::BTN_LEFT, 1)));
    assert!(for_pointer(&rel(R::REL_WHEEL, 1)));
    assert!(!for_pointer(&key(K::KEY_A, 1)));
    assert!(!for_pointer(&key(K::KEY_VOLUMEUP, 1)));
}

#[test]
fn reassigned_original_shortcuts_are_passed_to_the_engine_once() -> Result<()> {
    let mut profile = Profile::default();
    profile
        .signals
        .insert("b1".into(), Action::Shortcut("Ctrl+K".into()));
    let got = decode(
        &profile,
        &[
            key(K::KEY_LEFTCTRL, 1),
            key(K::KEY_C, 1),
            key(K::KEY_C, 0),
            key(K::KEY_K, 1),
            key(K::KEY_K, 0),
            key(K::KEY_LEFTCTRL, 0),
        ],
    )?;
    assert_eq!(
        mapped(got),
        [
            Input::Raw(Action::Shortcut("Ctrl+C".into())),
            Input::Down("b1".into()),
            Input::Up("b1".into())
        ]
    );
    Ok(())
}

#[test]
fn selecting_from_two_dials_with_the_same_last_octets_is_unambiguous() -> Result<()> {
    let sys = tempfile::tempdir()?;
    for (i, id) in [ID, "02:01:02:09:04:A5"].iter().enumerate() {
        node(sys.path(), &format!("event{i}1"), KEYBOARD, "0005", id)?;
        node(sys.path(), &format!("event{i}2"), MOUSE, "0005", id)?;
    }
    let devices = scan(sys.path())?;
    assert_eq!(devices.len(), 2);
    assert_ne!(devices[0].name, devices[1].name);
    assert_eq!(
        select(Some(ID), devices)?.keyboard,
        Path::new("/dev/input/event01")
    );
    Ok(())
}

fn delayed_taps(events: &[(u64, i32)], now_ms: u64, wall_ms: u64) -> Result<Vec<(u64, Input)>> {
    let mut reports = Reports::default();
    let sync = *SynchronizationEvent::new(SynchronizationCode::SYN_REPORT, 0);
    for &(when, value) in events {
        let mut event: libc::input_event = key(K::KEY_MUTE, value).into();
        event.time.tv_sec = (when / 1000) as _;
        event.time.tv_usec = ((when % 1000) * 1000) as _;
        reports.push(0, event.into())?;
        reports.push(0, sync)?;
    }
    reports
        .decode_timed(
            &mut Codec::new(&Profile::default())?,
            now_ms,
            SystemTime::UNIX_EPOCH + Duration::from_millis(wall_ms),
        )
        .map(|events| {
            events
                .into_iter()
                .map(|(at, event)| match event {
                    Event::Mapped(input) => (at, input),
                    Event::Pass(raw) => panic!("unexpected passthrough {raw:?}"),
                })
                .collect()
        })
}

#[test]
fn batched_press_duration_reaches_the_engine_at_500_ms_only() -> Result<()> {
    let mut p = Profile::default();
    p.layers[1]
        .bindings
        .insert("tap-long".into(), Action::Shortcut("L".into()));
    for (hold, expected) in [
        (499, Action::Media(Media::Mute)),
        (500, Action::Shortcut("L".into())),
    ] {
        let mut engine = crate::engine::Engine::new(p.clone());
        let inputs = delayed_taps(&[(1250, 1), (1250 + hold, 0)], 1200, 2000)?;
        assert_eq!(
            inputs,
            [
                (450, Input::Down("tap".into())),
                (450 + hold, Input::Up("tap".into()))
            ]
        );
        let actions: Vec<_> = inputs
            .into_iter()
            .flat_map(|(at, input)| engine.feed(input, at))
            .collect();
        assert_eq!(actions, [expected]);
    }
    Ok(())
}

#[test]
fn batched_taps_300_ms_apart_do_not_count_as_a_double() -> Result<()> {
    let mut p = Profile::default();
    p.layers[1]
        .bindings
        .insert("tap-dbl".into(), Action::Shortcut("D".into()));
    let mut engine = crate::engine::Engine::new(p);
    let inputs = delayed_taps(&[(1100, 1), (1200, 0), (1500, 1), (1600, 0)], 1200, 2000)?;
    let mut actions: Vec<_> = inputs
        .into_iter()
        .flat_map(|(at, input)| engine.feed(input, at))
        .collect();
    actions.extend(engine.tick(1200));
    assert_eq!(
        actions,
        [Action::Media(Media::Mute), Action::Media(Media::Mute)]
    );
    Ok(())
}

#[test]
fn delayed_timestamps_saturate_and_reject_stale_or_mismatched_clocks() -> Result<()> {
    assert_eq!(
        delayed_taps(&[(100, 1), (1002, 0)], 100, 1000)?,
        [
            (0, Input::Down("tap".into())),
            (100, Input::Up("tap".into()))
        ]
    );
    assert!(delayed_taps(&[(1000, 1)], 60_000, 60_000).is_err());
    assert!(delayed_taps(&[(60_000, 1)], 1000, 1000).is_err());
    Ok(())
}

#[test]
fn a_late_delivery_does_not_rewind_the_last_engine_tick() -> Result<()> {
    let mut reports = Reports::default();
    let mut codec = Codec::new(&Profile::default())?;
    let epoch = SystemTime::UNIX_EPOCH;
    reports.decode_timed(&mut codec, 900, epoch + Duration::from_millis(900))?;
    reports.push(0, key(K::KEY_MUTE, 1))?;
    reports.push(
        0,
        *SynchronizationEvent::new(SynchronizationCode::SYN_REPORT, 0),
    )?;
    let got = reports.decode_timed(&mut codec, 1100, epoch + Duration::from_millis(1100))?;
    assert_eq!(got, [(900, Event::Mapped(Input::Down("tap".into())))]);
    Ok(())
}

#[test]
fn clock_reversal_cannot_sort_a_release_before_its_press() {
    assert!(delayed_taps(&[(1000, 1), (950, 0)], 1100, 1100).is_err());
}

fn decode_ordered(reports: &mut Reports) -> Result<Vec<(u64, Event)>> {
    reports.decode_timed(
        &mut Codec::new(&Profile::default())?,
        1000,
        SystemTime::UNIX_EPOCH + Duration::from_secs(1),
    )
}

#[test]
fn one_report_preserves_turn_then_unknown_chord_then_turn() -> Result<()> {
    let mut reports = Reports::default();
    for event in [
        key(K::KEY_VOLUMEUP, 1),
        key(K::KEY_VOLUMEUP, 0),
        key(K::KEY_LEFTCTRL, 1),
        key(K::KEY_X, 1),
        key(K::KEY_X, 0),
        key(K::KEY_LEFTCTRL, 0),
        key(K::KEY_VOLUMEDOWN, 1),
        key(K::KEY_VOLUMEDOWN, 0),
        *SynchronizationEvent::new(SynchronizationCode::SYN_REPORT, 0),
    ] {
        reports.push(0, event)?;
    }
    assert_eq!(
        decode_ordered(&mut reports)?,
        [
            (0, Event::Mapped(Input::Turn(1))),
            (0, Event::Pass(key(K::KEY_LEFTCTRL, 1))),
            (0, Event::Pass(key(K::KEY_X, 1))),
            (0, Event::Pass(key(K::KEY_X, 0))),
            (0, Event::Pass(key(K::KEY_LEFTCTRL, 0))),
            (0, Event::Mapped(Input::Turn(-1))),
        ]
    );
    Ok(())
}

#[test]
fn pointer_passthrough_stays_between_mapped_press_and_release_across_nodes() -> Result<()> {
    let mut reports = Reports::default();
    let sync = *SynchronizationEvent::new(SynchronizationCode::SYN_REPORT, 0);
    let at = |event: InputEvent, ms: i64| {
        let mut raw: libc::input_event = event.into();
        raw.time.tv_usec = ms * 1000;
        InputEvent::from(raw)
    };
    let motion = at(rel(R::REL_X, 8), 160);
    let press = at(key(K::BTN_LEFT, 1), 160);
    for event in [
        at(key(K::KEY_MUTE, 1), 100),
        sync,
        at(key(K::KEY_MUTE, 0), 240),
        sync,
    ] {
        reports.push(0, event)?;
    }
    for event in [motion, press, sync] {
        reports.push(1, event)?;
    }
    assert_eq!(
        decode_ordered(&mut reports)?,
        [
            (100, Event::Mapped(Input::Down("tap".into()))),
            (160, Event::Pass(motion)),
            (160, Event::Pass(press)),
            (240, Event::Mapped(Input::Up("tap".into()))),
        ]
    );
    Ok(())
}

#[test]
fn unmatched_modifiers_are_forwarded_in_their_actual_press_order() -> Result<()> {
    let mut reports = Reports::default();
    let physical = [
        key(K::KEY_LEFTSHIFT, 1),
        key(K::KEY_LEFTCTRL, 1),
        key(K::KEY_X, 1),
    ];
    for event in physical {
        reports.push(0, event)?;
    }
    reports.push(
        0,
        *SynchronizationEvent::new(SynchronizationCode::SYN_REPORT, 0),
    )?;
    assert_eq!(
        decode_ordered(&mut reports)?,
        physical.map(|event| (0, Event::Pass(event)))
    );
    Ok(())
}

#[test]
fn pending_modifier_stays_before_unmapped_pointer_until_release() -> Result<()> {
    let mut reports = Reports::default();
    let sync = *SynchronizationEvent::new(SynchronizationCode::SYN_REPORT, 0);
    let physical = [
        key(K::KEY_LEFTCTRL, 1),
        key(K::BTN_LEFT, 1),
        key(K::BTN_LEFT, 0),
        key(K::KEY_LEFTCTRL, 0),
    ];
    for (source, event) in [0, 1, 1, 0].into_iter().zip(physical) {
        reports.push(source, event)?;
        reports.push(source, sync)?;
    }
    assert_eq!(
        decode_ordered(&mut reports)?,
        physical.map(|event| (0, Event::Pass(event)))
    );
    Ok(())
}
