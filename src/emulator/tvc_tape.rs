//! The TVC tape format: blocks, sectors and CRCs as the BASIC 1.2 ROM writes
//! them (see info/tvc.md, "CAS Cassette Representation").
//!
//! [`decode_edges`] turns the cycle times of the cassette output's edges into
//! the bytes of each block, measuring periods as the ROM reader does;
//! [`Block::parse`] checks a block's framing and CRCs. [`TvcTapeFile`] is
//! one file on a tape; [`encode_tzx`] writes files as a `.tvt` (TZX) image
//! and [`decode_files`] finds them in a parsed tape again.

use crate::cas::{
    TVC_CAS_TYPE_BUFFERED, TVC_CAS_TYPE_UNBUFFERED, decode_cas_container, encode_cas_container,
};
use crate::tzx::{Segment, TZX_CLOCK_HZ, Tape};

/// The TVC's CPU clock, which the ROM times the tape signal with.
pub const TVC_CLOCK_HZ: u64 = 3_125_000;

/// Gap between two blocks: the ROM waits about a second with the motor on
/// before each pilot. Anything longer than this many cycles without an edge
/// ends a block.
pub const BLOCK_GAP_CYCLES: u64 = 100_000;

/// Pilot periods the ROM reader wants before it trusts the average.
const MIN_PILOT_PERIODS: usize = 64;

pub const BLOCK_HEADER: u8 = 0xFF;
pub const BLOCK_DATA: u8 = 0x00;
pub const BLOCK_MARKER: u8 = 0x6A;

/// The tape CRC (info/tvc.md, "CRC"), one bit at a time.
pub fn crc_bit(crc: u16, bit: bool) -> u16 {
    let carry = (((crc >> 8) as u8) ^ if bit { 0x80 } else { 0x00 }) & 0x80 != 0;
    let mut crc = crc;
    if carry {
        crc ^= 0x0810;
    }
    crc <<= 1;
    if carry {
        crc |= 1;
    }
    crc
}

pub fn crc_bytes(mut crc: u16, bytes: &[u8]) -> u16 {
    for byte in bytes {
        for i in 0..8 {
            crc = crc_bit(crc, (byte >> i) & 1 != 0);
        }
    }
    crc
}

/// The bytes of one block as the reader sees them: everything after the
/// sync period, starting with the `00H` byte outside the CRC.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RawBlock {
    /// Cycle of the block's first edge.
    pub start: u64,
    /// Index of that edge in the edges decoded.
    pub first_edge: usize,
    pub pilot_periods: usize,
    pub bytes: Vec<u8>,
}

/// Splits edge times (cycles) into blocks at gaps and decodes each one: a
/// pilot, a sync half period clearly longer than the pilot's, then bits,
/// one full period each, shorter than the pilot period for a 1. Bytes are
/// least significant bit first. Trailing pilot periods after the last whole
/// byte are dropped. Stretches that do not start with a pilot are skipped.
pub fn decode_edges(edges: &[u64]) -> Vec<RawBlock> {
    let mut blocks = Vec::new();
    let mut start = 0;
    for i in 1..=edges.len() {
        if i == edges.len() || edges[i] - edges[i - 1] > BLOCK_GAP_CYCLES {
            if let Some(mut block) = decode_block(&edges[start..i]) {
                block.first_edge = start;
                blocks.push(block);
            }
            start = i;
        }
    }
    blocks
}

fn decode_block(edges: &[u64]) -> Option<RawBlock> {
    let halves: Vec<u64> = edges.windows(2).map(|w| w[1] - w[0]).collect();
    // The pilot: half periods within an eighth of the first few.
    let first = *halves.first()?;
    let pilot_halves = halves
        .iter()
        .take_while(|&&half| half.abs_diff(first) * 8 < first)
        .count();
    if pilot_halves < MIN_PILOT_PERIODS * 2 {
        return None;
    }
    let pilot_half = halves[..pilot_halves].iter().sum::<u64>() / pilot_halves as u64;
    // The sync: two half periods at least 1.25 times the pilot's.
    let mut i = pilot_halves;
    if halves.get(i)? * 4 < pilot_half * 5 {
        return None;
    }
    i += 2;
    let pilot_period = pilot_half * 2;
    let mut bits = Vec::new();
    while i + 1 < halves.len() {
        bits.push(halves[i] + halves[i + 1] < pilot_period);
        i += 2;
    }
    let bytes = bits
        .as_chunks::<8>()
        .0
        .iter()
        .map(|bits| {
            bits.iter()
                .enumerate()
                .fold(0u8, |byte, (n, &bit)| byte | (bit as u8) << n)
        })
        .collect();
    Some(RawBlock {
        start: edges[0],
        first_edge: 0,
        pilot_periods: pilot_halves / 2,
        bytes,
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sector {
    pub number: u8,
    pub data: Vec<u8>,
    /// `FFH` after the last sector of the file, else `00H`.
    pub end: u8,
}

/// One tape block: a header (`FFH`) or data (`00H`) block of a file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Block {
    pub block_type: u8,
    /// `11H` unbuffered, `01H` buffered.
    pub file_type: u8,
    pub protect: u8,
    pub sectors: Vec<Sector>,
}

impl Block {
    /// Parses the bytes after the sync (`00H`, `6AH`, ...) and checks every
    /// sector's CRC. Bytes after the last sector are ignored, so a raw
    /// block may carry the decoded trailer.
    pub fn parse(bytes: &[u8]) -> Result<Block, String> {
        let mut pos = 0;
        let mut take = |n: usize| -> Result<&[u8], String> {
            let slice = bytes
                .get(pos..pos + n)
                .ok_or_else(|| format!("block ends at byte {}", bytes.len()))?;
            pos += n;
            Ok(slice)
        };
        let head = take(6)?;
        if head[1] != BLOCK_MARKER {
            return Err(format!("no 6AH marker (found {:02X}H)", head[1]));
        }
        let (block_type, file_type, protect, count) = (head[2], head[3], head[4], head[5]);
        let mut crc = crc_bytes(0, &head[1..]);
        let mut sectors = Vec::new();
        for n in 0..count {
            if n > 0 {
                crc = 0;
            }
            let number_and_len = take(2)?;
            let (number, len) = (number_and_len[0], number_and_len[1]);
            let len = if len == 0 { 256 } else { len as usize };
            let data = take(len)?.to_vec();
            let end = take(1)?[0];
            let stored = take(2)?;
            crc = crc_bytes(crc, number_and_len);
            crc = crc_bytes(crc, &data);
            crc = crc_bytes(crc, &[end]);
            let stored = u16::from_le_bytes([stored[0], stored[1]]);
            if crc != stored {
                return Err(format!(
                    "sector {number}: CRC {stored:04X}H, computed {crc:04X}H"
                ));
            }
            sectors.push(Sector { number, data, end });
        }
        Ok(Block {
            block_type,
            file_type,
            protect,
            sectors,
        })
    }
}

impl Block {
    /// The bytes the ROM writes for this block after the sync: `00H`, then
    /// the CRC-covered fields and sectors.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = vec![
            0x00,
            BLOCK_MARKER,
            self.block_type,
            self.file_type,
            self.protect,
            self.sectors.len() as u8,
        ];
        let mut crc_start = 1;
        for sector in &self.sectors {
            out.push(sector.number);
            out.push(sector.data.len() as u8); // 256 is 00H
            out.extend_from_slice(&sector.data);
            out.push(sector.end);
            let crc = crc_bytes(0, &out[crc_start..]);
            out.extend(crc.to_le_bytes());
            crc_start = out.len();
        }
        out
    }
}

/// Longest file name the ROM keeps.
pub const MAX_NAME_LEN: usize = 16;

/// One file on a TVC tape.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TvcTapeFile {
    /// The name as the ROM writes it: at most 16 bytes, upper-cased.
    pub name: Vec<u8>,
    /// `11H` unbuffered (programs, `SAVE`), `01H` buffered (`OPEN OUTPUT`).
    pub file_type: u8,
    pub protect: u8,
    /// What the blocks carry after the name, which is what a `.cas` holds
    /// after its container block: for an unbuffered file the 16-byte program
    /// header and the payload, for a buffered file the data.
    pub stream: Vec<u8>,
}

/// Bytes of an unbuffered file that go into the header sector.
const PROGRAM_HEADER_LEN: usize = 16;

impl TvcTapeFile {
    /// A file from a `.cas` image. The tape name is `name` upper-cased, as
    /// the historical converter and VT-DOS (`PONG.CAS`) name it; characters
    /// outside ASCII are dropped.
    pub fn from_cas(name: &str, cas: &[u8]) -> Result<TvcTapeFile, String> {
        let (file_type, stream) =
            decode_cas_container(cas).ok_or("not a CAS file: no 11H or 01H container block")?;
        if file_type == TVC_CAS_TYPE_UNBUFFERED && stream.len() < PROGRAM_HEADER_LEN {
            return Err("CAS file has no program header".to_string());
        }
        Ok(TvcTapeFile {
            name: tape_name(name),
            file_type,
            protect: 0,
            stream: stream.to_vec(),
        })
    }

    /// The `.cas` image of this file.
    pub fn to_cas(&self) -> Vec<u8> {
        let mut cas = encode_cas_container(self.file_type, self.stream.len()).to_vec();
        cas.extend_from_slice(&self.stream);
        cas
    }

    pub fn name_text(&self) -> String {
        String::from_utf8_lossy(&self.name).into_owned()
    }

    /// `NAME, program, 6798 bytes`: the kind and the payload length (a
    /// program's without its 16-byte header).
    pub fn describe(&self) -> String {
        let (kind, len) = if self.file_type == TVC_CAS_TYPE_UNBUFFERED {
            (
                "program",
                self.stream.len().saturating_sub(PROGRAM_HEADER_LEN),
            )
        } else {
            ("data", self.stream.len())
        };
        let name = self.name_text();
        let name = if name.is_empty() { "(no name)" } else { &name };
        format!("{name}, {kind}, {len} bytes")
    }

    /// A host file name for the file's `.cas`: the tape name with `.cas`
    /// added unless it already ends so, and characters a file system
    /// rejects replaced.
    pub fn cas_file_name(&self) -> String {
        let mut name: String = self
            .name_text()
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || "._-+ ".contains(c) {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        if name.trim().is_empty() {
            name = "NONAME".to_string();
        }
        if !name.to_ascii_lowercase().ends_with(".cas") {
            name.push_str(".cas");
        }
        name
    }

    /// The file's blocks, as the ROM writes them.
    pub fn blocks(&self) -> Vec<Block> {
        let mut name = vec![self.name.len() as u8];
        name.extend_from_slice(&self.name);
        let block = |block_type, sectors| Block {
            block_type,
            file_type: self.file_type,
            protect: self.protect,
            sectors,
        };
        let (header_extra, data) = if self.file_type == TVC_CAS_TYPE_UNBUFFERED {
            let split = PROGRAM_HEADER_LEN.min(self.stream.len());
            (&self.stream[..split], &self.stream[split..])
        } else {
            (&[][..], &self.stream[..])
        };
        let mut header_data = name;
        header_data.extend_from_slice(header_extra);
        let chunks: Vec<&[u8]> = data.chunks(256).collect();
        let header_end = if chunks.is_empty() { 0xFF } else { 0x00 };
        let mut blocks = vec![block(
            BLOCK_HEADER,
            vec![Sector {
                number: 0,
                data: header_data,
                end: header_end,
            }],
        )];
        let sector = |index: usize, chunk: &[u8]| Sector {
            number: (index + 1) as u8,
            data: chunk.to_vec(),
            end: if index + 1 == chunks.len() {
                0xFF
            } else {
                0x00
            },
        };
        if self.file_type == TVC_CAS_TYPE_UNBUFFERED {
            // One block output: all sectors in one data block.
            if !chunks.is_empty() {
                let sectors = chunks
                    .iter()
                    .enumerate()
                    .map(|(i, c)| sector(i, c))
                    .collect();
                blocks.push(block(BLOCK_DATA, sectors));
            }
        } else {
            // One block per 256 bytes written.
            for (i, chunk) in chunks.iter().enumerate() {
                blocks.push(block(BLOCK_DATA, vec![sector(i, chunk)]));
            }
        }
        blocks
    }

    /// Rebuilds a file from its blocks: a header block, then data blocks up
    /// to the sector whose end byte is `FFH`. Returns the file and the
    /// number of blocks it used.
    fn from_blocks(blocks: &[Block]) -> Result<(TvcTapeFile, usize), String> {
        let header = blocks.first().ok_or("no blocks")?;
        if header.block_type != BLOCK_HEADER {
            return Err("a data block without a header".to_string());
        }
        if !matches!(
            header.file_type,
            TVC_CAS_TYPE_UNBUFFERED | TVC_CAS_TYPE_BUFFERED
        ) {
            return Err(format!("unknown file type {:02X}H", header.file_type));
        }
        let sector = header.sectors.first().ok_or("an empty header block")?;
        let name_len = *sector.data.first().ok_or("an empty header sector")? as usize;
        let name = sector
            .data
            .get(1..1 + name_len)
            .ok_or("the file name is longer than the header")?
            .to_vec();
        let mut file = TvcTapeFile {
            name,
            file_type: header.file_type,
            protect: header.protect,
            stream: sector.data[1 + name_len..].to_vec(),
        };
        let mut used = 1;
        let mut ended = sector.end == 0xFF;
        while !ended {
            let Some(block) = blocks.get(used) else {
                return Err(format!(
                    "{}: the tape ends inside the file",
                    file.name_text()
                ));
            };
            if block.block_type != BLOCK_DATA {
                return Err(format!(
                    "{}: a header block inside the file",
                    file.name_text()
                ));
            }
            for sector in &block.sectors {
                file.stream.extend_from_slice(&sector.data);
                ended |= sector.end == 0xFF;
            }
            used += 1;
            if block.sectors.is_empty() {
                ended = true;
            }
        }
        Ok((file, used))
    }
}

fn tape_name(name: &str) -> Vec<u8> {
    name.chars()
        .filter(char::is_ascii)
        .map(|ch| ch.to_ascii_uppercase() as u8)
        .take(MAX_NAME_LEN)
        .collect()
}

// TZX timing, in 3.5 MHz T-states (info/tvc.md, "TZX representation").
pub const TZX_PILOT: u16 = 819;
pub const TZX_SYNC: u16 = 1287;
pub const TZX_ZERO: u16 = 964;
pub const TZX_ONE: u16 = 677;
pub const TZX_HEADER_PILOT_PULSES: u16 = 20_480;
pub const TZX_DATA_PILOT_PULSES: u16 = 10_240;
pub const TZX_TAIL_PULSES: u16 = 10;
/// The ROM's motor-start delay before each block.
pub const TZX_BLOCK_PAUSE_MS: u16 = 1046;

/// Writes `files` as a TZX 1.20 image (`.tvt`), with an archive-info title
/// when one is given.
pub fn encode_tzx(files: &[TvcTapeFile], title: Option<&str>) -> Vec<u8> {
    let mut out = blank_tzx();
    if let Some(title) = title.filter(|title| !title.is_empty()) {
        let text = &title.as_bytes()[..title.len().min(255)];
        out.push(0x32);
        out.extend(((text.len() + 3) as u16).to_le_bytes());
        out.extend([1, 0x00, text.len() as u8]);
        out.extend_from_slice(text);
    }
    for block in files.iter().flat_map(TvcTapeFile::blocks) {
        push_tzx_block(
            &mut out,
            &block.to_bytes(),
            block.block_type == BLOCK_HEADER,
        );
    }
    out
}

/// One TVC block as TZX blocks: the gap before it, the turbo-speed data
/// and the tail tone.
fn push_tzx_block(out: &mut Vec<u8>, bytes: &[u8], header: bool) {
    out.push(0x20);
    out.extend(TZX_BLOCK_PAUSE_MS.to_le_bytes());

    let pilot = if header {
        TZX_HEADER_PILOT_PULSES
    } else {
        TZX_DATA_PILOT_PULSES
    };
    // TZX plays bits most significant first; the TVC sends the least.
    let data: Vec<u8> = bytes.iter().map(|b| b.reverse_bits()).collect();
    out.push(0x11);
    for value in [TZX_PILOT, TZX_SYNC, TZX_SYNC, TZX_ZERO, TZX_ONE, pilot] {
        out.extend(value.to_le_bytes());
    }
    out.push(8);
    out.extend(0u16.to_le_bytes());
    out.extend(&(data.len() as u32).to_le_bytes()[..3]);
    out.extend(data);

    out.push(0x12);
    out.extend(TZX_PILOT.to_le_bytes());
    out.extend(TZX_TAIL_PULSES.to_le_bytes());
}

/// TZX blocks (no file header) for the cassette output's edges, in TVC
/// cycles, as a recording deck would put them on tape. Each burst of edges
/// between gaps becomes a turbo block when it decodes as one valid TVC
/// block, and pulse sequences (`13H`) of the measured lengths otherwise,
/// so nothing written is lost.
pub fn recording_to_tzx(edges: &[u64]) -> Vec<u8> {
    let mut out = Vec::new();
    for burst in edges.chunk_by(|a, b| b - a <= BLOCK_GAP_CYCLES) {
        let decoded = decode_edges(burst);
        if let [raw] = decoded.as_slice()
            && let Ok(block) = Block::parse(&raw.bytes)
        {
            push_tzx_block(
                &mut out,
                &block.to_bytes(),
                block.block_type == BLOCK_HEADER,
            );
            continue;
        }
        out.push(0x20);
        out.extend(TZX_BLOCK_PAUSE_MS.to_le_bytes());
        let t_states = |cycles: u64| (cycles * TZX_CLOCK_HZ / TVC_CLOCK_HZ).clamp(1, 0xFFFF) as u16;
        let mut pulses: Vec<u16> = burst.windows(2).map(|w| t_states(w[1] - w[0])).collect();
        // The last edge starts a pulse as long as the one before it.
        pulses.push(pulses.last().copied().unwrap_or(TZX_PILOT));
        for chunk in pulses.chunks(255) {
            out.push(0x13);
            out.push(chunk.len() as u8);
            for pulse in chunk {
                out.extend(pulse.to_le_bytes());
            }
        }
    }
    out
}

/// A TZX image with nothing on it.
pub fn blank_tzx() -> Vec<u8> {
    b"ZXTape!\x1A\x01\x14".to_vec()
}

/// `image` (a TZX that parsed as `tape`) with `recorded` TZX blocks written
/// at segment `position`: the blocks that start before it stay, the rest
/// are recorded over, as on a cassette.
pub fn splice_recording(image: &[u8], tape: &Tape, position: usize, recorded: &[u8]) -> Vec<u8> {
    let cut = tape
        .blocks
        .iter()
        .find(|block| block.segment >= position)
        .map_or(image.len(), |block| block.offset);
    let mut out = if image.starts_with(b"ZXTape!") {
        image[..cut.max(10)].to_vec()
    } else {
        blank_tzx()
    };
    out.extend_from_slice(recorded);
    out
}

/// The edges of a parsed tape, in TVC cycles: one at the start of each
/// pulse, and at each level change of a direct recording.
pub fn tape_edges(tape: &Tape) -> Vec<u64> {
    tape_edges_and_segments(tape).0
}

/// [`tape_edges`], with the segment index of each edge.
fn tape_edges_and_segments(tape: &Tape) -> (Vec<u64>, Vec<usize>) {
    let mut edges = Vec::new();
    let mut edge_segments = Vec::new();
    let mut t_states = 0u64;
    let mut level = false;
    for (index, segment) in tape.segments.iter().enumerate() {
        let cycles = |t: u64| t * TVC_CLOCK_HZ / TZX_CLOCK_HZ;
        match *segment {
            Segment::Pulse(t) => {
                edges.push(cycles(t_states));
                edge_segments.push(index);
                level = !level;
                t_states += t as u64;
            }
            Segment::Level { high, t_states: t } => {
                if high != level {
                    edges.push(cycles(t_states));
                    edge_segments.push(index);
                    level = high;
                }
                t_states += t as u64;
            }
            Segment::Pause(t) => {
                level = false;
                t_states += t as u64;
            }
            Segment::Stop | Segment::Stop48k => {}
        }
    }
    (edges, edge_segments)
}

/// A TVC file found on a tape.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FoundFile {
    /// Index of the file's header among the tape's decoded blocks.
    pub block: usize,
    /// The tape segment the header's pilot starts at (0 for blocks not
    /// decoded from a [`Tape`]).
    pub segment: usize,
    pub file: TvcTapeFile,
}

/// Finds the TVC files on a tape. Blocks that do not decode, or do not
/// form a whole file, are skipped and reported in the second list.
pub fn decode_files(tape: &Tape) -> (Vec<FoundFile>, Vec<String>) {
    let (edges, segments) = tape_edges_and_segments(tape);
    let raw = decode_edges(&edges);
    let (mut files, errors) = decode_raw_files(&raw);
    for found in &mut files {
        found.segment = segments[raw[found.block].first_edge];
    }
    (files, errors)
}

/// [`decode_files`] for blocks already decoded from edges.
pub fn decode_raw_files(raw: &[RawBlock]) -> (Vec<FoundFile>, Vec<String>) {
    let mut errors = Vec::new();
    let blocks: Vec<Option<Block>> = raw
        .iter()
        .enumerate()
        .map(|(index, raw)| {
            Block::parse(&raw.bytes)
                .map_err(|err| errors.push(format!("block {index}: {err}")))
                .ok()
        })
        .collect();
    let mut files = Vec::new();
    let mut index = 0;
    while index < blocks.len() {
        let run: Vec<Block> = blocks[index..]
            .iter()
            .map_while(|block| block.clone())
            .collect();
        match TvcTapeFile::from_blocks(&run) {
            Ok((file, used)) => {
                files.push(FoundFile {
                    block: index,
                    segment: 0,
                    file,
                });
                index += used;
            }
            Err(err) => {
                if !run.is_empty() {
                    errors.push(format!("block {index}: {err}"));
                }
                index += 1;
            }
        }
    }
    (files, errors)
}

#[cfg(test)]
#[path = "tvc_tape_tests.rs"]
mod tests;

/// Sample rate of the WAVs [`wav_samples`] renders.
pub const WAV_SAMPLE_RATE: u64 = 44_100;
const WAV_SILENCE: u8 = 0x80;
const WAV_HIGH: u8 = 0xF8;
const WAV_LOW: u8 = 0x08;
/// Silence after the last edge, in cycles (half a second).
const WAV_TRAILER_CYCLES: u64 = TVC_CLOCK_HZ / 2;

/// 8-bit unsigned mono samples at [`WAV_SAMPLE_RATE`] for `edges` (TVC
/// cycles): the signal swings at each edge, and a stretch longer than a
/// block gap with no edge is silence.
pub fn wav_samples(edges: &[u64]) -> Vec<u8> {
    let sample_at =
        |cycle: u64| ((cycle * WAV_SAMPLE_RATE + TVC_CLOCK_HZ / 2) / TVC_CLOCK_HZ) as usize;
    let fill = |samples: &mut Vec<u8>, end: u64, value: u8| {
        let end = sample_at(end);
        if end > samples.len() {
            samples.resize(end, value);
        }
    };
    let mut samples = Vec::new();
    let mut previous = 0;
    for (index, &edge) in edges.iter().enumerate() {
        fill(&mut samples, edge, WAV_SILENCE);
        let end = match edges.get(index + 1) {
            Some(&next) if next - edge <= BLOCK_GAP_CYCLES => next,
            // A block's last pulse lasts as long as the one before it.
            _ => edge + (edge - previous).min(BLOCK_GAP_CYCLES),
        };
        let value = if index % 2 == 0 { WAV_HIGH } else { WAV_LOW };
        fill(&mut samples, end, value);
        previous = edge;
    }
    fill(
        &mut samples,
        edges.last().copied().unwrap_or(0) + WAV_TRAILER_CYCLES,
        WAV_SILENCE,
    );
    samples
}

/// A RIFF WAV file of 8-bit mono `samples` at [`WAV_SAMPLE_RATE`].
pub fn wav_bytes(samples: &[u8]) -> Vec<u8> {
    let rate = WAV_SAMPLE_RATE as u32;
    let data_len = samples.len() as u32;
    let mut wav = Vec::with_capacity(44 + samples.len());
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(36 + data_len).to_le_bytes());
    wav.extend_from_slice(b"WAVEfmt ");
    wav.extend_from_slice(&16u32.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes()); // PCM
    wav.extend_from_slice(&1u16.to_le_bytes()); // mono
    wav.extend_from_slice(&rate.to_le_bytes());
    wav.extend_from_slice(&rate.to_le_bytes()); // bytes per second
    wav.extend_from_slice(&1u16.to_le_bytes()); // block align
    wav.extend_from_slice(&8u16.to_le_bytes()); // bits per sample
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&data_len.to_le_bytes());
    wav.extend_from_slice(samples);
    wav
}

/// The TVC files of a `.cas` (one file, named after `file_name`) or of a
/// TZX image (`.tvt`, `.tzx`), with the messages for blocks that did not
/// decode.
pub fn read_tape_files(
    file_name: &str,
    data: &[u8],
) -> Result<(Vec<TvcTapeFile>, Vec<String>), String> {
    if data.starts_with(b"ZXTape!") {
        let tape = Tape::parse(data)?;
        let (files, errors) = decode_files(&tape);
        Ok((files.into_iter().map(|found| found.file).collect(), errors))
    } else {
        let base = std::path::Path::new(file_name)
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or(file_name);
        Ok((vec![TvcTapeFile::from_cas(base, data)?], Vec::new()))
    }
}
