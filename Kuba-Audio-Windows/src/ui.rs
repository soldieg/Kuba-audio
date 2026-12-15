//! Native immediate-mode rendering. Each shape is an independent native GUI element.
//! There is no web view, HTML, JavaScript, browser menu, or browser runtime.
use crate::locale;
use crate::{bluetooth::Command, kuba_profile::Mode, layout::Layout, View};
use eframe::egui::{
    self, pos2, vec2, Align2, Color32, FontData, FontDefinitions, FontFamily, FontId, Id, Painter,
    Rect, Response, Sense, TextureHandle, TextureOptions, Ui, WidgetInfo, WidgetType,
};

const BG: Color32 = Color32::from_rgb(16, 14, 12);
const SURFACE: Color32 = Color32::from_rgb(23, 21, 15);
const BORDER: Color32 = Color32::from_rgb(48, 45, 36);
const RULE: Color32 = Color32::from_rgb(45, 43, 41);
const INK: Color32 = Color32::from_rgb(244, 241, 233);
const MUTED: Color32 = Color32::from_rgb(170, 164, 147);
const ACCENT: Color32 = Color32::from_rgb(241, 200, 75);
const SELECTED: Color32 = Color32::from_rgb(208, 198, 151);
const DOT: Color32 = Color32::from_rgb(190, 120, 105);
const SUCCESS: Color32 = Color32::from_rgb(138, 177, 122);
const CONNECT_BG: Color32 = Color32::from_rgb(27, 25, 19);
const CONNECTED_BORDER: Color32 = Color32::from_rgb(81, 75, 50);
pub enum Action {
    None,
    Send(Command),
    Auri,
}

pub struct Art {
    logo: TextureHandle,
    auri_photo: TextureHandle,
    mali_photo: TextureHandle,
    auri_title: TextureHandle,
    mali_title: TextureHandle,
    closed: TextureHandle,
    pairing: TextureHandle,
    earbuds: TextureHandle,
}
fn texture(ctx: &egui::Context, name: &str, bytes: &[u8]) -> TextureHandle {
    let image = image::load_from_memory(bytes)
        .expect("valid embedded PNG")
        .into_rgba8();
    // Prefilter the static thumbnails at high DPI. Leave the main animation alone.
    let image =
        if matches!(name, "auri_icon" | "mali_icon") && image.width().max(image.height()) > 256 {
            let scale = 256.0 / image.width().max(image.height()) as f32;
            image::imageops::resize(
                &image,
                (image.width() as f32 * scale).round() as u32,
                (image.height() as f32 * scale).round() as u32,
                image::imageops::FilterType::Lanczos3,
            )
        } else {
            image
        };
    let size = [image.width() as usize, image.height() as usize];
    ctx.load_texture(
        name,
        egui::ColorImage::from_rgba_unmultiplied(size, image.as_raw()),
        TextureOptions::LINEAR,
    )
}
impl Art {
    pub fn new(ctx: &egui::Context) -> Self {
        macro_rules! t {
            ($name:literal) => {
                texture(
                    ctx,
                    $name,
                    include_bytes!(concat!("../assets/", $name, ".png")),
                )
            };
        }
        Self {
            logo: t!("logo"),
            auri_photo: t!("auri_icon"),
            mali_photo: t!("mali_icon"),
            auri_title: t!("auri_title"),
            mali_title: t!("mali_title"),
            closed: t!("mali2-closed"),
            pairing: t!("mali2-pairing"),
            earbuds: t!("mali2-connected"),
        }
    }

    fn product(&self, view: &View) -> &TextureHandle {
        if view.connected {
            &self.earbuds
        } else if view.connecting {
            &self.pairing
        } else {
            &self.closed
        }
    }
}

fn bold_family() -> FontFamily {
    FontFamily::Name("kuba-bold".into())
}
// Use installed fonts; no third-party font file is shipped in the source archive.
pub fn configure_fonts(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    let mut regular = fonts
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();
    let mut bold = regular.clone();
    let mut mono = fonts
        .families
        .get(&FontFamily::Monospace)
        .cloned()
        .unwrap_or_default();
    let dir = std::env::var_os("WINDIR")
        .map(std::path::PathBuf::from)
        .map(|p| p.join("Fonts"));
    if let Some(dir) = dir {
        for (name, candidates, family) in [
            (
                "kuba-regular",
                &["arial.ttf", "segoeui.ttf"][..],
                &mut regular,
            ),
            ("kuba-bold", &["arialbd.ttf", "segoeuib.ttf"][..], &mut bold),
            (
                "kuba-mono",
                &["NotoSansMono-Regular.ttf", "consola.ttf"][..],
                &mut mono,
            ),
        ] {
            if let Some(data) = candidates
                .iter()
                .find_map(|f| std::fs::read(dir.join(f)).ok())
            {
                fonts
                    .font_data
                    .insert(name.into(), FontData::from_owned(data));
                family.insert(0, name.into());
            }
        }
    }
    fonts.families.insert(FontFamily::Proportional, regular);
    fonts.families.insert(FontFamily::Monospace, mono);
    fonts.families.insert(bold_family(), bold);
    ctx.set_fonts(fonts);
    let mut visuals = egui::Visuals::dark();
    visuals.panel_fill = BG;
    visuals.override_text_color = Some(INK);
    ctx.set_theme(egui::Theme::Dark);
    ctx.set_visuals(visuals);
    ctx.style_mut(|style| {
        style.spacing.item_spacing = vec2(9.0, 8.0);
        style.spacing.button_padding = vec2(12.0, 6.0);
        style.spacing.interact_size = vec2(36.0, 34.0);
        style
            .text_styles
            .insert(egui::TextStyle::Body, FontId::proportional(15.0));
        style
            .text_styles
            .insert(egui::TextStyle::Button, FontId::proportional(15.0));
    });
}
fn img(p: &Painter, rect: Rect, texture: &TextureHandle) {
    p.image(
        texture.id(),
        rect,
        Rect::from_min_max(pos2(0., 0.), pos2(1., 1.)),
        Color32::WHITE,
    );
}
fn box_round(p: &Painter, rect: Rect, radius: f32, fill: Color32, border: Color32) {
    // Independent native rounded shapes, with a one-point inner border as in v4.
    p.rect_filled(rect, radius, border);
    p.rect_filled(rect.shrink(1.0), (radius - 1.0).max(0.0), fill);
}
fn text(p: &Painter, x: f32, y: f32, s: &str, font: FontId, color: Color32) {
    p.text(pos2(x, y), Align2::LEFT_CENTER, s, font, color);
}
fn mono_label(p: &Painter, x: f32, y: f32, s: &str, size: f32, spacing: f32) {
    let font = FontId::monospace(size);
    let mut x = x;
    for c in s.chars() {
        let s = c.to_string();
        let w = p.layout_no_wrap(s.clone(), font.clone(), MUTED).size().x;
        text(p, x, y, &s, font.clone(), MUTED);
        x += w + spacing;
    }
}
fn wrap(p: &Painter, s: &str, font: &FontId, width: f32, color: Color32) -> Vec<String> {
    let width_of = |s: &str| p.layout_no_wrap(s.to_owned(), font.clone(), color).size().x;
    let mut lines = Vec::new();
    for paragraph in s.split('\n') {
        let mut current = String::new();
        for word in paragraph.split_whitespace() {
            let candidate = if current.is_empty() {
                word.to_owned()
            } else {
                format!("{current} {word}")
            };
            if !current.is_empty() && width_of(&candidate) > width {
                lines.push(std::mem::take(&mut current));
            }
            if width_of(word) > width {
                if !current.is_empty() {
                    lines.push(std::mem::take(&mut current));
                }
                for ch in word.chars() {
                    let mut candidate = current.clone();
                    candidate.push(ch);
                    if !current.is_empty() && width_of(&candidate) > width {
                        lines.push(std::mem::take(&mut current));
                    }
                    current.push(ch);
                }
            } else {
                if !current.is_empty() {
                    current.push(' ');
                }
                current.push_str(word);
            }
        }
        if !current.is_empty() {
            lines.push(current);
        } else if paragraph.is_empty() {
            lines.push(String::new());
        }
    }
    lines
}
fn hit(ui: &Ui, rect: Rect, id: &str, label: &str, enabled: bool) -> Response {
    let r = ui.interact(
        rect,
        Id::new(id),
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    r.widget_info(|| WidgetInfo::labeled(WidgetType::Button, enabled, label));
    if enabled && r.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    r
}
fn focus(p: &Painter, r: &Response, radius: f32) {
    if r.has_focus() {
        // The focus indicator is visible only on keyboard interaction.
        p.rect_stroke(
            r.rect.expand(3.0),
            radius + 3.0,
            egui::Stroke::new(2.0_f32, ACCENT),
        );
    }
}
fn pill(ui: &Ui, p: &Painter, art: &Art, layout: &Layout, r: Rect, mali: bool) -> bool {
    let id = if mali { "mali" } else { "auri" };
    let label = if mali {
        locale::strings().selected
    } else {
        locale::strings().auri_hint
    };
    let response = hit(ui, r, id, label, true);
    let radius = r.height() / 2.0;
    box_round(
        p,
        r,
        radius,
        SURFACE,
        if mali || response.hovered() {
            SELECTED
        } else {
            BORDER
        },
    );
    let photo_size = if layout.tiny {
        44.0
    } else if layout.compact {
        50.0
    } else {
        64.0
    };
    let photo = Rect::from_min_size(
        pos2(r.left() + 7.0, r.center().y - photo_size / 2.0),
        vec2(photo_size, photo_size),
    );
    img(
        p,
        photo,
        if mali {
            &art.mali_photo
        } else {
            &art.auri_photo
        },
    );
    let label_x = photo.right()
        + if layout.tiny {
            8.0
        } else if layout.compact {
            10.0
        } else {
            14.0
        };
    let word_height = if layout.tiny {
        20.0
    } else if layout.compact {
        22.0
    } else {
        25.0
    };
    let word_width = word_height * if mali { 144.0 / 53.0 } else { 98.0 / 53.0 };
    let title_y = r.top()
        + if layout.tiny {
            13.0
        } else if layout.compact {
            12.0
        } else {
            13.0
        };
    img(
        p,
        Rect::from_min_size(pos2(label_x, title_y), vec2(word_width, word_height)),
        if mali {
            &art.mali_title
        } else {
            &art.auri_title
        },
    );
    let sub_y = title_y
        + word_height
        + if layout.compact {
            5.0 + 7.5
        } else {
            10.0 + 9.0
        };
    text(
        p,
        label_x,
        sub_y,
        if mali {
            "Bluetooth"
        } else {
            locale::strings().cable
        },
        FontId::proportional(if layout.tiny {
            10.0
        } else if layout.compact {
            11.0
        } else {
            13.0
        }),
        MUTED,
    );
    focus(p, &response, radius);
    response.clicked()
}

#[derive(Default)]
pub struct Controls {
    pub studio: crate::studio::Studio,
    recorder: crate::record::Recorder,
    audio: Option<crate::levels::Panel>,
    draft: [Option<String>; 2],
    editing: Option<usize>,
    focus_value: bool,
    revision: u64,
    confirm: Option<Command>,
    validation: String,
    body_height: f32,
    initial_scroll: Option<f32>,
}

impl Controls {
    pub fn preview_audio(&mut self) {
        self.audio = Some(crate::levels::Panel::preview());
    }
    pub fn start_audio(&mut self, ctx: &egui::Context) {
        self.audio = Some(crate::levels::Panel::start(ctx));
    }
    pub fn advanced_preview() -> Self {
        Self {
            initial_scroll: Some(900.),
            ..Self::default()
        }
    }
}

pub fn controls_height(compact: bool) -> f32 {
    if compact {
        565.0
    } else {
        485.0
    }
}

pub(crate) fn control_button(label: &str, selected: bool) -> egui::Button<'_> {
    egui::Button::new(label)
        .wrap_mode(egui::TextWrapMode::Extend)
        .min_size(vec2(36., 34.))
        .fill(CONNECT_BG)
        .rounding(17.0)
        .stroke(egui::Stroke::new(
            1.0_f32,
            if selected { ACCENT } else { BORDER },
        ))
}

pub(crate) fn pill_button(ui: &mut Ui, label: &str, selected: bool) -> Response {
    ui.add(control_button(label, selected))
}

fn controls(ui: &mut Ui, view: &View, state: &mut Controls, action: &mut Action) {
    if state.revision != view.gain_revision || !view.connected {
        state.revision = view.gain_revision;
        state.draft = [None, None];
        state.editing = None;
        state.validation.clear();
    }
    let available = view.connected && !view.busy;
    ui.set_width(ui.max_rect().width());
    ui.separator();
    ui.horizontal_wrapped(|ui| {
        ui.label(
            egui::RichText::new(locale::strings().modes)
                .monospace()
                .color(MUTED),
        );
        let mut cache = view.cache;
        if ui
            .add_enabled(
                !view.busy,
                egui::Checkbox::new(&mut cache, locale::strings().remember),
            )
            .on_hover_text(locale::strings().remember_hint)
            .changed()
        {
            *action = Action::Send(Command::Cache(cache));
        }
    });
    ui.add_enabled_ui(available, |ui| {
        ui.horizontal_wrapped(|ui| {
            for (mode, label) in [
                (Mode::Normal, locale::strings().normal),
                (Mode::Anc, locale::strings().anc),
                (Mode::Transparency, locale::strings().trans),
            ] {
                if pill_button(ui, label, view.mode == Some(mode)).clicked() {
                    *action = Action::Send(Command::Mode(mode));
                }
            }
        })
    });
    ui.separator();
    ui.label(
        egui::RichText::new(locale::strings().gains)
            .monospace()
            .color(MUTED),
    );
    ui.add_enabled_ui(available, |ui| {
        for (i, label) in [locale::strings().gain_anc, locale::strings().gain_trans]
            .into_iter()
            .enumerate()
        {
            ui.horizontal_wrapped(|ui| {
                ui.add_sized(
                    [152., 34.],
                    egui::Label::new(label).wrap_mode(egui::TextWrapMode::Extend),
                );
                let current = view.gains[i]
                    .map(|value| format!("{value:.2}").replace('.', locale::decimal()));
                let max = if i == 0 { 3.0 } else { 0.0 };
                let parsed = |value: Option<&str>| {
                    value.and_then(|value| value.trim().replace(',', ".").parse::<f64>().ok())
                };
                let visible = state.draft[i]
                    .clone()
                    .or_else(|| current.clone())
                    .unwrap_or_else(|| "—".into());
                if pill_button(ui, "−", false)
                    .on_hover_text(locale::strings().decrease)
                    .clicked()
                {
                    if let Some(value) = parsed(Some(visible.as_str())) {
                        state.draft[i] = Some(
                            format!("{:.2}", (value - 1.0).clamp(-30.0, max))
                                .replace('.', locale::decimal()),
                        );
                    }
                }
                if state.editing == Some(i) {
                    let value =
                        state.draft[i].get_or_insert_with(|| current.clone().unwrap_or_default());
                    let field = ui.add_sized(
                        [84., 34.],
                        egui::TextEdit::singleline(value).hint_text("dB"),
                    );
                    if state.focus_value {
                        field.request_focus();
                        state.focus_value = false;
                    } else if field.lost_focus()
                        || ui.input(|input| input.key_pressed(egui::Key::Enter))
                    {
                        state.editing = None;
                    }
                } else {
                    let label = format!("{visible} dB");
                    if pill_button(ui, &label, state.draft[i].is_some())
                        .on_hover_text(locale::strings().edit)
                        .clicked()
                    {
                        state.editing = Some(i);
                        state.focus_value = true;
                    }
                }
                if pill_button(ui, "+", false)
                    .on_hover_text(locale::strings().increase)
                    .clicked()
                {
                    let value = state.draft[i].as_deref().or(current.as_deref());
                    if let Some(value) = parsed(value) {
                        state.draft[i] = Some(
                            format!("{:.2}", (value + 1.0).clamp(-30.0, max))
                                .replace('.', locale::decimal()),
                        );
                    }
                }
            });
        }
        ui.horizontal_wrapped(|ui| {
            ui.add_enabled_ui(state.draft.iter().any(Option::is_some), |ui| {
                if pill_button(ui, locale::strings().apply, true).clicked() {
                    let mut values = [None; 2];
                    state.validation.clear();
                    for (i, draft) in state.draft.iter().enumerate() {
                        if let Some(text) = draft {
                            let value = text.trim().replace(',', ".").parse::<f64>().ok();
                            let cap = if i == 0 { 3.0 } else { 0.0 };
                            if let Some(value) = value.filter(|v| (-30.0..=cap).contains(v)) {
                                values[i] = Some(value);
                            } else {
                                state.validation =
                                    format!("{} {cap} dB.", locale::strings().gain_range);
                                return;
                            }
                        }
                    }
                    state.editing = None;
                    *action = Action::Send(Command::Apply(values));
                }
            });
            if pill_button(ui, locale::strings().restore, false).clicked() {
                state.confirm = Some(Command::RestoreGains);
            }
            if pill_button(ui, locale::strings().curves, false).clicked() {
                *action = Action::Send(Command::Advanced("curvas-anc"));
            }
        });
    });
    ui.separator();
    ui.add_enabled_ui(available, |ui| {
        state.studio.profiles(ui, view, &mut state.draft)
    });
    if pill_button(
        ui,
        mali2_inspector::language::text(
            "Equalizador musical  ·  10 bandas",
            "Music EQ  ·  10 bands",
        ),
        true,
    )
    .clicked()
    {
        state.studio.open = true;
    }
    if let Some(panel) = state.audio.as_mut() {
        ui.label(
            egui::RichText::new(mali2_inspector::language::text("MICROFONE", "MICROPHONE"))
                .monospace()
                .color(MUTED),
        );
        egui::Frame::none()
            .fill(BG)
            .rounding(16.)
            .inner_margin(14.)
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing = vec2(10., 8.);
                panel.microphone(ui);
                ui.separator();
                if state.recorder.adaptive && (!view.connected || !matches!(action, Action::None)) {
                    state.recorder.cancel_auto();
                }
                if let Some(mode) = state.recorder.show(ui, view) {
                    *action = Action::Send(Command::Mode(mode));
                }
            });
    }
    for (group, buttons) in [
        (
            locale::strings().media,
            &[
                (locale::strings().track, "media", false),
                (locale::strings().previous, "prev", false),
                ("Play/Pause", "toggle", false),
                (locale::strings().next, "next", false),
                ("Volume −", "volume-down", false),
                ("Volume +", "volume-up", false),
            ][..],
        ),
        (
            locale::strings().diagnostic,
            &[
                (locale::strings().read, "ganhos", true),
                (locale::strings().info, "info", true),
                (locale::strings().refresh, "battery", true),
                (locale::strings().export, "exportar-anc", true),
            ][..],
        ),
    ] {
        ui.label(egui::RichText::new(group).monospace().color(MUTED));
        if group == locale::strings().media {
            if let Some(panel) = state.audio.as_mut() {
                egui::Frame::none()
                    .fill(BG)
                    .rounding(16.)
                    .inner_margin(14.)
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.spacing_mut().item_spacing = vec2(10., 8.);
                        ui.horizontal_wrapped(|ui| {
                            for (id, tip) in [
                                ("prev", locale::strings().previous),
                                ("toggle", "Play / Pause"),
                                ("next", locale::strings().next),
                            ] {
                                let (r, hit) =
                                    ui.allocate_exact_size(vec2(40., 40.), Sense::click());
                                let c = r.center();
                                let p = ui.painter();
                                let primary = id == "toggle";
                                p.circle_filled(
                                    c,
                                    19.,
                                    if primary {
                                        ACCENT
                                    } else if hit.hovered() {
                                        BORDER
                                    } else {
                                        CONNECT_BG
                                    },
                                );
                                let color = if primary { BG } else { INK };
                                if primary && panel.playing() {
                                    for x in [-4., 4.] {
                                        p.rect_filled(
                                            Rect::from_center_size(c + vec2(x, 0.), vec2(4., 14.)),
                                            1.,
                                            color,
                                        );
                                    }
                                } else {
                                    let d = if id == "prev" { -1. } else { 1. };
                                    let a = c + vec2(if primary { 2. } else { -d }, 0.);
                                    p.add(egui::Shape::convex_polygon(
                                        vec![
                                            a + vec2(-5. * d, -7.),
                                            a + vec2(6. * d, 0.),
                                            a + vec2(-5. * d, 7.),
                                        ],
                                        color,
                                        egui::Stroke::NONE,
                                    ));
                                    if !primary {
                                        p.rect_filled(
                                            Rect::from_center_size(
                                                c + vec2(7. * d, 0.),
                                                vec2(2., 14.),
                                            ),
                                            1.,
                                            color,
                                        );
                                    }
                                }
                                hit.widget_info(|| {
                                    WidgetInfo::labeled(WidgetType::Button, !view.busy, tip)
                                });
                                if hit.on_hover_text(tip).clicked() && !view.busy {
                                    *action = Action::Send(Command::Advanced(id));
                                }
                            }
                            if pill_button(ui, locale::strings().track, false).clicked()
                                && !view.busy
                            {
                                *action = Action::Send(Command::Advanced("media"));
                            }
                        });
                        panel.show(ui);
                    });
                continue;
            }
        }
        ui.horizontal_wrapped(|ui| {
            for &(name, id, needs_device) in buttons {
                if ui
                    .add_enabled(
                        !view.busy && (view.connected || !needs_device),
                        control_button(name, false),
                    )
                    .clicked()
                {
                    *action = Action::Send(Command::Advanced(id));
                }
            }
        });
    }
    ui.separator();
    if ui
        .add_enabled(
            available,
            control_button(locale::strings().restore_all, false),
        )
        .clicked()
    {
        state.confirm = Some(Command::RestoreAll);
    }
    if let Some(command) = state.confirm {
        ui.horizontal_wrapped(|ui| {
            ui.label(if matches!(command, Command::RestoreAll) {
                locale::strings().restore_all_ask
            } else {
                locale::strings().restore_ask
            });
            if ui
                .add_enabled(available, control_button(locale::strings().confirm, true))
                .clicked()
            {
                *action = Action::Send(command);
                state.confirm = None;
            }
            if pill_button(ui, locale::strings().cancel, false).clicked() {
                state.confirm = None;
            }
        });
    }
    if !state.validation.is_empty() {
        ui.colored_label(ACCENT, &state.validation);
    }
    if !view.message.is_empty() {
        ui.colored_label(ACCENT, &view.message);
    }
}

pub fn show(
    ctx: &egui::Context,
    art: &Art,
    view: &View,
    stopped: bool,
    state: &mut Controls,
) -> Action {
    let mut action = Action::None;
    let mut scroll = egui::ScrollArea::vertical().auto_shrink([false, false]);
    if let Some(offset) = state.initial_scroll.take() {
        scroll = scroll.vertical_scroll_offset(offset);
    }
    egui::CentralPanel::default()
        .frame(egui::Frame::none().fill(BG))
        .show(ctx, |ui| {
            scroll.show(ui, |ui| {
                let width = ui.available_width().max(1.0);
                let painter = ui.painter().clone();
                let compact = width <= 700.0;
                let layout = Layout::new(
                    width,
                    view.connected,
                    view.busy,
                    if state.body_height > 0.0 {
                        state.body_height
                    } else {
                        controls_height(compact)
                    },
                    0.0,
                );
                let (_, canvas) = ui.allocate_space(vec2(width, layout.height));
                let offset = canvas.min.to_vec2();
                let rr = |r: Rect| r.translate(offset);
                let px = |x: f32| x + offset.x;
                let py = |y: f32| y + offset.y;
                let p = &painter;
                img(p, rr(layout.logo), &art.logo);
                p.rect_filled(rr(layout.brand_rule), 0.0, RULE);
                mono_label(
                    p,
                    px(layout.brand_label.left()),
                    py(layout.brand_label.center().y),
                    locale::strings().heading,
                    if compact { 11.0 } else { 12.0 },
                    if compact { 1.2 } else { 1.35 },
                );
                let connection = rr(layout.connection);
                box_round(p, connection, connection.height() / 2.0, SURFACE, BORDER);
                let dot = rr(layout.status_dot);
                p.circle_filled(
                    dot.center(),
                    dot.width() / 2.0,
                    if view.connected { SUCCESS } else { DOT },
                );
                let status = rr(layout.status_text);
                // Clip only status text to its own area, so long state text cannot cover the button.
                let status_p = p.with_clip_rect(status.intersect(p.clip_rect()));
                text(
                    &status_p,
                    status.left(),
                    status.center().y,
                    if view.busy {
                        locale::strings().wait
                    } else if view.connected {
                        locale::strings().online
                    } else {
                        locale::strings().offline
                    },
                    FontId::monospace(if compact { 11.0 } else { 13.0 }),
                    if view.connected { INK } else { MUTED },
                );
                let button = rr(layout.connect_button);
                let button_label = if view.busy {
                    locale::strings().connecting
                } else if view.connected {
                    locale::strings().connected
                } else {
                    locale::strings().connect
                };
                let enabled = !view.busy && !stopped;
                let response = hit(
                    ui,
                    button,
                    "connect",
                    if view.connected {
                        mali2_inspector::language::text("Desconectar o Mali 2", "Disconnect Mali 2")
                    } else {
                        locale::strings().connect_hint
                    },
                    enabled,
                );
                box_round(
                    p,
                    button,
                    button.height() / 2.,
                    if view.connected { CONNECT_BG } else { ACCENT },
                    if response.hovered() && enabled {
                        SELECTED
                    } else if view.connected {
                        CONNECTED_BORDER
                    } else {
                        BORDER
                    },
                );
                p.text(
                    button.center(),
                    Align2::CENTER_CENTER,
                    if response.hovered() && view.connected && enabled {
                        mali2_inspector::language::text("Desconectar", "Disconnect")
                    } else {
                        button_label
                    },
                    FontId::new(if compact { 11.0 } else { 14.0 }, bold_family()),
                    if !view.connected {
                        BG
                    } else if enabled {
                        INK
                    } else {
                        MUTED
                    },
                );
                focus(p, &response, button.height() / 2.);
                if enabled && response.clicked() {
                    action = Action::Send(if view.connected {
                        Command::Disconnect
                    } else {
                        Command::Connect
                    });
                }
                p.line_segment(
                    [
                        pos2(px(layout.shell.left()), py(layout.header_rule_y)),
                        pos2(px(layout.shell.right()), py(layout.header_rule_y)),
                    ],
                    egui::Stroke::new(1.0_f32, RULE),
                );
                mono_label(
                    p,
                    px(layout.shell.left()),
                    py(layout.section_y + 8.0),
                    locale::strings().your_device,
                    12.0,
                    1.35,
                );
                if pill(ui, p, art, &layout, rr(layout.auri), false) {
                    action = Action::Auri;
                }
                // Mali is the selected device. Clicking leaves its panel visible; does not fake a connection.
                let _ = pill(ui, p, art, &layout, rr(layout.mali), true);
                let panel = rr(layout.panel);
                box_round(p, panel, if compact { 18.0 } else { 20.0 }, SURFACE, BORDER);
                let photo = rr(layout.photo);
                let width = photo.width().min(photo.height());
                p.image(
                    art.product(view).id(),
                    Rect::from_center_size(photo.center(), vec2(width, width)),
                    Rect::from_min_max(pos2(0.0, 0.1), pos2(1.0, 0.9)),
                    Color32::WHITE,
                );
                let copy = rr(layout.copy);
                let mut y = copy.top();
                text(
                    p,
                    copy.left(),
                    y + 19.,
                    "Kuba Mali 2",
                    FontId::new(if compact { 28. } else { 33. }, bold_family()),
                    INK,
                );
                y += 39.;
                let battery = view.battery.map_or("—".into(), |value| format!("{value}%"));
                let mode = if view.connected {
                    view.mode
                        .map(|mode| match mode {
                            Mode::Normal => locale::strings().normal,
                            Mode::Anc => locale::strings().anc,
                            Mode::Transparency => locale::strings().trans,
                        })
                        .unwrap_or(locale::strings().unknown_mode)
                } else {
                    locale::strings().not_connected
                };
                let mut information = format!(
                    "{}  {battery}    ·    {}  {mode}",
                    locale::strings().battery,
                    locale::strings().mode
                );
                if let Some(ref stamp) = view.battery_at {
                    information.push_str(&format!("    ·    Windows  {stamp}"));
                }
                let font = FontId::proportional(15.);
                for line in wrap(p, &information, &font, copy.width(), MUTED) {
                    text(p, copy.left(), y + 9., &line, font.clone(), MUTED);
                    y += 18.;
                }
                let controls_rect = Rect::from_min_max(
                    pos2(copy.left(), y + 7.),
                    pos2(copy.right(), f32::INFINITY),
                );
                let laid_out = ui
                    .scope_builder(egui::UiBuilder::new().max_rect(controls_rect), |ui| {
                        controls(ui, view, state, &mut action)
                    });
                let height = laid_out.response.rect.bottom() - controls_rect.top();
                if (state.body_height - height).abs() > 1.0 {
                    state.body_height = height;
                    ctx.request_repaint();
                }
            });
        });
    action
}

#[cfg(test)]
mod tests {
    use super::*;
    fn control_frame(
        ctx: &egui::Context,
        view: &View,
        state: &mut Controls,
        width: f32,
        events: Vec<egui::Event>,
    ) -> (egui::FullOutput, Action) {
        let mut action = Action::None;
        let output = ctx.run(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(pos2(0., 0.), vec2(width, 1200.))),
                events,
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    controls(ui, view, state, &mut action);
                });
            },
        );
        (output, action)
    }

    fn control_label(output: &egui::FullOutput, name: &str) -> Rect {
        output
            .shapes
            .iter()
            .find_map(|shape| match &shape.shape {
                egui::Shape::Text(text) if text.galley.text() == name => {
                    assert_eq!(text.galley.rows.len(), 1, "texto quebrado: {name}");
                    Some(Rect::from_min_size(text.pos, text.galley.size()))
                }
                _ => None,
            })
            .unwrap_or_else(|| panic!("texto ausente: {name}"))
    }

    #[test]
    fn advanced_buttons_fit_without_breaking_words() {
        for width in [288., 390., 460., 760.] {
            let ctx = egui::Context::default();
            configure_fonts(&ctx);
            let mut state = Controls::default();
            let (frame, _) = control_frame(&ctx, &View::default(), &mut state, width, vec![]);
            for label in [
                locale::strings().previous,
                "Play/Pause",
                locale::strings().next,
                "Volume −",
                "Volume +",
            ] {
                assert!(
                    control_label(&frame, label).right() < width,
                    "{label} ultrapassou {width}"
                );
            }
        }
    }

    #[test]
    fn click_routes_audio_actions_and_requires_restore_confirmation() {
        let ctx = egui::Context::default();
        configure_fonts(&ctx);
        let view = View {
            connected: true,
            gains: [Some(-18.), Some(-6.)],
            ..View::default()
        };
        let mut state = Controls::default();
        let mut click = |name| {
            let (frame, _) = control_frame(&ctx, &view, &mut state, 460., vec![]);
            let pos = control_label(&frame, name).center();
            let pointer = |pressed| egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            };
            let _ = control_frame(
                &ctx,
                &view,
                &mut state,
                460.,
                vec![egui::Event::PointerMoved(pos), pointer(true)],
            );
            control_frame(&ctx, &view, &mut state, 460., vec![pointer(false)]).1
        };
        assert!(matches!(
            click(locale::strings().remember),
            Action::Send(Command::Cache(true))
        ));
        for (label, expected) in [
            (locale::strings().normal, Mode::Normal),
            (locale::strings().anc, Mode::Anc),
            (locale::strings().trans, Mode::Transparency),
        ] {
            assert!(matches!(click(label), Action::Send(Command::Mode(mode)) if mode == expected));
        }
        assert!(matches!(click("+"), Action::None));
        assert!(
            matches!(click(locale::strings().apply), Action::Send(Command::Apply([Some(value), None])) if value == -17.)
        );
        for (label, command) in [
            (locale::strings().read, "ganhos"),
            (locale::strings().info, "info"),
            (locale::strings().curves, "curvas-anc"),
            (locale::strings().refresh, "battery"),
            (locale::strings().export, "exportar-anc"),
            (locale::strings().track, "media"),
            (locale::strings().previous, "prev"),
            ("Play/Pause", "toggle"),
            (locale::strings().next, "next"),
            ("Volume −", "volume-down"),
            ("Volume +", "volume-up"),
        ] {
            assert!(matches!(click(label), Action::Send(Command::Advanced(id)) if id == command));
        }
        assert!(matches!(click(locale::strings().restore), Action::None));
        assert!(matches!(click(locale::strings().cancel), Action::None));
        assert!(matches!(click(locale::strings().restore_all), Action::None));
        assert!(matches!(
            click(locale::strings().confirm),
            Action::Send(Command::RestoreAll)
        ));
    }
    // Run the actual Rust drawing function without launching a browser or connecting hardware.
    fn frame(
        ctx: &egui::Context,
        art: &Art,
        view: &View,
        w: f32,
        h: f32,
        events: Vec<egui::Event>,
    ) -> (egui::FullOutput, Action) {
        let mut action = Action::None;
        let output = ctx.run(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(pos2(0., 0.), vec2(w, h))),
                events,
                ..Default::default()
            },
            |ctx| {
                action = show(ctx, art, view, false, &mut Controls::default());
            },
        );
        (output, action)
    }
    // A non-empty texture is insufficient: the original conversion clipped letters.
    // Check the horizontal opaque spans of every glyph against the full v4 wordmarks.
    #[test]
    fn embedded_titles_have_all_letters() {
        fn check(bytes: &[u8], width: u32, expected: &[(u32, u32)]) {
            let im = image::load_from_memory(bytes)
                .expect("valid title PNG")
                .into_rgba8();
            assert_eq!(im.dimensions(), (width, 212));
            let mut runs = Vec::new();
            let mut start = None;
            for x in 0..=width {
                let visible = x < width && (0..im.height()).any(|y| im.get_pixel(x, y)[3] > 127);
                match (start, visible) {
                    (None, true) => start = Some(x),
                    (Some(left), false) => {
                        runs.push((left, x));
                        start = None;
                    }
                    _ => {}
                }
            }
            assert_eq!(
                runs.as_slice(),
                expected,
                "embedded title is incomplete or clipped"
            );
        }
        check(
            include_bytes!("../assets/auri_title.png"),
            392,
            &[(0, 111), (120, 223), (236, 339), (348, 391)],
        );
        check(
            include_bytes!("../assets/mali_title.png"),
            576,
            &[(0, 144), (156, 268), (280, 364), (376, 420), (472, 576)],
        );
    }
    #[test]
    fn native_startup_draws_logo_pills_and_correct_product_photo() {
        let ctx = egui::Context::default();
        configure_fonts(&ctx);
        let art = Art::new(&ctx);
        for (w, h, connected) in [
            (1248., 800., false),
            (1248., 800., true),
            (390., 844., false),
            (320., 740., false),
        ] {
            let view = View {
                connected,
                ..View::default()
            };
            let (output, _) = frame(&ctx, &art, &view, w, h, vec![]);
            let meshes = ctx.tessellate(output.shapes, output.pixels_per_point);
            let has = |id| {
                meshes.iter().any(|m|matches!(&m.primitive,egui::epaint::Primitive::Mesh(mesh) if mesh.texture_id==id&&!mesh.vertices.is_empty()))
            };
            assert!(has(art.logo.id()), "logo absent");
            assert!(has(art.auri_photo.id()), "Auri photo absent");
            assert!(has(art.mali_photo.id()), "Mali 2 photo absent");
            assert!(has(art.product(&view).id()), "device state photo absent");
            assert!(meshes.len() > 4, "empty or incomplete native frame");
        }
    }
    #[test]
    fn photo_tracks_connection_without_playback() {
        let ctx = egui::Context::default();
        let art = Art::new(&ctx);
        let mut view = View::default();
        assert_eq!(art.product(&view).id(), art.closed.id());
        view.connecting = true;
        assert_eq!(art.product(&view).id(), art.pairing.id());
        view.connected = true;
        assert_eq!(art.product(&view).id(), art.earbuds.id());
        view = View::default();
        assert_eq!(art.product(&view).id(), art.closed.id());
    }
    #[test]
    fn clicking_auri_emits_only_external_link_action() {
        let ctx = egui::Context::default();
        configure_fonts(&ctx);
        let art = Art::new(&ctx);
        let view = View::default();
        let _ = frame(&ctx, &art, &view, 1248., 800., vec![]);
        let position = pos2(100., 190.);
        let event = |pressed| egui::Event::PointerButton {
            pos: position,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        let _ = frame(
            &ctx,
            &art,
            &view,
            1248.,
            800.,
            vec![egui::Event::PointerMoved(position), event(true)],
        );
        let (_, action) = frame(&ctx, &art, &view, 1248., 800., vec![event(false)]);
        assert!(matches!(action, Action::Auri));
    }
    #[test]
    fn right_click_does_not_trigger_navigation_or_connection() {
        let ctx = egui::Context::default();
        configure_fonts(&ctx);
        let art = Art::new(&ctx);
        let view = View::default();
        let _ = frame(&ctx, &art, &view, 1248., 800., vec![]);
        let position = pos2(100., 190.);
        let event = |pressed| egui::Event::PointerButton {
            pos: position,
            button: egui::PointerButton::Secondary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        let _ = frame(
            &ctx,
            &art,
            &view,
            1248.,
            800.,
            vec![egui::Event::PointerMoved(position), event(true)],
        );
        let (_, action) = frame(&ctx, &art, &view, 1248., 800., vec![event(false)]);
        assert!(matches!(action, Action::None));
        assert!(!ctx.is_context_menu_open());
    }
}
