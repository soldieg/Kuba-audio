//! kuba_mali2_ctrl - Aplicativo unico de controle do Kuba Mali 2 no Windows.
//!
//! Reune o que foi comprovado no dispositivo:
//!   - modos ANC (0x13 normal, 0x14 cancelamento, 0x15 transparencia)
//!   - identidade e parametros ANC (ganhos e coeficientes)
//!   - controle de midia do Windows (SMTC / AVRCP)
//!   - geracao de equalizacao no PC (nunca grava EQ no fone)
//!
//! O ajuste de ganho usa o comando de gravação validado em bancada.

#![cfg(windows)]

use mali2_inspector::{language::text, localized};
use std::{
    fs,
    io::{self, BufRead, Write},
    path::PathBuf,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

#[path = "../anc_compare.rs"]
mod anc_compare;
#[path = "../anc_dsp.rs"]
mod anc_dsp;

use mali2_inspector::kuba_profile::{
    Gains, Mode, Profile, ProfileUpdate, ANC_IDS, TRANSPARENCY_IDS, MIN_DB, MAX_ANC_DB,
    MAX_TRANSPARENCY_DB,
};
use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSessionManager,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus as PlayStatus,
};

const MAGIC: [u8; 2] = [0xAA, 0x55];

#[cfg(test)]
mod transport_tests {
    use super::*;

    #[test]
    fn rejects_stale_and_corrupt_frames_before_valid_reply() {
        let mut bytes = vec![0, 0xaa, 0x55, 2, 0, 0xff, 0xff];
        bytes.extend(build(1, 0x04, b"old"));
        let mut invalid = build(2, 0x04, b"bad");
        invalid[7] ^= 1;
        bytes.extend(invalid);
        bytes.extend(build(2, 0x39, &[7]));
        bytes.extend(build(2, 0x04, b"new"));
        assert_eq!(take_reply(&mut bytes, 2, 0x04).as_deref(), Some(&b"\x04new"[..]));
    }

    #[test]
    fn retains_fragmented_reply_and_accepts_matching_rejection() {
        let packet = build(4, 0xfe, &[8]);
        let mut bytes = vec![0x13, packet[0]];
        assert!(take_reply(&mut bytes, 4, 0x04).is_none());
        bytes.extend_from_slice(&packet[1..]);
        assert_eq!(take_reply(&mut bytes, 4, 0x04).as_deref(), Some(&[0xfe, 8][..]));
    }
}

// ---------------------------------------------------------------- protocolo

fn crc16(bytes: &[u8]) -> u16 {
    let mut crc: u16 = 0;
    for &b in bytes {
        crc ^= (b as u16) << 8;
        for _ in 0..8 {
            crc = if crc & 0x8000 != 0 { (crc << 1) ^ 0x1021 } else { crc << 1 };
        }
    }
    crc
}

fn build(seq: u8, op: u8, params: &[u8]) -> Vec<u8> {
    let mut frame = Vec::with_capacity(9 + params.len());
    frame.extend_from_slice(&MAGIC);
    frame.extend_from_slice(&[seq, 0]);
    frame.extend_from_slice(&((1 + params.len()) as u16).to_le_bytes());
    frame.push(op);
    frame.extend_from_slice(params);
    frame.extend_from_slice(&crc16(&frame).to_le_bytes());
    frame
}

fn take_reply(buffer: &mut Vec<u8>, sequence: u8, opcode: u8) -> Option<Vec<u8>> {
    loop {
        let Some(start) = buffer.windows(2).position(|pair| pair == MAGIC) else {
            let keep = usize::from(buffer.last() == Some(&MAGIC[0]));
            buffer.drain(..buffer.len() - keep);
            return None;
        };
        buffer.drain(..start);
        if buffer.len() < 6 {
            return None;
        }
        let size = u16::from_le_bytes([buffer[4], buffer[5]]) as usize;
        // The largest reply used by the controller has 237 payload bytes.
        if !(1..=1024).contains(&size) {
            buffer.drain(..2);
            continue;
        }
        let end = 6 + size;
        if buffer.len() < end + 2 {
            return None;
        }
        let crc = u16::from_le_bytes([buffer[end], buffer[end + 1]]);
        if crc != crc16(&buffer[..end]) {
            buffer.drain(..2);
            continue;
        }
        let matches = buffer[2] == sequence && matches!(buffer[6], op if op == opcode || op == 0xfe);
        let reply = matches.then(|| buffer[6..end].to_vec());
        buffer.drain(..end + 2);
        if reply.is_some() {
            return reply;
        }
    }
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02X}")).collect::<Vec<_>>().join(" ")
}

pub fn read_curve_bank() -> Result<Vec<u8>, String> {
    Anc::open()?.read_file(0)
}

struct Anc {
    port: Box<dyn serialport::SerialPort>,
    seq: u8,
    name: String,
    protocol: String,
}

impl Anc {
    fn open() -> Result<Anc, String> {
        let name = mali2_inspector::kuba_windows_device::serial_port()?;
        let port = serialport::new(&name, 115200)
            .timeout(Duration::from_millis(120))
            .open()
            .map_err(|e| localized!("Falha ao abrir {name}: {e}", "Could not open {name}: {e}"))?;
        let mut a = Anc { port, seq: 1, name: name.clone(), protocol: String::new() };
        std::thread::sleep(Duration::from_millis(150));
        // Sonda de presenca.
        let reply = a.try_send(0x04, &[], Duration::from_secs(2))?;
        if reply.first() != Some(&0x04) {
            return Err(localized!("{name}: consulta de identidade recusada ({}).", "{name}: identity request rejected ({}).", hex(&reply)));
        }
        a.protocol = String::from_utf8_lossy(&reply[1..]).trim_end_matches(char::from(0)).to_owned();
        Ok(a)
    }

    fn try_send(&mut self, op: u8, params: &[u8], wait: Duration) -> Result<Vec<u8>, String> {
        let seq = self.seq;
        self.seq = self.seq.wrapping_add(1).max(1);
        self.port.write_all(&build(seq, op, params))
            .map_err(|error| localized!("Falha de escrita em {}: {error}", "Write failed on {}: {error}", self.name))?;
        // A resposta já confirma a entrega. FlushFileBuffers pode esperar sem prazo no Windows.
        let mut buffer = Vec::new();
        let mut chunk = [0; 1024];
        let start = Instant::now();
        while start.elapsed() < wait {
            match self.port.read(&mut chunk) {
                Ok(count) => buffer.extend_from_slice(&chunk[..count]),
                Err(error) if matches!(error.kind(), io::ErrorKind::TimedOut | io::ErrorKind::Interrupted) => {}
                Err(error) => return Err(localized!("Falha de leitura em {}: {error}", "Read failed on {}: {error}", self.name)),
            }
            if let Some(reply) = take_reply(&mut buffer, seq, op) {
                return Ok(reply);
            }
        }
        Err(localized!("{}: sem resposta em {} ms (comando 0x{op:02X}).", "{}: no reply within {} ms (command 0x{op:02X}).", self.name, wait.as_millis()))
    }

    fn send(&mut self, op: u8, params: &[u8], wait: Duration) -> Option<Vec<u8>> {
        self.try_send(op, params, wait).ok()
    }

    fn info(&mut self) -> Vec<(String, String)> {
        let mut out = vec![(text("Protocolo ANC", "ANC protocol").into(), self.protocol.clone())];
        let q = |a: &mut Anc, op: u8| -> String {
            match a.send(op, &[], Duration::from_millis(2000)) {
                Some(d) if d.first() == Some(&op) => {
                    let body = hex(&d[1..]);
                    let txt = match op {
                        0x39 => match d.get(1) {
                            Some(0x07) => "JL710N (0x07)".to_string(),
                            Some(v) => localized!("código 0x{v:02X}", "code 0x{v:02X}"),
                            None => body,
                        },
                        0x2E => match d.get(1) {
                            Some(1) => "FF (feed-forward)".to_string(),
                            Some(2) => "FB (feedback)".to_string(),
                            Some(3) => text("híbrida", "hybrid").to_string(),
                            _ => body,
                        },
                        0x3E => match d.get(1) {
                            Some(1) => text("canal esquerdo", "left channel").to_string(),
                            Some(2) => text("canal direito", "right channel").to_string(),
                            Some(3) => text("esquerdo + direito", "left + right").to_string(),
                            _ => body,
                        },
                        0x43 => localized!("{} ({}a ordem)", "{} (order {})", d.get(1).copied().unwrap_or(0), d.get(1).copied().unwrap_or(0)),
                        0x30 | 0x20 if d.len() == 5 => format!("{} bytes", u32::from_le_bytes([d[1], d[2], d[3], d[4]])),
                        _ => body,
                    };
                    txt
                }
                Some(d) if d.first() == Some(&0xFE) => localized!("recusa 0x{:02X}", "rejected 0x{:02X}", d.get(1).copied().unwrap_or(0)),
                Some(d) => hex(&d),
                None => text("sem resposta", "no reply").to_string(),
            }
        };
        for (label, op) in [
            (text("Família do chip", "Chip family"), 0x39),
            (text("Estrutura ANC", "ANC structure"), 0x2E),
            (text("Canal ANC", "ANC channel"), 0x3E),
            (text("Limite de filtros ANC", "ANC filter limit"), 0x43),
            (text("Tamanho dos coeficientes", "Coefficient size"), 0x30),
        ] {
            let v = q(self, op);
            out.push((label.to_string(), v));
        }
        out.push((text("Porta", "Port").to_string(), self.name.clone()));
        out
    }

    fn get_gain(&mut self, id: u32) -> Option<f32> {
        let d = self.send(0x2A, &id.to_le_bytes(), Duration::from_millis(2000))?;
        if d.first() != Some(&0x2A) || d.len() != 5 {
            return None;
        }
        let value = f32::from_le_bytes([d[1], d[2], d[3], d[4]]);
        value.is_finite().then_some(value)
    }

    fn set_gain(&mut self, id: u32, v: f32) -> Result<f32, String> {
        let mut p = Vec::new();
        p.extend_from_slice(&id.to_le_bytes());
        p.extend_from_slice(&v.to_le_bytes());
        match self.try_send(0x29, &p, Duration::from_secs(3))? {
            d if d.first() == Some(&0x29) => {}
            d if d.first() == Some(&0xFE) => return Err(localized!("recusa {}", "rejected {}", hex(&d))),
            d => return Err(localized!("resposta inesperada {}", "unexpected reply {}", hex(&d))),
        }
        std::thread::sleep(Duration::from_millis(120));
        let read = self.get_gain(id).ok_or(text("sem leitura de conferência", "could not verify the value"))?;
        if read.to_bits() != v.to_bits() {
            return Err(localized!("valor lido {read:.9} difere do solicitado {v:.9}", "read {read:.9} but requested {v:.9}"));
        }
        Ok(read)
    }

    fn set_mode(&mut self, op: u8) -> Result<(), String> {
        match self.try_send(op, &[], Duration::from_secs(3))? {
            d if d == vec![op] => Ok(()),
            d if d.first() == Some(&0xFE) => Err(localized!("fone recusou: {}", "earbuds rejected: {}", hex(&d))),
            d => Err(localized!("resposta inesperada: {}", "unexpected reply: {}", hex(&d))),
        }
    }

    fn read_file(&mut self, id: u32) -> Result<Vec<u8>, String> {
        self.send(0x3F, b"123456", Duration::from_millis(2000));
        let h = self.send(0x34, &id.to_le_bytes(), Duration::from_millis(3000))
            .ok_or(text("sem resposta para 0x34", "no reply for 0x34"))?;
        if h.first() == Some(&0xFE) {
            return Err(localized!("recusa 0x{:02X}", "rejected 0x{:02X}", h.get(1).copied().unwrap_or(0)));
        }
        if h.first() != Some(&0x34) || h.len() != 5 {
            return Err(localized!("cabeçalho inesperado: {}", "unexpected header: {}", hex(&h)));
        }
        let total = u32::from_le_bytes([h[1], h[2], h[3], h[4]]) as usize;
        if id == 2 && total != 236 {
            return Err(localized!("Tamanho de ganhos inválido ({total} bytes).", "Invalid gain size ({total} bytes)."));
        }
        if id == 0 && total != 496 {
            return Err(localized!("tamanho de coeficientes inesperado: {total} bytes", "unexpected coefficient size: {total} bytes"));
        }
        let mut out = Vec::with_capacity(total);
        let mut off = 0u32;
        while (off as usize) < total {
            let want = std::cmp::min(200usize, total - off as usize) as u32;
            let mut p = Vec::new();
            p.extend_from_slice(&off.to_le_bytes());
            p.extend_from_slice(&want.to_le_bytes());
            let d = self.send(0x35, &p, Duration::from_millis(4000))
                .ok_or(text("sem resposta para 0x35", "no reply for 0x35"))?;
            if d.first() != Some(&0x35) || d.len() != 1 + want as usize {
                return Err(localized!("0x35 falhou em offset {off}: {}", "0x35 failed at offset {off}: {}", hex(&d)));
            }
            out.extend_from_slice(&d[1..]);
            off += (d.len() - 1) as u32;
        }
        out.truncate(total);
        Ok(out)
    }
}

// ---------------------------------------------------------------- ganhos

fn gain_labels() -> [(u32, &'static str); 8] {
    [
        (0x14, text("L FF (cancelamento esq)", "Left FF (cancellation)")),
        (0x1F, text("L FB (realimentação esq)", "Left FB (feedback)")),
        (0x44, text("L transparência esq", "Left transparency")),
        (0x57, text("L compensação esq", "Left compensation")),
        (0x58, text("R FF (cancelamento dir)", "Right FF (cancellation)")),
        (0x59, text("R FB (realimentação dir)", "Right FB (feedback)")),
        (0x5A, text("R transparência dir", "Right transparency")),
        (0x5B, text("R compensação dir", "Right compensation")),
    ]
}

fn user_defaults() -> [(u32, f32); 4] {
    [ORIGINAIS[0], ORIGINAIS[4], ORIGINAIS[2], ORIGINAIS[6]]
}

const ORIGINAIS: [(u32, f32); 8] = [
    (0x14, f32::from_bits(0x3E00E9F9)),
    (0x1F, 1.0),
    (0x44, f32::from_bits(0x3F004DCE)),
    (0x57, 1.0),
    (0x58, f32::from_bits(0x3E00E9F9)),
    (0x59, 1.0),
    (0x5A, f32::from_bits(0x3F004DCE)),
    (0x5B, 1.0),
];

fn dbde(v: f32) -> f64 {
    if v > 0.0 { 20.0 * (v as f64).log10() } else { -120.0 }
}

fn lerdb(msg: &str, min: f32, max: f32) -> Option<f32> {
    print!("{msg}");
    let _ = io::stdout().flush();
    let mut s = String::new();
    if io::stdin().lock().read_line(&mut s).is_err() {
        return None;
    }
    let v: f32 = s.trim().replace(',', ".").parse().ok()?;
    if !(min..=max).contains(&v) {
        println!("  Fora da faixa permitida ({min} a {max} dB). Nada foi gravado.");
        return None;
    }
    Some(v)
}

fn aplicar_par(a: &mut Anc, ids: [u32; 2], db: f32) {
    let v = 10f32.powf(db / 20.0);
    for id in ids {
        match a.set_gain(id, v) {
            Ok(lido) => println!("  0x{id:02X} gravado: {:.6} ({:.2} dB)", lido, dbde(lido)),
            Err(e) => println!("  0x{id:02X} falhou: {e}"),
        }
    }
}

fn media_session() -> Option<windows::Media::Control::GlobalSystemMediaTransportControlsSession> {
    let mgr = GlobalSystemMediaTransportControlsSessionManager::RequestAsync().ok()?.join().ok()?;
    mgr.GetCurrentSession().ok()
}

fn media_info() -> String {
    let Some(s) = media_session() else {
        return text("Nenhuma sessão de mídia ativa.", "No active media session.").to_string();
    };
    let app = s.SourceAppUserModelId().map(|h| h.to_string()).unwrap_or_default();
    let st = s.GetPlaybackInfo().and_then(|i| i.PlaybackStatus()).unwrap_or(PlayStatus::Closed);
    let st_nome = match st {
        PlayStatus::Playing => text("tocando", "playing"),
        PlayStatus::Paused => text("pausado", "paused"),
        PlayStatus::Stopped => text("parado", "stopped"),
        PlayStatus::Changing => text("trocando", "changing"),
        PlayStatus::Opened => text("aberto", "open"),
        _ => text("indefinido", "unknown"),
    };
    let props = s.TryGetMediaPropertiesAsync().and_then(|o| o.join()).ok();
    let title = props.as_ref().and_then(|p| p.Title().ok()).map(|h| h.to_string()).unwrap_or_default();
    let artist = props.as_ref().and_then(|p| p.Artist().ok()).map(|h| h.to_string()).unwrap_or_default();
    let mut out = localized!("app: {app}\nestado: {st_nome}\ntítulo: {title}\nartista: {artist}", "app: {app}\nstatus: {st_nome}\ntitle: {title}\nartist: {artist}");
    if let Ok(tl) = s.GetTimelineProperties() {
        let pos = tl.Position().map(|d| d.Duration).unwrap_or(0) as f64 / 1e7;
        let end = tl.EndTime().map(|d| d.Duration).unwrap_or(0) as f64 / 1e7;
        out.push_str(&localized!("\ntempo: {:02}:{:02} / {:02}:{:02}", "\ntime: {:02}:{:02} / {:02}:{:02}",
            (pos / 60.0) as u32, (pos % 60.0) as u32,
            (end / 60.0) as u32, (end % 60.0) as u32));
    }
    out
}

fn media_cmd(cmd: &str) -> String {
    let Some(s) = media_session() else {
        return text("Nenhuma sessão de mídia ativa.", "No active media session.").to_string();
    };
    let r = match cmd {
        "toggle" => s.TryTogglePlayPauseAsync().and_then(|o| o.join()),
        "next" => s.TrySkipNextAsync().and_then(|o| o.join()),
        "prev" => s.TrySkipPreviousAsync().and_then(|o| o.join()),
        _ => return text("comando inválido", "invalid command").to_string(),
    };
    match r {
        Ok(true) => text("Comando aceito pelo player do Windows.", "Windows player accepted the command.").to_string(),
        Ok(false) => text("O player do Windows recusou este comando.", "Windows player rejected the command.").to_string(),
        Err(e) => localized!("falhou: {e}", "failed: {e}"),
    }
}

// ---------------------------------------------------------------- equalizacao no PC

fn write_eq(root: &std::path::Path) -> Result<PathBuf, String> {
    let dir = root.join("eq");
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let path = dir.join("kuba_mali2_eq.txt");
    let conteudo = "\
# Equalizacao no PC para o Kuba Mali 2
# Nada aqui e gravado no fone. Este arquivo e lido pelo Equalizer APO no Windows.
#
# Instale o Equalizer APO (sourceforge.net/projects/equalizerapo),
# selecione o dispositivo de saida do Mali 2 no Configurator e reinicie o Windows.
# Depois inclua este arquivo em C:\\Program Files\\EqualizerAPO\\config\\config.txt
#
# Preset: graves leves + voz limpa (ajuste Gain a gosto, -12 a +12 dB)

Preamp: -5 dB

Filter: ON PK Fc 30 Hz   Gain 0 dB  Q 0.7
Filter: ON PK Fc 60 Hz   Gain 4 dB  Q 0.8
Filter: ON PK Fc 120 Hz  Gain 2 dB  Q 1.0
Filter: ON PK Fc 250 Hz  Gain -1 dB Q 1.2
Filter: ON PK Fc 500 Hz  Gain -2 dB Q 1.4
Filter: ON PK Fc 1500 Hz Gain 2 dB  Q 1.2
Filter: ON PK Fc 3000 Hz Gain 1 dB  Q 1.4
Filter: ON PK Fc 6000 Hz Gain -1 dB Q 1.6
Filter: ON PK Fc 10000 Hz Gain -1 dB Q 1.6
";
    match fs::OpenOptions::new().write(true).create_new(true).open(&path) {
        Ok(mut file) => file.write_all(conteudo.as_bytes()).map_err(|e| e.to_string())?,
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
        Err(e) => return Err(e.to_string()),
    }
    Ok(path)
}

// ---------------------------------------------------------------- ui

fn pause() {
    print!("\nEnter para voltar ao menu...");
    let _ = io::stdout().flush();
    let mut s = String::new();
    let _ = io::stdin().lock().read_line(&mut s);
}

fn header(anc: &Option<Anc>) {
    println!("==================================================");
    println!("  Kuba Mali 2 - controle pelo Windows");
    match anc {
        Some(a) => println!("  fone conectado em {}", a.name),
        None => println!("  fone nao conectado (apenas midia e EQ ficam ativos)"),
    }
    println!("==================================================");
}

fn main() {
    let exe = std::env::current_exe().ok();
    let root = exe
        .as_ref()
        .and_then(|p| p.parent())
        .and_then(|p| p.parent())
        .and_then(|p| p.parent())
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."));

    if let Some(action) = std::env::args().nth(1) {
        let result = if action == "comparar-anc" {
            let args: Vec<_> = std::env::args_os().skip(2).collect();
            match args.as_slice() {
                [before, after] => anc_compare::compare(before.as_ref(), after.as_ref())
                    .map(|report| print!("{report}"))
                    .map_err(Into::into),
                _ => Err("Uso: kuba_mali2_ctrl comparar-anc <pasta antes> <pasta depois>".into()),
            }
        } else {
            let extra = std::env::args().nth(2);
            run_action(&action, &root, extra.as_deref())
        };
        if let Err(error) = result {
            eprintln!("{error}");
            std::process::exit(1);
        }
        return;
    }

    let mut anc: Option<Anc> = match Anc::open() {
        Ok(a) => Some(a),
        Err(e) => {
            println!("Aviso: {e}");
            None
        }
    };

    loop {
        println!();
        header(&anc);
        println!("  1  Informacoes do dispositivo");
        println!("  2  Modo: Normal (ANC desligado)");
        println!("  3  Modo: ANC (cancelamento)");
        println!("  4  Modo: Transparente");
        println!("  5  Ler parametros ANC e salvar");
        println!("  6  Midia: o que esta tocando");
        println!("  7  Midia: play/pause");
        println!("  8  Midia: proxima");
        println!("  9  Midia: anterior");
        println!(" 10  Equalizacao no PC (gera arquivo, nao grava no fone)");
        println!(" 11  O que ainda nao e possivel e por que");
        println!(" 12  Ler ganhos ANC atuais");
        println!(" 13  Alterar intensidade ANC (cancelamento esq+dir, dB)");
        println!(" 14  Restaurar ganhos ANC originais");
        println!("  0  Sair");
        print!("\nEscolha: ");
        let _ = io::stdout().flush();

        let mut line = String::new();
        if !matches!(io::stdin().lock().read_line(&mut line), Ok(n) if n > 0) { break; }
        let opt = line.trim().to_string();

        match opt.as_str() {
            "1" => match &mut anc {
                Some(a) => {
                    for (k, v) in a.info() {
                        println!("  {k:<26} {v}");
                    }
                }
                None => println!("  Sem conexao com o fone."),
            },
            "2" | "3" | "4" => {
                let (op, nome) = match opt.as_str() {
                    "2" => (0x13u8, "Normal"),
                    "3" => (0x14, "ANC"),
                    _ => (0x15, "Transparente"),
                };
                match &mut anc {
                    Some(a) => match a.set_mode(op) {
                        Ok(()) => println!("  Modo {nome} aplicado (0x{op:02X})."),
                        Err(e) => println!("  Falhou: {e}"),
                    },
                    None => println!("  Sem conexao com o fone."),
                }
            }
            "5" => {
                let Some(a) = &mut anc else { println!("  Sem conexao."); continue };
                let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis();
                let dir = root.join("registros").join(format!("app_leitura_{now}"));
                let _ = fs::create_dir_all(&dir);
                match a.read_file(2) {
                    Ok(g) => {
                        let p = dir.join("anc_gains.bin");
                        if fs::write(&p, &g).is_ok() {
                            println!("  Ganhos: {} bytes -> {}", g.len(), p.display());
                        }
                        let f: Vec<f32> = g[16..48.min(g.len())]
                            .as_chunks::<4>().0.iter().copied()
                            .map(f32::from_le_bytes)
                            .collect();
                        if f.len() == 8 {
                            let n = ["L_ff", "L_fb", "L_trans", "L_cmp", "R_ff", "R_fb", "R_trans", "R_cmp"];
                            for (k, v) in n.iter().zip(f.iter()) {
                                println!("    {k:<8} {v:>10.6}  ({:>6.2} dB)", 20.0 * v.max(1e-9).log10());
                            }
                        }
                    }
                    Err(e) => println!("  Falhou: {e}"),
                }
                match a.read_file(0) {
                    Ok(c) => {
                        let p = dir.join("anc_coeff.bin");
                        if fs::write(&p, &c).is_ok() {
                            println!("  Coeficientes: {} bytes -> {}", c.len(), p.display());
                        }
                    }
                    Err(e) => println!("  Coeficientes: {e}"),
                }
            }
            "6" => println!("{}", media_info()),
            "7" => {
                println!("  {}", media_cmd("toggle"));
                std::thread::sleep(Duration::from_millis(400));
                println!("{}", media_info());
            }
            "8" => println!("  {}", media_cmd("next")),
            "9" => println!("  {}", media_cmd("prev")),
            "10" => match write_eq(&root) {
                Ok(p) => {
                    println!("  Arquivo gerado: {}", p.display());
                    println!("  Nada foi gravado no fone. O EQ roda no Windows, pelo Equalizer APO.");
                }
                Err(e) => println!("  Falhou: {e}"),
            },
            "11" => {
                println!("  Game mode (baixa latencia)   nao alcancavel: depende do RCSP (0xD5), e o");
                println!("                               RCSP nao responde nesta porta (12 flags testadas).");
                println!("  Multiponto                   idem, RCSP SYS_INFO_DOUBLE_CONNECT.");
                println!("  Bateria por lado e estojo    vem do anuncio BLE ou do RCSP. O fone nao anuncia");
                println!("                               BLE enquanto esta conectado ao PC.");
                println!("  Reducao de vento             idem, atributo RCSP.");
                println!("  Modo atual legivel           o protocolo ANC so aceita escrita de modo.");
                println!("  Firmware executavel          nenhum arquivo interno o contem.");
                println!();
                println!("  Isso nao e falta de tentativa: cada item tem ensaio registrado.");
            }
            "12" => {
                let Some(a) = &mut anc else { println!("  Sem conexao."); continue };
                println!("  Leitura de ganhos ANC:");
                for (id, nome) in gain_labels() {
                    match a.get_gain(id) {
                        Some(v) => println!("    0x{id:02X}  {nome:<28} {v:>10.6}  ({:>7.2} dB)", dbde(v)),
                        None => println!("    0x{id:02X}  {nome:<28} sem leitura"),
                    }
                }
            }
            "13" => {
                let Some(a) = &mut anc else { println!("  Sem conexao."); continue };
                println!("  Valores originais:");
                for (id, nome) in gain_labels() {
                    let orig = ORIGINAIS.iter().find(|(i, _)| *i == id).map(|(_, v)| *v).unwrap();
                    println!("    0x{id:02X}  {nome:<28} {orig:>10.6}  ({:>7.2} dB)", dbde(orig));
                }
                let v = match lerdb("  Ganho FF absoluto (L+R), em dB [-30 .. +3; original: -18]: ", -30.0, 3.0) {
                    Some(v) => v,
                    None => continue,
                };
                aplicar_par(a, [0x14, 0x58], v);
            }
            "14" => {
                let Some(a) = &mut anc else { println!("  Sem conexao."); continue };
                println!("  Restaurando ganhos originais...");
                for (id, v) in ORIGINAIS {
                    match a.set_gain(id, v) {
                        Ok(lido) => println!("    0x{id:02X} restaurado: {:.6} ({:.2} dB)", lido, dbde(lido)),
                        Err(e) => println!("    0x{id:02X} falhou: {e}"),
                    }
                }
            }
            "0" | "q" => break,
            _ => println!("  Opcao invalida."),
        }
        if opt != "0" && opt != "q" { pause(); }
    }
}

pub(crate) fn run_action(action: &str, root: &std::path::Path, extra: Option<&str>) -> Result<(), Box<dyn std::error::Error>> {
    let structured = extra == Some("--resultado-perfil");
    if action == "ganho" || action.starts_with("ganho:") || matches!(action, "ganho-up" | "ganho-down") {
        return run_gain_action(match action {
            "ganho" => "ganho:anc",
            "ganho-up" => "ganho:anc:up",
            "ganho-down" => "ganho:anc:down",
            _ => action,
        }, structured);
    }
    if action.starts_with("opcode=") {
        let hex_str = action.strip_prefix("opcode=").unwrap();
        let op = u8::from_str_radix(hex_str, 16)?;
        match Anc::open()?.send(op, &[], Duration::from_millis(3000)) {
            Some(d) if d.first() == Some(&op) => {
                println!("Opcode 0x{:02X} - eco (sucesso)", op);
            }
            Some(d) if d.first() == Some(&0xFE) => {
                println!("Opcode 0x{:02X} - recusa 0x{:02X}", op, d.get(1).copied().unwrap_or(0));
            }
            Some(d) => {
                println!("Opcode 0x{:02X} - resposta: {} ({} bytes)", op, hex(&d), d.len());
            }
            None => {
                println!("Opcode 0x{:02X} - sem resposta", op);
            }
        }
        return Ok(());
    }
    match action {
        "conexao" => {
            let connected = mali2_inspector::kuba_windows_device::connected()?;
            println!("{}", if connected { "conectado" } else { "desconectado" });
        }
        "media" => println!("{}", media_info()),
        "toggle" | "prev" | "next" => println!("{}", media_cmd(action)),
        "volume" => {
            mali2_inspector::windows_controls::endpoint_volume(None)?;
        }
        "eq" => {
            println!("Preset: {}", write_eq(root)?.display());
            println!("Arquivo de EQ local em formato compatível com Equalizer APO.");
        }
        "normal" | "anc" | "transparencia" => {
            let mode = Mode::from_action(action).expect("ação de modo reconhecida");
            Anc::open()?.set_mode(mode_opcode(mode))?;
            println!("{}", localized!("Comando confirmado pelo fone: {}.", "Earbuds confirmed: {}.", mode.label()));
        }
        "ler-perfil-ganhos" => {
            let gains = read_profile_gains(&mut Anc::open()?)?;
            println!("{}", serde_json::to_string(&gains)?);
        }
        "reaplicar-perfil" => {
            let profile = serde_json::from_str(extra.ok_or(text("Informe um perfil de reconexão.", "Provide a reconnection profile."))?)?;
            reapply_profile(profile)?;
        }
        "info" => {
            for (label, value) in Anc::open()?.info() {
                println!("{label}: {value}");
            }
        }
        "ganhos" => {
            let mut anc = Anc::open()?;
            for (id, label) in gain_labels() {
                match anc.get_gain(id) {
                    Some(value) => println!("{label}: {:.5} dB", dbde(value)),
                    None => println!("{}", localized!("{label}: sem leitura", "{label}: unavailable")),
                }
            }
        }
        "curvas-anc" => {
            let data = Anc::open()?.read_file(0)?;
            let filters = anc_dsp::parse(&data).ok_or(text(
                "Formato de filtros ANC desconhecido ou inválido.",
                "Unknown or invalid ANC filter format.",
            ))?;
            println!("{}", text("DSP • Filtros ANC em cascata", "DSP • Cascaded ANC filters"));
            for f in filters {
                let id = f.id;
                let n = f.sections;
                let radius = f.radius;
                let dc = f.dc_db.map(|db| if db.abs() < 0.005 { "0.00 dB".to_string() } else { format!("{db:+.2} dB") }).unwrap_or_else(|| "—".into());
                println!("{}", localized!(
                    "ID {id} · {n} seções · maior raio de polo {radius:.6} · ganho DC {dc}",
                    "ID {id} · {n} sections · max pole radius {radius:.6} · DC gain {dc}"
                ));
            }
            println!("{}", text(
                "Resposta calculada dos filtros ANC. EQ musical e modo jogo sem leitura confirmada.",
                "Calculated ANC filter response. Music EQ and game mode readout unverified.",
            ));
        }
        "exportar-anc" => {
            let mut anc = Anc::open()?;
            let gains = anc.read_file(2)?;
            let coefficients = anc.read_file(0)?;
            let now = SystemTime::now().duration_since(UNIX_EPOCH)?.as_millis();
            let dir = root.join("registros").join(format!("app_leitura_{now}_{}", std::process::id()));
            let logs = root.join("registros");
            fs::create_dir_all(&logs)?;
            let temp = tempfile::tempdir_in(&logs)?;
            fs::write(temp.path().join("anc_gains.bin"), gains)?;
            fs::write(temp.path().join("anc_coeff.bin"), coefficients)?;
            fs::rename(temp.path(), &dir)?;
            println!("{}", localized!("Parâmetros ANC exportados: {}", "ANC parameters exported: {}", dir.display()));
        }
        "ganho-15" | "restaurar" => {
            let ff = [(0x14, 0.177828), (0x58, 0.177828)];
            let defaults = user_defaults();
            let targets = if action == "ganho-15" { &ff[..] } else { &defaults[..] };
            apply_verified_gains(&mut Anc::open()?, targets)?;
            if structured && action == "restaurar" {
                print_update(original_profile(None), text("Ganhos confirmados por leitura do fone.", "Gains verified on the earbuds.").into())?;
            } else {
                println!("{}", localized!("Ganhos confirmados por leitura do fone.", "Gains verified on the earbuds."));
            }
        }
        "restaurar-fone" => {
            let mut anc = Anc::open()?;
            apply_verified_gains(&mut anc, &user_defaults())?;
            let mode = anc.set_mode(mode_opcode(Mode::Normal));
            let display = match &mode {
                Ok(()) => text("Fone: ganhos originais conferidos e comando Normal confirmado.", "Earbuds: original gains verified and Normal mode confirmed.").into(),
                Err(error) => localized!("Ganhos originais conferidos; modo Normal não confirmado: {error}", "Original gains verified. Normal mode unconfirmed: {error}"),
            };
            if structured {
                print_update(original_profile(mode.ok().map(|()| Mode::Normal)), display)?;
            } else if mode.is_err() {
                return Err(display.into());
            } else {
                println!("{display}");
            }
        }
        _ => return Err(localized!("Ação inválida: {action}", "Invalid action: {action}").into()),
    }
    Ok(())
}

fn run_gain_action(action: &str, structured: bool) -> Result<(), Box<dyn std::error::Error>> {
    let parts: Vec<_> = action.split(':').collect();
    let (ids, original_db, original, max_db) = match parts.get(1) {
        Some(&"anc") => (ANC_IDS, -18.0, ORIGINAIS[0].1, MAX_ANC_DB),
        Some(&"trans") => (TRANSPARENCY_IDS, -6.0, ORIGINAIS[2].1, MAX_TRANSPARENCY_DB),
        _ => return Err(text("Tipo de ganho inválido.", "Invalid gain type.").into()),
    };
    let operation = parts.get(2).copied();
    let direct = match parts.as_slice() {
        [_, _] | [_, _, "up" | "down"] => None,
        [_, _, "set", input] => {
            let value = input.parse::<f64>()?;
            if !(MIN_DB..=max_db).contains(&value) {
                return Err(localized!("Informe um ganho entre -30 e {max_db} dB.", "Enter a gain from -30 to {max_db} dB.").into());
            }
            Some(value)
        }
        _ => return Err(text("Operação de ganho inválida.", "Invalid gain operation.").into()),
    };
    let mut anc = Anc::open()?;
    let previous = if direct.is_none() {
        let [left, right] = ids.map(|id| anc.get_gain(id).filter(|v| v.is_finite() && *v > 0.0));
        Some([
            left.ok_or(text("Sem leitura do ganho esquerdo.", "Left gain unavailable."))?,
            right.ok_or(text("Sem leitura do ganho direito.", "Right gain unavailable."))?,
        ])
    } else {
        None
    };
    let next = if let Some(value) = direct {
        value
    } else {
        let [left, right] = previous.expect("leitura obrigatória para ajuste relativo");
        let left = dbde(left);
        let right = dbde(right);
        if operation.is_none() {
            if (left - right).abs() <= 0.01 {
                println!("{left:.5} dB");
            } else {
                println!("E {left:.5} / D {right:.5} dB");
            }
            return Ok(());
        }
        if (left - right).abs() > 0.01 {
            return Err(text("Ganhos diferentes entre os lados. Clique no valor para definir o par.", "Gains differ. Click the value to set both earbuds.").into());
        }
        let step = if operation == Some("up") { 1.0 } else { -1.0 };
        ((left * 100_000.0).round() / 100_000.0 + step).clamp(MIN_DB, max_db)
    };
    let value = if next == original_db {
        original
    } else {
        10f64.powf(next / 20.0) as f32
    };
    let targets = ids.map(|id| (id, value));
    if let Some(previous) = previous {
        write_verified_gains(&targets, &previous, |id, value| anc.set_gain(id, value))?;
    } else {
        apply_verified_gains(&mut anc, &targets)?;
    }
    let display = format!("{:.5} dB", dbde(value));
    if structured {
        let gains = if ids == ANC_IDS {
            Gains { anc: Some([value; 2]), transparency: None }
        } else {
            Gains { anc: None, transparency: Some([value; 2]) }
        };
        print_update(Profile { gains, mode: None }, display)?;
    } else {
        println!("{display}");
    }
    Ok(())
}

fn mode_opcode(mode: Mode) -> u8 {
    match mode {
        Mode::Normal => 0x13,
        Mode::Anc => 0x14,
        Mode::Transparency => 0x15,
    }
}

fn original_profile(mode: Option<Mode>) -> Profile {
    Profile {
        mode,
        gains: Gains {
            anc: Some([ORIGINAIS[0].1, ORIGINAIS[4].1]),
            transparency: Some([ORIGINAIS[2].1, ORIGINAIS[6].1]),
        },
    }
}

fn print_update(profile: Profile, display: String) -> Result<(), serde_json::Error> {
    println!("{}", serde_json::to_string(&ProfileUpdate { profile, display })?);
    Ok(())
}

fn read_profile_gains(anc: &mut Anc) -> Result<Gains, String> {
    let mut read_pair = |ids: [u32; 2]| {
        let [left, right] = ids.map(|id| anc.get_gain(id));
        left.zip(right).map(|(l, r)| [l, r])
    };
    let gains = Gains {
        anc: read_pair(ANC_IDS),
        transparency: read_pair(TRANSPARENCY_IDS),
    };
    if gains.anc.is_none() || gains.transparency.is_none() {
        return Err(text("A leitura inicial não confirmou ambos os pares de ganho.", "Initial read failed to confirm both gain pairs.").into());
    }
    gains.targets()?;
    Ok(gains)
}

fn reapply_profile(mut profile: Profile) -> Result<(), Box<dyn std::error::Error>> {
    let targets = profile.gains.targets()?;
    if profile.is_empty() {
        return Err(text("Nenhuma configuração de reconexão confirmada.", "No confirmed reconnection settings.").into());
    }
    if !mali2_inspector::kuba_windows_device::connected()? {
        return Err(text("O Mali 2 desconectou antes de reaplicar o perfil.", "Mali 2 disconnected before restoring the profile.").into());
    }
    let mut anc = Anc::open().or_else(|first_error| {
        // O enlace pode subir antes de a porta serial aceitar a primeira consulta.
        std::thread::sleep(Duration::from_millis(500));
        if !matches!(mali2_inspector::kuba_windows_device::connected(), Ok(true)) {
            return Err(first_error);
        }
        Anc::open()
    })?;
    apply_verified_gains(&mut anc, &targets)?;
    let message = match profile.mode {
        Some(mode) => match anc.set_mode(mode_opcode(mode)) {
            Ok(()) => localized!("Perfil conferido. Comando {} confirmado pelo fone.", "Profile checked. Earbuds confirmed {}.", mode.label()),
            Err(error) => {
                profile.mode = None;
                localized!("Modo {} não confirmado: {error}", "Mode {} unconfirmed: {error}", mode.label())
            }
        },
        None => text("Ganhos do perfil conferidos.", "Profile gains verified.").into(),
    };
    print_update(profile, message)?;
    Ok(())
}

fn apply_verified_gains(anc: &mut Anc, targets: &[(u32, f32)]) -> Result<(), String> {
    let before = targets.iter().map(|&(id, _)| {
        anc.get_gain(id)
            .filter(|value| value.is_finite())
            .ok_or_else(|| localized!("Sem leitura do ganho 0x{id:02X}. Nenhum ganho alterado.", "Could not read gain 0x{id:02X}. No gains changed."))
    }).collect::<Result<Vec<_>, _>>()?;
    write_verified_gains(targets, &before, |id, value| anc.set_gain(id, value))
}

fn write_verified_gains(
    targets: &[(u32, f32)],
    before: &[f32],
    mut set: impl FnMut(u32, f32) -> Result<f32, String>,
) -> Result<(), String> {
    let mut changed = Vec::new();
    for (&(id, target), previous) in targets.iter().zip(before.iter().copied()) {
        if target.to_bits() == previous.to_bits() {
            continue;
        }
        changed.push((id, previous));
        if let Err(error) = set(id, target) {
            let mut failed = Vec::new();
            for (id, previous) in changed.into_iter().rev() {
                if set(id, previous).is_err() {
                    failed.push(format!("0x{id:02X}"));
                }
            }
            let recovery = if failed.is_empty() {
                text("Valores anteriores conferidos.", "Previous values verified.").to_string()
            } else {
                localized!("Restauração não confirmada para {}. Leia os ganhos antes de tentar novamente.", "Could not verify restoration for {}. Read gains before retrying.", failed.join(", "))
            };
            return Err(localized!("Falha no ganho 0x{id:02X}: {error}. {recovery}", "Gain 0x{id:02X} failed: {error}. {recovery}"));
        }
    }
    Ok(())
}

#[cfg(test)]
mod gain_tests {
    use super::*;

    #[test]
    fn user_restore_only_touches_exposed_gain_pairs() {
        assert_eq!(user_defaults().map(|p| p.0), [0x14, 0x58, 0x44, 0x5A]);
    }

    #[test]
    fn failed_write_restores_both_sides_in_reverse_order() {
        let mut operations = Vec::new();
        let result = write_verified_gains(&[(1, 0.7), (2, 0.7)], &[0.3, 0.4], |id, value| {
            operations.push((id, value));
            if (id, value) == (2, 0.7) {
                Err("sem confirmação".into())
            } else {
                Ok(value)
            }
        });
        assert_eq!(operations, [(1, 0.7), (2, 0.7), (2, 0.4), (1, 0.3)]);
        assert!(result.unwrap_err().contains(text("Valores anteriores conferidos", "Previous values verified")));
    }

    #[test]
    fn profile_writes_only_the_gain_that_changed() {
        let mut operations = Vec::new();
        write_verified_gains(&[(1, 0.7), (2, 0.4)], &[0.3, 0.4], |id, value| {
            operations.push((id, value));
            Ok(value)
        }).unwrap();
        assert_eq!(operations, [(1, 0.7)]);
    }
}
