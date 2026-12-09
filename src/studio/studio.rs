//! Builds for the IDE panes: a `.bas` or `.asm` file in a [`FileStore`]
//! becomes TVC CAS bytes, ready to write beside the source or to inject.

use std::fmt;

use crate::asm::{
    AsmFileKind, AsmFiles, assemble_program_with, render_rtvc_asm_v1, tvc_cas_payload,
};
use crate::basic::tokenize_program;
use crate::cas::{TVC_CAS_LOAD_ADDR, TVC_CAS_TYPE_BASIC, encode_tvc_cas};
use crate::files::{self, FileStore};

/// What the IDE does with a file, by extension.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SourceKind {
    Basic,
    Asm,
    /// Edited as text, not built.
    Text,
    /// `.gfx` image source, edited in the image editor and read by `INCGFX`.
    Image,
    /// `.sfx` sound effects, edited in the sound editor and read by `INCSFX`.
    Sound,
    /// `.mus` songs, edited as text and played from the IDE.
    Music,
    /// Shown as information only.
    Binary,
}

impl SourceKind {
    pub fn of(name: &str) -> Self {
        let ext = name
            .rsplit_once('.')
            .map(|(_, ext)| ext.to_ascii_lowercase())
            .unwrap_or_default();
        match ext.as_str() {
            "bas" => Self::Basic,
            "asm" | "inc" | "z80" => Self::Asm,
            "gfx" => Self::Image,
            "sfx" => Self::Sound,
            "mus" => Self::Music,
            "cas" | "dsk" | "bin" | "rom" | "zip" | "rtvcsnap" | "png" | "wav" => Self::Binary,
            _ => Self::Text,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Basic => "BASIC",
            Self::Asm => "ASM",
            Self::Text => "Text",
            Self::Image => "Image",
            Self::Sound => "Sound",
            Self::Music => "Music",
            Self::Binary => "Binary",
        }
    }

    /// Whether the IDE has an editor for it besides the text editor.
    pub fn has_editor(self) -> bool {
        matches!(self, Self::Image | Self::Sound | Self::Music)
    }

    pub fn buildable(self) -> bool {
        matches!(self, Self::Basic | Self::Asm)
    }
}

/// A build error. `file` is the root path of the file it belongs to (an
/// included file for some ASM errors), `line` is 1-based.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BuildError {
    pub file: String,
    pub line: Option<usize>,
    pub message: String,
}

impl fmt::Display for BuildError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let name = files::file_name(&self.file);
        match self.line {
            Some(line) => write!(f, "{name}:{line}: {}", self.message),
            None => write!(f, "{name}: {}", self.message),
        }
    }
}

#[derive(Clone, Debug)]
pub struct BuildOutput {
    /// A TVC CAS image that `RUN`s the program.
    pub cas: Vec<u8>,
    /// `rtvc-asm-v1` TOML for ASM builds.
    pub symbols: Option<String>,
    /// The program's labels by address, for the debugger: the ASM symbols
    /// whose value lies in the assembled code. Empty for BASIC.
    pub labels: Vec<(u16, String)>,
}

/// Symbols inside the assembled code, so an `EQU` constant is not shown as
/// a label at a low address.
fn program_labels(program: &crate::asm::AssembledProgram) -> Vec<(u16, String)> {
    let inside = |addr: u16| {
        program.segments.iter().any(|segment| {
            (segment.addr..segment.addr.wrapping_add(segment.bytes.len() as u16)).contains(&addr)
        })
    };
    let mut labels: Vec<(u16, String)> = program
        .symbols
        .iter()
        .filter(|(_, addr)| inside(**addr))
        .map(|(name, &addr)| (addr, name.clone()))
        .collect();
    labels.sort();
    labels
}

/// Root paths of the files Build writes beside `path`.
pub fn output_paths(path: &str) -> (String, String) {
    let stem = match path.rsplit_once('.') {
        Some((stem, _)) if !stem.ends_with('/') && !stem.is_empty() => stem,
        _ => path,
    };
    (format!("{stem}.cas"), format!("{stem}.toml"))
}

/// Builds `source`, the text of the root file `path`. ASM `INCLUDE`,
/// `INCBIN` and `IMPORT` read from `files`, relative to the including file.
pub fn build(files: &dyn FileStore, path: &str, source: &str) -> Result<BuildOutput, BuildError> {
    let error = |line, message: String| BuildError {
        file: path.to_string(),
        line,
        message,
    };
    match SourceKind::of(path) {
        SourceKind::Basic => {
            let payload = tokenize_program(source).map_err(|err| error(err.line, err.message))?;
            Ok(BuildOutput {
                cas: encode_tvc_cas(&payload, TVC_CAS_TYPE_BASIC, 0x00, 0),
                symbols: None,
                labels: Vec::new(),
            })
        }
        SourceKind::Asm => {
            let reader = StoreFiles { files };
            let program = assemble_program_with(source, 0, path, Some(&reader)).map_err(|err| {
                BuildError {
                    file: err.file().unwrap_or(path).to_string(),
                    line: err.line(),
                    message: err.message().to_string(),
                }
            })?;
            let payload =
                tvc_cas_payload(&program, None).map_err(|message| error(None, message))?;
            Ok(BuildOutput {
                cas: encode_tvc_cas(&payload, TVC_CAS_TYPE_BASIC, 0xFF, TVC_CAS_LOAD_ADDR),
                symbols: Some(render_rtvc_asm_v1(path, 0, &program)),
                labels: program_labels(&program),
            })
        }
        kind => Err(error(
            None,
            format!(
                "{} files are not built; Run and Build take .bas and .asm",
                kind.label()
            ),
        )),
    }
}

/// Assembler file access over the root folder. Paths are relative to the
/// including file's folder; a leading `/` starts at the root.
struct StoreFiles<'a> {
    files: &'a dyn FileStore,
}

impl AsmFiles for StoreFiles<'_> {
    fn read(&self, path: &str, from: &str, kind: AsmFileKind) -> Result<(String, Vec<u8>), String> {
        let wanted = resolve(files::parent(from), path)
            .ok_or_else(|| format!("'{path}' is outside the root folder"))?;
        match self.files.read(&wanted) {
            Ok(bytes) => Ok((wanted, bytes)),
            Err(err) => match crate::music_play::library_file(path) {
                // The music players are built in.
                Some(text) if kind == AsmFileKind::Source => {
                    Ok((path.to_string(), text.as_bytes().to_vec()))
                }
                _ => Err(format!("cannot read '{path}' ({wanted}): {err}")),
            },
        }
    }
}

/// `path` as written in a file in `dir`, as a normalized root path: `..`
/// steps up, a leading `/` starts at the root. `None` when it leaves the
/// root or is not a valid path.
pub fn resolve(dir: &str, path: &str) -> Option<String> {
    let mut parts: Vec<&str> = Vec::new();
    let path = match path.strip_prefix(['/', '\\']) {
        Some(rooted) => rooted,
        None => {
            parts.extend(dir.split('/').filter(|part| !part.is_empty()));
            path
        }
    };
    for part in path.split(['/', '\\']) {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            _ => parts.push(part),
        }
    }
    files::normalize(&parts.join("/"))
        .ok()
        .filter(|path| !path.is_empty())
}

#[cfg(test)]
#[path = "studio_tests.rs"]
mod tests;
