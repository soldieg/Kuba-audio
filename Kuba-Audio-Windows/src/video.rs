use image::{codecs::gif::GifDecoder, AnimationDecoder};
use std::io::Cursor;
const GIF: &[u8] = include_bytes!("../assets/mali2-studio.gif");

use eframe::egui;
use mali2_inspector::language::text;
use std::time::{Duration, Instant};

fn frames() -> image::Frames<'static> {
    GifDecoder::new(Cursor::new(GIF))
        .expect("embedded product GIF")
        .into_frames()
}

// Decode on demand. The texture is reused, never cache the full animation in RGBA.
pub struct Video {
    frames: image::Frames<'static>,
    texture: Option<egui::TextureHandle>,
    next: Instant,
    paused: bool,
}

impl Video {
    pub fn new() -> Self {
        Self {
            frames: frames(),
            texture: None,
            next: Instant::now(),
            paused: false,
        }
    }
    fn update_frame(&mut self, ctx: &egui::Context) {
        let now = Instant::now();
        if self.paused {
            return;
        }
        if now >= self.next {
            let next = self.frames.next().or_else(|| {
                self.frames = frames();
                self.frames.next()
            });
            let Some(Ok(frame)) = next else {
                self.paused = true;
                return;
            };
            let (a, b) = frame.delay().numer_denom_ms();
            let period = Duration::from_millis(u64::from((a / b).max(16)));
            self.next = now + period;
            let buf = frame.buffer();
            let image = egui::ColorImage::from_rgba_unmultiplied(
                [buf.width() as usize, buf.height() as usize],
                buf.as_raw(),
            );
            match &mut self.texture {
                Some(tex) => tex.set(image, egui::TextureOptions::LINEAR),
                None => {
                    self.texture =
                        Some(ctx.load_texture("mali2_studio", image, egui::TextureOptions::LINEAR))
                }
            }
        }
        ctx.request_repaint_after(self.next.saturating_duration_since(Instant::now()));
    }
    // Returning true drops the decoder and texture when the window closes.
    pub fn window(&mut self, ctx: &egui::Context) -> bool {
        ctx.show_viewport_immediate(
            egui::ViewportId::from_hash_of("mali_video"),
            egui::ViewportBuilder::default()
                .with_title("Kuba Audio | Mali 2 · Studio 3D")
                .with_inner_size([480., 694.])
                .with_min_inner_size([270., 360.]),
            |ctx, _| {
                self.update_frame(ctx);
                egui::TopBottomPanel::bottom("transport")
                    .exact_height(54.)
                    .frame(
                        egui::Frame::none()
                            .fill(egui::Color32::from_rgb(16, 14, 12))
                            .inner_margin(10.),
                    )
                    .show(ctx, |ui| {
                        ui.horizontal_centered(|ui| {
                            let label = if self.paused {
                                text("Continuar", "Resume")
                            } else {
                                text("Pausar", "Pause")
                            };
                            if crate::ui::pill_button(ui, label, true).clicked() {
                                self.paused = !self.paused;
                                ctx.request_repaint();
                            }
                            if crate::ui::pill_button(ui, text("Reiniciar", "Restart"), false)
                                .clicked()
                            {
                                self.frames = frames();
                                self.paused = false;
                                self.next = Instant::now();
                                ctx.request_repaint();
                            }
                        });
                    });
                egui::CentralPanel::default()
                    .frame(egui::Frame::none().fill(egui::Color32::BLACK))
                    .show(ctx, |ui| {
                        if let Some(tex) = &self.texture {
                            let r = ui.max_rect();
                            let size = tex.size_vec2();
                            let scale = (r.width() / size.x).min(r.height() / size.y);
                            ui.painter().image(
                                tex.id(),
                                egui::Rect::from_center_size(r.center(), size * scale),
                                egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1., 1.)),
                                egui::Color32::WHITE,
                            );
                        }
                    });
                ctx.input(|i| i.viewport().close_requested() || i.key_pressed(egui::Key::Escape))
            },
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn preview_decodes_on_demand_and_pauses() {
        let ctx = egui::Context::default();
        let mut player = Video::new();
        assert!(player.texture.is_none());
        let _ = ctx.run(Default::default(), |c| {
            assert!(!player.window(c));
        });
        assert_eq!(player.texture.as_ref().unwrap().size(), [480, 640]);
        player.paused = true;
        let deadline = player.next;
        let _ = ctx.run(Default::default(), |c| {
            assert!(!player.window(c));
        });
        assert_eq!(player.next, deadline);
    }

    #[test]
    fn video_is_decodable_and_restarts() {
        let mut frames = frames();
        let first = frames.next().unwrap().unwrap();
        assert_eq!(first.buffer().dimensions(), (480, 640));
        let mut count = 1;
        let mut different = false;
        for frame in frames {
            let f = frame.unwrap();
            different |= f.buffer() != first.buffer();
            assert!(f.delay().numer_denom_ms().0 > 0);
            count += 1;
        }
        assert!(different && count > 1);
        assert_eq!(
            super::frames().next().unwrap().unwrap().buffer(),
            first.buffer()
        );
        println!("frames = {count}");
    }
}
