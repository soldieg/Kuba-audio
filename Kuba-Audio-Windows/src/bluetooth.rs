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
    /// ANC and transparency gains with left and right. The last value marks a temporary change.
    Sides([Option<[f64; 2]>; 2], bool),
    /// Mode and gains of a saved profile. The last value marks a temporary change.
    Room(Option<Mode>, [[f64; 2]; 2], bool),
    /// Windows reported a connection change.
    Wake,
    Live(Mode, f64),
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
    let [l, r] = display_sides(pair)?;
    (l == r).then_some(l)
}

fn display_sides(pair: Option<[f32; 2]>) -> Option<[f64; 2]> {
    let pair = pair?;
    if !pair.iter().all(|v| v.is_finite() && *v > 0.0) {
        return None;
    }
    Some(pair.map(|v| (20.0 * f64::from(v).log10() * 100_000.).round() / 100_000. + 0.))
}

const ANC_ORIGINAL: (f64, f32, f64) = (-18., f32::from_bits(0x3E00E9F9), 3.);
const TRANS_ORIGINAL: (f64, f32, f64) = (-6., f32::from_bits(0x3F004DCE), 0.);

fn side_gains([anc, trans]: [Option<[f64; 2]>; 2]) -> Result<Gains, String> {
    let convert = |pair: Option<[f64; 2]>, (db, linear, max)| -> Result<_, String> {
        let Some([l, r]) = pair else { return Ok(None) };
        let one = |v| draft_gain(Some(v), db, linear, max).map(|p| p.map(|p| p[0]));
        Ok(one(l)?.zip(one(r)?).map(|(l, r)| [l, r]))
    };
    Ok(Gains {
        anc: convert(anc, ANC_ORIGINAL)?,
        transparency: convert(trans, TRANS_ORIGINAL)?,
    })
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
        10f64.powf(value / 20.0) as f32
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
        self.view.sides = [
            display_sides(self.live.anc),
            display_sides(self.live.transparency),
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
        self.view.sides = [None; 2];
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
                    // The restore already read every gain back.
                    if self.view.sides.iter().all(Option::is_some) {
                        return;
                    }
                }
                Err(error) => {
                    self.view.message =
                        localized!("Cache de ajustes: {error}", "Saved settings: {error}")
                }
            }
        }
        match read_gains(&self.path).or_else(|error| {
            std::thread::sleep(Duration::from_millis(650));
            if matches!(device::connected(), Ok(true)) {
                read_gains(&self.path)
            } else {
                Err(error)
            }
        }) {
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

    fn apply_profile(&mut self, profile: Profile, temporary: bool) -> Result<(), String> {
        let update = apply(&self.path, profile)?;
        self.view.message = update.display;
        self.view.mode = update.profile.mode.or(self.view.mode);
        self.set_gains(update.profile.gains, true);
        if temporary {
            Ok(())
        } else {
            self.persist_state()
        }
    }

    /// Complete check of one unit, as text. It has no address, serial number or user name.
    fn diagnose(&mut self) -> String {
        const FILTERS: &str = "3033b93cb5114f51";
        let mut out = vec![format!(
            "Kuba Audio {} (Windows)",
            env!("CARGO_PKG_VERSION")
        )];
        let mut line = |name: &str, result: Result<String, String>| match result {
            Ok(text) => out.push(format!("[ok] {name}: {}", text.replace('\n', "\n     "))),
            Err(error) => out.push(format!("[x] {name}: {error}")),
        };
        line(
            "Bluetooth",
            match device::connected() {
                Ok(true) => Ok("connected".into()),
                Ok(false) => Err("disconnected".into()),
                Err(error) => Err(error.message()),
            },
        );
        line(
            "Stereo output",
            mali2_inspector::windows_controls::stereo_level()
                .map(|(_, _, default)| format!("found, default={default}"))
                .map_err(|error| error.to_string()),
        );
        line(
            "Battery",
            device::battery()
                .map(|b| format!("{}%", b.percent))
                .ok_or("not reported by Windows".into()),
        );
        line("Earbuds", call(&self.path, "info", None));
        line("Gains", call(&self.path, "ganhos", None));
        line(
            "ANC filters",
            crate::controller::read_curve_bank().map(|bank| {
                use sha2::Digest;
                let hash: String = sha2::Sha256::digest(&bank)[..8]
                    .iter()
                    .map(|b| format!("{b:02x}"))
                    .collect();
                let same = if hash == FILTERS {
                    "same as"
                } else {
                    "DIFFERENT from"
                };
                format!("{hash}, {same} the reference unit")
            }),
        );
        match self.view.mode {
            // Without a known mode the test could not put the old one back.
            None => line(
                "Modes",
                Ok("skipped: choose a mode in the app first".into()),
            ),
            Some(mode) => {
                let tested = [Mode::Normal, Mode::Anc, Mode::Transparency, mode]
                    .into_iter()
                    .map(|m| call(&self.path, mode_action(m), None))
                    .collect::<Vec<_>>();
                line(
                    "Modes",
                    tested
                        .into_iter()
                        .collect::<Result<Vec<_>, _>>()
                        .map(|_| "3 confirmed".into()),
                );
            }
        }
        out.join("\n")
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
                // Serial connectivity alone does not establish an audio route.
                if !matches!(device::connected(), Ok(true))
                    || mali2_inspector::windows_controls::stereo_level().is_err()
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
            Command::Live(mode, db) => {
                if !self.view.connected || !matches!(device::connected(), Ok(true)) {
                    return Err(localized!("Mali 2 desconectado.", "Mali 2 disconnected."));
                }
                let gains = match mode {
                    Mode::Anc if (-24.0..=-12.0).contains(&db) => Gains {
                        anc: draft_gain(Some(db), -18., f32::from_bits(0x3E00E9F9), 3.)?,
                        transparency: None,
                    },
                    Mode::Transparency if (-12.0..=0.0).contains(&db) => Gains {
                        transparency: draft_gain(Some(db), -6., f32::from_bits(0x3F004DCE), 0.)?,
                        anc: None,
                    },
                    _ => return Err(locale::strings().gain_range.into()),
                };
                let update = apply(
                    &self.path,
                    Profile {
                        gains,
                        mode: Some(mode),
                    },
                )?;
                self.view.message = update.display;
                self.view.mode = update.profile.mode;
                self.set_gains(update.profile.gains, true);
                if self.view.mode.is_some() {
                    self.persist_state()?;
                }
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
            Command::Sides(sides, temporary) => {
                let profile = Profile {
                    gains: side_gains(sides)?,
                    mode: None,
                };
                self.apply_profile(profile, temporary)?;
            }
            Command::Room(mode, [anc, trans], temporary) => {
                let profile = Profile {
                    gains: side_gains([Some(anc), Some(trans)])?,
                    mode,
                };
                self.apply_profile(profile, temporary)?;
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
                    "Filtros lidos. Ganho uniforme disponível no editor.",
                    "Filters read. Uniform gain available in editor.",
                )
                .into();
            }
            Command::Advanced("diagnostico") => {
                self.view.report = Some(self.diagnose());
                self.view.message =
                    mali2_inspector::language::text("Diagnóstico pronto.", "Diagnostics ready.")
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
                command @ ("info" | "exportar-anc" | "media" | "prev" | "toggle" | "next"),
            ) => {
                self.view.message = call(&self.path, command, None)?;
            }
            Command::Advanced(_) | Command::Wake | Command::Shutdown => {}
        }
        Ok(())
    }
}

pub fn worker(rx: Receiver<Command>, wake: mpsc::Sender<Command>, publish: impl Fn(View)) {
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
    let mut watch = None;
    loop {
        // Windows reports the connection at once. The timeout below is only the safety net.
        if watch.is_none() {
            let wake = wake.clone();
            watch = device::watch_connection(move |_| {
                let _ = wake.send(Command::Wake);
            })
            .ok();
        }
        worker.observe(&publish);
        if worker.view.connected && battery_timer.elapsed() >= Duration::from_secs(15) {
            worker.read_battery();
            battery_timer = Instant::now();
        }
        publish(worker.view.clone());
        worker.view.bank = None;
        worker.view.restored = false;
        worker.view.report = None;
        match rx.recv_timeout(Duration::from_secs(2)) {
            Ok(Command::Shutdown) | Err(mpsc::RecvTimeoutError::Disconnected) => break,
            Ok(Command::Wake) => {}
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

#[cfg(test)]
mod gain_tests {
    use super::*;

    #[test]
    fn verified_gain_bytes_survive_reconnect_cache() {
        let gains = Gains {
            anc: draft_gain(Some(-19.00001), -18., f32::from_bits(0x3E00E9F9), 3.).unwrap(),
            transparency: draft_gain(Some(-1.00001), -6., f32::from_bits(0x3F004DCE), 0.).unwrap(),
        };
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("gains.json");
        let cache = Settings {
            enabled: true,
            profile: Profile {
                mode: Some(Mode::Transparency),
                gains,
            },
        };
        cache.save(&path).unwrap();
        let read = Settings::load(&path).unwrap();
        assert_eq!(cache, read);
        let targets = read.profile.gains.targets().unwrap();
        assert_eq!(
            targets
                .iter()
                .map(|(id, v)| (*id, v.to_bits()))
                .collect::<Vec<_>>(),
            vec![
                (0x14, 0x3DE5CA03),
                (0x58, 0x3DE5CA03),
                (0x44, 0x3F6428F4),
                (0x5A, 0x3F6428F4)
            ]
        );
    }

    #[test]
    fn five_decimals_match_device_and_survive_profile() {
        for (target, original, bits, max) in [
            (-19.00001, -18., 0x3E00E9F9, 3.),
            (-1.00001, -6., 0x3F004DCE, 0.),
            (-30., -18., 0x3E00E9F9, 3.),
            (3., -18., 0x3E00E9F9, 3.),
        ] {
            let pair = draft_gain(Some(target), original, f32::from_bits(bits), max).unwrap();
            assert_eq!(display_pair(pair), Some(target));
            let g = Gains {
                anc: pair,
                transparency: None,
            };
            g.targets().unwrap();
            let saved = serde_json::to_string(&g).unwrap();
            assert_eq!(serde_json::from_str::<Gains>(&saved).unwrap(), g);
        }
        assert_eq!(display_pair(Some([0.11220185, 0.11220171])), None);
        assert_eq!(display_pair(Some([0.8912499; 2])), Some(-1.00001));
    }

    #[test]
    fn each_side_keeps_its_own_gain() {
        let gains = side_gains([Some([-18., -20.00001]), None]).unwrap();
        assert_eq!(gains.anc.unwrap()[0].to_bits(), 0x3E00E9F9);
        assert_eq!(display_sides(gains.anc), Some([-18., -20.00001]));
        assert_eq!(display_pair(gains.anc), None);
        assert!(gains.transparency.is_none());
        assert!(side_gains([None, Some([0., 0.5])]).is_err());
        assert!(side_gains([Some([f64::NAN, 0.]), None]).is_err());
    }
}
