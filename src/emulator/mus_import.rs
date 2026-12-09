//! Importers into [`crate::music`] songs: MML text and Standard MIDI Files.
//!
//! Both put notes on a grid of sixteenth notes (one row each), pick the
//! song's speed from the tempo (ticks of 20 ms per row), cut the rows into
//! sections of 64 and play repeated sections again instead of copying them.
//! A channel plays one note at a time: where notes overlap, the later one
//! takes over. One channel gives a Tier 0 song, more give `3ch_adsr`.
//!
//! Converted music by other people stays theirs: an import is for study or
//! for music you may use.
//!
//! MML, the dialect read here:
//!
//! ```text
//! #TITLE Tune          ; the song's name
//! t120 l8 o4           ; tempo (quarter notes a minute), length, octave
//! A cdeg >c4< r g&g    ; a line for channel A (B, C for the others)
//! B o2 c2 g2           ; lines without a letter are channel A
//! A [cdeg]3            ; [ ... ]N repeats N times (2 without N)
//! ```
//!
//! Notes are `c d e f g a b` with `+` or `#` (sharp) or `-` (flat), a length
//! (1 whole, 4 quarter, 8, 16, 32; 3, 6, 12, 24 for triplets) and dots. `r`
//! rests; `&` ties a note to the next of the same pitch; `^N` lengthens the
//! last note by length N. `o` sets the octave (`o4 c` is middle C), `<` and
//! `>` step it, `l` sets the default length. `v` and `q` are read and
//! ignored; a second `t` is ignored. `;` starts a comment.

use crate::music::{
    CHANNELS, DEFAULT_SPEED, Engine, Instrument, Kind, MusicError, Row, Section, Song,
};

/// Rows a section gets.
const SECTION_ROWS: usize = 64;

/// Time in 192nds of a whole note: a sixteenth (a row) is 12.
const WHOLE: u32 = 192;
const ROW: u32 = WHOLE / 16;

fn err<T>(line: usize, message: impl Into<String>) -> Result<T, MusicError> {
    Err(MusicError {
        line,
        message: message.into(),
    })
}

/// One channel's notes as (start, length, note) in 192nds; `None` is a rest.
type Track = Vec<(u32, u32, Option<u8>)>;

/// Ticks of 20 ms per sixteenth note at `bpm` quarter notes a minute.
pub fn speed_for_bpm(bpm: f64) -> u8 {
    (750.0 / bpm.max(1.0)).round().clamp(1.0, 255.0) as u8
}

/// Puts tracks on the row grid and builds the song.
fn song_from_tracks(name: &str, speed: u8, tracks: &[Track]) -> Song {
    let channels = tracks.len().clamp(1, CHANNELS);
    let engine = if channels == 1 {
        Engine::Tier0
    } else {
        Engine::Adsr3
    };
    let end = tracks
        .iter()
        .flat_map(|t| t.iter().map(|&(start, len, _)| start + len))
        .max()
        .unwrap_or(0);
    let rows = (end.div_ceil(ROW) as usize).max(1);
    let mut grid: Vec<Row> = (0..rows).map(|_| Song::empty_row()).collect();
    for (ch, track) in tracks.iter().take(CHANNELS).enumerate() {
        // Where each row's cell came from, so a later note wins a row.
        for &(start, len, note) in track {
            let row = ((start + ROW / 2) / ROW) as usize;
            let stop = ((start + len + ROW / 2) / ROW) as usize;
            if row >= rows || (stop <= row && note.is_some()) {
                continue; // shorter than half a row
            }
            grid[row].cells[ch].kind = match note {
                Some(n) => Kind::Note(n),
                None => Kind::Rest,
            };
            // A note ends in a rest unless something starts there.
            if note.is_some() && stop < rows && grid[stop].cells[ch].kind == Kind::Hold {
                grid[stop].cells[ch].kind = Kind::Rest;
            }
        }
    }
    // Rests right after rests are holds; a channel starts with its
    // instrument on its first cell that is not a hold.
    for ch in 0..channels {
        let mut last = Kind::Rest;
        let mut named = false;
        for row in &mut grid {
            let cell = &mut row.cells[ch];
            if cell.kind == Kind::Rest && last == Kind::Rest {
                cell.kind = Kind::Hold;
            }
            if cell.kind != Kind::Hold {
                last = cell.kind;
                if !named && matches!(cell.kind, Kind::Note(_)) {
                    cell.instrument = Some(ch);
                    named = true;
                }
            }
        }
    }
    let mut song = Song::new(name, engine, 1);
    song.speed = speed;
    song.groove = speed;
    song.instruments = default_instruments(engine, channels);
    song.sections.clear();
    song.play.clear();
    for (index, chunk) in grid.chunks(SECTION_ROWS).enumerate() {
        let same = song.sections.iter().position(|s| {
            s.rows.len() == chunk.len()
                && s.rows.iter().zip(chunk).all(|(a, b)| {
                    // Instruments are named once, on a channel's first note.
                    a.cells
                        .iter()
                        .zip(&b.cells)
                        .all(|(x, y)| x.kind == y.kind && x.drums == y.drums)
                })
        });
        match same {
            Some(at) => song.play.push(at),
            None => {
                song.sections.push(Section {
                    name: section_name(index),
                    rows: chunk.to_vec(),
                    line: 0,
                });
                song.play.push(song.sections.len() - 1);
            }
        }
    }
    song
}

fn section_name(index: usize) -> String {
    let letters = b"abcdefghijklmnopqrstuvwxyz";
    if index < letters.len() {
        char::from(letters[index]).to_string()
    } else {
        format!("s{}", index + 1)
    }
}

fn default_instruments(engine: Engine, channels: usize) -> Vec<Instrument> {
    let names = ["lead", "bass", "chord"];
    let decays = [11, 6, 9];
    (0..channels)
        .map(|ch| {
            let mut i = Instrument::new(names[ch]);
            match engine {
                Engine::Tier0 => {
                    i.vol = vec![(14, 1), (13, 1), (12, 1), (11, 1), (10, 1)];
                    i.vol_loop = Some(4);
                }
                Engine::Adsr3 => i.decay = Some(decays[ch]),
            }
            i
        })
        .collect()
}

// ------------------------------------------------------------------
// MML
// ------------------------------------------------------------------

struct MmlChannel {
    track: Track,
    time: u32,
    octave: i32,
    length: u32,
    /// A tie (`&`) waits for the next note.
    tie: bool,
}

impl MmlChannel {
    fn new() -> Self {
        Self {
            track: Vec::new(),
            time: 0,
            octave: 4,
            length: WHOLE / 8,
            tie: false,
        }
    }
}

struct Cursor {
    chars: Vec<char>,
    at: usize,
    line: usize,
}

impl Cursor {
    fn peek(&self) -> Option<char> {
        self.chars.get(self.at).copied()
    }

    fn number(&mut self) -> Option<u32> {
        let start = self.at;
        while self.peek().is_some_and(|c| c.is_ascii_digit()) {
            self.at += 1;
        }
        (self.at > start).then(|| {
            self.chars[start..self.at]
                .iter()
                .collect::<String>()
                .parse()
                .unwrap_or(u32::MAX)
        })
    }

    /// A length (`4`, `8.`) in 192nds, or `default` with its dots.
    fn length(&mut self, default: u32) -> Result<u32, MusicError> {
        let mut len = match self.number() {
            Some(n) if n >= 1 && WHOLE.is_multiple_of(n) => WHOLE / n,
            Some(n) => return err(self.line, format!("length {n} is not 1-192 dividing 192")),
            None => default,
        };
        let mut add = len;
        while self.peek() == Some('.') {
            self.at += 1;
            add /= 2;
            len += add;
        }
        Ok(len)
    }
}

/// Reads MML text (see the module comment) into a song.
pub fn import_mml(text: &str) -> Result<Song, MusicError> {
    let mut name = "IMPORT".to_string();
    let mut bpm: Option<f64> = None;
    let mut channels: Vec<MmlChannel> = (0..CHANNELS).map(|_| MmlChannel::new()).collect();
    let mut used = [false; CHANNELS];
    for (index, raw) in text.lines().enumerate() {
        let line = index + 1;
        let body = raw.split(';').next().unwrap_or("").trim();
        if body.is_empty() {
            continue;
        }
        if let Some(rest) = body.strip_prefix('#') {
            let (key, value) = rest.split_once(char::is_whitespace).unwrap_or((rest, ""));
            if key.eq_ignore_ascii_case("TITLE") {
                let title: String = value
                    .trim()
                    .chars()
                    .filter(|c| c.is_ascii_alphanumeric() || *c == '_')
                    .collect();
                if !title.is_empty() && !title.starts_with(|c: char| c.is_ascii_digit()) {
                    name = title.to_ascii_uppercase();
                }
            }
            continue;
        }
        // A channel letter, then a space.
        let mut targets = vec![0];
        let mut body = body;
        let head: String = body.chars().take_while(|c| !c.is_whitespace()).collect();
        if !head.is_empty()
            && head.len() < body.len()
            && head.chars().all(|c| matches!(c, 'A'..='C'))
        {
            targets = head
                .chars()
                .map(|c| (c.to_ascii_uppercase() as u8 - b'A') as usize)
                .collect();
            body = &body[head.len()..];
        }
        let expanded = expand_loops(body, line)?;
        for &ch in &targets {
            used[ch] = true;
            let mut cursor = Cursor {
                chars: expanded.chars().collect(),
                at: 0,
                line,
            };
            read_mml(&mut cursor, &mut channels[ch], &mut bpm)?;
        }
    }
    let count = used.iter().rposition(|&u| u).map_or(1, |i| i + 1);
    let tracks: Vec<Track> = channels.into_iter().take(count).map(|c| c.track).collect();
    if tracks.iter().all(|t| t.iter().all(|n| n.2.is_none())) {
        return err(1, "no notes found");
    }
    let speed = bpm.map_or(DEFAULT_SPEED, speed_for_bpm);
    Ok(song_from_tracks(&name, speed, &tracks))
}

/// Expands `[ ... ]N` loops (nested).
fn expand_loops(body: &str, line: usize) -> Result<String, MusicError> {
    let chars: Vec<char> = body.chars().collect();
    let mut stack: Vec<String> = vec![String::new()];
    let mut i = 0;
    while i < chars.len() {
        match chars[i] {
            '[' => stack.push(String::new()),
            ']' => {
                let inner = stack.pop().unwrap_or_default();
                let Some(outer) = stack.last_mut() else {
                    return err(line, "`]` without `[`");
                };
                let start = i + 1;
                let mut end = start;
                while end < chars.len() && chars[end].is_ascii_digit() {
                    end += 1;
                }
                let times: usize = if end > start {
                    chars[start..end]
                        .iter()
                        .collect::<String>()
                        .parse()
                        .unwrap_or(2)
                } else {
                    2
                };
                if times > 64 {
                    return err(line, "a loop repeats at most 64 times");
                }
                for _ in 0..times {
                    outer.push_str(&inner);
                }
                i = end;
                continue;
            }
            c => stack.last_mut().unwrap_or_else(|| unreachable!()).push(c),
        }
        i += 1;
    }
    if stack.len() != 1 {
        return err(line, "`[` without `]`");
    }
    Ok(stack.pop().unwrap_or_default())
}

fn read_mml(
    cursor: &mut Cursor,
    ch: &mut MmlChannel,
    bpm: &mut Option<f64>,
) -> Result<(), MusicError> {
    let line = cursor.line;
    while let Some(c) = cursor.peek() {
        cursor.at += 1;
        match c.to_ascii_lowercase() {
            ' ' | '\t' | '|' => {}
            note @ 'a'..='g' => {
                let base = match note {
                    'c' => 0,
                    'd' => 2,
                    'e' => 4,
                    'f' => 5,
                    'g' => 7,
                    'a' => 9,
                    _ => 11,
                };
                let mut semis = base;
                while let Some(acc) = cursor.peek() {
                    match acc {
                        '+' | '#' => semis += 1,
                        '-' => semis -= 1,
                        _ => break,
                    }
                    cursor.at += 1;
                }
                let len = cursor.length(ch.length)?;
                let midi = 12 * (ch.octave + 1) + semis;
                if !(0..=127).contains(&midi) {
                    return err(
                        line,
                        format!("note {c} in octave {} is out of range", ch.octave),
                    );
                }
                let midi = midi as u8;
                let tied = ch.tie
                    && ch
                        .track
                        .last()
                        .is_some_and(|&(start, l, n)| n == Some(midi) && start + l == ch.time);
                if tied && let Some(last) = ch.track.last_mut() {
                    last.1 += len;
                } else {
                    ch.track.push((ch.time, len, Some(midi)));
                }
                ch.time += len;
                ch.tie = false;
            }
            'r' => {
                let len = cursor.length(ch.length)?;
                ch.track.push((ch.time, len, None));
                ch.time += len;
                ch.tie = false;
            }
            '&' => ch.tie = true,
            '^' => {
                let len = cursor.length(ch.length)?;
                if let Some(last) = ch.track.last_mut() {
                    last.1 += len;
                }
                ch.time += len;
            }
            'o' => {
                let Some(n) = cursor.number() else {
                    return err(line, "`o` needs an octave");
                };
                ch.octave = n.min(9) as i32;
            }
            '<' => ch.octave -= 1,
            '>' => ch.octave += 1,
            'l' => ch.length = cursor.length(ch.length)?,
            't' => {
                let Some(n) = cursor.number() else {
                    return err(line, "`t` needs a tempo");
                };
                bpm.get_or_insert(f64::from(n));
            }
            'v' | 'q' | '@' => {
                cursor.number();
            }
            other => return err(line, format!("unknown MML command `{other}`")),
        }
    }
    Ok(())
}

// ------------------------------------------------------------------
// MIDI
// ------------------------------------------------------------------

/// A track of a MIDI file, for choosing what to import.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MidiTrack {
    pub name: String,
    /// (start tick, end tick, note), drums (channel 10) left out.
    pub notes: Vec<(u32, u32, u8)>,
    pub drums: usize,
}

impl MidiTrack {
    pub fn range(&self) -> Option<(u8, u8)> {
        let low = self.notes.iter().map(|n| n.2).min()?;
        let high = self.notes.iter().map(|n| n.2).max()?;
        Some((low, high))
    }

    fn mean(&self) -> f64 {
        if self.notes.is_empty() {
            return 0.0;
        }
        self.notes.iter().map(|n| f64::from(n.2)).sum::<f64>() / self.notes.len() as f64
    }
}

/// A parsed MIDI file.
#[derive(Debug, Clone, PartialEq)]
pub struct Midi {
    /// Ticks per quarter note.
    pub ppq: u32,
    /// The first tempo, in quarter notes a minute (120 without one).
    pub bpm: f64,
    pub tracks: Vec<MidiTrack>,
}

fn midi_err<T>(message: impl Into<String>) -> Result<T, MusicError> {
    err(0, message)
}

struct Bytes<'a> {
    data: &'a [u8],
    at: usize,
}

impl Bytes<'_> {
    fn byte(&mut self) -> Result<u8, MusicError> {
        let b = *self.data.get(self.at).ok_or(MusicError {
            line: 0,
            message: "the MIDI file ends early".into(),
        })?;
        self.at += 1;
        Ok(b)
    }

    fn take(&mut self, n: usize) -> Result<&[u8], MusicError> {
        if self.at + n > self.data.len() {
            return midi_err("the MIDI file ends early");
        }
        let out = &self.data[self.at..self.at + n];
        self.at += n;
        Ok(out)
    }

    fn u32(&mut self) -> Result<u32, MusicError> {
        let b = self.take(4)?;
        Ok(u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
    }

    fn u16(&mut self) -> Result<u16, MusicError> {
        let b = self.take(2)?;
        Ok(u16::from_be_bytes([b[0], b[1]]))
    }

    fn vlq(&mut self) -> Result<u32, MusicError> {
        let mut value = 0u32;
        for _ in 0..4 {
            let b = self.byte()?;
            value = (value << 7) | u32::from(b & 0x7F);
            if b & 0x80 == 0 {
                return Ok(value);
            }
        }
        midi_err("a bad variable-length number")
    }
}

/// Reads a Standard MIDI File (format 0 or 1).
pub fn parse_midi(data: &[u8]) -> Result<Midi, MusicError> {
    let mut b = Bytes { data, at: 0 };
    if b.take(4)? != b"MThd" {
        return midi_err("not a MIDI file (no MThd)");
    }
    let header_len = b.u32()? as usize;
    let format = b.u16()?;
    let count = b.u16()?;
    let division = b.u16()?;
    b.take(header_len.saturating_sub(6))?;
    if format > 1 {
        return midi_err(format!(
            "MIDI format {format} is not supported (0 and 1 are)"
        ));
    }
    if division & 0x8000 != 0 {
        return midi_err("MIDI files timed in SMPTE frames are not supported");
    }
    let ppq = u32::from(division.max(1));
    let mut bpm = None;
    let mut tracks = Vec::new();
    for _ in 0..count {
        if b.at >= data.len() {
            break;
        }
        let id = b.take(4)?.to_vec();
        let len = b.u32()? as usize;
        let body = b.take(len)?;
        if id != b"MTrk" {
            continue;
        }
        tracks.push(read_track(body, &mut bpm)?);
    }
    Ok(Midi {
        ppq,
        bpm: bpm.unwrap_or(120.0),
        tracks,
    })
}

fn read_track(body: &[u8], bpm: &mut Option<f64>) -> Result<MidiTrack, MusicError> {
    let mut b = Bytes { data: body, at: 0 };
    let mut track = MidiTrack {
        name: String::new(),
        notes: Vec::new(),
        drums: 0,
    };
    let mut time = 0u32;
    let mut status = 0u8;
    // Notes sounding: (channel, note) -> start.
    let mut on: Vec<(u8, u8, u32)> = Vec::new();
    while b.at < body.len() {
        time = time.saturating_add(b.vlq()?);
        let mut first = b.byte()?;
        if first & 0x80 != 0 {
            status = first;
            if status < 0xF0 {
                first = b.byte()?;
            }
        } else if status == 0 {
            return midi_err("running status without a status byte");
        }
        match status {
            0xFF => {
                let kind = b.byte()?;
                let len = b.vlq()? as usize;
                let data = b.take(len)?;
                match kind {
                    0x03 if track.name.is_empty() => {
                        track.name = String::from_utf8_lossy(data).trim().to_string();
                    }
                    0x51 if data.len() == 3 && bpm.is_none() => {
                        let us = (u32::from(data[0]) << 16)
                            | (u32::from(data[1]) << 8)
                            | u32::from(data[2]);
                        *bpm = Some(60_000_000.0 / f64::from(us.max(1)));
                    }
                    0x2F => break,
                    _ => {}
                }
                status = 0;
            }
            0xF0 | 0xF7 => {
                let len = b.vlq()? as usize;
                b.take(len)?;
                status = 0;
            }
            s => {
                let channel = s & 0x0F;
                match s & 0xF0 {
                    0x80 | 0x90 => {
                        let note = first;
                        let velocity = b.byte()?;
                        if let Some(at) = on.iter().position(|&(c, n, _)| c == channel && n == note)
                        {
                            let (_, _, start) = on.remove(at);
                            if channel == 9 {
                                track.drums += 1;
                            } else {
                                track.notes.push((start, time, note));
                            }
                        }
                        if s & 0xF0 == 0x90 && velocity > 0 {
                            on.push((channel, note, time));
                        }
                    }
                    0xA0 | 0xB0 | 0xE0 => {
                        b.byte()?;
                    }
                    0xC0 | 0xD0 => {}
                    _ => return midi_err(format!("unknown MIDI event {s:02X}")),
                }
            }
        }
    }
    for (channel, note, start) in on {
        if channel != 9 {
            track.notes.push((start, time, note));
        }
    }
    track.notes.sort_unstable();
    Ok(track)
}

/// The tracks to import by default: the highest-pitched track with notes
/// first (the melody), then the lowest (the bass), then the one with the
/// most notes of the rest.
pub fn default_tracks(midi: &Midi) -> Vec<usize> {
    let mut with_notes: Vec<usize> = (0..midi.tracks.len())
        .filter(|&i| !midi.tracks[i].notes.is_empty())
        .collect();
    let mut out = Vec::new();
    let by_mean = |list: &[usize], high: bool| {
        list.iter().copied().max_by(|&a, &b| {
            let (ma, mb) = (midi.tracks[a].mean(), midi.tracks[b].mean());
            if high {
                ma.total_cmp(&mb)
            } else {
                mb.total_cmp(&ma)
            }
        })
    };
    if let Some(melody) = by_mean(&with_notes, true) {
        out.push(melody);
        with_notes.retain(|&i| i != melody);
    }
    if let Some(bass) = by_mean(&with_notes, false) {
        out.push(bass);
        with_notes.retain(|&i| i != bass);
    }
    if let Some(third) = with_notes
        .iter()
        .copied()
        .max_by_key(|&i| midi.tracks[i].notes.len())
    {
        out.push(third);
    }
    out
}

/// Builds a song from the chosen tracks (up to three, in channel order):
/// one note at a time per channel, the highest where notes start together
/// (the lowest on the second channel, the bass).
pub fn import_midi(midi: &Midi, tracks: &[usize], name: &str) -> Result<Song, MusicError> {
    if tracks.is_empty() {
        return midi_err("no tracks with notes to import");
    }
    let scale = |tick: u32| (u64::from(tick) * u64::from(WHOLE) / (4 * u64::from(midi.ppq))) as u32;
    let mut out = Vec::new();
    for (ch, &index) in tracks.iter().take(CHANNELS).enumerate() {
        let Some(track) = midi.tracks.get(index) else {
            return midi_err(format!("there is no track {}", index + 1));
        };
        let mut notes: Vec<(u32, u32, u8)> = track
            .notes
            .iter()
            .map(|&(s, e, n)| (scale(s), scale(e).max(scale(s) + 1), n))
            .collect();
        // Together: the one kept is the highest, or the lowest for the bass.
        notes.sort_by_key(|&(s, _, n)| {
            (
                s,
                if ch == 1 {
                    u16::from(n)
                } else {
                    255 - u16::from(n)
                },
            )
        });
        let mut mono: Track = Vec::new();
        for (start, end, note) in notes {
            if let Some(last) = mono.last_mut() {
                if last.0 == start {
                    continue; // a chord: the first one sorted wins
                }
                if last.0 + last.1 > start {
                    last.1 = start - last.0; // cut by the next note
                }
            }
            mono.push((start, end - start, Some(note)));
        }
        out.push(mono);
    }
    let label: String = name
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_')
        .collect::<String>()
        .to_ascii_uppercase();
    let label = if label.is_empty() || label.starts_with(|c: char| c.is_ascii_digit()) {
        "IMPORT".to_string()
    } else {
        label
    };
    Ok(song_from_tracks(&label, speed_for_bpm(midi.bpm), &out))
}

/// One line per track, for choosing: number, name, notes, range.
pub fn describe_tracks(midi: &Midi) -> Vec<String> {
    midi.tracks
        .iter()
        .enumerate()
        .map(|(i, t)| {
            let range = t.range().map_or(String::new(), |(lo, hi)| {
                format!(
                    ", {}-{}",
                    crate::sfx::note_name(lo),
                    crate::sfx::note_name(hi)
                )
            });
            let drums = if t.drums > 0 {
                format!(", {} drum hits (not imported)", t.drums)
            } else {
                String::new()
            };
            let name = if t.name.is_empty() {
                "(no name)"
            } else {
                &t.name
            };
            format!("{}: {name}, {} notes{range}{drums}", i + 1, t.notes.len())
        })
        .collect()
}

#[cfg(test)]
#[path = "mus_import_tests.rs"]
mod tests;
