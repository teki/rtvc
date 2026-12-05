//! `.sfx` sound effect source: plain text read by the assembler's `INCSFX`
//! and edited by the IDE's sound editor.
//!
//! ```text
//! ; jump.sfx
//! sfx JUMP 2        ; name and the default step length in 20 ms ticks
//! C4 15             ; note, volume 0-15, optional length
//! E4 12
//! G4 9 4
//! - 3               ; rest, optional length
//! 3652 7            ; a BASIC PITCH value instead of a note
//! ```
//!
//! A step is one tone of the TVC's single tone generator, as BASIC's
//! `SOUND` and the ROM's `TONE_SET` play it. Its length is the time it is
//! heard. The ROM starts the next tone when the previous one has one tick
//! left, so the exported `DURATION`s and tables add one tick to every step
//! that another step follows.

use std::fmt;

/// The CPU clocks of one 20 ms tick, the cursor interrupt the ROM counts.
pub const TICK_CYCLES: u64 = 62_500;

/// The longest step: the ROM's counter is a byte, and a step that another
/// follows needs one more tick.
pub const MAX_TICKS: u8 = 254;

/// The highest BASIC `PITCH` that sounds; 4095 stops the oscillator.
pub const MAX_PITCH: u16 = 4094;

/// The pitch BASIC's `SOUND` uses when none is given (middle C).
pub const DEFAULT_PITCH: u16 = 3349;

const NOTE_NAMES: [&str; 12] = [
    "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
];

/// One step: a tone or a rest.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SfxStep {
    /// BASIC `PITCH` (the divisor, 0-4094); `None` is a rest.
    pub pitch: Option<u16>,
    /// 0-15; ignored for a rest.
    pub volume: u8,
    /// Heard length in 20 ms ticks, 1-254.
    pub ticks: u8,
    /// The step's line, 1-based; 0 for steps not read from text.
    pub line: usize,
}

impl SfxStep {
    pub fn tone(pitch: u16, volume: u8, ticks: u8) -> Self {
        Self {
            pitch: Some(pitch),
            volume,
            ticks,
            line: 0,
        }
    }

    pub fn rest(ticks: u8) -> Self {
        Self {
            pitch: None,
            volume: 0,
            ticks,
            line: 0,
        }
    }

    /// Whether it makes no sound: a rest or volume 0.
    pub fn silent(&self) -> bool {
        self.pitch.is_none() || self.volume == 0
    }

    /// The values `TONE_SET` gets: pitch, volume and duration. A rest is
    /// `PITCH 4095`, `VOLUME 0`; `chained` adds the tick the next step
    /// takes off.
    pub fn rom_values(&self, chained: bool) -> (u16, u8, u8) {
        let ticks = self.ticks + u8::from(chained);
        match self.pitch {
            Some(pitch) => (pitch, self.volume, ticks),
            None => (0x0FFF, 0, ticks),
        }
    }
}

/// A named effect: steps played one after another.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sfx {
    pub name: String,
    /// The length of steps that give none, in ticks.
    pub speed: u8,
    pub steps: Vec<SfxStep>,
    /// The `sfx` line, 1-based; 0 for effects not read from text.
    pub line: usize,
}

impl Sfx {
    pub fn new(name: &str, speed: u8) -> Self {
        Self {
            name: name.to_string(),
            speed,
            steps: Vec::new(),
            line: 0,
        }
    }

    /// The whole effect's length in ticks.
    pub fn ticks(&self) -> u32 {
        self.steps.iter().map(|step| u32::from(step.ticks)).sum()
    }

    /// The step heard `tick` ticks after the start, if any.
    pub fn step_at(&self, tick: u32) -> Option<usize> {
        let mut end = 0;
        self.steps.iter().position(|step| {
            end += u32::from(step.ticks);
            tick < end
        })
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SfxFile {
    pub effects: Vec<Sfx>,
}

impl SfxFile {
    /// Checks names and ranges, as the parser does.
    pub fn validate(&self) -> Result<(), SfxError> {
        let mut names: Vec<&str> = Vec::new();
        for sfx in &self.effects {
            if !valid_name(&sfx.name) {
                return Err(SfxError::new(
                    sfx.line,
                    format!("{:?} is not a valid name", sfx.name),
                ));
            }
            if names.iter().any(|name| name.eq_ignore_ascii_case(&sfx.name)) {
                return Err(SfxError::new(
                    sfx.line,
                    format!("duplicate name {}", sfx.name),
                ));
            }
            names.push(&sfx.name);
            check_ticks(sfx.speed, sfx.line)?;
            for step in &sfx.steps {
                check_ticks(step.ticks, step.line)?;
                if step.volume > 15 {
                    return Err(SfxError::new(step.line, "volume must be 0-15"));
                }
                if step.pitch.is_some_and(|pitch| pitch > MAX_PITCH) {
                    return Err(SfxError::new(
                        step.line,
                        format!("pitch must be 0-{MAX_PITCH}; use - for a rest"),
                    ));
                }
            }
        }
        Ok(())
    }

    /// The file as `.sfx` text. Comments of a parsed file are not kept;
    /// a step's length is written only when it differs from the speed.
    pub fn to_text(&self) -> String {
        let mut out = String::new();
        for (index, sfx) in self.effects.iter().enumerate() {
            if index > 0 {
                out.push('\n');
            }
            out.push_str(&format!("sfx {} {}\n", sfx.name, sfx.speed));
            for step in &sfx.steps {
                let length = (step.ticks != sfx.speed).then_some(step.ticks);
                match step.pitch {
                    Some(pitch) => {
                        out.push_str(&format!("{} {}", pitch_text(pitch), step.volume))
                    }
                    None => out.push('-'),
                }
                if let Some(ticks) = length {
                    out.push_str(&format!(" {ticks}"));
                }
                out.push('\n');
            }
        }
        out
    }
}

/// A `.sfx` error at a 1-based line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SfxError {
    pub line: usize,
    pub message: String,
}

impl SfxError {
    fn new(line: usize, message: impl Into<String>) -> Self {
        Self {
            line,
            message: message.into(),
        }
    }
}

impl fmt::Display for SfxError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "line {}: {}", self.line, self.message)
    }
}

impl std::error::Error for SfxError {}

/// The frequency of a BASIC `PITCH` in Hz.
pub fn pitch_hz(pitch: u16) -> f64 {
    195_312.5 / f64::from(4096 - pitch.min(4095))
}

/// The `PITCH` nearest to a note, numbered as MIDI notes (60 is middle C,
/// `C4`); `None` when it is below the lowest pitch or above `MAX_PITCH`.
pub fn note_pitch(note: u8) -> Option<u16> {
    let hz = 440.0 * 2f64.powf((f64::from(note) - 69.0) / 12.0);
    let pitch = (4096.0 - 195_312.5 / hz).round();
    (0.0..=f64::from(MAX_PITCH))
        .contains(&pitch)
        .then_some(pitch as u16)
}

/// The note whose pitch is exactly `pitch`, if any.
pub fn pitch_note(pitch: u16) -> Option<u8> {
    (0..=127).find(|&note| note_pitch(note) == Some(pitch))
}

/// The note nearest to `pitch` (by frequency).
pub fn nearest_note(pitch: u16) -> u8 {
    let semitones = 12.0 * (pitch_hz(pitch) / 440.0).log2() + 69.0;
    semitones.round().clamp(0.0, 127.0) as u8
}

/// `C4`, `F#5`: a MIDI note number's name.
pub fn note_name(note: u8) -> String {
    let octave = i32::from(note / 12) - 1;
    format!("{}{octave}", NOTE_NAMES[usize::from(note % 12)])
}

/// Reads `C4`, `f#5`, `Bb3` as a MIDI note number.
pub fn parse_note(text: &str) -> Option<u8> {
    let mut chars = text.chars();
    let letter = chars.next()?.to_ascii_uppercase();
    let base: i32 = match letter {
        'C' => 0,
        'D' => 2,
        'E' => 4,
        'F' => 5,
        'G' => 7,
        'A' => 9,
        'B' => 11,
        _ => return None,
    };
    let rest = chars.as_str();
    let (shift, octave) = if let Some(octave) = rest.strip_prefix('#') {
        (1, octave)
    } else if let Some(octave) = rest.strip_prefix('b') {
        (-1, octave)
    } else {
        (0, rest)
    };
    let octave: i32 = octave.parse().ok()?;
    if !(-1..=9).contains(&octave) {
        return None;
    }
    u8::try_from((octave + 1) * 12 + base + shift)
        .ok()
        .filter(|&note| note <= 127)
}

/// A pitch as the editor writes it: a note name when the pitch is exactly
/// a note's, otherwise the number.
pub fn pitch_text(pitch: u16) -> String {
    pitch_note(pitch).map_or_else(|| pitch.to_string(), note_name)
}

fn valid_name(name: &str) -> bool {
    let mut chars = name.chars();
    chars
        .next()
        .is_some_and(|ch| ch.is_ascii_alphabetic() || ch == '_')
        && chars.all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
}

fn check_ticks(ticks: u8, line: usize) -> Result<(), SfxError> {
    if (1..=MAX_TICKS).contains(&ticks) {
        Ok(())
    } else {
        Err(SfxError::new(
            line,
            format!("a length must be 1-{MAX_TICKS} ticks"),
        ))
    }
}

fn parse_number<T: std::str::FromStr>(line: usize, text: &str, what: &str) -> Result<T, SfxError> {
    text.parse()
        .map_err(|_| SfxError::new(line, format!("{text:?} is not a valid {what}")))
}

fn parse_ticks(line: usize, text: &str) -> Result<u8, SfxError> {
    let ticks: u16 = parse_number(line, text, "length")?;
    let ticks = u8::try_from(ticks).unwrap_or(0);
    check_ticks(ticks, line)?;
    Ok(ticks)
}

/// Parses `.sfx` text.
pub fn parse(text: &str) -> Result<SfxFile, SfxError> {
    let mut file = SfxFile::default();
    for (index, raw) in text.lines().enumerate() {
        let line = index + 1;
        let content = raw.split(';').next().unwrap_or("").trim();
        if content.is_empty() {
            continue;
        }
        let words: Vec<&str> = content.split_whitespace().collect();
        if words[0].eq_ignore_ascii_case("sfx") {
            let (name, speed) = match words[1..] {
                [name] => (name, 1),
                [name, speed] => (name, parse_ticks(line, speed)?),
                _ => {
                    return Err(SfxError::new(
                        line,
                        "sfx takes a name and an optional step length",
                    ));
                }
            };
            if !valid_name(name) {
                return Err(SfxError::new(line, format!("{name:?} is not a valid name")));
            }
            let mut sfx = Sfx::new(&name.to_ascii_uppercase(), speed);
            sfx.line = line;
            file.effects.push(sfx);
            continue;
        }
        let Some(sfx) = file.effects.last_mut() else {
            return Err(SfxError::new(line, "a step before the first sfx line"));
        };
        let mut step = if words[0] == "-" {
            let ticks = match words[1..] {
                [] => sfx.speed,
                [ticks] => parse_ticks(line, ticks)?,
                _ => return Err(SfxError::new(line, "a rest takes only a length")),
            };
            SfxStep::rest(ticks)
        } else {
            let pitch = if words[0].starts_with(|ch: char| ch.is_ascii_digit()) {
                let pitch: u16 = parse_number(line, words[0], "pitch")?;
                if pitch > MAX_PITCH {
                    return Err(SfxError::new(
                        line,
                        format!("pitch must be 0-{MAX_PITCH}; use - for a rest"),
                    ));
                }
                pitch
            } else {
                let note = parse_note(words[0]).ok_or_else(|| {
                    SfxError::new(line, format!("{:?} is not a note or a pitch", words[0]))
                })?;
                note_pitch(note).ok_or_else(|| {
                    SfxError::new(line, format!("{} is out of the TVC's range", words[0]))
                })?
            };
            let (volume, ticks) = match words[1..] {
                [volume] => (volume, None),
                [volume, ticks] => (volume, Some(parse_ticks(line, ticks)?)),
                _ => {
                    return Err(SfxError::new(
                        line,
                        "a step is a note, a volume and an optional length",
                    ));
                }
            };
            let volume: u8 = parse_number(line, volume, "volume")?;
            if volume > 15 {
                return Err(SfxError::new(line, "volume must be 0-15"));
            }
            SfxStep::tone(pitch, volume, ticks.unwrap_or(sfx.speed))
        };
        step.line = line;
        sfx.steps.push(step);
    }
    file.validate()?;
    Ok(file)
}

/// The assembler lines `INCSFX` emits, each with its `.sfx` line: per
/// effect `NAME_LEN` (steps) and a table of 4-byte entries (duration,
/// volume, pitch as a word) ending with a 0 byte, ready for `TONE_SET`.
pub fn asm_lines(file: &SfxFile) -> Vec<(usize, String)> {
    let mut out = Vec::new();
    for sfx in &file.effects {
        let name = &sfx.name;
        out.push((sfx.line, format!("{name}_LEN EQU {}", sfx.steps.len())));
        out.push((sfx.line, format!("{name}:")));
        for (index, step) in sfx.steps.iter().enumerate() {
            let chained = index + 1 < sfx.steps.len();
            let (pitch, volume, ticks) = step.rom_values(chained);
            out.push((step.line, format!(" DB {ticks},{volume}")));
            out.push((step.line, format!(" DW {pitch}")));
        }
        out.push((sfx.line, " DB 0".to_string()));
    }
    out
}

/// BASIC lines that play `sfx`, numbered from `start` by `step`.
pub fn basic_lines(sfx: &Sfx, start: u16, step: u16) -> Vec<String> {
    const PER_LINE: usize = 3;
    let groups: Vec<String> = sfx
        .steps
        .iter()
        .enumerate()
        .map(|(index, tone)| {
            let (pitch, volume, ticks) = tone.rom_values(index + 1 < sfx.steps.len());
            format!("PITCH {pitch},VOLUME {volume},DURATION {ticks}")
        })
        .collect();
    groups
        .chunks(PER_LINE)
        .enumerate()
        .map(|(index, chunk)| {
            let number = u32::from(start) + index as u32 * u32::from(step);
            // The first SOUND cuts off any tone playing; the rest wait.
            let sound = if index == 0 { "SOUND " } else { "SOUND;" };
            format!("{number} {sound}{}", chunk.join(";"))
        })
        .collect()
}

/// Renders an effect's samples through the emulated sound circuit, each
/// step as long as it is heard, then a short silence.
pub fn render(sfx: &Sfx) -> Vec<f32> {
    let mut tones: Vec<(Option<u16>, u8, u64)> = sfx
        .steps
        .iter()
        .map(|step| {
            (
                step.pitch,
                step.volume,
                u64::from(step.ticks) * TICK_CYCLES,
            )
        })
        .collect();
    tones.push((None, 0, 2 * TICK_CYCLES));
    crate::sound::render_tones(&tones)
}

#[cfg(test)]
#[path = "sfx_tests.rs"]
mod tests;
