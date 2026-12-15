use eframe::egui::{self, pos2, vec2, Color32 as C, Stroke};
use mali2_inspector::{language::text, windows_controls as audio};
use std::{
    collections::VecDeque,
    sync::mpsc::{self, Receiver, Sender},
    time::Duration,
};
const GOLD: C = C::from_rgb(241, 200, 75);
enum Cmd {
    Set(f32),
    Monitor(bool, bool),
}
enum Reading {
    Sound(Option<(f32, bool)>, Option<(String, String, bool)>),
    Mic(bool, Option<(String, f32, Option<f32>)>),
    Error,
}
#[derive(Default)]
struct Comparison {
    collecting: Option<(usize, Vec<f32>)>,
    levels: [Option<f32>; 2],
    silent: bool,
}
impl Comparison {
    fn push(&mut self, p: f32) {
        if let Some((i, v)) = &mut self.collecting {
            v.push(p);
            if v.len() == 36 {
                let power = v.iter().map(|x| x * x).sum::<f32>() / v.len() as f32;
                self.levels[*i] = (power > 0.).then(|| 10. * power.log10());
                self.silent = self.levels[*i].is_none();
                self.collecting = None;
            }
        }
    }
}
pub struct Panel {
    compare: Comparison,
    tx: Sender<Cmd>,
    rx: Receiver<Reading>,
    volume: Option<(f32, bool)>,
    drag: Option<f32>,
    song: Option<(String, String, bool)>,
    monitor: bool,
    mali: bool,
    mic: Option<(String, f32, Option<f32>)>,
    samples: VecDeque<f32>,
    error: bool,
}
impl Panel {
    pub fn preview() -> Self {
        Self {
            tx: mpsc::channel().0,
            rx: mpsc::channel().1,
            volume: Some((0.63, false)),
            drag: None,
            song: Some(("Faixa de exemplo".into(), "Artista".into(), true)),
            monitor: true,
            mali: false,
            mic: Some(("Microfone de exemplo".into(), 0.16, Some(0.8))),
            samples: (0..100)
                .map(|i| 0.001 + (i as f32 * 0.4).sin().powi(6) * 0.22)
                .collect(),
            compare: Comparison::default(),
            error: false,
        }
    }
    pub fn playing(&self) -> bool {
        self.song.as_ref().is_some_and(|s| s.2)
    }
    pub fn start(ctx: &egui::Context) -> Self {
        let (ctx, (tx, commands), (send, rx)) = (ctx.clone(), mpsc::channel(), mpsc::channel());
        std::thread::spawn(move || {
            let mut on = false;
            let mut mali = false;
            let mut tick = 0;
            loop {
                if tick == 0
                    && send
                        .send(Reading::Sound(
                            audio::stereo_level(None).ok(),
                            audio::now_playing(),
                        ))
                        .is_err()
                {
                    break;
                }
                if on
                    && send
                        .send(Reading::Mic(mali, audio::input_level(mali).ok()))
                        .is_err()
                {
                    break;
                }
                ctx.request_repaint();
                match commands.recv_timeout(Duration::from_millis(if on { 80 } else { 1600 })) {
                    Ok(Cmd::Monitor(v, selected)) => {
                        mali = selected;
                        on = v;
                        tick = 0;
                    }
                    Ok(Cmd::Set(n)) => {
                        if audio::stereo_level(Some(n)).is_err() {
                            let _ = send.send(Reading::Error);
                        }
                        tick = 0;
                    }
                    Err(mpsc::RecvTimeoutError::Disconnected) => break,
                    Err(_) => {
                        tick = if on { (tick + 1) % 20 } else { 0 };
                    }
                }
            }
        });
        Self {
            rx,
            tx,
            volume: None,
            drag: None,
            song: None,
            monitor: false,
            mali: true,
            mic: None,
            samples: VecDeque::new(),
            compare: Comparison::default(),
            error: false,
        }
    }
    pub fn microphone(&mut self, ui: &mut egui::Ui) {
        for value in self.rx.try_iter() {
            match value {
                Reading::Sound(v, s) => {
                    self.volume = v;
                    self.song = s
                }
                Reading::Mic(selected, v) if self.monitor && selected == self.mali => {
                    if self.mic.as_ref().map(|v| &v.0) != v.as_ref().map(|v| &v.0) {
                        self.samples.clear();
                        self.compare = Comparison::default();
                    }
                    self.mic = v;
                    if let Some((_, p, _)) = &self.mic {
                        if self.samples.len() >= 100 {
                            self.samples.pop_front();
                        }
                        self.samples.push_back(*p);
                        self.compare.push(*p);
                    }
                }
                Reading::Error => self.error = true,
                _ => {}
            }
        }
        ui.weak(text("Picos da entrada ativa no Windows. Ganho interno e redução de ruído do fone ainda sem acesso.","Active Windows input peaks. Internal gain and noise reduction unavailable."));
        if ui
            .checkbox(
                &mut self.monitor,
                text("Medir microfone", "Meter microphone"),
            )
            .changed()
        {
            self.samples.clear();
            self.compare = Comparison::default();
            self.mic = None;
            let _ = self.tx.send(Cmd::Monitor(self.monitor, self.mali));
        }
        if self.monitor {
            ui.horizontal_wrapped(|ui| {
                let old = self.mali;
                ui.selectable_value(
                    &mut self.mali,
                    false,
                    text("Padrão do Windows", "Windows default"),
                );
                ui.selectable_value(
                    &mut self.mali,
                    true,
                    text("Mali 2 · chamadas", "Mali 2 · calls"),
                );
                if old != self.mali {
                    self.samples.clear();
                    self.compare = Comparison::default();
                    self.mic = None;
                    let _ = self.tx.send(Cmd::Monitor(true, self.mali));
                }
            });
            if let Some((label, peak, gain)) = &self.mic {
                let level = if *peak > 0. {
                    format!("{:.1} dBFS", 20. * peak.log10())
                } else {
                    text("Sem sinal", "No signal").into()
                };
                ui.label(format!(
                    "{label}   ·   {level}   ·   {} {}",
                    text("Nível Windows", "Windows level"),
                    gain.map(|v| format!("{:.0}%", 100. * v))
                        .unwrap_or_else(|| "—".into())
                ));
                let (r, _) =
                    ui.allocate_exact_size(vec2(ui.available_width(), 108.), egui::Sense::hover());
                let painter = ui.painter();
                painter.rect_filled(r, 9., C::from_rgb(28, 26, 19));
                let y = |db: f32| r.top() + 12. - db.clamp(-80., 0.) * 1.05;
                for db in [0, -20, -40, -60, -80] {
                    let h = y(db as f32);
                    painter.text(
                        pos2(r.left() + 7., h),
                        egui::Align2::LEFT_CENTER,
                        db.to_string(),
                        egui::FontId::monospace(11.),
                        C::LIGHT_GRAY,
                    );
                    painter.line_segment(
                        [pos2(r.left() + 35., h), pos2(r.right() - 8., h)],
                        Stroke::new(1_f32, C::from_gray(62)),
                    );
                }
                let points: Vec<_> = self
                    .samples
                    .iter()
                    .rev()
                    .enumerate()
                    .map(|(i, p)| {
                        pos2(
                            r.right() - 8. - i as f32 * (r.width() - 44.) / 99.,
                            y(20. * p.max(0.0001).log10()),
                        )
                    })
                    .collect();
                if points.len() > 1 {
                    painter.add(egui::Shape::line(points, Stroke::new(2_f32, GOLD)));
                }
                ui.weak(text(
                    "dBFS · 100 leituras, mais recente à direita. Sem gravação.",
                    "dBFS · 100 readings, newest at right. No recording.",
                ));
                if self.samples.iter().any(|&v| v >= 0.99) {
                    ui.colored_label(
                        GOLD,
                        text("Pico perto do limite digital.", "Peak near full scale."),
                    );
                }
                if self.samples.iter().rev().take(12).all(|&v| v == 0.) {
                    ui.label(text(
                        "Abra a entrada no gravador ou em uma chamada para ativar o sinal.",
                        "Open the input in a recorder or call to activate it.",
                    ));
                }
                let cmp = &mut self.compare;
                if let Some((i, v)) = &cmp.collecting {
                    ui.add(
                        egui::ProgressBar::new(v.len() as f32 / 36.).text(if *i == 0 {
                            text("Fique em silêncio", "Stay silent")
                        } else {
                            text("Fale normalmente", "Speak normally")
                        }),
                    );
                } else {
                    ui.horizontal_wrapped(|ui| {
                        for (i, name) in [
                            text("Medir ambiente", "Measure room"),
                            text("Medir voz", "Measure voice"),
                        ]
                        .iter()
                        .enumerate()
                        {
                            if ui.button(*name).clicked() {
                                cmp.collecting = Some((i, Vec::new()));
                                cmp.levels[i] = None;
                                cmp.silent = false;
                            }
                            if let Some(v) = cmp.levels[i] {
                                ui.monospace(format!("{v:.1} dBFS"));
                            }
                        }
                    });
                    if cmp.silent {
                        ui.label(text("Sem sinal mensurável.", "No measurable signal."));
                    }
                    if let [Some(a), Some(b)] = cmp.levels {
                        ui.colored_label(
                            GOLD,
                            format!(
                                "{} {:+.1} dB",
                                text(
                                    "Voz menos ambiente · picos médios",
                                    "Voice minus room · average peaks"
                                ),
                                b - a
                            ),
                        );
                    }
                }
            } else {
                ui.label(text(
                    "Sem leitura da entrada selecionada",
                    "Selected input unavailable",
                ));
            }
        }
    }
    pub fn show(&mut self, ui: &mut egui::Ui) {
        if let Some((title, artist, playing)) = &self.song {
            ui.horizontal_wrapped(|ui| {
                ui.colored_label(
                    GOLD,
                    if *playing {
                        text("Tocando", "Playing")
                    } else {
                        text("Em pausa", "Paused")
                    },
                );
                ui.strong(if title.is_empty() {
                    text("Sem título", "Untitled")
                } else {
                    title
                });
                ui.label(artist);
            });
        } else {
            ui.weak(text(
                "Sem faixa disponível no Windows",
                "No track available in Windows",
            ));
        }
        if let Some((v, mute)) = self.volume {
            ui.horizontal_wrapped(|ui| {
                ui.label(if mute {
                    text("Mali 2 · mudo", "Mali 2 · muted")
                } else {
                    text("Volume Mali 2", "Mali 2 volume")
                });
                ui.spacing_mut().slider_width = (ui.available_width() - 100.).clamp(94., 480.);
                ui.style_mut().visuals.selection.bg_fill = GOLD;
                let mut val = self.drag.unwrap_or(v) * 100.;
                let drag = ui.add(
                    egui::Slider::new(&mut val, 0.0..=100.)
                        .trailing_fill(true)
                        .integer()
                        .show_value(false),
                );
                ui.monospace(format!("{val:.0}%"));
                if drag.changed() {
                    self.drag = Some(val / 100.)
                }
                if !drag.dragged() {
                    if let Some(val) = self.drag.take() {
                        self.error = self.tx.send(Cmd::Set(val)).is_err();
                    }
                }
            });
        } else {
            ui.weak(text(
                "Saída estéreo do Mali 2 indisponível",
                "Mali 2 stereo output unavailable",
            ));
        }
        if self.error {
            ui.label(text("Volume não aplicado.", "Volume not applied."));
        }
    }
}
#[cfg(test)]
mod tests {
    #[test]
    fn compares_peak_power_and_rejects_silence() {
        let mut c = super::Comparison::default();
        for (i, x) in [(0, 0.), (0, 0.1), (1, 0.2)] {
            c.collecting = Some((i, Vec::new()));
            for _ in 0..36 {
                c.push(x);
            }
            assert_eq!(c.silent, x == 0.);
        }
        assert!((c.levels[1].unwrap() - c.levels[0].unwrap() - 6.0206).abs() < 0.001);
    }
    #[test]
    fn windows_read_only() {
        let v = super::audio::stereo_level(None).ok();
        let m = super::audio::mic_level().ok();
        let call = super::audio::input_level(true).ok();
        println!("Calls {:?}", call);
        if let Some((ref label, peak, _)) = call {
            assert!(label.to_lowercase().contains("kuba mali 2"));
            assert!((0.0..=1.0).contains(&peak));
        }
        let b = mali2_inspector::kuba_windows_device::battery();
        println!("Battery {:?}", b.map(|x| (x.percent, x.timestamp_utc)));
        let s = super::audio::now_playing();
        println!("Entrada padrão {:?}", m.as_ref().map(|m| &m.0));
        println!(
            "Stereo {:?}, microphone peak {:?}, metadata {}",
            v,
            m.as_ref().map(|m| m.1),
            s.is_some()
        );
        for x in [v.map(|x| x.0), m.map(|x| x.1)].into_iter().flatten() {
            assert!((0.0..=1.0).contains(&x))
        }
    }
}

