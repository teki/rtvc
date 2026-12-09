//! Compiles a Tier 0 song or effects file (`.mus`) to rtvc-asm data for
//! `coding/lib/tvcmus0.inc`.

use std::env;
use std::fs;

use rtvc_core::mus0::{emit_asm, parse};

fn main() {
    if let Err(err) = run() {
        eprintln!("rtvc-mus0: {err}");
        std::process::exit(1);
    }
}

fn usage(program: &str) -> String {
    format!(
        "usage: {program} <song.mus> -o <song.inc> [--label NAME]\n\
         compile a Tier 0 song or effects file to rtvc-asm data for\n\
         tvcmus0.inc; the label (default SONG) is the song header\n\
         MUS0_START takes, and each instrument is LABEL_I_NAME"
    )
}

fn run() -> Result<(), String> {
    let args: Vec<String> = env::args().collect();
    let program = args.first().map(String::as_str).unwrap_or("rtvc-mus0");
    let mut input = None;
    let mut output = None;
    let mut label = "SONG".to_string();
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "-h" | "--help" => {
                println!("{}", usage(program));
                return Ok(());
            }
            "-o" => {
                i += 1;
                output = Some(args.get(i).ok_or_else(|| usage(program))?.clone());
            }
            "--label" => {
                i += 1;
                label = args.get(i).ok_or_else(|| usage(program))?.clone();
            }
            arg if input.is_none() && !arg.starts_with('-') => input = Some(arg.to_string()),
            _ => return Err(usage(program)),
        }
        i += 1;
    }
    let (Some(input), Some(output)) = (input, output) else {
        return Err(usage(program));
    };
    let text =
        fs::read_to_string(&input).map_err(|err| format!("failed to read {input}: {err}"))?;
    let song = parse(&text).map_err(|err| format!("{input}: {err}"))?;
    let asm = emit_asm(&song, &label).map_err(|err| format!("{input}: {err}"))?;
    fs::write(&output, &asm).map_err(|err| format!("failed to write {output}: {err}"))?;
    println!(
        "{input}: {}",
        asm.lines().next().unwrap_or("").trim_start_matches("; ")
    );
    Ok(())
}
