# Integrated Editors — Progress

Plan: [editors.md](editors.md). Branch: `editors`.

## Status

Done: root folder (native and web `files` IndexedDB store), two-drive host
file card with Disk menu folders, the Gamebase cache under
`<root>/gamebase/` (`3fea791`, `30540cb`), and the shared DSK library with the
file manager (`eeccac4`), and the dev boot snapshot (uncommitted). Step 1
spikes are partly done.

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
  against the build and that BASIC saves to B: right after loading. Not used
  by the UI yet: the IDE Run is its first user.
- Docs: [info/rtvc.md](../../info/rtvc.md) (host file card drives, rtvc root
  folder, file manager, DSK library), dev boot snapshot, README, CHANGES, development skill.

## Validation run

- `cargo test --lib`: 317 passed (DSK library, file manager and dev boot snapshot tests included).
- `cargo build`, `cargo check --bins --features cli-tools`, `cargo check --lib`
  for `wasm-full` and lightweight `wasm,web-vid-simple` on wasm32: clean.
- `cargo clippy --lib`: 78 warnings, none in new or changed code (80 before).
- Full web bundle built and booted in the browser pane.
- Not run: the native app by hand (Disk menu drive entries, file manager
  with rfd dialogs and native keys).

## Known gaps

- Web root files are all held in memory; fine for TVC-sized files, but large
  DSK collections in `gamebase/` will grow the startup load.
- Folders made with `mkdir` on web are not stored; an empty folder disappears
  after reload.

## Next

1. Spikes still open: `TextEdit` speed on a large file; eframe text input in a
   dock pane on web.
2. IDE panes: `WorkspaceTab::Ide(Drive)` with a `TextEdit` editor, Run
   (from the dev boot snapshot) and Build.
3. BASIC extras: character table and Renumber.
