#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod bluetooth;
#[allow(dead_code)]
#[path = "../../Investigacao_Firmware_Mali2/Aplicativo_Windows/src/bin/kuba_mali2_ctrl.rs"]
mod controller;
mod curves;
mod layout;
mod levels;
mod locale;
mod record;
mod studio;
mod ui;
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
    gains: [Option<f64>; 2],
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
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>, verify: bool) -> Self {
        let ctx = cc.egui_ctx.clone();
        ui::configure_fonts(&ctx);
        let art = ui::Art::new(&ctx);
        let (commands, rx) = mpsc::channel();
        let (tx, updates) = mpsc::channel();
        let mut view = View::default();
        let commands = if verify {
            None
        } else {
            match std::thread::Builder::new()
                .name("cuba-classic".into())
                .spawn(move || {
                    bluetooth::worker(rx, |state| {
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
        }
    }

    fn poll(&mut self) {
        while let Ok(state) = self.updates.try_recv() {
            self.view = state;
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
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll();
        self.controls.studio.window(ctx);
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
                        closed = e.show(child, false);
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
                if e.show(ctx, self.offline) {
                    if self.offline {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                    self.curves = None;
                }
                return;
            }
        }
        let action = ui::show(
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
                if let Some(sender) = &self.commands {
                    if sender.send(command).is_err() {
                        self.commands = None;
                        self.view.message = locale::strings().closed.into();
                    } else {
                        self.view.busy = true;
                    }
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
