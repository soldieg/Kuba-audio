use crate::{bluetooth::data_root, ui::pill_button, View};
use eframe::egui::{self, pos2, vec2, Align2, Color32 as C, FontId, Stroke};
use mali2_inspector::language::text as t;
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, fs, io};
const GOLD: C = C::from_rgb(241, 200, 75);
const DIM: C = C::from_rgb(170, 164, 147);
const FREQ: [&str; 10] = [
    "31", "62", "125", "250", "500", "1k", "2k", "4k", "8k", "16k",
];
type Bands = [i8; 10];
type Pair = [f64; 2];
const FACTORY: [Bands; 6] = [
    [0; 10],
    [5, 4, 3, 1, 0, 0, 0, 0, 0, 0],
    [-2, -2, -1, 0, 1, 3, 3, 1, 0, 0],
    [-2, 0, 2, 4, -2, -2, 0, 0, 4, 4],
    [0, 0, 0, 4, 4, 4, 0, 2, 3, 4],
    [4, 3, 1, 0, -1, 0, 2, 2, 1, 1],
];
fn valid(b: &Bands) -> bool {
    b.iter().all(|x| (-12..=12).contains(x))
}
fn pair(v: &Pair) -> bool {
    (-30.0..=3.).contains(&v[0]) && (-30.0..=0.).contains(&v[1])
}
#[derive(Serialize, Deserialize, Default)]
struct Library {
    slots: [Bands; 2],
    saved: BTreeMap<String, Bands>,
    rooms: [Option<Pair>; 4],
    history: Vec<Pair>,
}
fn path() -> std::path::PathBuf {
    data_root().join("eq/studio-v1.json")
}
impl Library {
    fn save(&self) -> io::Result<()> {
        let p = path();
        let folder = p.parent().unwrap();
        fs::create_dir_all(folder)?;
        let mut file = tempfile::NamedTempFile::new_in(folder)?;
        serde_json::to_writer(&mut file, self)?;
        file.as_file().sync_all()?;
        file.persist(p)?;
        Ok(())
    }
    fn check(&self) -> bool {
        self.slots.iter().chain(self.saved.values()).all(valid)
            && self
                .rooms
                .iter()
                .flatten()
                .chain(self.history.iter())
                .all(pair)
            && self.history.len() <= 12
            && self.saved.len() <= 32
    }
}
pub struct Studio {
    pub open: bool,
    lib: Library,
    side: usize,
    name: String,
    exchange: String,
    error: String,
    room: usize,
    undo: Vec<(usize, Bands)>,
    redo: Vec<(usize, Bands)>,
    band: usize,
    drag: Option<usize>,
}
impl Default for Studio {
    fn default() -> Self {
        let lib = fs::read(path())
            .ok()
            .and_then(|raw| serde_json::from_slice::<Library>(&raw).ok())
            .filter(Library::check)
            .unwrap_or_default();
        Self {
            open: false,
            lib,
            side: 0,
            room: 0,
            name: String::new(),
            exchange: String::new(),
            error: String::new(),
            undo: vec![],
            redo: vec![],
            band: 5,
            drag: None,
        }
    }
}
fn graph(
    ui: &mut egui::Ui,
    values: &Bands,
    other: &Bands,
    selected: usize,
    drag: &mut Option<usize>,
) -> Option<(usize, i8, bool)> {
    let (rect, r) = ui.allocate_exact_size(
        vec2(ui.available_width(), 239.),
        egui::Sense::click_and_drag(),
    );
    let p = ui.painter_at(rect);
    p.rect_filled(rect, 15., C::from_rgb(22, 21, 18));
    let left = rect.left() + 38.;
    let step = (rect.width() - 63.) / 9.;
    let mid = rect.top() + 112.;
    let pt = |i: usize, y: i8| pos2(left + i as f32 * step, mid - y as f32 * 7.5);
    for v in [-12, -6, 0, 6, 12] {
        p.line_segment(
            [pt(0, v), pt(9, v)],
            Stroke::new(1_f32, C::from_gray(if v == 0 { 85 } else { 48 })),
        );
        p.text(
            pos2(left - 9., pt(0, v).y),
            Align2::RIGHT_CENTER,
            v.to_string(),
            FontId::monospace(11.),
            DIM,
        );
    }
    for (i, f) in FREQ.iter().enumerate() {
        let x = pt(i, 0).x;
        p.line_segment(
            [pt(i, -12), pt(i, 12)],
            Stroke::new(1_f32, C::from_gray(41)),
        );
        p.text(
            pos2(x, mid + 109.),
            Align2::CENTER_CENTER,
            f,
            FontId::monospace(11.),
            if i == selected { GOLD } else { DIM },
        );
    }
    for (b, col) in [(other, C::from_gray(123)), (values, GOLD)] {
        for i in 1..10 {
            p.line_segment([pt(i - 1, b[i - 1]), pt(i, b[i])], Stroke::new(2_f32, col));
        }
    }
    for (i, &v) in values.iter().enumerate() {
        p.circle_filled(
            pt(i, v),
            if i == selected { 6. } else { 4. },
            if i == selected { C::WHITE } else { GOLD },
        );
    }

    if r.dragged() || r.clicked() {
        let pos = r.interact_pointer_pos()?;
        let nearest = |x: f32| ((x - left) / step).round().clamp(0., 9.) as usize;
        let start = r.drag_started() || r.clicked();
        let i = if r.clicked() {
            *drag = Some(nearest(pos.x));
            nearest(pos.x)
        } else {
            *drag.get_or_insert_with(|| nearest(pos.x - r.drag_delta().x))
        };
        return Some((
            i,
            ((mid - pos.y) / 7.5).round().clamp(-12., 12.) as i8,
            start,
        ));
    }
    None
}
impl Studio {
    fn save(&mut self) {
        self.error = self
            .lib
            .save()
            .err()
            .map(|e| e.to_string())
            .unwrap_or_default();
    }
    fn mark(&mut self) {
        if self.undo.len() >= 64 {
            self.undo.remove(0);
        }
        self.undo.push((self.side, self.lib.slots[self.side]));
        self.redo.clear();
    }
    fn set(&mut self, b: Bands) {
        if self.lib.slots[self.side] != b {
            self.mark();
            self.lib.slots[self.side] = b;
            self.save();
        }
    }
    pub fn window(&mut self, ctx: &egui::Context) {
        if !self.open {
            return;
        }
        ctx.show_viewport_immediate(
            egui::ViewportId::from_hash_of("music-eq"),
            egui::ViewportBuilder::default()
                .with_title("Kuba Audio | EQ")
                .with_inner_size([880., 675.])
                .with_min_inner_size([390., 430.]),
            |c, _| {
                if c.input(|i| i.viewport().close_requested()) {
                    self.open = false;
                    self.save();
                }
                egui::CentralPanel::default()
                    .frame(
                        egui::Frame::none()
                            .fill(C::from_rgb(16, 14, 12))
                            .inner_margin(20.),
                    )
                    .show(c, |ui| {
                        ui.visuals_mut().selection.bg_fill = C::from_rgb(106, 84, 22);
                        ui.spacing_mut().item_spacing = vec2(8., 9.);
                        egui::ScrollArea::vertical().show(ui, |ui| self.editor(ui));
                    });
            },
        );
    }
    fn editor(&mut self, ui: &mut egui::Ui) {
        let s = self.side;
        let other = self.lib.slots[1 - s];
        ui.heading(t("Equalizador musical", "Music equalizer"));
        ui.label(t(
            "Curva de projeto • dB por frequência (Hz). O áudio permanece inalterado.",
            "Design curve • dB by frequency (Hz). Audio stays unchanged.",
        ));
        ui.horizontal_wrapped(|ui| {
            for (i, n) in [
                t("Plano", "Flat"),
                t("Graves", "Bass"),
                t("Vocal", "Voice"),
                "Rock",
                "Jazz",
                t("Cinema", "Cinema"),
            ]
            .iter()
            .enumerate()
            {
                if pill_button(ui, n, self.lib.slots[s] == FACTORY[i]).clicked() {
                    self.set(FACTORY[i]);
                }
            }
        });
        ui.horizontal_wrapped(|ui| {
            for i in 0..2 {
                if pill_button(ui, ["A", "B"][i], i == s).clicked() {
                    self.side = i;
                }
            }
            if pill_button(ui, if s == 0 { "A → B" } else { "B → A" }, false).clicked() {
                self.side = 1 - s;
                self.set(self.lib.slots[s]);
                self.side = s;
            }
            ui.colored_label(GOLD, t("Editando", "Editing"));
            ui.colored_label(DIM, t("Cinza • outra curva", "Grey • other curve"));
        });
        if let Some((i, v, start)) =
            graph(ui, &self.lib.slots[s], &other, self.band, &mut self.drag)
        {
            if start {
                self.mark();
            }
            self.band = i;
            self.lib.slots[s][i] = v;
        }
        if ui.input(|i| i.pointer.any_released()) && self.drag.take().is_some() {
            self.save();
        }
        ui.horizontal_wrapped(|ui| {
            egui::ComboBox::from_id_salt("freq")
                .selected_text(format!("{} Hz", FREQ[self.band]))
                .show_ui(ui, |ui| {
                    for (i, f) in FREQ.iter().enumerate() {
                        ui.selectable_value(&mut self.band, i, format!("{f} Hz"));
                    }
                });
            let mut b = self.lib.slots[s];
            if ui
                .add(egui::Slider::new(&mut b[self.band], -12..=12).suffix(" dB"))
                .changed()
            {
                self.set(b);
            }
            ui.label(format!("Δ {:+} dB", b[self.band] - other[self.band]));
            if ui
                .add_enabled(
                    !self.undo.is_empty(),
                    crate::ui::control_button(t("Desfazer", "Undo"), false),
                )
                .clicked()
            {
                let (i, b) = self.undo.pop().unwrap();
                self.redo.push((i, self.lib.slots[i]));
                self.side = i;
                self.lib.slots[i] = b;
                self.save();
            }
            if ui
                .add_enabled(
                    !self.redo.is_empty(),
                    crate::ui::control_button(t("Refazer", "Redo"), false),
                )
                .clicked()
            {
                let (i, b) = self.redo.pop().unwrap();
                self.undo.push((i, self.lib.slots[i]));
                self.side = i;
                self.lib.slots[i] = b;
                self.save();
            }
        });
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.name)
                    .desired_width(150.)
                    .hint_text(t("Nome do preset", "Preset name"))
                    .char_limit(32),
            );
            let key = self.name.trim().to_string();
            let exists = self.lib.saved.contains_key(&key);
            if ui
                .add_enabled(
                    !key.is_empty() && (exists || self.lib.saved.len() < 32),
                    crate::ui::control_button(
                        if exists {
                            t("Substituir", "Replace")
                        } else {
                            t("Salvar", "Save")
                        },
                        true,
                    ),
                )
                .clicked()
            {
                self.lib.saved.insert(key.clone(), self.lib.slots[s]);
                self.save();
            }
            if exists && pill_button(ui, t("Excluir", "Delete"), false).clicked() {
                self.lib.saved.remove(&key);
                self.save();
            }
        });
        ui.horizontal_wrapped(|ui| {
            for (name, b) in self.lib.saved.clone() {
                if pill_button(ui, &name, false).clicked() {
                    self.name = name;
                    self.set(b);
                }
            }
        });
        ui.horizontal_wrapped(|ui| {
            if pill_button(ui, t("Exportar JSON", "Export JSON"), false).clicked() {
                self.exchange = serde_json::to_string(&self.lib.slots[s]).unwrap();
                ui.ctx().copy_text(self.exchange.clone());
            }
            ui.add(
                egui::TextEdit::singleline(&mut self.exchange)
                    .hint_text(t("Cole 10 ganhos", "Paste 10 gains"))
                    .char_limit(256),
            );
            if pill_button(ui, t("Importar", "Import"), false).clicked() {
                if let Some(b) = serde_json::from_str::<Bands>(&self.exchange)
                    .ok()
                    .filter(valid)
                {
                    self.set(b);
                } else {
                    self.error = t(
                        "Use dez inteiros de −12 a +12 dB em JSON.",
                        "Use ten integers from −12 to +12 dB in JSON.",
                    )
                    .into();
                }
            }
        });
        ui.add_enabled(
            false,
            crate::ui::control_button(
                t(
                    "Aplicar no DSP • indisponível",
                    "Apply to DSP • unavailable",
                ),
                false,
            ),
        );
        ui.colored_label(GOLD, &self.error);
    }
    pub fn backup(&mut self, v: &View) -> bool {
        if let [Some(a), Some(b)] = v.gains {
            if pair(&[a, b]) {
                self.lib.history.retain(|p| *p != [a, b]);
                self.lib.history.insert(0, [a, b]);
                self.lib.history.truncate(12);
                self.save();
                return self.error.is_empty();
            }
        }
        self.error = t(
            "Leia os dois ganhos antes de aplicar.",
            "Read both gains first.",
        )
        .into();
        false
    }
    pub fn profiles(&mut self, ui: &mut egui::Ui, view: &View, draft: &mut [Option<String>; 2]) {
        let confirmed = view.gains[0]
            .zip(view.gains[1])
            .map(|(a, b)| [a, b])
            .filter(pair);
        let current = std::array::from_fn(|i| match &draft[i] {
            Some(v) => v.replace(',', ".").parse().unwrap_or(f64::NAN),
            None => view.gains[i].unwrap_or(f64::NAN),
        });
        ui.collapsing(
            t("Perfis e histórico de ganhos", "Gain profiles and history"),
            |ui| {
                let labels = [
                    t("Escritório", "Office"),
                    t("Rua", "Street"),
                    t("Academia", "Gym"),
                    t("Transporte", "Transit"),
                ];
                ui.horizontal_wrapped(|ui| {
                    for (i, name) in labels.iter().enumerate() {
                        ui.selectable_value(&mut self.room, i, *name);
                    }
                });
                let room = self.room;
                let mut load = None;
                if let Some(p) = self.lib.rooms[room] {
                    if let Some([a, b]) = confirmed {
                        ui.small(format!(
                            "Δ ANC {:+.2} dB   /   Δ {} {:+.2} dB",
                            p[0] - a,
                            t("Transp.", "Transp."),
                            p[1] - b
                        ));
                    }
                }
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .add_enabled(
                            pair(&current),
                            crate::ui::control_button(t("Guardar par", "Save pair"), false),
                        )
                        .clicked()
                    {
                        self.lib.rooms[room] = Some(current);
                        self.save();
                    }
                    if let Some(p) = self.lib.rooms[room] {
                        if pill_button(
                            ui,
                            &format!("{}  {:.2} / {:.2} dB", labels[room], p[0], p[1]),
                            false,
                        )
                        .clicked()
                        {
                            load = Some(p);
                        }
                    }
                });
                ui.small(t(
                    "ANC / Transparência • selecione para preparar e use Aplicar para enviar.",
                    "ANC / Transparency • select to stage, then Apply to send.",
                ));
                if let Some(v) = confirmed {
                    ui.label(format!(
                        "{} {:+.2} / {:+.2} dB",
                        t("Lido", "Read"),
                        v[0],
                        v[1]
                    ));
                }
                if pair(&current) {
                    ui.colored_label(
                        GOLD,
                        format!(
                            "{} {:+.2} / {:+.2} dB",
                            t("Alvo", "Target"),
                            current[0],
                            current[1]
                        ),
                    );
                }
                ui.horizontal_wrapped(|ui| {
                    for (i, p) in self.lib.history.iter().enumerate() {
                        if pill_button(ui, &format!("#{}  {:.2} / {:.2}", i + 1, p[0], p[1]), false)
                            .clicked()
                        {
                            load = Some(*p);
                        }
                    }
                });
                if let Some(p) = load {
                    *draft =
                        p.map(|x| Some(format!("{x:.2}").replace('.', crate::locale::decimal())));
                }
                ui.colored_label(GOLD, &self.error);
            },
        );
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn library_rejects_bad_history_and_room() {
        let mut lib = Library::default();
        lib.rooms[0] = Some([-18., -6.]);
        lib.slots[1] = FACTORY[2];
        let reopened: Library =
            serde_json::from_str(&serde_json::to_string(&lib).unwrap()).unwrap();
        assert!(reopened.check());
        assert_eq!(reopened.slots[1], FACTORY[2]);
        lib.history.push([-31., 0.]);
        assert!(!lib.check());
        lib.history.clear();
        lib.rooms[1] = Some([-10., 1.]);
        assert!(!lib.check());
    }
    #[test]
    fn editor_renders_offline() {
        let ctx = egui::Context::default();
        let mut s = Studio::default();
        let output = ctx.run(Default::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| s.editor(ui));
        });
        assert!(output.shapes.len() > 40);
    }
    #[test]
    fn bounds() {
        assert!(FACTORY.iter().all(valid));
        assert!(!valid(&[13; 10]));
        assert!(!pair(&[0., 1.]));
        assert!(!pair(&[f64::NAN, 0.]));
    }
    #[test]
    fn incompatible_presets() {
        assert!(serde_json::from_str::<Bands>("[1,2]").is_err());
        assert!(serde_json::from_str::<Bands>("[1,2,3,4,5,6,7,8,9,1.5]").is_err());
    }
}
