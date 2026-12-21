use super::{paint::*, state::*};
use crate::model::*;
use eframe::egui::*;

pub fn glyph(a: &Action) -> &'static str {
    match a {
        Action::Media(m) => match m {
            Media::Up => "up",
            Media::Down => "down",
            Media::Mute => "mute",
            Media::Play => "play",
            Media::Next => "next",
            Media::Prev => "prev",
        },
        Action::Wheel(1) => "wheelup",
        Action::Wheel(_) => "wheeldown",
        Action::Click(_) => "mouse",
        Action::ModifiedMouse { target, .. } => match target {
            MouseTarget::WheelUp => "wheelup",
            MouseTarget::WheelDown => "wheeldown",
            MouseTarget::Click(_) => "mouse",
        },
        Action::Shortcut(s) if s == "Ctrl+C" => "copy",
        Action::Shortcut(s) if s == "Ctrl+V" => "paste",
        Action::Layer(_) | Action::TogglePin => "layers",
        Action::Window(_) | Action::Workspace(_) | Action::Launch(_) => "grid",
        _ => "keys",
    }
}

pub fn label(p: &Profile, l: usize, k: &str) -> String {
    match p.binding(l, k) {
        Some(a) => Pick::Direct(a.clone()).label(p),
        None if k.contains('-') => "미지정".into(),
        None => Action::Pass.label(),
    }
}
fn target(ui: &mut Ui, r: Rect, e: &mut Editor, l: usize, k: &str) -> bool {
    let c = colors(ui);
    let tip = format!(
        "{} · {} · {}",
        e.draft.layers[l].name,
        input_label(k),
        label(&e.draft, l, k)
    );
    let resp = hit(ui, r, &tip, false).on_hover_text(tip);
    if let Some(pick) = resp.dnd_hover_payload::<Pick>() {
        let color = if pick.accepts(l, k) { c.good } else { c.warn };
        ui.painter()
            .rect_stroke(r, 6, Stroke::new(3., color), StrokeKind::Outside);
    }
    if let Some(pick) = resp.dnd_release_payload::<Pick>() {
        e.assign(l, k, (*pick).clone());
    } else if resp.clicked() {
        e.select(l, k);
        if let Some(hit) = &mut e.trial_hit {
            *hit = true;
        }
    }
    if resp.has_focus() {
        ui.painter()
            .rect_stroke(r, 6, Stroke::new(1.5, c.accent), StrokeKind::Outside);
    }
    resp.hovered()
}

fn shadow(p: &Painter, r: Rect, radius: u8, y: i8, blur: u8) {
    p.add(
        Shadow {
            offset: [0, y],
            blur,
            spread: 0,
            color: C::from_black_alpha(130),
        }
        .as_shape(r, radius),
    );
}
fn gradient(p: &Painter, r: Rect, corners: CornerRadius, top: C, bottom: C) {
    // Clip strips to the same rounded edge, including the two outer top buttons.
    let bands = 26;
    for i in 0..bands {
        let mut painter = p.with_clip_rect(area(
            r,
            0.,
            r.height() * i as f32 / bands as f32,
            r.width(),
            r.height() / bands as f32,
        ));
        painter.set_opacity(1.);
        painter.rect_filled(
            r,
            corners,
            top.lerp_to_gamma(bottom, i as f32 / bands as f32),
        );
    }
}

pub fn device(ui: &mut Ui, r: Rect, e: &mut Editor) {
    let c = colors(ui);
    let p = ui.painter().clone();
    p.rect_filled(r, 0, c.stage);
    for x in 0..(r.width() / 16.) as usize {
        for y in 0..(r.height() / 16.) as usize {
            p.circle_filled(
                r.min + vec2(8. + x as f32 * 16., 8. + y as f32 * 16.),
                0.85,
                c.dim.gamma_multiply(0.19),
            );
        }
    }
    let w = 520_f32.min(r.width() - 24.).min((r.height() - 85.) * 1.12);
    let left = Rect::from_center_size(r.center() - vec2(0., 35.), vec2(w, w / 1.22));
    let rect = |x: f32, y: f32, a: f32, b: f32| area(left, x * w, y * w, a * w, b * w);
    let body = rect(0.13, 0.033, 0.74, 0.746);
    let rad = (w * 0.09) as u8;
    shadow(&p, body, rad, 17, 23);
    for (offset, bg) in [(10., 0x090b10), (8., 0x191c23), (2., 0x15171b)] {
        p.rect_filled(body.translate(vec2(0., offset)), rad, rgb(bg));
    }
    gradient(&p, body, rad.into(), rgb(0x5c6068), rgb(0x30353d));
    p.rect_stroke(
        body,
        rad,
        Stroke::new(1., rgb(0x767b84)),
        StrokeKind::Inside,
    );
    p.rect_filled(rect(0.13, 0.206, 0.74, 0.018), 0, rgb(0x171a21));
    p.text(
        rect(0.83, 0.25, 0., 0.).min,
        Align2::RIGHT_CENTER,
        "Ulanzi",
        FontId::new(0.032 * w, FontFamily::Name("heading".into())),
        rgb(0xc4c7ce),
    );
    let layer = e.draft.active;
    let selected = unit(&e.selected.key).to_owned();
    let mut control = |ui: &mut Ui, k: &str, hit_rect: Rect, shape: Rect, round: CornerRadius| {
        let key = e.input_key(k);
        let over = target(ui, hit_rect, e, layer, &key);
        let active = k == selected;
        let top = if active {
            0x5688ef
        } else if over {
            0x898f9d
        } else {
            0x737983
        };
        let bottom = if active { 0x3450a4 } else { 0x464b54 };
        gradient(&p, shape, round, rgb(top), rgb(bottom));
        p.rect_stroke(
            shape,
            round,
            Stroke::new(
                if active { 2. } else { 1. },
                rgb(if active { 0xa5caff } else { 0x2a2c33 }),
            ),
            StrokeKind::Inside,
        );
        if shape == hit_rect {
            p.text(
                shape.min + shape.size() * 0.22,
                Align2::CENTER_CENTER,
                &k[1..],
                FontId::proportional(12.),
                rgb(0xd3d8e2),
            );
            icon(
                &p,
                shape.center(),
                w * 0.054,
                C::WHITE,
                glyph(&e.draft.resolve(layer, &key)),
            );
        } else {
            p.text(
                hit_rect.center()
                    + vec2(
                        if hit_rect.left() < body.left() {
                            -8.
                        } else {
                            8.
                        },
                        0.,
                    ),
                Align2::CENTER_CENTER,
                &k[1..],
                FontId::new(14., FontFamily::Name("heading".into())),
                if active { c.link } else { c.dim },
            );
        }
    };
    for (n, k) in ["b3", "b4", "b5"].into_iter().enumerate() {
        let shape = rect(0.135 + 0.245 * n as f32, 0.037, 0.241, 0.17);
        control(
            ui,
            k,
            shape,
            shape,
            CornerRadius {
                nw: if n == 0 { rad } else { 2 },
                ne: if n == 2 { rad } else { 2 },
                sw: 2,
                se: 2,
            },
        );
    }
    p.rect_filled(rect(0.46, 0.051, 0.08, 0.007), 2, rgb(0x151922));
    for (k, x, y) in [
        ("b1", 0., 0.29),
        ("b2", 0., 0.49),
        ("b6", 0.87, 0.29),
        ("b7", 0.87, 0.49),
    ] {
        let shape = rect(if x == 0. { 0.099 } else { 0.867 }, y, 0.034, 0.18);
        shadow(&p, shape, 5, 2, 5);
        control(ui, k, rect(x, y, 0.13, 0.18), shape, 5.into());
    }

    let center = rect(0.5, 0.52, 0., 0.).min;
    let radius = w * 0.24;
    shadow(
        &p,
        Rect::from_center_size(center, Vec2::splat(radius * 2.)),
        radius as u8,
        11,
        20,
    );
    let radial = |angle: f32| vec2(angle.sin(), -angle.cos()) * w;
    for n in -26_i32..=26 {
        let v = radial((n as f32 * 5.).to_radians());
        let major = n % 5 == 0;
        p.line_segment(
            [
                center + v * 0.253,
                center + v * if major { 0.27 } else { 0.263 },
            ],
            Stroke::new(if major { 2. } else { 1.2 }, rgb(0xc0c9db)),
        );
    }
    p.circle_filled(center, radius, rgb(0x191b21));
    for i in 0..120 {
        let v = radial((i as f32 * 3.).to_radians());
        p.line_segment(
            [center + v * 0.20, center + v * 0.236],
            Stroke::new(1.55, rgb(0x737880)),
        );
    }
    let face = center - vec2(0., w * 0.012);
    let tap = Rect::from_center_size(face, Vec2::splat(0.31 * w));
    let over = target(ui, tap, e, layer, &e.input_key("tap"));
    for n in 0..64 {
        let f = n as f32 / 64.;
        p.circle_filled(
            face - vec2(0.075, 0.175) * f * w,
            w * 0.222 * (1. - f),
            rgb(0x484e57).lerp_to_gamma(rgb(0x797f87), f),
        );
    }
    p.circle_stroke(
        face,
        w * 0.222,
        Stroke::new(
            if selected == "tap" { 3. } else { 1. },
            rgb(if selected == "tap" {
                0xaaccff
            } else if over {
                0xf5f8ff
            } else {
                0x999ca3
            }),
        ),
    );
    for n in 0..22 {
        let f = n as f32 / 22.;
        p.circle_filled(
            face - vec2(0.065, 0.117 + 0.035 * f) * w,
            w * 0.049 * (1. - f),
            rgb(0x969a9e).lerp_to_gamma(rgb(0x191a20), f),
        );
    }
    icon(&p, face, 23., C::WHITE, "tap");
    for (x, k) in [(0.25, "ccw"), (0.75, "cw")] {
        let turn = rect(x - 0.08, 0.35, 0.16, 0.16);
        let hovered = target(ui, turn, e, layer, k);
        let active = selected == k;
        let mid = turn.center();
        let radius = turn.width() / 2.;
        shadow(&p, turn, radius as u8, 4, 10);
        if active {
            p.circle_filled(mid, radius + 4., rgb(0x578fff).gamma_multiply(0.3));
        }
        p.circle_filled(
            mid,
            radius,
            rgb(if active {
                0x3165da
            } else if hovered {
                0x4b5671
            } else {
                0x242939
            }),
        );
        p.circle_stroke(
            mid,
            radius,
            Stroke::new(
                if active { 2. } else { 1. },
                rgb(if active { 0xbcd3ff } else { 0x6c707d }),
            ),
        );
        icon(&p, mid, 24., C::WHITE, k);
    }
    let bw = (r.width() - 40.) / 3.;
    for (i, k) in ["ccw", "tap", "cw"].into_iter().enumerate() {
        let key = e.input_key(k);
        let read = area(r, 14. + i as f32 * (bw + 6.), r.height() - 53., bw, 35.);
        let active = k == selected;
        let over = target(ui, read, e, layer, &key);
        box_fill(
            ui,
            read,
            if active {
                c.soft
            } else if over {
                c.key
            } else {
                c.bg
            },
            if active { c.accent } else { c.rule },
        );
        let color = if active { c.link } else { c.ink };
        let label = label(&e.draft, layer, &key);
        let offset = ((bw
            - 23.
            - ui.painter()
                .layout_no_wrap(label.clone(), FontId::proportional(13.), color)
                .size()
                .x)
            / 2.)
            .max(3.);
        icon(
            &p,
            read.left_center() + vec2(offset + 8., 0.),
            16.,
            color,
            k,
        );
        text(
            ui,
            area(read, offset + 22., 0., bw - offset - 25., 35.),
            &label,
            13.,
            active,
            color,
        );
    }
}

pub fn names(p: &Profile) -> Vec<String> {
    p.layers.iter().map(|l| l.name.clone()).collect()
}
pub fn table(ui: &mut Ui, r: Rect, e: &mut Editor, saved: &Profile) {
    let c = colors(ui);
    let layer = e.draft.active;
    let count = e.draft.layers.len();
    let narrow = count > 4 || r.width() < 590.;
    let cols = if narrow && count > 1 {
        e.selected.cols.to_vec()
    } else {
        (0..count).collect()
    };
    let w = (r.width() - 90.) / cols.len() as f32;
    let h = (r.height() - 38.) / 11.;
    let p = ui.painter().clone();
    p.rect_filled(area(r, 0., 0., r.width(), h), 0, c.bar);
    text(ui, area(r, 10., 0., 80., h), "입력", 13., true, c.dim);
    let titles = names(&e.draft);
    for (n, &l) in cols.iter().enumerate() {
        let head = area(r, 90. + w * n as f32, 0., w, h);
        if layer == l {
            p.rect_filled(head, 0, c.soft);
            p.rect_filled(area(head, 0., 0., w, 2.), 0, c.accent);
        }
        if narrow && l != layer {
            let others: Vec<_> = (0..count).filter(|&i| i != layer).collect();
            let options: Vec<_> = others.iter().map(|&j| titles[j].clone()).collect();
            if let Some(i) = combo(
                ui,
                head.shrink(4.),
                "비교할 레이어",
                &options,
                others.iter().position(|&j| j == l).unwrap_or_default(),
            ) {
                e.selected.cols[n] = others[i];
            }
        } else {
            text(
                ui,
                head.shrink(6.),
                &titles[l],
                13.,
                true,
                if l == layer { c.link } else { c.dim },
            );
        }
    }
    for (i, k) in CONTROLS.into_iter().enumerate() {
        let key = e.input_key(k);
        let y = h * (i + 1) as f32;
        p.rect_filled(area(r, 0., y, r.width(), 1.), 0, c.rule);
        text(
            ui,
            area(r, 10., y, 79., h),
            &input_label(k),
            13.,
            false,
            c.ink,
        );
        for (n, &l) in cols.iter().enumerate() {
            let cell = area(r, 90. + w * n as f32, y, w, h);
            let selected = l == layer && key == e.selected.key;
            let over = target(ui, cell, e, l, &key);
            if l == layer {
                p.rect_filled(cell.shrink(1.), 0, c.soft.gamma_multiply(0.5));
            }
            if selected || over {
                box_fill(
                    ui,
                    cell.shrink(2.),
                    c.soft,
                    if selected { c.accent } else { c.rule },
                );
            }
            p.rect_filled(area(cell, 0., 0., 1., h), 0, c.rule);
            let own = e.draft.layers[l].bindings.get(&key);
            let inherited = l != 0 && own.is_none();
            let caption = label(&e.draft, l, &key);
            let color = if selected {
                c.link
            } else if inherited {
                c.dim
            } else {
                c.ink
            };
            if inherited {
                icon(
                    &p,
                    cell.left_center() + vec2(14., 0.),
                    15.,
                    color,
                    "inherit",
                );
            } else {
                icon(
                    &p,
                    cell.left_center() + vec2(14., 0.),
                    14.,
                    color,
                    glyph(&e.draft.resolve(l, &key)),
                );
            }
            text(
                ui,
                area(cell, 24., 0., w - 28., h),
                &caption,
                12.5,
                selected,
                color,
            );
            if own != saved.layers.get(l).and_then(|s| s.bindings.get(&key)) {
                p.circle_filled(cell.right_top() + vec2(-7., 7.), 2.7, c.accent);
            }
        }
    }
    icon(&p, r.left_bottom() + vec2(17., -19.), 15., c.dim, "inherit");
    text(
        ui,
        area(r, 30., r.height() - 36., r.width() - 36., 35.),
        "기본에서 상속       ● 변경됨       파란 열은 편집 중",
        12.,
        false,
        c.dim,
    );
}
