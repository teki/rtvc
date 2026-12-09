//! Exports a [`crate::music`] song as TVC BASIC lines: the song's player
//! and data, a loader, and `EXT` entries, so a BASIC program plays it.
//!
//! The block goes at the start of the program (BASIC's `LOMEM` clears the
//! GOSUB stack, so it cannot be a subroutine). It reserves memory from the
//! standard program start `19EFH` with `LOMEM` and raises `VLOMEM` to match,
//! so `NEW` and `LOAD` keep the player. The code is in `DATA` lines as
//! letter pairs (`A`-`P`, one per half byte), which a small decoder, loaded
//! first from numeric `DATA`, reads straight from the program text: about a
//! second for 2 KB, against 10-30 seconds for `READ` and `POKE`. A second
//! `RUN` finds the player in place (a 16-bit sum after it) and only sets the
//! `EXT` entries again.
//!
//! - `EXT 0` starts the song. Tier 0 plays in the background beside BASIC;
//!   `3ch_adsr` cannot run beside BASIC, so it plays until a key is pressed.
//! - `EXT 1` stops Tier 0.
//! - `EXT 3,N` plays instrument `N` (0 is the first) as an effect (Tier 0).

use crate::asm::{AsmFileKind, AsmFiles, assemble_program_with};
use crate::music::{Engine, MusicError, Song};
use crate::music_play::{incmus_lines, library_file, song_label};

/// Where BASIC programs start on a standard TVC (`VLOMEM`), and where the
/// player goes.
pub const BASE: u16 = 0x19EF;
/// `VLOMEM`: the lowest program start `LOMEM` accepts.
const VLOMEM: u16 = 0x1720;
/// `TEXT_START`: the current program start.
const TEXT_START: u16 = 0x1722;
/// `USRTAB`: the `EXT` entries, two bytes each.
const USRTAB: u16 = 0x0021;

/// Data bytes per `DATA` line (two letters each).
const DATA_PER_LINE: usize = 100;

/// Where the block's lines go.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BasicOptions {
    /// The first line of the loader; it must come before the program.
    pub start: u16,
    /// The first `DATA` line; the program must have no lines from here on
    /// that hold letter-only `DATA`.
    pub data: u16,
}

impl Default for BasicOptions {
    fn default() -> Self {
        Self {
            start: 1,
            data: 9000,
        }
    }
}

/// The exported block.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BasicExport {
    pub lines: Vec<String>,
    /// Bytes reserved below the program.
    pub reserved: usize,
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
        let text = if path == "song.inc" {
            self.song
        } else {
            library_file(path).ok_or_else(|| format!("no file {path}"))?
        };
        Ok((path.to_string(), text.as_bytes().to_vec()))
    }
}

/// The player, the song and the jump table, as rtvc-asm source at
/// [`BASE`]: `JP play`, `JP stop`, `JP effect`.
fn player_source(song: &Song, label: &str) -> String {
    let mut s = format!("        ORG {BASE}\n");
    match song.engine {
        Engine::Tier0 => {
            s.push_str("        JP PLAY\n        JP MUS0_STOP\n        JP EFFECT\n");
            if song.play.is_empty() {
                s.push_str("PLAY:   RET\n");
            } else {
                s.push_str(&format!(
                    "PLAY:   PUSH HL\n        LD HL,{label}\n        CALL MUS0_START\n        POP HL\n        RET\n"
                ));
            }
            // HL = the instrument's number.
            s.push_str(&format!(
                "EFFECT: PUSH AF\n        PUSH DE\n        PUSH HL\n        LD A,H\n        OR A\n        JR NZ,EF_X\n        LD A,L\n        CP {}\n        JR NC,EF_X\n        ADD HL,HL\n        LD DE,FXTAB\n        ADD HL,DE\n        LD E,(HL)\n        INC HL\n        LD D,(HL)\n        EX DE,HL\n        CALL MUS0_SFX\nEF_X:   POP HL\n        POP DE\n        POP AF\n        RET\n",
                song.instruments.len()
            ));
            s.push_str("FXTAB:\n");
            for instrument in &song.instruments {
                s.push_str(&format!(
                    "        DW {label}_I_{}\n",
                    instrument.name.to_ascii_uppercase()
                ));
            }
            s.push_str("        INCLUDE \"tvcmus0.inc\"\n");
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
            s.push_str("        JP PLAY\n        JP NONE\n        JP NONE\nNONE:   RET\n");
            // Plays until a key is pressed (after the keys held when it
            // starts are let go), then waits for the key to be let go so
            // BASIC does not read it. The player owns the alternate
            // registers, IX and IY, which BASIC uses.
            s.push_str(&format!(
                "\
PLAY:   PUSH AF
        PUSH BC
        PUSH DE
        PUSH HL
        DI
        EXX
        PUSH BC
        PUSH DE
        PUSH HL
        EXX
        EX AF,AF'
        PUSH AF
        EX AF,AF'
        PUSH IX
        PUSH IY
        LD HL,{label}
        LD BC,{label}_BPM*MUS3_STEP_KBPM/1000
        CALL MUS3_START
        CALL KEYUP
KEYDN:  CALL KEYANY
        JR Z,KEYDN
        CALL MUS3_STOP
        CALL KEYUP
        POP IY
        POP IX
        EX AF,AF'
        POP AF
        EX AF,AF'
        EXX
        POP HL
        POP DE
        POP BC
        EXX
        POP HL
        POP DE
        POP BC
        POP AF
        RET
KEYUP:  CALL KEYANY
        JR NZ,KEYUP
        RET
; NZ while a key is down: every keyboard row (0-7) read through the ports.
KEYANY: LD A,(0B11H)
        AND 0C0H
        LD C,A
        LD B,8
        LD D,0FFH
KEYROW: LD A,B
        DEC A
        OR C
        OUT (03H),A
        IN A,(58H)
        AND D
        LD D,A
        DJNZ KEYROW
        LD A,(0B11H)
        OUT (03H),A
        LD A,D
        CP 0FFH
        RET
        INCLUDE \"tvc3ch_adsr.inc\"
"
            ));
        }
    }
    s.push_str("        INCLUDE \"song.inc\"\n");
    s
}

/// The decoder at `origin`: reads the letter pairs of lines `first` to
/// `last` from the program text into [`BASE`] onwards.
fn decoder_source(origin: usize, first: u16, last: u16) -> String {
    format!(
        "\
        ORG {origin}
        LD HL,({TEXT_START})
        LD DE,{BASE}
LINE:   LD A,(HL)
        OR A
        RET Z
        PUSH HL
        LD C,A
        INC HL
        LD A,(HL)
        SUB {first_lo}
        INC HL
        LD A,(HL)
        SBC A,{first_hi}
        JR C,NEXT
        DEC HL
        LD A,{last_lo}
        SUB (HL)
        INC HL
        LD A,{last_hi}
        SBC A,(HL)
        JR C,DONE
        INC HL
        LD A,C
        SUB 4
        LD B,A
CHAR:   LD A,B
        OR A
        JR Z,NEXT
        LD A,(HL)
        INC HL
        DEC B
        SUB 41H
        CP 16
        JR NC,CHAR
        ADD A,A
        ADD A,A
        ADD A,A
        ADD A,A
        LD C,A
        LD A,(HL)
        INC HL
        DEC B
        SUB 41H
        OR C
        LD (DE),A
        INC DE
        JR CHAR
NEXT:   POP HL
        LD C,(HL)
        LD B,0
        ADD HL,BC
        JR LINE
DONE:   POP HL
        RET
",
        first_lo = first & 0xFF,
        first_hi = first >> 8,
        last_lo = last & 0xFF,
        last_hi = last >> 8,
    )
}

fn assemble(source: &str, files: &Files<'_>) -> Result<Vec<u8>, MusicError> {
    let program =
        assemble_program_with(source, 0, "export.asm", Some(files)).map_err(|e| MusicError {
            line: 1,
            message: format!("cannot build the player: {e}"),
        })?;
    Ok(program.bytes)
}

fn letters(bytes: &[u8]) -> String {
    bytes
        .iter()
        .flat_map(|b| [b'A' + (b >> 4), b'A' + (b & 15)])
        .map(char::from)
        .collect()
}

/// The BASIC block that loads and plays `song`.
pub fn basic_lines(song: &Song, options: BasicOptions) -> Result<BasicExport, MusicError> {
    let label = song_label(song, "MUSIC");
    let data = incmus_lines(song, "MUSIC")?
        .into_iter()
        .map(|(_, text)| text + "\n")
        .collect::<String>();
    let files = Files { song: &data };
    let mut code = assemble(&player_source(song, &label), &files)?;
    let sum = code.iter().fold(0u16, |s, &b| s.wrapping_add(u16::from(b)));
    let sig = BASE as usize + code.len();
    code.extend_from_slice(&sum.to_le_bytes());

    let data_lines = code.len().div_ceil(DATA_PER_LINE);
    let first = options.data;
    let last = u32::from(first) + data_lines as u32; // the decoder's lines
    if last + 2 > 65000 {
        return Err(MusicError {
            line: 1,
            message: "the DATA lines would pass line 65000".to_string(),
        });
    }
    let decoder_at = BASE as usize + code.len();
    let decoder = assemble(&decoder_source(decoder_at, first, last as u16 - 1), &files)?;
    let top = decoder_at + decoder.len();
    if top > 0x8000 {
        return Err(MusicError {
            line: 1,
            message: format!(
                "the player and song take {} bytes; too many",
                top - BASE as usize
            ),
        });
    }
    let n = |k: u16| options.start + k;
    let (lo, hi) = (top & 0xFF, top >> 8);
    let entry = |slot: u16, offset: u16| {
        let at = BASE + offset;
        let cell = USRTAB + 2 * slot;
        format!("POKE {cell},{}:POKE {},{}", at & 0xFF, cell + 1, at >> 8)
    };
    let mut lines = vec![
        format!(
            "{} V=PEEK({VLOMEM})+256*PEEK({}):IF V={top} AND PEEK({sig})+256*PEEK({})={sum} THEN {}",
            n(0),
            VLOMEM + 1,
            sig + 1,
            n(5)
        ),
        format!(
            "{} IF V<>{BASE} AND PEEK({BASE})<>195 THEN PRINT \"Memory below the program is in use\":STOP",
            n(1)
        ),
        format!(
            "{} IF V<>{BASE} THEN X=USR({}):POKE {VLOMEM},{}:POKE {},{}",
            n(2),
            BASE + 3,
            BASE & 0xFF,
            VLOMEM + 1,
            BASE >> 8
        ),
        format!("{} LOMEM {top}", n(3)),
        format!(
            "{} RESTORE {last}:FOR I={decoder_at} TO {}:READ B:POKE I,B:NEXT I:X=USR({decoder_at}):POKE {VLOMEM},{lo}:POKE {},{hi}",
            n(4),
            top - 1,
            VLOMEM + 1
        ),
        format!(
            "{} {}:{}:{}:RESTORE",
            n(5),
            entry(0, 0),
            entry(1, 3),
            entry(3, 6)
        ),
    ];
    let usage = match song.engine {
        Engine::Tier0 => "EXT 0 plays, EXT 1 stops, EXT 3,N plays instrument N",
        Engine::Adsr3 => "EXT 0 plays until a key is pressed",
    };
    lines.push(format!("{} REM {usage}", n(6)));
    for (index, chunk) in code.chunks(DATA_PER_LINE).enumerate() {
        lines.push(format!(
            "{} DATA {}",
            first as usize + index,
            letters(chunk)
        ));
    }
    for (index, chunk) in decoder.chunks(40).enumerate() {
        let numbers: Vec<String> = chunk.iter().map(u8::to_string).collect();
        lines.push(format!(
            "{} DATA {}",
            last as usize + index,
            numbers.join(",")
        ));
    }
    Ok(BasicExport {
        lines,
        reserved: top - BASE as usize,
    })
}

#[cfg(test)]
#[path = "mus_basic_tests.rs"]
mod tests;
