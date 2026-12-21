//! Read-only Studio preview. Only known hotkeys can propose PC actions.
//! Coordinates, plug-in settings and action order never identify physical buttons.
mod archive;
pub use archive::read;

use crate::model::{input_label, shortcut_codes, Action, Page, Row};
use anyhow::{ensure, Result};
use serde::Deserialize;
use serde_json::Value;
use std::collections::BTreeMap;

const HOTKEY: &str = "com.ulanzi.ulanzideck.system.hotkey";
const COMBO: &str = "com.ulanzi.ulanzideck.keylogic.combo";
const HELD_TURN: &str = "com.ulanzi.dial.system.combo";
const MAXIMIZE: &str = "com.ulanzi.ulanzistudio.windowMover.maximize";

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Manifest {
    #[serde(default)]
    name: String,
    controllers: Vec<Controller>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Controller {
    #[serde(rename = "Type")]
    kind: String,
    actions: BTreeMap<String, Item>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Item {
    action: String,
    #[serde(default)]
    name: String,
    #[serde(default)]
    action_param: Value,
}

fn label(s: &str) -> String {
    s.trim()
        .chars()
        .filter(|c| !c.is_control())
        .take(64)
        .collect()
}

fn preview(manifest: Manifest, number: usize) -> Result<Page> {
    let mut name = label(&manifest.name);
    if name.is_empty() {
        name = format!("페이지 {number}");
    }
    let mut rows = Vec::new();
    let encoders: usize = manifest
        .controllers
        .iter()
        .filter(|controller| controller.kind == "Encoder")
        .map(|controller| controller.actions.len())
        .sum();
    for controller in manifest.controllers {
        for (position, item) in controller.actions {
            convert(&mut rows, &controller.kind, &label(&position), item)?;
            ensure!(rows.len() <= 128, "Studio 페이지에 조작이 너무 많습니다");
        }
    }
    let mut counts = BTreeMap::new();
    for key in rows.iter().filter_map(|row| row.key.clone()) {
        *counts.entry(key).or_insert(0) += 1;
    }
    for row in &mut rows {
        if row.key.as_ref().is_some_and(|key| counts[key] > 1) {
            row.reason = Some("같은 입력의 후보 중 하나를 선택하세요".into());
        } else if encoders > 1 && row.key.is_some() && row.reason.is_none() {
            row.reason = Some("여러 다이얼 중 사용할 조작을 확인하세요".into());
        }
    }
    Ok(Page { name, rows })
}

fn held(source: String, reason: &str) -> Row {
    Row {
        source,
        key: None,
        action: None,
        reason: Some(reason.into()),
    }
}

fn hotkey(source: &str, key: Option<&str>, params: &Value) -> Row {
    let raw = params["Hotkey"].as_str().unwrap_or_default();
    let (action, reason) = match raw {
        "마우스 휠 위" => (Some(Action::Wheel(1)), None),
        "마우스 휠 아래" => (Some(Action::Wheel(-1)), None),
        s if s
            .split('+')
            .any(|k| matches!(k, "Win" | "Windows" | "Super" | "Meta")) =>
        {
            (None, Some("Windows 단축키에 대응할 동작을 선택하세요"))
        }
        s => {
            let chord = match s {
                "스페이스" => "Space",
                "엔터" => "Enter",
                other => other,
            };
            if shortcut_codes(chord).is_ok() {
                (Some(Action::Shortcut(chord.into())), None)
            } else {
                (None, Some("단축키를 확인하세요"))
            }
        }
    };
    let reason = reason.or_else(|| key.is_none().then_some("실제 버튼 위치를 선택하세요"));
    Row {
        source: format!("{source} · {}", label(raw)),
        key: key.map(String::from),
        action,
        reason: reason.map(String::from),
    }
}

fn convert(rows: &mut Vec<Row>, kind: &str, position: &str, item: Item) -> Result<()> {
    let params = &item.action_param;
    let button = format!("버튼 {position}");
    let before = rows.len();
    match (kind, item.action.as_str()) {
        ("Encoder", HOTKEY) => {
            for (field, key) in [
                ("knob_rotate_right", "cw"),
                ("knob_rotate_left", "ccw"),
                ("knob_press", "tap"),
                ("knob_hold_right", "tap-cw"),
                ("knob_hold_left", "tap-ccw"),
            ] {
                if let Some(param) = params.get(field) {
                    let source = format!("{} ({position})", input_label(key));
                    rows.push(hotkey(&source, Some(key), param));
                }
            }
        }
        ("Keypad", HOTKEY) => rows.push(hotkey(&button, None, params)),
        ("Keypad", HELD_TURN) => {
            for (field, key) in [("knob_rotate_right", "cw"), ("knob_rotate_left", "ccw")] {
                if let Some(param) = params.get(field) {
                    let source = format!("{button} 누른 채 {}", input_label(key));
                    rows.push(hotkey(&source, None, param));
                }
            }
        }
        ("Keypad", COMBO) => {
            if let Some(items) = params["Actions"].as_array() {
                ensure!(items.len() <= 128, "Studio 조합에 동작이 너무 많습니다");
                for action in items {
                    let original = if action["Action"] == HOTKEY {
                        action["ActionParam"]["Hotkey"].as_str()
                    } else {
                        action["Name"].as_str()
                    };
                    rows.push(held(
                        format!(
                            "{button} · 동작 조합 · {}",
                            label(original.unwrap_or("플러그인"))
                        ),
                        "한 번·두 번·길게 누르기의 순서를 확인하세요",
                    ));
                }
            }
        }
        ("Keypad", MAXIMIZE) if params["configuredBounds"] == "leftHalf" => {
            rows.push(held(
                format!("{button} · 최대화 / 왼쪽 절반"),
                "창 배치 이름과 저장된 위치가 다릅니다",
            ));
        }
        _ => {}
    }
    if before == rows.len() {
        let source = if kind == "Keypad" {
            button
        } else {
            format!("{} {position}", label(kind))
        };
        let original = if item.name.trim().is_empty() {
            &item.action
        } else {
            &item.name
        };
        rows.push(held(
            format!("{source} · {}", label(original)),
            "지원하지 않는 Studio 동작입니다",
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests;
