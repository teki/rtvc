//! Compiles a `.mus` song or effects file to rtvc-asm data for its engine:
//! `coding/lib/tvcmus0.inc` (tier0) or `coding/lib/tvc3ch_adsr.inc`
//! (3ch_adsr).

use std::env;
use std::fs;

use rtvc_core::mus_basic::{BasicOptions, basic_lines};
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
         \x20      {program} <song.mus> --basic -o <song.bas> [--line N] [--data-line N] [--engine ...]\n\
         compile a .mus song or effects file for its engine (the song line's\n\
         engine=, or --engine); prints what the engine will not play. The\n\
         label (default SONG) is the song header the player's start call takes.\n\
         --basic writes BASIC lines that load the player and the song and set\n\
         EXT 0 (play), EXT 1 (stop) and EXT 3,N (instrument N as an effect):\n\
         the loader from --line (default 1) goes before the program, the DATA\n\
         from --data-line (default 9000)"
    )
}

fn run() -> Result<(), String> {
    let args: Vec<String> = env::args().collect();
    let program = args.first().map(String::as_str).unwrap_or("rtvc-mus");
    let mut input = None;
    let mut output = None;
    let mut label = "SONG".to_string();
    let mut engine = None;
    let mut basic = None::<BasicOptions>;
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
            "--basic" => basic = Some(basic.unwrap_or_default()),
            "--line" | "--data-line" => {
                let flag = args[i].clone();
                i += 1;
                let number: u16 = value(i)?
                    .parse()
                    .map_err(|_| format!("{flag} takes a line number"))?;
                let options = basic.get_or_insert_with(BasicOptions::default);
                if flag == "--line" {
                    options.start = number;
                } else {
                    options.data = number;
                }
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
    if let Some(options) = basic {
        let export = basic_lines(&song, options).map_err(|err| format!("{input}: {err}"))?;
        let text: String = export.lines.iter().map(|l| format!("{l}\n")).collect();
        fs::write(&output, text).map_err(|err| format!("failed to write {output}: {err}"))?;
        println!(
            "{input}: {} BASIC lines, {} bytes reserved below the program",
            export.lines.len(),
            export.reserved
        );
        return Ok(());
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
