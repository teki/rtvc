# Play and Developer Views, Projects

Backlog entry: [TODO.md — Developer Workspace](../../TODO.md#developer-workspace).
Revises the UI parts of [Integrated Editors](editors.md): the IDE A:/IDE B:
panes, the Simple-mode editor flip, the two host file drives, and the "no
project file" decision.

Status: **implemented**, 2026-12-05 (steps 1-5, 7 and 8; step 6 by the
[Devices menu](devices-menu.md)); see
[workspace-modes-progress.md](workspace-modes-progress.md). Shaped by the
[user stories](workspace-modes-stories.md); each decision below names the
stories it serves. [info/rtvc.md](../../info/rtvc.md#ide-and-projects) is
authoritative for the finished behavior.

## Problem

- The IDE has two panes bound to two host file drives (A: and B:). One is
  enough, and the drives are confusing.
- There is no notion of "my program": Build and Run act on whatever file is
  open, so a multi-file program has to be opened at its main file to run.
- Run always restores the fixed dev boot machine (64K+, BASIC 1.2, host file
  card), so a program cannot be tested on a machine with a VT-DOS disk.
- Choosing whether `LOAD`/`SAVE` use the tape, a disk or the host folder
  needs `POKE 2821/2829`.

## Background: how TVC BASIC sees files

Checked in the annotated ROM listings; this drives the device and Run
decisions.

- BASIC's `LOAD`, `SAVE`, `VERIFY`, `OPEN`, `CLOSE`, `GET` and `PRINT #`/
  `INPUT #` contain no tape or disk code. They issue `RST 30H` calls on class
  5 (or class 6 with `#6`): function 1 character I/O, 2 block I/O, 3 open or
  create (with the name), 4 close, 5 verify
  ([TVC12_D3.64K.asm](../../roms/TVC12_D3.64K.asm) `BASIC_OPEN`,
  `BASIC_LOAD`, `BASIC_SAVE`, `LEA35`, `LEA5A`). BASIC accepts only channel
  `#5` and `#6` for these statements.
- `RST30_DECODE` ([TVC12_D4.64K.asm](../../roms/TVC12_D4.64K.asm)) reads the
  class's selector byte at `0B00H+class` (input) or `0B08H+class` (output). A
  selector with bit 7 set names an expansion slot **for every function**, so
  a card in the class 5 selector replaces the cassette completely. Class 6
  always goes to the extension ROM, which takes the slot from selector byte 7.
- VT-DOS ([VT-DOS12-DISK.page0.asm](../../roms/VT-DOS12-DISK.page0.asm),
  `LC2F7`) and the host file card
  ([RTVC-HOSTFILE.asm](../../roms/RTVC-HOSTFILE.asm), init) both write
  `80H|slot` to `0B05H` and `0B0DH` at boot. Cards initialize in slot order,
  so the higher slot wins. `POKE 2821,n : POKE 2829,n` changes it by hand
  (`5` = cassette).
- What still differs is the device side: name syntax (VT-DOS paths and
  wildcards, host file `A:`/`B:`), error codes, the VT-DOS command line
  (`EXT2`), and search behaviour. The cassette's `CAS_OPEN_READ`
  ([TVC12_D7.64K.asm](../../roms/TVC12_D7.64K.asm)) reads forward through the
  tape, prints `Found: Y` for every header that does not match exactly
  (case-insensitive, length included) and keeps searching; `LOAD ""` takes
  the first file. Disk and host file devices look the name up and fail at
  once.
- Injection does not use any of this: `Emu::inject_tape_bytes` →
  `Tvc::load_cas` writes the CAS straight into RAM.

Consequence: cassette, VT-DOS and the host file card are interchangeable
back ends of one BASIC device. One machine can have all three; choosing
between them is only a matter of the two selector bytes.

## Decisions

### One machine

`EmuApp::emu` stays the only machine. Views are layouts over it.

- The Machine, Tape and Disk menus apply in both views.
- Switching views never resets or changes the machine (stories 1, 6).
- Run replaces whatever is running, as in PICO-8 (story 5).
- The debugger always shows this one machine (stories 9, 10).

Rejected: a separate Dev machine for the IDE. It would protect a play session
from Run, but needs ~190 call-site changes in `ui.rs`, a second `DebuggerUi`,
an "active machine" indicator, and a second disk setup to test disks.

### Two views: Play and Developer

Stories 1, 6, 10.

```
View
  [x] Developer view        Ctrl+`
  ---
  Panes             >       IDE, Screen, IO Log, CPU, Disassembly, ...
  Layout            >       Debug
                            IDE
```

- **Play view**: the TVC screen fills the window; keys go to the TVC.
- **Developer view**: the dock workspace. Every pane, the IDE included, can be
  opened, closed and moved. Keys go to the TVC only while the Screen pane is
  captured, as today.
- ``Ctrl+` `` toggles the two views at any time (already implemented).
- **Layout > Debug / IDE** replaces the arrangement with a preset; this is
  also how to get back to a known layout. "Debug" and "IDE" are presets, not
  modes: debugging without the IDE is the Debug preset, or closing the IDE
  pane.

  | Preset | Panes |
  | --- | --- |
  | Debug | today's Debugger Layout: Screen, CPU, Disassembly, Memory, Breakpoints, ROM Symbols, Frame History, Instruction Trace, IO Log, Events |
  | IDE | IDE left; Screen right with IO Log below it |

- The workspace file keeps one layout (as today). `WorkspaceMode` keeps
  `Simple | Developer` internally; only the UI says "Play" and "Developer
  view".

### One IDE pane

Stories 1, 3, 10.

- `WorkspaceTab::Ide(Drive)` becomes `WorkspaceTab::Ide`; `Drive` leaves
  `ide.rs`. Workspace files with `{"Ide": "A"}`/`{"Ide": "B"}` load as `Ide`
  (one kept).
- The pane shows one file; the editor follows its type: `.asm`, `.inc`,
  `.bas`, `.c80`, `.toml` and other text → text editor; `.gfx` → image
  editor; everything else → **hex view** (story 12).
- **Hex view** replaces today's info view. It is read-only: each line is the
  offset, 8 or 16 bytes in hex (16 when the pane is wide enough), and the
  same bytes as ASCII with `.` for unprintable bytes. It scrolls virtually,
  so a 720K DSK is cheap. A `.dsk` keeps **Boot this disk** and **Open in
  File Manager** in its `...` menu.
- **Open file...** opens any file under the rtvc root, inside the project or
  not (a loose file); the project stays open. Loose text and `.gfx` files can
  be edited and saved.
- With no project open, the pane shows **New project** and **Open project**
  in its middle instead of an editor.
- The pane's tool row: file selector, New file, Save | **Build**, **Run** |
  entry file name, cursor position, language.
- Unsaved files stay in memory while switching; Build and Run save all files
  first. The shared-buffer code stays, so a second pane could return.

### Projects

Stories 2, 3, 7, 8, 11.

A **project** is a folder under the rtvc root with a `project.toml`:

```toml
name = "Laser Squad"
entry = "main.asm"                    # Build and Run start here
machine = "64kplus,tvc12,ex1:hostfile"    # what Run resets to
run = "inject"                        # or "load": through LOAD "<stem>" + RUN
```

- All keys are optional. Defaults: `name` = folder name, `entry` = none
  (Build/Run ask to pick one), `machine` = `DEV_BOOT_MACHINE`, `run` =
  `inject`. Unknown keys are kept on save.
- **New project** asks for a name and a starter, **ASM** or **BASIC**, and
  creates `<root>/<name>/` with `project.toml` and `main.asm` or `main.bas`
  (prints a line; the ASM one returns to BASIC) as the entry, and opens it.
- **Open project** lists root folders that contain a `project.toml`, plus
  recent projects. Choosing a folder without one offers **Make project**,
  which writes a default `project.toml`. This is how existing files in
  `<root>/A` become a project.
- The open project and the open file are stored in the settings
  (`project`, `project_file`) and restored on start.
- One project is open at a time. More IDE panes may come later; several
  projects at once would complicate tracking the machine's state, so that
  waits.
- The file selector lists the project folder and its subfolders. Other files
  open through **Open file...** or the File Manager (F4).
- Build and Run need a project: without one they are disabled, with the
  hint "Open or create a project". A loose file opened with **Open file...**
  is edited, never built.
- **Entry file**: `.asm` or `.bas`. C80 comes later. **Set as entry file** in the file selector's `...` menu
  writes `entry`; the selector marks the entry, and the tool row shows it.
  Build and Run always build and run the entry, never the open file.
- `project.toml` is reserved: an entry named `project.asm` is refused,
  because its symbol file would overwrite the project file.
- **Use current machine for project** (Machine menu, while a project is
  open) writes the current machine id to `machine`; this is how a project
  gets a VT-DOS card (story 11).

### Build

Story 4.

- Build saves all files, builds the entry, and writes `<entry stem>.cas` and,
  for ASM, `<entry stem>.toml` (symbols) into the project folder. This is the
  existing `studio::build`, given the entry path instead of the open file.
- Errors (`file:line: message`) list under the editor; clicking one opens
  that file, which may be an included one, and puts the cursor on the line.
  Today the error click only moves within the open file.
- Success shows the written files and their sizes.
- After a successful ASM build the debugger's **program symbols** become
  that build's symbols (story 9). Run builds first, so the symbols always
  belong to the program that is running.
- Program symbols are new: the GUI debugger only has the ROM symbol
  database today, and `rtvc-asm` TOML is only loaded by the TCP client
  (`loadasm`). They are a separate table beside the ROM symbols, never mixed
  with them: one build's labels and line addresses, replaced as a whole by
  the next build, cleared when the project closes. The disassembly, memory
  view and breakpoints look up program symbols first, then ROM symbols. A
  BASIC entry has no symbols, so its build clears the table.

### Run

Stories 5, 8, 11.

1. Build. On error, stop; the machine is untouched.
2. Cold-reset to the **project's machine** and boot it to the BASIC prompt
   in one go (see Boot warp below): about 50 frames, 25 ms on the host.
   - No snapshot is restored, so the inserted DSKs, tape and host folder stay
     as they are; nothing has to be re-inserted.
   - Run boots with fast boot even when the setting is off, as the dev boot
     snapshot does today.
   - Run needs a cold boot (a clean machine, and only cold boots warp): it
     sets `COLD_FLAG` (U0 `0B22H` = `FFH`) before the reset.
   - This makes the machine the project's machine; the status line says so
     when the configuration changed.
3. Load and start, by `run`:
   - `inject` (default): write the CAS into RAM and type `RUN`, as today.
   - `load`: set the LOAD/SAVE device to the host folder and type
     `LOAD "<stem>"` then `RUN`. Verify the typer waits for the load to finish
     before `RUN` is typed; otherwise type only `LOAD` and wait for the
     prompt.
4. Give the Screen pane the keyboard. The program runs in the developer view;
   Escape or clicking the editor returns the keyboard to the editor.

- **Run full screen** (in the Run button's menu) does the same, then switches
  to the Play view. **Always run full screen** (a setting, not per project)
  makes plain Run do this.

### Boot warp

Measured 2026-12-04 (release build, from cold reset until the CPU first sits
in `KB_CHIN_WAIT`, sys `D61BH`):

| Machine | Fast boot off | Fast boot on |
| --- | --- | --- |
| `64kplus,tvc12`, `,ex1:hostfile` | waits on the boot screen for a key | 49 frames (0.98 s TVC), 22 ms host |
| `,ex1:vtdos12`, `,ex0:vtdos12,ex1:hostfile` | the same | 52 frames (1.04 s TVC), 29 ms host |

So the patched boot is cheap; only its one second of TVC time is visible.

**Done 2026-12-04** (`Emu::start_boot_warp`, `--fast-boot`; see
[info/rtvc.md](../../info/rtvc.md#rom-loading-and-fast-boot)):

- **Cold boots warp to the prompt.** With fast boot on, power-on and a reset
  that boots cold run frames back to back, as tape warp does, until the ROM
  first waits for a key. The user sees the prompt at once.
- **Warm resets do not warp.** A single RESET boots warm, and the ROM's warm
  path waits about half a second so that a second RESET boots cold. Warping
  it closed that window and broke the double click. `Emu::reset` reads
  `WARM_FLAG`/`COLD_FLAG` (U0 `0B21H`/`0B22H`) before resetting and warps
  only a cold boot.
- **Ready signal**: PC at a frame end inside the ROM's keyboard character
  wait, per known ROM like the fast boot patches: sys `D61BH` (1.2),
  `CA9FH` (2.2). Unknown ROMs, fast boot off, or no wait within 250 frames:
  no warp, or warp ends.
- **No warp with a crt cartridge.** A `MOPS` cartridge takes over from the
  boot (`pack_man` copies itself to RAM and never reaches BASIC), and
  telling when is not simple. Expansion cards (VT-DOS, host file) warp.
- Known edge: a program started during boot that reads the keyboard without
  the ROM (a VT-DOS autostart, if any) would run warped until the 250-frame
  limit. Not seen yet.
- **Run** uses the same loop synchronously: `Emu::boot_to_prompt(machine)`
  then inject. Done 2026-12-04 for `DEV_BOOT_MACHINE` and Gamebase; the
  embedded boot snapshots, `cargo xtask dev-snapshot` and the boot-state
  cache idea are gone. Every project machine will boot the same way and
  equally fast. Launching every `progs/` game both ways gave identical
  screens after 1500 frames (one differed by 2 pixels: timing).
- Warp honors breakpoints, as tape warp does. It has no setting of its own:
  it is part of Fast boot. Audio during warp is dropped, as for tape warp.
- Zx82 and CPC are unchanged.

- **Run without reset** (`Ctrl+Shift+R`) stays: build and inject into the
  machine as it is, refused unless it is a TVC at the BASIC prompt.
- With a `.dsk` file selected in the file selector, its `...` menu offers
  **Boot this disk**: insert into VT-DOS drive 0 and reset (error if the
  machine has no VT-DOS card). Not part of Run.

### Host file card: the project folder

Story 8.

The host file card serves **one folder: the open project's folder**, or
`<root>/A` with no project open. This reverses the unreleased two-drive
change (`CHANGES.md` "Unreleased"):

- One `HostFileStore`; `DRIVES` and `drive_mounts` go. A leading `A:` or `B:`
  in a name is still stripped and ignored, so programs written meanwhile keep
  working.
- Card snapshot version 3 drops the per-file drive (versions 1 and 2 load).
- Disk menu: a **Host folder: <name>** label; choosing another folder there
  opens it as the project (with Make project if needed), so there is one
  setting, not two.
- Settings: `drive_mounts[0]`, if not `A`, becomes the initial project
  folder; B: is dropped.

### LOAD/SAVE device selector

Story 8. **Moved:** the selector, its status-bar label and the boot default
are now designed in the [Devices Menu plan](devices-menu.md), which places
it in a merged Devices menu and applies the default at the BASIC prompt
instead of through the host file card's port 8. The notes below are kept for
history.

A GUI for `POKE 2821/2829`, in the Disk menu and as a status-bar label:

```
Disk
  LOAD/SAVE device      >   (•) Tape
                            ( ) VT-DOS disk (slot 1)
                            ( ) Host folder (slot 2)
  ---
  Host folder: laser    >   ...
  VT-DOS drive 0: x.dsk >   ...
```

- The list holds Tape plus each fitted VT-DOS or host file card. Choosing
  one writes `05H` or `80H|slot` to `0B05H` and `0B0DH` at once.
- The current entry is read back from the two bytes every frame, so a POKE
  or a program that changes them shows truthfully ("mixed" if they differ).
- Writes go through a new `Tvc` method that writes U0 RAM regardless of the
  current page map, offered only once the OS has initialized the selectors.
- **Boot default.** Card init rewrites the selectors on every reset, so the
  choice is also stored as the machine's default device (`tape`, `disk`,
  `folder`) beside the machine id in `rtvc.toml`, replacing
  `host_file_default`. The host file card applies it: its port 8 changes from
  "bit 0 = register as default" to "the selector value to install, `00H` =
  leave alone", and the ROM writes that value. Presets place the host file
  card above the HBF card so it initializes last. Without a host file card,
  rtvc applies the default once the BASIC prompt is up after reset.
- To verify first: class 6 (`#6`) is routed by selector byte 7. If the
  extension ROM passes functions 3–5 through to the card, the host file card
  could claim `#6` while VT-DOS keeps `#5` (`LOAD #6,"NAME"` with no
  switching).

## Implementation order

Each step builds and passes tests on its own.

1. **One IDE pane.** `WorkspaceTab::Ide`, one open file, workspace and
   settings migration. Update `ide_tests.rs`, `workspace_tests.rs`.
2. **Views and presets.** View menu with Developer view, Panes, Layout >
   Debug / IDE; IDE preset with one pane and IO Log.
3. **Projects.** `project.toml` read/write (keep unknown keys), New / Open /
   Make project, empty-state buttons, project file selector, Open file...
   for loose files, hex view, entry file and Set as entry file, settings for
   project and file.
4. **Build and Run on the entry.** Build the entry; error click opens other
   files; a program-symbol table in the debugger, filled from each build;
   Run as `boot_to_prompt` + inject on the project's machine (boot warp,
   `boot_to_prompt` and `--machine` are done); Run full screen.
5. **Host file card on the project folder.** Drop the second drive, prefix
   stripping, card snapshot v3, Devices menu label, settings migration.
6. **LOAD/SAVE device selector.** Done by the
   [Devices Menu plan](devices-menu.md) instead. Originally: U0 write helper, menu and status label,
   read-back, port 8 selector value in `host_file.rs` and
   `RTVC-HOSTFILE.asm` (reassemble, update the ROM test), boot default with migration from `host_file_default`,
   slot order in presets. Investigate `#6`.
7. **Project machines and `run = "load"`.** Use current machine for
   project, the `load` run method, Boot this disk.
8. **Docs.** `info/rtvc.md` (views, IDE, projects, host file card, device
   selector, Run), `info/tvc.md` (class 5/6 routing and cassette search, if
   not already complete), `README.md` and `README.en.md`, `CHANGES.md`
   (rewrite the Unreleased host file and IDE entries), development skill,
   [editors.md](editors.md) (mark A:/B: panes, Simple flip, two drives and
   "no project file" as superseded), Hungarian docs that mention the IDE or
   the drives.

Later: more IDE panes; Undo Run (one "before
Run" snapshot); the File Manager as a dock pane; gutter breakpoints and
current-line highlight; separate input/output device choices.

## Validation

- Unit: workspace migration (`Ide(A)` → `Ide`), settings migration
  (`ide_a_file`, `drive_mounts`, `host_file_default`), `project.toml` round
  trip with unknown keys and defaults, entry-file rules (`project.asm`
  refused), hex view line formatting (8 and 16 columns, unprintable bytes), host file name prefix stripping, card snapshot v1/v2 → v3.
- Build: an error in an included file reports that file and line; a second
  build replaces the program symbols as a whole, ROM symbols stay; a BASIC
  build clears them; Build with another file open still builds the entry.
- Emulator tests: with HBF in slot 1 and the host file card in slot 2, each
  device choice makes `SAVE`/`LOAD` reach the right device; the boot default
  survives reset; the read-back reflects a BASIC `POKE 2821,5`. Run with
  `run = "load"` loads the built CAS through the folder.
- Boot warp: cold reset with fast boot reaches `KB_CHIN_WAIT` within one
  repaint's warp budget on each preset; fast boot off does not warp; a
  breakpoint during boot stops it. Run on a VT-DOS project machine keeps the
  DSK inserted.
- Manual, native and web: walk through stories 1–12.

## Open questions

None. The Tape and Disk menus will be reworked separately; the LOAD/SAVE
device selector's place in them (and any status-bar label) is settled
there, not here.

Answered 2026-12-04: New project offers an ASM or a BASIC starter; the
debugger's program symbols always belong to the last build of the entry;
Build and Run always use the entry, never the open file.
