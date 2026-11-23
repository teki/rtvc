# Integrated Editors — Progress

Plan: [editors.md](editors.md). Branch: `editors`.

## Status

Implementation order steps 2 and 3 are done: root folder (native and web
`files` IndexedDB store), two-drive host file card with Disk menu folders,
and the Gamebase cache under `<root>/gamebase/`. Step 1 spikes are partly
done. First step committed as `3fea791`.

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
- Docs: [info/rtvc.md](../../info/rtvc.md) (host file card drives, rtvc root
  folder), README, CHANGES, development skill.

## Validation run

- `cargo test --lib`: 302 passed.
- `cargo build`, `cargo check --bins --features cli-tools`, `cargo check --lib`
  for `wasm-full` and lightweight `wasm,web-vid-simple` on wasm32: clean.
- `cargo clippy --lib`: no new warnings (80 before and after).
- Full web bundle built and booted in the browser pane.
- Not run: the native app by hand; the Disk menu drive entries have not been
  clicked through.

## Known gaps

- Web root files are all held in memory; fine for TVC-sized files, but large
  DSK collections in `gamebase/` will grow the startup load.
- Folders made with `mkdir` on web are not stored; an empty folder disappears
  after reload.

## Next

1. Spikes still open: `TextEdit` speed on a large file; eframe text input in a
   dock pane on web.
2. DSK library (`src/emulator/dsk.rs`) moved out of `rtvc-dsk`.
3. File manager.
