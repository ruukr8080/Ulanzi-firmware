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
fn disabled_momentary_overrides_legacy_targets_and_rejects_conflicts() {
    let mut p = Profile::default();
    p.layers[0].momentary.insert("b1".into(), 2);
    let mut json = serde_json::to_value(p).unwrap();
    assert!(json["layers"][1].get("disabled_momentary").is_none());
    json["layers"][1]["disabled_momentary"] = serde_json::json!(["b1"]);
    let mut loaded: Profile = serde_json::from_value(json).unwrap();
    loaded.validate().unwrap();
    assert_eq!(loaded.momentary(1, "b1"), None);
    assert_eq!(loaded.momentary(2, "b1"), Some(2));
    assert_eq!(
        serde_json::to_value(&loaded).unwrap()["layers"][1]["disabled_momentary"],
        serde_json::json!(["b1"])
    );
    for (layer, key) in [(0, "b2"), (1, "cw"), (1, "b1-long")] {
        let mut invalid = loaded.clone();
        invalid.layers[layer].disabled_momentary.insert(key.into());
        assert!(invalid.validate().is_err());
    }
    loaded.layers[1].momentary.insert("b1".into(), 3);
    assert!(loaded.validate().is_err());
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
