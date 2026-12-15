//! Local magnitude preview only. No serial transport or device write path.
use eframe::egui::{self, pos2, vec2, Align2, Color32 as C, FontId, Stroke};
use mali2_inspector::language::text;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{fs, path::PathBuf};

const N: usize = 501;
const K: usize = 11;
const HEADER: [u8; 16] = [1, 0, 2, 0, 0, 0, 0, 0, 24, 1, 3, 0, 24, 1, 200, 0];
const GOLD: C = C::from_rgb(246, 201, 76);
const TEAL: C = C::from_rgb(81, 218, 194);
const GRAY: C = C::from_rgb(168, 174, 184);
#[derive(Clone, Default, Serialize, Deserialize, PartialEq, Debug)]
#[serde(deny_unknown_fields)]
struct Draft {
    delta: [[f64; K]; 2],
    muted: [bool; 12],
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Saved {
    format: String,
    source: String,
    draft: Draft,
}

pub struct Editor {
    hash: String,
    rows: Vec<[f64; 5]>,
    db: Vec<Vec<f64>>,
    group: usize,
    index: usize,
    draft: Draft,
    undo: Option<Draft>,
    note: String,
    original: bool,
    slot: usize,
    confirm_save: bool,
}
fn response([b, c, d, e, f]: [f64; 5], x: f64) -> f64 {
    let a = std::f64::consts::TAU * 10f64.powf(-6. + x * 500000f64.log10());
    let power = |u: f64, v: f64, w: f64| {
        (u + v * a.cos() + w * (2. * a).cos()).powi(2) + (v * a.sin() + w * (2. * a).sin()).powi(2)
    };
    10. * (power(b, c, d) / power(1., e, f)).log10()
}
fn correction(delta: &[f64; K], x: f64) -> f64 {
    let z = x.clamp(0., 1.) * (K - 1) as f64;
    let a = (z as usize).min(K - 2);
    let t = z - a as f64;
    delta[a] + (delta[a + 1] - delta[a]) * t * t * (3. - 2. * t)
}
impl Editor {
    pub fn parse(raw: &[u8]) -> Result<Self, String> {
        let bad = text(
            "Banco ANC incompatível ou inválido.",
            "Invalid or unsupported ANC bank.",
        );
        if raw.len() != 496 || raw[..16] != HEADER {
            return Err(bad.into());
        }
        let mut rows = vec![];
        let mut db = vec![];
        for bytes in raw[16..].as_chunks::<40>().0 {
            let row: [f64; 5] = std::array::from_fn(|j| {
                f64::from_le_bytes(bytes[j * 8..j * 8 + 8].try_into().unwrap())
            });
            if !row.iter().all(|v| v.is_finite())
                || row[4].abs() >= 1.
                || row[3].abs() >= 1. + row[4]
            {
                return Err(bad.into());
            }
            let curve: Vec<_> = (0..N)
                .map(|i| response(row, i as f64 / (N - 1) as f64))
                .collect();
            if !curve.iter().all(|v| v.is_finite() && v.abs() < 200.) {
                return Err(bad.into());
            }
            rows.push(row);
            db.push(curve)
        }
        Ok(Self {
            hash: format!("{:x}", Sha256::digest(raw)),
            rows,
            db,
            group: 0,
            index: 5,
            draft: Draft::default(),
            undo: None,
            note: String::new(),
            original: false,
            slot: 0,
            confirm_save: false,
        })
    }
    fn range(&self) -> std::ops::Range<usize> {
        if self.group == 0 {
            0..7
        } else {
            7..12
        }
    }
    fn values(&self, i: usize) -> (f64, f64) {
        let mut raw = 0.;
        let mut edited = correction(&self.draft.delta[self.group], i as f64 / (N - 1) as f64);
        for j in self.range() {
            raw += self.db[j][i];
            if !self.draft.muted[j] {
                edited += self.db[j][i]
            }
        }
        (raw, edited)
    }
    fn path(&self) -> PathBuf {
        crate::bluetooth::data_root()
            .join("curvas")
            .join(format!("{}.json", self.hash))
    }
    fn save(&self) -> std::io::Result<()> {
        let p = self.slot_path();
        let folder = p.parent().unwrap();
        fs::create_dir_all(folder)?;
        let t = tempfile::NamedTempFile::new_in(folder)?;
        serde_json::to_writer_pretty(
            t.as_file(),
            &Saved {
                format: "kuba-preview-1".into(),
                source: self.hash.clone(),
                draft: self.draft.clone(),
            },
        )?;
        t.persist(p)?;
        Ok(())
    }
    fn restore(&mut self, s: &str) -> Result<(), String> {
        let v: Saved = serde_json::from_str(s).map_err(|e| e.to_string())?;
        if v.format != "kuba-preview-1"
            || v.source != self.hash
            || v.draft
                .delta
                .iter()
                .flatten()
                .any(|x| !x.is_finite() || x.abs() > 6.)
        {
            return Err(text("Projeto incompatível", "Incompatible project").into());
        }
        self.undo = Some(std::mem::replace(&mut self.draft, v.draft));
        self.original = false;
        Ok(())
    }
    fn example(&mut self, section: bool) {
        let g = self.group;
        self.undo = Some(self.draft.clone());
        self.draft.delta[g] = [0.; K];
        for row in self.range() {
            self.draft.muted[row] = false;
        }
        if section {
            let row = if g == 0 { 4 } else { 7 };
            self.draft.muted[row] = true;
            self.index = if g == 0 { 8 } else { 3 };
        } else {
            self.draft.delta[g][4..7].copy_from_slice(&[-0.5, -1., -0.5]);
            self.index = 5;
        }
        self.note.clear();
        self.confirm_save = false;
    }
    pub fn reset(&mut self) {
        self.draft = Draft::default();
        self.undo = None;
        self.confirm_save = false;
        self.original = false;
        self.note = text(
            "Curvas originais restauradas. Presets preservados.",
            "Original curves restored. Presets kept.",
        )
        .into();
    }
    fn slot_path(&self) -> PathBuf {
        let path = self.path();
        if self.slot == 0 {
            path
        } else {
            path.with_file_name(format!("{}-{}.json", self.hash, self.slot + 1))
        }
    }
    fn relative(j: usize) -> String {
        let v = 0.0001 * 500000f64.powf(j as f64 / 10.);
        let n = if v < 0.001 {
            5
        } else if v < 0.01 {
            4
        } else if v < 0.1 {
            3
        } else {
            2
        };
        format!("{v:.n$}")
            .trim_end_matches('0')
            .trim_end_matches('.')
            .replace('.', crate::locale::decimal())
    }
    fn draw(&mut self, ui: &mut egui::Ui, accent: C) {
        let width = ui.available_width().max(230.);
        let (area, _) = ui.allocate_exact_size(vec2(width, 316.), egui::Sense::hover());
        let r = egui::Rect::from_min_max(area.min + vec2(46., 14.), area.max - vec2(26., 78.));
        let p = ui.painter().clone();
        p.rect_filled(area, 16., C::from_rgb(27, 25, 19));
        let vals: Vec<_> = (0..N).map(|i| self.values(i)).collect();
        let bound = (vals
            .iter()
            .fold(24f64, |a, (b, c)| a.max(b.abs()).max(c.abs()))
            / 6.)
            .ceil()
            * 6.;
        let pos = |x: f64, y: f64| {
            pos2(
                r.left() + x as f32 * r.width(),
                r.center().y - (y / bound) as f32 * r.height() / 2.,
            )
        };
        for j in -3..=3 {
            let y = j as f64 * bound / 3.;
            p.line_segment(
                [pos(0., y), pos(1., y)],
                Stroke::new(1_f32, C::from_gray(if j == 0 { 103 } else { 51 })),
            );
            p.text(
                pos(0., y) - vec2(8., 0.),
                Align2::RIGHT_CENTER,
                format!("{y:.0}"),
                FontId::monospace(12.),
                GRAY,
            );
        }
        let g = self.group;
        for j in 0..K {
            let x = j as f64 / 10.;
            let q = pos(x, -bound);
            let center = q + vec2(0., 20.);
            let sel = j == self.index;
            let hit = ui.interact(
                egui::Rect::from_center_size(center, vec2((r.width() / 10.).min(44.), 32.)),
                ui.id().with(("point", j)),
                egui::Sense::click(),
            );
            if hit.clicked() {
                self.index = j;
            }
            p.line_segment(
                [pos(x, bound), q],
                Stroke::new(
                    1_f32,
                    if sel {
                        accent.gamma_multiply(0.55)
                    } else {
                        C::from_gray(47)
                    },
                ),
            );
            if sel || hit.hovered() {
                p.circle_filled(center, 12., if sel { accent } else { C::from_gray(75) });
            }
            p.text(
                center,
                Align2::CENTER_CENTER,
                (j + 1).to_string(),
                FontId::proportional(13.),
                if sel { C::BLACK } else { C::WHITE },
            );
            let label = format!("{}%", Self::relative(j));
            if r.width() > 745.
                || (r.width() > 420. && j % 2 == 0)
                || (r.width() <= 420. && (j == 0 || j == 5 || j == 10))
            {
                p.text(
                    q + vec2(0., 44.),
                    Align2::CENTER_CENTER,
                    &label,
                    FontId::monospace(11.),
                    GRAY,
                );
            }
            hit.on_hover_text(format!("{} · {} Fs", j + 1, label));
        }
        p.text(
            area.center_bottom() - vec2(0., 12.),
            Align2::CENTER_CENTER,
            text(
                "Frequência relativa · % da taxa de amostragem",
                "Relative frequency · % of sample rate",
            ),
            FontId::proportional(12.),
            GRAY,
        );
        for edited in [false, true] {
            if edited && self.original {
                continue;
            }
            let points = vals
                .iter()
                .enumerate()
                .map(|(i, (a, b))| pos(i as f64 / (N - 1) as f64, if edited { *b } else { *a }))
                .collect();
            p.add(egui::Shape::line(
                points,
                Stroke::new(
                    if edited { 2.7_f32 } else { 2_f32 },
                    if edited { accent } else { GRAY },
                ),
            ));
        }
        for j in 0..K {
            let i = j * (N - 1) / (K - 1);
            let q = pos(
                j as f64 / 10.,
                if self.original { vals[i].0 } else { vals[i].1 },
            );
            let resp = ui.interact(
                egui::Rect::from_center_size(q, vec2(19., 22.)),
                ui.id().with((g, j)),
                egui::Sense::click_and_drag(),
            );
            if resp.clicked() || resp.drag_started() {
                self.index = j;
            }
            if !self.original {
                if resp.drag_started() {
                    self.undo = Some(self.draft.clone());
                }
                if resp.dragged() {
                    if let Some(pt) = resp.interact_pointer_pos() {
                        let target = (r.center().y - pt.y) as f64 * 2. * bound / r.height() as f64;
                        let v = &mut self.draft.delta[g][j];
                        *v = (((target - vals[i].1 + *v) * 10.).round() / 10.).clamp(-6., 6.);
                    }
                }
            }
            if j == self.index {
                p.circle_stroke(q, 9., Stroke::new(1.5_f32, accent));
            }
            p.circle_filled(
                q,
                if j == self.index { 5.5 } else { 4. },
                if self.original { GRAY } else { accent },
            );
            resp.on_hover_text(format!(
                "{} · {}% Fs   |   {:+.2} dB",
                j + 1,
                Self::relative(j),
                if self.original { vals[i].0 } else { vals[i].1 }
            ));
        }
    }
    pub fn show(&mut self, ctx: &egui::Context, _offline: bool) -> bool {
        egui::CentralPanel::default().frame(egui::Frame::none().fill(C::from_rgb(16,14,12)).inner_margin(20.)).show(ctx,|ui|{
        egui::ScrollArea::vertical().show(ui,|ui|{
        let style=ui.style_mut();style.spacing.item_spacing=vec2(9.,10.);
        style.visuals.selection.bg_fill=GOLD.gamma_multiply(0.4);
        for w in [&mut style.visuals.widgets.inactive,&mut style.visuals.widgets.hovered,&mut style.visuals.widgets.active]{
            w.rounding=egui::Rounding::same(14.);w.bg_fill=C::from_rgb(46,42,31);w.weak_bg_fill=w.bg_fill;w.fg_stroke.color=C::from_rgb(246,239,218);
        }
        ui.colored_label(GOLD,egui::RichText::new("KUBA AUDIO    /    MALI 2").monospace().strong());
        ui.horizontal_wrapped(|ui|{
            ui.heading(egui::RichText::new(text("Curvas de ANC no fone","Earbud ANC curves")).size(26.).strong());
            ui.separator();
            for (i,name) in ["ANC",text("Transparência","Transparency")].iter().enumerate(){
                if crate::ui::pill_button(ui,name,self.group==i).clicked(){self.group=i}
            }
            ui.checkbox(&mut self.original,text("Só original","Original only"));
        });
        ui.label(text("Arraste um ponto ou clique no número abaixo da curva. As edições ficam no PC e não alteram o som do fone.","Drag a point or select its number. Edits stay on this PC and do not change the sound."));
        let g=self.group;let accent=if g==0{GOLD}else{TEAL};
        ui.horizontal_wrapped(|ui|{
            ui.colored_label(GRAY,text("●  Original","●  Original"));
            if !self.original{ui.colored_label(accent,text("●  Ajuste","●  Edited"));}
            ui.label(text("Resposta do filtro em dB · sem ganho global","Filter response in dB · global gain excluded"));
        });
        self.draw(ui,accent);
        let j=self.index;let (a,b)=self.values(j*50);
        ui.horizontal_wrapped(|ui|{
            ui.colored_label(accent,egui::RichText::new(format!("{} {:02}   ·   {}% Fs",text("Ponto","Point"),j+1,Self::relative(j))).strong());
            ui.label(format!("Original   {a:+.2} dB"));
            if !self.original{ui.label(format!("{}   {b:+.2} dB     Δ  {:+.2} dB",text("Ajuste","Edited"),b-a));}
        });
        ui.add_enabled_ui(!self.original, |ui|{
            ui.horizontal_wrapped(|ui|{
                ui.label(text("Ajustar ponto","Adjust point"));
                ui.spacing_mut().slider_width=(ui.available_width()-330.).clamp(125.,440.);
                let before=self.draft.clone();
                let s=ui.add(egui::Slider::new(&mut self.draft.delta[g][j],-6.0..=6.0).step_by(0.1).suffix(" dB"));
                if s.drag_started()||s.changed()&&!s.dragged(){self.undo=Some(before);}
                if ui.add_enabled(self.undo.is_some(),crate::ui::control_button(text("Desfazer / refazer","Undo / redo"),false)).clicked(){if let Some(last)=self.undo.as_mut(){std::mem::swap(last,&mut self.draft)}}
                if crate::ui::pill_button(ui,text("Restaurar curva","Reset curve"),false).clicked(){self.undo=Some(self.draft.clone());self.draft.delta[g]=[0.;K];for i in self.range(){self.draft.muted[i]=false}}
            });
            ui.horizontal_wrapped(|ui|{
                ui.label(text("Seções do filtro","Filter sections"));
                for (k,row) in self.range().enumerate(){
                    let mut on = !self.draft.muted[row];
                    if ui.checkbox(&mut on,(k+1).to_string()).on_hover_text(format!("b0, b1, b2, a1, a2\n{:.8?}",self.rows[row])).changed(){
                        self.undo=Some(self.draft.clone());self.draft.muted[row] = !on;
                    }
                }
            });
            ui.separator();
            ui.horizontal_wrapped(|ui|{
                ui.colored_label(GRAY,text("EXEMPLOS","EXAMPLES"));
                if crate::ui::pill_button(ui,text("Centro −1 dB","Center −1 dB"),false).clicked(){self.example(false);}
                let tip=if self.group==0{text("Sem seção 5","Bypass section 5")}else{text("Sem seção 1","Bypass section 1")};
                if crate::ui::pill_button(ui,tip,false).clicked(){self.example(true);}
            });
            ui.horizontal_wrapped(|ui|{
                ui.colored_label(GRAY,"PRESETS");
                for n in 0..4{
                    if crate::ui::pill_button(ui,&format!("P{}",n+1),self.slot==n).clicked(){self.slot=n;self.note.clear();self.confirm_save=false;}
                }
                let used=self.slot_path().is_file();
                if ui.add_enabled(used,crate::ui::control_button(text("Carregar","Load"),false)).clicked(){
                    self.confirm_save=false;
                    self.note=match fs::read_to_string(self.slot_path()).map_err(|e|e.to_string()).and_then(|s|self.restore(&s)){Ok(())=>text("Preset carregado","Preset loaded").into(),Err(e)=>e};
                }
                if crate::ui::pill_button(ui,if self.confirm_save{text("Confirmar substituição","Confirm overwrite")}else{text("Salvar preset","Save preset")},true).clicked(){
                    if used&&!self.confirm_save{self.confirm_save=true;}else{
                        self.confirm_save=false;
                        self.note=match self.save(){Ok(())=>format!("P{} · {}",self.slot+1,text("ANC e Transparência salvos","Both curves saved")),Err(e)=>e.to_string()};
                    }
                }
                if self.confirm_save&&ui.button(text("Cancelar","Cancel")).clicked(){self.confirm_save=false;}
                if !used{ui.colored_label(GRAY,text("Livre","Empty"));}
                ui.label(&self.note);
            });
        });
        ui.colored_label(GRAY,text("O eixo horizontal é logarítmico. 1% equivale a 1/100 da taxa interna (Fs). Sem conhecer Fs, não há conversão confiável para Hz.","The horizontal axis is logarithmic. 1% means 1/100 of the internal sample rate (Fs). Hz require a known Fs."));
        ui.collapsing(text("Como ler a curva e os pontos","How to read this curve"),|ui|{
            ui.label(text("Os 11 pontos são posições de edição. As seções são filtros reais combinados. O valor em dB indica a resposta calculada naquela posição. Δ mostra a diferença frente ao original. Isso não mede o cancelamento no ouvido nem equaliza música.","11 edit handles control the preview. Sections are actual cascaded filters. dB is calculated filter response. Δ is the change from original. This does not measure acoustic cancellation or equalize music."));
        });
        });});
        ctx.input(|i| i.viewport().close_requested())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pointer_edits_one_group() {
        let ctx = egui::Context::default();
        let mut e = Editor::parse(&bank()).unwrap();
        let mut frame = |events| {
            let mut center = egui::Pos2::ZERO;
            let _ = ctx.run(
                egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        vec2(800., 500.),
                    )),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        center = ui.cursor().min + vec2(ui.available_width() / 2. + 10., 126.);
                        e.draw(ui, GOLD);
                    });
                },
            );
            center
        };
        let q = frame(vec![]);
        let button = |pressed| egui::Event::PointerButton {
            pos: q,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        frame(vec![egui::Event::PointerMoved(q), button(true)]);
        frame(vec![egui::Event::PointerMoved(q - vec2(0., 18.))]);
        assert!(e.draft.delta[0][5] > 3.);
        assert_eq!(e.draft.delta[1], [0.; K]);
        assert_eq!(e.undo, Some(Draft::default()));
    }
    #[test]
    fn ticks_and_reset() {
        let mut e = Editor::parse(&bank()).unwrap();
        assert_eq!(Editor::relative(10), "50");
        assert_eq!(Editor::relative(0).replace(',', "."), "0.0001");
        let p = e.slot_path();
        e.slot = 1;
        assert_ne!(p, e.slot_path());
        e.draft.delta[1][0] = 5.;
        e.draft.muted[3] = true;
        e.reset();
        assert_eq!(e.draft, Draft::default());
    }
    #[test]
    fn examples_are_local() {
        let mut e = Editor::parse(&bank()).unwrap();
        e.example(false);
        assert_eq!(e.values(250), (0., -1.));
        e.group = 1;
        e.example(true);
        assert!(e.draft.muted[7]);
        assert_eq!(e.draft.delta[0][5], -1.);
        e.reset();
        assert_eq!(e.draft, Draft::default());
    }
    fn bank() -> Vec<u8> {
        let mut b = HEADER.to_vec();
        for _ in 0..12 {
            for x in [1f64, 0., 0., 0., 0.] {
                b.extend(x.to_le_bytes())
            }
        }
        b
    }
    #[test]
    fn invalid() {
        let mut b = bank();
        assert!(Editor::parse(&b[..490]).is_err());
        b[0] = 7;
        assert!(Editor::parse(&b).is_err());
        b[0] = 1;
        for v in [1., -1., f64::NAN] {
            b[48..56].copy_from_slice(&v.to_le_bytes());
            assert!(Editor::parse(&b).is_err())
        }
    }
    #[test]
    fn groups() {
        let mut b = bank();
        b[16..24].copy_from_slice(&2f64.to_le_bytes());
        let mut e = Editor::parse(&b).unwrap();
        assert!((e.values(0).0 - 6.0206).abs() < 0.0001);
        e.draft.muted[0] = true;
        e.draft.delta[0][5] = 3.;
        assert_eq!(e.values(250).1, 3.);
        e.group = 1;
        assert_eq!(e.values(250), (0., 0.));
    }
    #[test]
    fn projects() {
        let mut e = Editor::parse(&bank()).unwrap();
        let mut s = Saved {
            format: "kuba-preview-1".into(),
            source: e.hash.clone(),
            draft: Draft::default(),
        };
        s.draft.delta[1][10] = 6.;
        e.restore(&serde_json::to_string(&s).unwrap()).unwrap();
        e.group = 1;
        assert_eq!(e.values(500).1, 6.);
        s.draft.delta[1][10] = 7.;
        assert!(e.restore(&serde_json::to_string(&s).unwrap()).is_err());
        s.draft = Draft::default();
        s.source.clear();
        assert!(e.restore(&serde_json::to_string(&s).unwrap()).is_err());
    }
}
