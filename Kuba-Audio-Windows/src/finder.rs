//! Moves the ANC gain step by step while the user listens for the best point.
use crate::{
    bluetooth::Command,
    studio::title,
    ui::{control_button, gain_text, pill_button},
    View,
};
use eframe::egui;
use mali2_inspector::language::text as t;
use std::time::{Duration, Instant};

const PACE: Duration = Duration::from_millis(1800);

pub struct Finder {
    from: f64,
    to: f64,
    step: f64,
    value: Option<f64>,
    /// Gains to put back on Cancel.
    before: Option<[f64; 2]>,
    next: Option<Instant>,
    /// Gains that Cancel must put back as soon as the earbuds are free.
    owed: Option<[f64; 2]>,
}
impl Default for Finder {
    fn default() -> Self {
        Self {
            from: -24.,
            to: -12.,
            step: 0.5,
            value: None,
            before: None,
            next: None,
            owed: None,
        }
    }
}
fn send(gains: [f64; 2], temporary: bool) -> Command {
    Command::Sides([Some(gains), None], temporary)
}
impl Finder {
    /// Next value of the sweep, or `None` at the end of the range.
    fn following(&self) -> Option<f64> {
        let Some(value) = self.value else {
            return Some(self.from);
        };
        let by = if self.to > self.from {
            self.step
        } else {
            -self.step
        };
        let next = ((value + by) * 1e5).round() / 1e5;
        let inside = if by > 0. {
            next <= self.to
        } else {
            next >= self.to
        };
        inside.then_some(next)
    }
    fn reset(&mut self) -> Option<[f64; 2]> {
        self.next = None;
        self.value = None;
        self.before.take()
    }
    /// Pauses the sweep when its controls are no longer on the screen.
    pub fn leave(&mut self) {
        self.next = None;
    }
    fn cancel(&mut self) {
        self.owed = self.reset();
    }
    pub fn give_back(&mut self, view: &View) -> Option<Command> {
        if !view.connected {
            self.owed = None;
        }
        if view.busy {
            return None;
        }
        self.owed.take().map(|before| send(before, true))
    }
    pub fn show(&mut self, ui: &mut egui::Ui, view: &View) -> Option<Command> {
        let ready = view.connected && !view.busy;
        let mut request = None;
        if !view.connected {
            self.reset();
        }
        title(
            ui,
            t(
                "Achar o melhor ganho (experimental)",
                "Find the best gain (experimental)",
            ),
        );
        crate::studio::note(ui, t(
            "Fique perto do ruído, como um ventilador. O ganho anda sozinho. Clique em Parar aqui quando o ruído sumir mais.",
            "Stay near the noise, such as a fan. The gain moves on its own. Click Stop here when the noise fades most.",
        ));
        let running = self.next.is_some();
        ui.add_enabled_ui(!running, |ui| {
            ui.horizontal_wrapped(|ui| {
                for (name, value, range) in [
                    (t("De", "From"), &mut self.from, -30.0..=3.0),
                    (t("Até", "To"), &mut self.to, -30.0..=3.0),
                    (t("Passo", "Step"), &mut self.step, 0.00001..=6.0),
                ] {
                    ui.label(name);
                    ui.add(
                        egui::DragValue::new(value)
                            .range(range)
                            .speed(0.05)
                            .max_decimals(5)
                            .suffix(" dB")
                            .custom_parser(|v| {
                                v.trim_end_matches("dB")
                                    .trim()
                                    .replace(',', ".")
                                    .parse()
                                    .ok()
                            }),
                    );
                }
            });
        });
        ui.horizontal_wrapped(|ui| {
            if running {
                if pill_button(ui, t("Parar aqui", "Stop here"), true).clicked() {
                    self.next = None;
                }
            } else if ui
                .add_enabled(
                    ready && view.sides[0].is_some() && self.from != self.to,
                    control_button(t("Começar", "Start"), true),
                )
                .clicked()
            {
                self.before = self.before.or(view.sides[0]);
                self.value = None;
                self.next = Some(Instant::now());
            }
            let Some(value) = self.value else { return };
            if !running {
                for (name, by) in [("−", -self.step), ("+", self.step)] {
                    if ui.add_enabled(ready, control_button(name, false)).clicked() {
                        let next = (((value + by) * 1e5).round() / 1e5).clamp(-30., 3.);
                        self.value = Some(next);
                        request = Some(send([next; 2], true));
                    }
                }
                if ui
                    .add_enabled(
                        ready,
                        control_button(t("Ficar com este", "Keep this one"), true),
                    )
                    .clicked()
                {
                    self.reset();
                    request = Some(send([value; 2], false));
                }
            }
            if pill_button(ui, t("Cancelar", "Cancel"), false).clicked() {
                self.cancel();
            }
        });
        if let Some(value) = self.value {
            ui.label(
                egui::RichText::new(format!("{} dB", gain_text(value)))
                    .size(26.)
                    .monospace()
                    .color(egui::Color32::from_rgb(241, 200, 75)),
            );
        }
        if let Some(at) = self.next {
            ui.ctx().request_repaint_after(Duration::from_millis(100));
            if ready && request.is_none() && at <= Instant::now() {
                match self.following() {
                    Some(value) => {
                        self.value = Some(value);
                        self.next = Some(Instant::now() + PACE);
                        request = Some(send([value; 2], true));
                    }
                    None => self.next = None,
                }
            }
        }
        request
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cancel_waits_for_the_earbuds() {
        let mut f = Finder {
            value: Some(-20.),
            before: Some([-18., -17.]),
            next: Some(Instant::now()),
            ..Default::default()
        };
        let mut view = View {
            connected: true,
            busy: true,
            ..Default::default()
        };
        f.cancel();
        assert!(f.next.is_none() && f.value.is_none());
        assert!(f.give_back(&view).is_none());
        view.busy = false;
        assert!(matches!(
            f.give_back(&view),
            Some(Command::Sides([Some([-18., -17.]), None], true))
        ));
        assert!(f.give_back(&view).is_none());
    }
    #[test]
    fn sweep_stays_inside_the_range_in_both_directions() {
        for (from, to, count) in [(-24., -12., 25), (-12., -24., 25), (-18., -17.7, 1)] {
            let mut f = Finder {
                from,
                to,
                ..Default::default()
            };
            let mut seen = vec![];
            while let Some(v) = f.following() {
                seen.push(v);
                f.value = Some(v);
            }
            assert_eq!(seen.len(), count);
            assert!(seen
                .iter()
                .all(|v| (from.min(to)..=from.max(to)).contains(v)));
        }
    }
}
