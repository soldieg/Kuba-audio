//! Preferências locais para restaurar controles de uso normal do Mali 2.
use crate::{language::text, localized};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::{self, Write},
    path::Path,
};

pub const ANC_IDS: [u32; 2] = [0x14, 0x58];
pub const TRANSPARENCY_IDS: [u32; 2] = [0x44, 0x5A];
pub const MIN_DB: f64 = -30.0;
pub const MAX_ANC_DB: f64 = 3.0;
pub const MAX_TRANSPARENCY_DB: f64 = 0.0;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    Normal,
    Anc,
    Transparency,
}

impl Mode {
    pub fn from_action(action: &str) -> Option<Self> {
        match action {
            "normal" => Some(Self::Normal),
            "anc" => Some(Self::Anc),
            "transparencia" => Some(Self::Transparency),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Normal => "Normal",
            Self::Anc => text("Cancelamento", "Noise cancellation"),
            Self::Transparency => text("Transparência", "Transparency"),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Gains {
    pub anc: Option<[f32; 2]>,
    pub transparency: Option<[f32; 2]>,
}

impl Gains {
    pub fn targets(self) -> Result<Vec<(u32, f32)>, String> {
        let mut targets = Vec::with_capacity(4);
        for (ids, values, max) in [
            (ANC_IDS, self.anc, MAX_ANC_DB),
            (TRANSPARENCY_IDS, self.transparency, MAX_TRANSPARENCY_DB),
        ] {
            let range = (10f32.powf(MIN_DB as f32 / 20.0))..=(10f32.powf(max as f32 / 20.0));
            if let Some(values) = values {
                if !values.iter().all(|value| range.contains(value)) {
                    return Err(localized!("Perfil contém ganho fora da faixa de {MIN_DB} a {max} dB.", "Profile gain outside the range of {MIN_DB} to {max} dB."
                    ));
                }
                targets.extend(ids.into_iter().zip(values));
            }
        }
        Ok(targets)
    }

    pub fn merge(&mut self, update: Self) {
        self.anc = update.anc.or(self.anc);
        self.transparency = update.transparency.or(self.transparency);
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Profile {
    pub mode: Option<Mode>,
    pub gains: Gains,
}

impl Profile {
    pub fn is_empty(self) -> bool {
        self.mode.is_none() && self.gains == Gains::default()
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Settings {
    pub enabled: bool,
    pub profile: Profile,
}

impl Settings {
    pub fn load(path: &Path) -> io::Result<Self> {
        let settings: Self = match fs::read(path) {
            Ok(bytes) => serde_json::from_slice(&bytes).map_err(io::Error::other)?,
            Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(err) => return Err(err),
        };
        settings.profile.gains.targets().map_err(io::Error::other)?;
        Ok(settings)
    }

    pub fn save(&self, path: &Path) -> io::Result<()> {
        self.profile.gains.targets().map_err(io::Error::other)?;
        let dir = path.parent().ok_or(io::ErrorKind::InvalidInput)?;
        fs::create_dir_all(dir)?;
        let mut tmp = tempfile::NamedTempFile::new_in(dir)?;
        serde_json::to_writer_pretty(&mut tmp, self).map_err(io::Error::other)?;
        tmp.write_all(b"\n")?;
        tmp.persist(path).map_err(|err| err.error)?;
        Ok(())
    }
}

#[derive(Serialize, Deserialize)]
pub struct ProfileUpdate {
    pub profile: Profile,
    pub display: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn persists_verified_profile_and_opt_in() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("perfil.json");
        assert!(!Settings::load(&path).unwrap().enabled);
        let settings = Settings {
            enabled: true,
            profile: Profile {
                mode: Some(Mode::Transparency),
                gains: Gains {
                    anc: Some([0.125892535; 2]),
                    transparency: None,
                },
            },
        };
        settings.save(&path).unwrap();
        assert_eq!(Settings::load(&path).unwrap(), settings);
        fs::write(
            &path,
            r#"{"enabled":true,"profile":{"gains":{"anc":[1.7,1.0]}}}"#,
        )
        .unwrap();
        assert!(Settings::load(&path).is_err());
    }

    #[test]
    fn validates_bounds_for_each_mode() {
        assert!(Gains {
            anc: Some([0.031622775, 1.4125376]),
            transparency: Some([0.5, 1.0])
        }
        .targets()
        .is_ok());
        assert!(Gains {
            anc: None,
            transparency: Some([1.1, 0.5])
        }
        .targets()
        .is_err());
        assert!(Gains {
            anc: Some([0.0, f32::NAN]),
            transparency: None
        }
        .targets()
        .is_err());
    }
}
