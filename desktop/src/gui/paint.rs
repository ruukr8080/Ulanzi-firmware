use eframe::egui::*;
use std::process::Command;
pub type C = Color32;

pub fn fonts(ctx: &Context) {
    let mut defs = FontDefinitions::default();
    for (name, style) in [("body", "Regular"), ("heading", "SemiBold")] {
        let family = if name == "body" {
            FontFamily::Proportional
        } else {
            FontFamily::Name(name.into())
        };
        let mut fallback = defs.families[&FontFamily::Proportional].clone();
        let matched = Command::new("fc-match")
            .args([
                "-f",
                "%{file}\n%{index}",
                &format!("IBM Plex Sans KR,Noto Sans CJK KR,sans-serif:lang=ko:style={style}"),
            ])
            .output()
            .ok();
        if let Some((data, index)) = matched
            .and_then(|m| String::from_utf8(m.stdout).ok())
            .and_then(|s| {
                let (path, index) = s.split_once('\n')?;
                Some((std::fs::read(path).ok()?, index.parse().ok()?))
            })
        {
            let mut font = FontData::from_owned(data);
            font.index = index;
            defs.font_data.insert(name.into(), font.into());
            fallback.insert(0, name.into());
        }
        defs.families.insert(family, fallback);
    }
    ctx.set_fonts(defs);
    for theme in [Theme::Dark, Theme::Light] {
        let c = palette(theme == Theme::Dark);
        ctx.style_mut_of(theme, |style| {
            let v = &mut style.visuals;
            v.override_text_color = Some(c.ink);
            v.selection.bg_fill = c.soft;
            v.selection.stroke = Stroke::new(1., c.link);
            v.window_fill = c.bg;
            v.panel_fill = c.bg;
            v.window_stroke = Stroke::new(1., c.rule);
            v.faint_bg_color = c.bar;
            v.extreme_bg_color = c.stage;
            v.widgets.noninteractive.bg_stroke = Stroke::new(1., c.rule);
            for (widget, bg) in [
                (&mut v.widgets.inactive, c.key),
                (&mut v.widgets.hovered, c.soft),
                (&mut v.widgets.active, c.soft),
                (&mut v.widgets.open, c.soft),
            ] {
                widget.bg_fill = bg;
                widget.weak_bg_fill = bg;
                widget.fg_stroke = Stroke::new(1., c.ink);
                widget.bg_stroke = Stroke::new(1., if bg == c.key { c.rule } else { c.accent });
            }
        });
    }
}
pub fn rgb(n: u32) -> C {
    C::from_rgb((n >> 16) as u8, (n >> 8) as u8, n as u8)
}
#[derive(Clone, Copy)]
pub struct Colors {
    pub bg: C,
    pub bar: C,
    pub stage: C,
    pub rule: C,
    pub ink: C,
    pub dim: C,
    pub accent: C,
    pub link: C,
    pub hot: C,
    pub soft: C,
    pub key: C,
    pub good: C,
    pub warn: C,
    pub purple: C,
    pub teal: C,
    pub pink: C,
}
pub fn colors(ui: &Ui) -> Colors {
    palette(ui.visuals().dark_mode)
}
fn palette(dark: bool) -> Colors {
    let tint = |a, b| rgb(if dark { b } else { a });
    Colors {
        bg: tint(0xffffff, 0x191e29),
        bar: tint(0xf6f8fc, 0x1d2431),
        stage: tint(0xedf1f8, 0x131823),
        rule: tint(0xdce1eb, 0x343d50),
        ink: tint(0x151a26, 0xf2f5ff),
        dim: tint(0x596479, 0xb1bbce),
        accent: tint(0x2f62d8, 0x5b8cff),
        link: tint(0x2456c7, 0x91b7ff),
        hot: tint(0x285ace, 0x3969d7),
        soft: tint(0xe9effb, 0x202a41),
        key: tint(0xe8edf6, 0x30394b),
        good: tint(0x117357, 0x60d6b0),
        warn: tint(0x985400, 0xefba78),
        purple: tint(0x7e47b9, 0xc9a6ff),
        teal: tint(0x0d737f, 0x60cbd2),
        pink: tint(0xab3865, 0xf493b5),
    }
}
pub fn area(r: Rect, x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::from_min_size(r.min + vec2(x, y), vec2(w, h))
}
pub fn text(ui: &Ui, r: Rect, label: &str, size: f32, bold: bool, color: C) {
    let font = if bold {
        FontId::new(size, FontFamily::Name("heading".into()))
    } else {
        FontId::proportional(size)
    };
    let p = ui.painter().with_clip_rect(r);
    let mut job = text::LayoutJob::simple_singleline(label.into(), font, color);
    job.wrap.max_width = r.width().max(0.);
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    let galley = p.layout_job(job);
    p.galley(
        pos2(r.left(), r.center().y - galley.size().y / 2.),
        galley,
        color,
    );
}
pub fn hit(ui: &mut Ui, r: Rect, label: &str, drag: bool) -> Response {
    let resp = ui.interact(
        r,
        ui.auto_id_with(label),
        if drag {
            Sense::click_and_drag()
        } else {
            Sense::click()
        },
    );
    ui.skip_ahead_auto_ids(1);
    resp.widget_info(|| WidgetInfo::labeled(Role::Button, true, label));
    resp.on_hover_cursor(if drag {
        CursorIcon::Grab
    } else {
        CursorIcon::PointingHand
    })
}
pub fn box_fill(ui: &Ui, r: Rect, bg: C, border: C) {
    ui.painter()
        .rect(r, 8, bg, Stroke::new(1., border), StrokeKind::Inside);
}
pub fn button(ui: &mut Ui, r: Rect, label: &str, active: bool) -> bool {
    let c = colors(ui);
    let resp = hit(ui, r, label, false);
    box_fill(
        ui,
        r,
        if active {
            c.soft
        } else if resp.hovered() {
            c.key
        } else {
            c.bg
        },
        if active || resp.has_focus() {
            c.accent
        } else {
            c.rule
        },
    );
    ui.painter().with_clip_rect(r).text(
        r.center(),
        Align2::CENTER_CENTER,
        label,
        FontId::proportional(13.),
        if active { c.link } else { c.ink },
    );
    resp.clicked()
}
pub fn combo(ui: &mut Ui, r: Rect, id: &str, items: &[String], selected: usize) -> Option<usize> {
    let mut child = ui.new_child(UiBuilder::new().id_salt(id).max_rect(r));
    child.spacing_mut().interact_size.y = r.height();
    let mut chosen = None;
    ComboBox::from_id_salt(id)
        .selected_text(&items[selected])
        .width(r.width())
        .truncate()
        .show_ui(&mut child, |ui| {
            for (idx, name) in items.iter().enumerate() {
                if ui.selectable_label(selected == idx, name).clicked() {
                    chosen = Some(idx);
                }
            }
        })
        .response
        .on_hover_text(format!("{} · {}", id, items[selected]));
    chosen
}
pub fn icon(p: &Painter, center: Pos2, size: f32, color: C, name: &str) {
    let scale = size / 24.;
    let xy = |x: f32, y: f32| center + vec2(x - 12., y - 12.) * scale;
    let stroke = Stroke::new((1.95 * scale).max(1.3), color);
    let line = |coords: &[(i8, i8)]| {
        p.add(Shape::line(
            coords
                .iter()
                .map(|&(x, y)| xy(x as f32, y as f32))
                .collect(),
            stroke,
        ));
    };
    let rect = |x, y, a, b| {
        p.rect_stroke(
            Rect::from_min_max(xy(x, y), xy(a, b)),
            1,
            stroke,
            StrokeKind::Middle,
        );
    };
    match name {
        "inherit" => {
            line(&[(6, 3), (6, 13), (9, 17), (21, 17)]);
            line(&[(15, 11), (21, 17), (15, 23)]);
        }
        "cw" | "ccw" => {
            let sign = if name == "cw" { 1. } else { -1. };
            p.add(Shape::line(
                (0..=34)
                    .map(|i| {
                        let t = 0.5 + (i as f32) * 0.154;
                        center + vec2(sign * t.cos(), t.sin()) * 8.5 * scale
                    })
                    .collect(),
                stroke,
            ));
            let point = |x, y| center + vec2(x * sign, y) * scale;
            p.add(Shape::line(
                vec![point(8., -10.), point(8., -4.), point(2., -4.)],
                stroke,
            ));
        }
        "dial" | "tap" => {
            p.circle_stroke(center, size * 0.4, stroke);
            p.circle_stroke(center, size * 0.19, stroke);
        }
        "wheelup" => {
            line(&[(5, 20), (19, 20)]);
            line(&[(12, 16), (12, 3)]);
            line(&[(6, 9), (12, 3), (18, 9)]);
        }
        "wheeldown" => {
            line(&[(5, 4), (19, 4)]);
            line(&[(12, 8), (12, 21)]);
            line(&[(6, 15), (12, 21), (18, 15)]);
        }
        "up" | "down" | "mute" => {
            line(&[(3, 9), (7, 9), (12, 4), (12, 20), (7, 15), (3, 15), (3, 9)]);
            if name == "mute" {
                line(&[(16, 9), (22, 15)]);
                line(&[(22, 9), (16, 15)]);
            } else {
                line(&[(16, 8), (18, 12), (16, 16)]);
                if name == "up" {
                    line(&[(19, 5), (22, 12), (19, 19)]);
                }
            }
        }
        "copy" => {
            rect(9., 9., 21., 21.);
            line(&[(15, 6), (15, 3), (3, 3), (3, 15), (6, 15)]);
        }
        "paste" => {
            rect(4., 5., 20., 21.);
            rect(8., 3., 16., 8.);
            line(&[(8, 12), (16, 12)]);
            line(&[(8, 16), (14, 16)]);
        }
        "play" => {
            line(&[(4, 5), (13, 12), (4, 19), (4, 5)]);
            line(&[(16, 5), (16, 19)]);
            line(&[(21, 5), (21, 19)]);
        }
        "prev" => {
            line(&[(18, 5), (8, 12), (18, 19), (18, 5)]);
            line(&[(5, 5), (5, 19)]);
        }
        "next" => {
            line(&[(6, 5), (16, 12), (6, 19), (6, 5)]);
            line(&[(19, 5), (19, 19)]);
        }
        "layers" => {
            line(&[(2, 7), (12, 2), (22, 7), (12, 12), (2, 7)]);
            line(&[(2, 12), (12, 17), (22, 12)]);
            line(&[(2, 17), (12, 22), (22, 17)]);
        }
        "mouse" => {
            p.rect_stroke(
                Rect::from_min_max(xy(5., 3.), xy(19., 21.)),
                8,
                stroke,
                StrokeKind::Middle,
            );
            line(&[(12, 7), (12, 11)]);
        }
        "grid" => {
            rect(3., 3., 21., 21.);
            line(&[(3, 9), (21, 9)]);
            line(&[(10, 3), (10, 21)]);
        }
        _ => {
            rect(2., 5., 22., 19.);
            for x in [6, 10, 14, 18] {
                line(&[(x, 9), (x, 12)]);
            }
            line(&[(8, 15), (16, 15)]);
        }
    }
}
