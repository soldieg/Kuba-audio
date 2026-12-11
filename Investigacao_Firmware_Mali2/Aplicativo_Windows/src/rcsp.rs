//! Identifica envelopes FE DC BA [flags] [opcode] [len big-endian] [data] EF.
//! Formato documentado para determinadas implementacoes JieLi; nao inferir compatibilidade do Mali 2.
const MAGIC: [u8; 3] = [0xFE, 0xDC, 0xBA];
pub const MAX_PAYLOAD: usize = 16384;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    pub offset: u64,
    pub opcode: u8,
    pub flags: u8,
    pub payload: Vec<u8>,
}
impl Frame {
    pub fn packet_len(&self) -> usize { 8 + self.payload.len() }
}

#[derive(Debug, Default)]
pub struct Decoder {
    pending: Vec<u8>,
    start_offset: u64,
    pub skipped: u64,
    pub invalid: u64,
    pub total_frames: u64,
}
impl Decoder {
    pub fn new() -> Self { Self::default() }
    pub fn pending_len(&self) -> usize { self.pending.len() }
    pub fn push(&mut self, input: &[u8]) -> Vec<Frame> {
        self.pending.extend_from_slice(input);
        let mut frames = Vec::new();
        loop {
            let start = self.pending.windows(3).position(|v| v == MAGIC.as_slice());
            let Some(pos) = start else {
                // Guardar ate dois bytes para preservar um cabecalho dividido entre leituras.
                let keep = if self.pending.ends_with(&MAGIC[..2]) { 2 }
                    else if self.pending.last() == Some(&MAGIC[0]) { 1 }
                    else { 0 };
                let drop = self.pending.len().saturating_sub(keep);
                self.discard(drop, false);
                break;
            };
            if pos > 0 { self.discard(pos, false); }
            if self.pending.len() < 7 { break; }
            let payload_len = u16::from_be_bytes([self.pending[5], self.pending[6]]) as usize;
            if payload_len > MAX_PAYLOAD {
                self.discard(1, true);
                continue;
            }
            let full_len = 8 + payload_len;
            if self.pending.len() < full_len { break; }
            if self.pending[full_len - 1] != 0xEF {
                self.discard(1, true);
                continue;
            }
            frames.push(Frame {
                offset: self.start_offset,
                opcode: self.pending[4],
                flags: self.pending[3],
                payload: self.pending[7..full_len - 1].to_vec(),
            });
            self.pending.drain(..full_len);
            self.start_offset += full_len as u64;
            self.total_frames += 1;
        }
        frames
    }
    fn discard(&mut self, amount: usize, invalid: bool) {
        self.pending.drain(..amount);
        self.start_offset += amount as u64;
        self.skipped += amount as u64;
        if invalid { self.invalid += 1; }
    }
}
/// Exactly one read-only target feature request (0x03), caller supplies sequence and platform ID.
/// Header follows SDK JS format: FE DC BA [flags 0xC0] [opcode 0x03] [BE length 6] [seq, mask 0xffffffff, platform] EF.
/// 0 = Android-style client identification; 1 = iOS; 2 = WeChat. No fallback commands.
pub fn target_info_query(sequence: u8, platform: u8) -> Vec<u8> {
    let mut frame=vec![0xFE,0xDC,0xBA,0xC0,0x03,0x00,0x06,sequence];
    frame.extend_from_slice(&[0xFF,0xFF,0xFF,0xFF,platform,0xEF]);
    frame
}
pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02X}")).collect::<Vec<_>>().join(" ")
}
pub fn escape_json(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c.is_control() => out.push_str(&format!("\\u{:04X}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"'); out
}

#[cfg(test)]
mod tests {
    use super::*;
    fn packet(opcode: u8, flags: u8, data: &[u8]) -> Vec<u8> {
        let mut b = vec![0xFE, 0xDC, 0xBA, flags, opcode];
        b.extend_from_slice(&(data.len() as u16).to_be_bytes());
        b.extend_from_slice(data);
        b.push(0xEF);
        b
    }
    #[test] fn documented_get_target_info_request() {
        let p = target_info_query(1, 0);
        assert_eq!(p, vec![0xFE,0xDC,0xBA,0xC0,0x03,0x00,0x06,0x01,0xFF,0xFF,0xFF,0xFF,0x00,0xEF]);
        let mut parser = Decoder::new();
        let f=parser.push(&p);
        assert_eq!(f.len(),1);
        assert_eq!(f[0].opcode,0x03);
        assert_eq!(f[0].flags,0xC0);
        assert_eq!(f[0].payload,vec![1,255,255,255,255,0]);
    }
    #[test] fn documented_response_example() {
        let p=[0xFE,0xDC,0xBA,0x00,0x03,0x00,0x03,0x00,0x01,0xAA,0xEF];
        let mut d=Decoder::new(); let f=d.push(&p);
        assert_eq!(f.len(),1);
        assert_eq!(f[0].opcode,3);
        assert_eq!(f[0].payload[0..2],[0,1]);
    }
    #[test] fn packet_empty() {
        let mut d = Decoder::new(); let frames = d.push(&packet(1, 0, &[]));
        assert_eq!(frames.len(), 1); assert_eq!(frames[0].packet_len(), 8);
        assert_eq!(frames[0].opcode, 1);
    }
    #[test] fn packet_fragmented() {
        let p = packet(0xE2, 0x80, &[0xAA, 0xBB, 0xCC]);
        let mut d = Decoder::new(); let mut all = Vec::new();
        for c in p.chunks(2) { all.extend(d.push(c)); }
        assert_eq!(all.len(), 1); assert_eq!(all[0].payload, [0xAA,0xBB,0xCC]);
    }
    #[test] fn multiple_packets_and_noise() {
        let mut p = vec![0x11,0x22]; p.extend(packet(3,4,&[5])); p.extend(packet(6,7,&[8,9]));
        let mut d = Decoder::new(); let frames = d.push(&p);
        assert_eq!(frames.len(),2); assert_eq!(frames[0].offset,2); assert_eq!(frames[1].opcode,6);
    }
    #[test] fn invalid_footer_resync() {
        let mut p = packet(1,0,&[]); *p.last_mut().unwrap()=0x00;
        p.extend(packet(2,3,&[]));
        let mut d=Decoder::new(); let frames=d.push(&p);
        assert_eq!(frames.len(),1); assert_eq!(frames[0].opcode,2); assert!(d.invalid>0);
    }
    #[test] fn absurd_length_resync() {
        let mut p=vec![0xFE,0xDC,0xBA,1,0,0xFF,0xFF,0xEF];
        p.extend(packet(4,5,&[]));
        let mut d=Decoder::new(); let frames=d.push(&p);
        assert_eq!(frames.len(),1); assert_eq!(frames[0].opcode,4);
    }
    #[test] fn preserve_partial_magic() {
        let mut d=Decoder::new(); assert!(d.push(&[0,0xFE,0xDC]).is_empty());
        let frames=d.push(&[0xBA,1,0,0,0,0xEF]);
        assert_eq!(frames.len(),1); assert_eq!(frames[0].offset,1);
    }
    #[test] fn empty_random_bytes_do_not_prove_rcsp() {
        let mut d=Decoder::new(); assert!(d.push(b"KUBA MALI 2").is_empty());
        assert_eq!(d.total_frames,0);
    }
}
