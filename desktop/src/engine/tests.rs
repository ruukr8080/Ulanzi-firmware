use super::Engine;
use crate::model::{Action::*, Input::*, Layer as ProfileLayer, Media as MediaKey, Profile};

fn profile() -> Profile {
    let mut profile = Profile {
        layers: ["Base", "Browser", "Music", "Editor"]
            .map(ProfileLayer::new)
            .into(),
        active: 0,
        pinned: false,
        ..Profile::default()
    };
    profile.layers[1].apps.push("browser".into());
    profile.layers[3].apps.push("editor".into());
    profile.layers[0].bindings.insert("cw".into(), Wheel(1));
    profile.layers[0].bindings.insert("ccw".into(), Wheel(-1));
    profile.layers[0]
        .bindings
        .insert("b1".into(), Shortcut("Esc".into()));
    profile.layers[2]
        .bindings
        .insert("cw".into(), Media(MediaKey::Up));
    profile.layers[2]
        .bindings
        .insert("ccw".into(), Media(MediaKey::Down));
    profile
}

#[test]
fn single_fires_on_down_and_never_on_repeat_or_release() {
    let mut engine = Engine::new(profile());
    assert_eq!(engine.feed(Down("b1".into()), 0), [Shortcut("Esc".into())]);
    assert!(engine.feed(Down("b1".into()), 5).is_empty());
    assert!(engine.feed(Up("b1".into()), 20).is_empty());
    assert_eq!(engine.feed(Turn(1), 21), [Wheel(1)]);
    assert_eq!(engine.feed(Turn(-1), 22), [Wheel(-1)]);
}

#[test]
fn double_requires_release_and_cancels_only_its_own_single() {
    let mut p = profile();
    p.layers[0]
        .bindings
        .insert("b1-dbl".into(), Shortcut("Tab".into()));
    p.layers[0]
        .bindings
        .insert("b2".into(), Shortcut("Enter".into()));
    p.layers[0].bindings.insert("b2-dbl".into(), Ignore);
    p.layers[0]
        .bindings
        .insert("b3".into(), Shortcut("Space".into()));
    let mut engine = Engine::new(p);
    assert!(engine.feed(Down("b1".into()), 0).is_empty());
    assert!(engine.feed(Down("b1".into()), 1).is_empty());
    assert!(engine.feed(Up("b1".into()), 5).is_empty());
    assert!(engine.feed(Down("b2".into()), 7).is_empty());
    assert!(engine.feed(Up("b2".into()), 9).is_empty());
    assert_eq!(engine.feed(Turn(1), 10), [Wheel(1)]);
    assert_eq!(
        engine.feed(Down("b3".into()), 11),
        [Shortcut("Space".into())]
    );
    assert_eq!(
        engine.feed(Down("b1".into()), 304),
        [Shortcut("Tab".into())]
    );
    assert!(engine.feed(Up("b1".into()), 306).is_empty());
    assert!(engine.tick(308).is_empty());
    assert_eq!(engine.tick(309), [Shortcut("Enter".into())]);
    assert!(engine.tick(900).is_empty());
}

#[test]
fn expired_single_fires_before_a_new_down_even_without_tick() {
    let mut p = profile();
    p.layers[0].bindings.insert("b1-dbl".into(), Ignore);
    let mut engine = Engine::new(p);
    assert!(engine.feed(Down("b1".into()), 0).is_empty());
    assert!(engine.feed(Up("b1".into()), 10).is_empty());
    assert_eq!(
        engine.feed(Down("b1".into()), 310),
        [Shortcut("Esc".into())]
    );
    assert!(engine.feed(Up("b1".into()), 315).is_empty());
    assert_eq!(engine.tick(615), [Shortcut("Esc".into())]);
}

#[test]
fn long_fires_once_at_threshold_and_short_releases_immediately() {
    let mut p = profile();
    p.layers[0]
        .bindings
        .insert("b1-long".into(), Media(MediaKey::Mute));
    let mut engine = Engine::new(p);
    assert!(engine.feed(Down("b1".into()), 0).is_empty());
    assert_eq!(engine.feed(Up("b1".into()), 499), [Shortcut("Esc".into())]);
    assert!(engine.feed(Down("b1".into()), 500).is_empty());
    assert!(engine.tick(999).is_empty());
    assert_eq!(engine.tick(1000), [Media(MediaKey::Mute)]);
    assert!(engine.tick(1100).is_empty());
    assert!(engine.feed(Up("b1".into()), 1200).is_empty());
}

#[test]
fn held_turn_overrides_long_and_distinguishes_dial_from_button() {
    let mut p = profile();
    let bindings = &mut p.layers[0].bindings;
    bindings.insert("b1-cw".into(), Shortcut("A".into()));
    bindings.insert("tap-cw".into(), Shortcut("B".into()));
    bindings.insert("b1-long".into(), Shortcut("C".into()));
    let mut engine = Engine::new(p);
    assert!(engine.feed(Down("b1".into()), 0).is_empty());
    assert!(engine.tick(600).is_empty());
    assert_eq!(engine.feed(Turn(1), 601), [Shortcut("A".into())]);
    assert_eq!(engine.feed(Turn(1), 602), [Shortcut("A".into())]);
    assert!(engine.feed(Up("b1".into()), 603).is_empty());
    assert!(engine.feed(Down("tap".into()), 700).is_empty());
    assert_eq!(engine.feed(Turn(1), 701), [Shortcut("B".into())]);
    assert!(engine.feed(Up("tap".into()), 702).is_empty());
    assert!(engine.feed(Down("b1".into()), 800).is_empty());
    assert_eq!(engine.feed(Up("b1".into()), 1300), [Shortcut("C".into())]);
}

#[test]
fn direct_held_turn_changes_workspaces_without_taps_or_scroll() {
    let mut p = profile();
    let bindings = &mut p.layers[0].bindings;
    bindings.insert("tap-cw".into(), Workspace(0));
    bindings.insert("tap-ccw".into(), Workspace(-1));
    bindings.insert("tap".into(), Media(MediaKey::Mute));
    bindings.insert("tap-long".into(), Shortcut("Enter".into()));
    bindings.insert("tap-dbl".into(), Shortcut("Tab".into()));
    let mut engine = Engine::new(p);
    assert_eq!(engine.feed(Turn(1), 0), [Wheel(1)]);
    assert_eq!(engine.feed(HeldTurn(1), 10), [Workspace(0)]);
    assert_eq!(engine.feed(HeldTurn(-1), 30), [Workspace(-1)]);
    assert_eq!(engine.feed(HeldTurn(-1), 40), [Workspace(-1)]);
    assert_eq!(engine.feed(Turn(-1), 50), [Wheel(-1)]);
    assert!(engine.tick(1000).is_empty());
    assert!(engine.feed(Down("tap".into()), 1010).is_empty());
    assert!(engine.feed(Up("tap".into()), 1020).is_empty());
    assert_eq!(engine.tick(1320), [Media(MediaKey::Mute)]);
}

#[test]
fn direct_held_turn_uses_momentary_layer_and_inherits_before_plain_turn_fallback() {
    let mut p = profile();
    p.layers[0].momentary.insert("b1".into(), 2);
    p.layers[0].bindings.insert("tap-cw".into(), Workspace(0));
    let mut engine = Engine::new(p);
    assert!(engine.feed(Down("b1".into()), 0).is_empty());
    assert_eq!(engine.feed(HeldTurn(1), 1), [Workspace(0)]);
    assert_eq!(engine.feed(HeldTurn(-1), 2), [Media(MediaKey::Down)]);
    assert!(engine.feed(Up("b1".into()), 3).is_empty());
    assert_eq!(engine.feed(HeldTurn(-1), 4), [Wheel(-1)]);
}

#[test]
fn direct_held_turn_obeys_pass_ignore_and_rejects_invalid_directions() {
    let mut p = profile();
    p.layers[0].bindings.insert("tap-cw".into(), Workspace(0));
    p.layers[0].bindings.insert("tap-ccw".into(), Workspace(-1));
    p.layers[1].bindings.insert("tap-cw".into(), Pass);
    p.layers[1].bindings.insert("tap-ccw".into(), Ignore);
    let mut engine = Engine::new(p);
    engine.sync_focus("browser");
    assert_eq!(engine.feed(HeldTurn(1), 0), [Media(MediaKey::Up)]);
    assert!(engine.feed(HeldTurn(-1), 1).is_empty());
    for direction in [0, -2, 2] {
        assert!(engine.feed(HeldTurn(direction), 2).is_empty());
    }
}

#[test]
fn first_turn_uses_momentary_except_for_explicit_held_directions() {
    let mut p = profile();
    p.active = 1;
    p.pinned = true;
    p.layers[0].momentary.insert("b1".into(), 2);
    p.layers[1]
        .bindings
        .insert("b1-ccw".into(), Shortcut("Left".into()));
    let mut engine = Engine::new(p);
    assert!(engine.feed(Down("b1".into()), 0).is_empty());
    assert_eq!(engine.active(), 2);
    assert_eq!(engine.feed(Turn(1), 1), [Media(MediaKey::Up)]);
    assert_eq!(engine.feed(Turn(-1), 2), [Shortcut("Left".into())]);
    engine.sync_focus("editor");
    assert!(engine.feed(Up("b1".into()), 3).is_empty());
    assert_eq!(engine.active(), 1);
    assert_eq!(engine.feed(Turn(1), 4), [Wheel(1)]);
}

#[test]
fn momentary_applies_to_other_buttons_and_restores_current_app() {
    let mut p = profile();
    p.layers[0].momentary.insert("b1".into(), 2);
    p.layers[2]
        .bindings
        .insert("b2".into(), Media(MediaKey::Next));
    let mut engine = Engine::new(p);
    engine.sync_focus("browser");
    assert!(engine.feed(Down("b1".into()), 0).is_empty());
    assert_eq!(engine.feed(Down("b2".into()), 1), [Media(MediaKey::Next)]);
    engine.focus("editor");
    assert_eq!(engine.active(), 2);
    assert!(engine.feed(Up("b1".into()), 2).is_empty());
    assert_eq!(engine.active(), 3);
}

#[test]
fn disconnect_discards_pending_singles_holds_and_momentary() {
    let mut p = profile();
    p.layers[0].bindings.insert("b1-dbl".into(), Ignore);
    p.layers[0]
        .bindings
        .insert("b2-long".into(), Shortcut("Tab".into()));
    p.layers[0].momentary.insert("tap".into(), 2);
    let mut engine = Engine::new(p);
    assert!(engine.feed(Down("b1".into()), 0).is_empty());
    assert!(engine.feed(Up("b1".into()), 1).is_empty());
    assert!(engine.feed(Down("b2".into()), 2).is_empty());
    assert!(engine.feed(Down("tap".into()), 3).is_empty());
    assert_eq!(engine.active(), 2);
    engine.disconnect();
    assert_eq!(engine.active(), 0);
    assert!(engine.tick(900).is_empty());
    assert!(engine.feed(Up("tap".into()), 901).is_empty());
    assert_eq!(engine.feed(Turn(1), 902), [Wheel(1)]);
}

#[test]
fn manual_selection_lasts_until_app_changes_and_unpin_syncs_immediately() {
    let mut p = profile();
    p.active = 2;
    p.layers[0].bindings.insert("b1".into(), Layer(2));
    p.layers[0].bindings.insert("tap".into(), TogglePin);
    let mut engine = Engine::new(p);
    engine.focus("editor");
    assert_eq!(engine.active(), 2);
    engine.focus("browser");
    assert_eq!(engine.active(), 1);
    assert!(engine.feed(Down("b1".into()), 1).is_empty());
    engine.focus("Browser");
    assert_eq!(engine.active(), 2);
    engine.focus("editor");
    assert_eq!(engine.active(), 3);
    assert!(engine.feed(Down("tap".into()), 2).is_empty());
    assert!(engine.feed(Up("tap".into()), 3).is_empty());
    assert!(engine.pinned());
    engine.focus("browser");
    assert_eq!(engine.active(), 3);
    assert!(engine.feed(Down("tap".into()), 4).is_empty());
    assert_eq!(engine.active(), 1);
    engine.focus("other");
    assert_eq!(engine.active(), 0);
}

#[test]
fn pass_and_unmapped_signals_emit_original_only_and_ignore_emits_nothing() {
    let mut p = profile();
    p.signals.insert("b1".into(), Shortcut("Ctrl+C".into()));
    p.layers[0].bindings.insert("b1".into(), Pass);
    p.layers[0].bindings.insert("b2".into(), Ignore);
    let mut engine = Engine::new(p);
    assert_eq!(
        engine.feed(Down("b1".into()), 0),
        [Shortcut("Ctrl+C".into())]
    );
    assert!(engine.feed(Down("b2".into()), 1).is_empty());
    assert_eq!(
        engine.feed(Raw(Media(MediaKey::Up)), 2),
        [Media(MediaKey::Up)]
    );
}

#[test]
fn app_switch_cancels_pending_paste_even_with_a_pinned_layer() {
    let mut p = Profile {
        pinned: true,
        ..Profile::default()
    };
    p.layers[1].bindings.insert("b2-dbl".into(), Ignore);
    let mut engine = Engine::new(p);
    engine.focus("firefox");
    engine.feed(Down("b2".into()), 0);
    engine.feed(Up("b2".into()), 10);
    engine.focus("");
    engine.focus("code");
    assert!(engine.tick(310).is_empty());
    assert_eq!(engine.active(), 1);
    engine.feed(Down("b2".into()), 330);
    engine.feed(Up("b2".into()), 340);
    engine.focus("");
    engine.focus("CODE");
    assert_eq!(engine.tick(640), [Shortcut("Ctrl+V".into())]);
}

#[test]
fn app_switch_consumes_held_taps_and_long_presses_but_keeps_the_modifier_until_release() {
    let mut p = profile();
    p.layers[0]
        .bindings
        .insert("b1-long".into(), Shortcut("Tab".into()));
    p.layers[0].bindings.insert("b2-dbl".into(), Ignore);
    p.layers[0].momentary.insert("tap".into(), 2);
    let mut engine = Engine::new(p);
    engine.sync_focus("browser");
    engine.feed(Down("b1".into()), 0);
    engine.feed(Down("b2".into()), 1);
    engine.feed(Down("tap".into()), 2);
    engine.focus("editor");
    assert_eq!(engine.active(), 2);
    assert!(engine.tick(500).is_empty());
    assert!(engine.feed(Up("tap".into()), 501).is_empty());
    assert_eq!(engine.active(), 3);
    assert!(engine.feed(Up("b1".into()), 502).is_empty());
    assert!(engine.feed(Up("b2".into()), 503).is_empty());
    assert!(engine.tick(803).is_empty());
}

#[test]
fn transient_focus_gap_between_browser_windows_preserves_manual_layer() {
    let mut p = profile();
    p.active = 2;
    let mut engine = Engine::new(p);
    engine.focus("browser");
    engine.focus("");
    engine.focus("browser");
    assert_eq!(engine.active(), 2);
    engine.sync_focus("browser");
    assert_eq!(engine.active(), 1);
}
