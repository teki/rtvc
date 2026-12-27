---
name: development
description: How to build, run, test, and benchmark the TVC emulator in Rust
---

# TVC Emulator Development & Testing

This skill provides step-by-step instructions and references for compiling, executing, and validating the `rtvc` emulator.

## Commands

### Compilation and Execution

- **Build the native emulator binary:**
  ```bash
  cargo build
  ```
  - The native emulator does not compile C80. The compiler is a separate
    workspace crate: `cargo run -p rtvc-c80`.
  - The Windows MSVC `rtvc` executable is linked with an 8 MiB stack by [build.rs](../../../build.rs); keep this setting when changing startup allocation patterns because the emulator state can overflow the platform's default debug-build stack.
  - On Linux, the native audio backend uses `cpal` and may require ALSA development files such as `libasound2-dev` on Debian/Ubuntu or `alsa-lib-devel` on Fedora.
- **Run the main emulator binary (opens egui window):**
  ```bash
  cargo run --bin rtvc
  ```
  To start a given machine already at the BASIC prompt (fast boot, warped;
  neither flag is saved):
  ```bash
  cargo run --bin rtvc -- --machine 64kplus,tvc12,ex0:vtdos12 --fast-boot
  ```
  - Machine ids are comma separated: model (`64k`, `64kplus`), ROM (`tvc12`,
    `tvc22`), `ex<slot>:<card>`, `cart:<stem>`. The old `+` form
    (`64k+tvc12+ex0:vtdos12`) still parses.
  - In tests, `Emu::boot_to_prompt(machine)` gives a clean booted machine in
    about 50 frames (`GAMEBASE_MACHINE`, `DEV_BOOT_MACHINE`); there are no
    boot snapshot fixtures to regenerate.
  To mount a disk, mount a tape, or inject a tape directly on startup:
  ```bash
  cargo run --bin rtvc -- -d path/to/disk.dsk
  cargo run --bin rtvc -- -t path/to/tape.cas
  cargo run --bin rtvc -- -i path/to/tape.cas
  cargo run --bin rtvc -- path/to/game.z80
  ```
  - Place ROM files (`TVC12_D3.64K`, `TVC12_D4.64K`, `TVC12_D7.64K`) in `roms/` for the TVC to boot.
  - Use the Machine menu to run/pause, reset and select the video model.
    Machine > Machine settings... holds what needs a reboot: TVC, Zx82 or
    CPC 464 (shown in the Developer view, or while a Zx82/CPC is active), a TVC
    preset, memory, system ROM, a `roms/*.crt` cartridge, the card in each
    expansion slot (HBF or host files) and the device after reset.
  - The host file card serves BASIC `LOAD`/`SAVE` from the host folder: the
    open IDE project's folder, else `A` in the root folder (or a legacy
    absolute `host_file_dir`).
  - Use View > Developer view (Ctrl+`) to enable docking. View > Panes
    opens or closes panes; View > Layout > Debug and IDE reset the
    arrangement to a preset.
  - In the Developer view, click the Screen pane to route keyboard input to the active machine;
    press Escape or click another UI area to release capture. The Play view keeps
    the existing direct keyboard behavior.
  - Use View > Layout > Debug for the integrated CPU, disassembly, memory,
    breakpoint, ROM-symbol, event, screen, and IO-log arrangement. Individual
    debugger panes are available under View > Panes.
  - Debugger addresses are hexadecimal. Disassembly follows PC by default.
    TVC and Zx82 expose mapped CPU memory; TVC additionally exposes raw
    RAM/video/ROM banks, BASIC 1.2 symbols, trace landmarks, and IO logs.
  - A `.z80` positional argument or **File > Load State** switches to Zx82 and
    restores a plain Spectrum 48K state. TCP `read_memory`, `write_memory`,
    disassembly, breakpoints, stepping, key input, and screenshots operate on
    the active machine.
    ```bash
    cargo run --bin rtvc -- --headless --port 8080 path/to/game.z80
    python3 scripts/rtvc_debug.py --port 8080
    ```
    `video` (TCP `video_state`) shows the TVC CRTC registers, the TV model's
    sync lock and periods, and synced/unsynced frame counters; `stats` adds
    the counters. Use it when a program shows the lost-sync stripes.
    To advance time in a script, prefer `frames <count>` (TCP
    `{"cmd":"run_frames","count":250}`) to sleeping: it runs exactly that
    many frames at full host speed (about 30x real time) and replies when done.
    For deterministic automation, `key_press <keycode> <duration_frames>` (or
    `kp`) holds a key for the requested number of 50 Hz emulator frames. The
    equivalent TCP request is
    `{"cmd":"key_press","key":49,"duration":3}`.
  - Use `trace start [capacity] [beam]`, `trace stop`, `trace status`,
    `trace clear`, and `trace list [count] [ports]` in `scripts/rtvc_debug.py`
    to capture a bounded instruction trace. Entries include pre-instruction Z80
    state, opcode bytes, TVC mapper values, and memory/port writes; `beam`
    adds the CRTC beam and selected register, and `ports` lists only port
    writes. The JSON protocol uses the corresponding `instruction_trace_*`
    command names; page long traces with `after_sequence` while paused.
    For raster bugs: pause, `run_frames` up to the glitch with a `beam` trace
    running, then list `port_writes_only` entries plus `interrupt_accepted`
    ones to see each CRTC write and cursor interrupt against the beam.
  - Use the File menu to write/read `.rtvcsnap.zip` snapshots, load tape/disk files via open file dialog, and save the current framebuffer as a 4:3 PNG (`768x576`).
  - Snapshots work on the TVC, Zx82, and CPC 464; loading one (menu, drop,
    positional argument, or TCP `load_snapshot`) switches to the machine it
    was saved on. `cargo test --lib snapshot_round_trip` checks that restored
    Zx82 and CPC machines run on identically.
  - Use the Devices panel (menu bar or status bar) to insert tapes and disks, inject tapes and choose the active LOAD/SAVE device. A click on a file inserts it at once; the panel stays open.
  - Gamebase launches boot a clean TVC 1.2 VT-DOS machine (`GAMEBASE_MACHINE`) to the BASIC prompt with `Emu::boot_to_prompt`, attach or inject the selected media, start emulation, and type `RUN` for CAS or `LOAD "*"` for DSK.
  - Dropping a CAS, DSK, or ZIP onto the native or full web window uses the same Gamebase launch path; dropped `.rtvcsnap`, `.rtvcsnap.zip`, and `.z80` files load as states. `cargo test --lib dropped` covers the classification.
  - The bottom status bar shows the active LOAD/SAVE device (click it for the Devices panel) with its media, another device only while its motor runs, run state, FPS, ROM state, audio status, and recent file status, plus a Reset button in the bottom right corner.
  - Native emulator preferences are stored in `rtvc.toml`, checked in the
    current working directory first and then beside the executable. The
    versioned dock layout is stored separately in `rtvc-workspace.json` beside
    the active config.
  - PAL 4:3 display aspect ratio is applied to the framebuffer.

- **Fast optimized build for edit-run iteration:**
  ```bash
  cargo build --profile fast
  ./target/fast/rtvc
  ```
  - The `fast` profile inherits release but turns LTO off (`lto = false` would keep thin-local LTO) and compiles this crate in 256 codegen units, so with `--bin rtvc` an edit rebuilds in about 2 s. With interleaved video the emulator takes roughly 25-40% longer per frame than `--release`, still under 1 ms.
  - Use it for development, tests included: `cargo test --profile fast --lib` rebuilds in about 2 s after an edit and runs the whole library suite in about 35 s.
  - Use `--release` for benchmarks, releases, and tools whose `target/release/` path scripts depend on (e.g. `rtvc-asm` in the ROM listing checks). Add `--bin <name>` to skip linking the other binaries.

- **Profile the native emulator with samply:**
  ```bash
  cargo build --profile profiling --bin rtvc
  samply record ./target/profiling/rtvc
  ```
  - Uses sampling instead of compile-time instrumentation.
  - The `profiling` profile inherits release optimizations, keeps debug info, and disables release symbol stripping so samply can resolve Rust symbols.
  - Keep ROM files in `roms/` as for normal native runs.

- **Run the experimental Zx82 core:**
  ```bash
  cargo run --bin zx82
  ```
  - Loads `roms/48.rom` as a 16 KiB ZX Spectrum 48K ROM.
  - The standalone runner currently implements fixed 48K memory, ULA port
    decode, frame interrupts, the Spectrum keyboard matrix, and full-frame
    bitmap/attribute rendering.
  - Full frame draws the picture at the frame interrupt; Interleaved draws
    it line by line, so border effects such as tape loading stripes show.
  - Keyboard input follows the Spectrum layout. In BASIC keyword mode, press
    `P` once for `PRINT`. Host Shift maps to Caps Shift; Ctrl or Alt maps to
    Symbol Shift. Backspace maps to Caps Shift+0.
  - Load a 48K `.z80` snapshot through the **Load Z80** button or directly:
    ```bash
    cargo run --bin zx82 -- path/to/game.z80
    ```
  - Z80 snapshot versions 1, 2, and 3 are accepted in compressed or
    uncompressed form when they describe a plain Spectrum 48K.
  - Generate a boot screenshot without opening a window:
    ```bash
    cargo run --bin zx82 -- --headless --frames 100 --screenshot /tmp/zx82.png
    ```

- **Run the experimental CPC 464 core:**
  ```bash
  cargo run --bin rtvc -- --cpc
  ```
  - Needs `roms/CPC_OS_464.ROM` and `roms/CPC_BASIC_1.0.ROM`; in Developer
    Workspace, Machine > Machine settings > System > CPC 464 switches to it. No audio or disk.
  - Load a CDT tape: `cargo run --bin rtvc -- --cpc --tape game.cdt`, then
    type `RUN"`, press Enter and any key. The Spectrum equivalent is
    `--zx82 --tape game.tap` (TAP or TZX) and `LOAD ""` (`J`, then
    Symbol Shift+`P` twice); the tape starts when the ROM loader runs.
  - Check a real CDT at full speed, with PPM screenshots every 500 frames:
    ```bash
    CPC_TEST_TAPE=game.cdt CPC_TEST_OUT=/tmp/cpc cargo test --release --lib -- --ignored loads_tape
    ```
  - The status bar's Warp checkbox (enabled while a TVC, CPC, or Spectrum
    tape is loading) runs at full host speed until the load finishes.
    The TCP debugger and headless mode honor it too: in
    `scripts/rtvc_debug.py`, `warp on` then `warp wait` (after typing the
    load command) returns when the load has finished.
  - Check a real Spectrum tape at full speed, logging tape progress, playing,
    and loader state every 250 frames:
    ```bash
    ZX_TEST_TAPE=game.tap cargo test --release --lib -- --ignored zx_loads_tape --nocapture
    ```
  - `cargo test --lib tzx` covers TZX/TAP parsing and player timing;
    `cargo test --lib rom_ld_bytes` loads a TAP block through the Spectrum
    ROM loader.
  - `--cpc --headless --port 8080` exposes it to the TCP debugger, so
    `key press`/`screenshot` in `scripts/rtvc_debug.py` drive it headlessly.
  - `cargo test --lib cpc` covers CRTC frame/interrupt timing, keyboard reads
    through the PPI and AY latch, ROM mapping, and (when the ROMs are present)
    booting to BASIC and running a typed `POKE`.

- **Check the lightweight WASM library build:**
  ```bash
  rustup target add wasm32-unknown-unknown
  cargo check --lib --no-default-features --features wasm,web-vid-simple --target wasm32-unknown-unknown
  ```
  - The `wasm` feature exposes [src/emulator/wasm.rs](../../../src/emulator/wasm.rs) through `wasm-bindgen`.
  - `web-vid-simple` is retained as a compatibility build selector.
  - Lightweight WASM constructors default to `VidModel::FastFrame`.
  - This build intentionally excludes the native `egui`/`eframe` UI stack and the zipped-disk filesystem helper.
  - JavaScript should render the returned framebuffer bytes to a browser canvas.

- **Check the alternate compatibility WASM feature build:**
  ```bash
  cargo check --lib --no-default-features --features wasm,web-vid-realistic --target wasm32-unknown-unknown
  ```
  - `web-vid-realistic` is mutually exclusive with `web-vid-simple`, but does not change the constructor default.
  - Browser callers select `VidModel::Interleaved` at runtime through `setVidModel("interleaved")`.

- **Bundle a lightweight web snapshot upload:**
  ```bash
  cargo install wasm-bindgen-cli --version 0.2.130
  cargo bundle-web path/to/game.rtvcsnap
  # or:
  cargo xtask bundle-web path/to/game.rtvcsnap
  ```
  - Builds the small `wasm,web-vid-simple` target.
  - Emits a static bundle under `dist/<snapshot-name>-web/`.
  - See [info/rtvc.md](../../../info/rtvc.md#snapshot-format) for snapshot format and bundle details.

- **Bundle a lightweight web skeleton without an embedded snapshot:**
  ```bash
  cargo xtask bundle-web-skeleton
  # or choose an output directory:
  cargo xtask bundle-web-skeleton dist/rtvc-snapshot-player
  ```
  - Runs the bundler and builds the small `wasm,web-vid-simple` target with the optimized Cargo release profile.
  - Emits a static snapshot player under `dist/rtvc-web-skeleton/` by default.
  - Users can copy `snapshot.rtvcsnap.zip` or `snapshot.rtvcsnap` beside `index.html` and serve the directory with any static web server.

- **Build and bundle the full egui web application:**
  ```bash
  cargo check --lib --no-default-features --features wasm-full --target wasm32-unknown-unknown
  cargo xtask bundle-web-full
  # or choose an output directory:
  cargo xtask bundle-web-full package/web-full
  ```
  - Runs the bundler and builds the `wasm-full` feature with the complete egui/eframe emulator UI using the optimized Cargo release profile.
  - Emits a static application under `dist/rtvc-web-full/` by default.
  - Browser audio uses an `AudioWorklet`; the audio context resumes after user interaction.
  - Recent tape and disk bytes are stored in IndexedDB (`recent-media`), and
    root folder files in the `files` store (database version 2). Small UI
    preferences remain in `localStorage`; the developer workspace uses the
    `rtvc_workspace_v1` key.
  - To test an IndexedDB upgrade, serve the bundle (`web-full` in
    `.claude/launch.json`), open a 404 page on the same origin so the app
    holds no connection, delete and reseed the `rtvc` database at the old
    version from the console, then load the app.
  - Browser keyboard input uses DOM `KeyboardEvent.code` for key identity and `KeyboardEvent.key` for layout-aware character mapping, including AltGr.
  - Serve the output directory over HTTP; opening `index.html` directly with `file://` is not supported.
  - [.cargo/config.toml](../../../.cargo/config.toml) sets an 8 MiB stack for `wasm32-unknown-unknown`. Without it the page stays blank and `new WebHandle()` reports `memory access out of bounds`. A `RUSTFLAGS` environment variable replaces config rustflags, so include `-C link-arg=-zstack-size=8388608` when overriding it.
  - `xtask` reads WASM from `./target`; if `CARGO_TARGET_DIR` points elsewhere, the bundle silently reuses a stale `target/wasm32-unknown-unknown/release/rtvc_core.wasm`.

- **Serve the web emulator / docs website locally:**
  On macOS / Linux:
  ```bash
  python scripts/serve_docs.py
  ```
  On Windows:
  ```cmd
  scripts\serve_docs.bat
  ```
  - Serves the `docs/` directory on an available port (defaulting to 8000).
  - Automatically opens the web emulator in the default web browser.
  - Automatically handles MIME mapping (crucial for WebAssembly on Windows) and disables browser caching.

- **Build release packages on GitHub Actions:**
  ```bash
  git tag v0.1.0
  git push origin v0.1.0
  ```
  - The release workflow builds `rtvc.exe` on `windows-latest`, a macOS x64 binary on `macos-15-intel`, a macOS Apple Silicon binary on `macos-15`, and Linux x64/arm64 binaries on `ubuntu-22.04` and `ubuntu-22.04-arm` (the older Ubuntu keeps the glibc requirement at 2.35).
  - Release builds use LTO, one codegen unit, stripped symbols, and `panic = "abort"` to keep binaries smaller. Windows, macOS, and Linux command-line tools are built separately with `--no-default-features --features cli-tools` so they do not include the native UI/audio dependency set.
  - It uploads `rtvc-windows-x64.zip`, `rtvc-macos-x64.zip`, `rtvc-macos-arm64.zip`, `rtvc-linux-x64.tar.gz`, and `rtvc-linux-arm64.tar.gz`.
  - The GitHub release body is extracted from the matching `## v<version>` section in `CHANGES.md`.
  - The Windows archive expands to an `rtvc-windows-x64/` directory containing `rtvc.exe`, `rtvc-dsk.exe`, `rtvc-asm.exe`, `rtvc-basic.exe`, `rtvc-tocas.exe`, `rtvc-disasm.exe`, `rtvc-cas2wav.exe`, `rtvc-tape.exe`, `rtvc-tap2toml.exe`, English and Hungarian READMEs and complete `info/` documentation trees, `LICENSE`, `roms/`, `progs/`, and `web/`.
  - Each macOS archive expands to an architecture-named directory containing the ad hoc signed `RTVC.app`, individually ad hoc signed command-line tools under `bin/`, English and Hungarian READMEs and complete `info/` documentation trees, and `LICENSE`. The release workflow does not use paid Developer ID signing or notarization, so users may need to remove the browser quarantine flag from the extracted directory with `xattr -dr com.apple.quarantine rtvc-macos-<arch>` before first use.
  - Each Linux archive is a `.tar.gz` (to keep executable bits) that expands to `rtvc-linux-<arch>/` with `rtvc`, the command-line tools, READMEs, `LICENSE`, `info/`, `info.hu/`, `roms/`, `progs/`, and `web/`. The Linux job installs ALSA, xkbcommon, Wayland, X11, and GL development packages; at runtime the app needs ALSA/PipeWire and `xdg-desktop-portal` for `rfd` file dialogs.
  - Native windows use `assets/rtvc-app-icon.png`; Windows release executables embed `assets/rtvc-app-icon.ico`, and macOS app bundles include `assets/rtvc-app-icon.icns`.
  - The app bundle includes `roms/`, `progs/`, and `web/` beside `Contents/MacOS/rtvc` so Finder launches can find runtime assets.
  - The native app searches `roms/` and `progs/` in the current working directory first, then beside the executable for extracted release archives and app bundles.
  - The bundled `web/` directory is the full browser emulator UI. Serve it over HTTP to open local CAS, DSK, ZIP, and snapshot files in a browser.

- **Convert TVC tape files to WAV:**
  ```bash
  cargo run --bin rtvc-cas2wav -- progs/TVBALL.CAS /tmp/TVBALL.WAV
  ```
  - Writes unsigned 8-bit mono PCM at 44.1 kHz from the `.tvt` encoding (ROM timings).
  - Takes several `.cas` files (one tape) or a `.tvt`; `--name NAME`, or the old third argument, sets the tape name of a single `.cas` (default: its file name).

- **List, build and split `.tvt` tapes:**
  ```bash
  cargo run --bin rtvc-tape -- build /tmp/two.tvt info/c80/out/pong.cas info/c80/out/mixed.cas --title Two
  cargo run --bin rtvc-tape -- list /tmp/two.tvt
  cargo run --bin rtvc-tape -- extract /tmp/two.tvt 2 --out /tmp
  ```
  - `extract` writes `.cas` files named after the tape names; a round trip gives the same bytes.

- **Assemble small Z80 helper sources to TOML:**
  ```bash
  cargo run --bin rtvc-asm -- --origin 8000H helper.asm -o helper.toml
  ```
  - Uses the built-in two-pass helper assembler from [src/emulator/asm.rs](../../../src/emulator/asm.rs).
  - Emits `rtvc-asm-v1` TOML with segments, symbols, source line metadata, and `next_addr`.
  - Pass `--format cas` for a runnable TVC CAS program, or `--format bin` for raw contiguous machine-code bytes. A `BASIC_START` source loads as it is; one contiguous segment at any `ORG` from `1A3EH` to `BFFFH` gets a copy stub that jumps to `START`, or to `--entry NAME`.
  - Pass repeatable `-d NAME=VALUE` options to replace `%NAME%` placeholders before assembly; unresolved placeholders are errors.
  - Pass repeatable `-I <dir>` options to search directories for `INCLUDE`, `INCBIN`, and `IMPORT` files after the including file's own directory. Source errors print as `file:line: message`. `--no-breakpoints` drops `BREAK` marks from the output.
  - Use `-` as the input path to read source from stdin; omit `-o` to write TOML to stdout.
  - In [scripts/rtvc_debug.py](../../../scripts/rtvc_debug.py), use `loadasm helper.toml` to write TOML segments to mapped memory.

- **Compile C80 sources or a project manifest:**
  ```bash
  cargo run -p rtvc-c80 -- build main.c80 --origin 0x8000 --emit-asm out.asm
  cargo run -p rtvc-c80 -- build rtvc-c80.toml --emit-segments out.toml
  ```
  - `.c80` uses the file stem as the unit name (ASCII identifier). `--origin` is required when the unit emits bytes.
  - A `.toml` manifest is version 1; paths are relative to the manifest file. `--origin` is invalid on a manifest.
  - `target = "tvc"` may include one `[basic]` table (`path` only). Tokenized BASIC is emitted in the same `--emit-segments` TOML at `19EFH` (`project::basic_base` / `project::basic_program_size`). The linker errors if that payload overlaps C80/ASM, `[stack]`, or `[[reserve]]`. `--emit-bin` still requires a contiguous union of all emitted ranges, including BASIC. `rtvc-tocas` flattens that TOML to CAS (the tutorial mixed examples use this).
  - At least one of `--emit-asm`, `--emit-segments`, `--emit-bin` is required. Segment output is `rtvc-asm-v1`. Raw binary requires a contiguous union of emitted ranges.
  - Optimization (identity moves, fallthrough jumps, in-range `JP`→`JR`) is on by default; `--no-optimize` keeps baseline lowering.
  - A feature walkthrough with checked-in sources is [info/c80/tutorial.md](../../../info/c80/tutorial.md); [info/c80/compile.sh](../../../info/c80/compile.sh) and [info/c80/compile.bat](../../../info/c80/compile.bat) compile every example into `info/c80/out/`. Mixed TVC examples (`mixed`, `tvc-usr`, `pong`, `selfcheck`) also emit sibling `.cas` files through `rtvc-tocas`.
  - Diagnostics go to stderr. Exit 0 includes warnings; errors do not replace existing outputs.

- **Compile numbered TVC BASIC source to CAS:**
  ```bash
  cargo run --bin rtvc-basic -- coding/crtc-register-explorer.bas -o target/coding/crtc-register-explorer.cas
  ```
  - Tokenizes BASIC lines with the BASIC 1.2 keyword table from [src/emulator/basic.rs](../../../src/emulator/basic.rs).
  - Default `--format cas` matches a BASIC `SAVE` header; `--format bin` writes the raw payload; `--auto` sets the CAS autostart byte.
  - Use `-` as the input path to read source from stdin; omit `-o` to write output to stdout.

- **Convert `.bas`, `.asm`, and `rtvc-asm-v1` TOML sources to sibling CAS files:**
  ```bash
  cargo run --bin rtvc-tocas -- coding/crtc-register-explorer.bas coding/crtc-register-explorer.asm
  cargo run --bin rtvc-tocas -- path/to/program.toml
  ```
  - Compiles `.bas` inputs with the same path as `rtvc-basic`, and assembles `.asm` inputs with the same path as `rtvc-asm --format cas`.
  - Flattens `rtvc-asm-v1` TOML from `19EFH` through the highest exclusive end, zero-filling gaps. The first segment must be a tokenized BASIC stub at `19EFH`; relocated BASIC at `4000H` is rejected. Exclusive end must be at most `C000H`. Reports payload versus padding; uses the ASM CAS autostart profile.
  - Writes each `.cas` beside its source, replacing the extension.
  - Accepts multiple inputs and converts all of them. Files with any other extension are printed and skipped.

- **Compile a Tier 0 song for coding/lib/tvcmus0.inc and build the demo:**
  ```bash
  cargo run --bin rtvc-mus -- coding/music/tier0-demo.mus -o target/coding/tier0/song.inc
  cargo run --bin rtvc-asm -- --format cas -I coding/lib -I target/coding/tier0 coding/tvcmus0-demo.asm -o target/coding/tier0-demo.cas
  ```
  - `rtvc-mus` compiles any `.mus` song for the engine on its `song` line (or `--engine tier0|3ch_adsr`) and prints what that engine will not play. Tests are `cargo test --lib mus` (format, both compilers, both players run on a bare Z80 against the score, `music_play` for IDE playback, `mus_editor` for the editor's edits, `mus_basic` for the BASIC export run on the dev machine, and `mus_import` for the MML and MIDI importers). `cargo run --bin rtvc-mus -- --import tune.mid -o song.mus [--tracks 2,1]` converts MML or MIDI and lists the MIDI tracks. `PLAY_OUT=dir cargo test --lib write_demo_programs -- --ignored` writes the demo songs' IDE play programs as `.cas` with their counter, stop and alive addresses, for checking in a headless machine.
- **Compile a three-channel `.mus` song for coding/lib/tvc3ch_adsr.inc:**
  ```bash
  cargo run --bin rtvc-mus -- coding/music/adsr-demo.mus -o target/coding/adsr/song.inc
  cargo run --bin rtvc-asm -- --format cas -I coding/lib -I target/coding/adsr coding/tvc3ch-adsr-demo.asm -o target/coding/adsr-demo.cas
  ```

- **Pack a `3ch_adsr` song for coding/lib/tvc3ch_adsr.inc:**
  ```bash
  cargo run --bin rtvc-mus3 -- song.txt -o path/to/songdir/song.inc
  cargo run --bin rtvc-asm -- --format cas -I coding/lib -I path/to/songdir coding/tvc3ch-adsr-demo.asm -o target/coding/song.cas
  ```
  - Input is `DB` rows in Szalontai's format or a `.bin` of the same codes; tests are `cargo test --lib mus3`.

- **Convert a ZX Spectrum TAP tape image to rtvc TOML:**
  ```bash
  cargo run --bin rtvc-tap2toml -- path/to/tape.tap -o tape.toml
  ```
  - Parses standard ZX Spectrum 48K `.tap` files with flag `0x00` headers and `0xFF` data blocks.
  - Extracts CODE blocks into `[[segments]]` with byte arrays, decodes PROGRAM headers into `[[data_blocks]]` with readable BASIC lines.
  - Non-standard data flags (e.g. multiload blocks) are preserved verbatim in `[[raw_blocks]]`.
  - Emits `rtvc-zx-tap-v1` format TOML with SHA-256 provenance, TVC bridge mapping hints, and a `tap_order` index that mirrors the original block sequence.
  - Use `-` as the input path to read tap from stdin; omit `-o` to write TOML to stdout.

- **Disassemble ROM or binary bytes to helper assembler source:**
  ```bash
  cargo run --bin rtvc-disasm -- --origin C000H roms/TVC12_D4.64K -o /tmp/TVC12_D4.64K.asm
  ```
  - Uses the emulator's Z80 disassembler and validates emitted instructions with the helper assembler.
  - The output is a linear sweep. Do not write it over `roms/TVC12_*.64K.asm`: those listings are hand-maintained, with code boundaries recovered by tracing, inline data, EQU names, and inline comments that a regenerated file would lose. Use the tool for new images or to inspect a byte range (`-` reads stdin).
  - Pass `--symbols roms/TVC12_D4.64K.symbols.json --comments roms/TVC12_D4.64K.comments.json --bank sys --bank-offset 0000H` to add ROM labels and comments. Use the matching `TVC12_D3` or `TVC12_D7` files for the other images.
  - Stacked labels from the symbol database (`alt_names`) render as bare `NAME:` lines under the primary entry without repeating its comment block.
  - Pass repeated `--data-range START-END` options for known tables or text regions that should remain `DB` data.

- **Check the annotated ROM listings against the ROM images:**
  ```bash
  python3 scripts/check_rom_listings.py
  ```
  - Assembles the TVC12 and VT-DOS listings with `target/release/rtvc-asm` and reports the first differing byte. Use it after every listing edit; see the [ROM annotation skill](../rom-annotation/SKILL.md).
  - [scripts/rtvc_probe.py](../../../scripts/rtvc_probe.py) is a scripted TCP debugger client for checking ROM behaviour: run a test program, read registers at breakpoints, type BASIC, take screenshots.

- **Regenerate the ROM symbol database from the ASM listings:**
  ```bash
  cargo xtask rom-symbols
  cargo xtask rom-symbols --check
  ```
  - `roms/TVC12_*.64K.symbols.json` is generated, never hand-edited: one file per listing, label addresses come from `rtvc-asm`, keyed by `(bank, image offset)`, with curated prose merged by the same key.
  - Run `--check` after touching `roms/TVC12_*.asm` (e.g. renames, new labels) to verify the checked-in JSON is current; it exits nonzero when stale.

- **Reassemble the host file card ROM after editing its source:**
  ```bash
  cargo run --bin rtvc-asm -- --format bin --origin C000H roms/RTVC-HOSTFILE.asm -o roms/RTVC-HOSTFILE.ROM
  cargo test --lib host_file
  ```
  - The binary is embedded with `include_bytes!`. `rom_binary_matches_its_source` fails when the checked-in `.ROM` is stale.
  - `cargo test --lib host_file_card` runs the boot, BASIC `SAVE`/`LOAD`, and CAS-loading tests that drive the ROM through the emulated OS.
  - `cargo test --lib files::` covers the root folder stores (`RootDir` and `MemoryRoot` must behave alike) and `DriveStore`; `host_file_card_drives_are_root_folders` saves and loads through `A:`/`B:` mounts.
  - `cargo test --lib studio` covers IDE builds (BASIC and ASM to CAS, includes through the root store, error locations); `cargo test --lib ide::` covers highlighting, cursor, find, comment toggle, indent and hex view helpers; `cargo test --lib project` covers `project.toml` editing, new projects and the entry rules; `project_asm_starter_runs_and_returns_to_basic`, `run_on_the_same_machine_keeps_the_disk`, `run_from_the_host_folder_loads_then_runs` and `boot_disk_inserts_and_cold_boots` cover Run and Boot this disk; `cargo test --release --lib editor_speed -- --ignored --nocapture` times highlighting and egui layout on the ROM listings; `cargo test --lib gfx` covers the `.gfx` format, pixel packing, `INCGFX` and the image editor's line, rectangle, fill and mode change; `run_program_starts_basic_and_asm_builds_from_the_dev_boot` runs both from a fast boot of `DEV_BOOT_MACHINE`.
  - `cargo test --lib basic` covers the tokenizer, the Hungarian character codes and `renumber`; `hungarian_letters_reach_basic_12_with_their_tvc_codes` runs accented names and strings on BASIC 1.2.
  - `cargo test --lib dsk::` covers the shared disk image library (format, 8.3 names, write/read/delete, full disk, reading `progs/VTDOS-SYSTEM.DSK` without changing it); `cargo test --lib file_manager` covers file manager operations on a `MemoryRoot`, including copies into and out of DSK images.

### Cross-Target Validation

Run this checklist before finishing work that affects Cargo features, video selection, UI integration, browser storage, or platform dependencies:

```bash
cargo check
cargo check --bins
cargo check --lib --no-default-features --features wasm,web-vid-simple --target wasm32-unknown-unknown
cargo check --lib --no-default-features --features wasm,web-vid-realistic --target wasm32-unknown-unknown
cargo check --lib --no-default-features --features wasm-full --target wasm32-unknown-unknown
cargo check --manifest-path xtask/Cargo.toml
cargo tree --no-default-features --features wasm,web-vid-simple -e normal --target wasm32-unknown-unknown
```

The lightweight web dependency tree should contain `wasm-bindgen` but not cpal, egui, eframe, or zip.

### Testing

- **Run C80 compiler tests:**
  ```bash
  cargo test -p rtvc-c80 --lib
  cargo test -p rtvc-c80 --test rtvc_c80
  cargo test -p rtvc-c80 --test examples
  cargo test -p rtvc-c80 --test tvc
  cargo test -p rtvc-c80 --test docs
  cargo test -p rtvc-c80 --bin rtvc-c80
  cargo test --bin rtvc-tocas --no-default-features --features cli-tools
  cargo fmt -p rtvc-c80 -- --check
  ```
  `cargo test -p rtvc-c80` runs all of them except `rtvc-tocas` (lib about 9 s,
  examples about 7 s, tvc about 7 s in debug on an 8-core machine).
  - Requires a non-zero `rtvc-c80` lib test count. The assembler filter `asm::` also matches
    `disasm::`; unique assembler runs use `asm::tests:: -- --skip disasm`.
  - [`c80/tests/rtvc_c80.rs`](../../../c80/tests/rtvc_c80.rs) covers CLI origin/manifest path, compile-error output
    preservation, multi-unit `--emit-segments`, TVC `[basic]` path resolution, and CAS USR inject.
  - [`c80/tests/tvc.rs`](../../../c80/tests/tvc.rs) runs C80 on an emulated TVC 1.2 (cold ROM boot, in both
    optimize modes): the [selfcheck](../../../info/c80/selfcheck/) battery under the ROM interrupt with
    stack-bound and `USR` return-SP checks, and a Pong play test (serve, joystick, autopilot, full VID0
    compare). About 7 s in debug; `-- --nocapture` prints interrupt counts, stack numbers and timings.
    Pong checks interrupt recovery over a bounded instruction trace after restoring the vector.
    A single IFF1 sample at a frame boundary can land inside the ROM interrupt handler.
    The independent [tile update workload](../../../c80/tests/fixtures/tilecheck/README.md) checks a modeled checksum, writes and stack in both modes, and reports per-loop timing. Run `cargo test -p rtvc-c80 --test tvc tilecheck -- --nocapture`.
    Shared boot/CAS helpers are in [`c80/tests/support/mod.rs`](../../../c80/tests/support/mod.rs).
  - `rtvc-tocas` TOML tests flatten `rtvc-asm-v1` segments to a `19EFH` CAS.
  - [`c80/tests/examples.rs`](../../../c80/tests/examples.rs) runs the `//! expect...` directives in every
    `info/c80` example in both optimize modes, checks every `*.fail.c80` against its `//! expect-error:`
    codes, and compares optimized listings with [`info/c80/expected/`](../../../info/c80/expected/).
    The directive grammar is in [info/c80/tutorial.md](../../../info/c80/tutorial.md#examples-check-themselves).
    After a deliberate codegen change, regenerate and review the golden listings:
    ```bash
    C80_UPDATE_EXPECTED=1 cargo test -p rtvc-c80 --test examples golden
    git diff info/c80/expected/
    ```
  - [`codegen_tests.rs`](../../../c80/src/codegen_tests.rs) checks indexed expressions on the
    Z80 in both modes. When changing address formation, compare the ordered memory accesses too.
    Run `cargo test -p rtvc-c80 --lib index` for focused coverage.
  - For semantic changes, use the library filters `qualified_constant_indexes`,
    `definite_assignment`, `short_circuit` and `invalid_local_constants`.
    These cover manifest order, reachable assignment edges, ordered RHS
    effects and exact diagnostic locations.
    Use `forward_array` to compare standalone and one-unit project builds
    and `unreachable_loop` to check loop diagnostics and ordered effects
    after break, return and continue.
  - [`c80/src/conformance_tests.rs`](../../../c80/src/conformance_tests.rs) (in `--lib`) runs the
    operator matrix, program fixtures, and seeded random expressions in both optimize modes against
    a reference evaluator. `KNOWN_GAPS` and `RANDOM_GAPS` must match exactly (both are empty).
    `C80_CONFORMANCE_DUMP=1 cargo test -p rtvc-c80 --lib conformance -- --nocapture` prints the
    observed ledger; `C80_CONFORMANCE_DUMP_DETAILS=1` adds the failing sources.
  - [`c80/tests/docs.rs`](../../../c80/tests/docs.rs) compiles every `c80` code block in
    [info/c80.md](../../../info/c80.md) and the tutorial (`c80 error=code,...` blocks must report
    exactly those codes; a `text output` block must match the previous block's messages; an
    `asm golden=FILE` block must appear in that golden listing; unmarked C/C80 blocks fail) and
    checks the relative links of the C80 docs and the plan, TODO, CHANGES, README and skill files.
  - The constant-count shift sequences (bytes and T-states per count) are printed by
    `cargo test -p rtvc-c80 --lib print_constant_shift_table -- --nocapture`.
  - The code-quality table (compiler vs hand-written reference: bytes, T-states, ratios)
    is `cargo test -p rtvc-c80 --lib quality_table -- --nocapture`. It fails when a
    fixture exceeds its `BUDGET` row in [quality_tests.rs](../../../c80/src/quality_tests.rs);
    `C80_QUALITY_LISTINGS=1` prints the listings and executed slot, push and pop counts.
    `C80_QUALITY_DUMP=1` prints fresh
    budget rows (only lower them).

- **Run FUSE tests (1334 tests):**
  These tests are adapted from the FUSE ZX Spectrum emulator test vectors. They are **fast to run** and are the primary validation suite used to verify correctness during active development.
  - Build the test binary:
    ```bash
    cargo build --bin fuse_test
    ```
  - Run the tests:
    ```bash
    cargo run --bin fuse_test
    ```

- **Regenerate the Z80 memory-cycle timing table:**
  [src/emulator/z80_bus_cycles_table.rs](../../../src/emulator/z80_bus_cycles_table.rs)
  drives TVC video RAM wait states and is generated from the FUSE vectors. The
  `z80_bus_cycles` lib test fails when it is stale; regenerate it after Z80 core
  or FUSE vector changes that alter memory-access order or timing:
  ```bash
  RTVC_REGEN_BUS_CYCLES=1 cargo test --lib z80_bus_cycles
  ```

- **Run ZEX (Z80 Instruction Exercise) tests:**
  These tests (`zexdoc` and `zexall`) are **even stricter** Z80 instruction validators. However, they are **very time-consuming** to execute and are therefore **rarely run** (e.g., during final validation or major CPU core refactors).
  - Run both `zexdoc` and `zexall`:
    ```bash
    cargo run --bin zex_test
    ```
  - Run `zexdoc` only:
    ```bash
    cargo run --bin zex_test zexdoc
    ```
  - Run `zexall` only:
    ```bash
    cargo run --bin zex_test zexall
    ```

### Performance Benchmarking

- **Run performance benchmark:**
  ```bash
  cargo run --bin perf_test
  ```
  - Times single Z80 instructions only.

- **Time whole TVC frames from a snapshot (native):**
  ```bash
  cargo run --release --example frame_bench -- snapshot.rtvcsnap 3000 fast-frame
  ```
  - Runs from the repo root (ROMs from `roms/`); the last argument is `fast-frame` or `interleaved` and defaults to the snapshot's model.
  - Profile it with `cargo build --profile profiling --example frame_bench` and `samply record ./target/profiling/examples/frame_bench ...`.

- **Time web frames as phone Safari runs them:**
  ```bash
  JSC=/System/Library/Frameworks/JavaScriptCore.framework/Versions/A/Helpers/jsc
  $JSC --useJIT=false -m examples/frame_bench.mjs -- $PWD/dist/rtvc-web-skeleton /abs/snapshot.rtvcsnap 60 fast-frame
  ```
  - Loads a bundle's `rtvc.js`/`rtvc_bg.wasm` in Safari's JavaScriptCore; `--useJIT=false` matched an iPhone Safari that ran without its compiler. Drop the flag for JIT speed.
  - Works on `docs/` too. Give absolute paths and an unzipped snapshot.

## FUSE Testing Details

The primary validation suite consists of 1334 FUSE tests (adapted from the FUSE ZX Spectrum emulator test vectors).

### Test Harness Execution Steps

1. **Parse Input**: Parses each test case definition from [tests/tests.in](../../../tests/tests.in).
2. **Setup State**: Initializes `FakeMmu` memory and `Z80` CPU registers matching the starting conditions of the test.
3. **Execute**: Runs `z80.step(mmu, runtime)` for the specified number of T-states.
4. **Compare**: Verifies resulting CPU registers and modified memory locations against the expected outcomes in [tests/tests.expected](../../../tests/tests.expected).
5. **Output**: Prints `<test_description> ......... OK` for each passing test case.

If any test case fails, the harness outputs a detailed diff of the expected vs actual state and immediately aborts execution. All 1334 FUSE tests must pass successfully.
