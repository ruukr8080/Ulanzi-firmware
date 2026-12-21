use super::read;
use crate::model::{Action, Page};
use serde_json::{json, Value};
use std::{
    fs,
    io::{Cursor, Write},
};
use tempfile::NamedTempFile;
use zip::{write::SimpleFileOptions, ZipWriter};

fn archive(pages: &[&str], files: &[(&str, Value)]) -> NamedTempFile {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    let mut add = |name: &str, data: &Value| {
        zip.start_file(name, SimpleFileOptions::default()).unwrap();
        serde_json::to_writer(&mut zip, data).unwrap();
    };
    for (name, value) in files {
        add(
            &format!("example.ulanziProfile/Profiles/{name}/manifest.json"),
            value,
        );
    }
    add(
        "example.ulanziProfile/manifest.json",
        &json!({
            "Pages":{"Pages":pages}, "Device":{"UUID":"not-for-preview"}
        }),
    );
    let mut file = NamedTempFile::new().unwrap();
    file.write_all(b"#Version: 2\n").unwrap();
    file.write_all(&zip.finish().unwrap().into_inner()).unwrap();
    file
}

fn preview(controllers: Value) -> Page {
    let file = archive(&["one"], &[("one", json!({"Controllers":controllers}))]);
    let before = fs::read(file.path()).unwrap();
    let result = read(file.path()).unwrap();
    assert_eq!(fs::read(file.path()).unwrap(), before);
    assert_eq!(result.len(), 1);
    result.into_iter().next().unwrap()
}

fn encoder(params: Value) -> Value {
    json!({"Type":"Encoder", "Actions":{"0_2":{
        "Action":"com.ulanzi.ulanzideck.system.hotkey", "ActionParam":params
    }}})
}

fn hotkey(key: &str) -> Value {
    json!({"Action":"com.ulanzi.ulanzideck.system.hotkey","ActionParam":{"Hotkey":key}})
}

#[test]
fn follows_the_catalog_and_excludes_unlisted_pages_and_identifiers() {
    let file = archive(
        &["second", "first"],
        &[
            ("first", json!({"Controllers":[],"Name":"음악"})),
            ("unused", json!({"Controllers":[],"Name":"기타"})),
            ("second", json!({"Controllers":[],"Name":""})),
        ],
    );
    let pages = read(file.path()).unwrap();
    assert_eq!(pages.len(), 2);
    assert_eq!(pages[0].name, "페이지 1");
    assert_eq!(pages[1].name, "음악");
    assert!(!format!("{pages:?}").contains("not-for-preview"));
}

#[test]
fn distinguishes_rotations_press_and_held_windows_shortcuts() {
    let page = preview(json!([encoder(json!({
        "knob_hold_left":{"Hotkey":"Win+←"},
        "knob_hold_right":{"Hotkey":"Win+→"},
        "knob_press":{"Hotkey":"스페이스"},
        "knob_rotate_right":{"Hotkey":"마우스 휠 위"},
        "knob_rotate_left":{"Hotkey":"마우스 휠 아래"}
    }))]));
    assert_eq!(page.rows.len(), 5);
    let row = |key| {
        page.rows
            .iter()
            .find(|r| r.key.as_deref() == Some(key))
            .unwrap()
    };
    assert_eq!(row("cw").action, Some(Action::Wheel(1)));
    assert_eq!(row("ccw").action, Some(Action::Wheel(-1)));
    assert_eq!(row("tap").action, Some(Action::Shortcut("Space".into())));
    assert_eq!(page.rows.iter().filter(|r| r.reason.is_none()).count(), 3);
    for (key, original) in [("tap-ccw", "Win+←"), ("tap-cw", "Win+→")] {
        assert!(row(key).reason.as_ref().unwrap().contains("Windows"));
        assert!(row(key).source.contains(original));
        assert!(row(key).action.is_none());
    }
}

#[test]
fn keypad_coordinates_and_combo_order_never_guess_button_numbers_or_gestures() {
    let page = preview(json!([{"Type":"Keypad", "Actions":{
        "0_1":hotkey("엔터"),
        "1_0":hotkey("F18"),
        "0_0":{"Action":"com.ulanzi.ulanzideck.keylogic.combo",
            "ActionParam":{"Actions":[hotkey("Esc"),hotkey("Ctrl+S"),hotkey("Ctrl+Shift+P")]}},
        "1_2":{"Action":"com.ulanzi.dial.system.combo","ActionParam":{
            "knob_rotate_left":{"Hotkey":"Ctrl+PgUp"},
            "knob_rotate_right":{"Hotkey":"Win+PgDown"}
        }}
    }}]));
    assert_eq!(page.rows.len(), 7);
    assert!(page
        .rows
        .iter()
        .all(|r| r.key.is_none() && r.reason.is_some()));
    let row = |text: &str| page.rows.iter().find(|r| r.source.contains(text)).unwrap();
    for (original, shortcut) in [
        ("엔터", "Enter"),
        ("F18", "F18"),
        ("Ctrl+PgUp", "Ctrl+PgUp"),
    ] {
        assert_eq!(
            row(original).action,
            Some(Action::Shortcut(shortcut.into()))
        );
    }
    assert!(row("Ctrl+PgUp").source.contains("반시계"));
    assert!(row("Ctrl+PgUp").source.contains("1_2"));
    for key in ["Esc", "Ctrl+S", "Ctrl+Shift+P", "Win+PgDown"] {
        assert!(row(key).action.is_none());
    }
}

#[test]
fn window_plugin_and_launch_params_are_not_turned_into_actions() {
    let page = preview(json!([{"Type":"Keypad","Actions":{
        "0_0":{"Action":"com.ulanzi.ulanzistudio.windowMover.maximize",
            "Name":"최대화","ActionParam":{"configuredBounds":"leftHalf","screenId":"private-display"}},
        "0_1":{"Action":"external.launch","Name":"실행","ActionParam":{
            "applicationPath":"/private-command","Hotkey":"Ctrl+A","windowTitle":"private-title"
        }}
    }}]));
    assert_eq!(page.rows.len(), 2);
    assert!(page
        .rows
        .iter()
        .all(|r| r.action.is_none() && r.reason.is_some()));
    let row = page
        .rows
        .iter()
        .find(|r| r.source.contains("최대화"))
        .unwrap();
    assert!(row.source.contains("왼쪽 절반"));
    assert!(!format!("{page:?}").contains("private-"));
}

#[test]
fn duplicate_direction_is_held_on_both_rows() {
    let page = preview(json!([
        encoder(json!({"knob_rotate_left":{"Hotkey":"마우스 휠 아래"}})),
        encoder(json!({"knob_rotate_left":{"Hotkey":"Ctrl+Z"}}))
    ]));
    assert_eq!(page.rows.len(), 2);
    assert!(page
        .rows
        .iter()
        .all(|r| r.key.as_deref() == Some("ccw") && r.reason.is_some()));
}

#[test]
fn malformed_archives_and_expansion_limits_reject_the_entire_preview() {
    let empty = json!({"Controllers":[]});
    for file in [
        archive(&["missing"], &[]),
        archive(&["first", "first"], &[("first", empty.clone())]),
        archive(&["../first"], &[("../first", empty.clone())]),
        archive(&["first"], &[("first", json!({"Controllers":"invalid"}))]),
        archive(
            &["first"],
            &[(
                "first",
                json!({"Controllers":[], "padding":"x".repeat(1024 * 1024)}),
            )],
        ),
    ] {
        assert!(read(file.path()).is_err());
    }
    let file = archive(&["first"], &[("first", empty)]);
    let mut bytes = fs::read(file.path()).unwrap();
    bytes[10] = b'9';
    fs::write(file.path(), bytes).unwrap();
    assert!(read(file.path()).is_err());
}

#[test]
fn cannot_assume_two_encoders_are_one_d100h_dial() {
    let page = preview(json!([
        encoder(json!({"knob_rotate_left":{"Hotkey":"Ctrl+Z"}})),
        encoder(json!({"knob_rotate_right":{"Hotkey":"Ctrl+Y"}}))
    ]));
    assert_eq!(page.rows.len(), 2);
    assert!(page.rows.iter().all(|r| r.reason.is_some()));
}

#[test]
fn unsupported_action_keeps_its_name_without_embedded_launch_arguments() {
    let page = preview(json!([{"Type":"Keypad", "Actions":{
        "1_0":{"Action":"external.launch","ActionParam":{"Command":"private-argument"}}
    }}]));
    assert_eq!(page.rows.len(), 1);
    let row = &page.rows[0];
    assert!(row.source.contains("external.launch"));
    assert!(row.action.is_none() && row.reason.is_some());
    assert!(!row.source.contains("private-argument"));
}
