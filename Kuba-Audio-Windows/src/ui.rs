//! Native immediate-mode rendering. Each shape is an independent native GUI element.
//! There is no web view, HTML, JavaScript, browser menu, or browser runtime.
use std::{
    io::Cursor,
    time::{Duration, Instant},
};

use crate::{bluetooth::Command, kuba_profile::Mode, layout::Layout, View};
use eframe::egui::{
    self, pos2, vec2, Align2, Color32, FontData, FontDefinitions, FontFamily, FontId, Id, Painter,
    Rect, Response, Sense, TextureHandle, TextureOptions, Ui, WidgetInfo, WidgetType,
};
use image::{codecs::gif::GifDecoder, AnimationDecoder};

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
    product: TextureHandle,
    frames: Vec<(Duration, egui::ColorImage)>,
    shown: usize,
}
fn texture(ctx: &egui::Context, name: &str, bytes: &[u8]) -> TextureHandle {
    let image = image::load_from_memory(bytes)
        .expect("valid embedded PNG")
        .into_rgba8();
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
        let decoder = GifDecoder::new(Cursor::new(include_bytes!(
            "../assets/mali2-connection.gif"
        )))
        .expect("GIF de conexão válido");
        let mut end = Duration::ZERO;
        let frames: Vec<_> = decoder
            .into_frames()
            .map(|frame| {
                let frame = frame.expect("quadro do GIF de conexão válido");
                end += Duration::from(frame.delay());
                let pixels = frame.into_buffer();
                (
                    end,
                    egui::ColorImage::from_rgba_unmultiplied(
                        [pixels.width() as usize, pixels.height() as usize],
                        pixels.as_raw(),
                    ),
                )
            })
            .collect();
        let product = ctx.load_texture("mali2", frames[0].1.clone(), TextureOptions::LINEAR);
        Self {
            logo: t!("logo"),
            auri_photo: t!("auri_icon"),
            mali_photo: t!("mali_icon"),
            auri_title: t!("auri_title"),
            mali_title: t!("mali_title"),
            product,
            frames,
            shown: 0,
        }
    }

    pub fn update_product(&mut self, ctx: &egui::Context, connected_at: Option<Instant>) {
        let elapsed = connected_at.map(|connected| connected.elapsed());
        let index = elapsed.map_or(0, |elapsed| {
            self.frames
                .partition_point(|(end, _)| *end <= elapsed)
                .min(self.frames.len() - 1)
        });
        if self.shown != index {
            self.product
                .set(self.frames[index].1.clone(), TextureOptions::LINEAR);
            self.shown = index;
        }
        if let Some(elapsed) = elapsed.filter(|_| index + 1 < self.frames.len()) {
            ctx.request_repaint_after(self.frames[index].0.saturating_sub(elapsed));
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
                    .insert(name.into(), FontData::from_owned(data).into());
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
        "Mali 2 — Bluetooth (selecionado)"
    } else {
        "Auri — Cabo USB-C com DSP — abrir site oficial"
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
            "Cabo USB-C com DSP"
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

fn control_button(label: &str, selected: bool) -> egui::Button<'_> {
    egui::Button::new(label)
        .wrap_mode(egui::TextWrapMode::Extend)
        .min_size(vec2(36., 34.))
        .fill(CONNECT_BG)
        .rounding(8.0)
        .stroke(egui::Stroke::new(
            1.0_f32,
            if selected { ACCENT } else { BORDER },
        ))
}

fn pill_button(ui: &mut Ui, label: &str, selected: bool) -> Response {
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
            egui::RichText::new("MODOS DE ÁUDIO")
                .monospace()
                .color(MUTED),
        );
        let mut cache = view.cache;
        if ui
            .add_enabled(
                !view.busy,
                egui::Checkbox::new(&mut cache, "Lembrar ajustes"),
            )
            .on_hover_text("Guarda o modo e os ganhos confirmados.")
            .changed()
        {
            *action = Action::Send(Command::Cache(cache));
        }
    });
    ui.add_enabled_ui(available, |ui| {
        ui.horizontal_wrapped(|ui| {
            for (mode, label) in [
                (Mode::Normal, "Normal"),
                (Mode::Anc, "Cancelamento"),
                (Mode::Transparency, "Transparente"),
            ] {
                if pill_button(ui, label, view.mode == Some(mode)).clicked() {
                    *action = Action::Send(Command::Mode(mode));
                }
            }
        })
    });
    ui.separator();
    ui.label(
        egui::RichText::new("GANHO DOS TIPOS DE ÁUDIO")
            .monospace()
            .color(MUTED),
    );
    ui.add_enabled_ui(available, |ui| {
        for (i, label) in ["Ganho ANC", "Ganho transparência"].into_iter().enumerate() {
            ui.horizontal_wrapped(|ui| {
                ui.add_sized(
                    [152., 34.],
                    egui::Label::new(label).wrap_mode(egui::TextWrapMode::Extend),
                );
                let current = view.gains[i].map(|value| format!("{value:.2}").replace('.', ","));
                let max = if i == 0 { 3.0 } else { 0.0 };
                let parsed = |value: Option<&str>| {
                    value.and_then(|value| value.trim().replace(',', ".").parse::<f64>().ok())
                };
                let visible = state.draft[i]
                    .clone()
                    .or_else(|| current.clone())
                    .unwrap_or_else(|| "—".into());
                if pill_button(ui, "−", false)
                    .on_hover_text("Diminuir 1 dB sem aplicar")
                    .clicked()
                {
                    if let Some(value) = parsed(Some(visible.as_str())) {
                        state.draft[i] = Some(
                            format!("{:.2}", (value - 1.0).clamp(-30.0, max)).replace('.', ","),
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
                        .on_hover_text("Editar o valor em linha")
                        .clicked()
                    {
                        state.editing = Some(i);
                        state.focus_value = true;
                    }
                }
                if pill_button(ui, "+", false)
                    .on_hover_text("Aumentar 1 dB sem aplicar")
                    .clicked()
                {
                    let value = state.draft[i].as_deref().or(current.as_deref());
                    if let Some(value) = parsed(value) {
                        state.draft[i] = Some(
                            format!("{:.2}", (value + 1.0).clamp(-30.0, max)).replace('.', ","),
                        );
                    }
                }
            });
        }
        ui.horizontal_wrapped(|ui| {
            ui.add_enabled_ui(state.draft.iter().any(Option::is_some), |ui| {
                if pill_button(ui, "Aplicar ganho", true).clicked() {
                    let mut values = [None; 2];
                    state.validation.clear();
                    for (i, draft) in state.draft.iter().enumerate() {
                        if let Some(text) = draft {
                            let value = text.trim().replace(',', ".").parse::<f64>().ok();
                            let cap = if i == 0 { 3.0 } else { 0.0 };
                            if let Some(value) = value.filter(|v| (-30.0..=cap).contains(v)) {
                                values[i] = Some(value);
                            } else {
                                state.validation = format!("Informe um ganho de −30 a {cap} dB.");
                                return;
                            }
                        }
                    }
                    state.editing = None;
                    *action = Action::Send(Command::Apply(values));
                }
            });
            if pill_button(ui, "Restaurar ganhos", false).clicked() {
                state.confirm = Some(Command::RestoreGains);
            }
        });
    });
    ui.separator();
    for (group, buttons) in [
        (
            "FONE E DIAGNÓSTICO",
            &[
                ("Ler ganhos ANC", "ganhos", true),
                ("Dados do fone", "info", true),
                ("Curvas ANC do fone", "curvas-anc", true),
                ("Atualizar bateria", "battery", true),
                ("Exportar ANC", "exportar-anc", true),
            ][..],
        ),
        (
            "MÍDIA E VOLUME",
            &[
                ("Faixa atual", "media", false),
                ("Anterior", "prev", false),
                ("Play/Pause", "toggle", false),
                ("Próxima", "next", false),
                ("Volume −", "volume-down", false),
                ("Volume +", "volume-up", false),
            ][..],
        ),
    ] {
        ui.label(egui::RichText::new(group).monospace().color(MUTED));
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
        .add_enabled(available, control_button("Restaurar tudo", false))
        .clicked()
    {
        state.confirm = Some(Command::RestoreAll);
    }
    if let Some(command) = state.confirm {
        ui.horizontal_wrapped(|ui| {
            ui.label(if matches!(command, Command::RestoreAll) {
                "Restaurar modo Normal e os ganhos originais?"
            } else {
                "Restaurar os ganhos originais?"
            });
            if ui
                .add_enabled(available, control_button("Confirmar", true))
                .clicked()
            {
                *action = Action::Send(command);
                state.confirm = None;
            }
            if pill_button(ui, "Cancelar", false).clicked() {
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
                    "CONTROLES DE ÁUDIO",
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
                        "Aguarde..."
                    } else if view.connected {
                        "Bluetooth conectado"
                    } else {
                        "Bluetooth desconectado"
                    },
                    FontId::monospace(if compact { 11.0 } else { 13.0 }),
                    if view.connected { INK } else { MUTED },
                );
                let button = rr(layout.connect_button);
                let button_label = if view.busy {
                    "Conectando…"
                } else if view.connected {
                    "Conectado"
                } else {
                    "Conectar"
                };
                let enabled = !view.busy && !stopped && !view.connected;
                let response = hit(ui, button, "connect", "Conectar Mali 2", enabled);
                box_round(
                    p,
                    button,
                    8.0,
                    CONNECT_BG,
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
                    button_label,
                    FontId::new(if compact { 12.0 } else { 14.0 }, bold_family()),
                    if enabled { INK } else { MUTED },
                );
                focus(p, &response, 8.0);
                if enabled && response.clicked() {
                    action = Action::Send(Command::Connect);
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
                    "SEU FONE",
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
                let width = photo.width().min(photo.height() * 0.75);
                p.image(
                    art.product.id(),
                    Rect::from_center_size(photo.center(), vec2(width, width / 0.75)),
                    Rect::from_min_max(pos2(0.105, 0.21), pos2(0.895, 1.0)),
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
                        .map(|mode| mode.label())
                        .unwrap_or("Não informado")
                } else {
                    "Não conectado"
                };
                let information = format!("Bateria geral  {battery}    ·    Modo  {mode}");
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
            for label in ["Anterior", "Play/Pause", "Próxima", "Volume −", "Volume +"] {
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
            click("Lembrar ajustes"),
            Action::Send(Command::Cache(true))
        ));
        for (label, expected) in [
            ("Normal", Mode::Normal),
            ("Cancelamento", Mode::Anc),
            ("Transparente", Mode::Transparency),
        ] {
            assert!(matches!(click(label), Action::Send(Command::Mode(mode)) if mode == expected));
        }
        assert!(matches!(click("+"), Action::None));
        assert!(
            matches!(click("Aplicar ganho"), Action::Send(Command::Apply([Some(value), None])) if value == -17.)
        );
        for (label, command) in [
            ("Ler ganhos ANC", "ganhos"),
            ("Dados do fone", "info"),
            ("Curvas ANC do fone", "curvas-anc"),
            ("Atualizar bateria", "battery"),
            ("Exportar ANC", "exportar-anc"),
            ("Faixa atual", "media"),
            ("Anterior", "prev"),
            ("Play/Pause", "toggle"),
            ("Próxima", "next"),
            ("Volume −", "volume-down"),
            ("Volume +", "volume-up"),
        ] {
            assert!(matches!(click(label), Action::Send(Command::Advanced(id)) if id == command));
        }
        assert!(matches!(click("Restaurar ganhos"), Action::None));
        assert!(matches!(click("Cancelar"), Action::None));
        assert!(matches!(click("Restaurar tudo"), Action::None));
        assert!(matches!(
            click("Confirmar"),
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
            assert!(has(art.product.id()), "device state photo absent");
            assert!(meshes.len() > 4, "empty or incomplete native frame");
        }
    }
    #[test]
    fn animation_holds_final_frame_until_disconnection() {
        let ctx = egui::Context::default();
        let mut art = Art::new(&ctx);
        assert_eq!(art.frames.len(), 58);
        art.update_product(&ctx, Some(Instant::now() - Duration::from_secs(10)));
        assert_eq!(art.shown, 57);
        art.update_product(&ctx, None);
        assert_eq!(art.shown, 0);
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
