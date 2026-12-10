//! Plays a [`crate::music`] song on the emulated TVC: builds a program with
//! the song's engine (the player sources are built in), a start row and
//! muted channels, and a way for developers to measure what the player
//! leaves for a game (the IDE does not show it: the engine choice is the
//! cost choice).
//!
//! The program starts the player and then counts in an idle loop of
//! [`IDLE_LOOP_T`] T-states. Read the 16-bit counter at
//! [`PlayProgram::counter`] against the machine's clock: the share of the
//! CPU left for a program is `loops * IDLE_LOOP_T / cycles`. Writing a
//! nonzero byte to [`PlayProgram::stop`] stops the player and returns to
//! BASIC. [`PlayProgram::alive`] holds [`ALIVE`] while the player runs.
//! With Tier 0, writing `N + 1` to [`PlayProgram::effect`] plays instrument
//! `N` as an effect over the music (the loop clears it); a file of
//! instruments only starts without music, for trying effects.

use crate::asm::{AsmFileKind, AsmFiles, assemble_program_with, tvc_cas_payload};
use crate::cas::{TVC_CAS_LOAD_ADDR, TVC_CAS_TYPE_BASIC, encode_tvc_cas};
use crate::music::{CHANNELS, Cell, Engine, MusicError, Section, Song};
use crate::{mus0, mus3};

const TIER0_PLAYER: &str = include_str!("../../coding/lib/tvcmus0.inc");
const ADSR3_PLAYER: &str = include_str!("../../coding/lib/tvc3ch_adsr.inc");

/// T-states of one idle loop pass: `LD HL,(nn)` 16, `INC HL` 6,
/// `LD (nn),HL` 16, `LD A,(nn)` 13, `OR A` 4, `JR NZ` 7, `LD A,(nn)` 13,
/// `OR A` 4, `JR Z` 12.
pub const IDLE_LOOP_T: u32 = 91;

/// The word at [`PlayProgram::alive`] while the player runs.
pub const ALIVE: u16 = 0xA55A;

const IDLE: &str = "\
        LD HL,0A55AH
        LD (PLAY_ALIVE),HL
IDLE:   LD HL,(PLAY_COUNT)
        INC HL
        LD (PLAY_COUNT),HL
        LD A,(PLAY_FX)
        OR A
        JR NZ,FIRE
        LD A,(PLAY_STOP)
        OR A
        JR Z,IDLE
";

const DEAD: &str = "        LD HL,0\n        LD (PLAY_ALIVE),HL\n";

/// A built program and the addresses to watch.
#[derive(Debug, Clone)]
pub struct PlayProgram {
    /// A TVC CAS image that `RUN`s it.
    pub cas: Vec<u8>,
    /// The idle loop's 16-bit counter.
    pub counter: u16,
    /// Write a nonzero byte here to stop.
    pub stop: u16,
    /// A word that is [`ALIVE`] while the player runs.
    pub alive: u16,
    /// Write `N + 1` here to play instrument `N` as an effect (Tier 0).
    pub effect: u16,
    pub engine: Engine,
}

/// What to play.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PlayOptions {
    /// Start at the first row on or after this source line, inside the
    /// section the line is in; outside a section, start at the top.
    pub from_line: Option<usize>,
    /// Start at this row of this section (taking precedence over
    /// `from_line`).
    pub from_row: Option<(usize, usize)>,
    pub muted: [bool; CHANNELS],
}

/// The song as `options` asks: muted channels hold, and play starts at the
/// row, goes on through the play order, then plays the whole song with its
/// loop. A section that is not in the play order loops alone.
pub fn excerpt(song: &Song, options: PlayOptions) -> Song {
    let mut out = song.clone();
    for section in &mut out.sections {
        for row in &mut section.rows {
            for (ch, cell) in row.cells.iter_mut().enumerate() {
                if options.muted[ch] {
                    // The drums are a lane of their own (on channel 1).
                    let drums = std::mem::take(&mut cell.drums);
                    *cell = Cell::HOLD;
                    cell.drums = drums;
                }
            }
        }
    }
    let Some((index, row)) = start_row(&out, options) else {
        return out;
    };
    let section = &out.sections[index];
    let start = if row == 0 {
        index
    } else {
        // The rest of the section, with each channel's instrument at that
        // point, since a section's notes start with the last instrument
        // named before it in the text.
        let mut current = out.start_instruments(index);
        for r in &section.rows[..row] {
            for (ch, cell) in r.cells.iter().enumerate() {
                if let Some(i) = cell.instrument {
                    current[ch] = i;
                }
            }
        }
        let mut rows = section.rows[row..].to_vec();
        for (ch, cell) in rows[0].cells.iter_mut().enumerate() {
            cell.instrument.get_or_insert(current[ch]);
        }
        out.sections.push(Section {
            name: format!("{}_from", section.name),
            rows,
            line: section.line,
        });
        out.sections.len() - 1
    };
    match song.play.iter().position(|&s| s == index) {
        Some(at) => {
            let mut play = vec![start];
            play.extend_from_slice(&song.play[at + 1..]);
            let prefix = play.len();
            play.extend_from_slice(&song.play);
            out.loop_at = prefix + song.loop_at;
            out.play = play;
        }
        None => {
            out.play = if start == index {
                vec![index]
            } else {
                vec![start, index]
            };
            out.loop_at = out.play.len() - 1;
        }
    }
    out
}

/// The section and row heard `ticks` (50 Hz) after play with `options`
/// started, in the song's own sections; `None` for a file without music.
/// Rows last `speed` and `groove` ticks in turn (`3ch_adsr` plays their
/// average).
pub fn position_at(song: &Song, options: PlayOptions, ticks: u64) -> Option<(usize, usize)> {
    let out = excerpt(song, options);
    if out.play.is_empty() {
        return None;
    }
    // The section excerpt added for a start inside a section.
    let added = (out.sections.len() > song.sections.len()).then(|| out.sections.len() - 1);
    let from_row = start_row(song, options);
    let row_ticks = |n: u64| -> u64 {
        match song.engine {
            Engine::Tier0 => {
                if n.is_multiple_of(2) {
                    u64::from(song.speed)
                } else {
                    u64::from(song.groove)
                }
            }
            Engine::Adsr3 => (u64::from(song.speed) + u64::from(song.groove)) / 2,
        }
        .max(1)
    };
    let loop_rows: usize = out.play[out.loop_at.min(out.play.len() - 1)..]
        .iter()
        .map(|&s| out.sections[s].rows.len())
        .sum();
    if loop_rows == 0 {
        return None;
    }
    let mut left = ticks;
    let mut n = 0u64;
    let mut at = 0;
    // Bounded: a long play goes round the loop many times.
    for _ in 0..1_000_000 {
        let section = out.play[at];
        for row in 0..out.sections[section].rows.len() {
            let length = row_ticks(n);
            if left < length {
                return Some(match (added, from_row) {
                    (Some(added), Some((original, start))) if section == added => {
                        (original, start + row)
                    }
                    _ => (section, row),
                });
            }
            left -= length;
            n += 1;
        }
        at += 1;
        if at == out.play.len() {
            at = out.loop_at.min(out.play.len() - 1);
        }
    }
    None
}

/// The section and row `options` starts at, if not the top.
fn start_row(song: &Song, options: PlayOptions) -> Option<(usize, usize)> {
    if let Some((section, row)) = options.from_row {
        let rows = song.sections.get(section)?.rows.len();
        return Some((section, row.min(rows.saturating_sub(1))));
    }
    let line = options.from_line?;
    // The section the line is in: the last one starting at or before it,
    // if the line is not past its rows.
    let index = song.sections.iter().rposition(|s| s.line <= line)?;
    let section = &song.sections[index];
    let last = section.rows.last().map_or(section.line, |r| r.line);
    if line > last {
        return None;
    }
    let row = section
        .rows
        .iter()
        .position(|r| r.line >= line)
        .unwrap_or(0);
    Some((index, row))
}

/// The player include files built into rtvc, by name: `INCLUDE` finds
/// them when the project or the include path has no file of that name.
pub fn library_file(name: &str) -> Option<&'static str> {
    match name.rsplit(['/', '\\']).next()? {
        "tvcmus0.inc" => Some(TIER0_PLAYER),
        "tvc3ch_adsr.inc" => Some(ADSR3_PLAYER),
        _ => None,
    }
}

/// The label prefix `INCMUS` uses: the song's name, or `fallback` made
/// into a label.
pub fn song_label(song: &Song, fallback: &str) -> String {
    if song.name.is_empty() {
        fallback
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() {
                    c.to_ascii_uppercase()
                } else {
                    '_'
                }
            })
            .collect()
    } else {
        song.name.to_ascii_uppercase()
    }
}

/// The value of `NAME_ENGINE` for each engine.
pub fn engine_number(engine: Engine) -> u8 {
    match engine {
        Engine::Tier0 => 0,
        Engine::Adsr3 => 1,
    }
}

/// The assembler lines `INCMUS` emits for `.mus` text, each with its
/// `.mus` line. The labels start with the song's name, or `fallback`
/// (the file's name) for a file without one: `NAME` is the song header,
/// `NAME_ENGINE` the engine (0 Tier 0, 1 `3ch_adsr`), `NAME_SIZE` the
/// data's bytes; `3ch_adsr` songs also get `NAME_BPM`.
pub fn incmus_lines(song: &Song, fallback: &str) -> Result<Vec<(usize, String)>, MusicError> {
    let label = song_label(song, fallback);
    if label.is_empty() || label.starts_with(|c: char| c.is_ascii_digit()) {
        return crate::music::err(1, format!("`{label}` cannot start labels; name the song"));
    }
    let data = match song.engine {
        Engine::Tier0 => mus0::emit_asm(song, &label)?,
        Engine::Adsr3 => {
            if song.play.is_empty() {
                return crate::music::err(
                    song.line.max(1),
                    "3ch_adsr needs a song (a `play` line); effects are Tier 0 only",
                );
            }
            let packed = mus3::pack(&mus3::rows_from_song(song));
            mus3::emit_asm(&packed, &label, mus3::song_bpm(song))
        }
    };
    let at = song.line.max(1);
    let mut lines = vec![
        (
            at,
            format!("{label}_ENGINE EQU {}", engine_number(song.engine)),
        ),
        (at, format!("{label}_DATA:")),
    ];
    lines.extend(data.lines().map(|text| (at, text.to_string())));
    lines.push((at, format!("{label}_END:")));
    lines.push((at, format!("{label}_SIZE EQU {label}_END-{label}_DATA")));
    Ok(lines)
}

struct Files<'a> {
    song: &'a str,
}

impl AsmFiles for Files<'_> {
    fn read(
        &self,
        path: &str,
        _from: &str,
        _kind: AsmFileKind,
    ) -> Result<(String, Vec<u8>), String> {
        let text = match path {
            "song.inc" => self.song,
            "tvcmus0.inc" => TIER0_PLAYER,
            "tvc3ch_adsr.inc" => ADSR3_PLAYER,
            _ => return Err(format!("no file {path}")),
        };
        Ok((path.to_string(), text.as_bytes().to_vec()))
    }
}

/// The rtvc-asm source of the program for `song` (already an excerpt).
fn source(song: &Song) -> String {
    let engine = song.engine;
    let mut s = String::from("        BASIC_START\n");
    match engine {
        Engine::Tier0 => {
            if !song.play.is_empty() {
                s.push_str("        LD HL,SONG\n        CALL MUS0_START\n");
            }
            s.push_str(IDLE);
            s.push_str("        CALL MUS0_STOP\n");
            s.push_str(DEAD);
            s.push_str("        RET\n");
            // A = instrument + 1.
            s.push_str(&format!(
                "FIRE:   DEC A\n        CP {}\n        JR NC,FIRED\n        LD L,A\n        LD H,0\n        ADD HL,HL\n        LD DE,FXTAB\n        ADD HL,DE\n        LD E,(HL)\n        INC HL\n        LD D,(HL)\n        EX DE,HL\n        CALL MUS0_SFX\nFIRED:  XOR A\n        LD (PLAY_FX),A\n        JP IDLE\nFXTAB:\n",
                song.instruments.len()
            ));
            for instrument in &song.instruments {
                s.push_str(&format!(
                    "        DW SONG_I_{}\n",
                    instrument.name.to_ascii_uppercase()
                ));
            }
        }
        Engine::Adsr3 => {
            for name in [
                "MUS3_IRQ_ENTER",
                "MUS3_IRQ_LEAVE",
                "MUS3_TICK_ENTER",
                "MUS3_TICK_LEAVE",
            ] {
                s.push_str(&format!("        MACRO {name}\n        ENDM\n"));
            }
            // The player uses the other register set, IX and IY.
            s.push_str(
                "        DI\n        EXX\n        PUSH HL\n        PUSH BC\n        PUSH DE\n        EXX\n        PUSH IX\n        PUSH IY\n",
            );
            s.push_str(
                "        LD HL,SONG\n        LD BC,SONG_BPM*MUS3_STEP_KBPM/1000\n        CALL MUS3_START\n",
            );
            s.push_str(IDLE);
            s.push_str("        CALL MUS3_STOP\n");
            s.push_str(DEAD);
            s.push_str(
                "        POP IY\n        POP IX\n        EXX\n        POP DE\n        POP BC\n        POP HL\n        EXX\n        RET\n",
            );
            // No effects in this player.
            s.push_str("FIRE:   XOR A\n        LD (PLAY_FX),A\n        JP IDLE\n");
        }
    }
    s.push_str("PLAY_COUNT: DW 0\nPLAY_STOP: DB 0\nPLAY_FX: DB 0\nPLAY_ALIVE: DW 0\n");
    let player = match engine {
        Engine::Tier0 => "tvcmus0.inc",
        Engine::Adsr3 => "tvc3ch_adsr.inc",
    };
    s.push_str(&format!(
        "        INCLUDE \"{player}\"\n        INCLUDE \"song.inc\"\n"
    ));
    s
}

/// Builds the program that plays `song` as `options` asks.
pub fn build(song: &Song, options: PlayOptions) -> Result<PlayProgram, String> {
    if song.play.is_empty() && song.engine != Engine::Tier0 {
        return Err("the file has no song to play (no `play` line)".to_string());
    }
    let song = if song.play.is_empty() {
        song.clone()
    } else {
        excerpt(song, options)
    };
    let data = match song.engine {
        Engine::Tier0 => mus0::emit_asm(&song, "SONG").map_err(|e| e.to_string())?,
        Engine::Adsr3 => {
            let packed = mus3::pack(&mus3::rows_from_song(&song));
            mus3::emit_asm(&packed, "SONG", mus3::song_bpm(&song))
        }
    };
    let files = Files { song: &data };
    let program = assemble_program_with(&source(&song), 0, "play.asm", Some(&files))
        .map_err(|e| e.to_string())?;
    let payload = tvc_cas_payload(&program, None)?;
    Ok(PlayProgram {
        cas: encode_tvc_cas(&payload, TVC_CAS_TYPE_BASIC, 0xFF, TVC_CAS_LOAD_ADDR),
        counter: program.symbols["PLAY_COUNT"],
        stop: program.symbols["PLAY_STOP"],
        alive: program.symbols["PLAY_ALIVE"],
        effect: program.symbols["PLAY_FX"],
        engine: song.engine,
    })
}

/// The share of the CPU (0-1) the idle loop got: `loops` passes in
/// `cycles` T-states.
pub fn free_share(loops: u64, cycles: u64) -> f64 {
    if cycles == 0 {
        return 0.0;
    }
    (loops as f64 * f64::from(IDLE_LOOP_T) / cycles as f64).min(1.0)
}

#[cfg(test)]
#[path = "music_play_tests.rs"]
mod tests;
