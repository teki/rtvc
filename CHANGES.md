# Changes

Release notes start here. Older release history is intentionally not backfilled.

## Unreleased

- **Run** in the IDE writes the entry's `.cas` (and `.toml`) as **Build**
  does, so the file beside the entry is always the program that last ran.
- Sound plays with less delay: the audio output keeps at most 150 ms
  queued (it could hold up to a second, which delayed the TVC's sound after
  a stall). The sound editor's play position now follows the sound.
- Sound editor for `.sfx` files in the IDE: an effect is a row of steps
  (note or rest, volume, length in 20 ms ticks) drawn on a grid, played
  through the emulated sound circuit, and copied as BASIC `SOUND` lines.
  `INCSFX "jump.sfx"` in `rtvc-asm` emits tone tables for the ROM's
  `TONE_SET`; [info/assembler.md](info/assembler.md) has a player routine.
- The image editor selects and moves: the **Select** tool drags a box and
  moves its pixels, arrows nudge it, and Copy, Cut, Paste, Delete, **Crop**
  and **New sprite** work on it. **Grab screen** takes the TVC screen as a
  sprite in its mode and palette. The tool keys (P, L, R, F, I, S, G) now
  work when the canvas has focus.
- TVC tapes are TZX images, saved as `.tvt`, with several files on one tape.
  `.cas` files and ZIPs still open, as one-file or several-file tapes.
  Devices > Tape can **Wind to** a file, **Extract file** as `.cas`, and
  **Save tape as...** `.tvt`; dropping a `.tvt` loads and runs its first file.
  **Record** puts `SAVE` and `OPEN OUTPUT` onto the tape at its position, as a
  cassette deck does, so buffered data files work on tape. The tape signal
  now follows the ROM's own timings. `rtvc-cas2wav` takes several `.cas`
  files or a `.tvt`, and the new `rtvc-tape` lists, builds and splits tapes.
- The Tape and Disk menus are one **Devices** menu: Tape, then each fitted
  VT-DOS or host folder card, with what is inserted. The status bar shows the
  active LOAD/SAVE device (the ROM's `0B05H`/`0B0DH` selectors) instead of
  fixed Tape and Disk labels, and a playing tape even when a disk is active.
  Clicking it, or **Active device** in the menu, switches device without a
  `POKE`; **Make default after reset** sets it again after every reset. The
  `default_device` setting replaces `host_file_default` (migrated). The TCP
  debugger adds `devices` and `set_device`.
- The BASIC 1.2 ROM listing (`roms/TVC12_D3.64K.asm`) explains the
  floating-point arithmetic and the expression evaluator instruction by
  instruction: addition, multiplication, division, comparison, normalizing
  and rounding; operator precedence, string concatenation and slicing, DEF
  function calls, the symbol table and array subscripts; and the built-in
  functions, with the series behind ATN, SIN, EXP, LOG and SQR and the
  numbered constants they use (`TVC12_D4.64K.asm`). It records ROM
  quirks: strings compare by length first (`"B"<"AA"` is true), a division
  whose result would pass 1E+63 gives 0 instead of Overflow, and `XOR`
  ORs the high bytes (`256 XOR 256` is 256). The statements (DEF to
  VERIFY) are explained too, with more quirks: `ELSE` needs a `:` before it,
  `INPUT PROMPT "Q",A` is an error (a `:` must follow the prompt), and in
  `PLOT x1,y1,x2,y2` only the last point is drawn. The screen editor in
  `TVC12_D4.64K.asm` is explained as well: the ASCII copy of the screen,
  the row status bytes that join wrapped rows into one line, the cursor
  keys, insert and delete, and the 2, 4 and 16 colour renderers. So are
  the command loop and tokenizer, with the keyword table one entry per
  line: a line number must be 1-9999 (`0.5 PRINT 7` runs at once, `12.7`
  becomes line 12), keywords are found without word boundaries (`TOTAL`
  is stored as `TO` + `TAL`), and any program edit makes `CONTINUE` fail.
  The cassette file layer in `TVC12_D7.64K.asm` (OPEN, CREATE, CLOSE,
  character and block I/O, VERIFY) is explained with its error codes: a
  buffered file is written as one tape block per 256 bytes, names are
  upper-cased (`LOAD "pong.cas"` finds `PONG.CAS`), and a protected file
  cannot be opened for reading while another file is being written.
- The host file card serves one folder in the new rtvc root folder
  (`~/Documents/rtvc` by default): the open IDE project's folder, or `A`.
  `A:` and `B:` before a name are ignored. An existing `files/` folder or
  `host_file_dir` setting is still served when no project is open.
- Fast boot now reaches the BASIC prompt at once: power-on and a cold reset
  (RESET pressed twice) run the patched boot at full speed. A single, warm
  reset and machines with a crt cartridge boot as before.
  `--fast-boot` turns Fast boot on for one run without saving it.
- `--machine <id>` (`-m`) boots a given TVC configuration for one run, and
  `-i` without a snapshot now boots to the BASIC prompt before injecting.
  Machine ids are now comma separated (`64kplus,tvc12,ex0:vtdos12`); the old
  `64k+tvc12+ex0:vtdos12` form is still read.
- Gamebase launches and the IDE's Run boot their machine instead of loading
  an embedded snapshot; `snapshots/boot12dos.rtvcsnap.zip`,
  `snapshots/dev12hostfile.rtvcsnap.zip` and `cargo xtask dev-snapshot` are
  gone.
- View > Developer view (``Ctrl+` ``) turns on the docked panes; View >
  Layout > Debug or IDE resets them to a preset. The Play view shows just
  the screen.
- IDE with projects: a project is a folder with a `project.toml` that names
  the entry file, the machine Run boots and how Run starts the program
  (inject, or `LOAD` from the project folder). New project writes a starter
  `main.asm` or `main.bas`; Make project from folder turns an existing one
  into a project; Machine > Use current machine for project. Build and Run
  always build the entry; Run cold-boots the project's machine and keeps the
  inserted media, Run full screen also leaves the Developer view. Build
  errors open the file they are in, and the debugger shows the program's
  labels. Syntax colours and line numbers for BASIC and Z80 assembly; Build
  writes the `.cas` (and `.toml` symbols for assembly) beside the entry.
  Binary files open in a hex view, a CAS with its BASIC listing, and a DSK
  can be booted (`...` > Boot this disk). BASIC
  files can be renumbered (`...` > Renumber), with `GOTO`, `GOSUB`, `THEN`,
  `ELSE` and `RESTORE` targets updated. Find (`Ctrl+F`, F3), go to line
  (`Ctrl+G`), comment toggle (`Ctrl+/`) and block indent (Tab, Shift+Tab);
  quitting or leaving the web page with unsaved files asks first.
- Image editor for `.gfx` sprite files in the IDE, and `INCGFX` in
  rtvc-asm: it packs the sprites into TVC video bytes in 2-, 4- or
  16-colour mode and defines each sprite's label, width, height and bytes
  per row.
- BASIC source may contain the Hungarian letters (á, é, í, ó, ö, ő, ú, ü,
  ű and capitals); `rtvc-basic`, `rtvc-tocas` and the editor store them with
  the TVC's own character codes, and listings show them again.
- File > File Manager...: a two-panel file manager for the root folder.
  It opens DSK images as folders, copies and moves files between folders
  and images, renames, deletes, makes folders and new DSK images, and
  uploads and downloads files.
- Gamebase downloads are saved in the root folder under `gamebase/`, on the
  desktop and in the browser, instead of `rtvc-media/`.
- rtvc-asm and rtvc-c80 TOML quote symbol names that contain a dot
  (`"F1.LOOP" = 0x8002`). Local labels and struct fields wrote bare dotted
  keys before, which made the TOML invalid for `IMPORT` and other readers.
- rtvc-asm reports source errors as `file:line: message`, which editors can
  jump to, instead of `rtvc-asm: line N: message`.

## v0.8.13 - 2026-11-27

- Linux x64 and arm64 release archives (`rtvc-linux-<arch>.tar.gz`) with the
  emulator, command-line tools, ROMs, programs, documentation and web app.
  They need glibc 2.35 or newer (Ubuntu 22.04, Debian 12 or later).
- The repository has proofread text versions of two TVC books under
  `books/`: Kaszanyiczki's commented ROM listing and Benedek–Monok's
  hardware book, with its figures, tables and an errata list.

## v0.8.12 - 2026-11-27

- Dust Off and other games that split the screen with raster interrupts keep
  a steady picture. The TVC cursor interrupt now fires on every cursor raster
  from R10 to R11, not only on R10. The TV model ignores VSYNC pulses that
  come too early, as a real TV's vertical hold does, and free-runs when a game
  stops VSYNC between screens, instead of rolling or showing lost-sync
  stripes.
- No more tearing in scrolling games: the TVC picture is shown only once the
  TV has finished drawing it. Before, a host frame could show the top of a new
  picture over the bottom of the previous one, with the split line slowly
  drifting.
- Each machine runs at its real frame rate: a TVC step is one TV picture
  (49.76 Hz for a standard field) instead of a fixed 1/50 s, and the desktop,
  headless and web hosts pace by the time each step covered, so every host
  frame has a new picture.
- Files without an extension (download links such as
  `?run=https://example.com/game-cas`) are recognised by content as CAS,
  DSK or ZIP.
- TCP debugger: `run_frames` runs a given number of frames at full speed and
  replies when they are done (`frames` in `rtvc_debug.py`); headless mode no
  longer runs slow on macOS (it ran at about 39 FPS). `video_state` reports
  the CRTC registers, the TV model's sync lock and recent VSYNC intervals,
  and `stats` adds synced and unsynced frame counts. `instruction_trace_start`
  takes `"beam": true` to record the CRTC beam and selected register per
  instruction; `instruction_trace_list` pages with `after_sequence` and
  filters to port writes with `port_writes_only` (`trace start beam`,
  `trace list ports`). Large replies no longer hang the client.
- rtvc-asm: macros, structs, local labels, full expressions, INCLUDE/INCBIN/
  IMPORT, PHASE, BREAK, and runnable CAS output at any ORG.
- The Gamebase details pane shows a Web link that opens and starts the
  selected game in the web emulator at teki.one/rtvc.
- Web on phones: a keyboard button on touch screens opens the phone's
  on-screen keyboard and types into the TVC, including Backspace, Return, and
  Android word suggestions. The TVC screen moves above the keyboard while it
  is open.
- The lightweight web player runs at the TVC's own frame rate on any
  display. Before, 60–120 Hz screens ran games too fast. It also types letters
  and punctuation from a physical keyboard, which it previously ignored.
- The full web build no longer slows the TVC down when the browser repaints
  unevenly: missed frames are caught up (phones dropped to about 45 FPS).
- The status bar starts with Reset, a Run/Pause button, and FPS (with repaint
  rate and emulation time), so they show on a portrait phone. The tape light,
  name, and progress are merged into one entry.
- The full web build starts in Fast frame on phones and tablets, unless a
  video model was chosen before; Interleaved is too slow for many phones.


## v0.8.11 - 2026-11-05

- The web build can ship tapes and disks: CAS, DSK, or ZIP files in
  `docs/bundled/` appear in the web Tape and Disk menus. Laser Squad is the
  first bundled disk.
- Web links can start a game: `?run=<file>` opens a bundled name, relative
  path, or URL the same way as dropping the file on the page.
- The assembler repeats blocks with `REPT count[, counter]` … `ENDR`
  (nestable, counts may use symbols defined above) and checks layout with
  `ASSERT condition[, "message"]`, which reports both sides on failure.
- The assembler accepts the undocumented Z80 forms the disassembler prints:
  `IXH`/`IXL`/`IYH`/`IYL` operands and indexed rotate, shift, `RES`, and `SET`
  instructions that copy the result to a register.
- Several emulator instances can run at once: if the debugger port is busy,
  the next free port is used and printed.
- BASIC 1.2 ROM listings: code hidden in `DB` lines or decoded off its real
  instruction boundaries is now proper instructions, operands use labels and
  named U0 variables, and inline `RST` operands, inline strings, and BASIC
  function records are decoded in comments. The interrupt path, the RST 30H
  dispatcher, the kernel functions, the keyboard, printer, sound, and video
  drivers, the cassette tape layer, and the BASIC runtime core are commented
  instruction by instruction, and
  the jump tables name their targets. The listings record a ROM bug: the
  block I/O helpers crash instead of returning error FAH for a block above
  HI-MEM.

## v0.8.10 - 2026-10-15

- Warp: a status-bar checkbox runs the emulator at full speed while a tape is
  loading, with audio muted, and stops by itself when
  the load ends. The TCP debugger (`warp`, and `warp on`/`off`/`wait` in
  `rtvc_debug.py`) and headless mode support it too.
- Tape progress counts playing time, so a long silence at the start of a tape
  no longer sits at 0%.
- Snapshots switch to the machine they were saved on; TVC snapshot files are
  unchanged.

## v0.8.9 - 2026-10-14

- Drag a CAS, DSK, or ZIP onto the emulator window (desktop or web) to boot
  straight into TVC 1.2 VT-DOS and run it. Dropped snapshots load directly.
- Web builds link with an 8 MiB stack, so fresh full web builds no longer
  start to a blank page.
- F9 or Insert presses the TVC Ins key (matrix row 8, C0). The keyboard matrix
  is documented as 10 rows (0-9); rows 8 and 9 are the joystick rows. The Help
  window lists the host keyboard mapping.
- Tab and the arrow keys are no longer taken by egui keyboard focus navigation
  while the TVC screen has the keyboard, so Tab works as joystick fire.

## v0.8.8 - 2026-10-12

- TVC presets can be overridden with mixed memory, system ROM, a `.crt`
  cartridge, and HBF expansion-slot choices. The active mix is saved with
  the machine id.
- The VT-DOS cartridge can boot with the HBF card. Maskable interrupts now
  follow Z80 mode 2 and the one-instruction delay after `EI`, and a 64K+
  machine scans out the video bank selected by port `0x0C`.
- Each expansion slot takes its own card, including several HBF floppy cards.
- New host file card: a device that loads and saves programs and data
  files in a host folder (or browser storage on the web) instead of tape.
- Raster-timed effects now land where real hardware puts them: port accesses
  happen inside the instruction's I/O cycle, the cursor interrupt fires on the
  falling edge of the cursor pulse, and CPU accesses to video RAM get wait
  states.
- The debugger shows BASIC 1.2 ROM symbols at the address where the ROM is
  currently mapped, and the VT-DOS disk ROM has a commented listing per page.

## v0.8.7 - 2026-09-18

- Cassette inject binds BASIC `TEXT`/`CHAIN`/`TOP`, and `rtvc -i` types `RUN`
  when the CAS autostart byte is set.
- `rtvc-tocas` flattens `rtvc-asm-v1` TOML into one zero-padded CAS image from
  `19EFH` when the first segment is a BASIC stub.
- Failed snapshot loads and tape injects now exit with an error instead of
  continuing.

## v0.8.6 - 2026-09-05

- Added `rtvc-basic` to compile numbered TVC BASIC source into CAS cassette
  images.
- Added `rtvc-tocas` to bulk convert `.bas` and `.asm` sources into sibling `.cas`
  files.
- Expanded the TVC debugger with bounded instruction tracing, richer
  automation, mapped-memory diagnostics, and rewindable frame history.
- Improved TVC video emulation and diagnostics, and reorganized ROM,
  snapshot, and local-state resources.


## v0.8.5 - 2026-06-20

- Added ZX Spectrum 48K emulation through the new `zx82` frontend.
- Added writable and formattable disk-image support.
- Added developer-mode and debugger UI improvements, expanded diagnostics, and
  ROM-aware disassembly tooling.
- Moved snapshots into the application data directory and improved ROM lookup.
- Expanded the TVC, BASIC, VT-DOS, and developer documentation.
- Expanded Windows and macOS releases into containing directories with disk,
  assembler, disassembler, and CAS-to-WAV command-line tools plus English and
  Hungarian documentation.

## v0.8.0 - 2026-06-13

- Added a simple built-in Z80 assembler.
- Added fastboot support to skip long RAM tests on startup.
- Improved the Gamebase dialog with autostart support, Escape-to-close, and case/Hungarian-accent-insensitive name filtering.
- Updated the web UI and reorganized the native menu.
- Decreased snapshot size and added application icons.
- Centered the emulator display while preserving responsive 4:3 scaling.

## v0.7.0 - 2026-06-09

- Build lightweight and full web bundles entirely with the optimized Cargo release profile.
- Added a searchable native/web Gamebase dialog with image tiles, metadata, extra screenshots, and on-demand CAS/DSK ZIP loading.
- Persisted native Gamebase media beside `rtvc.toml`, deduplicated recent-media names, and added File > Quit to the native app.
- Added debugger statistics and application-close commands, and improved debugger UI update responsiveness.
- Added tape playback progress to the emulator UI.
- Fixed browser audio initialization and Windows audio devices that use unsigned 8-bit PCM.

## v0.6.0 - 2026-06-09

- Added a full browser-based emulator UI with local CAS, DSK, ZIP, and snapshot file loading.

## v0.5.0 - 2026-06-04

- Added a TCP socket debugger command interface, supporting both native GUI and headless modes.
- Created a companion interactive Python REPL debugger client (`scripts/rtvc_debug.py`).
- Added command-line options (`-d`/`--disk`, `-t`/`--tape`, `-i`/`--inject`) to directly mount disk images, mount cassette tapes, or inject cassette tapes on startup.
- Added native GUI open-file dialogs for loading disk and cassette media.
- Fixed 16-bit address wrapping edge cases in the Z80 CPU instruction emulator.

## v0.4.1 - 2026-06-04

- Packaged macOS releases as an ad hoc signed `RTVC.app` bundle.
- Documented the macOS first-launch Control-click/right-click Open flow.
