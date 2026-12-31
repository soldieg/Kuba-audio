use eframe::egui::{self, pos2, vec2, Color32 as C, Stroke};
use mali2_inspector::{language::text, windows_controls as audio};
use std::{
    collections::VecDeque,
    sync::mpsc::{self, Receiver, Sender},
    time::Duration,
};
const GOLD: C = C::from_rgb(241, 200, 75);
enum Cmd {
    Edit(audio::VolumeEdit),
    Monitor(bool, bool),
}
enum Reading {
    EditFailed(bool),
    Sound(
        Option<(f32, bool, bool)>,
        Option<(String, String, bool)>,
        Option<String>,
    ),
    Mic(bool, Option<(String, f32, Option<f32>)>),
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
    volume: Option<(f32, bool, bool)>,
    song: Option<(String, String, bool)>,
    app: Option<String>,
    monitor: bool,
    mali: bool,
    mic: Option<(String, f32, Option<f32>)>,
    samples: VecDeque<f32>,
    error: bool,
    dragging: Option<u8>,
}
impl Panel {
    pub fn preview() -> Self {
        Self {
            tx: mpsc::channel().0,
            rx: mpsc::channel().1,
            volume: Some((0.63, false, true)),
            song: Some(("Faixa de exemplo".into(), "Artista".into(), true)),
            app: Some("Spotify.exe".into()),
            monitor: true,
            mali: false,
            mic: Some(("Microfone de exemplo".into(), 0.16, Some(0.8))),
            samples: (0..100)
                .map(|i| 0.001 + (i as f32 * 0.4).sin().powi(6) * 0.22)
                .collect(),
            compare: Comparison::default(),
            error: false,
            dragging: None,
        }
    }
    /// App that is playing media in Windows now.
    pub fn playing_app(&mut self) -> Option<String> {
        self.poll();
        self.app.clone()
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
                            audio::stereo_level().ok(),
                            audio::now_playing(),
                            audio::playing_app(),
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
                match commands.recv_timeout(Duration::from_millis(if on { 80 } else { 400 })) {
                    Ok(Cmd::Edit(edit)) => {
                        let result = audio::mali_volume(Some(edit));
                        let _ = send.send(Reading::EditFailed(result.is_err()));
                        tick = 0;
                    }
                    Ok(Cmd::Monitor(v, selected)) => {
                        mali = selected;
                        on = v;
                        tick = 0;
                    }
                    Err(mpsc::RecvTimeoutError::Disconnected) => break,
                    Err(_) => {
                        tick = if on { (tick + 1) % 5 } else { 0 };
                    }
                }
            }
        });
        Self {
            rx,
            tx,
            volume: None,
            dragging: None,
            song: None,
            app: None,
            monitor: false,
            mali: true,
            mic: None,
            samples: VecDeque::new(),
            compare: Comparison::default(),
            error: false,
        }
    }
    fn poll(&mut self) {
        for value in self.rx.try_iter() {
            match value {
                Reading::EditFailed(failed) => self.error = failed,
                Reading::Sound(v, s, app) => {
                    self.app = app;
                    if v.is_none() {
                        self.dragging = None;
                    }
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
                _ => {}
            }
        }
    }

    pub fn microphone(&mut self, ui: &mut egui::Ui) {
        self.poll();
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
    fn slider(&mut self, ui: &mut egui::Ui, level: f32) -> egui::Response {
        let current = (level * 100.).round() as u8;
        let mut percent = self.dragging.unwrap_or(current);
        let response = ui.add(
            egui::Slider::new(&mut percent, 0..=100)
                .trailing_fill(true)
                .show_value(false),
        );
        let keyboard = response.has_focus()
            && ui.input(|i| {
                i.key_pressed(egui::Key::ArrowLeft) || i.key_pressed(egui::Key::ArrowRight)
            });
        if response.changed()
            && (response.dragged_by(egui::PointerButton::Primary)
                || keyboard
                || response.drag_stopped_by(egui::PointerButton::Primary))
        {
            self.dragging = Some(percent);
        }
        if keyboard || response.drag_stopped_by(egui::PointerButton::Primary) {
            if let Some(p) = self.dragging.take().filter(|&p| p != current) {
                self.error = self
                    .tx
                    .send(Cmd::Edit(audio::VolumeEdit::Percent(p)))
                    .is_err();
            }
        } else if !response.dragged() {
            self.dragging = None;
        }
        ui.monospace(format!("{percent}%"));
        response
    }

    pub fn show(&mut self, ui: &mut egui::Ui) {
        self.poll();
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
        if let Some((v, mute, default)) = self.volume {
            ui.horizontal_wrapped(|ui| {
                ui.label(if mute {
                    text("Mali 2 · mudo", "Mali 2 · muted")
                } else {
                    text("Volume Mali 2", "Mali 2 volume")
                });
                ui.spacing_mut().slider_width = (ui.available_width() - 144.).clamp(80., 440.);
                ui.style_mut().visuals.selection.bg_fill = GOLD;
                if ui.button("−").clicked() {
                    self.error = self
                        .tx
                        .send(Cmd::Edit(audio::VolumeEdit::Step(-5)))
                        .is_err();
                }
                self.slider(ui, v);
                if ui.button("+").clicked() {
                    self.error = self.tx.send(Cmd::Edit(audio::VolumeEdit::Step(5))).is_err();
                }
            });
            ui.weak(if default {
                text(
                    "Saída padrão · sincronizado com o Windows",
                    "Default output · synced with Windows",
                )
            } else {
                text(
                    "Outra saída é padrão. A barra controla apenas o Mali 2.",
                    "Another output is default. This slider controls Mali 2 only.",
                )
            });
        } else {
            if ui
                .button(text("Conectar áudio no Windows", "Connect Windows audio"))
                .clicked()
            {
                self.error = open::that("ms-settings:bluetooth").is_err();
            }
            ui.weak(text(
                "Saída estéreo do Mali 2 indisponível",
                "Mali 2 stereo output unavailable",
            ));
        }
        if self.error {
            ui.label(text("Falha no controle de áudio.", "Audio control failed."));
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manual_drag_sends_once_then_yields_to_windows() {
        let ctx = egui::Context::default();
        let mut panel = Panel::preview();
        let (tx, rx) = mpsc::channel();
        panel.tx = tx;
        let mut frame = |level, events| {
            let mut rect = egui::Rect::NOTHING;
            let _ = ctx.run(
                egui::RawInput {
                    events,
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default()
                        .show(ctx, |ui| rect = panel.slider(ui, level).rect);
                },
            );
            rect
        };
        let pos = frame(0.38000008, vec![]).center();
        let click = |pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        frame(
            0.38000008,
            vec![egui::Event::PointerMoved(pos), click(true)],
        );
        assert!(rx.try_recv().is_err());
        frame(0.38000008, vec![click(false)]);
        assert!(matches!(
            rx.try_recv(),
            Ok(Cmd::Edit(audio::VolumeEdit::Percent(50)))
        ));
        frame(0.36000022, vec![]);
        assert!(rx.try_recv().is_err());
    }

    #[test]
    fn volume_repainting_fractional_windows_values_never_sends_a_command() {
        let ctx = egui::Context::default();
        let mut panel = Panel::preview();
        let (tx, commands) = mpsc::channel();
        panel.tx = tx;
        // The first two scalars came from the Mali 2 Windows endpoint.
        for value in [0.38000008, 0.36000022, 0.375, 0., 1.] {
            panel.volume = Some((value, false, true));
            for _ in 0..3 {
                let _ = ctx.run(Default::default(), |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| panel.show(ui));
                });
                assert!(
                    matches!(commands.try_recv(), Err(mpsc::TryRecvError::Empty)),
                    "passive repaint wrote a volume command for {value}"
                );
            }
        }
    }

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
        let v = super::audio::stereo_level().ok();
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
