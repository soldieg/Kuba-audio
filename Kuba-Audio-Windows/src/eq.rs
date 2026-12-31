//! Music EQ curves and their output through Equalizer APO. Nothing here is written to the earbuds.
use serde::{Deserialize, Serialize};
use std::{
    fs, io,
    path::{Path, PathBuf},
};

pub const LIMIT: f64 = 12.0;
pub const SITE: &str = "https://sourceforge.net/projects/equalizerapo/";
const FILE: &str = "kuba_mali2.txt";
const HZ_10: [f64; 10] = [
    31.25, 62.5, 125., 250., 500., 1000., 2000., 4000., 8000., 16000.,
];
const HZ_15: [f64; 15] = [
    25., 40., 63., 100., 160., 250., 400., 630., 1000., 1600., 2500., 4000., 6300., 10000., 16000.,
];
pub const HZ_31: [f64; 31] = [
    20., 25., 31.5, 40., 50., 63., 80., 100., 125., 160., 200., 250., 315., 400., 500., 630., 800.,
    1000., 1250., 1600., 2000., 2500., 3150., 4000., 5000., 6300., 8000., 10000., 12500., 16000.,
    20000.,
];
pub const FACTORY: [[i8; 10]; 6] = [
    [0; 10],
    [5, 4, 3, 1, 0, 0, 0, 0, 0, 0],
    [-2, -2, -1, 0, 1, 3, 3, 1, 0, 0],
    [-2, 0, 2, 4, -2, -2, 0, 0, 4, 4],
    [0, 0, 0, 4, 4, 4, 0, 2, 3, 4],
    [4, 3, 1, 0, -1, 0, 2, 2, 1, 1],
];

/// Centre frequencies for a number of bands. Only 10, 15 and 31 exist.
pub fn centres(bands: usize) -> Option<&'static [f64]> {
    match bands {
        10 => Some(&HZ_10),
        15 => Some(&HZ_15),
        31 => Some(&HZ_31),
        _ => None,
    }
}

pub fn hz_label(hz: f64) -> String {
    if hz >= 1000. {
        format!("{}k", (hz / 10.).round() / 100.)
    } else if hz == 31.25 || hz == 62.5 {
        format!("{}", hz.floor())
    } else {
        format!("{hz}")
    }
}

/// Reads a value between known points on a logarithmic frequency axis.
pub fn interpolate(points: &[f64], values: &[f64], hz: f64) -> f64 {
    if hz <= points[0] {
        return values[0];
    }
    for i in 1..points.len() {
        if hz <= points[i] {
            let at = (hz / points[i - 1]).ln() / (points[i] / points[i - 1]).ln();
            return values[i - 1] + (values[i] - values[i - 1]) * at;
        }
    }
    values[values.len() - 1]
}

pub fn tidy(db: f64) -> f64 {
    (db.clamp(-LIMIT, LIMIT) * 100.).round() / 100. + 0.
}

/// One gain list for each ear plus the balance in dB. Positive balance favours the right ear.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Curve {
    pub l: Vec<f64>,
    pub r: Vec<f64>,
    #[serde(default)]
    pub bal: f64,
}

impl Default for Curve {
    fn default() -> Self {
        Self::both(vec![0.; 10])
    }
}

impl Curve {
    pub fn both(gains: Vec<f64>) -> Self {
        Self {
            r: gains.clone(),
            l: gains,
            bal: 0.,
        }
    }
    pub fn factory(index: usize, bands: usize) -> Self {
        Self::both(FACTORY[index].map(f64::from).to_vec()).resized(bands)
    }
    pub fn valid(&self) -> bool {
        centres(self.l.len()).is_some()
            && self.l.len() == self.r.len()
            && self
                .l
                .iter()
                .chain(&self.r)
                .chain([&self.bal])
                .all(|v| (-LIMIT..=LIMIT).contains(v))
    }
    pub fn resized(&self, bands: usize) -> Self {
        let (Some(from), Some(to)) = (centres(self.l.len()), centres(bands)) else {
            return self.clone();
        };
        if from.len() == to.len() {
            return self.clone();
        }
        let resize = |gains: &[f64]| {
            to.iter()
                .map(|&hz| tidy(interpolate(from, gains, hz)))
                .collect()
        };
        Self {
            l: resize(&self.l),
            r: resize(&self.r),
            bal: self.bal,
        }
    }
    /// Accepts a curve exported by either app, or a plain list of 10, 15 or 31 gains.
    pub fn parse(text: &str) -> Option<Self> {
        serde_json::from_str::<Vec<f64>>(text)
            .map(Self::both)
            .or_else(|_| serde_json::from_str(text))
            .ok()
            .filter(Self::valid)
    }
    pub fn json(&self) -> String {
        if self.l == self.r && self.bal == 0. {
            serde_json::to_string(&self.l)
        } else {
            serde_json::to_string(self)
        }
        .unwrap_or_default()
    }

    /// Equalizer APO commands for this curve, limited to the Mali 2 output.
    fn commands(&self) -> String {
        let hz = centres(self.l.len()).unwrap_or(&HZ_10);
        // Both ears go down by the largest boost, so the EQ never clips.
        let headroom = self.l.iter().chain(&self.r).fold(0., |a: f64, b| a.max(*b));
        let mut out = String::from(
            "# Kuba Audio: this file is rewritten by the app.\r\nDevice: Kuba Mali 2\r\n",
        );
        for (name, gains, balance) in [
            ("L", &self.l, self.bal.max(0.)),
            ("R", &self.r, (-self.bal).max(0.)),
        ] {
            let points = hz
                .iter()
                .zip(gains)
                .map(|(hz, db)| format!("{hz} {db}"))
                .collect::<Vec<_>>()
                .join("; ");
            out += &format!(
                "Channel: {name}\r\nPreamp: {} dB\r\nGraphicEQ: {points}\r\n",
                -(headroom + balance) + 0.
            );
        }
        out + "Channel: all\r\nDevice: all\r\n"
    }
}

/// Folder where Equalizer APO reads its settings, when it is installed.
pub fn folder() -> Option<PathBuf> {
    use windows::{
        core::w,
        Win32::System::Registry::{RegGetValueW, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ},
    };
    let mut text = [0u16; 512];
    let mut size = std::mem::size_of_val(&text) as u32;
    unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            w!("SOFTWARE\\EqualizerAPO"),
            w!("ConfigPath"),
            RRF_RT_REG_SZ,
            None,
            Some(text.as_mut_ptr().cast()),
            Some(&mut size),
        )
    }
    .ok()
    .ok()?;
    let end = text.iter().position(|c| *c == 0)?;
    Some(PathBuf::from(String::from_utf16_lossy(&text[..end]))).filter(|path| path.is_dir())
}

/// Writes the curve, or an empty file when the EQ is off. Other Equalizer APO settings stay as they are.
pub fn write(folder: &Path, curve: Option<&Curve>) -> io::Result<()> {
    let text = curve.map_or_else(|| "# Kuba Audio: EQ off\r\n".into(), Curve::commands);
    let path = folder.join(FILE);
    if curve.is_none() && !path.exists() {
        return Ok(());
    }
    if fs::read_to_string(&path).ok().as_deref() != Some(&text) {
        fs::write(&path, text)?;
    }
    if curve.is_none() {
        return Ok(());
    }
    let main = folder.join("config.txt");
    let mut config = match fs::read(&main) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == io::ErrorKind::NotFound => Vec::new(),
        Err(error) => return Err(error),
    };
    let include = format!("Include: {FILE}");
    if String::from_utf8_lossy(&config)
        .lines()
        .any(|line| line.trim() == include)
    {
        return Ok(());
    }
    let copy = folder.join("config.antes-do-kuba.txt");
    if !config.is_empty() && !copy.exists() {
        fs::write(copy, &config)?;
    }
    config.extend(format!("\r\n{include}\r\n").bytes());
    fs::write(main, config)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layouts_resize_and_reject_bad_curves() {
        let bass = Curve::factory(1, 10);
        assert_eq!(bass.l[0], 5.);
        for bands in [10, 15, 31] {
            let curve = bass.resized(bands);
            assert!(curve.valid());
            assert_eq!(curve.l.len(), bands);
        }
        assert!(FACTORY
            .iter()
            .enumerate()
            .all(|(i, _)| Curve::factory(i, 31).valid()));
        for bad in [
            "[1,2]",
            "[13,0,0,0,0,0,0,0,0,0]",
            "x",
            r#"{"l":[1],"r":[1],"bal":0}"#,
        ] {
            assert!(Curve::parse(bad).is_none(), "{bad}");
        }
        let mut own = bass.clone();
        own.r[3] = -2.25;
        own.bal = 1.5;
        assert_eq!(Curve::parse(&own.json()), Some(own));
        assert_eq!(Curve::parse(&bass.json()), Some(bass));
    }

    #[test]
    fn output_keeps_headroom_and_other_settings() {
        let dir = tempfile::tempdir().unwrap();
        let main = dir.path().join("config.txt");
        fs::write(&main, "Preamp: -3 dB\r\n").unwrap();
        write(dir.path(), None).unwrap();
        assert!(!dir.path().join(FILE).exists(), "nothing to turn off yet");
        let mut curve = Curve::factory(1, 10);
        curve.bal = 2.;
        write(dir.path(), Some(&curve)).unwrap();
        write(dir.path(), Some(&curve)).unwrap();
        let config = fs::read_to_string(&main).unwrap();
        assert!(config.starts_with("Preamp: -3 dB\r\n"));
        assert_eq!(config.matches("Include: kuba_mali2.txt").count(), 1);
        let copy = fs::read_to_string(dir.path().join("config.antes-do-kuba.txt")).unwrap();
        assert_eq!(copy, "Preamp: -3 dB\r\n");
        let text = fs::read_to_string(dir.path().join(FILE)).unwrap();
        assert!(text.contains("Device: Kuba Mali 2\r\nChannel: L\r\nPreamp: -7 dB\r\n"));
        assert!(text.contains("Channel: R\r\nPreamp: -5 dB\r\nGraphicEQ: 31.25 5; 62.5 4;"));
        write(dir.path(), None).unwrap();
        assert!(!fs::read_to_string(dir.path().join(FILE))
            .unwrap()
            .contains("GraphicEQ"));
    }
}
