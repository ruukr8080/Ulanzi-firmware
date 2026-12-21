//! Explicit development feature. Capture only this viewport, before Wayland swaps buffers.
use eframe::egui::{Context, ViewportCommand};
use std::sync::atomic::{AtomicBool, Ordering};

pub(crate) fn capture(ctx: &Context) {
    static REQUESTED: AtomicBool = AtomicBool::new(false);
    let Some(path) = std::env::var_os("DIAL_CAPTURE") else {
        return;
    };
    if ctx.cumulative_pass_nr() < 4 {
        ctx.request_repaint();
        return;
    }
    if REQUESTED.swap(true, Ordering::Relaxed) {
        return;
    }
    let ctx = ctx.clone();
    ctx.clone().request_screenshot(move |frame| {
        let pixels = frame
            .pixels
            .iter()
            .flat_map(|p| p.to_array())
            .collect::<Vec<_>>();
        image::save_buffer_with_format(
            path,
            &pixels,
            frame.width() as u32,
            frame.height() as u32,
            image::ColorType::Rgba8,
            image::ImageFormat::Png,
        )
        .expect("앱 캡처 저장 실패");
        ctx.send_viewport_cmd(ViewportCommand::Close);
        ctx.request_repaint();
    });
}
