# Integrated Editors — Progress

Plan: [editors.md](editors.md). Branch: `editors`.

## Status

Implementation order step 1 (spikes) is partly done; steps 2 and 3 (root
folder and two-drive host file card with Disk menu folders) are done except
the web `files` IndexedDB store. Nothing is committed yet.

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
- Web: root files persist as `recent-media` `hostfile` records named by path;
  flat legacy names load into `A/`.
- Docs: [info/rtvc.md](../../info/rtvc.md) (host file card drives, rtvc root
  folder), README, CHANGES, development skill.

## Validation run

- `cargo test --lib`: 301 passed.
- `cargo build`, `cargo check --bins --features cli-tools`, `cargo check --lib`
  for `wasm-full` and lightweight `wasm,web-vid-simple` on wasm32: clean.
- `cargo clippy --lib`: no new warnings (80 before and after).
- Not run: the app by hand (native or web).

## Known gaps

- Web deletes and renames in `MemoryRoot` are not mirrored to IndexedDB
  (nothing issues them yet). Fix with the path-keyed `files` store
  (`DB_VERSION` 2) before the file manager lands.
- Gamebase still downloads to `rtvc-media/`; moving it to `<root>/gamebase/`
  is part of the storage step.

## Next

1. Spikes still open: `TextEdit` speed on a large file; eframe text input in a
   dock pane on web.
2. Web `files` IndexedDB store with delete, and the one-time migration.
3. Gamebase cache under `<root>/gamebase/`.
4. DSK library (`src/emulator/dsk.rs`) moved out of `rtvc-dsk`.
5. File manager.
