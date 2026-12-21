use super::state::*;

#[test]
fn device_and_comparison_keep_the_same_gesture_and_columns() {
    let mut selected = Selection {
        cols: [2, 1],
        ..Selection::default()
    };
    selected.cell(1, "b1-dbl");
    selected.matrix = true;
    assert_eq!(selected.input_key("b6"), "b6-dbl");
    assert_eq!(selected.input_key("cw"), "cw");
    selected.cell(2, "b6-dbl");
    assert_eq!(selected.cols, [2, 1]);
    selected.matrix = false;
    assert_eq!(selected.key, "b6-dbl");
}
use crate::model::{Action, Modifier, Mouse, MouseTarget, Page, Profile, Row};

#[test]
fn pair_assign_inherit_undo_and_trial_are_independent() {
    let mut e = Editor::new(Profile::default());
    e.pair();
    assert_eq!(e.draft.resolve(1, "cw"), Action::Wheel(1));
    assert_eq!(e.draft.resolve(1, "ccw"), Action::Wheel(-1));
    e.selected.matrix = true;
    let copy = Action::Shortcut("Ctrl+C".into());
    e.assign(1, "b1", Pick::Direct(copy.clone()));
    assert_eq!(e.draft.layers[1].bindings.get("b1"), Some(&copy));
    e.assign(1, "b1", Pick::Inherit);
    assert!(!e.draft.layers[1].bindings.contains_key("b1"));
    e.undo();
    assert_eq!(e.draft.layers[1].bindings.get("b1"), Some(&copy));
    e.assign(1, "b1", Pick::Held(Some(3)));
    assert_eq!(e.draft.momentary(1, "b1"), Some(3));
    assert_eq!(e.draft.resolve(1, "b1"), copy);
    e.assign(2, "ccw", Pick::Held(Some(3)));
    assert_eq!(e.draft.active, 1);
    let mut test = e.trial();
    test.draft.pinned = true;
    test.select(3, "tap");
    assert_eq!(e.selected.key, "b1");
    assert_eq!(e.draft.active, 1);
    assert!(!e.draft.pinned);
    assert!(e.selected.matrix);
}

#[test]
fn disabling_a_momentary_layer_overrides_an_inherited_target() {
    let mut e = Editor::new(Profile::default());
    e.assign(0, "b1", Pick::Held(Some(3)));
    e.assign(1, "b1", Pick::Held(None));
    assert_eq!(e.draft.momentary(1, "b1"), None);
    assert_eq!(e.draft.momentary(2, "b1"), Some(3));
    assert_eq!(
        simulate(&mut e, "b1", "firefox"),
        [Action::Shortcut("Ctrl+C".into())]
    );
    e.undo();
    assert_eq!(e.draft.momentary(1, "b1"), Some(3));
}

#[test]
fn momentary_choices_can_restore_inheritance_or_assign_a_new_target() {
    let mut e = Editor::new(Profile::default());
    e.assign(0, "b1", Pick::Held(Some(3)));
    assert!(!super::shelf::choices(5, &e.draft).contains(&Pick::InheritHeld));
    e.assign(1, "b1", Pick::Held(None));
    assert_eq!(Pick::held(&e.draft, 1, "b1"), Pick::Held(None));
    assert!(super::shelf::choices(5, &e.draft).contains(&Pick::InheritHeld));
    e.assign(1, "b1", Pick::InheritHeld);
    assert_eq!(Pick::held(&e.draft, 1, "b1"), Pick::InheritHeld);
    assert_eq!(e.draft.momentary(1, "b1"), Some(3));
    e.assign(1, "b1", Pick::Held(None));
    e.assign(1, "b1", Pick::Held(Some(2)));
    e.draft.validate().unwrap();
    assert_eq!(e.draft.momentary(1, "b1"), Some(2));
    assert_eq!(
        simulate(&mut e, "b1-cw", "firefox"),
        [Action::Shortcut("Ctrl+Y".into())]
    );
}

#[test]
fn studio_conflicts_require_an_explicit_choice_and_skip_unselected_bindings() {
    let row = |k: &str, a| Row {
        key: Some(k.to_owned()),
        source: "출처".into(),
        action: Some(a),
        reason: None,
    };
    let mut e = Editor::new(Profile::default());
    e.draft.layers[1]
        .bindings
        .insert("b1-cw".into(), Action::Ignore);
    let old = e.draft.clone();
    let mut data = Import::new(vec![Page {
        name: "Studio".into(),
        rows: vec![
            row("b1", Action::Shortcut("Enter".into())),
            row("b1", Action::Shortcut("Esc".into())),
            row("cw", Action::Wheel(1)),
            row("ccw", Action::Wheel(-1)),
            Row {
                reason: Some("모호".into()),
                ..row("b4", Action::Ignore)
            },
        ],
    }]);
    assert_eq!(data.checked, vec![false, false, true, true, false]);
    data.target = Some(1);
    data.checked[0] = true;
    data.checked[1] = true;
    assert!(data.merge(&mut e).is_err());
    data.checked[1] = false;
    data.merge(&mut e).unwrap();
    assert_eq!(e.draft.resolve(1, "cw"), Action::Wheel(1));
    assert_eq!(e.draft.resolve(1, "b1"), Action::Shortcut("Enter".into()));
    assert_eq!(e.draft.resolve(1, "b4"), Action::Shortcut("Ctrl+T".into()));
    assert_eq!(e.draft.resolve(1, "ccw"), Action::Wheel(-1));
    assert_eq!(e.draft.resolve(1, "b1-cw"), Action::Ignore);
    e.undo();
    assert_eq!(e.draft, old);
    data.target = None;
    data.merge(&mut e).unwrap();
    assert_eq!(e.draft.layers.len(), 5);
    assert_eq!(e.draft.layers[4].bindings.len(), 3);
}

#[test]
fn review_shows_only_proposed_device_collisions() {
    let mut p = Profile::default();
    p.layers[1]
        .bindings
        .insert("b1".into(), Action::Shortcut("Ctrl+V".into()));
    let after = proposed_signals(&p, 1);
    assert_eq!(duplicate(&after, "b1"), Some("b2"));
    assert_eq!(duplicate(&p.signals, "b1"), None);
    for key in ["b1", "b2"] {
        p.layers[1]
            .bindings
            .insert(key.into(), Action::Shortcut("Space".into()));
    }
    assert_eq!(duplicate(&proposed_signals(&p, 1), "b1"), None);
}

#[test]
fn trial_uses_the_gesture_engine_without_executing_applications() {
    let mut editor = Editor::new(Profile::default());
    editor.pair();
    editor.assign(1, "b1", Pick::Held(Some(3)));
    let mut t = editor.trial();
    assert_eq!(simulate(&mut t, "cw", "firefox"), vec![Action::Wheel(1)]);
    assert_eq!(
        simulate(&mut t, "b1-cw", "firefox"),
        vec![Action::Media(crate::model::Media::Up)]
    );
    assert_eq!(t.draft.active, 1);
    t.assign(
        1,
        "b1-dbl",
        Pick::Direct(Action::Launch("/no/such/file".into())),
    );
    assert_eq!(
        simulate(&mut t, "b1-dbl", "firefox"),
        vec![Action::Launch("/no/such/file".into())]
    );
}

use super::{paint::fonts, Pane, Workbench};
use eframe::egui::{
    pos2, vec2, Context, Event, FullOutput, Key, Modifiers, PointerButton, Pos2, RawInput, Rect,
    Shape,
};
fn frame(app: &mut Workbench, ctx: &Context, events: Vec<Event>) -> FullOutput {
    let input = RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1080., 740.))),
        events,
        ..Default::default()
    };
    let mut out = ctx.run_ui(input, |ui| app.show(ui));
    out.textures_delta.clear();
    out
}
fn drag(app: &mut Workbench, ctx: &Context, from: Pos2, to: Pos2) {
    let button = |pos, pressed| Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    frame(
        app,
        ctx,
        vec![Event::PointerMoved(from), button(from, true)],
    );
    if from != to {
        frame(app, ctx, vec![Event::PointerMoved(to)]);
    }
    frame(app, ctx, vec![button(to, false)]);
    frame(app, ctx, vec![]);
}
fn click(app: &mut Workbench, ctx: &Context, x: f32, y: f32) {
    drag(app, ctx, pos2(x, y), pos2(x, y));
}
fn label_pos(out: &FullOutput, label: &str) -> Pos2 {
    out.shapes
        .iter()
        .rev()
        .find_map(|s| match &s.shape {
            Shape::Text(t) if t.galley.text() == label => {
                let rect = t.visual_bounding_rect();
                assert!(
                    s.clip_rect.contains_rect(rect),
                    "clipped {label} at {rect:?}, visible {:?}",
                    s.clip_rect
                );
                Some(rect.center())
            }
            _ => None,
        })
        .unwrap_or_else(|| panic!("missing button {label}"))
}
fn click_label(app: &mut Workbench, ctx: &Context, label: &str) {
    let pos = label_pos(&frame(app, ctx, vec![]), label);
    drag(app, ctx, pos, pos);
}
fn press(app: &mut Workbench, ctx: &Context, key: Key, modifiers: Modifiers) {
    frame(
        app,
        ctx,
        vec![Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        }],
    );
}
#[test]
fn mouse_shortcuts_start_unmodified_and_only_assign_on_confirmation() {
    let ctx = Context::default();
    fonts(&ctx);
    let mut app = Workbench::new(Ok(Profile::default()), |p, _| p.validate());
    app.editor.select(1, "b1-dbl");
    for label in [
        "＋ 사용자 단축키",
        "마우스",
        "사이드 버튼 4",
        "이 조합 지정",
    ] {
        click_label(&mut app, &ctx, label);
    }
    assert!(app.pane.is_none());
    assert_eq!(
        app.editor.draft.resolve(1, "b1-dbl"),
        Action::Click(Mouse::Side4)
    );
    assert_eq!(app.editor.history.len(), 1);
    assert_eq!(app.editor.selected.key, "b1-dbl");
    press(&mut app, &ctx, Key::Z, Modifiers::COMMAND);
    assert_eq!(app.editor.draft, app.saved);
    for label in ["＋ 사용자 단축키", "마우스", "휠 위", "Ctrl"] {
        click_label(&mut app, &ctx, label);
    }
    press(&mut app, &ctx, Key::Escape, Modifiers::NONE);
    assert!(app.pane.is_none());
    assert_eq!(app.editor.draft, app.saved);
}

#[test]
fn switching_shortcut_types_keeps_keyboard_and_mouse_combinations_independent() {
    let ctx = Context::default();
    fonts(&ctx);
    let mut app = Workbench::new(Ok(Profile::default()), |p, _| p.validate());
    for label in [
        "＋ 사용자 단축키",
        "마우스",
        "휠 위",
        "Ctrl",
        "키보드",
        "마우스",
        "이 조합 지정",
    ] {
        click_label(&mut app, &ctx, label);
    }
    let action = Action::ModifiedMouse {
        modifiers: vec![Modifier::Ctrl],
        target: MouseTarget::WheelUp,
    };
    assert_eq!(app.editor.draft.resolve(1, "cw"), action);
    assert_eq!(simulate(&mut app.editor.trial(), "cw", "firefox"), [action]);
    for label in [
        "＋ 사용자 단축키",
        "마우스",
        "Alt",
        "키보드",
        "이 조합 지정",
    ] {
        click_label(&mut app, &ctx, label);
    }
    assert_eq!(
        app.editor.draft.resolve(1, "cw"),
        Action::Shortcut("Ctrl+Shift+P".into())
    );
}

#[test]
fn mouse_shelf_includes_all_buttons_and_both_wheel_directions() {
    let ctx = Context::default();
    fonts(&ctx);
    let mut app = Workbench::new(Ok(Profile::default()), |p, _| p.validate());
    app.group = 2;
    for target in MouseTarget::ALL {
        click_label(&mut app, &ctx, target.label());
        assert_eq!(app.editor.draft.resolve(1, "cw"), target.action(vec![]));
    }
}

#[test]
fn minimum_window_fits_the_mouse_shortcut_controls() {
    let ctx = Context::default();
    fonts(&ctx);
    let mut app = Workbench::new(Ok(Profile::default()), |p, _| p.validate());
    for label in [
        "＋ 사용자 단축키",
        "마우스",
        "사이드 버튼 4",
        "Shift",
        "Ctrl",
        "Super",
        "Alt",
    ] {
        click_label(&mut app, &ctx, label);
    }
    let narrow = || RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(380., 430.))),
        ..Default::default()
    };
    ctx.run_ui(narrow(), |ui| app.show(ui))
        .textures_delta
        .clear();
    let mut out = ctx.run_ui(narrow(), |ui| app.show(ui));
    out.textures_delta.clear();
    for target in MouseTarget::ALL {
        label_pos(&out, target.label());
    }
    label_pos(&out, "Ctrl+Alt+Shift+Super+사이드 버튼 4");
    label_pos(&out, "이 조합 지정");
}

#[test]
fn pointer_drag_and_keyboard_work_in_the_native_layout() {
    let ctx = Context::default();
    fonts(&ctx);
    let mut app = Workbench::new(Ok(Profile::default()), |p, _| p.validate());
    frame(&mut app, &ctx, vec![]);
    click(&mut app, &ctx, 850., 245.);
    assert_eq!(app.editor.draft.resolve(1, "cw"), Action::Wheel(1));
    click(&mut app, &ctx, 130., 385.);
    assert_eq!(app.editor.selected.key, "b1");
    click(&mut app, &ctx, 740., 345.);
    assert_eq!(app.editor.draft.resolve(1, "b1"), Action::Wheel(1));
    drag(&mut app, &ctx, pos2(940., 345.), pos2(550., 385.));
    assert_eq!(app.editor.draft.resolve(1, "b6"), Action::Wheel(-1));
    press(&mut app, &ctx, Key::Z, Modifiers::COMMAND);
    assert_eq!(
        app.editor.draft.resolve(1, "b6"),
        Profile::default().resolve(1, "b6")
    );
    click(&mut app, &ctx, 159., 135.);
    assert!(app.editor.selected.matrix);
    click(&mut app, &ctx, 440., 220.);
    assert_eq!(app.editor.draft.active, 2);
    assert_eq!(app.editor.selected.key, "cw");
    click(&mut app, &ctx, 850., 710.);
    assert!(matches!(app.pane, Some(Pane::Trial(_))));
    press(&mut app, &ctx, Key::Escape, Modifiers::NONE);
    assert!(app.pane.is_none());
    assert!(app.editor.selected.matrix);
    assert_eq!(app.editor.draft.active, 2);
}

#[test]
fn switching_studio_pages_keeps_explicit_exclusions() {
    let page = Page {
        name: "page".into(),
        rows: vec![Row {
            source: "Wheel".into(),
            key: Some("cw".into()),
            action: Some(Action::Wheel(1)),
            reason: None,
        }],
    };
    let mut data = Import::new(vec![page.clone(), page]);
    data.checked[0] = false;
    data.name = "다른 이름".into();
    data.switch(1);
    assert!(data.checked[0]);
    data.switch(0);
    assert!(!data.checked[0]);
    assert_eq!(data.name, "다른 이름");
}

#[test]
fn single_layer_comparison_is_safe_even_with_long_names() {
    let mut profile = Profile::default();
    profile.layers.truncate(1);
    profile.active = 0;
    profile.layers[0].name = "긴 이름".repeat(12);
    profile.validate().unwrap();
    let ctx = Context::default();
    fonts(&ctx);
    let mut app = Workbench::new(Ok(profile), |p, _| p.validate());
    app.editor.selected.matrix = true;
    for width in [380., 670., 728., 1080.] {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(width, 740.))),
            ..Default::default()
        };
        ctx.run_ui(input, |ui| app.show(ui)).textures_delta.clear();
        assert_eq!(app.editor.draft.active, 0);
    }
}

#[test]
fn pin_save_and_unpin_with_failed_save_keep_the_expected_drafts() {
    let ctx = Context::default();
    fonts(&ctx);
    let mut app = Workbench::new(Ok(Profile::default()), |p, _| p.validate());
    app.apply_profile = |profile, saved| {
        assert!(!saved.pinned);
        assert!(profile.pinned);
        profile.validate()
    };
    frame(&mut app, &ctx, vec![]);
    click(&mut app, &ctx, 1030., 80.);
    assert!(app.editor.draft.pinned);
    assert!(!app.saved.pinned);
    click(&mut app, &ctx, 1000., 706.);
    assert!(app.saved.pinned);
    assert!(app.editor.history.is_empty());
    click(&mut app, &ctx, 1030., 80.);
    assert!(!app.editor.draft.pinned);
    app.apply_profile = |_, _| anyhow::bail!("쓰기 실패");
    click(&mut app, &ctx, 1000., 706.);
    assert!(app.saved.pinned);
    assert!(!app.editor.draft.pinned);
    assert_eq!(app.editor.history.len(), 1);
    app.apply_profile = |profile, saved| {
        assert!(saved.pinned);
        profile.validate()
    };
    click(&mut app, &ctx, 1000., 706.);
    assert!(!app.saved.pinned);
}

#[test]
fn equivalent_modifiers_are_one_physical_signal() {
    let mut p = Profile::default();
    p.signals
        .insert("b1".into(), Action::Shortcut("Ctrl+Shift+P".into()));
    p.signals
        .insert("b2".into(), Action::Shortcut("Shift+Ctrl+P".into()));
    assert_eq!(duplicate(&p.signals, "b1"), Some("b2"));
    let mut t = Editor::new(p);
    assert_eq!(
        simulate(&mut t, "b1-dbl", "firefox"),
        vec![Action::Shortcut("Ctrl+Shift+P".into()); 2]
    );
}

#[test]
fn held_turn_checks_both_physical_signals_independently() {
    let mut e = Editor::new(Profile::default());
    e.pair();
    e.assign(1, "b1-cw", Pick::Direct(Action::Shortcut("Esc".into())));
    let turn = e.draft.signals["cw"].clone();
    let button = e.draft.signals["b1"].clone();
    e.draft.signals.insert("b2".into(), turn.clone());
    assert_eq!(
        simulate(&mut e, "b1-cw", "firefox"),
        vec![turn, button.clone()]
    );
    e.draft.signals.insert("b2".into(), button.clone());
    assert_eq!(
        simulate(&mut e, "b1-cw", "firefox"),
        vec![button, Action::Wheel(1)]
    );
}

#[test]
fn selecting_base_preserves_the_other_comparison_column() {
    let mut selected = Selection {
        cols: [2, 1],
        ..Default::default()
    };
    selected.cell(0, "b1");
    assert_eq!(selected.cols, [0, 1]);
    selected.cell(1, "cw");
    assert_eq!(selected.cols, [0, 1]);
}
#[test]
fn saving_edits_to_the_base_does_not_retarget_a_pinned_layer() {
    let mut app = Workbench::new(
        Ok(Profile {
            active: 3,
            pinned: true,
            ..Profile::default()
        }),
        |p, _| p.validate(),
    );
    app.editor.select(0, "cw");
    app.editor.pair();
    app.apply();
    assert!(app.saved.pinned);
    assert_eq!(app.saved.active, 3);
    assert_eq!(app.saved.resolve(0, "cw"), Action::Wheel(1));
    assert_eq!(app.editor.draft.active, 0);
    assert_eq!(app.editor.trial().draft.active, 3);
}
#[test]
fn pinning_then_importing_a_new_layer_preserves_the_pin_when_saving() {
    let ctx = Context::default();
    fonts(&ctx);
    let mut app = Workbench::new(Ok(Profile::default()), |p, _| p.validate());
    app.editor.select(3, "tap");
    frame(&mut app, &ctx, vec![]);
    click(&mut app, &ctx, 1030., 80.);
    let page = Page {
        name: "new".into(),
        rows: vec![Row {
            source: "Wheel".into(),
            key: Some("cw".into()),
            action: Some(Action::Wheel(1)),
            reason: None,
        }],
    };
    Import::new(vec![page]).merge(&mut app.editor).unwrap();
    app.apply();
    assert_eq!(app.saved.active, 3);
    assert!(app.saved.pinned);
    assert_eq!(app.editor.draft.active, 4);
}

#[test]
fn dedicated_trial_uses_physical_buttons_and_a_single_held_turn() {
    let ctx = Context::default();
    fonts(&ctx);
    let mut app = Workbench::new(Ok(Profile::default()), |p, _| p.validate());
    let e = &mut app.editor;
    e.pair();
    e.assign(1, "tap", Pick::Direct(Action::Shortcut("Space".into())));
    e.assign(1, "tap-long", Pick::Direct(Action::Shortcut("Esc".into())));
    e.assign(1, "b1-long", Pick::Direct(Action::Wheel(1)));
    e.assign(1, "tap-cw", Pick::Direct(Action::Workspace(0)));
    e.draft.signals.insert("b1".into(), Action::Wheel(-1));
    e.draft
        .signals
        .insert("b2".into(), e.draft.signals["cw"].clone());
    app.status = "PC 적용 중 · D100H 전용 모드".into();
    frame(&mut app, &ctx, vec![]);
    let mut trial = app.editor.trial();
    assert_eq!(
        simulate(&mut trial, "tap-cw", "firefox"),
        [Action::Workspace(0)]
    );
    assert_eq!(
        simulate(&mut trial, "tap-ccw", "firefox"),
        [Action::Wheel(-1)]
    );
    assert_eq!(simulate(&mut trial, "cw", "firefox"), [Action::Wheel(1)]);
    assert_eq!(
        simulate(&mut trial, "b1-long", "firefox"),
        [Action::Wheel(1)]
    );
    assert_eq!(
        simulate(&mut trial, "tap-long", "firefox"),
        [Action::Shortcut("Space".into())]
    );
    let result = super::trial_result(&mut trial, "tap-cw", "firefox");
    assert!(!result.contains(" + ") && !result.contains("음량"));
    app.status = "PC 적용 중 · 전용 모드 연결 중".into();
    frame(&mut app, &ctx, vec![]);
    assert_eq!(
        simulate(&mut app.editor.trial(), "cw", "firefox"),
        [app.editor.draft.signals["cw"].clone()]
    );
}

#[test]
fn button_with_a_wheel_signal_releases_before_long_press_or_turn() {
    let mut e = Editor::new(Profile::default());
    e.pair();
    e.draft.signals.insert("b1".into(), Action::Wheel(-1));
    let tap = Action::Shortcut("F18".into());
    e.assign(1, "b1", Pick::Direct(tap.clone()));
    e.assign(1, "b1-cw", Pick::Direct(Action::Shortcut("Esc".into())));
    e.assign(1, "b1-long", Pick::Direct(Action::Shortcut("Space".into())));
    assert_eq!(simulate(&mut e, "b1-long", "firefox"), vec![tap.clone()]);
    assert_eq!(
        simulate(&mut e, "b1-cw", "firefox"),
        vec![tap, Action::Wheel(1)]
    );
    e.assign(1, "b1", Pick::Direct(Action::Ignore));
    let result = super::trial_result(&mut e, "b1-long", "firefox");
    assert!(result.contains("입력 무시") && !result.contains("Space"));
}
