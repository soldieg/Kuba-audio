//! Explicit local diagnostic mode: capture the actual native framebuffer, never a web page.
use crate::layout::Layout;
use eframe::egui::{self, ColorImage, Rect};
use std::{
    path::PathBuf,
    time::{Duration, Instant},
};

pub struct VisualCheck {
    start: Instant,
    frames: u32,
    requested: bool,
    directory: PathBuf,
    advanced: bool,
}
impl VisualCheck {
    pub fn new() -> Self {
        let directory = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|p| p.to_owned()))
            .unwrap_or_else(|| PathBuf::from("."));
        Self {
            start: Instant::now(),
            frames: 0,
            requested: false,
            directory,
            advanced: false,
        }
    }
    pub fn advanced() -> Self {
        Self {
            advanced: true,
            ..Self::new()
        }
    }
    pub fn tick(&mut self, ctx: &egui::Context) {
        let screenshot = ctx.input(|input| {
            input.events.iter().find_map(|e| match e {
                egui::Event::Screenshot { image, .. } => Some(image.clone()),
                _ => None,
            })
        });
        if let Some(image) = screenshot {
            let result = self.verify(&image, ctx.pixels_per_point());
            self.finish(ctx, &result.unwrap_or_else(|e| format!("FAIL: {e}")));
            return;
        }
        if self.start.elapsed() > Duration::from_secs(12) {
            self.finish(
                ctx,
                "FAIL: o renderizador nativo nao retornou uma captura dentro do limite de teste.",
            );
            return;
        }
        self.frames += 1;
        if self.frames >= 3 && !self.requested {
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot);
            self.requested = true;
        }
        ctx.request_repaint_after(Duration::from_millis(100));
    }
    fn verify(&self, im: &ColorImage, scale: f32) -> Result<String, String> {
        let [w, h] = im.size;
        if w == 0 || h == 0 || !scale.is_finite() || scale <= 0.0 {
            return Err("captura vazia ou dimensoes invalidas".into());
        }
        let rgba: Vec<u8> = im.pixels.iter().flat_map(|p| p.to_array()).collect();
        image::save_buffer(
            self.directory.join(if self.advanced {
                "KUBA_Avancado_captura.png"
            } else {
                "KUBA_Nativo_captura.png"
            }),
            &rgba,
            w as u32,
            h as u32,
            image::ColorType::Rgba8,
        )
        .map_err(|e| e.to_string())?;
        if self.advanced {
            let area = Rect::from_min_size(
                egui::pos2(0., 0.),
                egui::vec2(w as f32 / scale, h as f32 / scale),
            );
            // Muted text counts too: this only tells a drawn screen from an empty one.
            return (bright_ratio(im, area, scale, 100) > 0.01)
                .then_some(format!("PASS: captura nativa da seção Avançado. {w} x {h}"))
                .ok_or_else(|| "captura de Avançado vazia".into());
        }
        let layout = Layout::new(
            w as f32 / scale,
            false,
            false,
            crate::ui::controls_height(w as f32 / scale <= 700.),
            0.0,
        );
        // Validate individually: logo, Auri photograph, Mali photograph, and main device panel photo.
        let ratio = |rect: Rect| bright_ratio(im, rect, scale, 180);
        let icon_rect = |pill: Rect| {
            let d = if layout.tiny {
                44.
            } else if layout.compact {
                50.
            } else {
                64.
            };
            Rect::from_min_size(
                egui::pos2(pill.left() + 7., pill.center().y - d / 2.),
                egui::vec2(d, d),
            )
        };
        let scores = [
            ("logo", ratio(layout.logo), 0.025),
            ("Auri", ratio(icon_rect(layout.auri)), 0.10),
            ("Mali 2", ratio(icon_rect(layout.mali)), 0.10),
            ("foto principal", ratio(layout.photo), 0.20),
        ];
        let details = scores
            .iter()
            .map(|(label, actual, _)| format!("{label}: {:.1}% pixels claros", actual * 100.))
            .collect::<Vec<_>>()
            .join("\n");
        if scores.iter().any(|(_, value, min)| value < min) {
            return Err(format!(
                "interface incompleta ou em branco. {w} x {h}, escala {scale:.2}\n{details}"
            ));
        }
        Ok(format!("PASS: janela nativa apresentou os quatro recursos visuais esperados.\nCaptura: KUBA_Nativo_captura.png\nDimensoes: {w} x {h}, escala {scale:.2}\n{details}\nEste teste detecta tela vazia; nao certifica igualdade pixel a pixel com a referencia nem conexao fisica."))
    }
    fn finish(&self, ctx: &egui::Context, result: &str) {
        let _ = std::fs::write(self.directory.join("VALIDACAO_VISUAL.txt"), result);
        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
    }
}
fn bright_ratio(im: &ColorImage, r: Rect, scale: f32, level: u8) -> f32 {
    let [w, h] = im.size;
    let x0 = (r.left() * scale).floor().max(0.) as usize;
    let y0 = (r.top() * scale).floor().max(0.) as usize;
    let x1 = ((r.right() * scale).ceil() as usize).min(w);
    let y1 = ((r.bottom() * scale).ceil() as usize).min(h);
    let mut bright = 0usize;
    let mut count = 0usize;
    for y in y0..y1 {
        for x in x0..x1 {
            let p = im.pixels[y * w + x];
            if p.r() > level && p.g() > level && p.b() > level {
                bright += 1;
            }
            count += 1;
        }
    }
    if count == 0 {
        0.0
    } else {
        bright as f32 / count as f32
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn black_frame_fails_brightness_measure() {
        let im = ColorImage::new([32, 32], egui::Color32::BLACK);
        let r = Rect::from_min_size(egui::pos2(0., 0.), egui::vec2(32., 32.));
        assert_eq!(bright_ratio(&im, r, 1., 180), 0.);
    }
    #[test]
    fn white_region_is_detected() {
        let im = ColorImage::new([32, 32], egui::Color32::WHITE);
        let r = Rect::from_min_size(egui::pos2(4., 4.), egui::vec2(8., 8.));
        assert_eq!(bright_ratio(&im, r, 2., 180), 1.);
    }
}
