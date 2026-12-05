pub const TVC_CAS_HEADER_LEN: usize = 144;
/// Container block before the cassette stream (program header and payload).
pub const TVC_CAS_CONTAINER_LEN: usize = 128;
/// Container file type: unbuffered (program) and buffered (data) files.
pub const TVC_CAS_TYPE_UNBUFFERED: u8 = 0x11;
pub const TVC_CAS_TYPE_BUFFERED: u8 = 0x01;
pub const TVC_CAS_TYPE_BASIC: u8 = 0x01;
/// CAS header byte: non-zero means BASIC should auto-run after load.
pub const TVC_CAS_AUTOSTART_OFF: usize = 0x84;
/// Cassette BASIC-load profile: first payload byte is CPU address 19EFH.
pub const TVC_CAS_LOAD_ADDR: u16 = 0x19EF;
/// Exclusive end of the 64K TVC RAM load window.
pub const TVC_CAS_LOAD_END: u32 = 0xC000;

/// Linear CAS payload from 19EFH through the highest emitted end, with gaps zero-filled.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinearCasImage {
    pub bytes: Vec<u8>,
    pub load_addr: u16,
    pub payload_bytes: usize,
    pub padding_bytes: usize,
}

/// Sort addressed segments, zero-fill gaps from 19EFH, and require a BASIC stub at 19EFH.
pub fn flatten_cas_image(segments: &[(u16, &[u8])]) -> Result<LinearCasImage, String> {
    if segments.is_empty() {
        return Err("CAS flatten requires at least one segment".to_string());
    }
    let mut ordered: Vec<(u16, &[u8])> = segments
        .iter()
        .copied()
        .filter(|(_, bytes)| !bytes.is_empty())
        .collect();
    if ordered.is_empty() {
        return Err("CAS flatten requires at least one non-empty segment".to_string());
    }
    ordered.sort_by_key(|(addr, _)| *addr);
    let first = ordered[0].0;
    if first != TVC_CAS_LOAD_ADDR {
        return Err(format!(
            "CAS flatten requires the first segment at {TVC_CAS_LOAD_ADDR:04X}H (BASIC load), got {first:04X}H; a relocated BASIC image at 4000H is not a runnable cassette"
        ));
    }
    let mut prev_end = 0u32;
    let mut payload_bytes = 0usize;
    let mut max_end = 0u32;
    for (i, (addr, bytes)) in ordered.iter().enumerate() {
        let start = u32::from(*addr);
        let end = start + bytes.len() as u32;
        if end > TVC_CAS_LOAD_END {
            return Err(format!(
                "segment at {addr:04X}H ends at {end:04X}H, past {TVC_CAS_LOAD_END:04X}H"
            ));
        }
        if i > 0 && start < prev_end {
            return Err(format!(
                "segment at {addr:04X}H overlaps previous range ending at {prev_end:04X}H"
            ));
        }
        payload_bytes += bytes.len();
        max_end = max_end.max(end);
        prev_end = end;
    }
    let load = u32::from(TVC_CAS_LOAD_ADDR);
    let len = (max_end - load) as usize;
    let mut bytes = vec![0u8; len];
    for (addr, data) in &ordered {
        let offset = (*addr - TVC_CAS_LOAD_ADDR) as usize;
        bytes[offset..offset + data.len()].copy_from_slice(data);
    }
    crate::basic::detokenize_program(&bytes).map_err(|err| {
        format!("CAS flatten BASIC stub at {TVC_CAS_LOAD_ADDR:04X}H is invalid: {err}")
    })?;
    if bytes.first().copied() == Some(0) {
        return Err(format!(
            "CAS flatten BASIC stub at {TVC_CAS_LOAD_ADDR:04X}H is empty"
        ));
    }
    Ok(LinearCasImage {
        bytes,
        load_addr: TVC_CAS_LOAD_ADDR,
        payload_bytes,
        padding_bytes: len - payload_bytes,
    })
}

/// True when a TVC CAS header requests auto-run after load or inject.
pub fn tvc_cas_autostarts(data: &[u8]) -> bool {
    data.len() > TVC_CAS_AUTOSTART_OFF && data[0] == 0x11 && data[TVC_CAS_AUTOSTART_OFF] != 0
}

/// Encode the 128-byte CAS container block that precedes a `stream_len`-byte
/// cassette stream (the 16-byte program header and payload).
pub fn encode_cas_container(file_type: u8, stream_len: usize) -> [u8; TVC_CAS_CONTAINER_LEN] {
    let file_size = TVC_CAS_CONTAINER_LEN + stream_len;
    let blocks = file_size / 128;
    let remainder = file_size % 128;
    let mut block = [0; TVC_CAS_CONTAINER_LEN];
    block[0] = file_type;
    block[2] = (blocks & 0xFF) as u8;
    block[3] = (blocks >> 8) as u8;
    block[4] = (remainder & 0xFF) as u8;
    block[5] = (remainder >> 8) as u8;
    block
}

/// Split a CAS file into its file type and the cassette stream after the
/// 128-byte container block. The declared size is honored when it fits.
pub fn decode_cas_container(data: &[u8]) -> Option<(u8, &[u8])> {
    if data.len() < TVC_CAS_CONTAINER_LEN
        || !matches!(data[0], TVC_CAS_TYPE_UNBUFFERED | TVC_CAS_TYPE_BUFFERED)
    {
        return None;
    }
    let blocks = u16::from_le_bytes([data[2], data[3]]) as usize;
    let remainder = u16::from_le_bytes([data[4], data[5]]) as usize;
    let declared = blocks * 128 + remainder;
    let end = if declared > TVC_CAS_CONTAINER_LEN {
        declared.min(data.len())
    } else {
        data.len()
    };
    Some((data[0], &data[TVC_CAS_CONTAINER_LEN..end]))
}

/// Build a TVC CAS container: 144-byte header followed by payload.
pub fn encode_tvc_cas(payload: &[u8], file_type: u8, autostart: u8, load_addr: u16) -> Vec<u8> {
    let dfsize = TVC_CAS_HEADER_LEN + payload.len();
    let mut cas = vec![0; dfsize];
    cas[..TVC_CAS_CONTAINER_LEN].copy_from_slice(&encode_cas_container(
        TVC_CAS_TYPE_UNBUFFERED,
        dfsize - TVC_CAS_CONTAINER_LEN,
    ));
    cas[0x80] = 0x00;
    cas[0x81] = file_type;
    cas[0x82] = (payload.len() & 0xFF) as u8;
    cas[0x83] = (payload.len() >> 8) as u8;
    cas[TVC_CAS_AUTOSTART_OFF] = autostart;
    cas[0x87] = (load_addr & 0xFF) as u8;
    cas[0x88] = (load_addr >> 8) as u8;
    cas[TVC_CAS_HEADER_LEN..].copy_from_slice(payload);
    cas
}

#[cfg(test)]
#[path = "cas_tests.rs"]
mod tests;
