#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod bluetooth;
#[allow(dead_code)]
#[path = "../../Investigacao_Firmware_Mali2/Aplicativo_Windows/src/bin/kuba_mali2_ctrl.rs"]
mod controller;
mod layout;
mod ui;
mod visual_check;

use eframe::egui;
use mali2_inspector::{kuba_profile, kuba_windows_device};
use std::{sync::mpsc, time::Instant};

const AURI_URL: &str = "https://equalizador.kuba.audio/";

#[derive(Clone, Debug, Default)]
pub(crate) struct View {
    connected: bool,
    busy: bool,
    cache: bool,
    battery: Option<u32>,
    mode: Option<kuba_profile::Mode>,
    gains: [Option<f64>; 2],
    gain_revision: u64,
    message: String,
}

struct App {
    view: View,
    connected_at: Option<Instant>,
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
                    view.message = format!("Não foi possível iniciar o controlador: {error}");
                    None
                }
            }
        };
        view.cache = !verify && bluetooth::load_cache().is_ok_and(|cache| cache.enabled);
        Self {
            view,
            connected_at: None,
            commands,
            updates,
            art,
            controls: ui::Controls::default(),
            visual_check: verify.then(visual_check::VisualCheck::new),
        }
    }

    fn poll(&mut self) {
        while let Ok(state) = self.updates.try_recv() {
            if state.connected != self.view.connected {
                self.connected_at = state.connected.then(Instant::now);
            }
            self.view = state;
        }
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll();
        self.art.update_product(ctx, self.connected_at);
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
                if let Some(sender) = &self.commands {
                    if sender.send(command).is_err() {
                        self.commands = None;
                        self.view.message = "Controlador encerrado.".into();
                    } else {
                        self.view.busy = true;
                    }
                }
            }
            ui::Action::Auri => {
                if let Err(error) = open::that(AURI_URL) {
                    self.view.message =
                        format!("Não foi possível abrir o equalizador Auri: {error}");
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
            .with_title("Kuba Mali 2 | Controles de áudio")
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
        "Kuba Mali 2 | Controles de áudio",
        options,
        Box::new(move |cc| {
            let mut app = App::new(cc, verify);
            if advanced {
                app.controls = ui::Controls::advanced_preview();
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
        let message = format!("Não foi possível iniciar Kuba Mali 2.\n\n{error}");
        eprintln!("{message}");
        let _ = std::fs::write(std::env::temp_dir().join("KUBA_Audio_erro.txt"), message);
        std::process::exit(1);
    }
}

fn run_controller(
    mut args: impl Iterator<Item = std::ffi::OsString>,
) -> Result<(), Box<dyn std::error::Error>> {
    let action = args.next().ok_or("Ação do Kuba Audio ausente.")?;
    let extra = args.next();
    controller::run_action(
        action.to_str().ok_or("Ação inválida.")?,
        &bluetooth::data_root(),
        extra.as_deref().and_then(std::ffi::OsStr::to_str),
    )
}
