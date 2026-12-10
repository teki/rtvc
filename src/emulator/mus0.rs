//! Compiles a [`crate::music`] song or effects file for the Tier 0 player
//! ([coding/lib/tvcmus0.inc](../../coding/lib/tvcmus0.inc)), which plays
//! channel 1. Notes outside G1-C8 are moved by octaves.

use std::fmt::Write as _;

use crate::music::{Engine, Instrument, Kind, MusicError, Semitones, Song, err, fold_note};

const HOLD: u8 = 0x00;
const REST: u8 = 0x80;
const WAIT_BASE: u8 = 0x7F;
const MAX_WAIT: usize = 64;
const SELECT: u8 = 0xC0;
const DRUM: u8 = 0xE0;
const END: u8 = 0xFF;
const VOL_REPEAT: u8 = 0x40;
const VOL_JUMP: u8 = 0x80;
const PITCH_JUMP: u8 = 0x80;
const PITCH_END: u8 = 0x81;
const NOISE: u8 = 0x7F;

fn fold(note: u8) -> u8 {
    let p = Engine::Tier0.profile();
    fold_note(note, p.lowest_note, p.highest_note)
}

/// The player's volume table for an instrument. A loop over one volume
/// becomes a 63-tick repeat that jumps to itself, so a held note does not
/// jump every tick.
pub fn vol_table(instrument: &Instrument) -> Result<Vec<u8>, MusicError> {
    let mut out = Vec::new();
    let mut loop_offset = None;
    let single_loop = instrument.vol_loop == Some(instrument.vol.len() - 1);
    for (index, &(v, ticks)) in instrument.vol.iter().enumerate() {
        if instrument.vol_loop == Some(index) && !single_loop {
            loop_offset = Some(out.len());
        }
        out.push(v);
        let mut rest = usize::from(ticks) - 1;
        while rest > 0 {
            let n = rest.min(63);
            out.push(VOL_REPEAT + n as u8);
            rest -= n;
        }
    }
    if single_loop {
        loop_offset = Some(out.len());
        out.push(VOL_REPEAT + 63);
    }
    match loop_offset {
        Some(offset) if offset > 126 => {
            return err(
                instrument.line,
                "the volume loop starts too far in (126 bytes)",
            );
        }
        Some(offset) => out.push(VOL_JUMP + offset as u8),
        None => out.push(END),
    }
    Ok(out)
}

/// The player's pitch table for an instrument.
pub fn pitch_table(instrument: &Instrument) -> Result<Vec<u8>, MusicError> {
    let mut out = Vec::new();
    for &(semi, fine) in &instrument.pitch {
        out.push(match semi {
            Semitones::Offset(s) => s as u8,
            Semitones::Noise => NOISE,
        });
        out.push(fine as u8);
    }
    // A loop over one entry is the same as holding it.
    let pitch_loop = instrument
        .pitch_loop
        .filter(|&index| index + 1 < instrument.pitch.len());
    match pitch_loop {
        Some(index) if index * 2 > 255 => {
            return err(instrument.line, "the pitch loop starts too far in");
        }
        Some(index) => out.extend([PITCH_JUMP, (index * 2) as u8]),
        None => out.push(PITCH_END),
    }
    Ok(out)
}

/// The block codes for one section: the notes of the song's `voice=`
/// channel and the drums (kept on channel 1). An instrument is selected
/// before the first note of every section, since sections can play in any
/// order.
pub fn section_codes(song: &Song, section: usize) -> Vec<u8> {
    let voice = song.voice.min(crate::music::CHANNELS - 1);
    let mut current = song.start_instruments(section)[voice];
    let mut selected = None;
    let mut out = Vec::new();
    let mut holds = 0usize;
    let flush = |out: &mut Vec<u8>, holds: &mut usize| {
        while *holds > 0 {
            let n = (*holds).min(MAX_WAIT);
            out.push(if n == 1 { HOLD } else { WAIT_BASE + n as u8 });
            *holds -= n;
        }
    };
    for row in &song.sections[section].rows {
        let cell = &row.cells[voice];
        let drums = &row.cells[0].drums;
        if let Some(index) = cell.instrument {
            current = index;
        }
        if cell.kind == Kind::Hold && drums.is_empty() {
            holds += 1;
            continue;
        }
        flush(&mut out, &mut holds);
        for &drum in drums {
            out.push(DRUM + drum as u8);
        }
        match cell.kind {
            Kind::Hold => out.push(HOLD),
            Kind::Rest => out.push(REST),
            Kind::Note(n) => {
                if selected != Some(current) {
                    out.push(SELECT + current as u8);
                    selected = Some(current);
                }
                out.push(fold(n));
            }
        }
    }
    flush(&mut out, &mut holds);
    out.push(END);
    out
}

fn label_part(name: &str) -> String {
    name.to_ascii_uppercase()
}

/// rtvc-asm source for the player. `label` is the song header (if the file
/// has `play`); each instrument is `label_I_NAME`, for `MUS0_SFX` too.
pub fn emit_asm(song: &Song, label: &str) -> Result<String, MusicError> {
    let mut s = String::new();
    let mut size = 0usize;
    let mut body = String::new();
    if !song.play.is_empty() {
        let _ = writeln!(body, "{label}:");
        let _ = writeln!(body, "        DB {},{}", song.speed, song.groove);
        let _ = writeln!(
            body,
            "        DW {label}_ITAB,{label}_ORDER,{label}_ORDER+{},{label}_BTAB",
            song.loop_at
        );
        size += 10;
        let _ = writeln!(body, "{label}_ITAB:");
        for chunk in song.instruments.chunks(6) {
            let names: Vec<String> = chunk
                .iter()
                .map(|i| format!("{label}_I_{}", label_part(&i.name)))
                .collect();
            let _ = writeln!(body, "        DW {}", names.join(","));
        }
        size += 2 * song.instruments.len();
        let _ = writeln!(body, "{label}_ORDER:");
        let mut order: Vec<u8> = song.play.iter().map(|&i| i as u8).collect();
        order.push(END);
        size += order.len();
        write_bytes(&mut body, &order);
        let _ = writeln!(body, "{label}_BTAB:");
        for chunk in song.sections.chunks(6) {
            let names: Vec<String> = chunk
                .iter()
                .map(|sec| format!("{label}_S_{}", label_part(&sec.name)))
                .collect();
            let _ = writeln!(body, "        DW {}", names.join(","));
        }
        size += 2 * song.sections.len();
        for (index, section) in song.sections.iter().enumerate() {
            let codes = section_codes(song, index);
            size += codes.len();
            let _ = writeln!(body, "{label}_S_{}:", label_part(&section.name));
            write_bytes(&mut body, &codes);
        }
    }
    let mut flat = false;
    for instrument in &song.instruments {
        let name = format!("{label}_I_{}", label_part(&instrument.name));
        let vol = vol_table(instrument)?;
        let pitch_label = if instrument.pitch.is_empty() {
            flat = true;
            format!("{label}_FLAT")
        } else {
            format!("{name}_P")
        };
        let _ = writeln!(body, "{name}:");
        let _ = writeln!(
            body,
            "        DB {},{},{}",
            instrument.priority,
            fold(instrument.note),
            instrument.slide as u8
        );
        let _ = writeln!(body, "        DW {name}_V,{pitch_label}");
        let _ = writeln!(body, "{name}_V:");
        write_bytes(&mut body, &vol);
        size += 7 + vol.len();
        if !instrument.pitch.is_empty() {
            let pitch = pitch_table(instrument)?;
            let _ = writeln!(body, "{name}_P:");
            write_bytes(&mut body, &pitch);
            size += pitch.len();
        }
    }
    if flat {
        let _ = writeln!(body, "{label}_FLAT:");
        let _ = writeln!(body, "        DB {PITCH_END}");
        size += 1;
    }
    let what = if song.play.is_empty() {
        format!("{} instruments", song.instruments.len())
    } else {
        format!("song {}, {} rows", song.name, song.rows())
    };
    let _ = writeln!(s, "; {label}: tvcmus0 data, {what}, {size} bytes");
    s.push_str(&body);
    Ok(s)
}

fn write_bytes(s: &mut String, bytes: &[u8]) {
    for chunk in bytes.chunks(16) {
        let items: Vec<String> = chunk.iter().map(|b| b.to_string()).collect();
        let _ = writeln!(s, "        DB {}", items.join(","));
    }
}

#[cfg(test)]
#[path = "mus0_tests.rs"]
mod tests;
