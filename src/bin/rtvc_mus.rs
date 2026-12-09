//! Compiles a `.mus` song or effects file to rtvc-asm data for its engine:
//! `coding/lib/tvcmus0.inc` (tier0) or `coding/lib/tvc3ch_adsr.inc`
//! (3ch_adsr).

use std::env;
use std::fs;

use rtvc_core::music::{Engine, check, parse};
use rtvc_core::{mus0, mus3};

fn main() {
    if let Err(err) = run() {
        eprintln!("rtvc-mus: {err}");
        std::process::exit(1);
    }
}

fn usage(program: &str) -> String {
    format!(
        "usage: {program} <song.mus> -o <song.inc> [--label NAME] [--engine tier0|3ch_adsr]\n\
         compile a .mus song or effects file for its engine (the song line's\n\
         engine=, or --engine); prints what the engine will not play. The\n\
         label (default SONG) is the song header the player's start call takes"
    )
}

fn run() -> Result<(), String> {
    let args: Vec<String> = env::args().collect();
    let program = args.first().map(String::as_str).unwrap_or("rtvc-mus");
    let mut input = None;
    let mut output = None;
    let mut label = "SONG".to_string();
    let mut engine = None;
    let mut i = 1;
    while i < args.len() {
        let value = |i: usize| args.get(i).cloned().ok_or_else(|| usage(program));
        match args[i].as_str() {
            "-h" | "--help" => {
                println!("{}", usage(program));
                return Ok(());
            }
            "-o" => {
                i += 1;
                output = Some(value(i)?);
            }
            "--label" => {
                i += 1;
                label = value(i)?;
            }
            "--engine" => {
                i += 1;
                let name = value(i)?;
                engine = Some(
                    Engine::from_name(&name).ok_or_else(|| format!("unknown engine `{name}`"))?,
                );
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
    let mut song = parse(&text).map_err(|err| format!("{input}: {err}"))?;
    if let Some(engine) = engine {
        song.engine = engine;
    }
    for warning in check(&song) {
        eprintln!("{input}: warning: {warning}");
    }
    let asm = match song.engine {
        Engine::Tier0 => mus0::emit_asm(&song, &label).map_err(|err| format!("{input}: {err}"))?,
        Engine::Adsr3 => {
            if song.play.is_empty() {
                return Err(format!(
                    "{input}: 3ch_adsr needs a song, not only instruments"
                ));
            }
            let packed = mus3::pack(&mus3::rows_from_song(&song));
            mus3::emit_asm(&packed, &label, mus3::song_bpm(&song))
        }
    };
    fs::write(&output, &asm).map_err(|err| format!("failed to write {output}: {err}"))?;
    println!(
        "{input}: {} ({})",
        asm.lines().next().unwrap_or("").trim_start_matches("; "),
        song.engine.profile().cpu
    );
    Ok(())
}
