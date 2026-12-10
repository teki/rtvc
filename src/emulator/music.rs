//! `.mus` songs: one text format for every TVC music engine, with an engine
//! profile that says what each engine plays. [`crate::mus0`] compiles songs
//! for the Tier 0 player, [`crate::mus3`] for Szalontai's `3ch_adsr`.
//!
//! ```text
//! ; demo.mus
//! song DEMO engine=tier0 speed=6 groove=5   ; ticks per row; groove alternates
//!                                           ; voice=2: the channel Tier 0 plays
//!
//! instrument lead decay=9      ; instruments are numbered as defined (0-30)
//! vol 15 13 11 10x4 | 9 8      ; one entry per tick; VxN = N ticks; | loops
//! pitch 0 | 0:1 0:2 0:1 0 0:-1 0:-2 0:-1   ; semitones[:fine] per tick
//!
//! instrument kick priority=1 note=C3   ; note: what a drum or effect plays
//! vol 15 12 8 4 0
//! pitch 0 -3 -6 -9 -12
//!
//! section intro                ; channel 1 only: a note, . (hold) or - (rest),
//! C4 lead *kick x2             ; then an instrument, *drums, xN (N rows);
//! E4 . G4 x2                   ; several rows may share a line
//! section chorus               ; up to three channels: one row per line,
//! C4 lead | E3 bass | G2 x4    ; cells split by |, xN for the whole row
//!
//! play intro chorus loop=chorus
//! ```
//!
//! A volume list without `|` holds its last value (an effect ends there); a
//! pitch list without `|` holds its last entry. `n` in a pitch list is noise
//! (a random 0-31 semitones). Fine steps are about 13.5 cents. `slide=N` adds
//! N fine steps every tick; `decay=0`-`15` is the `3ch_adsr` decay length. A
//! file without `play` holds only instruments, for effects.
//!
//! Every field is kept whatever the engine, so switching engines and back
//! loses nothing; [`check`] lists what the chosen engine will not play.

use std::collections::HashMap;
use std::fmt::{self, Write as _};

use crate::sfx::{note_name, parse_note};

pub const CHANNELS: usize = 3;
pub const MAX_INSTRUMENTS: usize = 31;
pub const DEFAULT_SPEED: u8 = 6;
pub const DEFAULT_DECAY: u8 = 9;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MusicError {
    pub line: usize,
    pub message: String,
}

impl fmt::Display for MusicError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "line {}: {}", self.line, self.message)
    }
}

impl std::error::Error for MusicError {}

pub(crate) fn err<T>(line: usize, message: impl Into<String>) -> Result<T, MusicError> {
    Err(MusicError {
        line,
        message: message.into(),
    })
}

/// A player routine a song can be compiled for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Engine {
    /// [coding/lib/tvcmus0.inc](../../coding/lib/tvcmus0.inc).
    #[default]
    Tier0,
    /// Szalontai's [coding/lib/tvc3ch_adsr.inc](../../coding/lib/tvc3ch_adsr.inc).
    Adsr3,
}

/// What an engine plays.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Profile {
    pub engine: Engine,
    pub name: &'static str,
    pub channels: usize,
    pub lowest_note: u8,
    pub highest_note: u8,
    /// `*drum` instruments on the overlay voice.
    pub drums: bool,
    /// Volume and pitch lists, slide, priority and an instrument's note.
    pub tables: bool,
    /// `decay=`.
    pub decay: bool,
    /// Alternating row lengths.
    pub groove: bool,
    /// Plays the `loop=` point; otherwise the song restarts from the top.
    pub loop_point: bool,
    pub cpu: &'static str,
}

impl Engine {
    pub const ALL: [Engine; 2] = [Engine::Tier0, Engine::Adsr3];

    pub fn profile(self) -> Profile {
        match self {
            Engine::Tier0 => Profile {
                engine: self,
                name: "tier0",
                channels: 1,
                lowest_note: 31,   // G1
                highest_note: 108, // C8
                drums: true,
                tables: true,
                decay: false,
                groove: true,
                loop_point: true,
                cpu: "about 2% of the CPU, beside BASIC or a game",
            },
            Engine::Adsr3 => Profile {
                engine: self,
                name: "3ch_adsr",
                channels: 3,
                lowest_note: 24,   // C1
                highest_note: 108, // C8
                drums: false,
                tables: false,
                decay: true,
                groove: false,
                loop_point: false,
                cpu: "about 77% of the CPU; title screens",
            },
        }
    }

    pub fn name(self) -> &'static str {
        self.profile().name
    }

    pub fn from_name(name: &str) -> Option<Engine> {
        Engine::ALL
            .into_iter()
            .find(|e| e.name().eq_ignore_ascii_case(name))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Semitones {
    Offset(i8),
    Noise,
}

/// A table's entries and the index its loop starts at.
type LoopList<T> = (Vec<T>, Option<usize>);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Instrument {
    pub name: String,
    pub priority: u8,
    pub note: u8,
    pub slide: i8,
    pub decay: Option<u8>,
    /// (volume, ticks)
    pub vol: Vec<(u8, u16)>,
    pub vol_loop: Option<usize>,
    pub pitch: Vec<(Semitones, i8)>,
    pub pitch_loop: Option<usize>,
    pub line: usize,
}

impl Instrument {
    pub fn new(name: &str) -> Self {
        Self {
            name: name.to_string(),
            priority: 0,
            note: 60,
            slide: 0,
            decay: None,
            vol: vec![(15, 1)],
            vol_loop: None,
            pitch: Vec::new(),
            pitch_loop: None,
            line: 0,
        }
    }

    /// Whether any Tier 0 field differs from a new instrument's.
    fn uses_tables(&self) -> bool {
        let new = Instrument::new(&self.name);
        self.vol != new.vol
            || self.vol_loop.is_some()
            || !self.pitch.is_empty()
            || self.slide != 0
            || self.priority != 0
            || self.note != new.note
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Hold,
    Rest,
    Note(u8),
}

/// One channel's entry in a row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cell {
    pub kind: Kind,
    pub instrument: Option<usize>,
    pub drums: Vec<usize>,
}

impl Cell {
    pub const HOLD: Cell = Cell {
        kind: Kind::Hold,
        instrument: None,
        drums: Vec::new(),
    };

    /// A hold with nothing else.
    pub fn is_empty(&self) -> bool {
        self.kind == Kind::Hold && self.instrument.is_none() && self.drums.is_empty()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub cells: [Cell; CHANNELS],
    pub line: usize,
}

impl Row {
    fn hold(line: usize) -> Self {
        Self {
            cells: [Cell::HOLD, Cell::HOLD, Cell::HOLD],
            line,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.cells.iter().all(Cell::is_empty)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Section {
    pub name: String,
    pub rows: Vec<Row>,
    pub line: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Song {
    /// Empty for an effects-only file.
    pub name: String,
    pub engine: Engine,
    pub speed: u8,
    pub groove: u8,
    pub instruments: Vec<Instrument>,
    pub sections: Vec<Section>,
    /// Section indices in play order; empty for an effects-only file.
    pub play: Vec<usize>,
    /// Index into `play` where play goes on after the end.
    pub loop_at: usize,
    /// The channel a one-voice engine (Tier 0) plays, from 0.
    pub voice: usize,
    pub line: usize,
}

impl Song {
    /// Whether the engine plays channel `ch`'s notes.
    pub fn plays_channel(&self, ch: usize) -> bool {
        let channels = self.engine.profile().channels;
        if channels == 1 {
            ch == self.voice
        } else {
            ch < channels
        }
    }

    /// Rows of one pass through the play order.
    pub fn rows(&self) -> usize {
        self.play.iter().map(|&s| self.sections[s].rows.len()).sum()
    }

    /// Instrument names, for messages.
    pub fn instrument_name(&self, index: usize) -> &str {
        &self.instruments[index].name
    }

    /// The instrument each channel's notes start a section with: the last
    /// one named on that channel in the text before it, or the first.
    pub fn start_instruments(&self, section: usize) -> [usize; CHANNELS] {
        let mut current = [0; CHANNELS];
        for row in self.sections[..section].iter().flat_map(|s| s.rows.iter()) {
            for (ch, cell) in row.cells.iter().enumerate() {
                if let Some(index) = cell.instrument {
                    current[ch] = index;
                }
            }
        }
        current
    }
}

/// A note moved by octaves into `low..=high`.
pub fn fold_note(note: u8, low: u8, high: u8) -> u8 {
    let mut n = note;
    while n < low {
        n += 12;
    }
    while n > high {
        n -= 12;
    }
    n
}

// ------------------------------------------------------------------
// Parsing
// ------------------------------------------------------------------

/// Whether `name` can name an instrument or section.
pub fn valid_name(name: &str) -> bool {
    let mut chars = name.chars();
    chars
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
        && parse_note(name).is_none()
        && repeat_count(name).is_none()
        && !name.eq_ignore_ascii_case("n")
}

fn repeat_count(token: &str) -> Option<usize> {
    token.strip_prefix(['x', 'X']).and_then(|n| n.parse().ok())
}

fn options<'a>(
    line: usize,
    tokens: &[&'a str],
    allowed: &[&str],
) -> Result<HashMap<String, &'a str>, MusicError> {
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
) -> Result<T, MusicError> {
    match text.parse::<T>() {
        Ok(v) if v >= min && v <= max => Ok(v),
        _ => err(
            line,
            format!("{what} must be {min} to {max}, found `{text}`"),
        ),
    }
}

fn note(line: usize, text: &str) -> Result<u8, MusicError> {
    match parse_note(text) {
        Some(n) if n >= 12 => Ok(n),
        Some(_) => err(line, format!("{text} is too low (C0 is the lowest)")),
        None => err(line, format!("`{text}` is not a note")),
    }
}

/// Splits `a b | c d` into entries and the index of the loop start.
fn loop_list<'a>(line: usize, tokens: &[&'a str]) -> Result<LoopList<&'a str>, MusicError> {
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

fn parse_vol(line: usize, tokens: &[&str]) -> Result<LoopList<(u8, u16)>, MusicError> {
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

fn parse_pitch(line: usize, tokens: &[&str]) -> Result<LoopList<(Semitones, i8)>, MusicError> {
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

/// Parses `.mus` text.
pub fn parse(text: &str) -> Result<Song, MusicError> {
    let mut song = Song {
        name: String::new(),
        engine: Engine::default(),
        speed: DEFAULT_SPEED,
        groove: DEFAULT_SPEED,
        instruments: Vec::new(),
        sections: Vec::new(),
        play: Vec::new(),
        loop_at: 0,
        voice: 0,
        line: 0,
    };
    let mut play_line = None;
    let mut play_names: Vec<String> = Vec::new();
    let mut loop_name: Option<String> = None;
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
                if song.line != 0 {
                    return err(line, "a second `song` line");
                }
                song.line = line;
                in_section = false;
                let Some(name) = tokens.get(1).filter(|n| valid_name(n)) else {
                    return err(line, "`song` needs a name");
                };
                song.name = name.to_string();
                let opts = options(line, &tokens[2..], &["engine", "speed", "groove", "voice"])?;
                if let Some(v) = opts.get("voice") {
                    song.voice = usize::from(number(line, v, "voice", 1u8, CHANNELS as u8)? - 1);
                }
                if let Some(v) = opts.get("engine") {
                    song.engine = Engine::from_name(v).ok_or_else(|| MusicError {
                        line,
                        message: format!("unknown engine `{v}` (tier0, 3ch_adsr)"),
                    })?;
                }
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
                let opts = options(line, &tokens[2..], &["priority", "note", "slide", "decay"])?;
                let mut instrument = Instrument::new(name);
                instrument.line = line;
                if let Some(v) = opts.get("priority") {
                    instrument.priority = number(line, v, "priority", 0u8, 255)?;
                }
                if let Some(v) = opts.get("note") {
                    instrument.note = note(line, v)?;
                }
                if let Some(v) = opts.get("slide") {
                    instrument.slide = number(line, v, "slide", -32i8, 31)?;
                }
                if let Some(v) = opts.get("decay") {
                    instrument.decay = Some(number(line, v, "decay", 0u8, 15)?);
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
                        play_names.push(token.to_string());
                    }
                }
            }
            _ if in_section => {
                let section = song.sections.last_mut().expect("in a section");
                if body.contains('|') {
                    parse_channel_row(line, body, &song.instruments, section)?;
                } else {
                    parse_shorthand(line, &tokens, &song.instruments, section)?;
                }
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
    let Some(line) = play_line else {
        if let Some(section) = song.sections.first() {
            return err(section.line, "sections but no `play` line");
        }
        if song.line != 0 {
            return err(song.line, "a song needs a `play` line");
        }
        return Ok(song);
    };
    let find = |name: &str| {
        song.sections
            .iter()
            .position(|s| s.name.eq_ignore_ascii_case(name))
            .ok_or_else(|| MusicError {
                line,
                message: format!("no section `{name}`"),
            })
    };
    if song.line == 0 {
        return err(line, "`play` needs a `song` line first");
    }
    if song.instruments.is_empty() {
        return err(line, "a song needs an instrument");
    }
    if play_names.is_empty() {
        return err(line, "`play` needs sections");
    }
    if song.sections.len() > 255 {
        return err(line, "at most 255 sections");
    }
    song.play = play_names
        .iter()
        .map(|name| find(name))
        .collect::<Result<_, _>>()?;
    if let Some(name) = loop_name {
        let index = find(&name)?;
        song.loop_at = song
            .play
            .iter()
            .position(|&s| s == index)
            .ok_or_else(|| MusicError {
                line,
                message: format!("loop section `{name}` is not in `play`"),
            })?;
    }
    Ok(song)
}

fn find_instrument(
    line: usize,
    instruments: &[Instrument],
    name: &str,
) -> Result<usize, MusicError> {
    instruments
        .iter()
        .position(|i| i.name.eq_ignore_ascii_case(name))
        .ok_or_else(|| MusicError {
            line,
            message: format!("no instrument `{name}`"),
        })
}

fn row_kind(line: usize, token: &str) -> Result<Option<Kind>, MusicError> {
    Ok(match token {
        "." => Some(Kind::Hold),
        "-" => Some(Kind::Rest),
        _ if parse_note(token).is_some() => Some(Kind::Note(note(line, token)?)),
        _ => None,
    })
}

/// Applies an instrument or `*drum` token to a cell.
fn cell_modifier(
    line: usize,
    token: &str,
    instruments: &[Instrument],
    cell: &mut Cell,
) -> Result<(), MusicError> {
    if let Some(name) = token.strip_prefix('*') {
        cell.drums.push(find_instrument(line, instruments, name)?);
    } else {
        if cell.instrument.is_some() {
            return err(line, "two instruments on one cell");
        }
        cell.instrument = Some(find_instrument(line, instruments, token)?);
    }
    Ok(())
}

/// Channel 1 rows, several to a line; the other channels hold.
fn parse_shorthand(
    line: usize,
    tokens: &[&str],
    instruments: &[Instrument],
    section: &mut Section,
) -> Result<(), MusicError> {
    let mut open = false; // the last row of this line takes modifiers
    for &token in tokens {
        if let Some(kind) = row_kind(line, token)? {
            let mut row = Row::hold(line);
            row.cells[0].kind = kind;
            section.rows.push(row);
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
                section.rows.push(Row::hold(line));
            }
            open = false;
        } else {
            let row = section.rows.last_mut().expect("open row");
            cell_modifier(line, token, instruments, &mut row.cells[0])?;
        }
    }
    Ok(())
}

/// One row with up to three channels split by `|`, and an optional `xN`.
fn parse_channel_row(
    line: usize,
    body: &str,
    instruments: &[Instrument],
    section: &mut Section,
) -> Result<(), MusicError> {
    let parts: Vec<&str> = body.split('|').collect();
    if parts.len() > CHANNELS {
        return err(line, format!("at most {CHANNELS} channels"));
    }
    let mut row = Row::hold(line);
    let mut count = 1;
    for (ch, part) in parts.iter().enumerate() {
        let mut kind_seen = false;
        for token in part.split_whitespace() {
            if let Some(n) = repeat_count(token) {
                if n == 0 {
                    return err(line, "x0 is not a row count");
                }
                count = n;
                continue;
            }
            if let Some(kind) = row_kind(line, token)? {
                if kind_seen {
                    return err(line, "one note, `.` or `-` per channel");
                }
                kind_seen = true;
                row.cells[ch].kind = kind;
                continue;
            }
            cell_modifier(line, token, instruments, &mut row.cells[ch])?;
        }
    }
    section.rows.push(row);
    for _ in 1..count {
        section.rows.push(Row::hold(line));
    }
    Ok(())
}

/// Sets an instrument's volume list from `vol` text (without `vol`).
pub fn set_vol_text(instrument: &mut Instrument, text: &str) -> Result<(), String> {
    let tokens: Vec<&str> = text.split_whitespace().collect();
    let (vol, vol_loop) = parse_vol(0, &tokens).map_err(|e| e.message)?;
    instrument.vol = vol;
    instrument.vol_loop = vol_loop;
    Ok(())
}

/// Sets an instrument's pitch list from `pitch` text; empty clears it.
pub fn set_pitch_text(instrument: &mut Instrument, text: &str) -> Result<(), String> {
    let tokens: Vec<&str> = text.split_whitespace().collect();
    if tokens.is_empty() {
        instrument.pitch.clear();
        instrument.pitch_loop = None;
        return Ok(());
    }
    let (pitch, pitch_loop) = parse_pitch(0, &tokens).map_err(|e| e.message)?;
    instrument.pitch = pitch;
    instrument.pitch_loop = pitch_loop;
    Ok(())
}

impl Song {
    /// An empty song for `engine`: one section of `rows` rows played in a
    /// loop, and no instruments.
    pub fn new(name: &str, engine: Engine, rows: usize) -> Song {
        Song {
            name: name.to_string(),
            engine,
            speed: DEFAULT_SPEED,
            groove: DEFAULT_SPEED,
            instruments: Vec::new(),
            sections: vec![Section {
                name: "a".to_string(),
                rows: (0..rows.max(1)).map(|_| Row::hold(0)).collect(),
                line: 0,
            }],
            play: vec![0],
            loop_at: 0,
            voice: 0,
            line: 1,
        }
    }

    /// The instrument a channel's notes use at `row` of `section`.
    pub fn instrument_at(&self, section: usize, row: usize, ch: usize) -> usize {
        let mut current = self.start_instruments(section)[ch];
        for r in self.sections[section].rows.iter().take(row + 1) {
            if let Some(index) = r.cells[ch].instrument {
                current = index;
            }
        }
        current
    }

    /// The note a channel sounds at `row` of `section`, and the row it
    /// started on: the last note at or before the row, unless a rest came
    /// after it.
    pub fn sounding(&self, section: usize, row: usize, ch: usize) -> Option<(u8, usize)> {
        let rows = &self.sections[section].rows;
        for r in (0..=row.min(rows.len().saturating_sub(1))).rev() {
            match rows[r].cells[ch].kind {
                Kind::Note(n) => return Some((n, r)),
                Kind::Rest => return None,
                Kind::Hold => {}
            }
        }
        None
    }

    /// A new row of holds.
    pub fn empty_row() -> Row {
        Row::hold(0)
    }

    /// Removes an instrument nobody uses. Later instruments move down one.
    pub fn remove_instrument(&mut self, index: usize) -> Result<(), String> {
        let used = self.sections.iter().flat_map(|s| s.rows.iter()).any(|r| {
            r.cells
                .iter()
                .any(|c| c.instrument == Some(index) || c.drums.contains(&index))
        });
        if used {
            return Err(format!(
                "{} is used in the song",
                self.instruments[index].name
            ));
        }
        self.instruments.remove(index);
        let shift = |i: &mut usize| {
            if *i > index {
                *i -= 1;
            }
        };
        for row in self.sections.iter_mut().flat_map(|s| s.rows.iter_mut()) {
            for cell in &mut row.cells {
                if let Some(i) = &mut cell.instrument {
                    shift(i);
                }
                cell.drums.iter_mut().for_each(shift);
            }
        }
        Ok(())
    }

    /// Removes a section and its places in the play order. The play order
    /// keeps at least one section.
    pub fn remove_section(&mut self, index: usize) -> Result<(), String> {
        if self.sections.len() == 1 {
            return Err("a song keeps one section".to_string());
        }
        if self.play.iter().all(|&s| s == index) {
            return Err("the play order would be empty".to_string());
        }
        let loop_section = self.play.get(self.loop_at).copied();
        self.sections.remove(index);
        self.play.retain(|&s| s != index);
        for s in &mut self.play {
            if *s > index {
                *s -= 1;
            }
        }
        let loop_section = loop_section
            .filter(|&s| s != index)
            .map(|s| if s > index { s - 1 } else { s });
        self.loop_at = loop_section
            .and_then(|s| self.play.iter().position(|&p| p == s))
            .unwrap_or(0);
        Ok(())
    }
}

/// The priority effects converted from `.sfx` get: above drums at 0 and 1.
pub const SFX_PRIORITY: u8 = 2;

/// A `.sfx` effect as a Tier 0 instrument played once: its base note is the
/// nearest note of the first tone, and each tick's pitch is that note's
/// offset in semitones plus fine steps (1/128 of the period), so the player
/// sounds each step's `PITCH` within a fraction of a step. Rests are
/// volume 0. The volume list has no loop, so the effect ends after it.
pub fn instrument_from_sfx(sfx: &crate::sfx::Sfx) -> Instrument {
    use crate::sfx::{nearest_note, note_pitch};
    let mut instrument = Instrument::new(&sfx.name.to_ascii_lowercase());
    instrument.priority = SFX_PRIORITY;
    let first = sfx.steps.iter().find_map(|step| step.pitch);
    let base = fold_note(first.map_or(60, nearest_note), 31, 108);
    instrument.note = base;
    instrument.vol.clear();
    instrument.pitch.clear();
    let mut last = (Semitones::Offset(0), 0i8);
    for step in &sfx.steps {
        let volume = if step.pitch.is_some() { step.volume } else { 0 };
        match instrument.vol.last_mut() {
            Some((v, ticks)) if *v == volume => *ticks += u16::from(step.ticks),
            _ => instrument.vol.push((volume, u16::from(step.ticks))),
        }
        if let Some(pitch) = step.pitch {
            // The player's divisor is its table's (the note's PITCH) plus
            // fine steps of a 128th of that note's period, rounded down.
            let note = nearest_note(pitch).clamp(31, 108);
            let table = i32::from(note_pitch(note).unwrap_or(0));
            let unit = ((4096 - table) >> 7).max(1);
            let fine = ((i32::from(pitch) - table) as f64 / f64::from(unit))
                .round()
                .clamp(-64.0, 63.0) as i8;
            let semis = (i32::from(note) - i32::from(base)).clamp(-60, 60) as i8;
            last = (Semitones::Offset(semis), fine);
        }
        for _ in 0..step.ticks {
            instrument.pitch.push(last);
        }
    }
    if instrument.vol.is_empty() {
        instrument.vol.push((0, 1));
    }
    instrument
}

/// The effects of a `.sfx` file as a Tier 0 file of instruments (no song).
pub fn song_from_sfx(file: &crate::sfx::SfxFile) -> Song {
    Song {
        name: String::new(),
        engine: Engine::Tier0,
        speed: DEFAULT_SPEED,
        groove: DEFAULT_SPEED,
        instruments: file.effects.iter().map(instrument_from_sfx).collect(),
        sections: Vec::new(),
        play: Vec::new(),
        loop_at: 0,
        voice: 0,
        line: 0,
    }
}

// ------------------------------------------------------------------
// Writing
// ------------------------------------------------------------------

/// An instrument's volume list as `vol` writes it.
pub fn vol_text(instrument: &Instrument) -> String {
    let mut parts = Vec::new();
    for (index, &(v, n)) in instrument.vol.iter().enumerate() {
        let bar = if instrument.vol_loop == Some(index) {
            "| "
        } else {
            ""
        };
        let entry = if n == 1 {
            v.to_string()
        } else {
            format!("{v}x{n}")
        };
        parts.push(format!("{bar}{entry}"));
    }
    parts.join(" ")
}

/// An instrument's pitch list as `pitch` writes it (empty for none).
pub fn pitch_text(instrument: &Instrument) -> String {
    let mut parts = Vec::new();
    for (index, &(semi, fine)) in instrument.pitch.iter().enumerate() {
        let bar = if instrument.pitch_loop == Some(index) {
            "| "
        } else {
            ""
        };
        let semi = match semi {
            Semitones::Offset(s) => s.to_string(),
            Semitones::Noise => "n".to_string(),
        };
        let entry = if fine == 0 {
            semi
        } else {
            format!("{semi}:{fine}")
        };
        parts.push(format!("{bar}{entry}"));
    }
    parts.join(" ")
}

fn cell_text(song: &Song, cell: &Cell) -> String {
    let mut parts = vec![match cell.kind {
        Kind::Hold => ".".to_string(),
        Kind::Rest => "-".to_string(),
        Kind::Note(n) => note_name(n),
    }];
    if let Some(index) = cell.instrument {
        parts.push(song.instrument_name(index).to_string());
    }
    for &drum in &cell.drums {
        parts.push(format!("*{}", song.instrument_name(drum)));
    }
    parts.join(" ")
}

/// Rows grouped with the empty rows that follow them.
fn row_groups(rows: &[Row]) -> Vec<(&Row, usize)> {
    let mut groups: Vec<(&Row, usize)> = Vec::new();
    for row in rows {
        match groups.last_mut() {
            Some((_, count)) if row.is_empty() => *count += 1,
            _ => groups.push((row, 1)),
        }
    }
    groups
}

/// Canonical `.mus` text for a song; [`parse`] reads it back unchanged.
pub fn to_text(song: &Song) -> String {
    let mut s = String::new();
    if song.line != 0 || !song.play.is_empty() {
        let _ = write!(
            s,
            "song {} engine={} speed={}",
            song.name,
            song.engine.name(),
            song.speed
        );
        if song.groove != song.speed {
            let _ = write!(s, " groove={}", song.groove);
        }
        if song.voice != 0 {
            let _ = write!(s, " voice={}", song.voice + 1);
        }
        s.push_str("\n\n");
    }
    for instrument in &song.instruments {
        let new = Instrument::new(&instrument.name);
        let _ = write!(s, "instrument {}", instrument.name);
        if instrument.priority != new.priority {
            let _ = write!(s, " priority={}", instrument.priority);
        }
        if instrument.note != new.note {
            let _ = write!(s, " note={}", note_name(instrument.note));
        }
        if instrument.slide != 0 {
            let _ = write!(s, " slide={}", instrument.slide);
        }
        if let Some(decay) = instrument.decay {
            let _ = write!(s, " decay={decay}");
        }
        s.push('\n');
        if instrument.vol != new.vol || instrument.vol_loop.is_some() {
            let _ = writeln!(s, "vol {}", vol_text(instrument));
        }
        if !instrument.pitch.is_empty() {
            let _ = writeln!(s, "pitch {}", pitch_text(instrument));
        }
        s.push('\n');
    }
    for section in &song.sections {
        let _ = writeln!(s, "section {}", section.name);
        let one_channel = section
            .rows
            .iter()
            .all(|r| r.cells[1..].iter().all(Cell::is_empty));
        for (row, count) in row_groups(&section.rows) {
            let repeat = if count > 1 {
                format!(" x{count}")
            } else {
                String::new()
            };
            if one_channel {
                let _ = writeln!(s, "{}{repeat}", cell_text(song, &row.cells[0]));
            } else {
                let cells: Vec<String> = row.cells.iter().map(|c| cell_text(song, c)).collect();
                let _ = writeln!(s, "{}{repeat}", cells.join(" | "));
            }
        }
        s.push('\n');
    }
    if !song.play.is_empty() {
        let names: Vec<&str> = song
            .play
            .iter()
            .map(|&i| song.sections[i].name.as_str())
            .collect();
        let _ = write!(s, "play {}", names.join(" "));
        if song.loop_at != 0 {
            let _ = write!(s, " loop={}", song.sections[song.play[song.loop_at]].name);
        }
        s.push('\n');
    }
    s
}

// ------------------------------------------------------------------
// Engine warnings
// ------------------------------------------------------------------

/// Something in the song that its engine does not play as written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Warning {
    pub line: usize,
    pub message: String,
}

impl fmt::Display for Warning {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "line {}: {}", self.line, self.message)
    }
}

/// What `song.engine` will not play as written. Nothing is changed in the
/// song: the fields stay for other engines.
pub fn check(song: &Song) -> Vec<Warning> {
    let p = song.engine.profile();
    let engine = p.name;
    let mut out = Vec::new();
    let mut warn = |line: usize, message: String| out.push(Warning { line, message });
    if !p.groove && song.groove != song.speed {
        warn(
            song.line,
            format!(
                "{engine} has no groove: rows last {} ticks on average",
                f32::from(song.speed + song.groove) / 2.0
            ),
        );
    }
    if !p.loop_point && song.loop_at != 0 {
        warn(
            song.line,
            format!("{engine} restarts the song from the top, not at loop="),
        );
    }
    for instrument in &song.instruments {
        if !p.tables && instrument.uses_tables() {
            warn(
                instrument.line,
                format!(
                    "instrument {}: {engine} plays only decay=, not vol, pitch, slide, priority or note",
                    instrument.name
                ),
            );
        }
        if !p.decay && instrument.decay.is_some() {
            warn(
                instrument.line,
                format!(
                    "instrument {}: {engine} ignores decay= (it uses vol)",
                    instrument.name
                ),
            );
        }
    }
    for section in &song.sections {
        let mut dropped = Vec::new();
        let mut drums = false;
        let mut range = false;
        for row in &section.rows {
            for (ch, cell) in row.cells.iter().enumerate() {
                let notes = cell.kind != Kind::Hold || cell.instrument.is_some();
                if !song.plays_channel(ch) && notes && !dropped.contains(&(ch + 1)) {
                    dropped.push(ch + 1);
                }
                if !p.drums && !cell.drums.is_empty() && !drums {
                    drums = true;
                    warn(
                        row.line,
                        format!("section {}: {engine} has no drums", section.name),
                    );
                }
                if let Kind::Note(n) = cell.kind
                    && song.plays_channel(ch)
                    && !(p.lowest_note..=p.highest_note).contains(&n)
                    && !range
                {
                    range = true;
                    warn(
                        row.line,
                        format!(
                            "section {}: {} is outside {engine}'s {}-{}; moved by octaves",
                            section.name,
                            note_name(n),
                            note_name(p.lowest_note),
                            note_name(p.highest_note)
                        ),
                    );
                }
            }
        }
        if !dropped.is_empty() {
            dropped.sort_unstable();
            let list: Vec<String> = dropped.iter().map(usize::to_string).collect();
            let line = section.rows.iter().find(|r| {
                r.cells.iter().enumerate().any(|(ch, c)| {
                    !song.plays_channel(ch) && (c.kind != Kind::Hold || c.instrument.is_some())
                })
            });
            warn(
                line.map_or(section.line, |r| r.line),
                format!(
                    "section {}: {engine} plays {}; channel{} {} {} dropped",
                    section.name,
                    if p.channels == 1 {
                        format!("channel {} (voice=)", song.voice + 1)
                    } else {
                        format!("{} channels", p.channels)
                    },
                    if list.len() == 1 { "" } else { "s" },
                    list.join(" and "),
                    if list.len() == 1 { "is" } else { "are" }
                ),
            );
        }
    }
    out
}

#[cfg(test)]
#[path = "music_tests.rs"]
mod tests;
