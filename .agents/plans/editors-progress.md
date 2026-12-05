# Integrated Editors — Progress

Plan: [editors.md](editors.md). Branch: `editors`.

## Status

Done: root folder (native and web `files` IndexedDB store), two-drive host
file card with Disk menu folders, the Gamebase cache under
`<root>/gamebase/` (`3fea791`, `30540cb`), the shared DSK library with the
file manager (`eeccac4`), the dev boot snapshot (`6ba544e`), the IDE
panes with Run and Build (`e274af8`), the BASIC extras (`d0cdf77`), and
the editor extras (`d312923`), the editor speed check, the image editor with
`INCGFX`, and its select/move and grab from screen (2026-12-05), and the
sound editor with `INCSFX` (2026-12-05). Next: another
later round.

## Done

- **Spike, drive prefix**: BASIC 1.2 and 2.2 pass `SAVE "B:HELLO"` to the
  `FILE` device with the colon (it became `b_hello.cas` before). No ROM change
  needed.
- [files.rs](../../src/emulator/files.rs): `FileStore` trait, path rules
  (`normalize`, `join`, `parent`, `file_name`), `RootDir` (native),
  `MemoryRoot` (web, with a `Change` queue), `DriveStore` (one folder as a
  `HostFileStore`). Tests in `files_tests.rs` run every case on both stores.
- [host_file.rs](../../src/emulator/host_file.rs): two drives
  (`set_drives`), `split_drive`, per-file drive, snapshot version 2 (reads 1).
- [emu.rs](../../src/emulator/emu.rs): `files()`, `root_dir`/`set_root_dir`,
  `drive_mount`/`set_drive_mount`, `drive_root_path`, `drive_host_dir`;
  `set_host_file_dir` now mounts an absolute folder on A:. Default root
  `~/Documents/rtvc`.
- Settings: `root_dir`, `drive_a`, `drive_b`; legacy `host_file_dir` or an
  existing `files/` is mounted on A: ([main.rs](../../src/bin/main.rs)).
- UI ([ui.rs](../../src/ui/ui.rs)): Disk menu shows host file drive submenus
  (nested root folders, Other folder..., Reset) when the card is fitted, DSK
  entries under VT-DOS Disks when an HBF is fitted too; Expansion submenu has
  the root folder chooser; web upload goes to A:'s folder.
- Web: IndexedDB version 2 adds the `files` store keyed by path; the upgrade
  moves version 1 `hostfile` records into `A/`. `rtvcApplyFileChanges`
  applies each frame's writes and deletes in order. Verified in the browser
  pane: seeded a version 1 database, loaded the app, checked migration, put,
  delete, and reload.
- Gamebase: archive members are written to `gamebase/<archive>/<file>` in
  the root on native and web (`gamebase_media_path`); `media_cache_dir` and
  `rtvc-media/` are gone.
- [dsk.rs](../../src/emulator/dsk.rs): `DiskGeometry`, `TvcDiskImage`,
  `format`, `dos_name`, and `DskImage` (in-memory list/read/write/delete,
  free space, full-disk check). `rtvc-dsk` and **Insert Empty Disk** use it.
- [file_manager.rs](../../src/ui/file_manager.rs): two-panel window under
  File > File Manager...; DSK images open as folders; copy, move, rename,
  delete, new folder, new DSK, view, upload, download (ZIP for several files
  on web). Busy paths (drive mounts, mounted HBF images) are protected. Web
  keys arrive through `web_key` because the canvas handler queues them; the
  JS map gained F3, F5 to F8, taken only while the window is open. Verified in
  the browser pane: New DSK, entering the image, keyboard navigation, F5 copy
  of `B/new.bas` into `A/new.dsk`, persistence after reload.
- Dev boot snapshot: `snapshots/dev12hostfile.rtvcsnap.zip`, machine
  `64k+tvc12+ex1:hostfile` (slot 1 instead of the planned slot 0: the tested
  slot, and slot 0 stays free for an HBF). `DEV_BOOT_SNAPSHOT` and
  `Emu::load_dev_boot` in [emu.rs](../../src/emulator/emu.rs);
  `make_dev_boot_snapshot` behind the hidden `rtvc --write-dev-snapshot`;
  `cargo xtask dev-snapshot`. The ZIP stores the card ROM; tests check it
  against the build and that BASIC saves to B: right after loading. Fixed
  in the IDE step: it is now booted with fast boot; without it the firmware
  boot screen swallowed the first keys typed after loading.
- [studio.rs](../../src/studio/studio.rs): `SourceKind`, `build` (BASIC and
  ASM to CAS, ASM symbols as `rtvc-asm-v1`), includes through the root store
  with `..` inside the root, `BuildError` with file and line.
  `render_rtvc_asm_v1` moved from `rtvc-asm` into
  [asm.rs](../../src/emulator/asm.rs). `Emu::run_program` restores the dev
  boot (or not), injects and types `RUN`.
- [ide.rs](../../src/ui/ide.rs): IDE A:/B: panes (`WorkspaceTab::Ide(Drive)`),
  View > IDE Layout, Simple-mode Code flip (status bar, View menu,
  ``Ctrl+` ``), shared buffers, file selector, New/Save/Run/Build, gutter
  with error mark, BASIC/ASM highlighting, CAS info view, open files kept in
  the settings. Verified in the browser pane: New, typing, Ctrl+Enter Run
  (program output on the screen), error line and go-to-line, Build writes
  `demo.cas`, CAS info view, Ctrl+S, flip both ways, keys reach the TVC
  after Run, reopen after reload, Developer IDE Layout with Run capturing the
  Screen.
- BASIC extras ([basic.rs](../../src/emulator/basic.rs)): Hungarian letters
  map to the TVC codes `80H`-`88H` and `90H`-`98H` (checked against the
  keyboard tables and the character matrices in the extension ROM);
  outside strings they fold to `00H`-`08H` as the ROM's `FOLD_CASE` does.
  The detokenizer tracks strings and `REM`/`DATA` because `95H`-`98H` are
  also tokens. A BASIC 1.2 test runs accented names and strings: names may
  not start with an accented letter. `renumber(source, start, step)`
  updates `GOTO`/`GOSUB` lists, `THEN`, `ELSE`, `RESTORE`; the IDE's `...`
  menu has Renumber with start and step. Verified in the browser pane:
  Renumber of a program with `GOTO` and a Hungarian `REM`, then Run.
- Editor extras ([ide.rs](../../src/ui/ide.rs)): find row (`Ctrl+F`, Enter,
  Shift+Enter, F3), go to line (`Ctrl+G`), comment toggle (`Ctrl+/`), block
  indent and unindent (Tab, Shift+Tab with several lines). The text
  operations are plain functions with tests. Unsaved files: a desktop quit
  dialog with Save and Quit (`Ide::save_all`), and a web `beforeunload`
  warning (`rtvcSetUnsaved`). Verified in the browser pane: find and F3,
  comment on and off, indent and unindent, go to line, Esc, and the
  `beforeunload` guard following the unsaved state.
- Editor speed: measured with the ignored test `editor_speed_on_rom_listings`
  and in the browser pane (frame callbacks timed from JS, emulator paused).
  Each pane now reuses its highlighted `LayoutJob` and gutter job while the
  text is unchanged, still passing them to egui so its per-line galley
  cache stays warm (caching the galley instead would make every edit a
  full relayout, since egui drops galleys unused for a frame). Numbers are
  in [info/rtvc.md](../../info/rtvc.md#ide-panes): fine for TVC-sized
  sources, sluggish past several thousand lines on the web; a custom widget
  that draws only visible lines would be the fix.
- Image editor: [gfx.rs](../../src/emulator/gfx.rs) parses, validates,
  packs and writes `.gfx`; `INCGFX` in [asm.rs](../../src/emulator/asm.rs)
  emits its lines with the `.gfx` line numbers (errors and the TOML point
  into the image file); `SourceKind::Image` routes `.gfx` to
  [gfx_editor.rs](../../src/ui/gfx_editor.rs) (sprites, mode, palette, pen,
  line, rect, fill, pick, grid, zoom, undo) with a Text/Image toggle.
  Packing checked against the docs and the emulator's serializer in
  `tvc_vid.rs`. Verified in the browser pane: new 4-colour image, pen,
  rectangle, fill, save, reopen after reload, the text view, and Build of
  an `.asm` with `INCGFX`. The tool row's right-hand labels now give way in
  narrow panes (they had covered and blocked the Text button).
- Image editor, select and grab ([gfx_editor.rs](../../src/ui/gfx_editor.rs)):
  the Select tool (`Selection` with lifted pixels over a base sprite, so a
  move does not erase what it passes), nudge, Delete, Escape, Ctrl+A, Copy,
  Cut and Paste as `.gfx` pixel rows (key fallback to an internal copy),
  Crop and New sprite widened to whole bytes. Grab screen uses
  `Vid::screen_capture` / `Emu::screen_capture` and `grab_screen`; the empty
  file offers From the TVC screen. Found and fixed: the canvas response had
  an automatic id, so the tool keys never saw it focused. Verified in the
  browser pane: grab of the BASIC screen (256x240, 4 colours), select and
  drag of "TV", New sprite (20x9), S, Ctrl+A, arrows, copy and paste, save
  and reload.
- Sound editor: [sfx.rs](../../src/emulator/sfx.rs) parses and writes
  `.sfx`, maps notes to `PITCH` (checked against the user guide's scale
  table), emits `INCSFX` tables and BASIC lines, and renders through
  `sound::render_tones`; `INCSFX` in [asm.rs](../../src/emulator/asm.rs)
  shares the `INCGFX` load path (`AsmFileKind::Sound`); `SourceKind::Sound`
  routes `.sfx` to [sfx_editor.rs](../../src/ui/sfx_editor.rs); the IDE hands
  Play's samples to `EmuApp`, which mixes them into the TVC's audio, or sends
  them on the host clock while paused. Measured over the TCP debugger
  (branch build, BASIC 1.2, port-write trace): chained `SOUND` steps last
  `DURATION`-1 ticks; the documented `PLAYSFX` routine and the Copy BASIC
  lines both give steps of exactly their `.sfx` length after the first.
  Verified in the browser pane: new effect, drawing notes and volumes (a
  fast drag fills the columns between samples, added after the first try
  painted only the ends), Play with the play position and audio pushed (also
  while paused), Save, the Text view, Copy BASIC.
- **Spikes, settled**: eframe text input works in a dock pane on web; the
  canvas key handler does not see keys while egui's text input has focus.
- Docs: [info/rtvc.md](../../info/rtvc.md) (host file card drives, rtvc root
  folder, file manager, DSK library, IDE panes), dev boot snapshot, README,
  CHANGES, development skill.

## Validation run

- `cargo test --lib`: 344 passed (DSK library, file manager, dev boot, studio,
  IDE, Hungarian, renumber, find, comment, indent, gfx and INCGFX tests
  included); `cargo test --bin rtvc-asm` 15 passed.
- `cargo build`, `cargo check --bins --features cli-tools`, `cargo check --lib`
  for `wasm-full` and lightweight `wasm,web-vid-simple` on wasm32: clean.
- `cargo clippy --lib`: the same 78 warnings as before the IDE step; none
  in new or changed code.
- Full web bundle built and booted in the browser pane.
- Not run: the native app by hand (Disk menu drive entries, file manager
  with rfd dialogs and native keys, IDE panes with native keys and `Cmd`
  shortcuts on macOS, the unsaved-files quit dialog).

## Known gaps

- Web root files are all held in memory; fine for TVC-sized files, but large
  DSK collections in `gamebase/` will grow the startup load.
- Folders made with `mkdir` on web are not stored; an empty folder disappears
  after reload.
- IDE: Run without reset does not check that the machine is at the BASIC
  prompt; only the assembler's first error is shown; find does not highlight
  all matches. On the web the automation tool's `Ctrl+/` (no key code) and
  its first typed text after a field takes focus did not arrive; real key
  events did. Renumber replaces the buffer text from outside
  `TextEdit`; whether `Ctrl+Z` undoes it is not checked.
- Web: text inserted through composition (the browser automation's `type`,
  possibly IME input) can repeat in the next focused egui text field; plain
  key presses do not.
- Sound editor: one effect plays at a time; no tunes (effect sequences),
  envelopes or DAC waveforms; Copy BASIC numbers from 1000. With the
  browser pane hidden, frames are throttled and the paused preview arrives
  in 200-300 ms chunks, so it stutters there.
- Image editor: undo is per session; a moved or pasted block is opaque; comments in a `.gfx` are lost on the first edit; a sprite is not
  shown on the TVC screen until a program draws it.
- Web typing in files of several thousand lines is slow (80-100 ms per key
  at 7,600 lines): TextEdit lays out and paints the whole text.

## Next

1. Later rounds from the plan: the debugger pane, C80.
