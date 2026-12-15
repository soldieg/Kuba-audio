//! Parser passivo de quadros RCSP do ecossistema JieLi.
//! Nao constroi nem envia comandos. Frame candidato != compatibilidade RCSP comprovada.
pub mod rcsp;

pub mod session;

#[cfg(windows)]
pub mod windows_controls;

#[cfg(windows)]
pub mod kuba_windows_device;

#[cfg(windows)]
pub mod kuba_profile;

pub mod language;
