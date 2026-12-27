# rtvc Implementation and Usage Reference

This document describes the Rust emulator in this repository. For the
implementation-neutral machine specification, see
[TVC Technical Reference](tvc.md).

## Contents

- [Project architecture](#project-architecture)
- [Build targets](#build-targets)
- [Machine execution](#machine-execution)
- [Video emulation](#video-emulation)
- [Sound emulation](#sound-emulation)
- [Keyboard input](#keyboard-input)
- [Media handling](#media-handling)
- [Command-line helper assembler](#command-line-helper-assembler)
- [Command-line BASIC compiler](#command-line-basic-compiler)
- [Command-line CAS converter](#command-line-cas-converter)
- [ZX Spectrum TAP conversion](#zx-spectrum-tap-conversion)
- [ROM loading and fast boot](#rom-loading-and-fast-boot)
- [Snapshot format](#snapshot-format)
- [Native and web UI](#native-and-web-ui)
- [Debugger](#debugger)
- [ROM symbol database](#rom-symbol-database)
- [Configuration and persistence](#configuration-and-persistence)
- [C80 compiler](#c80-compiler)
- [Testing and validation](#testing-and-validation)

## Project Architecture

`rtvc` is a Rust library crate with native, headless, lightweight WebAssembly,
and full-web frontends.

| File | Responsibility |
| --- | --- |
| [src/emulator/z80.rs](../src/emulator/z80.rs) | Z80 execution core |
| [src/emulator/z80_bus_cycles.rs](../src/emulator/z80_bus_cycles.rs) | FUSE-derived memory-cycle timing per instruction, for wait states |
| [src/emulator/bus.rs](../src/emulator/bus.rs) | CPU bus trait and flat test bus |
| [src/emulator/mmu.rs](../src/emulator/mmu.rs) | TVC bank switching and ROM placement |
| [src/emulator/crtc.rs](../src/emulator/crtc.rs) | shared 6845 counters and registers, with MC6845 (TVC) and HD6845S (CPC type 0) variants |
| [src/emulator/tvc_vid.rs](../src/emulator/tvc_vid.rs) | TVC video generator, television receiver, renderers |
| [src/emulator/tvc.rs](../src/emulator/tvc.rs) | TVC machine bus, timing, interrupts, devices |
| [src/emulator/zx82.rs](../src/emulator/zx82.rs) | initial Spectrum 48K memory, ULA, frame timing, and full-frame renderer |
| [src/emulator/cpc.rs](../src/emulator/cpc.rs) | experimental Amstrad CPC 464: memory, Gate Array registers and interrupts, 8255 PPI, keyboard matrix |
| [src/emulator/tzx.rs](../src/emulator/tzx.rs) | TZX/CDT and Spectrum TAP parsing and the pulse-level tape player shared by Zx82 and CPC |
| [src/emulator/cpc_vid.rs](../src/emulator/cpc_vid.rs) | CPC CRTC, Gate Array pixel decoding and palette, simple monitor |
| [src/emulator/key.rs](../src/emulator/key.rs) | keyboard matrix and host-key adaptation |
| [src/emulator/sound.rs](../src/emulator/sound.rs) | sound divider, timer, DAC, PCM generation |
| [src/emulator/cas.rs](../src/emulator/cas.rs) | CAS container encoding and decoding, program image flattening |
| [src/emulator/tvc_tape.rs](../src/emulator/tvc_tape.rs) | TVC tape blocks, sectors and CRCs; CAS ↔ tape file; `.tvt` (TZX) encoding, edge decoding, recording, WAV rendering |
| [src/emulator/tape.rs](../src/emulator/tape.rs) | TVC cassette interface: motor, output flip-flop, the inserted `TapePlayer`, and recording |
| [src/emulator/expansion.rs](../src/emulator/expansion.rs) | `SlotDevice` card interface, `Card` enum, four-slot routing and slot interrupts |
| [src/emulator/hbf.rs](../src/emulator/hbf.rs) | HBF card memory and registers |
| [src/emulator/host_file.rs](../src/emulator/host_file.rs) | host file card, its port protocol, name mapping, and file stores |
| [roms/RTVC-HOSTFILE.asm](../roms/RTVC-HOSTFILE.asm) | rtvc-original `FILE` device ROM for the host file card |
| [src/emulator/asm.rs](../src/emulator/asm.rs) | Z80 single-line and two-pass helper assembler |
| [src/emulator/basic.rs](../src/emulator/basic.rs) | TVC BASIC tokenizer and detokenizer |
| [src/emulator/disasm.rs](../src/emulator/disasm.rs) | Z80 disassembler and debugger instruction metadata |
| [c80/](../c80/) | C80 compiler crate (`rtvc-c80`; not part of `cargo build`) |
| [src/bin/rtvc_asm.rs](../src/bin/rtvc_asm.rs) | command-line assembler that emits `rtvc-asm-v1` TOML |
| [src/bin/rtvc_basic.rs](../src/bin/rtvc_basic.rs) | command-line BASIC compiler that emits CAS or raw program bytes |
| [src/bin/rtvc_tocas.rs](../src/bin/rtvc_tocas.rs) | command-line converter that writes sibling `.cas` files from `.bas`, `.asm`, and `rtvc-asm-v1` TOML |
| [src/bin/rtvc_tap2toml.rs](../src/bin/rtvc_tap2toml.rs) | ZX Spectrum TAP parser that emits structured `rtvc-zx-tap-v1` TOML |
| [src/emulator/fd1793.rs](../src/emulator/fd1793.rs) | FD1793 floppy controller with two-drive read/write support |
| [src/emulator/emu.rs](../src/emulator/emu.rs) | machine selection, media, run state |
| [src/emulator/machine.rs](../src/emulator/machine.rs) | explicit TVC/Zx82/CPC machine boundary, shared `VidModel`, and shared debugger operations |
| [src/ui/ui.rs](../src/ui/ui.rs) | shared native/full-web egui application |
| [src/ui/device_panel.rs](../src/ui/device_panel.rs) | device panel and the status bar's device section |
| [src/ui/machine_dialog.rs](../src/ui/machine_dialog.rs) | Machine settings dialog |
| [src/ui/unsaved_media.rs](../src/ui/unsaved_media.rs) | question before unsaved disks or recordings are dropped |
| [src/ui/workspace.rs](../src/ui/workspace.rs) | Play/Developer layouts |
| [src/debugger/debug_ui.rs](../src/debugger/debug_ui.rs) | integrated debugger panes |
| [src/debugger/debugger.rs](../src/debugger/debugger.rs) | native TCP debugger |
| [src/emulator/snapshot.rs](../src/emulator/snapshot.rs) | generic chunk reader/writer |
| [src/emulator/tvc_snapshot.rs](../src/emulator/tvc_snapshot.rs) | TVC snapshot serialization |
| [src/emulator/wasm.rs](../src/emulator/wasm.rs) | lightweight and full-web bindings |
| [src/bin/zx82_main.rs](../src/bin/zx82_main.rs) | experimental native/headless Zx82 runner |

The CPU sees only the `CpuBus` interface. `FakeBus` supplies flat memory for CPU
tests; `TvcBus` supplies the real TVC memory and I/O behavior. This keeps Z80
validation independent from machine emulation.

## Build Targets

| Target | Features | Notes |
| --- | --- | --- |
| Native desktop | default `native` | egui/eframe, cpal audio, filesystem media, zip support, TCP debugger |
| Native CLI tools | `cli-tools` without default features | disk, assembler, BASIC compiler, CAS converter, disassembler, CAS-to-WAV, and TAP conversion utilities without desktop UI/audio dependencies |
| C80 compiler | workspace crate `rtvc-c80` | `cargo run -p rtvc-c80`; uses `rtvc_core` without UI features |
| Native headless | default `native`, `--headless` CLI | machine loop and TCP debugger without GUI |
| Integrated Zx82 | default `native` and `wasm-full` | Spectrum 48K state loading through the shared application and debugger |
| Standalone Zx82 | default `native`, `cargo run --bin zx82` | focused Spectrum core runner |
| Integrated CPC 464 | default `native` (`--cpc`, or Machine settings in the Developer view) | experimental CPC 464 boot to BASIC; not offered on the web |
| Lightweight web | `wasm,web-vid-simple` | small wasm-bindgen API, JavaScript-owned canvas and audio |
| Compatibility lightweight web | `wasm,web-vid-realistic` | same API; runtime video selection remains available |
| Full web | `wasm-full` | complete egui UI, browser files, IndexedDB, AudioWorklet |

[.cargo/config.toml](../.cargo/config.toml) links every `wasm32-unknown-unknown`
build with an 8 MiB stack. The 1 MiB default overflows while the emulator
state is constructed, which leaves the full web canvas blank.

The lightweight WASM target intentionally excludes egui, eframe, cpal, zip,
native filesystem code, and the C80 compiler. Native desktop and `wasm-full`
also omit C80. Browser-only dependencies must remain behind web features. C80
is a separate workspace crate (`c80/`); it is not a Cargo feature of `rtvc`.

Rust edition 2024 is used, requiring Rust 1.85 or newer.

## Machine Execution

`Emu` owns an explicit `Machine` enum. The implemented variants are `Tvc`,
`Zx82`, and `Cpc`; common scheduling, framebuffer, input, breakpoint, mapped-memory,
disassembly, and stepping operations dispatch through this boundary.

One host step (`run_for_a_frame`) runs until the television completes a
picture in Interleaved mode, so a step is one TV frame (62,800 T-states for a
314-line field). Without a picture it stops at 68,000 T-states, the 340-line
limit after which the receiver free-runs. FastFrame keeps a fixed
62,500-cycle budget. Each step:

1. execute one Z80 instruction;
2. add its T-states, including video RAM wait states, to the machine clock;
3. advance tape transport and sound by those T-states;
4. advance interleaved video when selected;
5. latch device interrupts and invoke the Z80 interrupt path when accepted;
6. check execution breakpoints and optional ROM tracepoints;
7. stop at the completed picture, the budget, or a debugger condition.

Steps 3 and 4 are split around port accesses. The Z80 core calls
`CpuBus::io_cycle_start()` with the T-state at which the instruction's I/O
machine cycle begins; `TvcBus` first advances tape, sound, and video to three
T-states into that cycle, then performs the access, and advances the rest of
the instruction afterwards. Border, palette, CRTC, and sound-timer accesses
therefore land mid-instruction, as on hardware.

`TvcBus` records each memory access of the instruction and whether it hit a
video bank. When one did, it looks up the instruction's memory-cycle start
T-states in [z80_bus_cycles.rs](../src/emulator/z80_bus_cycles.rs) and applies
the [video RAM wait states](tvc.md#video-ram-wait-states) in half T-states,
carrying the odd half to the next instruction. The table
([z80_bus_cycles_table.rs](../src/emulator/z80_bus_cycles_table.rs)) is
generated from the FUSE test vectors by pairing every access the Z80 core makes
with the bus cycle FUSE recorded for it; its test fails when the table is
stale. Redundant `DD`/`FD` prefixes are synthesized as extra opcode fetches.
Interrupt acknowledge cycles do not wait. The 32K/64K boards' opcode-fetch
[`/WAIT` for slow sources](tvc.md#opcode-fetch-wait-state-on-32k-and-64k-boards)
is not emulated.

`debug_step_instruction()` uses the same device advancement path. Debugger
stepping therefore changes video, tape, sound, interrupts, and machine time,
not just CPU registers.

`Emu::last_tick_seconds()` gives the emulated time the last step covered
(clocks over the CPU clock rate: about 20.1 ms on the TVC, 19.968 ms on Zx82
and CPC). The native UI, headless mode, and both web bundles subtract it from
elapsed real time instead of a fixed 1/50 s, so each machine runs at its own
frame rate (49.76 Hz for a standard TVC field).

The native UI requests repaints continuously while running but generates
machine steps against that real-time budget. Faster host refreshes reuse the current
texture. A late or uneven repaint runs every frame that is due, up to five
(0.1 s), within the 15 ms frame budget, and shows only the last one. Older
backlog is dropped. Without catch-up, phone browsers with uneven repaint timing
lost about one TVC frame in ten.

`Zx82` executes the Spectrum ROM against a fixed 16 KiB ROM and 48 KiB RAM
map, offers one interrupt every 69,888 T-states, and draws a 352 x 296
framebuffer from bitmap and attribute memory. The shared application maps host
keys onto the eight-by-five Spectrum matrix and exposes Zx82 through the dock
and TCP debuggers. Fast frame draws the whole picture at the frame
interrupt. Interleaved draws each of the 296 framebuffer rows once the beam
has passed it (224 T-states per line, first paper pixel at frame clock
14,336), so border and screen writes land on the line they were made on and
tape loading stripes show; colour changes within a line are not resolved. Plain 48K `.z80` versions 1, 2,
and 3 are supported; expanded-machine and peripheral-dependent states are
rejected.

`Cpc` is an experimental Amstrad CPC 464 (hardware reference: [arnold.md](arnold.md)) without audio, cassette output, disk,
or expansion ROMs. It loads `roms/CPC_OS_464.ROM` (lower ROM) and
`roms/CPC_BASIC_1.0.ROM` (upper ROM) over 64 KiB RAM; Gate Array mode/ROM
writes enable or disable each ROM, and writes always reach RAM. The CPU runs at
4 MHz with every instruction rounded up to a 4 T-state slot as an
approximation of Gate Array wait states. Each slot advances the shared CRTC
in its HD6845S (type 0) variant by one character clock, so CRTC register changes, mode changes (applied at the
next HSYNC), and palette writes take effect at the beam position. The Gate
Array raises an interrupt every 52 HSYNCs, resynchronised two HSYNCs after
VSYNC, and the Z80 acknowledge clears counter bit 5. A simple monitor model
resets its beam on HSYNC and VSYNC and copies a 768 x 272 window (48
characters of 16 mode 2 pixels, centred for the firmware's default CRTC
setup) into the framebuffer on each VSYNC. The PPI drives the AY register
latch only far enough to return the selected keyboard row from AY register 14;
port B reports VSYNC, 50 Hz, and distributor id 7. Host keys map positionally
to the ten-row matrix (Backspace = DEL, Delete/Home = CLR, Alt/End = COPY,
Ctrl = CONTROL); typed symbols use the CPC legends. `VidModel` is recorded
but ignored.

On both Zx82 and CPC, a typed symbol (any character other than a letter,
digit, space, or Return) first releases the host keys currently held, such as
Shift and `2` for `"`, and then presses the symbol's own keys for one frame.
Otherwise host Shift would add Caps Shift (Spectrum) or Shift (CPC) to the
symbol. A host modifier released this way stays up until it is pressed
again.

### Zx82 and CPC Tapes

[tzx.rs](../src/emulator/tzx.rs) compiles a TZX image (`.tzx`, or `.cdt`,
which is the same format) or a Spectrum `.tap` into pulse, pause, level, and
stop segments timed in 3.5 MHz TZX T-states. TAP blocks become standard-speed
blocks with Spectrum ROM timings and a 1 s pause. Signal blocks 0x10-0x15,
pause/stop 0x20, loops 0x24/0x25, and stop-if-48K 0x2A are emulated; 0x30
text is kept for the device panel; CSW, generalized data, and the remaining
info/control blocks are skipped (jumps and call sequences play linearly).
A `TapePlayer` replays the segments against the machine clock with exact
integer scaling, toggling the level at each pulse and driving it low for
pauses.

- Zx82 feeds the level to the ULA EAR bit (port `0xFE` bit 6). An inserted tape
  is stopped until the CPU reaches ROM `LD-BYTES` (`0x0556`), which presses
  PLAY; 0x20 pause 0 and 0x2A stop it again. A loader counts as active while
  the PC is in the ROM loader (`0x053F`-`0x0604`), or while code running from
  RAM reads at least 20 EAR level changes per frame (a custom loader). ROM
  code outside the loader is not counted, because a game waiting for a key
  in a tight `KEY-SCAN` loop sees edges as often as a loader. When a load
  that last used the ROM loader has been idle for 0.25 s, the tape is
  stopped, as a user would press STOP, and the next `LD-BYTES` call resumes
  it at the following block. Custom loads are never auto-stopped.
- CPC feeds the level to PPI port B bit 7. Inserting a tape presses PLAY, and
  the PPI port C bit 4 motor relay gates playback, so `RUN"` and custom
  loaders start and stop it. 0x2A is ignored. A load counts as active once the
  motor has run for 0.25 s, since games may pulse the relay after loading.

These tapes go through `Emu::insert_machine_tape`. Tapes opened from
Devices > Tape join the recent-tape list that TVC CAS files use; each machine's
list shows only the entries it can load (`.cas`/`.zip`/`.tvt` on the TVC,
`.tzx`/`.tap` on the Zx82, `.tzx`/`.cdt` on the CPC). Unlike CAS files they
are not restored at startup. Native `--tape` mounts them after `--cpc` or
`--zx82`, and Devices > Tape offers Open, the recent tapes, Play, Stop,
Rewind, and Eject. Tape progress is reported as playing time, not as
a share of blocks, so long pauses and pilot tones count by their length.

### Warp While Loading

The status bar's **Warp** checkbox, after the tape name, is enabled only
while `Machine::tape_loading()` is true: a TVC tape that is playing with the
motor on, or the Zx82/CPC conditions above. While it is checked and a load is
active, each repaint runs frames back to back for up to 15 ms of host time
instead of one 50 Hz frame, and drops their audio rather than queuing it.
Warp ends by itself when the load does. The setting is saved as
`warp_loading` in `rtvc.toml`.

The TCP debugger's `warp` command sets and reports the same setting, so
scripts can load tapes quickly. Headless mode honors it the same way: while a
load is active it runs frames back to back for up to 15 ms between command
checks. Loads have gaps (the CPC stops its motor between files), so a client
that waits for a load should treat it as finished only after `tape_loading`
has stayed false for a while; the interactive client's `warp wait` uses 2 s.

## Video Emulation

`VidModel` has two runtime modes.

### Interleaved

After each CPU instruction, `Vid::stream_some()` advances the CRTC at the
two-T-state character-clock ratio. The implementation has explicit CRTC, TVC
video-generator, bounded signal-ring, and television-receiver stages. The ring
carries eight final packed IGRB pixels per character clock plus shaped sync and
blanking state; it never carries a VRAM byte that can be recolored later.

This mode preserves mid-frame palette, border, mode, start-address, and CRTC
changes. The shared interrupt latches on the falling edge of the cursor pulse,
one character clock after a cursor match, on every raster from R10 to R11; IRQ
service time is also applied to video advancement.

The television stage can see only final IGRB video, blanking, HSYNC, and VSYNC.
It measures repeated sync edges and accepts PAL-like horizontal periods of
90-110 character clocks and vertical periods of 310-340 lines. The first
observed VSYNC is only a measurement origin; vertical lock requires a later
period inside that window. A VSYNC edge that arrives fewer than 310 lines after
the last accepted one is ignored, as a TV's vertical hold ignores a pulse
before its oscillator is near the end of its period, and the count runs on to
a later edge. Dust Off leaves the CRTC in a 66-line split-screen segment while
it sets up a level; the receiver then locks on every fifth VSYNC (330 lines)
instead of losing sync. Once locked, a receiver that sees no VSYNC for 340
lines free-runs: it retraces by itself and keeps showing frames (the picture
rolls), and the next VSYNC edge sets the vertical phase again. Dust Off stops
VSYNC for about ten frames between screens. Capture starts 22 lines after VSYNC
and fills 288 lines, so periods shorter than 310 cannot complete the public
surface. A discontinuity, missing HSYNC, or dropped ring samples invalidates
lock and discards the partial raster. It cannot complete a frame without both
horizontal and vertical lock. The receiver draws into a separate scan buffer
and swaps it into the displayed framebuffer only when a picture completes, so
hosts never show a frame that is half old and half new. Without this, the
TV frame beating against the host refresh put a slowly drifting tear line in
scrolling games.

The public surface remains 608 x 288. Its 76-character-clock horizontal aperture
starts 19 character clocks after observed HSYNC; its vertical aperture starts
22 observed lines after VSYNC. These are connected-TV sampling policy, not CRTC
line or frame limits. Stable reprogrammed CRTC timing within the receiver's PAL
tolerances can therefore display without matching the firmware's normal
register values.

The external SN74LS123 sync widths are currently isolated approximations: eight
character clocks for horizontal sync, which also serves as horizontal blanking,
and four lines for vertical sync. The schematic gives different triggers and
shorter sync pulses (see [tvc.md](tvc.md#output-pipeline-blanking-and-sync));
the [timing plan](../.agents/plans/tvc-video-timing.md) covers the change.
Receiver lock, NVRCL vertical blanking set by VS, and MA9 video re-enable are modeled.
The blanking latch is set on the rising edge of raw VS and cleared whenever
MA9 is high. That follows the R-S latch on page 73 of the hardware book. The
start-address-dependent blanking length that results is described in
[tvc.md](tvc.md#output-pipeline-blanking-and-sync). On the board the shaped VSYNC
level sets the latch, which rtvc does not model yet.

If valid sync is absent for several host ticks,
rtvc displays its lost-sync surface while continuing emulation.

Native `Tvc::new()` defaults to Interleaved.

### Fast frame

The CPU runs for the host frame budget, then `Vid::draw_frame()` renders the
whole 608 x 288 framebuffer from the current VRAM, palette, and CRTC state.

This is faster and simpler but cannot reproduce raster changes made during the
frame. Lightweight WASM constructors default to Fast frame. The full web build
also starts in Fast frame on touch devices (`(pointer: coarse)`) when no video
model has been saved, and there snapshots keep the current model instead of
the one saved in them. The lightweight player likewise switches touch devices
to Fast frame after loading its snapshot; `?vid=interleaved` or
`?vid=fast-frame` in its URL chooses explicitly. Phone browsers, especially iOS
Safari without its JIT, cannot run Interleaved at full speed: without a JIT a
frame takes about 28 ms in Interleaved and 8 ms in Fast frame (JavaScriptCore
on an M-series Mac, see the development skill). JavaScript can call
`setVidModel("interleaved")`; `simple` and `realistic` remain accepted aliases.

### Current CRTC policy

rtvc implements the TVC port mirrors and TVC-compatible CPU register access.
It treats R12-R13 as readable/writable, R14-R15 as readable/writable, R16-R17
as read-only, and write-only reads as `0xFF`.

The MC6845 (TVC) and HD6845S (CPC) have separate counter logic in
[crtc.rs](../src/emulator/crtc.rs). The MC6845 path follows the
[expected component model](tvc.md#mc6845-variant-behavior-relevant-to-tvc):
C4 counts on through vertical adjust, the frame end is decided at C0=0, the
row address and R12-R13 are taken at C0=R1, R7 is compared on every character,
and HSYNC at C0=0 disturbs the display and the frame end. `CrtcTick::display_enable` is the
DE level at the end of the character, which is what the TVC board samples.

Register writes take effect on whole characters. Video runs up to the I/O
access first and emits only completed characters, so a write during character
*n* is seen by the comparisons of *n*. How the chip itself splits a character
is not modelled.

Where the component model is open, rtvc makes these choices: R3=0 gives a
16-character HSYNC, R12-R13 are taken on the last adjust line when R5 is not
0, and CURSOR is gated by display enable. The
[open questions](tvc.md#mc6845-variant-behavior-relevant-to-tvc) are listed for
a test on a real TVC.

The visible MC6845 cursor shape/blink is not drawn because TVC software normally
uses the cursor output for timing and draws the visible cursor in bitmap memory.
Interlace, display-enable skew, cursor skew, and light-pen strobing remain
limited or deferred.

## Sound Emulation

`SoundTimer` advances from CPU cycles and models:

- the 12-bit programmable period;
- the four-bit following counter;
- counter bit 3 as oscillator output;
- the amplitude register and direct DAC mode;
- the shared sound interrupt;
- phase restart on reads from `0x5B`/`0x5F`.

The core generates mono 44.1 kHz `f32` PCM. Each sample is the mean of the
`SOUND` level over its own period: the level is integrated cycle-exactly
between sample points rather than point-sampled, so edges between samples
(PWM and fast DAC players) keep their area instead of aliasing, and
ultrasonic tones average out as on real hardware. The levels use the
resistor ladder's conductance weights (`info/tvc.md`, Analog output stage)
rather than an exact binary ramp. A 20 Hz DC-blocking high-pass then
approximates the AC-coupled output. The board's 43 kHz pole is not modelled,
and neither is the TV's FM de-emphasis, because it depends on the receiver.
The partial-sample integral is saved in snapshots. Pending PCM is bounded to
one second.

Native output uses `cpal`, duplicates mono to all host channels, converts to the
selected sample format, and performs lightweight resampling when 44.1 kHz is
unavailable. Web output uses an `AudioWorklet`; audio starts after a browser
user gesture. Both outputs keep at most 150 ms queued and drop the oldest
sound beyond that: the TVC produces sound at the rate it plays, so a backlog
from a host stall or a catch-up burst would otherwise remain as a lasting
delay (it was one second before). `NativeAudioSink::queued_seconds` reports
what is queued (on web from the page's estimate, output latency included);
the sound editor's play position starts after it.

`Tvc::sound_sample_rate()` reports the rate and `Tvc::take_audio_samples()`
drains generated samples. The lightweight WASM API exposes equivalent methods.

## Keyboard Input

The core stores the active-low 10 x 8 TVC matrix. Host adaptation is separate:

- native input prefers egui's physical key identity and uses text events for
  layout-aware character mapping;
- full web uses `KeyboardEvent.code` for physical identity and
  `KeyboardEvent.key` for generated characters;
- AltGr is tracked separately from ordinary Alt;
- synthesized TVC Shift compensates when host and TVC layouts require
  different modifier states;
- key release clears all modifier-map candidates to prevent stuck keys;
- focus loss, canvas blur, and visibility loss release held keys.

Host keys with no TVC counterpart are mapped as follows:

| Host key | TVC key | Matrix |
| --- | --- | --- |
| Tab | joystick fire | row 8, C3 |
| F9 or Insert | Ins | row 8, C0 |
| Arrow keys | cursor / keyboard joystick | row 8, C1, C2, C5, C6 |

The TVC has no Tab key. Ins is on F9 because Mac laptops have no Insert key
and the key must not produce text (the mapping is text-based, so a character
key would remove that character from the host layout). F9 is not reserved by
the browser or the common desktop shells; Insert is an alias. The joystick
accelerator (row 8/9, C4) and the row 9 joystick port have no host key; on
the web they are reachable through the on-screen joystick and gamepads (see
[Web joystick](#web-joystick)).

In the Developer view, the user must click the Screen pane to capture TVC input.
Escape, focus loss, hiding the pane, or clicking another pane releases capture.
The Play view routes keyboard input directly.

### Typed text and phone keyboards

`Key::press_char` presses the matrix key for a character without a host key.
It uses a synthetic release code above the Unicode range, so it is unaffected
by mappings cached for physical keys. `KeyTyper` queues characters and holds
each for three emulated frames, then leaves one frame free so repeated
characters register. `Emu::type_text` (debugger), `Emu::append_typed_text`
(full web `text` events), and the lightweight `WasmTvc.typeText` all use it.
`\r` is Return and `\x08` is Backspace.

Both web bundles load `soft-keyboard.js`. On touch screens
(`pointer: coarse`) it shows a keyboard button that focuses a hidden
textarea, because a canvas cannot open a phone's on-screen keyboard. Typed
text is recovered by diffing the textarea's value against a two-character
sentinel. This also handles Android keyboards that compose whole words and
report keydown as `Unidentified` (keyCode 229). Key events with an empty
`event.code`, keyCode 229, or `isComposing` are left to that diff. Physical
keyboards still use the key handlers, which are attached to both the canvas
and the textarea. In full web, moving focus between the two releases held
keys but keeps Developer-mode screen capture.

The lightweight player emulates whole TV pictures (`lastFrameSeconds()`) against elapsed
`requestAnimationFrame` time, with at most 0.1 s of catch-up. It no longer
runs one frame per display refresh, which ran games too fast on 60, 90, and
120 Hz screens. Its letter and punctuation keys go through
`keyPressText` when `keyDown` has no fixed mapping.

iOS shrinks only the visual viewport when the on-screen keyboard opens.
`soft-keyboard.js` therefore copies `visualViewport.height` into the
`--view-height` CSS variable, and both pages size their body from it. In full
web the canvas shrinks, eframe's `ResizeObserver` resizes egui, and the TVC
screen is centered above the keyboard. The keyboard button follows the same
height. The hidden textarea sits at the top of the page so iOS never pans to
reveal it.

### Web joystick

Joystick input does not go through the host keymap. `Key` keeps a pressed
column mask per joystick port (`set_joystick(port, mask)`, port 0 = row 8,
port 1 = row 9, bits `JOY_*` in TVC column positions: 0x02 up, 0x04 down,
0x08 fire, 0x10 accelerator, 0x20 right, 0x40 left) and clears those bits
from the row when it is read, so a joystick and the arrow keys on row 8 never
release each other. A newly pressed bit stays down for at least
`JOY_HOLD_FRAMES` (three) emulated frames, counted at the end of
`Tvc::run_for_a_frame`, so a tap released before the next frame still
reaches the program. Focus loss releases the joysticks; a machine reset does
not. Zx82 and Cpc ignore joystick input.

Both web bundles load `soft-joystick.js`, which sends whole masks only when
they change: the full web as `{type: "joy", port, mask}` in the
`rtvcTakeKeyboardEvents` queue, the lightweight player through
`WasmTvc.setJoystick`.

- On touch screens (`pointer: coarse`) it draws a D-pad (eight directions from
  the touch angle, with a neutral centre) at the bottom left and Fire and Acc
  buttons at the bottom right. They use pointer capture, never take focus, and
  hide while the phone keyboard is open. A button beside the keyboard button
  shows or hides them; the choice is kept in `localStorage`
  (`rtvc-touch-joystick`).
- Gamepads are polled with `navigator.getGamepads()` each animation frame once
  `gamepadconnected` fires (browsers list a pad only after a button press).
  The standard mapping's D-pad or left stick (dead zone 0.5) gives the
  directions, A or X fire, B or Y the accelerator. The first pad drives row 8,
  the second row 9; the touch controls drive row 8 together with the first
  pad.
- `?joy=9` in the page URL moves the touch controls and the first pad to row
  9.
- In full web, Rust calls `rtvcSetJoystickAvailable` every frame: joystick
  input is taken only for a TVC in the Play view with no File Manager or
  Gamebase window open. Otherwise the controls hide and the sticks are
  released.

Bundled pages load `app.js`, `rtvc.js`, `soft-keyboard.js`, `soft-joystick.js`, `rtvc_bg.wasm`, and
`audio-worklet.js` with a `?v=<build id>` query (a hex timestamp set when the
bundle is written), because iOS Safari otherwise keeps running cached scripts
after a new build is deployed.

## Media Handling

### Cassette playback

A TVC tape is a TZX image, saved as `.tvt`
([info/tvc.md](tvc.md#tzx-representation)): each block is a pause, a turbo
block of the ROM's pilot, sync and bit timings with the bytes bit-reversed
(TZX is most significant bit first), and a tail tone. `Emu::insert_machine_tape`
takes a `.tvt` as it is and turns a `.cas`, or each `.cas` of a ZIP in name
order, into one ([tvc_tape.rs](../src/emulator/tvc_tape.rs) `TvcTapeFile`,
`encode_tzx`; the tape name is the file name upper-cased, at most 16
characters). The plain `.tzx` extension stays with the Zx82 and CPC.

The TVC's `TapeInterface` holds a `TapePlayer`, the same as the Zx82 and CPC.
It plays with PLAY down while a motor bit of port `05H` is set; port `59H`
reads its level. `decode_files` finds the TVC files on the tape again,
measuring edges as the ROM reader does and checking each block's CRCs, so
Devices > Tape can list them: a click winds to a file,
**Extract** saves it as `.cas`, and **Save as...** saves the tape as `.tvt`. Injection takes the file at
the tape position (see [Direct cassette injection](#direct-cassette-injection)). Dropping a `.tvt` loads and runs its first file
(`LOAD ""`, `RUN`); typed keys wait while the motor runs.

**Record** presses REC with PLAY. While it is down the player does not
advance and each run of the motor keeps the cycle of every output edge (ports
`50H`-`57H`). When the motor stops, `Emu` writes the run onto the tape image
at the tape position and drops what followed, as a cassette deck records over
a tape: each burst of edges between gaps of more than 100,000 cycles becomes
a turbo block when it decodes as one valid TVC block, and `13H` pulse
sequences of the measured lengths otherwise (`recording_to_tzx`,
`splice_recording`, using `TapeBlock::offset`). The tape is then wound to the
end of the recording. With no tape in, Record inserts a blank one, "new
tape.tvt"; a tape that came from a `.cas` is renamed to `.tvt`. Nothing is
written to disk until Save as.... Stop, Eject, inserting
another tape and loading a snapshot release REC. The status bar shows `REC` while it is down.

Snapshots keep the motor, output and the tape position, but not the tape;
loading one takes the tape out.

Command-line tools:

- `rtvc-cas2wav <input.cas|input.tvt>... <output.wav> [--name NAME]` renders
  the edges (`tape_edges`, `wav_samples`) as unsigned 8-bit mono 44.1 kHz:
  peaks `F8H`/`08H`, silence `80H` in the gaps. Several `.cas` files go on
  one tape; `--name`, or the old third argument, names a single `.cas`.
- `rtvc-tape list <tape.tvt|file.cas>...`, `rtvc-tape build <out.tvt>
  <file.cas|tape.tvt>... [--title TITLE]` (an archive-info `32H` title) and
  `rtvc-tape extract <tape.tvt> [NUMBER] [--out DIR]`, which writes each file
  as a `.cas` named after its tape name.

### Direct cassette injection

The optional fast injection path is an emulator convenience, not TVC hardware:

1. save the current MMU map;
2. set map `0xB0` to expose RAM through all CPU windows;
3. skip the 144-byte CAS header;
4. copy payload to BASIC program address `0x19EF`;
5. if the payload starts with a tokenized BASIC program, set `TEXT`/`CHAIN`/`TOP`
   (`1722H`/`1724H`/`1726H`) so `LIST` and `RUN` see it;
6. restore the previous map.

A non-zero CAS autostart byte (`-i` / `--inject`) queues `RUN` after injection,
matching Gamebase. **Inject** in the device panel still leaves you at the prompt.
**Reboot + inject** cold-boots the same machine to the BASIC prompt at once,
whatever the Fast boot setting, keeps the media and then injects; it does not
type `RUN` either.

An injected file becomes the inserted tape (`inject_and_insert`); a tape that is
already in keeps its position. The active device does not change. The IDE's Run
writes its program to memory only and leaves the user's tape in the deck.
Many machine-code programs include a small BASIC loader that calls code near
`0x1B00`.

### Floppy and archives

DSK bytes can be attached to drives A: (0) and B: (1) of an HBF card. With
several HBF cards, `Emu` numbers disk units two per card in slot order: units
0 and 1 are the first card's A: and B:, units 2 and 3 the second card's, and so
on. Single-card behavior and the drive-based APIs are unchanged. The
device panel and the status bar show each card with its own A: and B:, and
`EMUI` stores one media name per unit. The disk
model parses FAT12 boot-sector geometry and supports the controller paths
needed by the included software, including restore, seek, step in, step out,
read sector, write sector, read address, and force interrupt. FD1793 behavior
is not yet a complete cycle-accurate implementation.

The `rtvc-dsk` utility can inspect legacy TVC/MSX-DOS style FAT12 images whose
boot sectors omit the PC `55 AA` signature and reuse later BPB bytes for boot
code. It can also create formatted images and copy host files into them:

```bash
cargo run --bin rtvc-dsk -- new720 game.dsk
cargo run --bin rtvc-dsk -- put game.dsk:HELLO.TXT local.txt
cargo run --bin rtvc-dsk -- dir game.dsk
cargo run --bin rtvc-dsk -- cat game.dsk:HELLO.TXT
cargo run --bin rtvc-dsk -- get game.dsk:HELLO.TXT local-copy.txt
```

The disk image code is shared in [dsk.rs](../src/emulator/dsk.rs): `rtvc-dsk`,
**New 360K** and **New 720K** in the device panel, and the file manager use the same `format`
(VT-DOS boot sector `EB FE 90`, OEM `DiskMgr1`) and `DskImage`, an image held
in memory that lists, reads, writes, and deletes files. `DskImage` opens the
FAT with access-date updates off, so reading files leaves the image bytes
unchanged. Writes take DOS 8.3 names only (`dos_name` upper-cases a host name
and cuts the stem to 8 and the extension to 3 characters) and fail with
`StorageFull` before touching the image when the file does not fit.

The CLI accepts up to two `-d` arguments: the first mounts on drive A:, the
second on drive B:. The device panel has Open file, New 360K, New 720K,
Save as and Eject for each drive.
New disks are formatted as FAT12 images with TVC-compatible boot-sector bytes.
Native `.dsk` files loaded from an existing host path are written back
automatically after emulated sector writes. Browser-loaded disks, ZIP members,
and unsaved empty disks remain in memory until the user chooses Save as....
Eject empties the drive, which then reads not ready. Unsaved changes are asked
about first, see [Device Panel and Active Device](#device-panel-and-active-device).

A machine change (`Emu::reload`) carries the disks and the tape over as they are
in memory, unsaved changes included, and rewinds the tape. Disks stay with their
slot; those of a removed VT-DOS card go to one that the same change adds, else
they are ejected. The Machine settings dialog asks before
a change that would eject an unsaved disk; the IDE's Run refuses it.

Native builds can open ZIP archives and recursively select CAS or DSK members.
The lightweight WASM core excludes zip support.

### Expansion cards

[expansion.rs](../src/emulator/expansion.rs) models the connector. Each
slot holds an optional `Card` (`Hbf` or `HostFile`), and `Card` implements the
`SlotDevice` trait by matching on the variant: two-bit `id_bits`, EXT-window
`mem_read`/`mem_peek`/`mem_write`, `io_read`/`io_write` with the full 16-bit
port address, `irq_active`, `reset`, and snapshot state. Any card kind may sit
in any slot, and several cards of one kind may coexist. NMI, wait states and
time-based `advance` stay out of the trait until a card needs them.

`ExpansionSlots` routes `0x10-0x4F` and the EXT window per slot, builds the
`0x5A` identifier byte, and keeps the per-slot interrupt enables written
through bit 7 of `0x58-0x5B` (disabled at reset). Port `0x59`/`0x5D` bits 0-3
report enabled card requests, and the CPU interrupt line is the OR of the
shared cursor/sound request and those slot requests. Neither current card
raises an interrupt. FDC write logging covers the ports of every slot holding
an HBF card and names the slot for non-zero slots.

`Tvc::attach_card(slot, ExpansionCard, rom)` plugs a card in, and
`load_disk`, `disk_dirty` and `clear_disk_dirty` take a slot and a drive.
`Tvc::add_rom` no longer turns a `*DOS*` ROM into an HBF card; machine
setup places cards through `MachineType::rom_uses` (HBF ROM files) and
`attach_builtin_cards` (cards with an embedded ROM). The lightweight WASM
`addRom` keeps the old `*DOS*` meaning for JavaScript callers.

### Host file card

The host file card (`hostfile`, ID bits `11`) gives TVC software a `FILE`
device backed by one folder, the **host folder**: the open IDE project's
folder, or `A` in the [rtvc root folder](#rtvc-root-folder) (native
directory or browser storage) without a project. Its
ROM, [RTVC-HOSTFILE.asm](../roms/RTVC-HOSTFILE.asm), is original rtvc code
assembled with `rtvc-asm` and embedded with `include_bytes!`; a unit test
reassembles the source and compares it with the checked-in
`RTVC-HOSTFILE.ROM`. The idea comes from ep128emu's `tvcfileio.s`, but no code
is shared: rtvc uses card I/O ports instead of an `ED FE` trap and keeps CAS
handling in Rust.

The ROM's `MOPS` header registers the name `FILE`. Its init routine derives
the slot from `IX`, resets the card, and, when the card's default-device flag
is set, writes `0x80 | slot` to `0x0B05`/`0x0B0D` so BASIC `LOAD`, `SAVE`,
`OPEN` and friends use the card instead of the cassette. Cards are initialized
in slot order, so with HBF and the host file card both claiming channel 5 the
higher slot wins. Without the flag, `POKE 2821,128+slot` and
`POKE 2829,128+slot` select the card manually. Implemented device functions:
character I/O, block I/O, open/create, close, verify, and seek from start,
current position or end (`BC:DE` offset, functions 6-8, as in ep128emu's ROM).

Card-local ports:

| Offset | Read | Write |
| ---: | --- | --- |
| `0` | status of the last command or data access | command |
| `1` | next input byte | append output byte |
| `2` | — | append one file name byte |
| `3` | bit 0 input exhausted, bit 1 input open, bit 2 output open | — |
| `4-7` | 32-bit parameter/result, little-endian | 32-bit parameter |
| `8` | bit 0 register as default device | — |
| `F` | signature `'H'` | — |

Commands: `00` no-op (status `0`), `01` close all without committing, `02`
clear name, `03` open input (parameter byte 0 returns the CAS file type), `04`
create output (parameter byte 0 selects `0x11` unbuffered or `0x01`
buffered), `05` close input, `06` close output and commit, `07-09` input seek
set/current/end, `0A-0C` output seek set/current/end (signed offset for
current/end; the new position is returned in the parameter). Opening a new
input replaces the old one; creating an output while one is open commits the
first. Closing a file that is not open succeeds.

Status codes: `0xA1` file not found, `0xAD` host store failure, `0xE7` invalid
CAS container, `0xE9` file not open, `0xEC` end of file or seek beyond the
end, `0xFF` unknown command; the ROM adds `0xE8` for verify mismatches.

Files are buffered whole: opening reads the file, closing an output writes it.
`.cas` files are presented to the OS from offset `0x80`, the 16-byte program
header, which is the stream the cassette routines expect. The 128-byte
container block is stripped on read and rebuilt with
`cas::encode_cas_container` on close; files with other extensions are raw
bytes. A program saved through the card therefore loads through the tape path
too.

Drive prefixes: the card once had two drives. A leading `A:` or `B:` (either
case, after leading spaces) is still removed (`host_file::strip_drive`), so
`SAVE "B:NAME"` writes `name.cas` in the host folder. The TVC OS passes the
whole name, colon included, to the `FILE` device on BASIC 1.2 and 2.2, so the
ROM has no drive logic. Without a store the card reports not found on open
and a store failure on create. Card snapshot version 3 drops the per-file
drive byte of version 2; versions 1 and 2 load.

Name mapping: the TVC name is trimmed, lowercased, and every character outside
`a-z 0-9 - _ .` becomes `_` (a leading `.` too), so the result is always one
safe path component; an empty name becomes `start`. Opening for input tries
`<name>.cas`, then `<name>`, matched case-insensitively against the store's
file list. Creating a file without an extension writes `<name>.cas`.

The host folder is a flat `HostFileStore` (`list`, `read`, `write`,
`HostFileCard::set_store`). `Emu` builds it from `Emu::host_folder`:
`files::DriveStore` presents one root folder, and on native an absolute
folder (the legacy `host_file_dir`) uses `DirStore`, which serves one
directory, created on first write, and rejects any name that is not a single
normal path component. Opening or closing an IDE project calls
`Emu::set_host_folder` at once; files already open are written to the new
folder on close. `MemoryStore` remains for the lightweight WASM player. Open
files, the name buffer and the parameter register are saved in the card's
snapshot chunk; the store contents and folder are not, so a restored card
uses the current folder.

When a host file card is fitted, its entry in the device panel
(`ex<n>: Host folder`) shows the folder and the projects to open, the same
list as the IDE's. The card always claims the LOAD/SAVE device at its
init; the boot default (see
[Device Panel and Active Device](#device-panel-and-active-device)) overrides
it. The entry also has:

- Native: the root folder and a Choose root folder button.
- Full web: Upload file (into the host folder) and Download (any root
  file).
- Lightweight WASM: `attachCard(slot, "hostfile" | "vtdos12", rom)`,
  `putHostFile(name, bytes)`, `getHostFile(name)`, `listHostFiles()` and
  `loadSlotDisk(slot, drive, name, bytes)`; files are kept in memory.

### rtvc root folder

User files live under one root folder, a
[`files::FileStore`](../src/emulator/files.rs) of `/`-separated paths relative
to the root. Paths are normalized and `..`, absolute paths, and names with `:`
are rejected, so nothing reaches outside the root. Listings show folders
first, then files, case-insensitively sorted, without dot files.

- Native: `RootDir` over a directory, `root_dir` in `rtvc.toml`, default
  `~/Documents/rtvc` (`rtvc/` beside `roms/` without a home folder). Folders
  are created on first write. `--root-dir <path>` overrides the folder for one
  run without saving it; changing the root in the settings during that run
  saves the new one.
- Full web: `MemoryRoot`, loaded whole at start from the IndexedDB `files`
  store (`{ path, bytes, modified }`, keyed by path). Every write, delete,
  and rename is queued as a `files::Change`; once per frame the UI sends the
  frame's changes to `rtvcApplyFileChanges`, which applies each batch in one
  transaction, strictly after the previous batch. Database version 2 added
  the store and moved version 1 `recent-media` records of kind `hostfile`
  into it under `A/`.

The host folder is the open project's folder (`project` in the settings),
else `A`. Migration on native: without a project, a legacy `host_file_dir`
setting, or else an existing `files/` folder beside `roms/`, is served as an
absolute folder, so programs saved before the root keep loading. The
`drive_a` setting of development builds becomes `project` when it names a root folder other
than `A`, or `host_file_dir` when it is absolute; `drive_b` is ignored.

### File manager

**File > File Manager...** (native and full web) opens a two-panel window
over the rtvc root folder, in the style of Norton Commander. Each panel shows a
folder; Enter on a `.dsk` file opens the image as a folder, and `..` leaves it.
Keys: Tab switches panels, arrows, Page Up/Down, Home and End move, Insert or
Space marks, Backspace goes up, and F3 view (text or hex dump), F5 copy, F6
move, Shift+F6 rename, F7 new folder, F8 or Delete delete, Escape closes; the same actions are
buttons, with **New DSK**, **Upload**, and **Download**. Machine keyboard input
is off while the window is open. It is a floating window rather than a dock
pane on purpose: it is used from the Play view too, which has no dock.

The operations are in [file_manager.rs](../src/ui/file_manager.rs) and work on
`Location` values (a root folder, optionally a folder inside a DSK image)
without the UI, so they are unit tested. Copies plan first
(`plan_transfer`): conflicts are listed for confirmation, a folder cannot go
into itself or into a DSK image (images keep a flat root as VT-DOS writes
them), and host names become DOS 8.3 names inside images. A transfer reads
each touched image once and saves it once at the end. Busy paths, the
host folder and, on native, DSK files mounted in an HBF drive,
cannot be deleted, moved, or written into. The panels refresh every second, so
files saved by the emulated machine appear.

Download saves one file directly; several files go to a chosen folder on
native and into `rtvc-files.zip` on web. On web, the canvas key handler queues
keys for the emulator, so the window gets them through
`FileManager::web_key`; the F3, F5 to F8 keys are only taken from the browser
while the window is open (`rtvcSetFileManagerOpen`), so F5 still reloads the
page otherwise.

### IDE and projects

The user-facing description is the [IDE User Guide](ide.md); this section
covers the implementation.

The IDE pane ([ide.rs](../src/ui/ide.rs)) edits the files of one **project**
([project.rs](../src/ui/project.rs)). In the Developer view it is one dock
tab, `WorkspaceTab::Ide`, opened from View > Panes or arranged by **View >
Layout > IDE** (IDE left, Screen above IO Log right). Workspaces saved with
the old `Ide(A)`/`Ide(B)` tabs load with one IDE tab
(`workspace::merge_ide_panes`). The Play view shows just the Screen.

- A project is a root folder holding `project.toml`:

  ```toml
  name = "Laser Squad"
  entry = "main.asm"                     # Build and Run start here
  machine = "64kplus,tvc12,ex1:hostfile" # what Run boots
  run = "inject"                         # or "load"
  ```

  Every key is optional (`machine` defaults to `DEV_BOOT_MACHINE`). The file
  is edited line by line, so comments and unknown keys survive a save.
  **New project...** creates `<name>/` with `project.toml` and a starter
  `main.asm` (prints a line through `RST 30H`/`DB 22H` and returns to BASIC)
  or `main.bas`. **Open project** lists root folders down to three levels that
  hold a `project.toml`; **Make project from folder** writes one into a
  top-level folder, guessing the entry (`main.asm`/`main.bas`, or the only
  source). **Open file** edits a loose file, which is never built. The open
  project and file are stored in the settings (`project`, `project_file`;
  `ide_a_file` of development builds is read as `project_file`). A project whose folder is
  gone on start is closed with a status message.
- Opening a project points the host file card at its folder (see
  [Host file card](#host-file-card)) and clears the debugger's program
  labels. **Use current machine for project** in the Machine menu writes the
  current machine id to `machine`.
- The tool row has the Project menu, a file selector over the project
  folder (subfolders open in place, `..` stops at the project folder; files
  with unsaved changes show `*`), New, Save, Run with a `⏷` menu (**Run full
  screen**, **Always run full screen**), Build, and `...`; on the right the
  entry, language and cursor position. The `...` menu has **Set as entry
  file** (`.asm` or `.bas` inside the project; not `.inc`, and not a file
  whose symbols file would be `project.toml`), **Boot this disk** for a
  `.dsk` (inserts it into drive 0 and cold-boots; needs a VT-DOS card), and
  **Renumber** for BASIC. Run and Build are disabled, with the reason as a
  hint, without a project or an entry.
  Buffers are kept per path, so a file keeps its edits while another is
  open. Unsaved buffers stay in memory while the app runs. Closing the desktop
  window with unsaved buffers opens a dialog (Save and Quit, Quit Without
  Saving, Cancel; `Ide::save_all`); the web page asks through
  `beforeunload`, kept in step by `rtvcSetUnsaved`. A file is reloaded from
  the store when it is reopened without unsaved changes, so files the TVC
  saved appear.
- The editor is egui's `TextEdit` with a line-number gutter, no wrapping, and
  a highlighting layouter: BASIC line numbers, keywords (from the tokenizer's
  table), strings, `REM`/`!` comments; ASM labels in column 0, the first
  word (mnemonic or directive), registers and conditions, numbers, strings,
  and `;` comments. `.cas`, `.dsk` and other binaries show a hex view
  (offset, bytes, ASCII; as many columns of 8 as fit) under a header with
  the size, and for a CAS image the file type and a **BASIC listing**
  toggle.
- `.gfx` files open in the image editor
  ([gfx_editor.rs](../src/ui/gfx_editor.rs); the format and packing are in
  [gfx.rs](../src/emulator/gfx.rs), shared with `INCGFX`). The `.gfx` text
  stays the pane's buffer, so Save, the unsaved mark and the quit prompt
  work as for code; every edit writes the whole file again, so comments
  are not kept. **Text** in the tool row shows the source, **Image** goes
  back. The editor has a sprite selector (add, delete, rename, width and
  height; widths step by whole bytes), the mode (changing it rounds widths
  up and clamps pixel values), Pen, Line, Rect, Fill and Pick tools (keys
  P, L, R, F, I; the right button draws 0), a grid with a stronger line at
  each byte, zoom (Ctrl+wheel), colour swatches (right-click a 2- or
  4-colour entry to change the palette colour) and undo/redo (Ctrl+Z,
  Ctrl+Shift+Z) for the session. Pixels are drawn with the mode's aspect
  (2 colours 1:2, 4 colours 1:1, 16 colours 2:1). An empty file offers a
  new 2-, 4- or 16-colour image with one 16x16 sprite; a file that does not
  parse shows the error and opens as text.
- **Select** (key S) drags a box; dragging inside it moves the pixels,
  which are lifted on the first move (the sprite keeps the pixels under
  them, so the block can pass over others; the block itself is opaque).
  Arrows nudge it a pixel, with Shift a byte across or 8 rows down; Delete
  clears it to 0, Escape or a click outside drops it, Ctrl+A selects the
  sprite. Copy, Cut and Paste use the system clipboard as `.gfx` pixel
  rows (`.` and hex digits), so rows pasted from the Text view or another
  editor work too, with an internal copy where the host sends only the key
  (browser automation). A paste lands at the selection's corner, or the top
  left, as a lifted selection. **Crop** cuts the sprite down to the
  selection and **New sprite** makes one from it, both widened to whole
  bytes. The canvas takes its id from the editor so the keys reach it
  (before, the tool keys did not work).
- **Grab screen** adds the TVC screen as a sprite, `SCREEN` (then
  `SCREEN2`, ...), as the CRTC shows it (`Vid::screen_capture`: start
  address, rows and rasters, normally 64 bytes by 240 lines) unpacked in
  the screen's mode, with the screen's 2- or 4-colour palette. An image
  with sprites in another mode refuses it; an empty file offers **From the
  TVC screen**, which takes the screen's mode.
- `.sfx` files open in the sound editor
  ([sfx_editor.rs](../src/ui/sfx_editor.rs); the format, note pitches,
  `INCSFX` tables and BASIC lines are in [sfx.rs](../src/emulator/sfx.rs)),
  with the same text buffer, **Text**/**Sound** toggle and undo as the image
  editor. An effect is a row of steps (a note or rest, volume 0-15 and a
  length in 20 ms ticks, by default the effect's speed). The grid shows each
  step as a pitch bar over the notes G1 to C7 (orange for a `PITCH` that is
  no exact note) and a volume bar below; a drag draws notes, a right-drag
  rests and a drag on the lower bars volumes, filling every column between
  two pointer samples. The tool row has the effect selector (add, delete,
  rename), Speed (steps of the old speed's length take the new one), Steps,
  the length in seconds, Play/Stop, Undo/Redo, **Copy BASIC**
  (`SOUND` lines from 1000, three steps a line) and **Copy for songs** (the
  effect as a `.mus` instrument for the Tier 0 player,
  `music::instrument_from_sfx`). The step row edits the
  selected step: Rest, Note, `PITCH`, Volume, Length, Insert, Delete. Keys on
  the grid: Space plays, Left/Right select, Up/Down move the note a
  semitone (Shift: an octave), `.` rests, `I` inserts, Delete removes.
  **Play** renders the effect through a fresh `SoundTimer`
  (`sound::render_tones`), each step as long as it is heard, and hands the
  samples to the app (`Ide::take_sound_preview`). The app mixes them into
  the TVC's samples while the machine runs, and while it is paused sends
  them on the host clock, 60 ms ahead (`EmuApp::push_sound_preview_alone`).
  The grid shows the play position, started when the preview reaches the
  output (after the sound queued before it). Exports add the tick the ROM's
  `TONE_SET` takes off a tone that another follows
  ([tvc.md](tvc.md#firmware-tones)).
- Each pane keeps its last highlighted `LayoutJob` and gutter job and reuses
  them while the text and colours are unchanged; the jobs still go to egui
  every frame, because egui keeps only galleys used in the last frame and
  caches each line separately, so an edit re-lays out one line plus the
  join. Measured (`editor_speed_on_rom_listings`, native release): a
  7,640-line file costs 1.0 ms per unchanged frame (2.2 ms without the
  cache), 10 ms per edit, 28 ms to open. In the browser a 1,500-line file
  took 6-8 ms per idle frame and 18-28 ms per typed key; 7,600 lines took
  80-100 ms per key. TextEdit lays out and paints the whole text, so a
  custom widget drawing only visible lines is the remaining step if TVC
  sources ever grow that large.
- Build and Run ([studio.rs](../src/studio/studio.rs)) save every buffer,
  then build the project's **entry**, whichever file is open.
  `.bas` is tokenized into a CAS image as `rtvc-tocas` does; `.asm` is
  assembled at origin 0 and wrapped with `tvc_cas_payload`, so the source
  needs an `ORG` in the CAS load range. `INCLUDE`, `INCBIN` and `IMPORT`
  read the root folder relative to the including file (`..` may step up,
  not out of the root; a leading `/` starts at the root). Build writes
  `<stem>.cas` and, for ASM, `<stem>.toml` (`rtvc-asm-v1`, written by
  `asm::render_rtvc_asm_v1`, shared with `rtvc-asm`) beside the entry, and
  shows the sizes. Every build replaces the debugger's **program labels**
  (`BuildOutput::labels`: the symbols inside the assembled segments, so
  `EQU` constants are left out; empty for BASIC). The disassembly prints a
  `label:` line before a labelled address, and the breakpoints view names
  addresses, program labels first, then ROM symbols.
- Run (`Ctrl+R`, `Ctrl+Enter`; web shows `Ctrl+Enter`) cold-boots the
  project's machine to the BASIC prompt (`Emu::cold_boot_to_prompt`): the
  same machine resets in place with `COLD_FLAG` (U0 `0B22H` = `FFH`) set,
  another machine is built fresh, and in both cases the inserted tape, DSKs
  and host folder stay. Run writes the CAS (and the ASM `.toml`) beside the
  entry as Build does, so that file is always the program that last ran.
  Then, by `run`: `inject` writes the CAS into RAM and types `RUN`
  (`Emu::run_program`; a failed file write is reported in the status but
  does not stop it); `load` makes the host file card the LOAD/SAVE device
  and types `LOAD "<STEM>"` and `RUN` (`Emu::run_program_from_host_folder`;
  refused without a host file card or when the write failed). The typed `RUN` waits until the load returns to the prompt.
  The Screen gets the keyboard by capturing it; **Run full screen**, or Run
  with **Always run full screen** (`run_full_screen` in the settings), also
  turns the Developer view off. **Run without reset** (`Ctrl+Shift+R`, or
  Shift-click Run) uses the current TVC instead; there is no check yet that
  it is at the BASIC prompt. Errors (`file:line: message`) appear under the
  tool row; clicking one opens its file (an included one, or the entry) and
  moves the cursor to the line, which the gutter marks.
- BASIC files have a `...` menu with **Renumber** (`basic::renumber`): a
  start and step (10 and 10 by default), new numbers in line order, and the
  targets after `GOTO`, `GOSUB` (with `ON ...` lists), `THEN`, `ELSE` and
  `RESTORE` updated outside strings, `REM` and `DATA`. Blank lines are
  dropped; jumps to missing lines are left as they were and counted in the
  status. The buffer changes but is not saved. Hungarian letters in source
  are tokenized to their TVC codes (see [basic.md](basic.md#tokenized-program-format)).
- ``Ctrl+` `` toggles View > Developer view. It is taken before the TVC sees
  the key; on the web egui gets the key even while the canvas has focus, so
  the canvas key queue only keeps it from the TVC. Turning the tools off
  drops editor focus and `rtvcFocusScreen` refocuses the canvas, because the
  TVC's web keys are read from the canvas element.
- `Ctrl+1`–`4` switch views: the Play view, the Debug layout, the IDE layout,
  and the file manager open or closed (`switch_view`). `take_view_shortcut`
  matches the physical number key with Ctrl, Shift allowed and Alt or Cmd
  not, so `Ctrl+Shift+1`–`4` work too: browsers on Windows and Linux keep
  `Ctrl+1`–`8` for tabs, and Shift changes the logical key (on a Hungarian
  layout `Shift+1` is `'`). Both use the physical Ctrl on macOS. The web
  canvas queue drops codes 49–52 while Ctrl is held, as for ``Ctrl+` ``.
- `Ctrl+S`, `Ctrl+R`, `Ctrl+Shift+R`, `Ctrl+Enter` and `Ctrl+B` (Cmd on macOS)
  are taken while the pane's editor has focus, and run after the editor has
  drawn, so text typed in the same frame is included.
- Editing keys, also taken while the editor has focus: `Ctrl+F` opens a find
  row (case-insensitive; Enter or Next selects the next match, Shift+Enter or
  Previous the one before, wrapping; F3 and Shift+F3 repeat from the
  editor), `Ctrl+G` goes to a line, `Ctrl+/` toggles a comment on the
  selected lines (`!` after the line number in BASIC, `;` at the start in
  ASM; removed when every non-empty line has one), and Tab or Shift+Tab with
  several lines selected indents them by a tab or removes a tab or up to four
  spaces. A single Tab inserts a tab. egui draws a selection only in the
  focused editor, so a found match moves focus there. Esc closes the row.

### Gamebase

Gamebase launches boot a fresh TVC 1.2 VT-DOS machine (`GAMEBASE_MACHINE`,
`64kplus,tvc12,ex0:vtdos12`) to the BASIC prompt with `Emu::boot_to_prompt`
(a fast boot run at once, whatever the Fast boot setting), attach or inject
media, start emulation, and
type `RUN` for CAS or `LOAD "*"` for DSK. The launched archive member is
written to `gamebase/<archive stem>/<file>` in the root folder (names reduced
to `A-Z a-z 0-9 - _ .`), on native and web; native then attaches that file,
so DSK writes go to it. Older native downloads in `rtvc-media/` beside
`rtvc.toml` are no longer used, but recent-list entries that point there
still open.

The Gamebase details pane shows a `Web:` link for loadable entries:
`https://teki.one/rtvc/?run=<archive URL>`, which makes the hosted web build
fetch the entry's archive from `teki.one/tvc_games/Games/` and start it through
the `?run=` path below. That path takes the ZIP's first `.cas`/`.dsk`, not the
catalog's `FileToRun`, so a multi-media archive may start a different member.

Dropping a file onto the native or full web window uses the same launch path.
A `.cas` is injected and a `.dsk` is attached to drive A:. A ZIP resolves to
its first `.rtvcsnap` member as a snapshot, otherwise to its first `.cas` or
`.dsk` member. `.rtvcsnap` and `.z80` files load as states without a reboot;
an `.rtvcsnap` switches to the TVC, Zx82, or CPC it was saved on.
A name with no extension, such as a `?run=` download link, is typed by
content (`sniff_media_extension`): a ZIP signature; a CAS whose type byte is
11H or 01H and whose header block count and final block size give the file
length, allowing up to 127 bytes of trailing padding (some files are padded to
a whole 128-byte block); otherwise a raw DSK of whole 512-byte sectors and at least 160 KB.
Anything else is rejected, and named files are still typed by extension only.
Native `.cas`/`.dsk` drops stay file-backed like disks opened in the device panel; web
drops are added to the IndexedDB recent lists. Classification lives in
`classify_dropped_media` in [emu.rs](../src/emulator/emu.rs).

## Command-Line Helper Assembler

`cargo run --bin rtvc-asm -- [--origin <addr>] [-o output.toml] input.asm`
assembles small Z80 helper sources through the same two-pass assembler used by
the debugger. It currently emits versioned TOML for later linker and
injection tooling. The TCP debugger client can load this output with
`loadasm <path.toml>`. See [assembler.md](assembler.md) for source syntax, TOML
schema, command-line options, and debugger loading details.

## Command-Line BASIC Compiler

`cargo run --bin rtvc-basic -- input.bas -o output.cas` tokenizes numbered TVC
BASIC source into a CAS image using the BASIC 1.2 keyword table. Default CAS
headers match a BASIC `SAVE`. Pass `--format bin` for the raw payload, `--auto`
to set the autostart byte, and `-` to read source from stdin. The compiler
rejects payloads above the standard 64K TVC BASIC memory ceiling of 42,256
bytes, including the program terminator. Runtime allocations and machine
memory reservations can require a smaller program.

See [basic.md](basic.md#tokenized-program-format) for the in-memory line format
and tokenization rules.

## Command-Line CAS Converter

`cargo run --bin rtvc-tocas -- input.bas helper.asm out.toml` converts one or more
`.bas`, `.asm`, and `rtvc-asm-v1` TOML sources to sibling `.cas` files. `.bas`
inputs use the same path as `rtvc-basic`; `.asm` inputs use the same path as
`rtvc-asm --format cas`, including the copy stub for programs outside
`BASIC_START`. TOML inputs are sorted by address and flattened from
`19EFH` through the highest exclusive end, with gaps zero-filled. The first
segment must start at `19EFH` and contain a tokenized BASIC program or launch
stub (trailing machine code after the `00H` terminator is allowed). Relocated
BASIC-only images at `4000H` are rejected; exclusive end must be at most
`C000H`. The CAS header uses the ASM autostart profile (`FFH`, load `19EFH`).
The command prints payload versus padding sizes. The linear payload owns the
whole span: zeroes in gaps are part of the cassette image. TOML inputs get
no relocating loader. The output path is the source path with the extension
replaced by `.cas`. Files with any other extension are printed and skipped.

## ZX Spectrum TAP Conversion

`cargo run --bin rtvc-tap2toml -- input.tap -o output.toml` converts a standard
ZX Spectrum 48K TAP image to versioned `rtvc-zx-tap-v1` TOML. CODE blocks
become byte-array segments, PROGRAM blocks include decoded BASIC lines, and
non-standard data flags are preserved as raw blocks. The output also records
the original tape order, SHA-256 provenance, and TVC bridge mapping hints.

Use `-` as the input path to read from standard input. If `-o` is omitted, the
TOML is written to standard output.

## Music Songs

`.mus` is one text format for every music engine
([src/emulator/music.rs](../src/emulator/music.rs); its module comment is
the format reference). `song NAME engine=tier0|3ch_adsr speed= groove=`
picks the engine; `voice=2` makes a one-voice engine (Tier 0) play channel
2 (or 3) instead of 1, with the drums still from the drum lane (stored on
channel 1). The music editor sets it with **plays 1 2 3** beside the
engine. Instruments have a volume list (one entry per 20 ms tick,
`VxN` for N ticks, `|` for the loop start), a pitch list (semitones and fine
steps per tick, `n` for noise; chords are arpeggio pitch lists), `slide=`,
`priority=`, `note=` and `decay=`. A section's rows have up to three
channels: one row per line with cells split by `|`, or, for channel 1 only,
several rows to a line. A cell is a note, `.` (hold) or `-` (rest), with an
instrument name and `*drum` instruments; `xN` repeats the row as holds.
`play` lists the sections, with `loop=`. A file without `play` holds only
instruments, for effects. `to_text` writes a song back in a canonical form
that parses to the same song.

Every field is kept whatever the engine, so switching engines loses nothing;
`check` lists what the chosen engine will not play (an engine profile says
its channels, note range, drums, tables, decay, groove and loop point).
`cargo run --bin rtvc-mus -- song.mus -o song.inc [--label SONG] [--engine
NAME]` prints those warnings and compiles for the engine:
[src/emulator/mus0.rs](../src/emulator/mus0.rs) for Tier 0 (channel 1),
[src/emulator/mus3.rs](../src/emulator/mus3.rs) for `3ch_adsr` (one pass
through the play order, packed as below; `decay=` becomes `ADSRxx` prefixes,
default 9, and the song's ticks per row become `label_BPM`). Notes outside
an engine's range move by octaves. Examples:
[coding/music/tier0-demo.mus](../coding/music/tier0-demo.mus) and
[coding/music/adsr-demo.mus](../coding/music/adsr-demo.mus).

Importers ([src/emulator/mus_import.rs](../src/emulator/mus_import.rs); its
module comment is the MML reference) turn MML text and Standard MIDI Files
(format 0 or 1) into songs: notes land on a grid of sixteenths (a note
shorter than half a row is dropped), the tempo gives the speed (750 / BPM
ticks a row; with MML tempo changes, the tempo played longest sets the
grid and passages at other tempos stretch or shrink on it), rows go into sections of 64 and a repeated section is played
again rather than copied. A channel plays one note at a time: the later
note cuts the earlier, and in a MIDI chord the highest note stays (the
lowest on channel 2, the bass). One channel gives a Tier 0 song, more give
`3ch_adsr`, with default instruments. MIDI drums (channel 10) are counted
but not imported. `rtvc-mus --import tune.mml|tune.mid -o song.mus
[--tracks 2,1,3]` lists a MIDI file's tracks (name, notes, range) and takes
up to three in channel order; without `--tracks` it takes the highest, the
lowest and then the busiest. Mabinogi MML (`MML@melody,chord1,chord2;`,
with `n` note numbers and any length) is recognised by its `MML@`: what it
does not understand is skipped, and the long tied note many such songs
open with to set up the tempo is dropped. The music editor's start screen
imports pasted MML. Converted music by other people stays theirs.

In the IDE a `.mus` file opens in the text editor with a play row
([src/ui/music_pane.rs](../src/ui/music_pane.rs)): ⏮ (back to the start),
Play, Play from cursor (Play from row in the music editor), Stop, the loop
mode, mute toggles for channels 1-3 and **In machine**. The loop mode says
how play goes on after the end (`music_play::LoopMode`, in both places):
**Loop song** plays the play order and then the song's own loop (`loop=`);
**Loop section** plays the section play starts in again and again (from
the top: the section the music editor shows); **Play once** plays to the
end of the play order and then a silent section, and the editor stops when
the end is heard ("Played to the end"), the mark back where play started.
[src/emulator/music_play.rs](../src/emulator/music_play.rs) builds a program
from the song, its engine's player (the `coding/lib` sources are built into
the binary) and an idle loop. By default Play runs it in the editor: the
pane keeps a hidden machine of its own (the project's machine type, fast
frame video), boots it once and saves a snapshot at the BASIC prompt; each
play loads that snapshot, injects the CAS, types `RUN` and runs the machine
until the program's marker word appears (about 17 frames, 15 ms in a
release build), so the song starts at once and the Screen's machine is
left alone. Each frame the app runs the hidden machine until 120 ms of its
sound is queued and mixes it into the audio output beside the TVC's (the
sound editor's preview queue), and the music editor draws a play mark at
the row heard (`music_play::position_at`, from the frames run less the
sound still queued). Stop leaves the mark (dimmer) at the row heard, and
Play goes on from it; Space in the editor plays and stops the same way.
Clicking or dragging along the row numbers under the grid moves the mark,
and while a song plays it plays again from there at once. Play from row
starts at the selected row and puts the mark there; ⏮ clears the mark, so
Play starts at the top (and restarts a song playing). The mark is a row,
so play goes on with each channel's instrument at that row, but envelopes
start again. While the song plays the editor follows the mark: when it
enters another section the view switches to it (once; you can look at
another section until the next change), and the grid scrolls sideways to
keep the mark in view. Edits are heard while the song plays, in the music
editor and in the text: each change of the text is compiled again with
the same play settings. If the program keeps its layout (the same length
and every label at the same address: the song data's codes are single
bytes, or fixed pairs in Tier 0 pitch tables, so every code then starts
where it did) and the timing stays (engine, speed, groove, play order,
loop and rows per section), only the changed bytes are written into the
running program (`music_play::patch`): play goes on undisturbed and the
change is heard when the player reads it (a note when play reaches it, an
instrument's envelope on its next tick). Any other edit makes play start
again from the row heard when the next row begins, so notes sounding then
start their envelopes again; a row the edit removed goes to the top of
its section, a removed section to the top of the song. The position also
knows its place in the play order (`music_play::place_at`,
`PlayOptions::from_order`), so a restart, and Play after Stop, in a
section the order plays more than once goes on from that place, not the
first. Text that
does not parse is skipped until it does. Placing or moving a note plays that row of that
channel on its own for as long as it is held (8-50 ticks), unless a song
is playing. Switching to another file stops play in the editor. With **In
machine** Play runs the program like Run instead (cold boot of the
project's machine, or the current one without a project, then the CAS is
injected and `RUN` typed). Play from cursor starts at the first row on or
after the cursor's line in its section, with each channel's instrument at
that point, then plays the rest of the play order and the whole song with
its loop; a section outside the play order loops alone. Muted channels
hold. Parse errors go to the message row with their line; engine warnings
go to the status line. Stop in the machine writes a flag the program's idle
loop checks: it stops its player and returns to BASIC; in the editor it
just stops running the hidden machine. A marker word (`A55AH` while the
player runs) tells the IDE that the program is running, and that it ended
or the machine was reset.

The music editor ([src/ui/mus_editor.rs](../src/ui/mus_editor.rs)) is the
default view of a `.mus` file; the toolbar button switches to the text. Like
the sound editor, it keeps the `.mus` text as the saved buffer and writes it
again through `music::to_text` on every edit (comments are lost; the text
is read back so warning lines match). It shows one section at a time as a
piano roll (C1-C8, a column per row): the selected channel's notes on top,
the other two shaded, channels the engine does not play fainter still. A
click places a note with the selected instrument, a drag to the right holds
it, a right-click places a rest; arrows select rows and move the sounding
note (Shift: an octave), `.` rests, Delete erases (the note before goes
on), Space plays from the selected row (`PlayOptions::from_row`). With
Tier 0 a drum lane under the grid toggles the chosen drum instrument per
row. Notes keep their instruments when an edit changes which instrument
an earlier note names (`keep_instruments` pins them). Other rows edit the
engine (with a plain-language name), speed and swing, sections (add, copy,
delete, rename, length), the play order (right-click to move, remove or
set the loop), and instruments: presets per engine, and the fields the
engine uses (decay as Length for `3ch_adsr`; priority, drum note, slide,
and the volume and pitch lists as text for Tier 0). A key and scale
(major, minor, pentatonic) snap new notes and shade notes outside it.
Engine warnings show under the controls.

Effects play through the Tier 0 player as instruments with a priority
(`MUS0_SFX`). A `.sfx` effect converts to one (`music::instrument_from_sfx`:
the first tone's nearest note is its note; each tick's pitch is semitones
from it plus fine steps, computed with the player's own divisor rule, so
the bare-Z80 test hears every step within half a fine step of its
`PITCH`; rests are volume 0; priority 2). While a Tier 0 song plays, the
play row lists the file's instruments: **Play effect** writes `N + 1` to
the program's effect byte, and its idle loop calls `MUS0_SFX` with that
instrument. A `.mus` file of instruments only plays too: the program starts
without music, for trying effects. Only gameplay engines (low CPU cost)
have effects; `3ch_adsr`, for title music, has none.

BASIC programs play songs through an exported block
([src/emulator/mus_basic.rs](../src/emulator/mus_basic.rs)): **Copy BASIC**
in the music editor, or `rtvc-mus song.mus --basic -o song.bas [--line N]
[--data-line N]`. The loader (lines 1-7 by default) goes before the
program, because `LOMEM` clears the GOSUB stack; the `DATA` (from line 9000)
anywhere after it. It assembles the jump table (`JP play`, `JP stop`,
`JP effect`), the player and the song at `19EFH`, reserves them with
`LOMEM` and raises `VLOMEM` to the same address, so `NEW` and `LOAD` keep
them. The code travels as letter pairs (`A`-`P` per half byte, 100 bytes a
line) that a 73-byte decoder, loaded first from numeric `DATA`, reads from
the program text: about a second for 1.7 KB, where `READ` and `POKE` take
10 seconds per KB. A 16-bit sum after the code lets a second `RUN` skip the
loading; a different song first stops the old player through its jump
table. The block sets `USRTAB` entries 0, 1 and 3, so the program says
`EXT 0` (play), `EXT 1` (stop) and `EXT 3,N` (instrument N as an effect).
Tier 0 plays beside BASIC; `3ch_adsr` plays until a key is pressed (it
reads the keyboard rows through the ports, waits for the key to be let go,
and restores BASIC's registers). Tests run the exported programs on the dev
machine.

Programs include songs with `INCMUS "song.mus"`
([assembler.md](assembler.md)): the assembler parses the file and emits the
same data the IDE plays (`music_play::incmus_lines`), with `NAME_ENGINE`
and `NAME_SIZE`. The players `tvcmus0.inc` and `tvc3ch_adsr.inc` are built
into the binary (`music_play::library_file`): the IDE's and `rtvc-asm`'s
file readers return them for `INCLUDE` when the project or include path
has no file of that name, so a project can override them with its own copy.

The IDE does not show the player's CPU cost: choosing the engine is the
cost choice, and each engine's cost is stated with it (`rtvc-mus` prints
it). For measuring, the idle loop (91 T) counts in a 16-bit word at
`PlayProgram::counter`; its share of the clock is what the player leaves
(measured: about 88% with the Tier 0 demo beside the firmware, 22% with
`3ch_adsr`).

Tests run both players on a bare Z80 (the assembler and CPU core, no
machine) and check their output against the score: Tier 0's port writes per
tick, and the codes each `3ch_adsr` channel fetches per row over two passes.
Probing a running machine through the debugger is not exact enough for
this: a `run_frames` frame holds several player ticks.

## Tier 0 Music Player

The player hooks the firmware's 50 Hz interrupt by changing the `JP` target
at `003EH` in the `0038H` stub, so it runs after the stub maps U0 U1 U2 SYS
and continues into the ROM handler: BASIC, the keyboard and ROM calls keep
working. It ticks only when port `59H` bit 4 shows the cursor interrupt. Two
voices share the channel: music, and an overlay for drums and `MUS0_SFX`
effects with priorities. Each tick writes ports `04H`-`06H`, keeping the
mode and printer bits of `06H` and the motor bits of `05H` from the
firmware's mirrors. It takes about 1230 T per tick with music and drums
(2% of the CPU); the player is about 1.2 KB, the demo song 372 bytes.

The voice update is a macro expanded once per voice, so its fields are fixed
addresses rather than IX offsets. The divisor (note table lookup and the
fine-step scaling) is computed only when the pitch entry, the slide or noise
changes it, and not for the music voice while the overlay hides it. The
compiler writes a one-value volume loop as a 63-tick repeat and a one-entry
pitch loop as a hold, so held notes do not jump every tick.

## Music Song Packing

`cargo run --bin rtvc-mus3 -- song.txt -o song.inc [--label SONG]` packs an
existing song for the ported `3ch_adsr` player
([coding/lib/tvc3ch_adsr.inc](../coding/lib/tvc3ch_adsr.inc)). The input is
Szalontai's row format: `DB` rows of three channel codes as `SIDDumpTVC`
writes them, or the same codes as bytes in a `.bin` file, up to `LOOP`. The
packer ([src/emulator/mus3.rs](../src/emulator/mus3.rs)) cuts each channel
into fixed-length blocks, choosing the length and offset that give the
smallest result, keeps each distinct block once, and writes an order list of
block indices per channel; runs of `SKIP` become one `WAIT` code. The output
is rtvc-asm source whose label is the 6-word header `MUS3_START` takes, and
`label_BPM` its tempo (500, one row per tick, for these inputs). It
unpacks its own result and stops on any difference. The package's
conversions shrink 3-15 times (Commando 40 KB to 6 KB) and the reader costs
about 0.5% of the CPU.

## ROM Loading and Fast Boot

`TvcMmu::add_rom()` maps known ROM filenames into SYS and EXTH; unknown ROM
bytes are treated as a cartridge image.

The optional Fast boot setting applies guarded, reversible patches to known
BASIC 1.2 and 2.2 ROM byte sequences. It replaces the two-pattern RAM test with
a zero-fill and skips the firmware boot screen while preserving the calling
contract expected by BASIC. Patches are applied only when both filename and
original bytes match, and disabling the option restores the original bytes.

| ROM | RAM-clear routine | Boot screen skip |
| --- | --- | --- |
| `TVC12_D4.64K` | offset `0x0348` | offset `0x1A19`: `11 15` becomes `18 5C` |
| `TVC22_D6.64K` | offset `0x0357` | offset `0x0F21`: `20 73` (`JR NZ`) becomes `18 73` (`JR`) |

Fast boot also warps cold boots: after power-on, and after a reset that boots
cold, frames run back to back (as tape warp does, `Emu::warp_active`) until
the CPU sits in the BASIC ROM's keyboard wait loop (`KB_CHIN_WAIT`: sys
`D61BH` on 1.2, `CA9FH` on 2.2), so the prompt appears at once. The patched
boot takes about 50 frames, 1 s of TVC time and roughly 25 ms on the host.
Warp gives up after 250 frames, and a snapshot load ends it. A warm reset (a
single press) is not warped: the ROM's warm path waits about half a second for
a second RESET to make the boot cold, and warping would close that window.
`Emu::reset` warps only when the ROM will boot cold, read from U0 before the
reset: `WARM_FLAG` (`0B21H`) set, or `COLD_FLAG` (`0B22H`) = `FFH`. There is
no warp with a crt in the cartridge socket: a `MOPS` cartridge takes over from
the boot and may never reach BASIC. Expansion cards (VT-DOS, the host file
card) warp as usual.

`rtvc --fast-boot` turns Fast boot on for one run without saving it, like
`--root-dir`.

This feature is deliberately documented here rather than in the hardware
reference because it modifies firmware behavior.

## Snapshot Format

Snapshots begin with:

```text
RTVCSNAP
u16 version
```

The remainder is a little-endian chunk stream:

```text
u8[4] chunk_id
u32   payload_length
u8[]  payload
```

Unknown chunks are ignored. Version 2 uses:

| Chunk | Contents |
| --- | --- |
| `META` | plus model, video model, machine clock, frame state |
| `CPUZ` | Z80 registers, interrupt and HALT state |
| `MMU ` | RAM, model-appropriate VRAM, paging state |
| `VID ` | TVC mode, CRTC state, palette, border |
| `SLT0`-`SLT3` | one per occupied slot: card kind tag (`1` HBF, `2` host file) and card state |
| `HBF ` | legacy: first HBF card's RAM and controller state; still loaded |
| `BUS ` | interrupt latch, expansion selection, tape and sound state, slot interrupt enables |
| `EMUT` | optional UI machine selection and ROM revision |
| `EMUI` | optional selected media references |

`EMUT` stores is-plus, ROM revision, a legacy slot-0 HBF flag, the cartridge,
and one card byte per slot (`0` empty, `1` VT-DOS 1.2 HBF, `2` host file
card). The three-byte pre-cartridge form still loads. The `META` slot-0 HBF
flag is still checked, and a legacy `HBF ` chunk loads into the first HBF
slot of the restored layout. A slot chunk whose kind tag does not match the
card in that slot rejects the snapshot.

Keyboard state, logs, pending frontend PCM, ROM bytes, and disk bytes are not
serialized. The wrapper reconstructs the selected machine from normal ROM
resources and reattaches accessible disk media by filename.

Version 2 intentionally rejects version 1 snapshots.

Zx82 and CPC snapshots use the same container, version, and file names. A
`SYS ` chunk whose first byte is the machine tag (`1` Zx82, `2` CPC) selects
the machine; TVC snapshots omit it, so existing files are unchanged and a
file without it loads as a TVC. Loading switches to the snapshot's machine
from any machine, reading the ROMs from `roms/` as on a normal switch.

| Chunk | Zx82 | CPC |
| --- | --- | --- |
| `SYS ` | `1` | `2` |
| `CPUZ` | Z80 state, same layout as the TVC | same |
| `RAM ` | 48 KiB RAM | 64 KiB RAM |
| `ULA ` | last ULA output byte (border, MIC, EAR) | |
| `GA  ` | | selected pen, ROM enables, interrupt counter, VSYNC delay, pending interrupt, PPI ports A/C and control, AY register select and registers |
| `VID ` | | CRTC registers and counters, sync levels, 17 pens, mode, pending mode |
| `TIME` | clock, next frame clock, frame counter | same |

The CPC's CRTC counters are stored, so a restored machine continues from the
same raster position; its monitor beam starts a new picture and locks on the
next VSYNC. The Zx82 redraws the whole picture from the restored memory. The
inserted tape, keys, and the frontend video model are not stored; the
current video model applies.

Native save/load accepts raw `.rtvcsnap` and ZIP-wrapped
`.rtvcsnap.zip`. No boot snapshots are shipped: a clean machine at the BASIC
prompt comes from `Emu::boot_to_prompt(machine)`, which powers on a fresh
machine without media and runs its fast boot until the ROM waits for a key
(about 50 frames, 25 ms on the host). It boots fast whatever the Fast boot
setting is and restores the setting afterwards. Fast boot also skips the
firmware boot screen, which would otherwise wait for a key and swallow the
first typed keys. Gamebase launches, the IDE's Run, `-i` without a snapshot,
and tests use it. The host file card on the booted machine serves the
current host folder.

`cargo bundle-web <snapshot>` creates a lightweight static snapshot player.
`cargo xtask bundle-web-skeleton` builds the player without an embedded
snapshot. `cargo xtask bundle-web-full` builds the complete web UI.

Full web bundles can ship media: CAS, DSK, and ZIP files placed in
`<out-dir>/bundled/` (for the published build, `docs/bundled/`) are listed into
`bundled/index.json` by `bundle-web-full`, because static hosts cannot list
directories. `app.js` fetches the index and every listed file at startup, and
`Emu::set_bundled_media` turns them into the `progs` entries that native builds
scan from `progs/`, so they appear as
built-in files in the device panel. A ZIP is classified by the `.cas` / `.dsk` entries inside it, so
large images can be committed compressed. Rerun the bundle command after adding
or removing a file.

The `?run=<file>` URL parameter launches media at startup, for linking
testable games. `<file>` is a bundled media name, a path relative to the page,
or an absolute URL (other origins must allow CORS). `app.js` fetches it and
`EmuApp::queue_media_launch` opens it on the first frame through the same path
as a dropped file: CAS, DSK, and ZIP start from the clean TVC 1.2 VT-DOS
snapshot; snapshots and `.z80` files load directly. A failed fetch is shown in
the status bar.

## Native and Web UI

### Device Panel and Active Device

The TVC's **active device** is the one BASIC's `LOAD`, `SAVE`, `OPEN` and
`VERIFY` use: the class 5 selectors at U0 `0B05H` (input) and `0B0DH`
(output), `05H` for the cassette or `80H|slot` for a card
([devices.rs](../src/emulator/devices.rs)). `Emu::active_device()` reads them
each repaint, so a change by card init, a program or a `POKE` shows at once.
It is `Single`, `Mixed` (input and output differ) or `Unknown` (a byte names
no device of this machine, as before the OS has set up its table).

**Devices** in the menu bar and the device button in the status bar open the
same panel ([device_panel.rs](../src/ui/device_panel.rs)). It holds what can
change while the machine runs and stays open between clicks; the button, a click
outside or Escape (which the TVC does not get) closes it. The machine runs on
and, in the Play view, host keys still reach it. The Developer view releases the
keyboard on a click outside the Screen pane, so there they do not.

- The left side lists the devices, **Tape** and one entry per fitted card, with
  what is inserted. The active one is marked **in use**; **Use** makes
  another one active and shows its media (enabled once the selectors are set up;
  it writes both bytes). The name only shows its media.
  `in` and `out` tag the two devices of a mixed setting. The panel opens on the
  active device. On the Zx82 and CPC there is only the tape and no list; below
  520 points of width the list is above the media.
- Clicking a file inserts it and changes nothing else. **Insert + use** also
  makes the device active, and **Inject** on a tape also writes it into memory.
  The mark shows the file that is inserted. Recent files keep their order while
  the panel is open, so that inserting one does not move the rows.
- **On this tape** lists the tape's files, or its blocks on the Zx82 and CPC. A
  click winds there; **Extract** saves a `.cas`.
- A VT-DOS card has **A:** and **B:** to choose the drive that everything below
  acts on.
- Media with changes that are in no file are not dropped without asking (see
  below).
- Nothing in the panel may call `ui.close()` or open a submenu: either closes
  it. Drawing returns one `Action`, which `apply_device_action` carries out.

**Unsaved media.** A disk is unsaved when it is dirty and not written back to a
`.dsk` file by itself: a new one, one from a ZIP, or any on the web. A tape is
unsaved from the first recorded edge until **Save as...** (`Emu::tape_unsaved`).
Every step in the UI that ejects or replaces media goes through
`EmuApp::replace_media` ([unsaved_media.rs](../src/ui/unsaved_media.rs)) with the
drives it affects and the step as a closure. If one of them holds unsaved media,
a dialog offers **Save...**, **Discard** and **Cancel**, and the step waits for
the answer. Dropped files, Gamebase games, snapshots and `.z80` files replace all
media; the IDE's Boot this disk replaces the first drive's. The TCP debugger, the
command line and quitting do not ask.

The device after reset is set in the Machine settings dialog and tagged
`default after reset` in the panel. It is `default_device` in `rtvc.toml`
(`auto`, `tape` or `ex<n>`). After each reset, cold or warm, `Emu` waits for the
BASIC keyboard wait (the same per-instruction watch as fast boot) and then sets
the device, however long that takes (a cold boot without fast boot waits on the
splash screen for a key). A cartridge is
left alone. It replaces `host_file_default`, which is migrated: `true` becomes
`auto` and `false` the device that was active without the host file card
(the highest other card, or the tape).

The status bar's device section shows only the active device and opens the panel
when clicked: the tape LED, name, progress and Warp for Tape; the card and its
own media; `In: … Out: …` when mixed; `Device: —` while unknown. The tape is
added after another active device while it moves, since a game's own loader reads
the cassette port whatever the selectors say. `Emu::tape_running` decides that by
the motor, as PLAY stays down, and the tape stays for a second after it stops so
that the gaps between blocks do not make the bar jump. The tape LED is lit while
the tape moves. The hover text gives the
selector bytes and the boot default.

A VT-DOS card has a floppy LED: green while bit 6 (motor on) of its drive
parameter register is set, yellow for about 0.1 s after each FDC command
(Force Interrupt excepted). It sits before the card when the card is the
active device; any other card is shown, LED and label, while its motor runs
or it flashes, so a motor left on (a program that loaded with interrupts off
never lets VT-DOS time it out) is visible. `FD1793::activity` gives the motor
bit, the selected drive and a wrapping command count; the count is not saved
in snapshots.

### Views and panes

The Play view shows the 4:3 TVC screen. View > Developer view (``Ctrl+` ``)
switches to the Developer view, which uses `egui_dock`; a new workspace
places Screen above IO Log. View > Panes opens or closes single panes, and
View > Layout > Debug or IDE replaces the whole layout with a preset, which
is also how to get back to a known arrangement.

**Help > Help Contents** is a window of short references, one tab each:
Keyboard, BASIC, Assembly and VT-DOS. The text is in
[help.rs](../src/ui/help.rs) and summarizes [basic.md](basic.md),
[assembler.md](assembler.md) and [tvc.md](tvc.md); keep it in step with them.
A test checks that every keyword the BASIC tab names is in the ROM's token
table or built-in function list, so commands from other BASICs cannot creep
in. The Assembly tab's T-states were checked against the Z80 core.

The status bar starts with the controls and speed so they stay visible on a
portrait phone: Reset, a Run/Pause button, and `FPS: <emulated frames/s>
(<repaints/s> Hz, <ms emulation per TVC frame>)`. That text has a fixed width,
except on a narrow screen, so that the device button, which the panel hangs on,
does not move. Then come the device
section (see [Device Panel and Active Device](#device-panel-and-active-device)),
the machine, and audio or file messages.

rtvc is a TVC emulator; the Zx82 and CPC 464 are aids for converting games.
The System row (TVC, Zx82, CPC 464) of the Machine settings dialog therefore
appears only in the Developer view, or while a Zx82 or CPC is active (for example
after loading a `.z80` file or a CPC snapshot), so that the Play view can
return to the TVC. `--cpc`, `--zx82`, and snapshots switch machines in either
view.

Layout > Debug opens CPU, Disassembly, Memory, Breakpoints, ROM Symbols,
Events, Frame History, Instruction Trace, Screen, and IO Log panes. Pane
rendering does not advance emulation. Memory/disassembly ranges and event
histories are bounded.

### Persistence

Native preferences are stored in `rtvc.toml`, searched in the working directory
and then beside the executable. The versioned dock layout is stored separately
as `rtvc-workspace.json`.

Full web stores small preferences in `localStorage`, recent media bytes and
root folder files in IndexedDB, and the workspace under `rtvc_workspace_v1`. Lightweight WASM has no
egui workspace dependency.

## Debugger

### Integrated debugger

The dock debugger acts on the active `Machine` through `Emu` and is available
in native and full web. Both TVC and Zx82 provide run/pause/reset, instruction
stepping, bounded run-to-IRQ, mapped memory, disassembly, and breakpoints. Raw
banks, ROM symbols, trace landmarks, and IO logs remain TVC-specific.
The TVC CPU pane shows the configured CRTC display start address, video-interrupt
cursor address, and its zero-based active-screen raster line together as
`VID START AAAA  IRQ AAAA/R`.

The TVC-only Frame History pane offers two in-memory recording modes:
- **Per frame** keeps an adjustable 1–30 seconds at one snapshot per completed frame.
- **Long term** keeps every frame for the latest second, one snapshot per second
  from 1–10 seconds ago, and one per ten seconds from 10–30 seconds ago. Older
  snapshots expire automatically, bounding history to at most 61 snapshots.
  Ages use emulated time at 50 frames per second, so pausing does not age history.

The newest thumbnail is at the top-left. Per-frame mode lays out one second
(50 frames) per row. Long-term mode uses separate newest-first rows for frames,
seconds, and tens-of-seconds snapshots.

Switching modes clears the timeline while preserving the recording/stopped state.
Record starts a new timeline; Stop retains it; Clear empties it while preserving
the current recording state. Back Snapshot, Forward Snapshot, Return to Live,
and clickable thumbnails restore a selected snapshot and pause execution. The
pane reports actual frame/time offsets from the newest snapshot and current
memory use. Resuming or instruction-stepping from an older snapshot discards
its newer branch and continues the timeline from that emulated time.

History restore shares the normal TVC snapshot codec but loads into the current
machine so attached media remain in place. Keyboard state is released and
queued text is cleared after restore. Disk image bytes are not snapshotted or
rolled back. Save Selected Snapshot uses the normal snapshot-file writer, so
the resulting file can be loaded through the regular UI, command line, or TCP
debugger.

The Instruction Trace pane is available for both TVC and Zx82. Record clears
the previous trace and starts a configurable 1,000–1,000,000 instruction ring
buffer; Stop retains the captured entries and Clear discards them. Entries are
shown newest first and contain the pre-instruction clock, opcode bytes, main
and alternate Z80 registers, interrupt state, elapsed cycles, memory writes,
port writes, and whether an interrupt was accepted immediately afterward. TVC
entries additionally contain the main and video paging register values.

Tracing is an optional diagnostic path. The buses collect write effects only
while an instruction is actively being traced, and the normal execution path
does not allocate trace entries while recording is disabled. Reset and state
load clear existing entries so a trace cannot silently span unrelated machine
states. Instruction traces are not stored in snapshot files.

### TCP debugger

Native GUI and headless modes expose newline-delimited JSON on localhost:

```bash
cargo run --bin rtvc -- --port 8089
cargo run --bin rtvc -- --headless --port 8080
```

The debugger listener is bound before the GUI or headless emulation loop
starts. If the requested port is already in use, `rtvc` tries the next ports
upward until one is free and prints the port it bound
(`Debugger server listening on 127.0.0.1:<port>`), so several instances can run
side by side. Other bind errors exit with a nonzero status instead of leaving
an emulator instance running without its debugger socket.

| Command | Purpose |
| --- | --- |
| `status` | CPU registers, clock, run/HALT state, tape progress, loading and warp state |
| `stats` | rolling host-time FPS; on the TVC also `video` counters (below) |
| `video_state` | TVC CRTC registers and position, receiver lock and periods, and `video_stats` |
| `step` | execute one or more complete machine instructions |
| `run_frames` | run `count` frames (at most 30,000) as fast as the host allows and reply with `frames`, `elapsed_cycles`, `breakpoint` (PC or `null`) and `host_ms` |
| `continue`, `pause`, `reset` | execution control |
| `breakpoint_add`, `breakpoint_remove`, `breakpoint_list` | breakpoints |
| `read_memory` | mapped memory or raw `u0`-`u3`, `vid0`-`vid3`, `sys`, `cart`, `exth` |
| `write_memory` | write bytes to the active machine's mapped CPU address space |
| `disassemble`, `assemble` | Z80 developer tools; `assemble` accepts one instruction or a small source block |
| `save_snapshot`, `load_snapshot` | snapshot files |
| `save_screenshot` | 4:3 PNG |
| `key` | key down/up or frame-paced typed text |
| `key_press` | hold a host key code for a number of 50 Hz frames, then release it |
| `warp` | with `"enabled": true`/`false`, set warp while loading; always report `warp`, `tape_loading`, `warp_active`, and `tape_progress` |
| `instruction_trace_start`, `instruction_trace_stop` | start a new bounded trace (`capacity`; `beam: true` also records the TVC CRTC beam) or stop recording |
| `instruction_trace_clear`, `instruction_trace_status` | discard entries or report trace state |
| `instruction_trace_list` | captured instructions with registers and writes: the newest `limit`, or with `after_sequence` the next `limit` after that sequence; `port_writes_only` skips instructions without a port write |
| `close_app` | normal application shutdown |

The TVC video counters run from reset: `synced_frames` (frames the
television receiver completed), `host_frames` and `unsynced_host_frames`
(host frames in which none completed; Interleaved only), `h_lock_losses`,
`v_lock_losses`, `bad_v_periods` (more than 340 lines between VSYNCs) and
`early_vsyncs` (VSYNC edges ignored by the vertical hold) and
`vsync_timeouts` (free-running retraces, no VSYNC within 340 lines). Interleaved
steps end on a completed picture, so a locked picture shows no unsynced host
frames. `video_state` also gives
`h_period`/`v_period` (accepted) and `last_h_period`/`last_v_period` (last
observed, accepted or not), `vsync_intervals` (lines between the last 16 raw
VSYNC edges, ignored ones included) and `timeout_raw_lines` (lines since the
last raw VSYNC edge when the last timeout fired). The interactive client's
`video` command prints it.

`run_frames` measures time in emulated frames, so a script gets the same
result on any host and does not wait in real time. It runs whether or not the
machine is paused, keeps the earlier run state, and stops early (paused) on a
breakpoint, which it reports in the reply instead of as an event. Frames run
while the reply is pending, so the GUI does not redraw meanwhile. When left
running, headless mode paces frames on a fixed 20 ms grid: a late wake from
the host sleep is made up by the next frames (up to five back to back), so it
holds 50 FPS instead of slowing to the sleep's overshoot.

Requests and responses are one JSON object per line. A reply is written in
full even when it is larger than the socket send buffer (a long
`instruction_trace_list`). A running emulator emits
`{"event":"breakpoint","pc":...}` asynchronously when a breakpoint is hit.

Typed text is queued and each character is pressed and released over completed
emulator frames. For example, the following enters a complete BASIC command
without leaving a matrix key held:

```json
{"cmd":"key","action":"press","char":"load \"*\"\r"}
```

Frame-timed input uses, for example,
`{"cmd":"key_press","key":49,"duration":3}` to hold key code 49 (`1`) for
three completed emulator frames. The countdown advances only while the machine
is running. A repeated request for the same key replaces its remaining
duration. Reset, snapshot/state load, focus loss, or an explicit key-up releases
and cancels pending timed keys. The interactive debugger client exposes the same
operation as `key_press 49 3`, with `kp` as a short alias.

Instruction tracing can be driven with JSON such as
`{"cmd":"instruction_trace_start","capacity":100000}` followed by
`{"cmd":"instruction_trace_list","limit":100}`. A trace holds up to 1,000,000
instructions; one list reply may return all of them, but paging with
`after_sequence` (the last `sequence` received) keeps replies small. Pause the
machine first, or the trace keeps growing while it is read. By default an
entry has registers, maps, and memory and port writes. With
`"beam": true` on start, TVC entries also carry `beam`: the CRTC row, raster,
character, vertical-adjust state, and selected register after the
instruction, so an `OUT` to port `0x71` shows which register it wrote and
where the beam was. `"port_writes_only": true` on list searches the whole trace
for instructions that wrote a port. The interactive client provides the
equivalent `trace start [capacity] [beam]`, `trace stop`, `trace clear`,
`trace status`, and `trace list [count] [ports]` commands; `itrace` is an
alias.

`{"cmd":"devices"}` reports the TVC's LOAD/SAVE device: `selectors`
(`[input, output]` bytes, `null` on other machines), `input` and `output`
(`tape`, `ex<n>`, or `null` while unknown) and `devices` (`id` and `label`
of each). `{"cmd":"set_device","device":"ex1"}` makes a device active (both
selectors) and replies the same way; it is an error during boot or for an
empty slot.

`{"cmd":"warp","enabled":true}` turns on warp while loading. The interactive
client provides `warp`, `warp on`, `warp off`, and `warp wait [seconds]`,
which prints progress until no load has been active for 2 s. Started with
`--cpc --tape` and given `RUN"` plus a key, `warp on` then `warp wait` loads
Laser Squad's main program in about 8 s instead of about 4.5 minutes.

The `assemble` command uses rtvc's built-in two-pass helper assembler. It
supports the full source language of [assembler.md](assembler.md), including
labels, `ORG` with persistent named address mappings, `EQU`, data directives,
`REPT`, `ASSERT`, `PHASE`/`DEPHASE`, C-precedence expressions, and `$` as the
current address. Each returned line has `addr` (load address) and `run_addr`
(run address, different only inside `PHASE`), and `breakpoints` lists the
`BREAK` marks as `addr` and `line`; the client's `asmfile` and `loadasm` add
them as breakpoints. The debugger has no file
access, so `INCLUDE`, `INCBIN`, and `IMPORT` are errors there; assemble such
sources with `rtvc-asm` and load the TOML with `loadasm`. Responses keep the single-line compatibility fields
(`addr`, `len`, `bytes`, `next_addr`) and also include `segments`, `symbols`,
and emitted line-address metadata for multi-line source; mapping declarations
are returned in `mappings`. See
[assembler.md](assembler.md) for the detailed assembler reference.

The interactive client is [scripts/rtvc_debug.py](../scripts/rtvc_debug.py).
Its `asm` command keeps the one-instruction interactive patch workflow,
`asmfile <path> [origin]` assembles a helper source file and writes all returned
segments to mapped memory, and `loadasm <path.toml>` writes segments from
`rtvc-asm-v1` TOML.

## ROM Symbol Database

BASIC 1.2 execution landmarks, callable routines, and data live in one symbol
file per ROM image:
[TVC12_D4.64K.symbols.json](../roms/TVC12_D4.64K.symbols.json),
[TVC12_D3.64K.symbols.json](../roms/TVC12_D3.64K.symbols.json), and
[TVC12_D7.64K.symbols.json](../roms/TVC12_D7.64K.symbols.json).
`cargo xtask rom-symbols` generates them from the standalone listings in
[roms/](../roms/); do not hand-edit addresses. Label addresses come from the
real assembler, and curated prose is merged by `(bank, offset)`. Names that a
listing defines with `EQU` (U0 RAM cells, routines in the other SYS half) are
not ROM landmarks and are skipped.

A CPU address alone is not a stable ROM identity because SYS and EXTH can
occupy overlapping CPU ranges. Entries are keyed by physical bank and image
offset, and the debugger resolves the live CPU address to that key through the
MMU, so every landmark fires in whatever paging view the CPU reaches it
through. The debugger annotates only when the relevant bank is currently mapped.
Disasm and breakpoints in the symbol list open the CPU address where that byte
is visible under the current map, and stay disabled when it is not. Per-image
comments use the same bank and offset, so the `E000H-FFFFH` window shows the
SYS or EXTH note that is actually mapped.

`usage` values are `trace`, `call`, and `data`. A `call` label is not an ABI
guarantee; software must still satisfy paging, register, BASIC state, and work
variable requirements. BASIC 2.2 needs a separately matched database rather
than a constant address shift.

## Configuration and Persistence

**Machine > Machine settings...**, or a click on the machine in the status bar,
opens a dialog ([machine_dialog.rs](../src/ui/machine_dialog.rs)) with
everything that needs a reboot:

- **System**: see [Native and Web UI](#native-and-web-ui).
- **Preset**: five TVC machines: 64K+ BASIC 1.2 or 2.2 with the HBF card in
  slot 0, and three without a card (64K 1.2, 64K+ 1.2, 64K+ 2.2). A preset
  fills in the rows below it; any other mix shows as Custom.
- **Memory** (64K or 64K+), **System ROM** (BASIC 1.2 or 2.2, SYS and EXTH
  together) and **Cartridge** (a `roms/*.crt` image or none).
- **ex0**-**ex3**: the card in each connector: none, the VT-DOS 1.2 HBF card,
  or the host file card. Several HBF cards may be fitted. Slot `ex0` is I/O
  `0x10-0x1F`, connector CH1.
- **Device after reset**: the `default_device` setting. A device whose card
  is removed falls back to *Card decides*.

The dialog edits a draft, marks the rows that differ from the running machine
and names the media a save would eject. **Save and reboot** applies all changes
with one boot; the button reads **Save** when only the device after reset
changed, which boots nothing. If a disk to be ejected has unsaved changes, the
buttons become **Save disk...**, **Discard and reboot** and **Back**. Cancel and
Escape drop the draft; a click beside the dialog does not. The machine keeps
running but gets no keys while the dialog is open.

The status bar names a machine that matches a preset. Any other mix is
shown by its id, for example `64k,tvc12,ex1:vtdos12,cart:pack_man`. The id
is comma separated: the model (`64k` or `64kplus`), the BASIC ROM (`tvc12` or
`tvc22`), an `ex<slot>:<card>` field per filled slot, with card names
`vtdos12` and `hostfile`, and `cart:<stem>`. Naming a slot twice or an unknown
card makes the id invalid. The same id is `machine_type` in `rtvc.toml` and
the value of `--machine`. The `+`-separated ids of 0.8.11 and older
(`64k+tvc12+ex0:vtdos12`, where `64k+` is the model) are still read.

`rtvc.toml` also stores `default_device` (`auto` when absent, `tape` or
`ex<n>`; set after each reset, see
[Device Panel and Active Device](#device-panel-and-active-device)) and the
host file card settings beside the machine id: `root_dir` (native) and the
IDE's `project`, which is also the host folder. The legacy `host_file_dir`
(absolute) is served when there is no project; `drive_a` is migrated (see
[rtvc root folder](#rtvc-root-folder)). A
cartridge image is a 16 KiB `.crt` file in `roms/`. BASIC autostarts an image
whose first four bytes are `MOPS`, which covers `pack_man.crt` and
`VT-DOS12-CART.crt`. The HBF card and the VT-DOS cartridge are separate: the
card serves BASIC disk commands, and the cartridge is the CART bank used by
the `DOS` command. Disk images follow the connector that holds the card.

Native and full-web applications store that id in `rtvc.toml` (or browser
local storage), together with the video model, fast-boot setting, and
restorable media references. Older preset ids such as `64k-plus-1.2-vtdos`
still load. Snapshots record the same machine. A snapshot written before
cartridge and slot selection loads as the matching preset with the HBF card
in slot 0 and an empty cartridge socket.

The native application searches runtime ROM and program assets in the current
working directory first and beside the executable second. Packaged macOS apps
and extracted release archives therefore work without depending on the launch
directory.

## C80 Compiler

> **Work in progress:** C80 is experimental. The language, ABI, and output
> formats may change without notice, and it has not yet been used for real
> programs beyond its own tests and tutorial examples.

The C80 compiler is the [`rtvc-c80`](../c80/) crate. Implemented language, leaf codegen, branches
(shortened to `JR` when the displacement fits), scalar globals, calls
(register and `@stackcall`), arrays, pointers, prefixed strings, packed
structs, `for`/`do-while`, compound assignment, increment/decrement,
multi-unit projects, mixed BASIC/C80 linking, manual assembly entry, explicit
inline `asm` operands, listing maps, instruction timing, stack provenance, and
provenance-preserving peephole/branch-shortening are described
in [C80 Language Reference](c80.md) and the
[C80 Tutorial](c80/tutorial.md). Generated
functions are assembled with the existing helper assembler. The host CLI is
[`rtvc-c80`](../c80/src/bin/rtvc_c80.rs): `rtvc-c80 build INPUT` with
`--emit-asm`, `--emit-segments` (`rtvc-asm-v1`), and/or `--emit-bin`.
`--no-optimize` keeps baseline `JP` lowering. A TVC
manifest may name one `[basic]` file. `--emit-segments` writes one
`rtvc-asm-v1` TOML with C80/ASM segments and the tokenized BASIC payload at
`19EFH`. `rtvc-tocas` flattens that TOML into one CAS. The tutorial mixed
examples use `19EFH`/`3000H` and `compile.sh` writes `.cas` files. Callers
may also pass owned in-memory snapshots into `rtvc_c80::compile` or
`rtvc_c80::project::compile_project`. `CompilationResult::map()` is the
in-process listing; `--emit-map` is not a CLI flag. The compiler is the
`rtvc-c80` workspace crate (`cargo run -p rtvc-c80`) and is absent from native
desktop, `cli-tools`, `wasm-full`, and lightweight `wasm` builds of `rtvc`.

Standalone and project builds resolve array declaration types before
checking function bodies and data initializers that use them. Projects
collect exported names first and publish the resolved array types for
consumers. Imported constant values still follow manifest order. Analysis
and emission preserve each unit's source order and origin.

## Testing and Validation

The maintained commands and platform checklist live in
[the development skill](../.agents/skills/development/SKILL.md).

The fast CPU validation path is the 1,334-case FUSE suite:

```bash
cargo run --bin fuse_test
```

After a Z80 core or FUSE vector change that alters memory-cycle timing,
regenerate the wait-state timing table:

```bash
RTVC_REGEN_BUS_CYCLES=1 cargo test --lib z80_bus_cycles
```

ZEXDOC/ZEXALL are stricter and slower:

```bash
cargo run --bin zex_test
```

Cross-target changes should at least validate native, lightweight WASM,
alternate lightweight WASM, full-web WASM, xtask, and the lightweight
dependency tree. Hardware behavior changes should update
[TVC Technical Reference](tvc.md); repository architecture, formats, or UI
changes should update this document.
