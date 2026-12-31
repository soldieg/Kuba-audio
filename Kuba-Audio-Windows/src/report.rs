//! Pre-filled GitHub issue. The user reviews and sends it in the browser.
use crate::{studio, View};
use mali2_inspector::language::text as t;

const ISSUES: &str = "https://github.com/soldieg/Kuba-audio/issues/new";
/// GitHub refuses longer addresses.
const MAX: usize = 7000;

fn encode(text: &str) -> String {
    text.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                char::from(b).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}

pub fn address(title: &str, view: &View, report: Option<&str>, curve: Option<String>) -> String {
    let mut body = format!(
        "{}\n\n\n",
        t(
            "Escreva aqui o que aconteceu ou o que esta configuração melhora:",
            "Describe what happened or what this setup improves:"
        )
    );
    if let Some(report) = report {
        body += &format!("```\n{report}\n```\n");
    }
    let side = |i: usize| view.sides[i].map_or("?".into(), |[l, r]| format!("{l:.5} / {r:.5} dB"));
    body += &format!(
        "- {}: {}\n- ANC: {}\n- {}: {}\n",
        t("Modo", "Mode"),
        view.mode.map_or("?", studio::mode_name),
        side(0),
        t("Transparência", "Transparency"),
        side(1)
    );
    if let Some(curve) = curve {
        body += &format!("\n```json\n{curve}\n```\n");
    }
    let start = format!("{ISSUES}?title={}&body=", encode(title));
    let mut text = encode(&body);
    if start.len() + text.len() > MAX {
        text.truncate(MAX - start.len());
        // Never leave half of an encoded character at the end.
        while text.len() >= 2 && text[text.len() - 2..].contains('%') || !ends_whole(&text) {
            text.pop();
        }
    }
    start + &text
}

/// True when the last encoded UTF-8 character is complete.
fn ends_whole(text: &str) -> bool {
    let mut bytes = Vec::new();
    let mut at = text.len();
    while at >= 3 && text.as_bytes()[at - 3] == b'%' {
        let Ok(byte) = u8::from_str_radix(&text[at - 2..at], 16) else {
            break;
        };
        bytes.insert(0, byte);
        if !(0x80..0xC0).contains(&byte) {
            break;
        }
        at -= 3;
    }
    std::str::from_utf8(&bytes).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn address_is_encoded_and_limited() {
        let view = View {
            sides: [Some([-18., -20.5]), None],
            ..View::default()
        };
        let short = address(
            "[Problema] Mali 2",
            &view,
            Some("a & b"),
            Some("[0]".into()),
        );
        assert!(short.starts_with(
            "https://github.com/soldieg/Kuba-audio/issues/new?title=%5BProblema%5D%20Mali%202&body="
        ));
        assert!(short.contains("a%20%26%20b") && short.contains("-20.50000"));
        for extra in 0..6 {
            let text = format!("{}{}", "x".repeat(extra), "ç".repeat(4000));
            let long = address("t", &view, Some(&text), None);
            assert!(long.len() <= MAX && ends_whole(&long));
            assert!(!long[long.len() - 2..].contains('%'));
        }
    }
}
