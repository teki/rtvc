//! Packs a song in Szalontai's `3ch_adsr` row format (`DB` rows, as written
//! by `SIDDumpTVC`) into the block format of `coding/lib/tvc3ch_adsr.inc`.

use std::env;
use std::fs;

use rtvc_core::mus3::{emit_asm, pack, parse_rows, rows_from_codes, unpack_channel};

fn main() {
    if let Err(err) = run() {
        eprintln!("rtvc-mus3: {err}");
        std::process::exit(1);
    }
}

fn usage(program: &str) -> String {
    format!(
        "usage: {program} <song.(txt|bin)> -o <song.inc> [--label NAME]\n\
         pack DB rows in the 3ch_adsr format (SKIP, MUTE, notes, FRQINCxx,\n\
         FRQDECxx, ADSRxx, LOOP), or the same codes as bytes in a .bin file,\n\
         into per-channel blocks and order lists;\n\
         the output is rtvc-asm source whose label (default SONG) is the\n\
         header MUS3_START takes in HL"
    )
}

fn run() -> Result<(), String> {
    let args: Vec<String> = env::args().collect();
    let program = args.first().map(String::as_str).unwrap_or("rtvc-mus3");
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
    let bytes = fs::read(&input).map_err(|err| format!("failed to read {input}: {err}"))?;
    let rows = if input.to_ascii_lowercase().ends_with(".bin") {
        rows_from_codes(&bytes)
    } else {
        parse_rows(&String::from_utf8_lossy(&bytes))
    }
    .map_err(|err| format!("{input}: {err}"))?;
    let song = pack(&rows);
    for (ch, channel) in song.channels.iter().enumerate() {
        let played = unpack_channel(channel, rows.len());
        if let Some(row) = (0..rows.len()).find(|&r| played[r] != rows[r][ch]) {
            return Err(format!(
                "internal error: channel {} differs at row {}",
                ch + 1,
                row + 1
            ));
        }
    }
    fs::write(&output, emit_asm(&song, &label, 500))
        .map_err(|err| format!("failed to write {output}: {err}"))?;
    println!(
        "{input}: {} rows, {} bytes unpacked -> {} bytes packed",
        rows.len(),
        rows.iter()
            .map(|r| r.iter().map(|c| c.prefixes.len() + 1).sum::<usize>())
            .sum::<usize>(),
        song.size()
    );
    Ok(())
}
