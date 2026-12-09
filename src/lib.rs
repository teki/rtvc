#[cfg(all(feature = "web-vid-simple", feature = "web-vid-realistic"))]
compile_error!("features `web-vid-simple` and `web-vid-realistic` are mutually exclusive");

#[path = "emulator/asm.rs"]
pub mod asm;
#[path = "emulator/basic.rs"]
pub mod basic;
#[path = "emulator/bus.rs"]
pub mod bus;
#[path = "emulator/cas.rs"]
pub mod cas;
#[path = "emulator/cpc.rs"]
pub mod cpc;
#[path = "emulator/cpc_vid.rs"]
pub mod cpc_vid;
#[path = "emulator/crtc.rs"]
pub mod crtc;
#[path = "emulator/devices.rs"]
pub mod devices;
#[path = "emulator/disasm.rs"]
pub mod disasm;
#[path = "emulator/dsk.rs"]
pub mod dsk;
#[path = "emulator/expansion.rs"]
pub mod expansion;
#[path = "emulator/fd1793.rs"]
pub mod fd1793;
#[path = "emulator/files.rs"]
pub mod files;
#[path = "emulator/gfx.rs"]
pub mod gfx;
#[path = "emulator/hbf.rs"]
pub mod hbf;
#[path = "emulator/host_file.rs"]
pub mod host_file;
#[path = "emulator/instruction_trace.rs"]
pub mod instruction_trace;
#[path = "emulator/key.rs"]
pub mod key;
#[path = "emulator/log.rs"]
pub mod log;
#[path = "emulator/machine.rs"]
pub mod machine;
#[path = "emulator/machine_type.rs"]
pub mod machine_type;
#[path = "emulator/mmu.rs"]
pub mod mmu;
#[path = "emulator/mus0.rs"]
pub mod mus0;
#[path = "emulator/mus3.rs"]
pub mod mus3;
#[path = "emulator/mus_basic.rs"]
pub mod mus_basic;
#[path = "emulator/mus_import.rs"]
pub mod mus_import;
#[path = "emulator/music.rs"]
pub mod music;
#[path = "emulator/music_play.rs"]
pub mod music_play;
#[path = "emulator/sfx.rs"]
pub mod sfx;
#[path = "emulator/snapshot.rs"]
pub mod snapshot;
#[path = "emulator/sound.rs"]
pub mod sound;
#[path = "emulator/tape.rs"]
pub mod tape;
#[path = "emulator/tvc.rs"]
pub mod tvc;
#[path = "emulator/tvc_snapshot.rs"]
pub mod tvc_snapshot;
#[path = "emulator/tvc_tape.rs"]
pub mod tvc_tape;
#[path = "emulator/tvc_vid.rs"]
pub mod tvc_vid;
#[path = "emulator/tzx.rs"]
pub mod tzx;
#[path = "emulator/z80.rs"]
pub mod z80;
#[path = "emulator/z80_bus_cycles.rs"]
pub mod z80_bus_cycles;
#[path = "emulator/z80_state.rs"]
pub mod z80_state;
#[path = "emulator/zx82.rs"]
pub mod zx82;

#[cfg(any(feature = "native", feature = "wasm-full"))]
#[path = "ui/app_state.rs"]
pub mod app_state;

#[cfg(any(feature = "native", feature = "wasm-full"))]
#[path = "ui/audio.rs"]
pub mod audio;

#[cfg(any(feature = "native", feature = "wasm-full"))]
#[path = "emulator/emu.rs"]
pub mod emu;

#[cfg(any(feature = "native", feature = "wasm-full"))]
#[path = "ui/file_manager.rs"]
pub mod file_manager;

#[cfg(any(feature = "native", feature = "wasm-full"))]
#[path = "ui/gfx_editor.rs"]
pub mod gfx_editor;
#[cfg(any(feature = "native", feature = "wasm-full"))]
#[path = "ui/ide.rs"]
pub mod ide;
#[cfg(any(feature = "native", feature = "wasm-full"))]
#[path = "ui/mus_editor.rs"]
pub mod mus_editor;
#[cfg(any(feature = "native", feature = "wasm-full"))]
#[path = "ui/music_pane.rs"]
pub mod music_pane;
#[cfg(any(feature = "native", feature = "wasm-full"))]
#[path = "ui/sfx_editor.rs"]
pub mod sfx_editor;

#[cfg(any(feature = "native", feature = "wasm-full"))]
#[path = "ui/project.rs"]
pub mod project;

#[cfg(any(feature = "native", feature = "wasm-full"))]
#[path = "studio/studio.rs"]
pub mod studio;

#[cfg(any(feature = "native", feature = "wasm-full"))]
#[path = "ui/ui.rs"]
pub mod ui;

#[cfg(any(feature = "native", feature = "wasm-full"))]
#[path = "debugger/debug_ui.rs"]
pub mod debug_ui;

#[cfg(any(feature = "native", feature = "wasm-full"))]
#[path = "debugger/frame_history.rs"]
pub mod frame_history;

#[cfg(any(feature = "native", feature = "wasm-full"))]
#[path = "ui/workspace.rs"]
pub mod workspace;

#[cfg(all(feature = "native", not(target_arch = "wasm32")))]
#[path = "debugger/debugger.rs"]
pub mod debugger;

#[cfg(any(feature = "wasm", feature = "wasm-full"))]
#[path = "emulator/wasm.rs"]
pub mod wasm;
