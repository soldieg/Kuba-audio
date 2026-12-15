//! Windows Classic status plus the project's validated ANC controller.
use crate::locale;
use mali2_inspector::localized;
use std::{
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process,
    sync::mpsc::{self, Receiver},
    time::{Duration, Instant},
};

use crate::{
    kuba_profile::{Gains, Mode, Profile, ProfileUpdate, Settings},
    kuba_windows_device as device, View,
};

#[derive(Clone, Copy, Debug)]
pub enum Command {
    Connect,
    Disconnect,
    Cache(bool),
    Mode(Mode),
    Apply([Option<f64>; 2]),
    RestoreGains,
    RestoreAll,
    Advanced(&'static str),
    Shutdown,
}

pub fn data_root() -> PathBuf {
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join("Kuba Mali 2")
}

fn cache_path() -> PathBuf {
    data_root().join("eq/cache_ajustes.json")
}

pub fn load_cache() -> std::io::Result<Settings> {
    let path = cache_path();
    let mut cache = Settings::load(&path)?;
    if !path.exists() {
        cache.enabled = std::fs::read_to_string(path.with_file_name("ultimo_preset.txt"))
            .ok()
            .and_then(|text| text.trim().parse::<usize>().ok())
            .is_some_and(|slot| slot <= 10);
    }
    Ok(cache)
}

fn call(path: &Path, command: &str, argument: Option<&str>) -> Result<String, String> {
    let out = process::Command::new(path)
        .arg("--controller")
        .arg(command)
        .args(argument)
        .creation_flags(0x08000000)
        .output()
        .map_err(|error| {
            localized!(
                "Controlador Windows indisponível: {error}",
                "Windows controller unavailable: {error}"
            )
        })?;
    let buffer = if out.status.success() {
        &out.stdout
    } else {
        &out.stderr
    };
    let text = String::from_utf8_lossy(buffer).trim().to_owned();
    if out.status.success() {
        Ok(text)
    } else {
        Err(text)
    }
}

fn apply(path: &Path, profile: Profile) -> Result<ProfileUpdate, String> {
    profile.gains.targets()?;
    let serialized = serde_json::to_string(&profile).map_err(|error| error.to_string())?;
    serde_json::from_str(&call(path, "reaplicar-perfil", Some(&serialized))?)
        .map_err(|error| error.to_string())
}

fn read_gains(path: &Path) -> Result<Gains, String> {
    serde_json::from_str(&call(path, "ler-perfil-ganhos", None)?).map_err(|error| error.to_string())
}

fn display_pair(pair: Option<[f32; 2]>) -> Option<f64> {
    let [left, right] = pair?;
    if !left.is_finite() || !right.is_finite() || left <= 0.0 || right <= 0.0 {
        return None;
    }
    let left = 20.0 * f64::from(left).log10();
    let right = 20.0 * f64::from(right).log10();
    ((left - right).abs() <= 0.01).then_some((left * 100.0).round() / 100.0)
}

fn draft_gain(
    value: Option<f64>,
    original_db: f64,
    original_linear: f32,
    max: f64,
) -> Result<Option<[f32; 2]>, String> {
    let Some(value) = value else { return Ok(None) };
    if !(-30.0..=max).contains(&value) {
        return Err(format!("{} {max} dB.", locale::strings().gain_range));
    }
    let linear = if value == original_db {
        original_linear
    } else {
        10f32.powf(value as f32 / 20.0)
    };
    Ok(Some([linear; 2]))
}

fn mode_action(mode: Mode) -> &'static str {
    match mode {
        Mode::Normal => "normal",
        Mode::Anc => "anc",
        Mode::Transparency => "transparencia",
    }
}

struct Worker {
    path: PathBuf,
    view: View,
    live: Gains,
    cache: Settings,
}

impl Worker {
    fn persist_state(&mut self) -> Result<(), String> {
        if self.cache.enabled {
            let mut next = self.cache.clone();
            next.profile.gains.merge(self.live);
            next.profile.mode = self.view.mode.or(next.profile.mode);
            next.save(&cache_path()).map_err(|error| {
                localized!("Cache de ajustes: {error}", "Saved settings: {error}")
            })?;
            self.cache = next;
        }
        Ok(())
    }

    fn set_gains(&mut self, gains: Gains, reset_draft: bool) {
        self.live.merge(gains);
        self.view.gains = [
            display_pair(self.live.anc),
            display_pair(self.live.transparency),
        ];
        if reset_draft {
            self.view.gain_revision = self.view.gain_revision.wrapping_add(1);
        }
    }

    fn read_battery(&mut self) {
        let result = self.view.connected.then(device::battery).flatten();
        self.view.battery = result.as_ref().map(|b| b.percent);
        self.view.battery_at = result.and_then(|b| b.timestamp_utc);
    }
    fn observe(&mut self, publish: &impl Fn(View)) {
        let Ok(connected) = device::connected() else {
            return;
        };
        if connected == self.view.connected {
            return;
        }
        self.view.connected = connected;
        self.view.mode = None;
        self.view.battery = None;
        self.view.battery_at = None;
        self.view.gains = [None; 2];
        self.live = Gains::default();
        self.view.gain_revision = self.view.gain_revision.wrapping_add(1);
        publish(self.view.clone());
        if !connected {
            return;
        }
        self.read_battery();
        let should_restore = self.cache.enabled && !self.cache.profile.is_empty();
        if should_restore {
            match apply(&self.path, self.cache.profile) {
                Ok(result) => {
                    self.view.mode = result.profile.mode;
                    self.set_gains(result.profile.gains, false);
                    self.view.message = result.display;
                }
                Err(error) => {
                    self.view.message =
                        localized!("Cache de ajustes: {error}", "Saved settings: {error}")
                }
            }
        }
        match read_gains(&self.path) {
            Ok(gains) => {
                self.set_gains(gains, false);
                if self.cache.enabled && !should_restore {
                    if let Err(error) = self.persist_state() {
                        self.view.message = error;
                    }
                }
            }
            Err(error) if self.view.message.is_empty() => self.view.message = error,
            Err(_) => {}
        }
    }

    fn command(&mut self, command: Command, publish: &impl Fn(View)) -> Result<(), String> {
        match command {
            Command::Disconnect => {
                if !self.view.connected {
                    return Ok(());
                }
                let requested = device::disconnect().is_ok();
                for _ in 0..10 {
                    std::thread::sleep(Duration::from_millis(150));
                    if matches!(device::connected(), Ok(false)) {
                        self.observe(publish);
                        self.view.message = String::new();
                        return Ok(());
                    }
                    if !requested {
                        break;
                    }
                }
                open::that("ms-settings:bluetooth").map_err(|e| e.to_string())?;
                self.view.message = localized!(
                    "Selecione Desconectar no Mali 2. O pareamento será mantido.",
                    "Choose Disconnect on Mali 2. Pairing will be kept."
                );
            }
            Command::Connect => {
                if !matches!(device::connected(), Ok(true))
                    && call(&self.path, "info", None).is_err()
                {
                    open::that("ms-settings:bluetooth").map_err(|error| error.to_string())?;
                    self.view.message = locale::strings().pair.into();
                }
                self.observe(publish);
            }
            Command::Cache(enabled) => {
                let cache = Settings {
                    enabled,
                    profile: if enabled {
                        Profile {
                            mode: self.view.mode,
                            gains: self.live,
                        }
                    } else {
                        Profile::default()
                    },
                };
                cache.save(&cache_path()).map_err(|error| {
                    localized!("Cache de ajustes: {error}", "Saved settings: {error}")
                })?;
                self.cache = cache;
                self.view.cache = enabled;
            }
            Command::Mode(mode) => {
                self.view.message = call(&self.path, mode_action(mode), None)?;
                self.view.mode = Some(mode);
                self.persist_state()?;
            }
            Command::Apply([anc, transparency]) => {
                let gains = Gains {
                    anc: draft_gain(anc, -18.0, f32::from_bits(0x3E00E9F9), 3.0)?,
                    transparency: draft_gain(transparency, -6.0, f32::from_bits(0x3F004DCE), 0.0)?,
                };
                let update = apply(&self.path, Profile { gains, mode: None })?;
                self.view.message = update.display;
                self.set_gains(update.profile.gains, true);
                self.persist_state()?;
            }
            Command::RestoreGains | Command::RestoreAll => {
                let all = matches!(command, Command::RestoreAll);
                let result = call(
                    &self.path,
                    if all { "restaurar-fone" } else { "restaurar" },
                    Some("--resultado-perfil"),
                )
                .and_then(|text| {
                    serde_json::from_str::<ProfileUpdate>(&text).map_err(|error| error.to_string())
                });
                self.view.message = match result {
                    Ok(update) => {
                        self.view.restored = true;
                        self.view.mode = update.profile.mode.or(self.view.mode);
                        self.set_gains(update.profile.gains, true);
                        match self.persist_state() {
                            Ok(()) => update.display,
                            Err(error) => format!("{}\n{error}", update.display),
                        }
                    }
                    Err(error) => localized!("Fone: {error}", "Earbuds: {error}"),
                };
            }
            Command::Advanced("curvas-anc") => {
                self.view.bank = Some(crate::controller::read_curve_bank()?);
                self.view.message = mali2_inspector::language::text(
                    "Filtros lidos. Simulação local.",
                    "Filters read. Local preview.",
                )
                .into();
            }
            Command::Advanced("battery") => {
                self.observe(publish);
                self.read_battery();
                self.view.message = if self.view.battery.is_some() {
                    locale::strings().refresh_ok
                } else {
                    locale::strings().no_battery
                }
                .into();
            }
            Command::Advanced("ganhos") => {
                let report = call(&self.path, "ganhos", None)?;
                let gains = read_gains(&self.path)?;
                self.view.message = report;
                self.set_gains(gains, false);
                self.persist_state()?;
            }
            Command::Advanced(
                command @ ("info" | "exportar-anc" | "media" | "prev" | "toggle" | "next"
                | "volume-down" | "volume-up"),
            ) => {
                self.view.message = call(&self.path, command, None)?;
            }
            Command::Advanced(_) | Command::Shutdown => {}
        }
        Ok(())
    }
}

pub fn worker(rx: Receiver<Command>, publish: impl Fn(View)) {
    let mut view = View::default();
    let cache = load_cache().unwrap_or_else(|error| {
        view.message = localized!("Cache de ajustes: {error}", "Saved settings: {error}");
        Settings::default()
    });
    view.cache = cache.enabled;
    let path = match std::env::current_exe() {
        Ok(path) => path,
        Err(error) => {
            view.message = localized!(
                "Controlador Windows indisponível: {error}",
                "Windows controller unavailable: {error}"
            );
            publish(view);
            return;
        }
    };
    let mut worker = Worker {
        path,
        view,
        live: Gains::default(),
        cache,
    };
    let mut battery_timer = Instant::now();
    loop {
        worker.observe(&publish);
        if worker.view.connected && battery_timer.elapsed() >= Duration::from_secs(15) {
            worker.read_battery();
            battery_timer = Instant::now();
        }
        publish(worker.view.clone());
        worker.view.bank = None;
        worker.view.restored = false;
        match rx.recv_timeout(Duration::from_secs(2)) {
            Ok(Command::Shutdown) | Err(mpsc::RecvTimeoutError::Disconnected) => break,
            Ok(command) => {
                worker.view.connecting = matches!(command, Command::Connect);
                worker.view.busy = true;
                publish(worker.view.clone());
                if let Err(error) = worker.command(command, &publish) {
                    worker.view.message = error;
                }
                worker.view.connecting = false;
                worker.view.busy = false;
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
        }
    }
}
