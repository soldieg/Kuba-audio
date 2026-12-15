use std::sync::OnceLock;

pub fn use_english() -> bool {
    static ENGLISH: OnceLock<bool> = OnceLock::new();
    *ENGLISH.get_or_init(|| {
        if let Ok(language) = std::env::var("KUBA_LANG") {
            return language.split(['-', '_']).next() == Some("en");
        }
        #[cfg(windows)]
        {
            #[link(name = "kernel32")]
            extern "system" {
                fn GetUserDefaultUILanguage() -> u16;
            }
            // The low ten bits hold the primary Windows language identifier.
            let language = unsafe { GetUserDefaultUILanguage() };
            return language & 0x03ff == 0x09;
        }
        #[cfg(not(windows))]
        false
    })
}

pub fn text(pt: &'static str, en: &'static str) -> &'static str {
    if use_english() {
        en
    } else {
        pt
    }
}

// Keep the format arguments checked by Rust in both languages.
#[macro_export]
macro_rules! localized {
    ($pt:literal, $en:literal $(, $arg:expr)* $(,)?) => {{
        if $crate::language::use_english() {
            format!($en $(, $arg)*)
        } else {
            format!($pt $(, $arg)*)
        }
    }};
}
