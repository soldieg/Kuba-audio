#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod bluetooth;
#[allow(dead_code)]
#[path = "../../Investigacao_Firmware_Mali2/Aplicativo_Windows/src/bin/kuba_mali2_ctrl.rs"]
mod controller;
mod curves;
mod eq;
mod finder;
mod hearing;
mod layout;
mod levels;
mod locale;
mod record;
mod report;
mod studio;
mod tray;
mod ui;
mod video;
mod visual_check;

use eframe::egui;
use mali2_inspector::{kuba_profile, kuba_windows_device};
use mali2_inspector::{language::text, localized};
use std::sync::mpsc;

const AURI_URL: &str = "https://equalizador.kuba.audio/";

#[derive(Clone, Debug, Default)]
pub(crate) struct View {
    connected: bool,
    connecting: bool,
    busy: bool,
    cache: bool,
    battery: Option<u32>,
    battery_at: Option<String>,
    mode: Option<kuba_profile::Mode>,
    /// One value when both sides are equal.
    gains: [Option<f64>; 2],
    sides: [Option<[f64; 2]>; 2],
    /// Text of a full check that has just finished.
    report: Option<String>,
    gain_revision: u64,
    bank: Option<Vec<u8>>,
    restored: bool,
    message: String,
}

struct App {
    curves: Option<curves::Editor>,
    offline: bool,
    capture: bool,
    view: View,
    commands: Option<mpsc::Sender<bluetooth::Command>>,
    updates: mpsc::Receiver<View>,
    art: ui::Art,
    controls: ui::Controls,
    visual_check: Option<visual_check::VisualCheck>,
    tray: Option<tray::Tray>,
    quitting: bool,
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>, verify: bool) -> Self {
        let ctx = cc.egui_ctx.clone();
        ui::configure_fonts(&ctx);
        let art = ui::Art::new(&ctx);
        let tray = (!verify).then(|| tray::Tray::start(&ctx));
        let (commands, rx) = mpsc::channel();
        let wake = commands.clone();
        let (tx, updates) = mpsc::channel();
        let mut view = View::default();
        let commands = if verify {
            None
        } else {
            match std::thread::Builder::new()
                .name("cuba-classic".into())
                .spawn(move || {
                    bluetooth::worker(rx, wake, |state| {
                        let _ = tx.send(state);
                        ctx.request_repaint();
                    });
                }) {
                Ok(_) => Some(commands),
                Err(error) => {
                    view.message = localized!(
                        "Não foi possível iniciar o controlador: {error}",
                        "Could not start the controller: {error}"
                    );
                    None
                }
            }
        };
        view.cache = !verify && bluetooth::load_cache().is_ok_and(|cache| cache.enabled);
        Self {
            view,
            commands,
            curves: None,
            offline: false,
            capture: false,
            updates,
            art,
            controls: ui::Controls::default(),
            visual_check: verify.then(visual_check::VisualCheck::new),
            tray,
            quitting: false,
        }
    }

    /// Handles the tray menu and the shortcuts, and keeps the window alive in the tray when asked to.
    fn background(
        &mut self,
        ctx: &egui::Context,
        frame: &eframe::Frame,
    ) -> Option<bluetooth::Command> {
        let tray = self.tray.as_ref()?;
        let mut request = None;
        for event in tray.events.try_iter().collect::<Vec<_>>() {
            let ready = self.view.connected && !self.view.busy;
            match event {
                tray::Event::Show => {
                    tray::taskbar_button(frame, true);
                    ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                }
                tray::Event::Mode(mode) if ready => request = Some(bluetooth::Command::Mode(mode)),
                tray::Event::NextMode if ready => {
                    request = Some(bluetooth::Command::Mode(
                        self.controls.studio.next_mode(&self.view),
                    ))
                }
                tray::Event::Room(i) if ready => request = self.controls.studio.use_room(i),
                tray::Event::Equalizer => self.controls.studio.toggle_eq(),
                tray::Event::Quit => {
                    self.quitting = true;
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
                _ => {}
            }
        }
        let studio = &self.controls.studio;
        tray.update(tray::State {
            connected: self.view.connected,
            battery: self.view.battery,
            mode: self.view.mode,
            cycle: studio.cycle().to_vec(),
            rooms: std::array::from_fn(|i| studio.has_room(i)),
            eq: studio.eq_on(),
            shortcuts: studio.shortcuts(),
        });
        if ctx.input(|i| i.viewport().close_requested())
            && !self.quitting
            && studio.close_to_tray()
            && tray.ready()
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            // A hidden window stops working in eframe. A minimized one keeps rules and shortcuts alive.
            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
            tray::taskbar_button(frame, false);
        }
        if let Some(command) = request {
            self.controls.studio.manual_change();
            return Some(command);
        }
        let playing = self.controls.playing_app();
        self.controls
            .studio
            .automatic(playing.as_deref(), &self.view)
    }

    fn send(&mut self, command: bluetooth::Command) {
        if let Some(sender) = &self.commands {
            if sender.send(command).is_err() {
                self.commands = None;
                self.view.message = locale::strings().closed.into();
            } else {
                self.view.busy = true;
            }
        }
    }

    fn poll(&mut self) {
        while let Ok(state) = self.updates.try_recv() {
            self.view = state;
            // A newer state may follow at once, so keep the report outside the view.
            if let Some(report) = self.view.report.take() {
                self.controls.set_report(report);
            }
            if self.view.restored {
                if let Some(editor) = self.curves.as_mut() {
                    editor.reset();
                }
            }
            if let Some(data) = self.view.bank.take() {
                match curves::Editor::parse(&data) {
                    Ok(e) => self.curves = Some(e),
                    Err(err) => self.view.message = err,
                }
            }
        }
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        self.poll();
        if let Some(command) = self.background(ctx, frame) {
            self.send(command);
        }
        if self.commands.is_some() {
            self.controls.studio.sync(ctx);
        }
        self.controls.studio.window(ctx);
        if self.controls.video.as_mut().is_some_and(|v| v.window(ctx)) {
            self.controls.video = None;
        }
        if let Some(e) = &mut self.curves {
            if !self.offline {
                let mut closed = false;
                ctx.show_viewport_immediate(
                    egui::ViewportId::from_hash_of("kuba-anc-curves"),
                    egui::ViewportBuilder::default()
                        .with_title(text(
                            "Kuba Audio | Curvas de ANC no fone",
                            "Kuba Audio | Earbud ANC curves",
                        ))
                        .with_inner_size([1030., 810.])
                        .with_min_inner_size([390., 490.]),
                    |child, _| {
                        closed = e.show(child, Some(&self.view));
                    },
                );
                if closed {
                    self.curves = None;
                }
            } else {
                if self.capture {
                    if let Some(img) = ctx.input(|i| {
                        i.events.iter().find_map(|event| match event {
                            egui::Event::Screenshot { image, .. } => Some(image.clone()),
                            _ => None,
                        })
                    }) {
                        let bytes: Vec<_> = img.pixels.iter().flat_map(|p| p.to_array()).collect();
                        let _ = image::save_buffer(
                            "curvas-preview.png",
                            &bytes,
                            img.width() as u32,
                            img.height() as u32,
                            image::ColorType::Rgba8,
                        );
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    } else {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot);
                        ctx.request_repaint();
                    }
                }
                if e.show(ctx, None) {
                    if self.offline {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                    self.curves = None;
                }
                return;
            }
        }
        let mut action = ui::show(
            ctx,
            &self.art,
            &self.view,
            self.commands.is_none(),
            &mut self.controls,
        );
        if let Some(check) = self.visual_check.as_mut() {
            check.tick(ctx);
            return;
        }
        if let Some(editor) = &mut self.curves {
            if matches!(action, ui::Action::None) {
                if let Some(command) = editor.take_live(ctx, &self.view) {
                    action = ui::Action::Send(command);
                }
            } else {
                editor.stop_live();
            }
        }
        match action {
            ui::Action::Send(command) => {
                if matches!(command, bluetooth::Command::Advanced("curvas-anc"))
                    && self.curves.is_some()
                {
                    ctx.send_viewport_cmd_to(
                        egui::ViewportId::from_hash_of("kuba-anc-curves"),
                        egui::ViewportCommand::Focus,
                    );
                    return;
                }
                if matches!(
                    command,
                    bluetooth::Command::Apply(_)
                        | bluetooth::Command::Live(_, _)
                        | bluetooth::Command::Sides(_, false)
                        | bluetooth::Command::Room(_, _, false)
                        | bluetooth::Command::RestoreGains
                        | bluetooth::Command::RestoreAll
                ) && self.view.gains.iter().all(Option::is_some)
                    && !self.controls.studio.backup(&self.view)
                {
                    self.view.message = text(
                        "Não foi possível guardar os ganhos. Confira a leitura e a pasta local.",
                        "Could not back up gains. Check readings and local storage.",
                    )
                    .into();
                    return;
                }
                if !matches!(command, bluetooth::Command::Advanced(_)) {
                    self.controls.studio.manual_change();
                }
                self.send(command);
            }
            ui::Action::Open(address) => {
                if let Err(error) = open::that(address) {
                    self.view.message = error.to_string();
                }
            }
            ui::Action::Auri => {
                if let Err(error) = open::that(AURI_URL) {
                    self.view.message = localized!(
                        "Não foi possível abrir o equalizador Auri: {error}",
                        "Could not open the Auri equalizer: {error}"
                    );
                }
            }
            ui::Action::None => {}
        }
    }

    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [16.0 / 255.0, 14.0 / 255.0, 12.0 / 255.0, 1.0]
    }
}

impl Drop for App {
    fn drop(&mut self) {
        if let Some(sender) = &self.commands {
            self.controls.studio.finish();
            let _ = sender.send(bluetooth::Command::Shutdown);
        }
    }
}

fn run() -> eframe::Result {
    let icon = image::load_from_memory(include_bytes!("../assets/kuba-k.png"))
        .expect("valid embedded icon")
        .into_rgba8();
    let (width, height) = icon.dimensions();
    let advanced = std::env::args().any(|arg| arg == "--verificar-avancado");
    let verify = advanced || std::env::args().any(|arg| arg == "--verificar-visual");
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(locale::strings().title)
            .with_inner_size(if verify { [1312., 850.] } else { [1248., 800.] })
            .with_min_inner_size([320., 480.])
            .with_icon(egui::IconData {
                rgba: icon.into_raw(),
                width,
                height,
            }),
        ..Default::default()
    };
    eframe::run_native(
        locale::strings().title,
        options,
        Box::new(move |cc| {
            let benchmark = std::env::args().any(|arg| arg == "--benchmark-ui");
            let local =
                std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("--curvas"));
            let mut app = App::new(cc, verify || benchmark || local);
            if !local && !benchmark && !verify {
                app.controls.start_audio(&cc.egui_ctx);
            }
            if local {
                let path = std::env::args_os().nth(2).ok_or("Missing ANC file")?;
                if std::fs::metadata(&path)?.len() != 496 {
                    return Err("Invalid ANC size".into());
                }
                app.curves = Some(curves::Editor::parse(&std::fs::read(path)?)?);
                app.visual_check = None;
                app.offline = true;
                app.capture = std::env::args_os().nth(3).as_deref()
                    == Some(std::ffi::OsStr::new("--capturar-curvas"));
            }
            if advanced
                && std::env::args_os().nth(2).as_deref()
                    == Some(std::ffi::OsStr::new("--duas-janelas"))
            {
                let path = std::env::args_os().nth(3).ok_or("Missing bank")?;
                app.curves = Some(curves::Editor::parse(&std::fs::read(path)?)?);
                app.view.mode = Some(kuba_profile::Mode::Anc);
                app.view.connected = true;
                app.view.gains = [Some(-18.), Some(-1.)];
            }
            if benchmark {
                app.visual_check = None;
            }
            if advanced {
                app.controls = ui::Controls::advanced_preview();
                // Example: --aba=equalizador shows that area in the capture.
                let area =
                    std::env::args().find_map(|a| a.strip_prefix("--aba=").map(String::from));
                match area.as_deref() {
                    Some("transparencia") => app.controls.tab = ui::Tab::Transparency,
                    Some("equalizador") => app.controls.tab = ui::Tab::Equalizer,
                    Some("perfis") => app.controls.tab = ui::Tab::Profiles,
                    Some("experimental") => {
                        app.controls.experimental = true;
                        app.controls.scroll_to(1150.);
                    }
                    _ => {}
                }
                if app.curves.is_some() {
                    app.controls.preview_audio();
                }
                app.visual_check = Some(visual_check::VisualCheck::advanced());
            }
            Ok(Box::new(app))
        }),
    )
}

fn main() {
    let mut args = std::env::args_os().skip(1);
    if args.next().as_deref() == Some(std::ffi::OsStr::new("--controller")) {
        if let Err(error) = run_controller(args) {
            eprintln!("{error}");
            std::process::exit(1);
        }
        return;
    }
    if let Err(error) = run() {
        let message = localized!(
            "Não foi possível iniciar Kuba Audio.\n\n{error}",
            "Could not start Kuba Audio.\n\n{error}"
        );
        eprintln!("{message}");
        let _ = std::fs::write(std::env::temp_dir().join("KUBA_Audio_erro.txt"), message);
        std::process::exit(1);
    }
}

fn run_controller(
    mut args: impl Iterator<Item = std::ffi::OsString>,
) -> Result<(), Box<dyn std::error::Error>> {
    let action = args.next().ok_or(text(
        "Ação do Kuba Audio ausente.",
        "Missing Kuba Audio action.",
    ))?;
    let extra = args.next();
    controller::run_action(
        action
            .to_str()
            .ok_or(text("Ação inválida.", "Invalid action."))?,
        &bluetooth::data_root(),
        extra.as_deref().and_then(std::ffi::OsStr::to_str),
    )
}
