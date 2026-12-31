//! Local library: EQ curves, gain profiles, mode cycle and automatic rules.
use crate::{
    bluetooth::{data_root, Command},
    eq::{self, centres, hz_label, interpolate, tidy, Curve},
    hearing,
    kuba_profile::Mode,
    ui::{control_button, gain_text, pill_button},
    View,
};
use eframe::egui::{self, pos2, vec2, Align2, Color32 as C, FontId, Stroke};
use mali2_inspector::language::text as t;
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs, io,
    path::PathBuf,
    time::{Duration, Instant},
};

const GOLD: C = C::from_rgb(241, 200, 75);
const DIM: C = C::from_rgb(170, 164, 147);
const MODES: [Mode; 3] = [Mode::Normal, Mode::Transparency, Mode::Anc];
type Pair = [f64; 2];
/// ANC and transparency gains, each with left and right.
pub type Sides = [Pair; 2];

fn pair(v: &Pair) -> bool {
    (-30.0..=3.).contains(&v[0]) && (-30.0..=0.).contains(&v[1])
}
pub fn sides_ok(v: &Sides) -> bool {
    v[0].iter().all(|x| (-30.0..=3.).contains(x)) && v[1].iter().all(|x| (-30.0..=0.).contains(x))
}
pub fn mode_name(mode: Mode) -> &'static str {
    match mode {
        Mode::Normal => crate::locale::strings().normal,
        Mode::Anc => crate::locale::strings().anc,
        Mode::Transparency => crate::locale::strings().trans,
    }
}
pub fn room_name(room: usize) -> &'static str {
    [
        t("Escritório", "Office"),
        t("Rua", "Street"),
        t("Academia", "Gym"),
        t("Transporte", "Transit"),
    ][room]
}
fn factory_name(index: usize) -> &'static str {
    [
        t("Plano", "Flat"),
        t("Graves", "Bass"),
        t("Vocal", "Voice"),
        "Rock",
        "Jazz",
        "Cinema",
    ][index]
}
/// "Spotify.exe" and "SpotifyAB.SpotifyMusic_x!Spotify" both read as "Spotify".
fn app_name(id: &str) -> &str {
    let name = id.rsplit(['!', '\\']).next().unwrap_or(id);
    name.strip_suffix(".exe").unwrap_or(name)
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Room {
    mode: Option<Mode>,
    gains: Sides,
    eq: Option<Curve>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Rule {
    app: String,
    room: Option<usize>,
    /// Preset key, as in [`Library::preset`].
    eq: Option<String>,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
struct Library {
    curve: Curve,
    /// Preset in use: `f0` to `f5` for the originals, `s:name` for a saved one.
    preset: String,
    /// Originals rewritten by the user.
    custom: BTreeMap<String, Curve>,
    saved: BTreeMap<String, Curve>,
    /// Measured response in dB on the 31-band layout.
    base: Option<Vec<f64>>,
    rooms: [Option<Room>; 4],
    history: Vec<Pair>,
    cycle: Vec<Mode>,
    rules: Vec<Rule>,
    eq_on: bool,
    shortcuts: bool,
    close_to_tray: bool,
}
impl Default for Library {
    fn default() -> Self {
        Self {
            curve: Curve::default(),
            preset: "f0".into(),
            custom: BTreeMap::new(),
            saved: BTreeMap::new(),
            base: None,
            rooms: Default::default(),
            history: vec![],
            cycle: MODES.to_vec(),
            rules: vec![],
            eq_on: false,
            shortcuts: false,
            close_to_tray: false,
        }
    }
}
/// File written up to version 0.2.9. It is only read, so going back to that version keeps its data.
#[derive(Deserialize)]
struct FirstLibrary {
    slots: [Vec<f64>; 2],
    saved: BTreeMap<String, Vec<f64>>,
    rooms: [Option<Pair>; 4],
    history: Vec<Pair>,
    #[serde(default)]
    skip_in_cycle: Option<Mode>,
}
impl From<FirstLibrary> for Library {
    fn from(old: FirstLibrary) -> Self {
        let [a, b] = old.slots;
        let mut saved: BTreeMap<_, _> = old
            .saved
            .into_iter()
            .map(|(name, gains)| (name, Curve::both(gains)))
            .collect();
        if a != b && b.iter().any(|v| *v != 0.) {
            saved
                .entry(t("Curva B", "Curve B").into())
                .or_insert(Curve::both(b));
        }
        Self {
            curve: Curve::both(a),
            saved,
            rooms: old.rooms.map(|room| {
                room.map(|[anc, trans]| Room {
                    mode: None,
                    gains: [[anc; 2], [trans; 2]],
                    eq: None,
                })
            }),
            history: old.history,
            cycle: MODES
                .into_iter()
                .filter(|m| Some(*m) != old.skip_in_cycle)
                .collect(),
            ..Self::default()
        }
    }
}
fn path(name: &str) -> PathBuf {
    if cfg!(test) {
        // Tests never touch the profiles of the person who runs them.
        return std::env::temp_dir()
            .join(format!("kuba-teste-{}", std::process::id()))
            .join(name);
    }
    data_root().join("eq").join(name)
}
impl Library {
    fn load() -> Self {
        let read = |name| fs::read(path(name)).ok();
        let current = read("studio-v2.json");
        let damaged = current.is_some();
        current
            .and_then(|raw| serde_json::from_slice::<Self>(&raw).ok())
            .filter(Self::check)
            .or_else(|| {
                if damaged {
                    // The next change writes a new file, so keep the unreadable one.
                    let copy = path("studio-v2.danificado.json");
                    let _ = fs::copy(path("studio-v2.json"), copy);
                }
                read("studio-v1.json")
                    .and_then(|raw| serde_json::from_slice::<FirstLibrary>(&raw).ok())
                    .map(Self::from)
                    .filter(Self::check)
            })
            .unwrap_or_default()
    }
    fn next_mode(&self, current: Option<Mode>) -> Mode {
        let next = self
            .cycle
            .iter()
            .position(|m| Some(*m) == current)
            .map_or(0, |i| i + 1);
        self.cycle[next % self.cycle.len()]
    }
    fn original(&self, key: &str) -> Option<Curve> {
        match key.strip_prefix("s:") {
            Some(name) => self.saved.get(name).cloned(),
            None => key
                .strip_prefix('f')
                .and_then(|i| i.parse().ok())
                .filter(|i| *i < eq::FACTORY.len())
                .map(|i| Curve::factory(i, 10)),
        }
    }
    fn preset_curve(&self, key: &str) -> Option<Curve> {
        self.custom.get(key).cloned().or_else(|| self.original(key))
    }
    fn preset_name(key: &str) -> &str {
        match key.strip_prefix("s:") {
            Some(name) => name,
            None => factory_name(key[1..].parse().unwrap_or(0)),
        }
    }
    fn presets(&self) -> Vec<String> {
        (0..eq::FACTORY.len())
            .map(|i| format!("f{i}"))
            .chain(self.saved.keys().map(|name| format!("s:{name}")))
            .collect()
    }
    fn save(&self) -> io::Result<()> {
        let p = path("studio-v2.json");
        let folder = p.parent().unwrap();
        fs::create_dir_all(folder)?;
        let mut file = tempfile::NamedTempFile::new_in(folder)?;
        serde_json::to_writer(&mut file, self)?;
        file.as_file().sync_all()?;
        file.persist(p)?;
        Ok(())
    }
    fn check(&self) -> bool {
        self.curve.valid()
            && self.original(&self.preset).is_some()
            && self
                .custom
                .values()
                .chain(self.saved.values())
                .all(Curve::valid)
            && self.custom.keys().all(|key| self.original(key).is_some())
            && self
                .rooms
                .iter()
                .flatten()
                .all(|room| sides_ok(&room.gains) && room.eq.as_ref().is_none_or(Curve::valid))
            && self.history.iter().all(pair)
            && self.history.len() <= 12
            && self.saved.len() <= 33
            && self.cycle.len() >= 2
            && self.rules.len() <= 20
            && self.rules.iter().all(|r| r.room.is_none_or(|i| i < 4))
            && self
                .base
                .as_ref()
                .is_none_or(|b| b.len() == 31 && b.iter().all(|v| v.is_finite()))
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Ear {
    Both,
    Left,
    Right,
}
/// Rule in use and what must come back when the sound stops.
struct Active {
    rule: Rule,
    before: Option<(Option<Mode>, Sides)>,
    curve: Option<Curve>,
    silent_since: Option<Instant>,
}
pub struct Studio {
    /// The large chart, in a window of its own.
    pub open: bool,
    lib: Library,
    ear: Ear,
    band: usize,
    step: f64,
    unlocked: bool,
    /// Window and band of the point being dragged.
    drag: Option<(egui::ViewportId, usize)>,
    /// Window whose slider is being dragged. The whole drag is one undo step, saved at the end.
    sliding: Option<egui::ViewportId>,
    undo: Vec<(String, Curve)>,
    redo: Vec<(String, Curve)>,
    name: String,
    exchange: String,
    base_text: String,
    show_base: bool,
    show_hearing: bool,
    hearing: hearing::Test,
    error: String,
    room: usize,
    folder: Option<PathBuf>,
    looked: Option<Instant>,
    /// Last curve sent to Equalizer APO. The outer value is empty until the first write.
    sent: Option<Option<Curve>>,
    sent_at: Option<Instant>,
    active: Option<Active>,
}
impl Default for Studio {
    fn default() -> Self {
        Self {
            open: false,
            lib: Library::load(),
            ear: Ear::Both,
            band: 5,
            step: 0.5,
            unlocked: false,
            drag: None,
            sliding: None,
            undo: vec![],
            redo: vec![],
            name: String::new(),
            exchange: String::new(),
            base_text: String::new(),
            show_base: false,
            show_hearing: false,
            hearing: Default::default(),
            error: String::new(),
            room: 0,
            folder: None,
            looked: None,
            sent: None,
            sent_at: None,
            active: None,
        }
    }
}

/// A button that repeats while it is held.
fn stepper(ui: &mut egui::Ui, label: &str, hint: &str) -> bool {
    let r = ui
        .add(control_button(label, false).min_size(vec2(44., 38.)))
        .on_hover_text(hint);
    if r.clicked() {
        return true;
    }
    if !r.is_pointer_button_down_on() {
        return false;
    }
    let (now, start) = ui.input(|i| (i.time, i.pointer.press_start_time().unwrap_or(i.time)));
    ui.ctx().request_repaint_after(Duration::from_millis(90));
    let last = ui.data(|d| d.get_temp::<f64>(r.id)).unwrap_or(0.);
    if now - start < 0.42 || now - last < 0.09 {
        return false;
    }
    ui.data_mut(|d| d.insert_temp(r.id, now));
    true
}
/// True from the press to the release, including the frame of the release.
fn pointer_busy(ui: &egui::Ui) -> bool {
    ui.input(|i| i.pointer.any_down() || i.pointer.any_released())
}
pub fn note(ui: &mut egui::Ui, text: &str) {
    ui.label(egui::RichText::new(text).color(DIM).size(13.));
}
pub fn title(ui: &mut egui::Ui, text: &str) {
    ui.add_space(6.);
    ui.label(
        egui::RichText::new(text.to_uppercase())
            .monospace()
            .color(DIM),
    );
}
fn two_places(ui: &mut egui::Ui, value: &mut f64) -> egui::Response {
    ui.add_sized(
        [92., 38.],
        egui::DragValue::new(value)
            .range(-eq::LIMIT..=eq::LIMIT)
            .speed(0.05)
            .max_decimals(2)
            .suffix(" dB")
            .custom_parser(|text| {
                text.trim_end_matches("dB")
                    .trim()
                    .replace(',', ".")
                    .parse()
                    .ok()
            }),
    )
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
        if self.undo.len() >= 100 {
            self.undo.remove(0);
        }
        self.undo
            .push((self.lib.preset.clone(), self.lib.curve.clone()));
        self.redo.clear();
    }
    fn set(&mut self, curve: Curve) {
        if curve.valid() && self.lib.curve != curve {
            self.mark();
            self.lib.curve = curve;
            self.save();
        }
    }
    /// Same as [`Self::set`] for a slider in motion.
    fn slide(&mut self, ui: &egui::Ui, curve: Curve) {
        if !pointer_busy(ui) {
            return self.set(curve);
        }
        if curve.valid() && self.lib.curve != curve {
            if self.sliding.is_none() {
                self.mark();
                self.sliding = Some(ui.ctx().viewport_id());
            }
            self.lib.curve = curve;
        }
    }
    fn settle(&mut self) {
        if self.sliding.take().is_some() | self.drag.take().is_some() {
            self.save();
        }
    }
    /// Changes only the selected side.
    fn edited(&self, change: impl Fn(usize, f64) -> f64) -> Curve {
        let mut c = self.lib.curve.clone();
        for (gains, skip) in [(&mut c.l, Ear::Right), (&mut c.r, Ear::Left)] {
            if self.ear != skip {
                for (i, g) in gains.iter_mut().enumerate() {
                    *g = tidy(change(i, *g));
                }
            }
        }
        c
    }
    fn choose(&mut self, key: &str, curve: Curve) {
        let bands = self.lib.curve.l.len();
        // The originals follow the number of bands in use. A curve made by the user keeps its own.
        let curve = if key.starts_with('f') && !self.lib.custom.contains_key(key) {
            curve.resized(bands)
        } else {
            curve
        };
        let next = match self.ear {
            Ear::Both => curve,
            side => {
                let new = curve.resized(bands);
                let mut c = self.lib.curve.clone();
                if side == Ear::Left {
                    c.l = new.l;
                } else {
                    c.r = new.r;
                }
                c
            }
        };
        self.mark();
        self.lib.preset = key.into();
        self.lib.curve = next;
        self.save();
    }
    fn swap(&mut self, back: bool) {
        let (from, to) = if back {
            (&mut self.undo, &mut self.redo)
        } else {
            (&mut self.redo, &mut self.undo)
        };
        let Some((preset, curve)) = from.pop() else {
            return;
        };
        to.push((self.lib.preset.clone(), self.lib.curve.clone()));
        // A preset deleted meanwhile leaves its curve on the flat one.
        self.lib.preset = if self.lib.original(&preset).is_some() {
            preset
        } else {
            "f0".into()
        };
        self.lib.curve = curve;
        self.save();
    }

    pub fn eq_on(&self) -> bool {
        self.lib.eq_on
    }
    pub fn toggle_eq(&mut self) {
        if !self.lib.eq_on && self.find_output(true).is_none() {
            self.error = t(
                "Instale o Equalizer APO, marque o Mali 2 na instalação e reinicie o Windows.",
                "Install Equalizer APO, tick the Mali 2 during setup and restart Windows.",
            )
            .into();
            return;
        }
        self.lib.eq_on = !self.lib.eq_on;
        self.save();
    }
    fn find_output(&mut self, now: bool) -> Option<&PathBuf> {
        if self.folder.is_none()
            && !cfg!(test)
            && (now
                || self
                    .looked
                    .is_none_or(|at| at.elapsed() > Duration::from_secs(3)))
        {
            self.looked = Some(Instant::now());
            self.folder = eq::folder();
        }
        self.folder.as_ref()
    }
    /// Sends the curve in use to Equalizer APO, at most about seven times a second while dragging.
    pub fn sync(&mut self, ctx: &egui::Context) {
        let ruled = self.active.as_ref().and_then(|a| a.curve.clone());
        let wanted = ruled
            .or_else(|| self.own_curve())
            // The test tones must reach the ear without any EQ.
            .filter(|_| !self.hearing.running());
        if self.sent.as_ref() == Some(&wanted) {
            return;
        }
        let pause = Duration::from_millis(150);
        if self.sent_at.is_some_and(|at| at.elapsed() < pause) {
            ctx.request_repaint_after(pause);
            return;
        }
        let Some(folder) = self.find_output(false).cloned() else {
            return;
        };
        self.sent_at = Some(Instant::now());
        match eq::write(&folder, wanted.as_ref()) {
            Ok(()) => self.sent = Some(wanted),
            Err(error) => {
                self.error = format!("Equalizer APO: {error}");
                self.lib.eq_on = false;
                // Do not repeat the same refused write on every frame.
                self.sent = Some(wanted);
            }
        }
    }
    fn own_curve(&self) -> Option<Curve> {
        self.lib.eq_on.then(|| self.lib.curve.clone())
    }
    /// Leaves only the user's own EQ working after the app closes. A rule ends with the app.
    pub fn finish(&mut self) {
        self.leave_editor();
        self.active = None;
        let own = self.own_curve();
        if self.sent.as_ref() == Some(&own) {
            return;
        }
        if let Some(folder) = self.find_output(true) {
            let _ = eq::write(folder, own.as_ref());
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
                .with_inner_size([1100., 640.])
                .with_min_inner_size([390., 430.]),
            |c, _| {
                if c.input(|i| i.viewport().close_requested()) {
                    self.open = false;
                }
                egui::CentralPanel::default()
                    .frame(
                        egui::Frame::none()
                            .fill(C::from_rgb(16, 14, 12))
                            .inner_margin(20.),
                    )
                    .show(c, |ui| {
                        let height = (ui.available_height() - 150.).max(200.);
                        egui::ScrollArea::vertical().show(ui, |ui| self.stage(ui, height));
                    });
            },
        );
    }

    fn graph(&mut self, ui: &mut egui::Ui, height: f32) {
        let viewport = ui.ctx().viewport_id();
        let (rect, r) = ui.allocate_exact_size(
            vec2(ui.available_width(), height),
            egui::Sense::click_and_drag(),
        );
        let p = ui.painter_at(rect);
        p.rect_filled(rect, 15., C::from_rgb(22, 21, 18));
        let curve = &self.lib.curve;
        let hz = centres(curve.l.len()).unwrap_or(&[]);
        let last = hz.len() - 1;
        let (gains, other) = if self.ear == Ear::Right {
            (&curve.r, &curve.l)
        } else {
            (&curve.l, &curve.r)
        };
        let base: Vec<f64> = hz
            .iter()
            .map(|&f| {
                self.lib
                    .base
                    .as_ref()
                    .map_or(0., |b| interpolate(&eq::HZ_31, b, f))
            })
            .collect();
        let left = rect.left() + 38.;
        let step = (rect.width() - 63.) / last as f32;
        let mid = rect.top() + (rect.height() - 18.) / 2.;
        let unit = (rect.height() - 52.) / 24.;
        let x = |i: usize| left + i as f32 * step;
        let y = |v: f64| mid - v.clamp(-12., 12.) as f32 * unit;
        for v in [-12, -6, 0, 6, 12] {
            let h = y(f64::from(v));
            p.line_segment(
                [pos2(left, h), pos2(x(last), h)],
                Stroke::new(1_f32, C::from_gray(if v == 0 { 85 } else { 48 })),
            );
            p.text(
                pos2(left - 9., h),
                Align2::RIGHT_CENTER,
                v.to_string(),
                FontId::monospace(11.),
                DIM,
            );
        }
        p.line_segment(
            [pos2(x(self.band), y(12.)), pos2(x(self.band), y(-12.))],
            Stroke::new(1_f32, C::from_rgb(74, 68, 51)),
        );
        let line = |values: &[f64]| -> Vec<egui::Pos2> {
            values
                .iter()
                .enumerate()
                .map(|(i, v)| pos2(x(i), y(*v)))
                .collect()
        };
        let sum =
            |values: &[f64]| -> Vec<f64> { values.iter().zip(&base).map(|(a, b)| a + b).collect() };
        p.extend(egui::Shape::dashed_line(
            &line(&base),
            Stroke::new(2_f32, DIM),
            6.,
            4.,
        ));
        if self.ear != Ear::Both {
            p.add(egui::Shape::line(
                line(&sum(other)),
                Stroke::new(2_f32, C::from_rgb(111, 104, 79)),
            ));
        }
        let points = line(&sum(gains));
        p.add(egui::Shape::line(points.clone(), Stroke::new(2_f32, GOLD)));
        let every = (34. / step).ceil().max(1.) as usize;
        for (i, at) in points.iter().enumerate() {
            let chosen = i == self.band;
            p.circle_filled(
                *at,
                if chosen {
                    6.
                } else if last > 20 {
                    3.
                } else {
                    4.
                },
                if chosen { C::WHITE } else { GOLD },
            );
            if i % every == 0 {
                p.text(
                    pos2(x(i), rect.bottom() - 13.),
                    Align2::CENTER_CENTER,
                    hz_label(hz[i]),
                    FontId::monospace(11.),
                    if chosen { GOLD } else { DIM },
                );
            }
        }
        let Some(pos) = r.interact_pointer_pos() else {
            if self.drag.is_some_and(|(window, _)| window == viewport) {
                self.settle();
            }
            return;
        };
        let nearest = ((pos.x - left) / step).round().clamp(0., last as f32) as usize;
        // Locked: a click only selects the frequency.
        if !self.unlocked {
            self.band = nearest;
            return;
        }
        if self.drag.is_none() {
            self.mark();
            self.drag = Some((viewport, nearest));
        }
        let band = self.drag.map_or(nearest, |(_, band)| band);
        self.band = band;
        let value = (f64::from((mid - pos.y) / unit) - base[band]).clamp(-12., 12.);
        let value = (value * 10.).round() / 10.;
        self.lib.curve = self.edited(|i, g| if i == band { value } else { g });
    }

    /// Chart plus the band controls.
    fn stage(&mut self, ui: &mut egui::Ui, height: f32) {
        if self.sliding == Some(ui.ctx().viewport_id()) && !pointer_busy(ui) {
            self.settle();
        }
        ui.checkbox(
            &mut self.unlocked,
            t("Desenhar com o mouse", "Draw with the mouse"),
        );
        self.band = self.band.min(self.lib.curve.l.len() - 1);
        self.graph(ui, height);
        let hz = centres(self.lib.curve.l.len()).unwrap_or(&[]);
        let band = self.band;
        let step = self.step;
        ui.horizontal_wrapped(|ui| {
            if stepper(ui, "‹", t("Frequência anterior", "Previous frequency")) {
                self.band = band.saturating_sub(1);
            }
            egui::ComboBox::from_id_salt("freq")
                .width(104.)
                .selected_text(format!("{} Hz", hz_label(hz[band])))
                .show_ui(ui, |ui| {
                    for (i, f) in hz.iter().enumerate() {
                        ui.selectable_value(&mut self.band, i, format!("{} Hz", hz_label(*f)));
                    }
                });
            if stepper(ui, "›", t("Próxima frequência", "Next frequency")) {
                self.band = (band + 1).min(hz.len() - 1);
            }
            ui.add_space(10.);
            let gains = if self.ear == Ear::Right {
                &self.lib.curve.r
            } else {
                &self.lib.curve.l
            };
            let mut value = gains[band];
            if stepper(ui, "−", t("Menos dB", "Less dB")) {
                self.set(self.edited(|i, g| if i == band { g - step } else { g }));
            }
            let typed = two_places(ui, &mut value).changed();
            if stepper(ui, "+", t("Mais dB", "More dB")) {
                self.set(self.edited(|i, g| if i == band { g + step } else { g }));
            }
            ui.spacing_mut().slider_width = 200.;
            let slid = ui
                .add(
                    egui::Slider::new(&mut value, -12.0..=12.0)
                        .show_value(false)
                        .step_by(0.1)
                        .trailing_fill(true),
                )
                .changed();
            if typed || slid {
                self.slide(ui, self.edited(|i, g| if i == band { value } else { g }));
            }
        });
        ui.horizontal_wrapped(|ui| {
            egui::ComboBox::from_id_salt("step")
                .width(118.)
                .selected_text(format!("{} {step} dB", t("Passo", "Step")))
                .show_ui(ui, |ui| {
                    for v in [0.01, 0.1, 0.5, 1.] {
                        ui.selectable_value(&mut self.step, v, format!("{v} dB"));
                    }
                });
            if stepper(
                ui,
                t("Tudo −", "All −"),
                t("Baixar todas as bandas", "Lower every band"),
            ) {
                self.set(self.edited(|_, g| g - step));
            }
            if stepper(
                ui,
                t("Tudo +", "All +"),
                t("Subir todas as bandas", "Raise every band"),
            ) {
                self.set(self.edited(|_, g| g + step));
            }
            for (name, back) in [(t("Desfazer", "Undo"), true), (t("Refazer", "Redo"), false)] {
                let ready = if back {
                    !self.undo.is_empty()
                } else {
                    !self.redo.is_empty()
                };
                if ui.add_enabled(ready, control_button(name, false)).clicked() {
                    self.swap(back);
                }
            }
        });
    }

    pub fn editor(&mut self, ui: &mut egui::Ui) {
        title(ui, t("Equalizador musical", "Music EQ"));
        let on = self.lib.eq_on;
        let label = if on {
            t("Desligar EQ", "Turn EQ off")
        } else {
            t("Ligar EQ", "Turn EQ on")
        };
        let power = egui::Button::new(egui::RichText::new(label).size(17.).strong().color(if on {
            C::from_rgb(16, 14, 12)
        } else {
            GOLD
        }))
        .fill(if on { GOLD } else { C::from_rgb(27, 25, 19) })
        .stroke(Stroke::new(1_f32, GOLD))
        .rounding(17.);
        if ui.add_sized([ui.available_width(), 50.], power).clicked() {
            self.toggle_eq();
        }
        if self.find_output(false).is_none() {
            ui.horizontal_wrapped(|ui| {
                note(ui, t("O EQ do Windows usa o Equalizer APO, um programa gratuito. Na instalação, marque o Mali 2 e reinicie o Windows.", "The Windows EQ uses Equalizer APO, a free program. During setup, tick the Mali 2, then restart Windows."));
                if pill_button(ui, t("Abrir site oficial", "Open official site"), false).clicked() {
                    if let Err(error) = open::that(eq::SITE) {
                        self.error = error.to_string();
                    }
                }
            });
        } else if on {
            note(
                ui,
                t(
                    "Ligado só no Mali 2. Continua valendo com o app fechado.",
                    "On for the Mali 2 only. It stays on when the app is closed.",
                ),
            );
        }
        ui.horizontal_wrapped(|ui| {
            for i in 0..eq::FACTORY.len() {
                let key = format!("f{i}");
                let own = self.lib.custom.contains_key(&key);
                let label = format!("{}{}", factory_name(i), if own { " *" } else { "" });
                if pill_button(ui, &label, self.lib.preset == key).clicked() {
                    if let Some(curve) = self.lib.preset_curve(&key) {
                        self.choose(&key, curve);
                    }
                }
            }
        });
        ui.horizontal_wrapped(|ui| {
            for bands in [10, 15, 31] {
                let label = format!("{bands} {}", t("bandas", "bands"));
                if pill_button(ui, &label, self.lib.curve.l.len() == bands).clicked() {
                    self.set(self.lib.curve.resized(bands));
                }
            }
            ui.add_space(12.);
            for (ear, name) in [
                (Ear::Both, t("Dois lados", "Both sides")),
                (Ear::Left, t("Esquerdo", "Left")),
                (Ear::Right, t("Direito", "Right")),
            ] {
                if pill_button(ui, name, self.ear == ear).clicked() {
                    self.ear = ear;
                }
            }
            if pill_button(ui, t("Ampliar", "Enlarge"), false).clicked() {
                self.open = true;
            }
        });
        self.stage(ui, 239.);
        let key = self.lib.preset.clone();
        let name = Library::preset_name(&key).to_string();
        ui.horizontal_wrapped(|ui| {
            let changed = self.lib.preset_curve(&key).as_ref() != Some(&self.lib.curve);
            let label = format!("{} {name}", t("Gravar em", "Save to"));
            if ui
                .add_enabled(changed, control_button(&label, false))
                .clicked()
            {
                let curve = self.lib.curve.clone();
                match key.strip_prefix("s:") {
                    Some(own) => self.lib.saved.insert(own.into(), curve),
                    None => self.lib.custom.insert(key.clone(), curve),
                };
                self.save();
            }
            let label = if key.starts_with('f') {
                format!("{} {name}", t("Padrão de", "Original"))
            } else {
                t("Voltar ao salvo", "Back to saved").into()
            };
            if pill_button(ui, &label, false).clicked() {
                self.lib.custom.remove(&key);
                if let Some(curve) = self.lib.original(&key) {
                    self.choose(&key, curve);
                }
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.label(t("Balanço", "Balance"));
            let mut balance = self.lib.curve.bal;
            if stepper(
                ui,
                t("E", "L"),
                t("Mais para a esquerda", "More to the left"),
            ) {
                balance -= 0.5;
            }
            ui.spacing_mut().slider_width = 180.;
            ui.add(
                egui::Slider::new(&mut balance, -12.0..=12.0)
                    .show_value(false)
                    .step_by(0.5),
            );
            if stepper(
                ui,
                t("D", "R"),
                t("Mais para a direita", "More to the right"),
            ) {
                balance += 0.5;
            }
            ui.label(if balance == 0. {
                t("Centro", "Centre").into()
            } else {
                let side = if balance > 0. {
                    t("D", "R")
                } else {
                    t("E", "L")
                };
                format!("{side} +{} dB", balance.abs())
            });
            if balance != self.lib.curve.bal {
                self.slide(
                    ui,
                    Curve {
                        bal: tidy(balance),
                        ..self.lib.curve.clone()
                    },
                );
            }
        });
        note(
            ui,
            t(
                "Tracejado: som original do Mali 2. Amarelo: como fica com a sua curva.",
                "Dashed: original Mali 2 sound. Gold: the result with your curve.",
            ),
        );

        title(ui, t("Meus perfis de EQ", "My EQ profiles"));
        ui.horizontal_wrapped(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.name)
                    .desired_width(180.)
                    .hint_text(t("Nome do perfil", "Profile name"))
                    .char_limit(32),
            );
            let key = self.name.trim().to_string();
            let room = self.lib.saved.contains_key(&key) || self.lib.saved.len() < 32;
            if ui
                .add_enabled(
                    !key.is_empty() && room,
                    control_button(t("Salvar como novo", "Save as new"), true),
                )
                .clicked()
            {
                self.lib.saved.insert(key.clone(), self.lib.curve.clone());
                self.lib.preset = format!("s:{key}");
                self.name.clear();
                self.save();
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut self.exchange)
                    .desired_width(180.)
                    .hint_text(t("Curva em JSON", "Curve as JSON"))
                    .char_limit(2048),
            );
            if pill_button(ui, t("Exportar", "Export"), false).clicked() {
                self.exchange = self.lib.curve.json();
                ui.ctx().copy_text(self.exchange.clone());
            }
            if pill_button(ui, t("Importar", "Import"), false).clicked() {
                match Curve::parse(&self.exchange) {
                    Some(curve) => self.set(curve),
                    None => self.error = t(
                        "Use 10, 15 ou 31 ganhos de −12 a +12, ou uma curva exportada pelo app.",
                        "Use 10, 15 or 31 gains from −12 to +12, or a curve exported by the app.",
                    )
                    .into(),
                }
            }
        });
        for name in self.lib.saved.keys().cloned().collect::<Vec<_>>() {
            let key = format!("s:{name}");
            ui.horizontal(|ui| {
                if pill_button(ui, &name, self.lib.preset == key).clicked() {
                    self.choose(&key, self.lib.saved[&name].clone());
                }
                if pill_button(ui, t("Excluir", "Delete"), false).clicked() {
                    self.lib.saved.remove(&name);
                    if self.lib.preset == key {
                        self.lib.preset = "f0".into();
                    }
                    for rule in &mut self.lib.rules {
                        if rule.eq.as_ref() == Some(&key) {
                            rule.eq = None;
                        }
                    }
                    self.save();
                }
            });
        }
        ui.horizontal_wrapped(|ui| {
            if pill_button(
                ui,
                t("Criar curva pelo ouvido", "Create a curve by ear"),
                self.show_hearing,
            )
            .clicked()
            {
                self.show_hearing = !self.show_hearing;
                self.hearing.stop();
            }
            if pill_button(
                ui,
                t("Curva medida do Mali 2", "Measured Mali 2 curve"),
                self.show_base,
            )
            .clicked()
            {
                self.show_base = !self.show_base;
            }
        });
        if self.show_hearing {
            if let Some(curve) = self.hearing.show(ui, self.lib.curve.l.len()) {
                self.set(curve);
            }
        }
        if self.show_base {
            self.measured(ui);
        }
        if !self.error.is_empty() {
            ui.colored_label(GOLD, &self.error);
        }
    }

    fn measured(&mut self, ui: &mut egui::Ui) {
        note(ui, t("Ainda não há medição publicada do Mali 2, então a base é o som original em 0 dB. Quando tiver a medição da Kuba, cole aqui: uma linha por ponto, frequência e dB.", "No Mali 2 measurement has been published, so the base is the original sound at 0 dB. When you have the Kuba measurement, paste it here: one point per line, frequency and dB."));
        ui.add(
            egui::TextEdit::multiline(&mut self.base_text)
                .desired_rows(4)
                .hint_text("20 3.1\n1000 0\n20000 -8"),
        );
        ui.horizontal_wrapped(|ui| {
            if pill_button(ui, t("Usar como base", "Use as base"), false).clicked() {
                match parse_measurement(&self.base_text) {
                    Some(base) => {
                        self.lib.base = Some(base);
                        self.save();
                    }
                    None => {
                        self.error = t(
                            "Cole pelo menos 10 pontos, de 100 Hz ou menos até 8 kHz ou mais.",
                            "Paste at least 10 points, from 100 Hz or lower to 8 kHz or higher.",
                        )
                        .into()
                    }
                }
            }
            if pill_button(ui, t("Voltar a 0 dB", "Back to 0 dB"), false).clicked() {
                self.lib.base = None;
                self.save();
            }
        });
    }

    pub fn leave_editor(&mut self) {
        self.hearing.stop();
        self.settle();
    }

    pub fn next_mode(&self, view: &View) -> Mode {
        self.lib.next_mode(view.mode)
    }
    pub fn cycle(&self) -> &[Mode] {
        &self.lib.cycle
    }
    /// Modes in the order the user clicks them. The tray menu and the shortcut use the same list.
    pub fn mode_cycle(&mut self, ui: &mut egui::Ui, view: &View) -> Option<Mode> {
        let mut requested = None;
        note(
            ui,
            t(
                "Sequência: clique para tirar ou pôr no fim da fila.",
                "Cycle: click to remove or to add at the end.",
            ),
        );
        ui.horizontal_wrapped(|ui| {
            for mode in MODES {
                let at = self.lib.cycle.iter().position(|m| *m == mode);
                let label = match at {
                    Some(i) => format!("{}. {}", i + 1, mode_name(mode)),
                    None => mode_name(mode).into(),
                };
                let last_two = at.is_some() && self.lib.cycle.len() == 2;
                let button = pill_button(ui, &label, at.is_some());
                if last_two {
                    button.on_hover_text(t(
                        "Deixe pelo menos dois modos.",
                        "Keep at least two modes.",
                    ));
                } else if button.clicked() {
                    match at {
                        Some(i) => {
                            self.lib.cycle.remove(i);
                        }
                        None => self.lib.cycle.push(mode),
                    }
                    self.save();
                }
            }
            ui.add_space(12.);
            let next = self.next_mode(view);
            let label = format!("{} {}", t("Ir para", "Go to"), mode_name(next));
            if ui
                .add_enabled(view.connected && !view.busy, control_button(&label, false))
                .clicked()
            {
                requested = Some(next);
            }
        });
        requested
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

    pub fn has_room(&self, room: usize) -> bool {
        self.lib.rooms.get(room).is_some_and(Option::is_some)
    }
    /// Uses a saved profile: the EQ here and the rest on the earbuds.
    pub fn use_room(&mut self, room: usize) -> Option<Command> {
        let saved = self.lib.rooms.get(room)?.clone()?;
        if let Some(curve) = saved.eq {
            self.set(curve);
            if !self.lib.eq_on && self.find_output(true).is_some() {
                self.toggle_eq();
            }
        }
        Some(Command::Room(saved.mode, saved.gains, false))
    }

    pub fn profiles(
        &mut self,
        ui: &mut egui::Ui,
        view: &View,
        playing: Option<&str>,
        draft: &mut [Option<String>; 2],
    ) -> Option<Command> {
        let ready = view.connected && !view.busy;
        let mut request = None;
        title(ui, t("Perfis", "Profiles"));
        ui.horizontal_wrapped(|ui| {
            for i in 0..4 {
                if pill_button(ui, room_name(i), self.room == i).clicked() {
                    self.room = i;
                }
            }
        });
        let room = self.room;
        let side = |p: Pair| {
            if p[0] == p[1] {
                format!("{} dB", gain_text(p[0]))
            } else {
                format!("{} | {} dB", gain_text(p[0]), gain_text(p[1]))
            }
        };
        note(
            ui,
            &match &self.lib.rooms[room] {
                Some(r) => format!(
                    "{}, ANC {}, {} {}, {}",
                    r.mode.map_or(t("Modo atual", "Current mode"), mode_name),
                    side(r.gains[0]),
                    t("Transp.", "Transp."),
                    side(r.gains[1]),
                    r.eq.as_ref()
                        .map_or(t("EQ desligado", "EQ off").into(), |c| format!(
                            "EQ {} {}",
                            c.l.len(),
                            t("bandas", "bands")
                        ))
                ),
                None => t(
                    "Perfil vazio. Ajuste o fone e guarde.",
                    "Empty profile. Adjust the earbuds and save.",
                )
                .into(),
            },
        );
        ui.horizontal_wrapped(|ui| {
            let now = view.sides[0]
                .zip(view.sides[1])
                .map(|(a, b)| [a, b])
                .filter(sides_ok);
            if ui
                .add_enabled(
                    ready && now.is_some(),
                    control_button(t("Guardar o que está ligado", "Save what is active"), false),
                )
                .clicked()
            {
                self.lib.rooms[room] = now.map(|gains| Room {
                    mode: view.mode,
                    gains,
                    eq: self.lib.eq_on.then(|| self.lib.curve.clone()),
                });
                self.save();
            }
            if ui
                .add_enabled(
                    ready && self.has_room(room),
                    control_button(t("Usar", "Use"), true),
                )
                .clicked()
            {
                request = self.use_room(room);
            }
        });
        title(ui, t("Histórico de ganhos", "Gain history"));
        note(
            ui,
            t(
                "ANC e transparência. Escolha para preparar e use Aplicar ganho para enviar.",
                "ANC and transparency. Choose one to stage it, then use Apply gain to send.",
            ),
        );
        ui.horizontal_wrapped(|ui| {
            for (i, p) in self.lib.history.iter().enumerate() {
                let label = format!("#{}  {} / {}", i + 1, gain_text(p[0]), gain_text(p[1]));
                if ui
                    .add_enabled(ready, control_button(&label, false))
                    .clicked()
                {
                    *draft = p.map(|x| Some(gain_text(x)));
                }
            }
        });
        self.rules(ui, playing);
        if !self.error.is_empty() {
            ui.colored_label(GOLD, &self.error);
        }
        request
    }

    fn rules(&mut self, ui: &mut egui::Ui, playing: Option<&str>) {
        title(ui, t("Perfil automático", "Automatic profile"));
        note(ui, t("Quando o aplicativo tocar, o app troca o perfil de ganhos, o EQ ou os dois. Quando parar, volta ao que estava.", "When the app plays, the gain profile, the EQ, or both change. When it stops, the previous setup returns."));
        let presets = self.lib.presets();
        let before = self.lib.rules.clone();
        let mut remove = None;
        for (i, rule) in self.lib.rules.iter_mut().enumerate() {
            ui.horizontal_wrapped(|ui| {
                ui.strong(app_name(&rule.app)).on_hover_text(&rule.app);
                let keep = t("Ganhos: não trocar", "Gains: keep");
                egui::ComboBox::from_id_salt(("rule-room", i))
                    .selected_text(rule.room.map_or(keep, room_name))
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut rule.room, None, keep);
                        for r in 0..4 {
                            ui.selectable_value(&mut rule.room, Some(r), room_name(r));
                        }
                    });
                let keep = t("EQ: não trocar", "EQ: keep");
                egui::ComboBox::from_id_salt(("rule-eq", i))
                    .selected_text(
                        rule.eq
                            .as_deref()
                            .map_or(keep.into(), |k| format!("EQ {}", Library::preset_name(k))),
                    )
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut rule.eq, None, keep);
                        for key in &presets {
                            let name = format!("EQ {}", Library::preset_name(key));
                            ui.selectable_value(&mut rule.eq, Some(key.clone()), name);
                        }
                    });
                if pill_button(ui, t("Tirar", "Remove"), false).clicked() {
                    remove = Some(i);
                }
            });
        }
        if let Some(i) = remove {
            self.lib.rules.remove(i);
        }
        match playing {
            Some(app) if self.lib.rules.iter().all(|r| r.app != app) => {
                let label = format!("{} {}", t("Adicionar", "Add"), app_name(app));
                if ui
                    .add_enabled(self.lib.rules.len() < 20, control_button(&label, true))
                    .clicked()
                {
                    self.lib.rules.push(Rule {
                        app: app.into(),
                        room: None,
                        eq: None,
                    });
                }
            }
            Some(_) => {}
            None => note(
                ui,
                t(
                    "Dê play no aplicativo que você quer usar. Ele aparece aqui para adicionar.",
                    "Press play in the app you want to use. It appears here to be added.",
                ),
            ),
        }
        if before != self.lib.rules {
            self.save();
        }
    }

    /// The user changed something by hand, so the rule no longer puts the old gains back.
    pub fn manual_change(&mut self) {
        if let Some(active) = &mut self.active {
            active.before = None;
        }
    }
    /// Starts or ends a rule when the app that is playing changes.
    pub fn automatic(&mut self, playing: Option<&str>, view: &View) -> Option<Command> {
        if view.busy {
            return None;
        }
        let rule = playing.and_then(|app| self.lib.rules.iter().find(|r| r.app == app).cloned());
        if let Some(active) = &mut self.active {
            if let Some(rule) = rule.as_ref().filter(|r| r.app == active.rule.app) {
                active.silent_since = None;
                active.curve = rule.eq.as_deref().and_then(|k| self.lib.preset_curve(k));
                if rule.room == active.rule.room || !view.connected {
                    return None;
                }
                // The user chose other gains for this app while it plays.
                active.rule = rule.clone();
                let room = rule.room.and_then(|i| self.lib.rooms[i].clone());
                let Some(room) = room else {
                    let (mode, gains) = active.before.take()?;
                    return Some(Command::Room(mode, gains, true));
                };
                if active.before.is_none() {
                    active.before = view.sides[0]
                        .zip(view.sides[1])
                        .map(|(anc, trans)| (view.mode, [anc, trans]));
                }
                return Some(Command::Room(room.mode, room.gains, true));
            }
            // Players stop for a moment between two tracks.
            if playing.is_none()
                && active
                    .silent_since
                    .get_or_insert_with(Instant::now)
                    .elapsed()
                    < Duration::from_secs(3)
            {
                return None;
            }
            let (mode, gains) = self.active.take()?.before.filter(|_| view.connected)?;
            return Some(Command::Room(mode, gains, true));
        }
        let rule = rule?;
        let room = rule.room.and_then(|i| self.lib.rooms[i].clone());
        let curve = rule.eq.as_deref().and_then(|k| self.lib.preset_curve(k));
        if room.is_none() && curve.is_none() {
            return None;
        }
        let before = match &room {
            Some(_) if !view.connected => return None,
            Some(_) => Some((view.mode, [view.sides[0]?, view.sides[1]?])),
            None => None,
        };
        self.active = Some(Active {
            rule,
            before,
            curve,
            silent_since: None,
        });
        room.map(|r| Command::Room(r.mode, r.gains, true))
    }

    pub fn shortcuts(&self) -> bool {
        self.lib.shortcuts
    }
    pub fn close_to_tray(&self) -> bool {
        self.lib.close_to_tray
    }
    pub fn tray_options(&mut self, ui: &mut egui::Ui) {
        title(ui, t("Bandeja e atalhos", "Tray and shortcuts"));
        note(
            ui,
            t(
                "Clique no ícone Kuba perto do relógio para trocar modo, perfil e EQ.",
                "Click the Kuba icon near the clock to change mode, profile and EQ.",
            ),
        );
        let mut changed = ui
            .checkbox(
                &mut self.lib.close_to_tray,
                t(
                    "Continuar na bandeja ao fechar a janela",
                    "Keep running in the tray when the window closes",
                ),
            )
            .changed();
        changed |= ui
            .checkbox(
                &mut self.lib.shortcuts,
                t(
                    "Ctrl+Alt+M troca o modo. Ctrl+Alt+E liga ou desliga o EQ.",
                    "Ctrl+Alt+M changes the mode. Ctrl+Alt+E turns the EQ on or off.",
                ),
            )
            .changed();
        if changed {
            self.save();
        }
    }
    /// Setup shared in a report: only the curve, when it is not flat.
    pub fn shared_curve(&self) -> Option<String> {
        let c = &self.lib.curve;
        c.l.iter().chain(&c.r).any(|g| *g != 0.).then(|| c.json())
    }
}

/// One point per line, frequency and dB. The result is relative to 1 kHz.
fn parse_measurement(text: &str) -> Option<Vec<f64>> {
    let mut points: Vec<(f64, f64)> = text
        .lines()
        .filter_map(|line| {
            let mut parts = line
                .split(|c: char| c.is_whitespace() || c == ';' || c == ',')
                .filter(|p| !p.is_empty())
                .map(|p| p.parse::<f64>().ok());
            Some((parts.next()??, parts.next()??))
        })
        .filter(|(hz, db)| (10.0..=24000.).contains(hz) && db.is_finite())
        .collect();
    points.sort_by(|a, b| a.0.total_cmp(&b.0));
    points.dedup_by(|a, b| a.0 == b.0);
    if points.len() < 10 || points[0].0 > 100. || points[points.len() - 1].0 < 8000. {
        return None;
    }
    let (hz, db): (Vec<_>, Vec<_>) = points.into_iter().unzip();
    let zero = interpolate(&hz, &db, 1000.);
    Some(
        eq::HZ_31
            .iter()
            .map(|&f| ((interpolate(&hz, &db, f) - zero) * 100.).round() / 100.)
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use Mode::*;

    fn studio() -> Studio {
        Studio {
            lib: Library::default(),
            ..Studio::default()
        }
    }
    fn view() -> View {
        View {
            connected: true,
            mode: Some(Normal),
            gains: [Some(-18.), Some(-6.)],
            sides: [Some([-18.; 2]), Some([-6.; 2])],
            ..View::default()
        }
    }

    #[test]
    fn cycle_follows_the_chosen_order() {
        let lib = Library {
            cycle: vec![Anc, Transparency, Normal],
            ..Default::default()
        };
        assert_eq!(lib.next_mode(None), Anc);
        assert_eq!(lib.next_mode(Some(Anc)), Transparency);
        assert_eq!(lib.next_mode(Some(Normal)), Anc);
        let two = Library {
            cycle: vec![Normal, Anc],
            ..Default::default()
        };
        assert_eq!(two.next_mode(Some(Transparency)), Normal);
    }

    #[test]
    fn first_library_is_converted() {
        let old = r#"{"slots":[[5,4,3,1,0,0,0,0,0,0],[1,1,1,1,1,1,1,1,1,1]],
            "saved":{"Meu":[2,0,0,0,0,0,0,0,0,0]},"rooms":[[-19.5,-1.0],null,null,null],
            "history":[[-18.0,-6.0]],"skip_in_cycle":"transparency"}"#;
        let lib = Library::from(serde_json::from_str::<FirstLibrary>(old).unwrap());
        assert!(lib.check());
        assert_eq!(lib.curve.l[0], 5.);
        assert_eq!(lib.saved.len(), 2);
        assert_eq!(lib.rooms[0].as_ref().unwrap().gains, [[-19.5; 2], [-1.; 2]]);
        assert_eq!(lib.cycle, [Normal, Anc]);
        let copy: Library = serde_json::from_str(&serde_json::to_string(&lib).unwrap()).unwrap();
        assert!(copy.check());
        assert_eq!(copy.rooms, lib.rooms);
    }

    #[test]
    fn damaged_library_is_refused() {
        let bad = |change: fn(&mut Library)| {
            let mut lib = Library::default();
            change(&mut lib);
            !lib.check()
        };
        assert!(Library::default().check());
        assert!(bad(|l| l.history.push([-31., 0.])));
        assert!(bad(|l| l.cycle.truncate(1)));
        assert!(bad(|l| l.preset = "s:sumiu".into()));
        assert!(bad(|l| l.curve.l[0] = f64::NAN));
        assert!(bad(|l| l.rooms[1] = Some(Room {
            mode: None,
            gains: [[-10.; 2], [1.; 2]],
            eq: None
        })));
    }

    #[test]
    fn presets_can_be_rewritten_undone_and_reset() {
        let mut s = studio();
        s.choose("f1", s.lib.preset_curve("f1").unwrap());
        s.ear = Ear::Left;
        s.set(s.edited(|i, g| if i == 0 { g + 0.25 } else { g }));
        assert_eq!((s.lib.curve.l[0], s.lib.curve.r[0]), (5.25, 5.));
        s.lib.custom.insert("f1".into(), s.lib.curve.clone());
        assert_eq!(s.lib.preset_curve("f1").unwrap().l[0], 5.25);
        s.lib.custom.remove("f1");
        s.ear = Ear::Both;
        s.choose("f1", s.lib.original("f1").unwrap());
        assert_eq!(s.lib.curve, Curve::factory(1, 10));
        s.swap(true);
        assert_eq!(s.lib.curve.l[0], 5.25);
        s.swap(false);
        assert_eq!(s.lib.curve.l[0], 5.);
    }

    #[test]
    fn rule_applies_and_puts_everything_back() {
        let mut s = studio();
        let gains = [[-20., -21.], [-3.; 2]];
        s.lib.rooms[2] = Some(Room {
            mode: Some(Anc),
            gains,
            eq: None,
        });
        s.lib.rules.push(Rule {
            app: "Spotify.exe".into(),
            room: Some(2),
            eq: Some("f1".into()),
        });
        let v = view();
        assert!(s.automatic(Some("outro.exe"), &v).is_none());
        assert!(
            matches!(s.automatic(Some("Spotify.exe"), &v), Some(Command::Room(Some(Anc), g, true)) if g == gains)
        );
        assert_eq!(
            s.active.as_ref().unwrap().curve,
            Some(Curve::factory(1, 10))
        );
        assert!(s.automatic(Some("Spotify.exe"), &v).is_none());
        assert!(s.automatic(None, &v).is_none(), "short pause");
        assert!(
            matches!(s.automatic(Some("outro.exe"), &v), Some(Command::Room(Some(Normal), g, true)) if g == [[-18.; 2], [-6.; 2]])
        );
        // A change made by hand is kept.
        assert!(s.automatic(Some("Spotify.exe"), &v).is_some());
        s.manual_change();
        assert!(s.automatic(Some("outro.exe"), &v).is_none());
        assert!(s.active.is_none());
    }

    #[test]
    fn rule_edited_while_it_plays_takes_effect() {
        let mut s = studio();
        let room = |gain: f64| {
            Some(Room {
                mode: None,
                gains: [[gain; 2], [-3.; 2]],
                eq: None,
            })
        };
        s.lib.rooms = [room(-20.), room(-10.), None, None];
        let v = view();
        let app = "Spotify.exe";
        s.lib.rules.push(Rule {
            app: app.into(),
            room: Some(0),
            eq: None,
        });
        assert!(s.automatic(Some(app), &v).is_some());
        s.lib.rules[0].eq = Some("f1".into());
        assert!(s.automatic(Some(app), &v).is_none());
        let curve = |s: &Studio| s.active.as_ref().unwrap().curve.clone();
        assert_eq!(curve(&s), Some(Curve::factory(1, 10)));
        s.lib.rules[0].room = Some(1);
        assert!(
            matches!(s.automatic(Some(app), &v), Some(Command::Room(None, g, true)) if g[0] == [-10.; 2])
        );
        s.lib.rules[0].room = None;
        assert!(
            matches!(s.automatic(Some(app), &v), Some(Command::Room(Some(Normal), g, true)) if g[0] == [-18.; 2])
        );
        assert!(s.automatic(Some(app), &v).is_none());
    }

    #[test]
    fn closing_leaves_only_the_users_own_eq() {
        let dir = tempfile::tempdir().unwrap();
        let ctx = egui::Context::default();
        let read = || fs::read_to_string(dir.path().join("kuba_mali2.txt")).unwrap();
        let mut s = studio();
        s.folder = Some(dir.path().into());
        s.lib.rules.push(Rule {
            app: "a.exe".into(),
            room: None,
            eq: Some("f1".into()),
        });
        assert!(s.automatic(Some("a.exe"), &view()).is_none());
        s.sync(&ctx);
        assert!(read().contains("GraphicEQ"));
        s.finish();
        assert!(!read().contains("GraphicEQ"));
        // A file left by an app that ended abruptly is corrected on the next start.
        eq::write(dir.path(), Some(&Curve::factory(1, 10))).unwrap();
        let mut s = studio();
        s.folder = Some(dir.path().into());
        s.sync(&ctx);
        assert!(!read().contains("GraphicEQ"));
    }

    #[test]
    fn measurement_is_relative_to_one_kilohertz() {
        let text: String = (0..11)
            .map(|i| format!("{}; {}\n", 20 * (1 << i), i))
            .collect();
        let base = parse_measurement(&text).unwrap();
        assert_eq!((base.len(), base[17]), (31, 0.));
        assert!(base[0] < 0. && base[30] > 0.);
        assert!(parse_measurement("20 1\n1000 0").is_none());
    }

    #[test]
    fn app_names_are_readable() {
        assert_eq!(app_name("Spotify.exe"), "Spotify");
        assert_eq!(
            app_name("SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify"),
            "Spotify"
        );
    }

    #[test]
    fn screens_render_offline() {
        let ctx = egui::Context::default();
        let mut s = studio();
        s.show_base = true;
        s.show_hearing = true;
        s.ear = Ear::Right;
        for bands in [10, 15, 31] {
            s.set(s.lib.curve.resized(bands));
            let output = ctx.run(Default::default(), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    s.editor(ui);
                    s.profiles(ui, &view(), Some("a.exe"), &mut [None, None]);
                });
            });
            assert!(output.shapes.len() > 60);
        }
    }
}
