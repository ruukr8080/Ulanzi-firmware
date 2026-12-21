use super::{canvas::*, paint::*, state::*};
use crate::model::*;
use eframe::egui::*;

pub fn choices(group: usize, p: &Profile) -> Vec<Pick> {
    use Action::{Media as M, Wheel as W, Workspace as WS};
    let shortcut = |key: &str| Action::Shortcut(key.into());
    let mut list: Vec<Pick> = match group {
        0 => vec![
            W(1),
            W(-1),
            M(Media::Up),
            M(Media::Down),
            shortcut("Ctrl+C"),
            shortcut("Ctrl+V"),
            shortcut("Ctrl+Shift+P"),
            M(Media::Play),
        ],
        1 => [
            "Ctrl+Shift+P",
            "Space",
            "Enter",
            "Esc",
            "F18",
            "Ctrl+W",
            "Ctrl+T",
            "Ctrl+F",
            "Ctrl+PgDown",
            "Ctrl+PgUp",
            "Ctrl+C",
            "Ctrl+V",
            "Ctrl+Z",
            "Ctrl+Y",
        ]
        .into_iter()
        .map(shortcut)
        .collect(),
        2 => MouseTarget::ALL
            .into_iter()
            .map(|target| target.action(vec![]))
            .collect(),
        3 => [
            Media::Up,
            Media::Down,
            Media::Mute,
            Media::Play,
            Media::Prev,
            Media::Next,
        ]
        .into_iter()
        .map(M)
        .collect(),
        4 => vec![
            Action::Window(crate::model::Window::Maximize),
            Action::Window(crate::model::Window::SwapLeft),
            Action::Window(crate::model::Window::SwapRight),
            WS(-1),
            WS(0),
        ]
        .into_iter()
        .chain((1..=9).map(WS))
        .collect(),
        5 => (0..p.layers.len())
            .map(Action::Layer)
            .chain([Action::TogglePin])
            .collect(),
        _ => vec![Action::Ignore, Action::Pass],
    }
    .into_iter()
    .map(Pick::Direct)
    .collect();
    if group == 5 {
        list.push(Pick::Held(None));
        if p.active != 0 {
            list.push(Pick::InheritHeld);
        }
        list.extend((0..p.layers.len()).map(|i| Pick::Held(Some(i))));
    }
    if group == 6 && p.active != 0 {
        list.push(Pick::Inherit);
    }
    list
}

pub fn gesture(ui: &mut Ui, r: Rect, e: &mut Editor) -> bool {
    let (u, suffix) = e
        .selected
        .key
        .split_once('-')
        .unwrap_or((&e.selected.key, ""));
    if rotation(u) {
        return false;
    }
    let labels = [
        "한 번 누르기",
        "두 번 누르기",
        "길게 누르기",
        "누른 채 시계 방향",
        "누른 채 반시계 방향",
    ]
    .map(String::from);
    let suffixes = ["", "dbl", "long", "cw", "ccw"];
    let selected = suffixes.iter().position(|&s| s == suffix).unwrap_or(0);
    if let Some(i) = combo(ui, r, "누르기 방식", &labels, selected) {
        e.selected.key = if i == 0 {
            u.to_owned()
        } else {
            format!("{u}-{}", suffixes[i])
        };
        return true;
    }
    false
}
fn heading(ui: &mut Ui, r: Rect, e: &mut Editor) {
    let c = colors(ui);
    let w = r.width();
    let layer = e.draft.active;
    let name = &e.draft.layers[layer].name;
    let u = unit(&e.selected.key).to_owned();
    let hero = area(r, 0., 0., 40., 40.);
    ui.painter().rect_filled(hero, 10, c.soft);
    icon(
        ui.painter(),
        hero.center(),
        22.,
        c.link,
        if u.starts_with('b') { "tap" } else { &u },
    );
    let space = w - 50. - if rotation(&u) { 0. } else { 141. };
    text(
        ui,
        area(r, 50., 0., space, 17.),
        &if rotation(&u) && e.dedicated {
            format!("{name} 레이어 · D100H 전용 모드")
        } else if rotation(&u) && duplicate(&e.draft.signals, &u).is_some() {
            format!("{name} 레이어 · 중복 신호 통과")
        } else {
            format!("{name} 레이어")
        },
        12.,
        false,
        c.dim,
    );
    text(
        ui,
        area(r, 50., 16., space, 25.),
        &input_label(&u),
        16.,
        true,
        c.ink,
    );
    gesture(ui, area(r, w - 139., 3., 139., 34.), e);
    let key = e.selected.key.clone();
    let assigned = area(r, 0., 51., w, 49.);
    box_fill(ui, assigned, c.bar, c.rule);
    let v = e.draft.resolve(layer, &key);
    icon(
        ui.painter(),
        assigned.left_center() + vec2(21., 0.),
        18.,
        c.ink,
        glyph(&v),
    );
    let title = label(&e.draft, layer, &key);
    let title_rect = area(assigned, 40., 0., w - 163., 49.);
    text(ui, title_rect, &title, 14., true, c.ink);
    ui.interact(
        title_rect,
        ui.make_persistent_id("지정한 동작"),
        Sense::hover(),
    )
    .on_hover_text(title);
    let mut kinds = vec!["직접 지정", "입력 무시", "신호 그대로"];
    if layer != 0 {
        kinds.push("기본값 상속");
    } else if key.contains('-') {
        kinds.push("지정 해제");
    }
    let current = match e.draft.layers[layer].bindings.get(&key) {
        Some(Action::Ignore) => 1,
        Some(Action::Pass) => 2,
        None if kinds.len() > 3 => 3,
        _ => 0,
    };
    if let Some(idx) = combo(
        ui,
        area(assigned, w - 115., 8., 107., 33.),
        "입력 처리 방식",
        &kinds.into_iter().map(String::from).collect::<Vec<_>>(),
        current,
    ) {
        let pick = match idx {
            0 if matches!(v, Action::Pass | Action::Ignore) => {
                e.msg = "동작 보관함에서 동작을 선택하세요.".into();
                return;
            }
            0 => Pick::Direct(v),
            1 => Pick::Direct(Action::Ignore),
            2 => Pick::Direct(Action::Pass),
            _ => Pick::Inherit,
        };
        e.assign(layer, &key, pick);
    }
    let line = area(r, 0., 109., w, 34.);
    if rotation(&u) {
        let map = &e.draft.layers[layer].bindings;
        let done =
            map.get("cw") == Some(&Action::Wheel(1)) && map.get("ccw") == Some(&Action::Wheel(-1));
        if button(
            ui,
            line,
            if done {
                "✓  양방향 스크롤 지정됨"
            } else {
                "양방향 스크롤로 지정"
            },
            done,
        ) && !done
        {
            e.pair();
        }
    } else if e.dedicated && u == "tap" {
        let (input, note) = if let Some(dir) = held_turn(&key) {
            (
                format!("D100H 전용 · 누른 채 {} · 단일 신호", input_label(dir)),
                "미지정 시 일반 회전 동작을 실행합니다.",
            )
        } else {
            (
                "D100H 전용 · 뗄 때 짧은 누름으로 처리".into(),
                "다이얼 길게 누르기는 확인되지 않았습니다.",
            )
        };
        text(ui, area(line, 0., 0., w, 18.), &input, 12., false, c.dim);
        text(ui, area(line, 0., 19., w, 18.), note, 12., false, c.dim);
    } else {
        let signals = &e.draft.signals;
        let turn = held_turn(&key);
        let raw = &signals[turn.unwrap_or(&u)];
        let resolved = e.draft.resolve(layer, &key);
        let conflict = !e.dedicated
            && (duplicate(signals, &u).is_some()
                || turn.is_some_and(|dir| duplicate(signals, dir).is_some()));
        let pulse = !e.dedicated && pulse_button(&e.draft, &key);
        let route = if conflict {
            "중복 신호 통과"
        } else if pulse && (key.ends_with("-long") || turn.is_some()) {
            "즉시 놓음 · 길게 누르기 불가"
        } else if resolved == Action::Ignore {
            "입력 무시"
        } else if (!e.dedicated && resolved.same_signal(raw)) || resolved == Action::Pass {
            "신호 그대로"
        } else {
            "PC에서 변환"
        };
        text(
            ui,
            area(line, 0., 0., w, 18.),
            &if e.dedicated {
                format!("D100H 전용 · {}  →  {route}", input_label(&key))
            } else {
                format!("장치 신호 · {}  →  {route}", signal_label(&e.draft, &key))
            },
            12.,
            false,
            if conflict || pulse { c.warn } else { c.dim },
        );
        let target = e
            .draft
            .momentary(layer, &u)
            .map(|i| e.draft.layers[i].name.as_str())
            .unwrap_or("없음");
        let source = match Pick::held(&e.draft, layer, &u) {
            Pick::InheritHeld => "기본값 상속",
            Pick::Held(None) => "해제",
            _ => "직접 지정",
        };
        text(
            ui,
            area(line, 0., 19., w, 18.),
            &format!("임시 레이어 · {source} · {target}"),
            12.,
            false,
            c.dim,
        );
    }
}

fn tile(ui: &mut Ui, r: Rect, e: &mut Editor, pick: Pick) {
    let c = colors(ui);
    let l = e.draft.active;
    let k = e.selected.key.clone();
    let label = pick.label(&e.draft);
    let own = &e.draft.layers[l];
    let (mark, tint, selected) = match &pick {
        Pick::Direct(a) => {
            let color = match a {
                Action::Media(_) => c.purple,
                Action::Wheel(_) | Action::Click(_) => c.teal,
                Action::Layer(_) | Action::TogglePin => c.pink,
                Action::Window(_) | Action::Workspace(_) => c.good,
                _ => c.link,
            };
            (
                glyph(a),
                color,
                own.bindings.get(&k).is_some_and(|b| b.same_signal(a)),
            )
        }
        Pick::Held(_) | Pick::InheritHeld => (
            "layers",
            c.pink,
            pick.accepts(l, &k) && Pick::held(&e.draft, l, &k) == pick,
        ),
        Pick::Inherit => ("layers", c.dim, !own.bindings.contains_key(&k)),
    };
    let valid = pick.accepts(l, &k);
    let response = hit(ui, r, &format!("{}에 {label} 지정", input_label(&k)), true);
    let bg = if selected {
        c.soft
    } else if response.hovered() {
        c.key
    } else {
        c.bg
    };
    box_fill(
        ui,
        r,
        bg,
        if selected || response.has_focus() {
            c.accent
        } else {
            c.rule
        },
    );
    let badge = Rect::from_center_size(r.left_center() + vec2(22., 0.), Vec2::splat(27.));
    ui.painter()
        .rect_filled(badge, 7, tint.gamma_multiply(0.12));
    icon(ui.painter(), badge.center(), 17., tint, mark);
    text(
        ui,
        area(r, 42., 0., r.width() - 47., r.height()),
        &label,
        13.,
        selected,
        if !valid {
            c.dim
        } else if selected {
            c.link
        } else {
            c.ink
        },
    );
    response.dnd_set_drag_payload(pick.clone());
    if response.clicked() {
        e.assign(l, &k, pick);
    }
    response.on_hover_text(if valid {
        label
    } else {
        "한 번 누르기에만 지정할 수 있습니다.".into()
    });
}

pub fn shelf(ui: &mut Ui, r: Rect, e: &mut Editor, group: &mut usize) -> bool {
    let c = colors(ui);
    let w = r.width();
    heading(ui, r, e);
    ui.painter()
        .rect_filled(area(r, -15., 157., w + 30., 1.), 0, c.rule);
    text(
        ui,
        area(r, 0., 168., w - 120., 32.),
        "동작 보관함",
        15.,
        true,
        c.ink,
    );
    let groups = [
        "자주 사용",
        "키보드",
        "마우스",
        "미디어",
        "Neuzot",
        "레이어",
        "입력 처리",
    ]
    .map(String::from);
    if let Some(i) = combo(
        ui,
        area(r, w - 111., 168., 111., 32.),
        "동작 분류",
        &groups,
        *group,
    ) {
        *group = i;
    }
    let area_list = area(r, 0., 211., w, r.height() - 306.);
    let row_height = if *group == 2 {
        ((area_list.height() + 6.) / 5.).clamp(40., 72.)
    } else {
        ((area_list.height() + 6.) / 4.).clamp(51., 72.)
    };
    let mut child = ui.new_child(UiBuilder::new().id_salt("actions").max_rect(area_list));
    ScrollArea::vertical()
        .id_salt(*group)
        .show(&mut child, |ui| {
            let width = ui.available_width();
            let half = (width - 7.) / 2.;
            let options = choices(*group, &e.draft);
            let (bounds, _) = ui.allocate_exact_size(
                vec2(width, options.len().div_ceil(2) as f32 * row_height - 6.),
                Sense::hover(),
            );
            for (i, pick) in options.into_iter().enumerate() {
                // Give middle click its own row so wheel directions and side buttons stay paired.
                let wide = *group == 2 && i == 2;
                let i = if *group == 2 && i > 2 { i + 1 } else { i };
                tile(
                    ui,
                    area(
                        bounds,
                        (i % 2) as f32 * (half + 7.),
                        (i / 2) as f32 * row_height,
                        if wide { width } else { half },
                        row_height - 6.,
                    ),
                    e,
                    pick,
                );
            }
        });
    let y = r.height() - 82.;
    let shortcut = button(
        ui,
        area(r, 0., y, w * 0.55 - 3., 36.),
        "＋ 사용자 단축키",
        false,
    );
    if button(
        ui,
        area(r, w * 0.55 + 3., y, w * 0.45 - 3., 36.),
        "앱 실행 지정",
        false,
    ) {
        if let Some(path) = crate::bridge::choose_app() {
            e.assign(
                e.draft.active,
                &e.selected.key.clone(),
                Pick::Direct(Action::Launch(path)),
            );
        }
    }
    text(
        ui,
        area(r, 0., y + 45., w, 18.),
        "클릭하면 선택한 입력에 지정됩니다.",
        12.,
        false,
        c.dim,
    );
    text(
        ui,
        area(r, 0., y + 62., w, 18.),
        "다른 버튼이나 셀에 끌어 놓아도 됩니다.",
        12.,
        false,
        c.dim,
    );
    shortcut
}
