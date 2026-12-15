//! Compara somente os dois arquivos ANC de exportações locais.
use sha2::{Digest, Sha256};
use std::{
    fmt::Write,
    fs::File,
    io::{self, Read},
    path::Path,
};

const HEADER: [u8; 16] = [0, 0x71, 3, 4, 2, 2, 2, 1, 0, 0, 0x11, 0, 5, 5, 5, 5];
const NAMES: [&str; 8] = [
    "FF esquerdo",
    "FB esquerdo",
    "Transparência esquerda",
    "Compensação esquerda",
    "FF direito",
    "FB direito",
    "Transparência direita",
    "Compensação direita",
];

fn read_block<const N: usize>(dir: &Path, name: &str) -> io::Result<[u8; N]> {
    let path = dir.join(name);
    let read = || -> io::Result<[u8; N]> {
        let mut file = File::open(&path)?;
        let mut block = [0; N];
        file.read_exact(&mut block)?;
        if file.read(&mut [0])? != 0 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("esperados {N} bytes"),
            ));
        }
        Ok(block)
    };
    read().map_err(|error| io::Error::new(error.kind(), format!("{}: {error}", path.display())))
}

fn delta(out: &mut String, name: &str, before: &[u8], after: &[u8]) {
    let changed = before.iter().zip(after).filter(|(a, b)| a != b).count();
    writeln!(
        out,
        "{name}: {changed} de {} bytes diferentes",
        before.len()
    )
    .unwrap();
    writeln!(out, "  SHA-256 antes:  {:x}", Sha256::digest(before)).unwrap();
    writeln!(out, "  SHA-256 depois: {:x}", Sha256::digest(after)).unwrap();
}

fn gain_label(bytes: &[u8]) -> String {
    let value = f32::from_le_bytes(bytes.try_into().unwrap());
    if value.is_finite() && value > 0.0 {
        format!(
            "{:.2} dB (linear {value:.9})",
            20.0 * f64::from(value).log10()
        )
    } else {
        format!("sem valor válido em dB (bits 0x{:08X})", value.to_bits())
    }
}

fn compare_gains(out: &mut String, before: &[u8; 236], after: &[u8; 236]) {
    delta(out, "anc_gains.bin", before, after);
    if !before.starts_with(&HEADER) || !after.starts_with(&HEADER) {
        writeln!(
            out,
            "  Cabeçalho fora do perfil conhecido. Comparação limitada aos bytes."
        )
        .unwrap();
        return;
    }
    let pairs = before[16..48]
        .as_chunks::<4>().0.iter()
        .zip(after[16..48].as_chunks::<4>().0);
    let mut changed = 0;
    for (name, (a, b)) in NAMES.iter().zip(pairs) {
        if a != b {
            changed += 1;
            writeln!(out, "  {name}: {} para {}", gain_label(a), gain_label(b)).unwrap();
        }
    }
    writeln!(out, "  Campos de ganho alterados: {changed}/8").unwrap();
    let others: Vec<_> = before
        .iter()
        .zip(after)
        .enumerate()
        .filter(|(offset, (a, b))| !(16..48).contains(offset) && a != b)
        .map(|(offset, _)| format!("0x{offset:02X}"))
        .collect();
    if !others.is_empty() {
        writeln!(
            out,
            "  Bytes alterados fora dos oito ganhos: {}",
            others.join(", ")
        )
        .unwrap();
    }
}

pub fn compare(before: &Path, after: &Path) -> io::Result<String> {
    let gains_a = read_block::<236>(before, "anc_gains.bin")?;
    let gains_b = read_block::<236>(after, "anc_gains.bin")?;
    let coeff_a = read_block::<496>(before, "anc_coeff.bin")?;
    let coeff_b = read_block::<496>(after, "anc_coeff.bin")?;
    let mut out = String::new();
    compare_gains(&mut out, &gains_a, &gains_b);
    delta(&mut out, "anc_coeff.bin", &coeff_a, &coeff_b);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn separates_gain_change_from_unmapped_bytes() {
        let mut a = [0; 236];
        a[..16].copy_from_slice(&HEADER);
        a[16..20].copy_from_slice(&1.0_f32.to_le_bytes());
        let mut b = a;
        b[16..20].copy_from_slice(&0.5_f32.to_le_bytes());
        b[0xE8] = 5;
        let mut report = String::new();
        compare_gains(&mut report, &a, &b);
        assert!(report.contains("Campos de ganho alterados: 1/8"));
        assert!(report.contains("FF esquerdo: 0.00 dB (linear 1.000000000) para -6.02 dB"));
        assert!(report.contains("Bytes alterados fora dos oito ganhos: 0xE8"));
    }

    #[test]
    fn rejects_truncated_or_oversized_exports() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("anc_gains.bin");
        std::fs::write(&path, [0; 235]).unwrap();
        assert!(read_block::<236>(dir.path(), "anc_gains.bin").is_err());
        std::fs::write(&path, [0; 237]).unwrap();
        assert!(read_block::<236>(dir.path(), "anc_gains.bin").is_err());
    }
}
