//! Songs and effects for the Tier 0 player
//! ([coding/lib/tvcmus0.inc](../../coding/lib/tvcmus0.inc)): a text format
//! and its compiler to the player's data.
//!
//! ```text
//! ; demo.mus
//! song DEMO speed=6 groove=5   ; ticks per row; groove alternates the length
//!
//! instrument lead              ; instruments are numbered as defined (0-31)
//! vol 15 13 11 10x4 | 9 8      ; one entry per tick; VxN = N ticks; | loops
//! pitch 0 | 0:1 0:2 0:1 0 0:-1 0:-2 0:-1   ; semitones[:fine] per tick
//!
//! instrument kick priority=1 note=C3   ; note: what a drum or effect plays
//! vol 15 12 8 4 0
//! pitch 0 -3 -6 -9 -12
//!
//! section intro                ; rows: a note, . (hold) or - (rest), then
//! C4 lead *kick x2             ; an instrument, *drums, xN (N rows)
//! E4 . G4 x2                   ; several rows may share a line
//!
//! play intro intro loop=intro
//! ```
//!
//! A volume list without `|` holds its last value (an effect ends there); a
//! pitch list without `|` holds its last entry. `n` in a pitch list is noise
//! (a random 0-31 semitones). Fine steps are about 13.5 cents. `slide=N` on
//! an instrument adds N fine steps every tick. A file without `play` holds
//! only instruments, for effects.

use std::collections::HashMap;
use std::fmt::{self, Write as _};

use crate::sfx::{note_name, parse_note};

pub const MAX_INSTRUMENTS: usize = 31;
pub const LOWEST_NOTE: u8 = 31; // G1
pub const HIGHEST_NOTE: u8 = 108; // C8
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mus0Error {
    pub line: usize,
    pub message: String,
}

impl fmt::Display for Mus0Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "line {}: {}", self.line, self.message)
    }
}

impl std::error::Error for Mus0Error {}

fn err<T>(line: usize, message: impl Into<String>) -> Result<T, Mus0Error> {
    Err(Mus0Error {
        line,
        message: message.into(),
    })
}

/// A table's entries and the index its loop starts at.
type LoopList<T> = (Vec<T>, Option<usize>);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Semitones {
    Offset(i8),
    Noise,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Instrument {
    pub name: String,
    pub priority: u8,
    pub note: u8,
    pub slide: i8,
    /// (volume, ticks)
    pub vol: Vec<(u8, u16)>,
    pub vol_loop: Option<usize>,
    pub pitch: Vec<(Semitones, i8)>,
    pub pitch_loop: Option<usize>,
    pub line: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowKind {
    Hold,
    Rest,
    Note(u8),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub kind: RowKind,
    pub instrument: Option<usize>,
    pub drums: Vec<usize>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Section {
    pub name: String,
    pub rows: Vec<Row>,
    pub line: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Song {
    pub name: String,
    pub speed: u8,
    pub groove: u8,
    pub instruments: Vec<Instrument>,
    pub sections: Vec<Section>,
    /// Section indices in play order; empty for an effects-only file.
    pub play: Vec<usize>,
    /// Index into `play` where play goes on after the end.
    pub loop_at: usize,
}

impl Song {
    /// Rows of one pass through the play order.
    pub fn rows(&self) -> usize {
        self.play.iter().map(|&s| self.sections[s].rows.len()).sum()
    }
}

fn valid_name(name: &str) -> bool {
    let mut chars = name.chars();
    chars
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
        && parse_note(name).is_none()
        && repeat_count(name).is_none()
}

fn repeat_count(token: &str) -> Option<usize> {
    token.strip_prefix(['x', 'X']).and_then(|n| n.parse().ok())
}

fn options<'a>(
    line: usize,
    tokens: &[&'a str],
    allowed: &[&str],
) -> Result<HashMap<String, &'a str>, Mus0Error> {
    let mut out = HashMap::new();
    for token in tokens {
        let Some((key, value)) = token.split_once('=') else {
            return err(line, format!("expected key=value, found `{token}`"));
        };
        let key = key.to_ascii_lowercase();
        if !allowed.contains(&key.as_str()) {
            return err(line, format!("unknown option `{key}`"));
        }
        out.insert(key, value);
    }
    Ok(out)
}

fn number<T: std::str::FromStr + PartialOrd + fmt::Display>(
    line: usize,
    text: &str,
    what: &str,
    min: T,
    max: T,
) -> Result<T, Mus0Error> {
    match text.parse::<T>() {
        Ok(v) if v >= min && v <= max => Ok(v),
        _ => err(
            line,
            format!("{what} must be {min} to {max}, found `{text}`"),
        ),
    }
}

fn note(line: usize, text: &str) -> Result<u8, Mus0Error> {
    let Some(n) = parse_note(text) else {
        return err(line, format!("`{text}` is not a note"));
    };
    if !(LOWEST_NOTE..=HIGHEST_NOTE).contains(&n) {
        return err(
            line,
            format!(
                "{text} is out of range ({}-{})",
                note_name(LOWEST_NOTE),
                note_name(HIGHEST_NOTE)
            ),
        );
    }
    Ok(n)
}

/// Splits `a b | c d` into entries and the index of the loop start.
fn loop_list<'a>(
    line: usize,
    tokens: &[&'a str],
) -> Result<(Vec<&'a str>, Option<usize>), Mus0Error> {
    let mut entries = Vec::new();
    let mut loop_at = None;
    for &token in tokens {
        let mut rest = token;
        if let Some(after) = rest.strip_prefix('|') {
            if loop_at.is_some() {
                return err(line, "only one `|` per list");
            }
            loop_at = Some(entries.len());
            rest = after;
        }
        if !rest.is_empty() {
            entries.push(rest);
        }
    }
    if entries.is_empty() {
        return err(line, "the list is empty");
    }
    if loop_at == Some(entries.len()) {
        return err(line, "`|` must come before an entry");
    }
    Ok((entries, loop_at))
}

fn parse_vol(line: usize, tokens: &[&str]) -> Result<LoopList<(u8, u16)>, Mus0Error> {
    let (entries, loop_at) = loop_list(line, tokens)?;
    let mut out = Vec::new();
    for entry in entries {
        let (v, n) = match entry.split_once(['x', 'X']) {
            Some((v, n)) => (v, number(line, n, "a tick count", 1u16, 1000)?),
            None => (entry, 1),
        };
        out.push((number(line, v, "a volume", 0u8, 15)?, n));
    }
    Ok((out, loop_at))
}

fn parse_pitch(line: usize, tokens: &[&str]) -> Result<LoopList<(Semitones, i8)>, Mus0Error> {
    let (entries, loop_at) = loop_list(line, tokens)?;
    let mut out = Vec::new();
    for entry in entries {
        let (semi, fine) = match entry.split_once(':') {
            Some((s, f)) => (s, number(line, f, "a fine step", -64i8, 63)?),
            None => (entry, 0),
        };
        let semi = if semi.eq_ignore_ascii_case("n") {
            Semitones::Noise
        } else {
            Semitones::Offset(number(line, semi, "a semitone offset", -60i8, 60)?)
        };
        out.push((semi, fine));
    }
    Ok((out, loop_at))
}

/// Parses Tier 0 song text.
pub fn parse(text: &str) -> Result<Song, Mus0Error> {
    let mut song = Song {
        name: String::new(),
        speed: 6,
        groove: 6,
        instruments: Vec::new(),
        sections: Vec::new(),
        play: Vec::new(),
        loop_at: 0,
    };
    let mut have_song = false;
    let mut play_line = None;
    let mut play_names: Vec<(String, usize)> = Vec::new();
    let mut loop_name: Option<String> = None;
    // Lines in a section until another keyword.
    let mut in_section = false;

    for (index, raw) in text.lines().enumerate() {
        let line = index + 1;
        let body = raw.split(';').next().unwrap_or("");
        let tokens: Vec<&str> = body.split_whitespace().collect();
        let Some(&first) = tokens.first() else {
            continue;
        };
        match first.to_ascii_lowercase().as_str() {
            "song" => {
                if have_song {
                    return err(line, "a second `song` line");
                }
                have_song = true;
                in_section = false;
                let Some(name) = tokens.get(1).filter(|n| valid_name(n)) else {
                    return err(line, "`song` needs a name");
                };
                song.name = name.to_string();
                let opts = options(line, &tokens[2..], &["speed", "groove"])?;
                if let Some(v) = opts.get("speed") {
                    song.speed = number(line, v, "speed", 1u8, 255)?;
                }
                song.groove = match opts.get("groove") {
                    Some(v) => number(line, v, "groove", 1u8, 255)?,
                    None => song.speed,
                };
            }
            "instrument" => {
                in_section = false;
                let Some(name) = tokens.get(1).filter(|n| valid_name(n)) else {
                    return err(line, "`instrument` needs a name (not a note)");
                };
                if song
                    .instruments
                    .iter()
                    .any(|i| i.name.eq_ignore_ascii_case(name))
                {
                    return err(line, format!("instrument `{name}` is defined twice"));
                }
                if song.instruments.len() == MAX_INSTRUMENTS {
                    return err(line, format!("at most {MAX_INSTRUMENTS} instruments"));
                }
                let opts = options(line, &tokens[2..], &["priority", "note", "slide"])?;
                let mut instrument = Instrument {
                    name: name.to_string(),
                    priority: 0,
                    note: 60,
                    slide: 0,
                    vol: vec![(15, 1)],
                    vol_loop: None,
                    pitch: Vec::new(),
                    pitch_loop: None,
                    line,
                };
                if let Some(v) = opts.get("priority") {
                    instrument.priority = number(line, v, "priority", 0u8, 255)?;
                }
                if let Some(v) = opts.get("note") {
                    instrument.note = note(line, v)?;
                }
                if let Some(v) = opts.get("slide") {
                    instrument.slide = number(line, v, "slide", -32i8, 31)?;
                }
                song.instruments.push(instrument);
            }
            "vol" | "pitch" => {
                in_section = false;
                let Some(instrument) = song.instruments.last_mut() else {
                    return err(line, format!("`{first}` before any `instrument`"));
                };
                if first.eq_ignore_ascii_case("vol") {
                    (instrument.vol, instrument.vol_loop) = parse_vol(line, &tokens[1..])?;
                } else {
                    (instrument.pitch, instrument.pitch_loop) = parse_pitch(line, &tokens[1..])?;
                }
            }
            "section" => {
                let Some(name) = tokens.get(1).filter(|n| valid_name(n)) else {
                    return err(line, "`section` needs a name");
                };
                if tokens.len() > 2 {
                    return err(line, "`section` takes only a name");
                }
                if song
                    .sections
                    .iter()
                    .any(|s| s.name.eq_ignore_ascii_case(name))
                {
                    return err(line, format!("section `{name}` is defined twice"));
                }
                song.sections.push(Section {
                    name: name.to_string(),
                    rows: Vec::new(),
                    line,
                });
                in_section = true;
            }
            "play" => {
                if play_line.is_some() {
                    return err(line, "a second `play` line");
                }
                in_section = false;
                play_line = Some(line);
                for token in &tokens[1..] {
                    if let Some(name) = token.strip_prefix("loop=") {
                        loop_name = Some(name.to_string());
                    } else {
                        play_names.push((token.to_string(), line));
                    }
                }
            }
            _ if in_section => {
                let section = song.sections.last_mut().expect("in a section");
                parse_rows(line, &tokens, &song.instruments, section)?;
            }
            _ => return err(line, format!("unknown keyword `{first}`")),
        }
    }

    for section in &song.sections {
        if section.rows.is_empty() {
            return err(
                section.line,
                format!("section `{}` has no rows", section.name),
            );
        }
    }
    let find = |name: &str, line: usize| {
        song.sections
            .iter()
            .position(|s| s.name.eq_ignore_ascii_case(name))
            .ok_or_else(|| Mus0Error {
                line,
                message: format!("no section `{name}`"),
            })
    };
    if let Some(line) = play_line {
        if song.instruments.is_empty() {
            return err(line, "a song needs an instrument");
        }
        if play_names.is_empty() {
            return err(line, "`play` needs sections");
        }
        if play_names.len() > 1000 {
            return err(line, "at most 1000 sections in `play`");
        }
        song.play = play_names
            .iter()
            .map(|(name, line)| find(name, *line))
            .collect::<Result<_, _>>()?;
        if let Some(name) = loop_name {
            let index = find(&name, line)?;
            song.loop_at = song
                .play
                .iter()
                .position(|&s| s == index)
                .ok_or_else(|| Mus0Error {
                    line,
                    message: format!("loop section `{name}` is not in `play`"),
                })?;
        }
        if song.sections.len() > 255 {
            return err(line, "at most 255 sections");
        }
    } else if let Some(section) = song.sections.first() {
        return err(section.line, "sections but no `play` line");
    }
    Ok(song)
}

fn parse_rows(
    line: usize,
    tokens: &[&str],
    instruments: &[Instrument],
    section: &mut Section,
) -> Result<(), Mus0Error> {
    let find = |name: &str| {
        instruments
            .iter()
            .position(|i| i.name.eq_ignore_ascii_case(name))
    };
    let mut open = false; // a row of this line takes modifiers
    for &token in tokens {
        let kind = match token {
            "." => Some(RowKind::Hold),
            "-" => Some(RowKind::Rest),
            _ if parse_note(token).is_some() => Some(RowKind::Note(note(line, token)?)),
            _ => None,
        };
        if let Some(kind) = kind {
            section.rows.push(Row {
                kind,
                instrument: None,
                drums: Vec::new(),
            });
            open = true;
            continue;
        }
        if !open {
            return err(line, format!("`{token}` must follow a note, `.` or `-`"));
        }
        if let Some(count) = repeat_count(token) {
            if count == 0 {
                return err(line, "x0 is not a row count");
            }
            for _ in 1..count {
                section.rows.push(Row {
                    kind: RowKind::Hold,
                    instrument: None,
                    drums: Vec::new(),
                });
            }
            open = false;
        } else if let Some(name) = token.strip_prefix('*') {
            let Some(index) = find(name) else {
                return err(line, format!("no instrument `{name}`"));
            };
            section.rows.last_mut().expect("open row").drums.push(index);
        } else {
            let Some(index) = find(token) else {
                return err(line, format!("no instrument `{token}`"));
            };
            let row = section.rows.last_mut().expect("open row");
            if row.instrument.is_some() {
                return err(line, "two instruments on one row");
            }
            row.instrument = Some(index);
        }
    }
    Ok(())
}

/// The player's volume table for an instrument. A loop over one volume
/// becomes a 63-tick repeat that jumps to itself, so a held note does not
/// jump every tick.
pub fn vol_table(instrument: &Instrument) -> Result<Vec<u8>, Mus0Error> {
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
            return err(instrument.line, "the volume loop starts too far in (126 bytes)");
        }
        Some(offset) => out.push(VOL_JUMP + offset as u8),
        None => out.push(END),
    }
    Ok(out)
}

/// The player's pitch table for an instrument.
pub fn pitch_table(instrument: &Instrument) -> Result<Vec<u8>, Mus0Error> {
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

/// The block codes for one section. An instrument is selected before the
/// first note of every section, since sections can play in any order.
pub fn section_codes(song: &Song, section: usize) -> Vec<u8> {
    let mut current = section_start_instrument(song, section);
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
        if let Some(index) = row.instrument {
            current = index;
        }
        if row.kind == RowKind::Hold && row.drums.is_empty() {
            holds += 1;
            continue;
        }
        flush(&mut out, &mut holds);
        for &drum in &row.drums {
            out.push(DRUM + drum as u8);
        }
        match row.kind {
            RowKind::Hold => out.push(HOLD),
            RowKind::Rest => out.push(REST),
            RowKind::Note(n) => {
                if selected != Some(current) {
                    out.push(SELECT + current as u8);
                    selected = Some(current);
                }
                out.push(n);
            }
        }
    }
    flush(&mut out, &mut holds);
    out.push(END);
    out
}

/// The instrument a section's notes start with: the last one named in the
/// text before it, or the first instrument.
fn section_start_instrument(song: &Song, section: usize) -> usize {
    song.sections[..section]
        .iter()
        .flat_map(|s| s.rows.iter())
        .filter_map(|r| r.instrument)
        .next_back()
        .unwrap_or(0)
}

fn label_part(name: &str) -> String {
    name.to_ascii_uppercase()
}

/// rtvc-asm source for the player. `label` is the song header (if the file
/// has `play`); each instrument is `label_I_NAME`, for `MUS0_SFX` too.
pub fn emit_asm(song: &Song, label: &str) -> Result<String, Mus0Error> {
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
            instrument.priority, instrument.note, instrument.slide as u8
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
