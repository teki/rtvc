//! Times whole TVC frames from a snapshot, as the web player runs them.
//!
//! `cargo run --release --example frame_bench -- <snapshot> [frames] [fast-frame|interleaved]`

use std::time::Instant;

use rtvc_core::emu::{Emu, MachineType};
use rtvc_core::machine::VidModel;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let path = args
        .get(1)
        .expect("usage: frame_bench <snapshot> [frames] [model]");
    let frames: u32 = args
        .get(2)
        .map_or(2000, |n| n.parse().expect("frame count"));
    let model = match args.get(3).map(String::as_str) {
        Some("interleaved") => Some(VidModel::Interleaved),
        Some("fast-frame") => Some(VidModel::FastFrame),
        None => None,
        Some(other) => panic!("unknown video model {other}"),
    };
    let data = std::fs::read(path).expect("read snapshot");

    let mut emu = Emu::new(MachineType::all_types()[0]);
    emu.load_roms();
    emu.load_snapshot(&data).expect("load snapshot");
    if let Some(model) = model {
        emu.set_vid_model(model);
    }
    emu.running = true;

    for _ in 0..100 {
        emu.tick();
        emu.take_audio_samples();
    }
    let started = Instant::now();
    for _ in 0..frames {
        emu.tick();
        emu.take_audio_samples();
    }
    let per_frame = started.elapsed().as_secs_f64() * 1000.0 / f64::from(frames);
    println!("{per_frame:.3} ms/frame ({:?})", emu.vid_model());
}
