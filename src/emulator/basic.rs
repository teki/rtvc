use std::fmt;

const TOKEN_BASE: u8 = 0xFE;
const TOKEN_DATA: u8 = 0xFB;
const TOKEN_REM: u8 = 0xFC;
const LINE_NUMBER_MAX: u16 = 9999;
const MAX_ENCODED_LINE: usize = 255;
// BASIC 1.2's FC8EH memory check requires TOP + 0100H <= IY.
// On an unreserved 64K machine, TEXT is 19EFH and IY starts at HIMEM=BFFFH.
// TOP follows the program's 00H terminator; variables need additional space.
const MAX_PROGRAM_BYTES: usize = 0xBFFF - 0x19EF - 0x0100;

/// Keywords from BASIC 1.2 `BASIC_KEYWORD_TABLE` at SYS `DE6DH`, ordered by
/// descending token value. Index 0 is token `FEH`. Unused ROM slots are stored
/// as `"!"`.
const KEYWORDS: &[&str] = &[
    "!",
    ":",
    "REM",
    "DATA",
    "CLOSE",
    "CLS",
    "CONTINUE",
    "DEF",
    "DELETE",
    "DIM",
    "ELSE",
    "END",
    "FOR",
    "GET",
    "GOSUB",
    "GOTO",
    "GRAPHICS",
    "IF",
    "INPUT",
    "LET",
    "LIST",
    "LLIST",
    "LOAD",
    "LOMEM",
    "NEW",
    "NEXT",
    "OK",
    "ON",
    "OPEN",
    "OUTPUT",
    "OUT",
    "PLOT",
    "POKE",
    "PRINT",
    "RANDOMIZE",
    "READ",
    "RESTORE",
    "RETURN",
    "RUN",
    "SAVE",
    "SET",
    "SOUND",
    "STOP",
    "TRACE",
    "VERIFY",
    "EXT",
    "LPRINT",
    "!",
    "!",
    "!",
    "!",
    "!",
    "!",
    "AND",
    "CHARACTER",
    "DELAY",
    "DURATION",
    "INKEY$",
    "INK",
    "MODE",
    "NOT",
    "OFF",
    "ORD",
    "OR",
    "PAINT",
    "PALETTE",
    "PAPER",
    "PITCH",
    "PROMPT",
    "RATE",
    "STEP",
    "STYLE",
    "TAB",
    "THEN",
    "TO",
    "VOLUME",
    "XOR",
    "ATN",
    "AT",
    "USING",
    "BORDER",
    "!",
    "!",
    "!",
    "!",
    "!",
    "*",
    "#",
    "=>",
    "><",
    ",",
    "=<",
    "-",
    "/",
    ";",
    "^",
    ">=",
    "<>",
    ">",
    "<=",
    "=",
    "<",
    "+",
    "&",
    "(",
    ")",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BasicError {
    pub line: Option<usize>,
    pub message: String,
}

impl BasicError {
    fn new(line: Option<usize>, message: impl Into<String>) -> Self {
        Self {
            line,
            message: message.into(),
        }
    }
}

impl fmt::Display for BasicError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.line {
            Some(line) => write!(f, "line {line}: {}", self.message),
            None => f.write_str(&self.message),
        }
    }
}

impl std::error::Error for BasicError {}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BasicCopyMode {
    Normal,
    String,
    Data { quoted: bool },
    Literal,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum CopyMode {
    Normal,
    String,
    Data { quoted: bool },
    Literal,
}

struct SourceLine {
    source_line: usize,
    number: u16,
    body: String,
}

/// Tokenize TVC BASIC source into the in-memory / CAS payload format used at
/// `19EFH`: length-prefixed lines ending with `FFH`, then a `00H` terminator.
pub fn tokenize_program(source: &str) -> Result<Vec<u8>, BasicError> {
    let mut lines = parse_source(source)?;
    lines.sort_by_key(|line| line.number);
    for pair in lines.windows(2) {
        if pair[0].number == pair[1].number {
            return Err(BasicError::new(
                Some(pair[1].source_line),
                format!("duplicate line number {}", pair[1].number),
            ));
        }
    }

    let mut out = Vec::new();
    for line in &lines {
        let body = tokenize_body(&line.body)
            .map_err(|message| BasicError::new(Some(line.source_line), message))?;
        let total = 3 + body.len();
        if total > MAX_ENCODED_LINE {
            return Err(BasicError::new(
                Some(line.source_line),
                format!("encoded line exceeds {MAX_ENCODED_LINE} bytes"),
            ));
        }
        out.push(total as u8);
        out.extend_from_slice(&line.number.to_le_bytes());
        out.extend_from_slice(&body);
        if out.len() >= MAX_PROGRAM_BYTES {
            return Err(BasicError::new(
                Some(line.source_line),
                format!(
                    "program exceeds the {MAX_PROGRAM_BYTES}-byte BASIC memory limit (64K TVC; runtime variables need additional space)"
                ),
            ));
        }
    }
    out.push(0x00);
    Ok(out)
}

/// Copy mode of each source byte using the tokenizer's quote, `REM`/`!`, and
/// `DATA` rules. Newlines reset to [`BasicCopyMode::Normal`].
pub fn basic_copy_modes(source: &str) -> Vec<BasicCopyMode> {
    let bytes = source.as_bytes();
    let mut modes = vec![BasicCopyMode::Normal; bytes.len()];
    let mut index = 0;
    let mut copy = CopyMode::Normal;
    while index < bytes.len() {
        if bytes[index] == b'\n' {
            modes[index] = BasicCopyMode::Normal;
            copy = CopyMode::Normal;
            index += 1;
            continue;
        }
        match copy {
            CopyMode::Normal => {
                if bytes[index] == b'"' {
                    modes[index] = BasicCopyMode::Normal;
                    copy = CopyMode::String;
                    index += 1;
                    continue;
                }
                if let Some((token, len)) = match_keyword(&bytes[index..]) {
                    for offset in 0..len {
                        if index + offset < bytes.len() && bytes[index + offset] != b'\n' {
                            modes[index + offset] = BasicCopyMode::Normal;
                        }
                    }
                    index += len;
                    if token == TOKEN_REM || token == TOKEN_BASE {
                        copy = CopyMode::Literal;
                    } else if token == TOKEN_DATA {
                        copy = CopyMode::Data { quoted: false };
                    }
                    continue;
                }
                modes[index] = BasicCopyMode::Normal;
                index += 1;
            }
            CopyMode::String => {
                modes[index] = BasicCopyMode::String;
                if bytes[index] == b'"' {
                    copy = CopyMode::Normal;
                }
                index += 1;
            }
            CopyMode::Data { quoted } => {
                modes[index] = BasicCopyMode::Data { quoted };
                if bytes[index] == b':' && !quoted {
                    copy = CopyMode::Normal;
                } else if bytes[index] == b'"' {
                    copy = CopyMode::Data { quoted: !quoted };
                }
                index += 1;
            }
            CopyMode::Literal => {
                modes[index] = BasicCopyMode::Literal;
                index += 1;
            }
        }
    }
    modes
}

/// Byte length of a tokenized program including the final `00H`, if `bytes`
/// begins with a well-formed BASIC payload. Extra trailing data is ignored.
pub fn tokenized_program_len(bytes: &[u8]) -> Option<usize> {
    let mut offset = 0;
    while offset < bytes.len() {
        let len = bytes[offset] as usize;
        if len == 0 {
            return Some(offset + 1);
        }
        if len < 4 || offset + len > bytes.len() || bytes[offset + len - 1] != 0xFF {
            return None;
        }
        offset += len;
    }
    None
}

/// Reconstruct numbered BASIC source from a tokenized program payload.
pub fn detokenize_program(bytes: &[u8]) -> Result<String, BasicError> {
    let mut out = String::new();
    let mut offset = 0;
    while offset < bytes.len() {
        let len = bytes[offset] as usize;
        if len == 0 {
            break;
        }
        if len < 4 || offset + len > bytes.len() {
            return Err(BasicError::new(None, "truncated BASIC line"));
        }
        if bytes[offset + len - 1] != 0xFF {
            return Err(BasicError::new(
                None,
                "BASIC line is missing FFH terminator",
            ));
        }
        let number = u16::from_le_bytes([bytes[offset + 1], bytes[offset + 2]]);
        let body = detokenize_body(&bytes[offset + 3..offset + len - 1])?;
        if !out.is_empty() {
            out.push('\n');
        }
        if body.is_empty() {
            out.push_str(&number.to_string());
        } else {
            out.push_str(&format!("{number} {body}"));
        }
        offset += len;
    }
    if offset >= bytes.len() || bytes[offset] != 0x00 {
        return Err(BasicError::new(
            None,
            "BASIC program is missing 00H terminator",
        ));
    }
    if !out.is_empty() {
        out.push('\n');
    }
    Ok(out)
}

/// The result of [`renumber`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Renumbered {
    /// The program with new line numbers, in line-number order. Blank lines
    /// are dropped.
    pub source: String,
    /// `(line, target)` for each jump to a line that does not exist, with
    /// `line` 1-based in `source`; those targets are left as they were.
    pub missing: Vec<(usize, u16)>,
}

/// Renumbers `source` from `start` in steps of `step`, updating line
/// numbers after `GOTO`, `GOSUB` (and their `ON ...` lists), `THEN`, `ELSE`
/// and `RESTORE`. Spacing, case and everything else is kept.
pub fn renumber(source: &str, start: u16, step: u16) -> Result<Renumbered, BasicError> {
    if start == 0 || step == 0 {
        return Err(BasicError::new(None, "start and step must be at least 1"));
    }
    let mut lines = parse_source(source)?;
    lines.sort_by_key(|line| line.number);
    let mut map = std::collections::HashMap::new();
    for (index, line) in lines.iter().enumerate() {
        let new = u32::from(start) + index as u32 * u32::from(step);
        if new > u32::from(LINE_NUMBER_MAX) {
            return Err(BasicError::new(
                Some(line.source_line),
                format!("new line numbers would pass {LINE_NUMBER_MAX}"),
            ));
        }
        if map.insert(line.number, new as u16).is_some() {
            return Err(BasicError::new(
                Some(line.source_line),
                format!("duplicate line number {}", line.number),
            ));
        }
    }

    let mut out = String::new();
    let mut missing = Vec::new();
    for (index, line) in lines.iter().enumerate() {
        out.push_str(&map[&line.number].to_string());
        if !line.body.is_empty() {
            out.push(' ');
        }
        let mut lookup = |target: u16| match map.get(&target) {
            Some(&new) => new,
            None => {
                missing.push((index + 1, target));
                target
            }
        };
        out.push_str(&renumber_body(&line.body, &mut lookup));
        out.push('\n');
    }
    Ok(Renumbered {
        source: out,
        missing,
    })
}

/// `body` with the line numbers after jump keywords replaced through
/// `lookup`, following the tokenizer's string, `REM` and `DATA` rules.
fn renumber_body(body: &str, lookup: &mut dyn FnMut(u16) -> u16) -> String {
    const GOTO: u8 = 0xEF;
    const GOSUB: u8 = 0xF0;
    const THEN: u8 = 0xB5;
    const ELSE: u8 = 0xF4;
    const RESTORE: u8 = 0xDA;
    let src = body.as_bytes();
    let mut out = String::with_capacity(body.len());
    let mut index = 0;
    let mut copy = CopyMode::Normal;
    let flush = |out: &mut String, from: usize, to: usize| out.push_str(&body[from..to]);
    let mut copied = 0;
    while index < src.len() {
        match copy {
            CopyMode::Normal => {
                if src[index] == b'"' {
                    copy = CopyMode::String;
                    index += 1;
                    continue;
                }
                let Some((token, len)) = match_keyword(&src[index..]) else {
                    index += 1;
                    continue;
                };
                index += len;
                match token {
                    TOKEN_REM | TOKEN_BASE => copy = CopyMode::Literal,
                    TOKEN_DATA => copy = CopyMode::Data { quoted: false },
                    GOTO | GOSUB | THEN | ELSE | RESTORE => {
                        let list = matches!(token, GOTO | GOSUB);
                        loop {
                            let mut at = index;
                            while src.get(at) == Some(&b' ') {
                                at += 1;
                            }
                            let digits =
                                src[at..].iter().take_while(|b| b.is_ascii_digit()).count();
                            if digits == 0 {
                                break;
                            }
                            let end = at + digits;
                            if let Ok(target) = body[at..end].parse::<u16>() {
                                flush(&mut out, copied, at);
                                out.push_str(&lookup(target).to_string());
                                copied = end;
                            }
                            index = end;
                            let mut next = end;
                            while src.get(next) == Some(&b' ') {
                                next += 1;
                            }
                            if !list || src.get(next) != Some(&b',') {
                                break;
                            }
                            index = next + 1;
                        }
                    }
                    _ => {}
                }
            }
            CopyMode::String => {
                if src[index] == b'"' {
                    copy = CopyMode::Normal;
                }
                index += 1;
            }
            CopyMode::Data { quoted } => {
                if src[index] == b':' && !quoted {
                    copy = CopyMode::Normal;
                } else if src[index] == b'"' {
                    copy = CopyMode::Data { quoted: !quoted };
                }
                index += 1;
            }
            CopyMode::Literal => index = src.len(),
        }
    }
    flush(&mut out, copied, src.len());
    out
}

pub fn keyword_for_token(token: u8) -> Option<&'static str> {
    let index = TOKEN_BASE.checked_sub(token)? as usize;
    KEYWORDS.get(index).copied()
}

fn parse_source(source: &str) -> Result<Vec<SourceLine>, BasicError> {
    let mut lines = Vec::new();
    for (index, raw) in source.lines().enumerate() {
        let source_line = index + 1;
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            continue;
        }
        let (number, rest) = parse_line_number(trimmed)
            .map_err(|message| BasicError::new(Some(source_line), message))?;
        lines.push(SourceLine {
            source_line,
            number,
            body: rest.trim_start().to_string(),
        });
    }
    Ok(lines)
}

fn parse_line_number(line: &str) -> Result<(u16, &str), String> {
    let bytes = line.as_bytes();
    if !bytes.first().is_some_and(u8::is_ascii_digit) {
        return Err("expected a line number".to_string());
    }
    let mut value = 0u32;
    let mut index = 0;
    while index < bytes.len() && bytes[index].is_ascii_digit() {
        value = value * 10 + u32::from(bytes[index] - b'0');
        if value > u32::from(LINE_NUMBER_MAX) {
            return Err(format!("line number must be 1-{LINE_NUMBER_MAX}"));
        }
        index += 1;
    }
    if value == 0 {
        return Err(format!("line number must be 1-{LINE_NUMBER_MAX}"));
    }
    Ok((value as u16, &line[index..]))
}

fn tokenize_body(body: &str) -> Result<Vec<u8>, String> {
    let src = body
        .chars()
        .map(|ch| tvc_char_code(ch).ok_or_else(|| format!("'{ch}' has no TVC character code")))
        .collect::<Result<Vec<u8>, String>>()?;
    let mut out = Vec::new();
    let mut index = 0;
    let mut copy = CopyMode::Normal;
    while index < src.len() {
        match copy {
            CopyMode::Normal => {
                if src[index] == b'"' {
                    out.push(b'"');
                    index += 1;
                    copy = CopyMode::String;
                    continue;
                }
                if let Some((token, len)) = match_keyword(&src[index..]) {
                    let stored = canonical_token(token);
                    out.push(stored);
                    index += len;
                    if token == TOKEN_REM || token == TOKEN_BASE {
                        copy = CopyMode::Literal;
                    } else if token == TOKEN_DATA {
                        copy = CopyMode::Data { quoted: false };
                    }
                    continue;
                }
                out.push(fold_case(src[index]));
                index += 1;
            }
            CopyMode::String => {
                out.push(src[index]);
                if src[index] == b'"' {
                    copy = CopyMode::Normal;
                }
                index += 1;
            }
            CopyMode::Data { quoted } => {
                let ch = src[index];
                if ch == b':' && !quoted {
                    out.push(0xFD);
                    copy = CopyMode::Normal;
                } else {
                    out.push(ch);
                    if ch == b'"' {
                        copy = CopyMode::Data { quoted: !quoted };
                    }
                }
                index += 1;
            }
            CopyMode::Literal => {
                out.push(src[index]);
                index += 1;
            }
        }
    }
    out.push(0xFF);
    Ok(out)
}

/// The Hungarian letters of the TVC character set, in code order: upper
/// case at `80H`-`88H`, lower case at `90H`-`98H`. The keyboard tables and
/// the character matrices the extension ROM copies to `0740H` agree.
const HUNGARIAN_UPPER: [char; 9] = ['Á', 'É', 'Í', 'Ó', 'Ö', 'Ő', 'Ú', 'Ü', 'Ű'];
const HUNGARIAN_LOWER: [char; 9] = ['á', 'é', 'í', 'ó', 'ö', 'ő', 'ú', 'ü', 'ű'];

/// The TVC code of a source character: ASCII and the Hungarian letters.
/// `None` for anything the TVC cannot show.
pub fn tvc_char_code(ch: char) -> Option<u8> {
    if ch.is_ascii() {
        return Some(ch as u8);
    }
    if let Some(index) = HUNGARIAN_UPPER.iter().position(|&c| c == ch) {
        return Some(0x80 + index as u8);
    }
    HUNGARIAN_LOWER
        .iter()
        .position(|&c| c == ch)
        .map(|index| 0x90 + index as u8)
}

/// The source character for a TVC code, the inverse of [`tvc_char_code`].
pub fn tvc_char(code: u8) -> Option<char> {
    match code {
        0x20..=0x7E => Some(code as char),
        0x80..=0x88 => Some(HUNGARIAN_UPPER[(code - 0x80) as usize]),
        0x90..=0x98 => Some(HUNGARIAN_LOWER[(code - 0x90) as usize]),
        _ => None,
    }
}

/// The ROM tokenizer's case folding outside strings (`FOLD_CASE`): `a`-`z`
/// become `A`-`Z`, and both cases of the accented letters become
/// `00H`-`08H`.
fn fold_case(code: u8) -> u8 {
    match code {
        b'a'..=b'z' => code - 0x20,
        0x80..=0x88 | 0x90..=0x98 => code & 0x0F,
        _ => code,
    }
}

fn match_keyword(input: &[u8]) -> Option<(u8, usize)> {
    KEYWORDS.iter().enumerate().find_map(|(index, keyword)| {
        let needle = keyword.as_bytes();
        if input.len() >= needle.len() && input[..needle.len()].eq_ignore_ascii_case(needle) {
            Some((TOKEN_BASE - index as u8, needle.len()))
        } else {
            None
        }
    })
}

fn canonical_token(token: u8) -> u8 {
    match token {
        0xA6 | 0xA5 | 0xA3 => token - 8,
        _ => token,
    }
}

fn detokenize_body(bytes: &[u8]) -> Result<String, BasicError> {
    let mut out = String::new();
    let mut copy = CopyMode::Normal;
    for &byte in bytes {
        // Inside strings, REM and DATA the bytes are characters, even
        // those that are token values elsewhere (ő ú ü ű are 95H-98H, the
        // `)`, `(`, `&` and `+` tokens).
        let literal = match copy {
            CopyMode::Normal => {
                if byte == b'"' {
                    copy = CopyMode::String;
                } else if byte == TOKEN_REM || byte == TOKEN_BASE {
                    copy = CopyMode::Literal;
                } else if byte == TOKEN_DATA {
                    copy = CopyMode::Data { quoted: false };
                }
                false
            }
            CopyMode::String => {
                if byte == b'"' {
                    copy = CopyMode::Normal;
                }
                true
            }
            CopyMode::Data { quoted } => {
                if byte == 0xFD && !quoted {
                    copy = CopyMode::Normal;
                    false
                } else {
                    if byte == b'"' {
                        copy = CopyMode::Data { quoted: !quoted };
                    }
                    true
                }
            }
            CopyMode::Literal => true,
        };
        if let Some(keyword) = keyword_for_token(byte).filter(|_| !literal) {
            out.push_str(keyword);
        } else if let Some(ch) = tvc_char(byte) {
            out.push(ch);
        } else if byte <= 0x08 && !literal {
            // Accented letters outside strings, folded by the tokenizer.
            out.push(HUNGARIAN_UPPER[byte as usize]);
        } else {
            return Err(BasicError::new(
                None,
                format!("unsupported BASIC byte {byte:02X}H"),
            ));
        }
    }
    Ok(out)
}

#[cfg(test)]
#[path = "basic_tests.rs"]
mod tests;
