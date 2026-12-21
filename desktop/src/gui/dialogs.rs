use super::*;
use canvas::{label, names};

pub(super) enum Pane {
    Settings(Box<Settings>),
    Shortcut(ShortcutDraft),
    Studio(Import, String),
    Review,
    Trial(Box<Trial>),
    Discard,
}
impl Pane {
    pub fn settings(p: &Profile) -> Self {
        Self::Settings(Box::new(Settings {
            draft: p.clone(),
            devices: bridge::devices(),
            apps: p.layers.iter().map(|l| l.apps.join(", ")).collect(),
            err: String::new(),
        }))
    }
    pub fn trial(e: &Editor) -> Self {
        let trial = e.trial();
        let app = trial.draft.layers[trial.draft.active]
            .apps
            .first()
            .cloned()
            .unwrap_or_else(|| "기타 앱".into());
        Self::Trial(Box::new(Trial {
            editor: trial,
            app,
            result: String::new(),
        }))
    }
    pub fn shortcut() -> Self {
        Self::Shortcut(ShortcutDraft::default())
    }
    #[cfg(feature = "gui-check")]
    pub fn mouse_shortcut() -> Self {
        Self::Shortcut(ShortcutDraft {
            mouse: true,
            target: MouseTarget::WheelUp,
            mouse_mods: [true, false, false, false],
            ..Default::default()
        })
    }
    fn title(&self) -> &'static str {
        match self {
            Self::Settings(_) => "장치와 앱 전환 설정",
            Self::Studio(..) => "Studio 프로필 가져오기",
            Self::Review => "D100H에 쓰기 검토",
            Self::Trial(_) => "입력 시험",
            Self::Shortcut(..) => "단축키 만들기",
            Self::Discard => "저장하지 않은 변경 사항이 있습니다.",
        }
    }
}

impl Workbench {
    pub(super) fn dialog(&mut self, ctx: &Context) {
        let Some(pane) = self.pane.as_mut() else {
            return;
        };
        let screen = ctx.content_rect();
        let id = Id::unique(("workbench-dialog", pane.title()));
        let out = Modal::new(id)
            .area(
                Modal::default_area(id)
                    .default_height(screen.height() - 30.)
                    .fade_in(false),
            )
            .frame(
                Frame::popup(&ctx.global_style())
                    .inner_margin(19)
                    .corner_radius(14),
            )
            .show(ctx, |ui| {
                let max_width = match pane {
                    Pane::Shortcut(..) | Pane::Discard => 435.,
                    Pane::Settings(_) | Pane::Review => 620.,
                    _ => 820.,
                };
                ui.set_width((screen.width() - 66.).clamp(260., max_width));
                if matches!(pane, Pane::Shortcut(_)) {
                    // The modal remembers the previous tab's height. Let the mouse rows grow.
                    ui.set_max_height(screen.height() - 70.);
                }
                ui.spacing_mut().item_spacing = vec2(8., 10.);
                ui.spacing_mut().interact_size.y = 31.;
                let mut close = false;
                ui.horizontal_wrapped(|ui| {
                    close = ui.button("← 돌아가기").clicked();
                    ui.heading(pane.title());
                });
                ui.separator();
                ScrollArea::vertical()
                    .id_salt(pane.title())
                    .max_height((screen.height() - 138.).max(148.))
                    .show(ui, |ui| {
                        close |= match pane {
                            Pane::Settings(s) => s.show(ui, &mut self.editor, &self.status),
                            Pane::Studio(data, err) => studio(ui, data, err, &mut self.editor),
                            Pane::Shortcut(draft) => draft.show(ui, &mut self.editor),
                            Pane::Review => review(ui, &self.saved, &self.editor.draft),
                            Pane::Trial(t) => {
                                if t.editor.dedicated != self.editor.dedicated {
                                    t.editor.dedicated = self.editor.dedicated;
                                    t.result.clear();
                                }
                                t.show(ui);
                                false
                            }
                            Pane::Discard => {
                                ui.label("창을 닫으면 마지막으로 PC에 적용한 설정만 유지됩니다.");
                                if ui.button("변경 사항을 버리고 닫기").clicked() {
                                    self.closing = true;
                                    ctx.send_viewport_cmd(ViewportCommand::Close);
                                }
                                false
                            }
                        }
                    });
                close
            });
        if out.should_close() || out.inner {
            self.pane = None
        }
    }
}

const PRIMARY_WIDTH: f32 = 136.;

fn primary(ui: &mut Ui, title: &str) -> bool {
    ui.add(
        Button::new(RichText::new(title).color(C::WHITE))
            .fill(colors(ui).hot)
            .min_size(vec2(PRIMARY_WIDTH, 35.)),
    )
    .clicked()
}

pub(super) struct ShortcutDraft {
    mouse: bool,
    key: String,
    key_mods: [bool; 4],
    target: MouseTarget,
    mouse_mods: [bool; 4],
}

impl Default for ShortcutDraft {
    fn default() -> Self {
        Self {
            mouse: false,
            key: "P".into(),
            key_mods: [true, false, true, false],
            target: MouseTarget::Click(Mouse::Left),
            mouse_mods: [false; 4],
        }
    }
}

impl ShortcutDraft {
    fn show(&mut self, ui: &mut Ui, e: &mut Editor) -> bool {
        let compact = ui.ctx().content_rect().height() < 520.;
        if compact {
            ui.spacing_mut().item_spacing.y = 5.;
        }
        ui.label(format!(
            "{} · {}",
            e.draft.layers[e.draft.active].name,
            input_label(&e.selected.key)
        ));
        shortcut_row(ui, &mut self.mouse, &[false, true], |mouse| {
            if mouse {
                "마우스"
            } else {
                "키보드"
            }
        });
        let mods = if self.mouse {
            &mut self.mouse_mods
        } else {
            &mut self.key_mods
        };
        ui.horizontal_wrapped(|ui| {
            ui.label("보조 키");
            for (value, modifier) in mods.iter_mut().zip(Modifier::ALL) {
                ui.toggle_value(value, modifier.label());
            }
        });
        let modifiers = Modifier::ALL
            .into_iter()
            .zip(*mods)
            .filter_map(|(modifier, on)| on.then_some(modifier));
        let action = if self.mouse {
            let (clicks, rest) = MouseTarget::ALL.split_at(3);
            let (wheel, sides) = rest.split_at(2);
            shortcut_row(ui, &mut self.target, clicks, MouseTarget::label);
            shortcut_row(ui, &mut self.target, wheel, MouseTarget::label);
            for row in sides.chunks(if ui.available_width() < 400. { 2 } else { 4 }) {
                shortcut_row(ui, &mut self.target, row, MouseTarget::label);
            }
            self.target.action(modifiers.collect())
        } else {
            keyboard_key(ui, &mut self.key);
            let mut chord: Vec<&str> = modifiers.map(Modifier::label).collect();
            chord.push(&self.key);
            Action::Shortcut(chord.join("+"))
        };
        let apply = if compact {
            ui.horizontal(|ui| {
                let width = ui.available_width() - ui.spacing().item_spacing.x - PRIMARY_WIDTH;
                ui.add_sized(
                    [width, 35.],
                    Label::new(RichText::new(action.label()).strong()).wrap(),
                );
                primary(ui, "이 조합 지정")
            })
            .inner
        } else {
            ui.separator();
            ui.heading(action.label());
            primary(ui, "이 조합 지정")
        };
        if apply {
            e.assign(
                e.draft.active,
                &e.selected.key.clone(),
                Pick::Direct(action),
            );
            return true;
        }
        false
    }
}

fn shortcut_row<T: Copy + PartialEq>(
    ui: &mut Ui,
    selected: &mut T,
    choices: &[T],
    label: impl Fn(T) -> &'static str,
) {
    let gap = ui.spacing().item_spacing.x;
    let width = (ui.available_width() + gap) / choices.len() as f32 - gap;
    ui.horizontal(|ui| {
        for &value in choices {
            let active = value == *selected;
            let mut button = Button::new(label(value)).selected(active);
            if active {
                button = button.stroke(Stroke::new(1., colors(ui).accent));
            }
            if ui.add_sized([width, 32.], button).clicked() {
                *selected = value;
            }
        }
    });
}

fn keyboard_key(ui: &mut Ui, key: &mut String) {
    ComboBox::from_label("일반 키")
        .selected_text(&*key)
        .show_ui(ui, |ui| {
            let letters = "ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789"
                .chars()
                .map(|c| c.to_string());
            let function = (1..=24).map(|n| format!("F{n}"));
            let extra =
                "Space Enter Esc Tab Backspace PgUp PgDown Left Right Up Down Home End Delete"
                    .split_whitespace()
                    .map(String::from);
            for k in letters.chain(function).chain(extra) {
                ui.selectable_value(key, k.clone(), k);
            }
        });
}

pub(super) struct Settings {
    draft: Profile,
    devices: Vec<(String, String)>,
    apps: Vec<String>,
    err: String,
}
impl Settings {
    fn show(&mut self, ui: &mut Ui, e: &mut Editor, status: &str) -> bool {
        let p = &mut self.draft;
        ui.label(status);
        if e.dedicated {
            ui.label("버튼과 다이얼을 직접 구분합니다. 다이얼을 누른 채 돌리면 방향별로 하나의 신호가 들어옵니다.");
        }
        ui.horizontal_wrapped(|ui| {
            ui.strong("Bluetooth · D100H");
            if ui.button("다시 찾기").clicked() {
                self.devices = bridge::devices();
            }
        });
        ui.radio_value(&mut p.device, None, "선택 해제 · PC 제어 중지");
        for (id, name) in &self.devices {
            ui.radio_value(&mut p.device, Some(id.clone()), name)
                .on_hover_text(id);
        }
        if let Some(id) = &p.device {
            if !self.devices.iter().any(|(d, _)| d == id) {
                ui.label(format!("선택된 장치의 연결을 기다립니다 · {id}"));
            }
        } else if self.devices.is_empty() {
            ui.label("연결된 D100H가 없습니다. Bluetooth로 연결한 뒤 다시 찾으세요.");
        }
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            let names = names(p);
            ComboBox::from_label("레이어")
                .selected_text(&names[p.active])
                .show_ui(ui, |ui| {
                    for (i, name) in names.into_iter().enumerate() {
                        ui.selectable_value(&mut p.active, i, name);
                    }
                });
            if ui.button("새 레이어").clicked() {
                p.active = p.layers.len();
                p.layers
                    .push(Layer::new(&format!("레이어 {}", p.active + 1)));
                self.apps.push(String::new());
            }
        });
        ui.label("레이어 이름");
        ui.text_edit_singleline(&mut p.layers[p.active].name);
        ui.label("자동 전환할 앱 ID · 쉼표로 구분");
        ui.add(
            TextEdit::singleline(&mut self.apps[p.active])
                .hint_text("firefox, org.mozilla.firefox")
                .desired_width(f32::INFINITY),
        );
        ui.small("연결된 앱으로 이동하면 이 레이어가 선택됩니다. 고정 중에는 전환하지 않습니다.");
        ui.separator();
        ui.collapsing("장치가 보내는 원래 신호 편집", |ui| {
            signal_settings(ui, p)
        });
        ui.label("편집안에 반영한 후 ‘PC에 적용’을 눌러야 저장됩니다.");
        if !self.err.is_empty() {
            ui.colored_label(colors(ui).warn, &self.err);
        }
        if primary(ui, "편집안에 반영") {
            for (layer, apps) in p.layers.iter_mut().zip(&self.apps) {
                layer.apps = apps
                    .split(',')
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(String::from)
                    .collect();
            }
            if let Err(error) = p.validate() {
                self.err = error.to_string();
                return false;
            }
            e.set(p.clone());
            e.select(p.active, &e.selected.key.clone());
            return true;
        }
        false
    }
}
fn signal_settings(ui: &mut Ui, p: &mut Profile) {
    ui.label(
        "원래 신호는 표준 모드와 ‘장치 신호 그대로’에 사용합니다. 표준 모드에서는 같은 신호를 보내는 버튼을 구별할 수 없습니다.",
    );
    let mut options: Vec<_> = choices_for_signals();
    options.push(Action::Shortcut("Space".into()));
    for k in CONTROLS {
        let conflict = duplicate(&p.signals, k);
        let a = p.signals.get_mut(k).expect("validated control");
        ui.horizontal_wrapped(|ui| {
            ui.label(input_label(k));
            ComboBox::from_id_salt(k)
                .selected_text(a.label())
                .width(135.)
                .show_ui(ui, |ui| {
                    for b in &options {
                        ui.selectable_value(
                            a,
                            b.clone(),
                            if matches!(b, Action::Shortcut(_)) {
                                "단축키".to_string()
                            } else {
                                b.label()
                            },
                        );
                    }
                });
            if let Action::Shortcut(s) = a {
                ui.add(
                    TextEdit::singleline(s)
                        .desired_width(135.)
                        .hint_text("Ctrl+C"),
                );
            }
            if let Some(other) = conflict {
                ui.colored_label(
                    colors(ui).warn,
                    format!("{}와 신호 중복", input_label(other)),
                );
            }
        });
    }
    if ui.button("원래 신호 기본값 복원").clicked() {
        p.signals = Profile::default().signals;
    }
}

fn choices_for_signals() -> Vec<Action> {
    let p = Profile::default();
    [2, 3]
        .into_iter()
        .flat_map(|g| shelf::choices(g, &p))
        .filter_map(|a| {
            if let Pick::Direct(a) = a {
                Some(a)
            } else {
                None
            }
        })
        .collect()
}

pub(super) struct Trial {
    editor: Editor,
    app: String,
    result: String,
}
impl Trial {
    fn show(&mut self, ui: &mut Ui) {
        let width = ui.available_width();
        let side_by_side = width >= 660.;
        let (layout, _) = ui.allocate_exact_size(
            vec2(width, if side_by_side { 438. } else { 315. }),
            Sense::hover(),
        );
        let left = if side_by_side { width * 0.55 } else { width };
        canvas::device(
            ui,
            area(layout, 0., 0., left, layout.height()),
            &mut self.editor,
        );
        if side_by_side {
            let side = area(
                layout,
                left + 20.,
                15.,
                width - left - 20.,
                layout.height() - 15.,
            );
            let mut right = ui.new_child(UiBuilder::new().id_salt("trial-controls").max_rect(side));
            self.controls(&mut right);
        } else {
            self.controls(ui);
        }
    }
    fn controls(&mut self, ui: &mut Ui) {
        let e = &mut self.editor;
        ui.strong(if e.dedicated {
            "편집안 모의 시험 · D100H 전용 모드"
        } else {
            "편집안 모의 시험"
        });
        ui.horizontal_wrapped(|ui| {
            let p = &mut e.draft;
            let previous = self.app.clone();
            ComboBox::from_label("모의 활성 앱")
                .width(167.)
                .truncate()
                .selected_text(&self.app)
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.app, "기타 앱".into(), "기타 앱");
                    for id in p.layers.iter().flat_map(|l| l.apps.iter()) {
                        ui.selectable_value(&mut self.app, id.clone(), id);
                    }
                });
            let old = p.active;
            ComboBox::from_label("시험 레이어")
                .width(167.)
                .truncate()
                .selected_text(&p.layers[p.active].name)
                .show_ui(ui, |ui| {
                    for (i, layer) in p.layers.iter().enumerate() {
                        ui.selectable_value(&mut p.active, i, &layer.name);
                    }
                });
            let changed = ui.toggle_value(&mut p.pinned, "고정").changed();
            if previous != self.app || changed {
                let mut engine = crate::engine::Engine::new(p.clone());
                engine.sync_focus(&self.app);
                p.active = engine.active();
            }
            if changed || previous != self.app || p.active != old {
                self.result.clear();
            }
        });
        if !rotation(&e.selected.key) {
            let (r, _) = ui.allocate_exact_size(vec2(195., 33.), Sense::hover());
            if shelf::gesture(ui, r, e) {
                e.trial_hit = Some(true);
            }
        }
        if e.trial_hit == Some(true) {
            let key = e.selected.key.clone();
            self.result = trial_result(e, &key, &self.app);
            e.trial_hit = Some(false);
        }
        let c = colors(ui);
        Frame::new()
            .fill(c.soft)
            .inner_margin(15)
            .corner_radius(10)
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.set_min_height(70.);
                ui.colored_label(
                    c.link,
                    RichText::new(if self.result.is_empty() {
                        "입력 대기"
                    } else {
                        self.result.as_str()
                    })
                    .size(16.),
                );
                if self.result.is_empty() {
                    ui.label("다이얼이나 버튼을 선택하세요.");
                }
            });
        ui.label("실제 PC 동작은 실행하지 않습니다.");
        if e.dedicated {
            ui.small("다이얼을 누른 채 돌리면 회전 신호만 들어옵니다. 단독 누름은 뗄 때 짧게 처리하며 길게 누르기는 미확인입니다.");
        } else if pulse_button(&e.draft, &e.selected.key) {
            ui.colored_label(
                c.warn,
                "휠 신호는 즉시 놓습니다. 길게 누를 수 없고 회전은 따로 처리합니다.",
            );
        } else {
            ui.small("조합 입력과 누름·해제는 장치에서 구분 가능한지 별도 확인이 필요합니다.");
        }
    }
}

fn review(ui: &mut Ui, p: &Profile, draft: &Profile) -> bool {
    ui.colored_label(
        colors(ui).warn,
        "검토 전용 · 현재 장치 설정은 확인할 수 없으며 D100H에는 쓰지 않습니다.",
    );
    ui.label(format!(
        "대상 장치 · {}",
        p.device.as_deref().unwrap_or("미선택")
    ));
    if p != draft {
        ui.label("PC에 아직 적용하지 않은 변경 사항은 제외했습니다.");
    }
    let i = draft.active;
    if i >= p.layers.len() {
        ui.label("이 레이어는 아직 PC에 저장하지 않았습니다.");
        return false;
    }
    ui.strong(format!("{} · PC에 저장한 설정", p.layers[i].name));
    let proposed = proposed_signals(p, i);
    Grid::new("review").striped(true).show(ui, |ui| {
        ui.strong("입력");
        ui.strong("기존 신호 추정");
        ui.strong("쓰기 후보 / PC 동작");
        ui.end_row();
        for k in CONTROLS {
            let candidate = !proposed[k].same_signal(&p.signals[k]);
            ui.label(input_label(k));
            ui.label(p.signals[k].label());
            if candidate {
                ui.colored_label(colors(ui).link, format!("후보 · {}", proposed[k].label()));
            } else {
                ui.label(format!("PC · {}", label(p, i, k)));
            }
            ui.end_row();
        }
    });
    for k in CONTROLS {
        if proposed[k].same_signal(&p.signals[k]) {
            continue;
        }
        if let Some(other) = duplicate(&proposed, k) {
            ui.colored_label(
                colors(ui).warn,
                format!(
                    "{} · {} 모두 {} 신호를 보내게 됩니다. PC와 폰에서 구별할 수 없습니다.",
                    input_label(k),
                    input_label(other),
                    proposed[k].label()
                ),
            );
        }
    }
    ui.small("버튼 기능은 저장 지원 여부가 확인되지 않은 후보입니다. 누르기 조합, 임시 레이어 등은 PC에만 남습니다.");
    ui.button("닫기").clicked()
}

fn studio(ui: &mut Ui, data: &mut Import, err: &mut String, e: &mut Editor) -> bool {
    let p = &e.draft;
    let mut page = data.page;
    ui.horizontal_wrapped(|ui| {
        ComboBox::from_label("원본 페이지")
            .selected_text(&data.pages[page].name)
            .show_ui(ui, |ui| {
                for (i, x) in data.pages.iter().enumerate() {
                    ui.selectable_value(&mut page, i, &x.name);
                }
            });
        let target = data
            .target
            .map(|i| format!("{}에 병합", p.layers[i].name))
            .unwrap_or_else(|| "새 레이어 추가".into());
        ComboBox::from_label("가져올 대상")
            .selected_text(target)
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut data.target, None, "새 레이어 추가");
                for (i, l) in p.layers.iter().enumerate() {
                    ui.selectable_value(&mut data.target, Some(i), format!("{}에 병합", l.name));
                }
            });
    });
    if page != data.page {
        data.switch(page);
        err.clear();
    }
    if data.target.is_none() {
        ui.horizontal_wrapped(|ui| {
            ui.label("새 레이어 이름");
            ui.text_edit_singleline(&mut data.name);
        });
    }
    ui.label(
        "보류된 항목은 입력과 PC 동작을 지정한 뒤 선택하세요. 선택하지 않은 입력은 유지됩니다.",
    );
    let keys: Vec<String> = CONTROLS
        .iter()
        .map(|s| s.to_string())
        .chain(
            CONTROLS[2..]
                .iter()
                .flat_map(|b| ["dbl", "long", "cw", "ccw"].map(|s| format!("{b}-{s}"))),
        )
        .collect();
    let actions: Vec<_> = [1, 2, 3, 4, 5, 6]
        .into_iter()
        .flat_map(|g| shelf::choices(g, p))
        .filter_map(|a| {
            if let Pick::Direct(a) = a {
                Some(a)
            } else {
                None
            }
        })
        .collect();
    let rows = &mut data.pages[page].rows;
    for (i, row) in rows.iter_mut().enumerate() {
        ui.push_id((page, i), |ui| {
            ui.separator();
            ui.horizontal_wrapped(|ui| {
                ui.checkbox(&mut data.checked[i], &row.source);
                if let Some(reason) = &row.reason {
                    ui.colored_label(colors(ui).warn, reason);
                }
            });
            ui.horizontal_wrapped(|ui| {
                let name = row
                    .key
                    .as_deref()
                    .map(input_label)
                    .unwrap_or_else(|| "입력 선택".into());
                ComboBox::from_id_salt("input")
                    .width(170.)
                    .selected_text(name)
                    .show_ui(ui, |ui| {
                        for k in &keys {
                            ui.selectable_value(&mut row.key, Some(k.clone()), input_label(k));
                        }
                    });
                if let Some(k) = &row.key {
                    let layer = data.target.unwrap_or(0);
                    let source = if data.target.is_none()
                        || layer != 0 && !p.layers[layer].bindings.contains_key(k)
                    {
                        "상속"
                    } else {
                        "직접 지정"
                    };
                    ui.label(format!("{} ({source}) →", label(p, layer, k)));
                }
                let name = row
                    .action
                    .as_ref()
                    .map(Action::label)
                    .unwrap_or_else(|| "PC 동작 선택".into());
                ComboBox::from_id_salt("action")
                    .width(154.)
                    .selected_text(name)
                    .show_ui(ui, |ui| {
                        for a in &actions {
                            ui.selectable_value(
                                &mut row.action,
                                Some(a.clone()),
                                Pick::Direct(a.clone()).label(p),
                            );
                        }
                    });
                if let Some(Action::Shortcut(s)) = &mut row.action {
                    ui.add(TextEdit::singleline(s).desired_width(110.));
                }
                ui.small("직접 지정");
            });
        });
    }
    if !err.is_empty() {
        ui.colored_label(colors(ui).warn, &*err);
    }
    let count = data.checked.iter().filter(|b| **b).count();
    let op = if data.target.is_none() {
        "새 레이어에 추가"
    } else {
        "선택 항목 병합"
    };
    if primary(ui, &format!("{op} · {count}")) {
        match data.merge(e) {
            Ok(()) => return true,
            Err(error) => *err = error.to_string(),
        }
    }
    false
}

pub(super) fn trial_result(e: &mut Editor, key: &str, app: &str) -> String {
    let old_layer = e.draft.active;
    let old_pin = e.draft.pinned;
    let output = simulate(e, key, app);
    let mut results = output.iter().map(Action::label).collect::<Vec<_>>();
    if old_layer != e.draft.active {
        results.push(format!("{} 레이어", e.draft.layers[e.draft.active].name));
    }
    if old_pin != e.draft.pinned {
        results.push(
            if e.draft.pinned {
                "고정"
            } else {
                "고정 해제"
            }
            .into(),
        );
    }
    if results.is_empty() {
        results.push("입력 무시".into());
    }
    if e.dedicated {
        return format!("{}  →  {}", input_label(key), results.join(" + "));
    }
    format!(
        "{} · {}  →  {}",
        input_label(key),
        signal_label(&e.draft, key),
        results.join(" + ")
    )
}
