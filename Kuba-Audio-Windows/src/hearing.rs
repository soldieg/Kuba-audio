//! Curve made by ear: the user lowers each tone until it almost fades.
//! Reference: ISO 226 free-field threshold, relative to 1 kHz. Half of the difference is applied.
use crate::{
    eq::{centres, interpolate, Curve},
    ui::{control_button, pill_button},
};
use eframe::egui;
use mali2_inspector::language::text as t;

const TONES: [f64; 7] = [125., 250., 500., 1000., 2000., 4000., 8000.];
const THRESHOLD: [f64; 7] = [22.1, 11.4, 4.4, 2.4, -1.3, -5.4, 12.6];
const RATE: u32 = 48_000;
const START: f64 = -50.;

#[link(name = "winmm")]
extern "system" {
    fn PlaySoundW(data: *const u8, module: usize, flags: u32) -> i32;
}

/// One second of a stereo tone in one ear. Every tone has whole cycles, so the loop has no clicks.
fn tone(hz: f64, ear: usize, dbfs: f64) -> Vec<u8> {
    let bytes = RATE * 4;
    let mut out = Vec::with_capacity(bytes as usize + 44);
    out.extend(b"RIFF");
    out.extend((36 + bytes).to_le_bytes());
    out.extend(b"WAVEfmt ");
    out.extend(16u32.to_le_bytes());
    out.extend([1, 0, 2, 0]);
    out.extend(RATE.to_le_bytes());
    out.extend((RATE * 4).to_le_bytes());
    out.extend([4, 0, 16, 0]);
    out.extend(b"data");
    out.extend(bytes.to_le_bytes());
    let peak = 10f64.powf(dbfs / 20.) * 32767.;
    for i in 0..RATE {
        let v = ((std::f64::consts::TAU * hz * f64::from(i) / f64::from(RATE)).sin() * peak).round()
            as i16;
        for side in 0..2 {
            out.extend(if side == ear { v } else { 0 }.to_le_bytes());
        }
    }
    out
}

fn from_heard(heard: &[f64; 14], bands: usize) -> Curve {
    let base = (heard[3] + heard[10]) / 2.;
    let ear = |levels: &[f64]| {
        let fix: Vec<f64> = levels
            .iter()
            .zip(THRESHOLD)
            .map(|(v, limit)| ((v - base - (limit - THRESHOLD[3])) / 2.).clamp(-6., 6.))
            .collect();
        centres(bands)
            .unwrap_or(&[])
            .iter()
            .map(|&hz| (interpolate(&TONES, &fix, hz) * 2.).round() / 2. + 0.)
            .collect()
    };
    Curve {
        l: ear(&heard[..7]),
        r: ear(&heard[7..]),
        bal: 0.,
    }
}

#[derive(Default)]
pub struct Test {
    step: Option<usize>,
    level: f64,
    heard: [f64; 14],
    /// Windows reads this buffer while the tone plays.
    playing: Vec<u8>,
    done: bool,
}

impl Drop for Test {
    fn drop(&mut self) {
        self.stop();
    }
}

impl Test {
    fn silence(&mut self) {
        if !self.playing.is_empty() {
            unsafe { PlaySoundW(std::ptr::null(), 0, 0) };
            self.playing.clear();
        }
    }
    fn play(&mut self, step: usize) {
        self.silence();
        self.playing = tone(TONES[step % 7], step / 7, self.level);
        // SND_ASYNC | SND_NODEFAULT | SND_MEMORY | SND_LOOP
        unsafe { PlaySoundW(self.playing.as_ptr(), 0, 0x000F) };
    }
    pub fn running(&self) -> bool {
        self.step.is_some()
    }
    pub fn stop(&mut self) {
        self.silence();
        self.step = None;
    }
    pub fn show(&mut self, ui: &mut egui::Ui, bands: usize) -> Option<Curve> {
        ui.label(t(
            "Em silêncio, com os dois fones e o Mali 2 como saída padrão, deixe o volume no meio. Em cada tom, baixe até quase sumir e clique em Próximo. São 14 tons. Não é exame de audição.",
            "In a quiet room, wear both earbuds, set the Mali 2 as default output and use half volume. For each tone, lower it until it almost fades and click Next. There are 14 tones. This is not a hearing exam.",
        ));
        let mut result = None;
        ui.horizontal_wrapped(|ui| {
            let Some(step) = self.step else {
                if pill_button(ui, t("Começar", "Start"), true).clicked() {
                    self.level = START;
                    self.done = false;
                    self.step = Some(0);
                    self.play(0);
                }
                return;
            };
            for (name, by) in [
                (t("Mais baixo", "Softer"), -4.),
                (t("Mais alto", "Louder"), 4.),
            ] {
                if pill_button(ui, name, false).clicked() {
                    self.level = (self.level + by).clamp(-90., -20.);
                    self.play(step);
                }
            }
            if ui.add(control_button(t("Próximo", "Next"), true)).clicked() {
                self.heard[step] = self.level;
                if step == 13 {
                    self.stop();
                    self.done = true;
                    result = Some(from_heard(&self.heard, bands));
                } else {
                    self.level = START;
                    self.step = Some(step + 1);
                    self.play(step + 1);
                }
            }
            if pill_button(ui, t("Cancelar", "Cancel"), false).clicked() {
                self.stop();
            }
        });
        if let Some(step) = self.step {
            ui.label(format!(
                "{}/14 · {} · {} Hz · {} dBFS",
                step + 1,
                if step < 7 {
                    t("Esquerdo", "Left")
                } else {
                    t("Direito", "Right")
                },
                TONES[step % 7],
                self.level
            ));
        } else if self.done {
            ui.label(t(
                "Curva criada. Ligue o EQ para ouvir.",
                "Curve created. Turn EQ on to hear it.",
            ));
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn curve_from_equal_levels_is_small_and_equal() {
        for bands in [10, 15, 31] {
            let curve = from_heard(&[-50.; 14], bands);
            assert!(curve.valid());
            assert_eq!(curve.l, curve.r);
            assert!(curve.l.iter().all(|g| g.abs() <= 6.) && curve.l.iter().any(|g| *g != 0.));
        }
    }
    #[test]
    fn tone_uses_one_ear_and_the_right_level() {
        let wav = tone(1000., 1, -20.);
        assert_eq!(wav.len(), 44 + RATE as usize * 4);
        let sample = |i: usize| i16::from_le_bytes([wav[i], wav[i + 1]]);
        let peak = |ear: usize| {
            (0..RATE as usize)
                .map(|i| sample(44 + i * 4 + ear * 2).abs())
                .max()
        };
        assert_eq!(peak(0), Some(0));
        assert_eq!(peak(1), Some(3277));
    }
}
