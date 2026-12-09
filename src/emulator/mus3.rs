//! Song packing for the `3ch_adsr` music player
//! ([coding/lib/tvc3ch_adsr.inc](../../coding/lib/tvc3ch_adsr.inc)).
//!
//! Szalontai's row format stores three bytes per row (one per channel), with
//! `SKIP` for "keep playing"; SID conversions repeat every pattern in full.
//! The packed format the ported player reads keeps each channel as its own
//! stream of blocks:
//!
//! - a block is a run of channel codes ending in [`END_BLOCK`]; codes
//!   `0..=134` are the original ones (`ADSRxx` prefixes still take no row),
//!   [`WAIT_BASE`]` + n` (n = 1..=[`MAX_WAIT`]) holds the channel for n rows;
//! - an order list per channel: block indices (0..=254), ended by
//!   [`END_ORDER`]; at the end the channel starts its order list again;
//! - a block table per channel: the 2-byte address of each block.
//!
//! Every channel covers the same number of rows, so the channels loop
//! together, as the original `LOOP` did.

use std::collections::HashMap;
use std::fmt::Write as _;

pub const SKIP: u8 = 0;
pub const MUTE: u8 = 86;
pub const FRQINC00: u8 = 87;
pub const FRQDEC00: u8 = 103;
pub const ADSR00: u8 = 119;
pub const ADSR0F: u8 = 134;
pub const LOOP: u8 = 0xFF;
/// `WAIT_BASE + n` holds the channel for `n` rows.
pub const WAIT_BASE: u8 = 134;
pub const MAX_WAIT: u8 = 120;
pub const END_BLOCK: u8 = 0xFF;
pub const END_ORDER: u8 = 0xFF;
const MAX_BLOCKS: usize = 255;
const BLOCK_ROWS: [usize; 12] = [4, 6, 8, 12, 16, 24, 32, 48, 64, 96, 128, 192];

/// One channel's entry in a row: `ADSRxx` prefixes, then the code that
/// takes the row (a note, `MUTE`, `SKIP`, `FRQINCxx` or `FRQDECxx`).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Cell {
    pub prefixes: Vec<u8>,
    pub code: u8,
}

pub type Row = [Cell; 3];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackedChannel {
    pub blocks: Vec<Vec<u8>>,
    pub order: Vec<u8>,
    /// Rows per block the packer chose.
    pub block_rows: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackedSong {
    pub rows: usize,
    pub channels: [PackedChannel; 3],
}

impl PackedChannel {
    /// Bytes in memory: blocks, order list with its end, block table.
    pub fn size(&self) -> usize {
        self.blocks.iter().map(Vec::len).sum::<usize>()
            + self.order.len()
            + 1
            + 2 * self.blocks.len()
    }
}

impl PackedSong {
    /// Bytes in memory, including the 6-word header.
    pub fn size(&self) -> usize {
        12 + self.channels.iter().map(PackedChannel::size).sum::<usize>()
    }
}

/// Value of one symbol of the row format, or a number.
pub fn symbol_value(sym: &str) -> Option<u8> {
    let s = sym.trim();
    let upper = s.to_ascii_uppercase();
    match upper.as_str() {
        "SKIP" => return Some(SKIP),
        "MUTE" => return Some(MUTE),
        "LOOP" => return Some(LOOP),
        _ => {}
    }
    for (prefix, base) in [("FRQINC", FRQINC00), ("FRQDEC", FRQDEC00), ("ADSR", ADSR00)] {
        if let Some(rest) = upper.strip_prefix(prefix) {
            let n = u8::from_str_radix(rest, 16).ok()?;
            return (n < 16 && rest.len() == 2).then_some(base + n);
        }
    }
    if let Some(v) = note_value(&upper) {
        return Some(v);
    }
    parse_number(&upper)
}

fn note_value(s: &str) -> Option<u8> {
    const NAMES: [&str; 12] = [
        "C", "CISZ", "D", "DISZ", "E", "F", "FISZ", "G", "GISZ", "A", "AISZ", "B",
    ];
    let digit = s.chars().last()?.to_digit(10)?;
    let name = &s[..s.len() - 1];
    let index = NAMES.iter().position(|n| *n == name)? as u32;
    if !(1..=8).contains(&digit) {
        return None;
    }
    let value = (digit - 1) * 12 + index + 1;
    (value <= 85).then_some(value as u8)
}

fn parse_number(s: &str) -> Option<u8> {
    let value = if let Some(hex) = s.strip_prefix("0X").or_else(|| s.strip_prefix('$')) {
        u32::from_str_radix(hex, 16).ok()?
    } else if let Some(hex) = s.strip_suffix('H') {
        u32::from_str_radix(hex, 16).ok()?
    } else {
        s.parse().ok()?
    };
    u8::try_from(value).ok()
}

/// Parses `DB` rows in Szalontai's format (as written by `SIDDumpTVC`) up to
/// `LOOP` or the end of the text. Other lines (comments, labels) are ignored.
pub fn parse_rows(text: &str) -> Result<Vec<Row>, String> {
    let mut codes = Vec::new();
    for (line_no, line) in text.lines().enumerate() {
        let line = line.split(';').next().unwrap_or("");
        let mut words = line.split_whitespace();
        let Some(first) = words.next() else { continue };
        let rest = if first.eq_ignore_ascii_case("DB") {
            line.trim_start()[2..].to_string()
        } else if first.ends_with(':') {
            match words.next() {
                Some(w) if w.eq_ignore_ascii_case("DB") => {
                    let after = line.trim_start()[first.len()..].trim_start();
                    after[2..].to_string()
                }
                _ => continue,
            }
        } else {
            continue;
        };
        for item in rest.split(',').map(str::trim).filter(|s| !s.is_empty()) {
            let value = symbol_value(item)
                .ok_or_else(|| format!("line {}: unknown value `{item}`", line_no + 1))?;
            codes.push(value);
        }
    }
    rows_from_codes(&codes)
}

/// Splits a song in the player's byte format (as in Szalontai's `.bin`
/// songs) into rows, up to `LOOP` or the end.
pub fn rows_from_codes(codes: &[u8]) -> Result<Vec<Row>, String> {
    let mut rows = Vec::new();
    let mut i = 0;
    while i < codes.len() && codes[i] != LOOP {
        let mut row: Vec<Cell> = Vec::with_capacity(3);
        for _ in 0..3 {
            let mut prefixes = Vec::new();
            loop {
                let Some(&code) = codes.get(i) else {
                    return Err(format!("row {} is incomplete", rows.len() + 1));
                };
                i += 1;
                match code {
                    ADSR00..=ADSR0F => prefixes.push(code),
                    0..=118 => {
                        row.push(Cell { prefixes, code });
                        break;
                    }
                    _ => {
                        return Err(format!(
                            "row {}: code {code} is not a channel code",
                            rows.len() + 1
                        ));
                    }
                }
            }
        }
        rows.push(row.try_into().expect("three cells"));
    }
    if rows.is_empty() {
        return Err("no rows".to_string());
    }
    Ok(rows)
}

fn encode_run(rows: &[Row], channel: usize) -> Vec<u8> {
    let mut out = Vec::new();
    let mut wait = 0usize;
    let flush = |out: &mut Vec<u8>, wait: &mut usize| {
        while *wait > 0 {
            let n = (*wait).min(MAX_WAIT as usize);
            out.push(if n == 1 { SKIP } else { WAIT_BASE + n as u8 });
            *wait -= n;
        }
    };
    for row in rows {
        let cell = &row[channel];
        if cell.prefixes.is_empty() && cell.code == SKIP {
            wait += 1;
            continue;
        }
        flush(&mut out, &mut wait);
        out.extend_from_slice(&cell.prefixes);
        out.push(cell.code);
    }
    flush(&mut out, &mut wait);
    out
}

fn pack_channel_with(
    rows: &[Row],
    channel: usize,
    block_rows: usize,
    offset: usize,
) -> Option<PackedChannel> {
    let mut bounds = vec![0];
    let mut b = if offset == 0 { block_rows } else { offset };
    while b < rows.len() {
        bounds.push(b);
        b += block_rows;
    }
    bounds.push(rows.len());
    let mut index: HashMap<Vec<u8>, u8> = HashMap::new();
    let mut blocks = Vec::new();
    let mut order = Vec::new();
    for pair in bounds.windows(2) {
        let mut block = encode_run(&rows[pair[0]..pair[1]], channel);
        block.push(END_BLOCK);
        let next = blocks.len();
        let id = *index.entry(block.clone()).or_insert_with(|| {
            blocks.push(block);
            next as u8
        });
        if blocks.len() > MAX_BLOCKS {
            return None;
        }
        order.push(id);
    }
    Some(PackedChannel {
        blocks,
        order,
        block_rows,
    })
}

/// Packs one channel, trying block lengths and offsets for the smallest
/// result.
pub fn pack_channel(rows: &[Row], channel: usize) -> PackedChannel {
    let mut best: Option<PackedChannel> = None;
    for &block_rows in &BLOCK_ROWS {
        let step = (block_rows / 8).max(1);
        for offset in (0..block_rows).step_by(step) {
            if let Some(packed) = pack_channel_with(rows, channel, block_rows, offset)
                && best.as_ref().is_none_or(|b| packed.size() < b.size())
            {
                best = Some(packed);
            }
        }
    }
    // A whole song in one block always fits; long songs need several.
    best.unwrap_or_else(|| {
        let mut block_rows = 256;
        loop {
            if let Some(p) = pack_channel_with(rows, channel, block_rows, 0) {
                return p;
            }
            block_rows *= 2;
        }
    })
}

pub fn pack(rows: &[Row]) -> PackedSong {
    PackedSong {
        rows: rows.len(),
        channels: [0, 1, 2].map(|ch| pack_channel(rows, ch)),
    }
}

/// Plays the packed channel the way the player reads it and returns one
/// cell per row, for `rows` rows (wrapping at the end of the order list).
pub fn unpack_channel(channel: &PackedChannel, rows: usize) -> Vec<Cell> {
    let mut out = Vec::with_capacity(rows);
    let mut order_pos = 0;
    let mut block: &[u8] = &[];
    let mut pos = 0;
    let mut prefixes = Vec::new();
    let mut wait = 0usize;
    while out.len() < rows {
        if wait > 0 {
            wait -= 1;
            out.push(Cell {
                prefixes: Vec::new(),
                code: SKIP,
            });
            continue;
        }
        if pos >= block.len() || block[pos] == END_BLOCK {
            if order_pos >= channel.order.len() {
                order_pos = 0;
            }
            block = &channel.blocks[channel.order[order_pos] as usize];
            order_pos += 1;
            pos = 0;
            continue;
        }
        let code = block[pos];
        pos += 1;
        match code {
            ADSR00..=ADSR0F => prefixes.push(code),
            c if c > WAIT_BASE => {
                wait = (c - WAIT_BASE) as usize;
            }
            _ => out.push(Cell {
                prefixes: std::mem::take(&mut prefixes),
                code,
            }),
        }
    }
    out
}

/// Rows for the player from a [`crate::music`] song: one pass through the
/// play order (the player restarts from the top). Notes outside C1-C8 move
/// by octaves; each note carries its instrument's `decay=` (default
/// [`crate::music::DEFAULT_DECAY`]) as an `ADSRxx` prefix when it differs
/// from the last one on that channel in the section.
pub fn rows_from_song(song: &crate::music::Song) -> Vec<Row> {
    use crate::music::{DEFAULT_DECAY, Kind, fold_note};
    let profile = crate::music::Engine::Adsr3.profile();
    let mut rows = Vec::with_capacity(song.rows());
    for &section in &song.play {
        let mut current = song.start_instruments(section);
        let mut decay: [Option<u8>; 3] = [None; 3];
        for row in &song.sections[section].rows {
            let cells: Vec<Cell> = (0..3)
                .map(|ch| {
                    let cell = &row.cells[ch];
                    if let Some(index) = cell.instrument {
                        current[ch] = index;
                    }
                    match cell.kind {
                        Kind::Hold => Cell {
                            prefixes: Vec::new(),
                            code: SKIP,
                        },
                        Kind::Rest => Cell {
                            prefixes: Vec::new(),
                            code: MUTE,
                        },
                        Kind::Note(n) => {
                            let d = song.instruments[current[ch]].decay.unwrap_or(DEFAULT_DECAY);
                            let prefixes = if decay[ch] == Some(d) {
                                Vec::new()
                            } else {
                                decay[ch] = Some(d);
                                vec![ADSR00 + d]
                            };
                            let n = fold_note(n, profile.lowest_note, profile.highest_note);
                            Cell {
                                prefixes,
                                code: n - 23,
                            }
                        }
                    }
                })
                .collect();
            rows.push(cells.try_into().expect("three cells"));
        }
    }
    rows
}

/// The player's BPM for a song's speed: 500 is one row per 20 ms tick.
/// Groove is averaged.
pub fn song_bpm(song: &crate::music::Song) -> u16 {
    let ticks = u32::from(song.speed) + u32::from(song.groove);
    ((1000 + ticks / 2) / ticks) as u16
}

/// rtvc-asm source for the packed song: `label` is the 6-word header
/// `MUS3_START` takes in HL (order list and block table per channel), and
/// `label_BPM` the tempo to pass as `label_BPM*MUS3_STEP_KBPM/1000`.
pub fn emit_asm(song: &PackedSong, label: &str, bpm: u16) -> String {
    let mut s = String::new();
    let _ = writeln!(
        s,
        "; {label}: 3ch_adsr packed song, {} rows, {} bytes",
        song.rows,
        song.size()
    );
    let _ = writeln!(s, "{label}_BPM EQU {bpm}");
    let _ = writeln!(s, "{label}:");
    for ch in 1..=3 {
        let _ = writeln!(s, "        DW {label}_O{ch},{label}_T{ch}");
    }
    for (i, channel) in song.channels.iter().enumerate() {
        let ch = i + 1;
        let _ = writeln!(
            s,
            "; channel {ch}: {} blocks of {} rows, {} order entries",
            channel.blocks.len(),
            channel.block_rows,
            channel.order.len()
        );
        let _ = writeln!(s, "{label}_O{ch}:");
        let mut order: Vec<u8> = channel.order.clone();
        order.push(END_ORDER);
        write_bytes(&mut s, &order);
        let _ = writeln!(s, "{label}_T{ch}:");
        for chunk in (0..channel.blocks.len()).collect::<Vec<_>>().chunks(8) {
            let names: Vec<String> = chunk.iter().map(|b| format!("{label}_{ch}_{b}")).collect();
            let _ = writeln!(s, "        DW {}", names.join(","));
        }
        for (b, block) in channel.blocks.iter().enumerate() {
            let _ = writeln!(s, "{label}_{ch}_{b}:");
            write_bytes(&mut s, block);
        }
    }
    s
}

fn write_bytes(s: &mut String, bytes: &[u8]) {
    for chunk in bytes.chunks(16) {
        let items: Vec<String> = chunk.iter().map(|b| b.to_string()).collect();
        let _ = writeln!(s, "        DB {}", items.join(","));
    }
}

#[cfg(test)]
#[path = "mus3_tests.rs"]
mod tests;
