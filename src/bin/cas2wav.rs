//! Renders TVC tape files as an 8-bit mono WAV for a real TVC's cassette
//! input: one or more `.cas` files, or a `.tvt`/`.tzx` image.

use std::env;
use std::fs;
use std::path::Path;

use rtvc_core::tvc_tape::{
    TvcTapeFile, WAV_SAMPLE_RATE, encode_tzx, read_tape_files, tape_edges, wav_bytes, wav_samples,
};
use rtvc_core::tzx::Tape;

fn main() {
    if let Err(err) = run() {
        eprintln!("rtvc-cas2wav: {err}");
        std::process::exit(1);
    }
}

fn usage(program: &str) -> String {
    format!(
        "usage: {program} <input.cas|input.tvt>... <output.wav> [--name NAME]\n       \
         {program} <input.cas> <output.wav> [tape-name]\n\n\
         Several .cas files go on one tape in the order given. The tape name of\n\
         a .cas file is its file name; --name (or the old third argument) sets\n\
         it for a single .cas."
    )
}

fn run() -> Result<(), String> {
    let args = env::args().collect::<Vec<_>>();
    let program = args.first().map(String::as_str).unwrap_or("rtvc-cas2wav");
    let mut rest: Vec<String> = args[1..].to_vec();
    if rest.iter().any(|arg| arg == "-h" || arg == "--help") {
        println!("{}", usage(program));
        return Ok(());
    }
    let mut name = None;
    if let Some(at) = rest.iter().position(|arg| arg == "--name") {
        if at + 1 >= rest.len() {
            return Err(usage(program));
        }
        name = Some(rest.remove(at + 1));
        rest.remove(at);
    }
    // The old form: `<input.cas> <output.wav> <tape-name>`.
    if name.is_none()
        && rest.len() == 3
        && rest[1].to_lowercase().ends_with(".wav")
        && !rest[2].to_lowercase().ends_with(".wav")
    {
        name = rest.pop();
    }
    if rest.len() < 2 {
        return Err(usage(program));
    }
    let output = rest.pop().unwrap();
    let inputs = rest;

    let tape = build_tape(&inputs, name.as_deref())?;
    let samples = wav_samples(&tape_edges(&tape));
    let output_path = Path::new(&output);
    fs::write(output_path, wav_bytes(&samples))
        .map_err(|err| format!("failed to write {}: {err}", output_path.display()))?;

    println!(
        "wrote {} samples ({:.2}s) to {}",
        samples.len(),
        samples.len() as f64 / WAV_SAMPLE_RATE as f64,
        output_path.display()
    );
    Ok(())
}

/// One TZX image as it is; otherwise every file of every input on one tape.
fn build_tape(inputs: &[String], name: Option<&str>) -> Result<Tape, String> {
    let read = |path: &str| fs::read(path).map_err(|err| format!("failed to read {path}: {err}"));
    if name.is_some() && (inputs.len() != 1 || !inputs[0].to_lowercase().ends_with(".cas")) {
        return Err("--name needs exactly one .cas input".to_string());
    }
    if let [input] = inputs {
        let data = read(input)?;
        if data.starts_with(b"ZXTape!") {
            return Tape::parse(&data);
        }
        if let Some(name) = name {
            let file =
                TvcTapeFile::from_cas(name, &data).map_err(|err| format!("{input}: {err}"))?;
            return Tape::parse(&encode_tzx(&[file], None));
        }
    }
    let mut files = Vec::new();
    for input in inputs {
        let (found, errors) =
            read_tape_files(input, &read(input)?).map_err(|err| format!("{input}: {err}"))?;
        for error in errors {
            eprintln!("rtvc-cas2wav: {input}: skipped {error}");
        }
        files.extend(found);
    }
    if files.is_empty() {
        return Err("no TVC files in the input".to_string());
    }
    Tape::parse(&encode_tzx(&files, None))
}
