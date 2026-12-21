use neuzot_dial_desktop::model::*;
#[test]
fn inheritance_is_not_copying() {
    let mut p = Profile::default();
    assert_eq!(p.resolve(1, "b1"), Action::Shortcut("Ctrl+C".into()));
    p.layers[1]
        .bindings
        .insert("b2".into(), Action::Shortcut("Ctrl+V".into()));
    for key in ["b1", "b2"] {
        p.layers[0].bindings.insert(key.into(), Action::Pass);
    }
    assert_eq!(p.resolve(1, "b1"), Action::Pass);
    assert_eq!(p.resolve(1, "b2"), Action::Shortcut("Ctrl+V".into()));
    p.layers[1].bindings.insert("b1".into(), Action::Ignore);
    assert_eq!(p.resolve(1, "b1"), Action::Ignore);
}
#[test]
fn invalid_inputs_and_targets_are_rejected() {
    let mut p = Profile::default();
    p.validate().unwrap();
    for (key, action) in [
        ("b8", Action::Pass),
        ("cw-long", Action::Ignore),
        ("b1", Action::Layer(15)),
        ("b2", Action::Shortcut("Ctrl+bad".into())),
    ] {
        p.layers[1].bindings.insert(key.into(), action);
        assert!(p.validate().is_err(), "{key}");
        p.layers[1].bindings.remove(key);
    }
}
#[test]
fn shortcut_modifiers_are_unambiguous() {
    assert_eq!(shortcut_codes("Ctrl+Shift+P").unwrap(), vec![29, 42, 25]);
    for bad in ["Ctrl", "Ctrl+Ctrl+A", "C+V", "Super+F25", ""] {
        assert!(shortcut_codes(bad).is_err());
    }
}

#[test]
fn modifier_order_does_not_distinguish_physical_signals() {
    let chord = Action::Shortcut("Ctrl+Shift+P".into());
    assert!(chord.same_signal(&Action::Shortcut("Shift+Ctrl+P".into())));
    assert!(!chord.same_signal(&Action::Shortcut("Shift+P".into())));
    assert!(!chord.same_signal(&Action::Shortcut("Shift+Ctrl+Q".into())));
    assert!(!Action::Wheel(1).same_signal(&Action::Wheel(-1)));
}
