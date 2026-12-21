mod canvas;
mod dialogs;
mod paint;
mod shelf;
mod state;
#[cfg(test)]
mod tests;
use crate::{bridge, model::*};
use dialogs::*;
use eframe::egui::*;
use paint::*;
use state::*;
use std::time::{Duration, Instant};

pub fn run() -> anyhow::Result<()> {
    let options = eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_inner_size([1080., 740.])
            .with_min_inner_size([380., 430.])
            .with_app_id("neuzot-dial-desktop"),
        ..Default::default()
    };
    eframe::run_native(
        "Neuzot Dial",
        options,
        Box::new(|cc| {
            fonts(&cc.egui_ctx);
            let app = Workbench::new(bridge::load(), bridge::apply_if_current);
            #[cfg(feature = "gui-check")]
            let app = app.preview(&cc.egui_ctx);
            Ok(Box::new(app))
        }),
    )
    .map_err(|err| anyhow::anyhow!("{err}"))
}

struct Workbench {
    editor: Editor,
    saved: Profile,
    load_error: Option<String>,
    pane: Option<Pane>,
    group: usize,
    status: String,
    polled: Option<Instant>,
    closing: bool,
    auto_scale: f32,
    apply_profile: fn(&Profile, &Profile) -> anyhow::Result<()>,
}
impl Workbench {
    #[cfg(feature = "gui-check")]
    fn preview(mut self, ctx: &Context) -> Self {
        match std::env::var("DIAL_VIEW").as_deref() {
            Ok(key @ ("cw" | "ccw" | "tap-cw" | "tap-ccw")) => {
                self.editor.select(self.editor.draft.active, key);
                self.group = if key.starts_with("tap-") { 4 } else { 2 };
            }
            Ok("matrix") => self.editor.selected.matrix = true,
            Ok("layers") => {
                self.editor.select(self.editor.draft.active, "b1");
                self.group = 5;
            }
            Ok("light") => ctx.set_theme(Theme::Light),
            Ok("trial") => self.pane = Some(Pane::trial(&self.editor)),
            Ok("shortcut") => self.pane = Some(Pane::shortcut()),
            Ok("mouse-shortcut") => self.pane = Some(Pane::mouse_shortcut()),
            Ok("mouse-shelf") => self.group = 2,
            Ok("review") => self.pane = Some(Pane::Review),
            Ok("studio") => {
                if let Some(path) = std::env::var_os("DIAL_STUDIO_PATH") {
                    match crate::studio::read(std::path::Path::new(&path)) {
                        Ok(pages) if !pages.is_empty() => {
                            self.pane = Some(Pane::Studio(Import::new(pages), String::new()));
                        }
                        Ok(_) => self.editor.msg = "가져올 페이지가 없습니다.".into(),
                        Err(error) => self.editor.msg = format!("가져오기 실패 · {error:#}"),
                    }
                }
            }
            _ => (),
        }
        self
    }
    fn new(
        loaded: anyhow::Result<Profile>,
        apply_profile: fn(&Profile, &Profile) -> anyhow::Result<()>,
    ) -> Self {
        let (saved, load_error) = match loaded {
            Ok(p) => (p, None),
            Err(e) => (Profile::default(), Some(format!("설정 읽기 실패 · {e:#}"))),
        };
        Self {
            editor: Editor::new(saved.clone()),
            saved,
            load_error,
            pane: None,
            group: 0,
            status: String::new(),
            polled: None,
            closing: false,
            auto_scale: 1.,
            apply_profile,
        }
    }
    fn apply(&mut self) {
        if self.load_error.is_some() {
            return;
        }
        let pending = self.editor.pending_profile();
        match (self.apply_profile)(&pending, &self.saved) {
            Ok(()) => {
                self.saved = pending.into_owned();
                self.editor.history.clear();
                self.editor.msg = if self.saved.device.is_some() {
                    "PC 설정 저장 완료"
                } else {
                    "저장 완료 · 장치 미선택으로 변환 중지"
                }
                .into();
                self.polled = None;
            }
            Err(e) => self.editor.msg = format!("적용 실패 · {e:#}"),
        }
    }
    fn header(&mut self, ui: &mut Ui, r: Rect) {
        let c = colors(ui);
        let w = r.width();
        let p = ui.painter().clone();
        let compact = w < 750.;
        let y = if compact { 56. } else { 12. };
        p.rect_filled(r, 0, c.bar);
        let logo = area(r, 16., 14., 29., 29.);
        p.rect_filled(logo, 9, c.hot);
        icon(&p, logo.center(), 21., C::WHITE, "dial");
        text(
            ui,
            area(r, 55., 0., 115., 57.),
            "Neuzot Dial",
            17.,
            true,
            c.ink,
        );
        let device = if self.editor.draft.device.is_some() {
            "D100H · 장치 설정"
        } else {
            "D100H · 장치 선택"
        };
        if button(ui, area(r, 170., 12., 132., 33.), device, false) {
            self.pane = Some(Pane::settings(&self.editor.draft));
        }
        let mut x = w - 12.;
        for (s, width) in [
            ("테마", 49.),
            ("＋", 32.),
            ("−", 32.),
            ("D100H에 쓰기", 108.),
            ("가져오기", 76.),
        ] {
            x -= width;
            if button(ui, area(r, x, y, width, 33.), s, false) {
                let ctx = ui.ctx();
                match s {
                    "테마" => ctx.set_theme(if ui.visuals().dark_mode {
                        Theme::Light
                    } else {
                        Theme::Dark
                    }),
                    "＋" | "−" => ctx.set_zoom_factor(
                        (ctx.zoom_factor() + if s == "＋" { 0.1 } else { -0.1 }).clamp(0.7, 3.),
                    ),
                    "가져오기" => match bridge::import() {
                        Ok(pages) if !pages.is_empty() => {
                            self.pane = Some(Pane::Studio(Import::new(pages), String::new()))
                        }
                        Ok(_) => (),
                        Err(error) => self.editor.msg = format!("가져오기 실패 · {error:#}"),
                    },
                    _ => self.pane = Some(Pane::Review),
                }
            }
            x -= 5.;
        }
    }
    fn tabs(&mut self, ui: &mut Ui, r: Rect) {
        let c = colors(ui);
        let e = &mut self.editor;
        let w = r.width();
        let names = canvas::names(&e.draft);
        let mut next = None;
        let tabs_width = names
            .iter()
            .map(|s| 48. + s.chars().count() as f32 * 14.)
            .sum::<f32>();
        if names.len() > 4 || w < 650. || tabs_width > w - 252. {
            next = combo(
                ui,
                area(r, 14., 7., (w - 237.).min(300.), 34.),
                "편집 레이어",
                &names,
                e.draft.active,
            );
        } else {
            let mut x = 14.;
            for (i, name) in names.iter().enumerate() {
                let width = 42. + name.chars().count() as f32 * 14.;
                let tab = area(r, x, 0., width, r.height());
                let resp = hit(ui, tab, name, false);
                let active = e.draft.active == i;
                let color = if active { c.link } else { c.dim };
                if resp.clicked() {
                    next = Some(i);
                }
                if resp.hovered() || resp.has_focus() {
                    ui.painter().rect_filled(tab, 3, c.soft);
                }
                if active {
                    ui.painter().rect_filled(
                        area(tab, 0., r.height() - 2., width, 2.),
                        0,
                        c.accent,
                    );
                }
                icon(
                    ui.painter(),
                    tab.left_center() + vec2(17., 0.),
                    16.,
                    color,
                    ["layers", "dial", "keys", "play"][i],
                );
                text(
                    ui,
                    area(tab, 30., 0., width - 32., r.height()),
                    name,
                    14.,
                    active,
                    color,
                );
                x += width + 6.;
            }
        }
        if let Some(l) = next {
            e.select(l, &e.selected.key.clone());
        }
        let pin_width = if e.draft.pinned { 124. } else { 66. };
        if button(
            ui,
            area(r, w - 87. - pin_width, 8., 70., 32.),
            "앱 전환",
            false,
        ) {
            self.pane = Some(Pane::settings(&e.draft));
        }
        let pin_label = e.selected.pinned_layer.map(|i| {
            let short = names[i].chars().take(5).collect::<String>();
            format!("{short} 고정 해제")
        });
        if button(
            ui,
            area(r, w - 12. - pin_width, 8., pin_width, 32.),
            pin_label.as_deref().unwrap_or("고정"),
            e.draft.pinned,
        ) {
            let mut p = e.draft.clone();
            p.pinned = !p.pinned;
            e.set(p);
        }
    }
    fn edit(&mut self, ui: &mut Ui, r: Rect) {
        let c = colors(ui);
        let w = r.width();
        let stacked = w < 665.;
        let h = r.height();
        let left = if stacked {
            w
        } else if w < 958. {
            (w - 312.).min(w * 0.58)
        } else {
            w * 0.632
        };
        let top = if stacked { 405. } else { h };
        let bar = area(r, 0., 0., left, 56.);
        ui.painter().rect_filled(bar, 0, c.bar);
        let e = &mut self.editor;
        let matrix = e.selected.matrix;
        if button(ui, area(bar, 15., 11., 90., 34.), "기기 배치", !matrix) {
            e.selected.matrix = false;
        }
        if button(ui, area(bar, 108., 11., 102., 34.), "레이어 비교", matrix) {
            e.selected.matrix = true;
        }
        text(
            ui,
            area(bar, left - 120., 0., 110., 56.),
            if matrix {
                "기본 조작"
            } else {
                "ULANZI D100H"
            },
            12.,
            false,
            c.dim,
        );
        let canvas = area(r, 0., 56., left, top - 56.);
        if e.selected.matrix {
            canvas::table(ui, canvas, e, &self.saved)
        } else {
            canvas::device(ui, canvas, e)
        }
        let side = if stacked {
            area(r, 0., top, w, h - top)
        } else {
            area(r, left, 0., w - left, h)
        };
        ui.painter()
            .rect_filled(area(side, 0., 0., 1., side.height()), 0, c.rule);
        if shelf::shelf(ui, side.shrink2(vec2(17., 15.)), e, &mut self.group) {
            self.pane = Some(Pane::shortcut());
        }
    }
    fn foot(&mut self, ui: &mut Ui, r: Rect) {
        let w = r.width();
        let c = colors(ui);
        let dirty = self.editor.pending_profile().as_ref() != &self.saved;
        let small = w < 610.;
        let y = r.height() - 49.;
        ui.painter().rect_filled(r, 0, c.bar);
        ui.painter().rect_filled(area(r, 0., 0., w, 1.), 0, c.rule);
        let caption = if dirty {
            "PC 변경 사항 있음"
        } else {
            "변경 사항 없음"
        };
        let msg = self
            .load_error
            .as_deref()
            .unwrap_or(if self.editor.msg.is_empty() {
                caption
            } else {
                &self.editor.msg
            });
        let status = area(r, 16., 7., if small { w - 32. } else { w - 322. }, 23.);
        text(
            ui,
            status,
            msg,
            13.,
            true,
            if self.load_error.is_some() {
                c.warn
            } else if dirty {
                c.link
            } else {
                c.dim
            },
        );
        ui.interact(status, ui.make_persistent_id("편집 상태"), Sense::hover())
            .on_hover_text(msg);
        text(
            ui,
            status.translate(vec2(0., 21.)),
            &self.status,
            12.,
            false,
            c.dim,
        );
        if button(ui, area(r, w - 292., y, 87., 37.), "입력 시험", false) {
            self.pane = Some(Pane::trial(&self.editor));
        }
        if button(ui, area(r, w - 199., y, 78., 37.), "실행 취소", false) {
            self.editor.undo();
        }
        let enabled = self.load_error.is_none();
        let rect = area(r, w - 115., y, 101., 37.);
        let resp = hit(ui, rect, "PC에 적용", false);
        box_fill(
            ui,
            rect,
            if enabled { c.hot } else { c.key },
            if resp.has_focus() { c.ink } else { c.hot },
        );
        ui.painter().text(
            rect.center(),
            Align2::CENTER_CENTER,
            "PC에 적용",
            FontId::new(14., FontFamily::Name("heading".into())),
            if enabled { C::WHITE } else { c.dim },
        );
        if resp.clicked() && enabled {
            self.apply();
        }
    }
    fn show(&mut self, ui: &mut Ui) {
        self.editor.dedicated = self.status.ends_with(" · D100H 전용 모드");
        let ctx = ui.ctx().clone();
        let c = colors(ui);
        let w = ui.available_width().max(356.);
        let header = if w < 750. { 100. } else { 57. };
        let foot = if w < 610. { 105. } else { 61. };
        let content = if w < 665. {
            943.
        } else {
            (ui.available_height() - header - foot - 48.).clamp(538., 730.)
        };
        let h = header + foot + content + 48.;
        if self.pane.is_none() && !Popup::is_any_open(&ctx) {
            if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::Z)) {
                self.editor.undo();
            }
            if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::S)) {
                self.apply();
            }
            if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
                self.editor.selected.matrix = false;
            }
        }
        ScrollArea::both()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let pad = ((ui.available_height() - h) * 0.5).max(0.);
                let (outer, _) = ui.allocate_exact_size(vec2(w, h + 2. * pad), Sense::hover());
                ui.painter().rect_filled(outer, 0, c.stage);
                let r = area(outer, 0., pad, w, h);
                ui.painter().rect_filled(r, 0, c.bg);
                self.header(ui, area(r, 0., 0., w, header));
                self.tabs(ui, area(r, 0., header, w, 48.));
                self.edit(ui, area(r, 0., header + 48., w, content));
                self.foot(ui, area(r, 0., h - foot, w, foot));
            });
        self.dialog(&ctx);
    }
}

impl eframe::App for Workbench {
    fn ui(&mut self, ui: &mut Ui, _: &mut eframe::Frame) {
        #[cfg(feature = "gui-check")]
        crate::gui_check::capture(ui.ctx());
        let ctx = ui.ctx();
        let size = ctx.content_rect().size() * ctx.zoom_factor();
        let fit = (size.x / 1040.).min(size.y / 750.).clamp(1., 1.85);
        if (fit - self.auto_scale).abs() > 0.01 {
            ctx.set_zoom_factor(ctx.zoom_factor() * fit / self.auto_scale);
            self.auto_scale = fit;
        }
        if self
            .polled
            .is_none_or(|last| last.elapsed() >= Duration::from_secs(1))
        {
            self.status = bridge::status();
            self.polled = Some(Instant::now());
        }
        ctx.request_repaint_after(Duration::from_secs(1));
        if ctx.input(|i| i.viewport().close_requested())
            && !self.closing
            && &self.saved != self.editor.pending_profile().as_ref()
        {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            self.pane = Some(Pane::Discard);
        }
        self.show(ui);
    }
}
