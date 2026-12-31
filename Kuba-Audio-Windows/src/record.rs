use crate::{kuba_profile::Mode, View};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, Sample};
use eframe::egui::{self, pos2, vec2, Color32};
use mali2_inspector::language::text as t;
use std::sync::{Arc, Mutex};
const HZ: [f32; 9] = [63., 125., 250., 500., 1000., 2000., 4000., 8000., 16000.];
fn db(x: f32) -> f32 {
    20. * x.max(0.00001).log10()
}
fn spectrum(v: &[f32], rate: u32) -> [f32; 9] {
    let n = v.len().min(4096);
    if n < 128 {
        return [-100.; 9];
    }
    let v = &v[v.len() - n..];
    let samples: Vec<_> = v
        .iter()
        .enumerate()
        .map(|(i, x)| x * (0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / n as f32).cos()))
        .collect();
    HZ.map(|f| {
        if f >= rate as f32 / 2. {
            return -100.;
        }
        let k = 2. * (std::f32::consts::TAU * f / rate as f32).cos();
        let (mut a, mut b) = (0., 0.);
        for x in &samples {
            (a, b) = (x + k * a - b, a);
        }
        db((a * a + b * b - k * a * b).max(0.).sqrt() * 4. / n as f32)
    })
}
#[derive(Default)]
struct Audio {
    data: Vec<f32>,
    rate: u32,
    failed: bool,
    ambient: Option<Ambient>,
}
#[derive(Default)]
struct Ambient {
    count: u32,
    power: f64,
    seconds: u32,
    high: u32,
    low: u32,
    level: f32,
}
impl Ambient {
    fn tick(&mut self, level: f32) {
        self.level = level;
        self.seconds += 1;
        self.high = if (-35.0..=-3.).contains(&level) {
            self.high + 1
        } else {
            0
        };
        self.low = if (-85.0..=-50.).contains(&level) {
            self.low + 1
        } else {
            0
        };
    }
    fn decide(&mut self, mode: Option<Mode>) -> Option<Mode> {
        let next = match mode {
            Some(Mode::Normal) if self.high >= 4 => Mode::Anc,
            Some(Mode::Anc) if self.low >= 10 => Mode::Normal,
            _ => return None,
        };
        self.high = 0;
        self.low = 0;
        Some(next)
    }
}
fn mali(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    name.split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .windows(3)
        .any(|v| v == ["kuba", "mali", "2"])
}
#[derive(Default)]
pub struct Recorder {
    pub adaptive: bool,
    devices: Vec<String>,
    choice: Option<usize>,
    stream: Option<cpal::Stream>,
    started: Option<std::time::Instant>,
    playback: Option<std::thread::JoinHandle<bool>>,
    shared: Arc<Mutex<Audio>>,
    error: String,
    source: String,
    clip: Vec<u8>,
    reference: Option<(String, f32)>,
}
fn capture<T: cpal::SizedSample + Copy>(
    device: &cpal::Device,
    config: &cpal::StreamConfig,
    shared: Arc<Mutex<Audio>>,
) -> Result<cpal::Stream, cpal::BuildStreamError>
where
    f32: FromSample<T>,
{
    let channels = config.channels as usize;
    let fail = shared.clone();
    device.build_input_stream(
        config,
        move |data: &[T], _| {
            if let Ok(mut a) = shared.lock() {
                let rate = a.rate;
                if let Some(m) = a.ambient.as_mut() {
                    if m.seconds >= 60 {
                        return;
                    }
                    for frame in data.chunks_exact(channels) {
                        let x = f32::from_sample(frame[0]) as f64;
                        m.power += x * x;
                        m.count += 1;
                        if m.count == rate {
                            m.tick(db((m.power / rate as f64).sqrt() as f32));
                            m.power = 0.;
                            m.count = 0;
                        }
                    }
                    return;
                }
                let remain = (a.rate as usize * 5).saturating_sub(a.data.len());
                a.data.extend(
                    data.chunks_exact(channels)
                        .take(remain)
                        .map(|x| f32::from_sample(x[0])),
                );
            }
        },
        move |_| {
            if let Ok(mut a) = fail.lock() {
                a.failed = true
            }
        },
        None,
    )
}
fn wav(audio: &Audio) -> Vec<u8> {
    let n = audio.data.len() as u32 * 2;
    let mut b = Vec::with_capacity(n as usize + 44);
    b.extend(b"RIFF");
    b.extend((36 + n).to_le_bytes());
    b.extend(b"WAVEfmt ");
    b.extend(16u32.to_le_bytes());
    b.extend([1, 0, 1, 0]);
    b.extend(audio.rate.to_le_bytes());
    b.extend((audio.rate * 2).to_le_bytes());
    b.extend([2, 0, 16, 0]);
    b.extend(b"data");
    b.extend(n.to_le_bytes());
    for x in &audio.data {
        b.extend(((x.clamp(-1., 1.) * 32767.) as i16).to_le_bytes());
    }
    b
}
#[link(name = "winmm")]
extern "system" {
    fn PlaySoundW(data: *const u8, module: usize, flags: u32) -> i32;
}
impl Recorder {
    fn start(&mut self, auto: bool) -> Result<(), String> {
        let host = cpal::default_host();
        let device = if auto {
            let mut devices = host
                .input_devices()
                .map_err(|e| e.to_string())?
                .filter(|d| d.name().is_ok_and(|s| mali(&s)));
            devices.next().filter(|_| devices.next().is_none())
        } else if let Some(i) = self.choice {
            host.input_devices()
                .map_err(|e| e.to_string())?
                .nth(i)
                .filter(|d| d.name().ok().as_ref() == self.devices.get(i))
        } else {
            host.default_input_device()
        }
        .ok_or_else(|| {
            t(
                "Entrada ausente. Atualize a lista.",
                "Missing input. Refresh devices.",
            )
            .to_string()
        })?;
        let cfg = device.default_input_config().map_err(|e| e.to_string())?;
        let rate = cfg.sample_rate().0;
        self.source = device.name().unwrap_or_default();
        self.shared = Arc::new(Mutex::new(Audio {
            rate,
            data: Vec::with_capacity(rate as usize * 5),
            failed: false,
            ambient: auto.then(Ambient::default),
        }));
        let c = cfg.config();
        let s = match cfg.sample_format() {
            cpal::SampleFormat::F32 => capture::<f32>(&device, &c, self.shared.clone()),
            cpal::SampleFormat::I16 => capture::<i16>(&device, &c, self.shared.clone()),
            cpal::SampleFormat::I32 => capture::<i32>(&device, &c, self.shared.clone()),
            cpal::SampleFormat::U16 => capture::<u16>(&device, &c, self.shared.clone()),
            _ => {
                return Err(t(
                    "Formato de entrada incompatível",
                    "Unsupported input format",
                )
                .into())
            }
        }
        .map_err(|e| e.to_string())?;
        s.play().map_err(|e| e.to_string())?;
        self.started = Some(std::time::Instant::now());
        self.stream = Some(s);
        self.adaptive = auto;
        Ok(())
    }
    fn stop(&mut self) {
        self.started = None;
        self.stream = None;
        if let Ok(a) = self.shared.lock() {
            if a.failed {
                self.error = t("Entrada interrompida", "Input interrupted").into();
            }
            if !a.data.is_empty() {
                self.clip = wav(&a);
            }
        }
    }
    pub fn cancel_auto(&mut self) {
        if self.adaptive {
            self.stop();
            self.adaptive = false;
            self.shared = Default::default();
        }
    }
    /// Closes the microphone when its controls are no longer on the screen.
    pub fn leave(&mut self) {
        self.cancel_auto();
        if self.stream.is_some() {
            self.stop();
        }
    }
    pub fn show(&mut self, ui: &mut egui::Ui, view: &View) -> Option<Mode> {
        if self.adaptive {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(250));
            let stop = ui
                .button(t("Parar ANC adaptativo", "Stop adaptive ANC"))
                .clicked();
            let mut next = None;
            let expired = self.started.is_none_or(|s| s.elapsed().as_secs() >= 60);
            if !stop
                && !expired
                && view.connected
                && matches!(view.mode, Some(Mode::Normal | Mode::Anc))
            {
                if let Ok(mut a) = self.shared.lock() {
                    if !a.failed {
                        if let Some(m) = a.ambient.as_mut() {
                            ui.label(format!("{} · {} / 60 s", self.source, m.seconds));
                            if m.seconds > 0 {
                                ui.label(format!("{:.1} dBFS", m.level));
                            }
                            if !view.busy
                                && self
                                    .started
                                    .is_some_and(|s| s.elapsed().as_secs() <= m.seconds as u64 + 1)
                            {
                                next = m.decide(view.mode);
                            }
                            return next;
                        }
                    }
                }
            }
            self.cancel_auto();
            return None;
        }
        ui.small(t("Teste de 5 s em memória • espectro e nível digital. Selecione a mesma entrada para comparar A e B.","5 s in memory • spectrum and digital level. Compare A and B with the same input."));
        if self.playback.as_ref().is_some_and(|p| p.is_finished())
            && !self
                .playback
                .take()
                .is_some_and(|p| p.join().unwrap_or(false))
        {
            self.error = t("Falha ao reproduzir", "Playback failed").into();
        }
        if self.playback.is_some() {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(120));
            ui.label(t("Reproduzindo amostra…", "Playing sample…"));
            return None;
        }
        if self.started.is_some_and(|s| s.elapsed().as_secs() >= 7) {
            self.stop();
            self.error = t(
                "Entrada sem dados ou interrompida",
                "Input timed out or interrupted",
            )
            .into();
        }
        let running = self.stream.is_some();
        if !running {
            ui.small(t("Experimental · Selecione Normal ou ANC. O microfone do Mali 2 pode reduzir a qualidade da música. Alterna os modos por 60 s e mantém o último.","Experimental · Select Normal or ANC. Mali 2 microphone may reduce music quality. Switches modes for 60 s and keeps the last one."));
            if ui
                .add_enabled(
                    view.connected
                        && !view.busy
                        && matches!(view.mode, Some(Mode::Normal | Mode::Anc)),
                    egui::Button::new(t("ANC adaptativo · 60 s", "Adaptive ANC · 60 s")),
                )
                .clicked()
            {
                self.error.clear();
                if let Err(e) = self.start(true) {
                    self.error = e;
                }
                return None;
            }
        }
        ui.horizontal_wrapped(|ui| {
            if !running {
                if ui.button(t("Listar entradas", "Scan inputs")).clicked() {
                    self.devices = cpal::default_host()
                        .input_devices()
                        .map(|v| v.map(|d| d.name().unwrap_or_default()).collect())
                        .unwrap_or_default();
                    self.choice = None;
                }
                let default = t("Entrada padrão", "Default input");
                egui::ComboBox::from_id_salt("rec_source")
                    .width(175.)
                    .selected_text(
                        self.choice
                            .and_then(|i| self.devices.get(i))
                            .map_or(default, String::as_str),
                    )
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut self.choice, None, default);
                        for (i, d) in self.devices.iter().enumerate() {
                            ui.selectable_value(&mut self.choice, Some(i), d);
                        }
                    });
                if ui.button(t("Gravar 5 s", "Record 5 s")).clicked() {
                    self.error.clear();
                    self.clip.clear();
                    if let Err(e) = self.start(false) {
                        self.error = e;
                    }
                }
            } else if ui.button(t("Parar", "Stop")).clicked() {
                self.stop();
            }
        });
        if self.stream.is_some() {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(90));
            if self
                .shared
                .lock()
                .is_ok_and(|a| a.failed || a.data.len() >= a.rate as usize * 5)
            {
                self.stop();
            }
        }
        let mut clear = false;
        if let Ok(a) = self.shared.lock() {
            if !a.data.is_empty() {
                let secs = a.data.len() as f32 / a.rate as f32;
                let rms =
                    db((a.data.iter().map(|x| x * x).sum::<f32>() / a.data.len() as f32).sqrt());
                let peak = a.data.iter().map(|x| x.abs()).fold(0., f32::max);
                ui.small(&self.source);
                ui.label(format!(
                    "{secs:.1} s   RMS {rms:.1} dBFS   {} {:.1} dBFS",
                    t("Pico", "Peak"),
                    db(peak)
                ));
                if peak >= 0.99 {
                    ui.colored_label(Color32::LIGHT_RED, t("Risco de saturação", "Clipping risk"));
                }
                let bars = spectrum(&a.data, a.rate);
                let (r, _) =
                    ui.allocate_exact_size(vec2(ui.available_width(), 95.), egui::Sense::hover());
                let w = r.width() / 9.;
                for (i, b) in bars.iter().enumerate() {
                    let x = r.left() + w * (i as f32 + 0.5);
                    let y = r.bottom() - 18.;
                    let h = ((b + 90.) / 90.).clamp(0., 1.) * 74.;
                    ui.painter().rect_filled(
                        egui::Rect::from_min_max(pos2(x - w * 0.31, y - h), pos2(x + w * 0.31, y)),
                        3.,
                        Color32::from_rgb(241, 200, 75),
                    );
                    let f = HZ[i];
                    ui.painter().text(
                        pos2(x, y + 9.),
                        egui::Align2::CENTER_CENTER,
                        if f >= 1000. {
                            format!("{}k", f / 1000.)
                        } else {
                            f.to_string()
                        },
                        egui::FontId::monospace(10.),
                        Color32::LIGHT_GRAY,
                    );
                }
                ui.small(t(
                    "Hz • último trecho. Fale ou permaneça em silêncio para medir o ambiente.",
                    "Hz • last segment. Speak or stay silent to sample the room.",
                ));
                if !self.clip.is_empty() && self.stream.is_none() {
                    ui.horizontal_wrapped(|ui| {
                        if ui.button(t("Ouvir", "Listen")).clicked() {
                            let data = self.clip.clone();
                            self.playback = Some(std::thread::spawn(move || {
                                // Synchronous playback inside this thread keeps the RIFF data alive.
                                unsafe { PlaySoundW(data.as_ptr(), 0, 0x0004 | 0x0002) != 0 }
                            }));
                        }
                        if ui.button(t("Referência A", "Set A")).clicked() {
                            self.reference = Some((self.source.clone(), rms));
                        }
                        if ui.button(t("Apagar", "Discard")).clicked() {
                            clear = true;
                        }
                    });
                    if let Some((name, v)) = &self.reference {
                        if name == &self.source {
                            ui.label(format!("A {v:.1} dBFS   Δ {:+.1} dB", rms - v));
                        }
                    }
                }
            }
        }
        if clear {
            self.clip.clear();
            self.shared = Default::default();
            self.reference = None;
        }
        if !self.error.is_empty() {
            ui.colored_label(Color32::LIGHT_RED, &self.error);
        }
        None
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn adaptive() {
        assert!(mali("Headset (Kuba Mali 2)"));
        assert!(!mali("Kuba Mali 20"));
        let mut m = Ambient::default();
        for _ in 0..3 {
            m.tick(-25.);
        }
        assert!(m.decide(Some(Mode::Normal)).is_none());
        m.tick(-25.);
        assert_eq!(m.decide(Some(Mode::Normal)), Some(Mode::Anc));
        for _ in 0..12 {
            m.tick(-100.);
        }
        assert!(m.decide(Some(Mode::Anc)).is_none());
        for _ in 0..10 {
            m.tick(-60.);
        }
        assert_eq!(m.decide(Some(Mode::Anc)), Some(Mode::Normal));
    }
    #[test]
    fn tone() {
        let data = (0..4096)
            .map(|i| (std::f32::consts::TAU * i as f32 / 48.).sin() * 0.5)
            .collect::<Vec<_>>();
        let s = spectrum(&data, 48000);
        assert!((s[4] + 6.).abs() < 0.2);
        assert!(s[3] < -40.);
        assert_eq!(
            wav(&Audio {
                data,
                rate: 48000,
                failed: false,
                ambient: None
            })
            .len(),
            8236
        );
    }
    #[test]
    fn silence() {
        assert_eq!(spectrum(&[0.; 512], 16000), [-100.; 9]);
    }
}
