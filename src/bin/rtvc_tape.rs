//! Lists, builds and splits TVC tape images (`.tvt`, TZX 1.20).

use std::env;
use std::fs;
use std::path::{Path, PathBuf};

use rtvc_core::tvc_tape::{TvcTapeFile, encode_tzx, read_tape_files};

fn main() {
    if let Err(err) = run() {
        eprintln!("rtvc-tape: {err}");
        std::process::exit(1);
    }
}

fn usage(program: &str) -> String {
    format!(
        "usage: {program} list <tape.tvt|file.cas>...\n       \
         {program} build <output.tvt> <file.cas|tape.tvt>... [--title TITLE]\n       \
         {program} extract <tape.tvt> [NUMBER] [--out DIR]\n\n\
         build puts every file of the inputs on one tape, in the order given.\n\
         extract writes each file (or file NUMBER, counting from 1) as a .cas\n\
         named after its tape name."
    )
}

fn run() -> Result<(), String> {
    let args = env::args().collect::<Vec<_>>();
    let program = args.first().map(String::as_str).unwrap_or("rtvc-tape");
    let mut rest: Vec<String> = args[1..].to_vec();
    if rest.is_empty() || rest.iter().any(|arg| arg == "-h" || arg == "--help") {
        println!("{}", usage(program));
        return Ok(());
    }
    let title = take_option(&mut rest, "--title", program)?;
    let out_dir = take_option(&mut rest, "--out", program)?;
    let command = rest.remove(0);
    match command.as_str() {
        "list" if !rest.is_empty() => {
            for input in &rest {
                let (files, errors) = read(input)?;
                println!("{input}:");
                for (index, file) in files.iter().enumerate() {
                    println!("  {}. {}", index + 1, file.describe());
                }
                for error in errors {
                    println!("  skipped {error}");
                }
            }
            Ok(())
        }
        "build" if rest.len() >= 2 => {
            let output = rest.remove(0);
            let mut files = Vec::new();
            for input in &rest {
                let (found, errors) = read(input)?;
                for error in errors {
                    eprintln!("rtvc-tape: {input}: skipped {error}");
                }
                files.extend(found);
            }
            fs::write(&output, encode_tzx(&files, title.as_deref()))
                .map_err(|err| format!("failed to write {output}: {err}"))?;
            println!("wrote {} files to {output}", files.len());
            Ok(())
        }
        "extract" if (1..=2).contains(&rest.len()) => {
            let (files, errors) = read(&rest[0])?;
            for error in errors {
                eprintln!("rtvc-tape: {}: skipped {error}", rest[0]);
            }
            let chosen: Vec<&TvcTapeFile> = match rest.get(1) {
                Some(number) => {
                    let index = number
                        .parse::<usize>()
                        .ok()
                        .filter(|n| (1..=files.len()).contains(n))
                        .ok_or_else(|| format!("no file {number}: the tape has {}", files.len()))?;
                    vec![&files[index - 1]]
                }
                None => files.iter().collect(),
            };
            let dir = PathBuf::from(out_dir.unwrap_or_else(|| ".".to_string()));
            for file in chosen {
                let path = dir.join(file.cas_file_name());
                fs::write(&path, file.to_cas())
                    .map_err(|err| format!("failed to write {}: {err}", path.display()))?;
                println!("{}: {}", path.display(), file.describe());
            }
            Ok(())
        }
        _ => Err(usage(program)),
    }
}

fn take_option(
    args: &mut Vec<String>,
    flag: &str,
    program: &str,
) -> Result<Option<String>, String> {
    let Some(at) = args.iter().position(|arg| arg == flag) else {
        return Ok(None);
    };
    if at + 1 >= args.len() {
        return Err(usage(program));
    }
    let value = args.remove(at + 1);
    args.remove(at);
    Ok(Some(value))
}

fn read(path: &str) -> Result<(Vec<TvcTapeFile>, Vec<String>), String> {
    let data = fs::read(path).map_err(|err| format!("failed to read {path}: {err}"))?;
    let name = Path::new(path)
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or(path);
    read_tape_files(name, &data).map_err(|err| format!("{path}: {err}"))
}
