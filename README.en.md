# rtvc

Language: English | [Magyar](README.md)

`rtvc` is an open source, cross-platform emulator for the Videoton TV Computer
(TVC), a Hungarian 8-bit home and school computer from the 1980s.

The emulator is still in active development. It can already run TVC 64K and
64K+ machines with keyboard input, video, sound, cassette loading, HBF/VT-DOS
disk images, snapshots, and a native desktop UI.

Try the browser demo: [teki.one/rtvc](https://teki.one/rtvc/)

## About the TVC

The Videoton TV Computer, usually shortened to TVC, was a Hungarian 8-bit home
and school computer produced by Videoton in the second half of the 1980s. It
used a Z80 CPU, built-in BASIC, cassette storage, graphics modes instead of a
separate text-only display mode, and optional expansions such as floppy disk
support.

More historical background is available on the
[VIDEOTON TVC website](http://tvc.hu/html/tvc_attekintes.html) (Hungarian).

The [TVC block diagram](https://raw.githubusercontent.com/teki/rtvc/refs/heads/master/info/tvc-block-diagram.svg) shows how the machine is
built, based on the figures of the TVC hardware book. For the details of the
hardware (memory, I/O, timing, video, sound, cassette, connectors), see the
[TVC Technical Reference](info/tvc.md).

## Features

- TVC 64K and 64K+ machine variants.
- ROM 1.2 and ROM 2.2 machine selections, with optional VT-DOS/HBF cards and cartridge.
- Host file expansion card: BASIC `LOAD`/`SAVE` straight to a host folder.
- Z80 CPU emulation with FUSE and ZEX validation test harnesses.
- MC6845-based video output with fast-frame and interleaved rendering modes.
- Native keyboard, video, and sound through the desktop UI.
- CAS and multi-file `.tvt` tapes (with recording) and DSK disk image support.
- Snapshot save/load using `.rtvcsnap` and `.rtvcsnap.zip`.
- Full browser-based egui web application, plus lightweight snapshot bundles
  for standalone demos.
- TCP socket debugger for native GUI and headless use.
- Experimental IDE with projects, a Z80 assembler, BASIC, and image and
  sound editors.

## Documentation

- [IDE User Guide](info/ide.md) — the root folder and settings file, the
  file manager, projects, and writing BASIC, assembly, music and graphics in
  the built-in IDE.
- [TVC Technical Reference](info/tvc.md) — detailed machine specification for
  emulator authors and low-level developers.
- [TVC BASIC Reference](info/basic.md) — TVC BASIC language commands,
  statements, functions, graphics, sound, and system variables.
- [VT-DOS Compatible Floppy Disk System](info/vt-dos.md) — user guide for
  the TVC floppy disk subsystem: setup, BASIC usage, and CLI commands.
- [rtvc Implementation and Usage Reference](info/rtvc.md) — emulator
  architecture, media, snapshots, debugger, UI, and build targets.
- [C80 Language Reference](info/c80.md) — language, generated code,
  optimization, diagnostics, and library entry. **Work in progress:** C80 is experimental
  and may change without notice.
- [C80 Tutorial](info/c80/tutorial.md) — walkthrough with compilable examples
  (work in progress).
- [rtvc Assembler Reference](info/assembler.md) — helper assembler and
  disassembler syntax, formats, and debugger workflow.
- [Reference Books (Hungarian)](books/README.md) — proofread Markdown
  editions of three classic TVC books:
  - Kaszanyiczki László's commented system ROM listing
    ([*A Videoton TV-Computer ROM listája*](books/tvc_rom-kaszanyiczki.md));
  - Benedek–Monok's [*TV-Computer hardver*](books/tvchardver/tvchardver.md),
    with its schematics, timing diagrams, tables and an errata list;
  - Videoton's [*TV-Computer kezelési útmutató*](books/kezelesiutmutato/kezelesiutmutato.md),
    the user guide shipped with the computer, with connector pinouts, the note
    table and the keyboard code tables.

## Download

Download the latest release from the
[GitHub Releases page](https://github.com/teki/rtvc/releases).

Release archives are available for:

- Windows x64
- macOS x64
- macOS Apple Silicon
- Linux x64
- Linux arm64

Extract the archive and run:

- `rtvc.exe` on Windows
- `RTVC.app` on macOS
- `./rtvc` on Linux

See [Linux First Launch](#linux-first-launch) for requirements.

The release packages include the emulator, ROM files, bundled programs, the
complete English and Hungarian documentation trees under `info/` and
`info.hu/`, and a full browser version in `web/`.

### Command-line tools

The Windows, macOS, and Linux packages also include these small utilities. They are in
the package root with an `.exe` suffix on Windows, under `bin/` on macOS, and in the package root on Linux;
run any tool with `--help` for its complete options:

| Tool | Purpose | Example |
| --- | --- | --- |
| `rtvc-dsk` | Create, inspect, and modify TVC FAT12 disk images. | `rtvc-dsk dir disk.dsk` |
| `rtvc-asm` | Assemble small Z80 sources to TOML, CAS, or raw binary. | `rtvc-asm --format cas demo.asm -o demo.cas` |
| `rtvc-c80` | (Experimental, work in progress.) Compile C80 sources or a project manifest to assembly, `rtvc-asm-v1` segments, or raw binary. | `rtvc-c80 build main.c80 --origin 0x8000 --emit-asm out.asm` |
| `rtvc-basic` | Compile numbered TVC BASIC source to CAS or raw program bytes. | `rtvc-basic demo.bas -o demo.cas` |
| `rtvc-tocas` | Convert `.bas`, `.asm`, and `rtvc-asm-v1` TOML sources to sibling `.cas` files. | `rtvc-tocas demo.bas helper.asm program.toml` |
| `rtvc-disasm` | Convert binary or ROM bytes to round-trippable assembler source. | `rtvc-disasm --origin C000H rom.bin -o rom.asm` |
| `rtvc-cas2wav` | Convert TVC `.cas` files or a `.tvt` tape to a 44.1 kHz WAV file for a real TVC. | `rtvc-cas2wav a.cas b.cas output.wav` |
| `rtvc-tape` | List, build and split `.tvt` tapes. | `rtvc-tape build games.tvt a.cas b.cas` |
| `rtvc-tap2toml` | Convert a ZX Spectrum TAP image to structured TOML for analysis and porting tools. | `rtvc-tap2toml game.tap -o game.toml` |

See the [assembler reference](info/assembler.md) for the assembler and
disassembler syntax and output formats, and the
[TVC BASIC reference](info/basic.md#tokenized-program-format) for `rtvc-basic`.
`rtvc-tocas` converts `.bas`, `.asm`, and `rtvc-asm-v1` TOML files to sibling `.cas`
images. TOML flattening requires a BASIC stub at `19EFH`.

### macOS First Launch

The macOS app is ad hoc signed, not notarized. If macOS blocks it after
download, remove the browser quarantine flag from the extracted directory:

```bash
xattr -dr com.apple.quarantine rtvc-macos-arm64
```

Use `rtvc-macos-x64` instead when you downloaded the Intel build. Applying the
command to the containing directory also covers the command-line tools.

You can also download the archive from Terminal, which usually avoids the
browser quarantine flag:

```bash
curl -L https://github.com/teki/rtvc/releases/latest/download/rtvc-macos-arm64.zip | ditto -x -k - $HOME/Downloads/rtvc
```

### Linux First Launch

The Linux builds run on distributions with glibc 2.35 or newer: Ubuntu 22.04,
Debian 12, Fedora 36, or later. Pick `rtvc-linux-x64` for Intel and AMD PCs and
`rtvc-linux-arm64` for 64-bit ARM machines (`uname -m` prints `x86_64` or
`aarch64`). Download, extract, and start it from a terminal:

```bash
curl -L https://github.com/teki/rtvc/releases/latest/download/rtvc-linux-x64.tar.gz | tar xz -C $HOME
```

```bash
cd $HOME/rtvc-linux-x64 && ./rtvc
```

The emulator uses X11 or Wayland with OpenGL, ALSA for sound (PipeWire and
PulseAudio provide it), and `xdg-desktop-portal` for the open and save
dialogs. Desktop installs normally have all of these. On a minimal install,
add them with your package manager, for example on Ubuntu or Debian:

```bash
sudo apt install libasound2t64 libgl1 libxkbcommon0 xdg-desktop-portal-gtk
```

On Debian 12 and Ubuntu 22.04 the sound package is `libasound2`. In a virtual
machine without 3D acceleration, `libEGL` and `MESA` warnings in the terminal
are harmless: the emulator falls back to software rendering.

## Using the Emulator

The native app provides menus for selecting the machine type, loading cassette
or disk images, saving and loading snapshots, and saving screenshots. The
default Play view stays focused on the TVC screen. Enable **View > Developer
view** to use dockable panes; open or close them through **View > Panes**, or
pick **View > Layout > IDE** or **Debug** to reset the arrangement. `Ctrl+1`
is the Play view, `Ctrl+2` the debugger, `Ctrl+3` the IDE and `Ctrl+4` the
file manager; in a browser use `Ctrl+Shift+1`–`4`, as Windows and Linux
browsers keep `Ctrl+1`–`4` for their tabs.
Click the Screen pane to capture TVC keyboard input and press Escape to release
it.

Choose **View > Layout > Debug** for integrated CPU, disassembly, memory,
breakpoint, BASIC 1.2 ROM-symbol, event, screen, and IO-log panes. The debugger
is available in both the native app and full browser app; each pane can also be
opened individually through **View > Panes**.

Supported user files:

| File type | Purpose |
| --- | --- |
| `.cas` | TVC cassette image: one file. |
| `.tvt` | TVC tape (TZX): several files, as on a cassette. |
| `.dsk` | Floppy disk image for HBF/VT-DOS. |
| `.zip` | Program archive containing a `.cas` or `.dsk` file. |
| `.rtvcsnap` | Raw rtvc snapshot. |
| `.rtvcsnap.zip` | Compressed rtvc snapshot. |

Snapshots are the easiest way to preserve the current machine state. The native
app can save compressed `.rtvcsnap.zip` files, load `.rtvcsnap` or
`.rtvcsnap.zip` files, and start directly from a snapshot path.

### Tapes

On the TVC, **Devices > Tape** opens `.cas`, `.zip` and `.tvt` files. A `.tvt`
holds several files, as a cassette does; `.cas` files and the `.cas` files of
a ZIP become one tape. Under **On this tape**, a click winds
to a file and **Extract** saves it as `.cas`; **Save as...** saves the tape as
`.tvt`. **Inject** writes the program into memory, and **Reboot + inject**
boots to the BASIC prompt first.

**Record** presses REC and PLAY: `SAVE` and `OPEN OUTPUT` write onto the tape
at its position and record over what follows (with no tape in, a blank one
goes in). Save the tape with **Save as...** afterwards; rtvc asks
before an unsaved recording or disk is ejected or replaced, but not when you
quit.

### Host files

The **Host files** expansion card loads and saves programs in a folder on your
computer instead of on tape. In **Machine > Machine settings...**,
set an empty slot (for example `ex1`) to **Host files** and press **Save and
reboot**. The machine id then
contains `ex1:hostfile`. The card makes itself the LOAD/SAVE device at
boot, so BASIC's `LOAD "NAME"` and `SAVE "NAME"` and the other cassette
commands use the folder instead of the tape. The **Devices** panel, which
the status bar opens too, shows which device is active and switches between
Tape, VT-DOS and the folder; **Device after reset** in **Machine settings...**
keeps the choice across resets:

- `SAVE "HELLO"` writes `hello.cas`, a normal CAS image that also loads as a
  tape.
- `LOAD "HELLO"` reads `hello.cas`, or a file named exactly `hello`. Names are
  matched without regard to case.
- A name with an extension, such as `SAVE "HELLO.BIN"`, is kept as is and
  stored without the 128-byte CAS container block.

The card serves one folder inside the rtvc root folder (`~/Documents/rtvc`
by default, changed with **Choose root folder...** at the card's
entry in the **Devices** panel): the
open IDE project's folder, or `A` when no project is open. A leading `A:` or
`B:` in a name is ignored. A folder saved with an older version (`files/`,
or the folder in `host_file_dir`) is still used when no project is open.
The browser version stores the files in the browser and offers **Upload
file...** and **Download** in the same entry. A changed default-device
setting applies after reset.

### IDE and projects

The [IDE User Guide](info/ide.md) covers this in full. In short: with the
Developer view on, **View > Layout > IDE** (or **View > Panes >
IDE**) opens the code editor. Programs live in **projects**: a folder in the
root folder with a `project.toml`:

```toml
name = "Hello"
entry = "main.asm"                     # what Build and Run build
machine = "64kplus,tvc12,ex1:hostfile" # the machine Run boots
run = "inject"                         # or "load": LOAD "MAIN" from the folder
```

**Project > New project...** creates one with a starter `main.asm` or
`main.bas`; **Make project from folder** turns an existing folder into one.
Press **Run** (`Ctrl+R`, or `Ctrl+Enter` in the browser): it builds the entry
file, writes `main.cas` next to it as Build does, cold-boots the project's
machine (inserted tapes and disks stay), loads the program and types `RUN`. **Run full screen** in the menu beside
Run also hides the panes. **Build** (`Ctrl+B`) writes `main.cas` next to the
entry, so `LOAD "MAIN"` loads it at the TVC prompt. **Machine > Use current
machine for project** makes the machine you set up the one Run boots. The
`...` menu sets the entry file, renumbers BASIC, and boots a `.dsk`; binary
files open in a hex view. After an assembly build the debugger shows the
program's labels.
A `.gfx` file opens in an image editor (pen, line, rectangle, fill,
select and move with copy and paste, the TVC palette and modes, and
**Grab screen** to take the TVC screen as a sprite); assembly pulls its sprites in with
`INCGFX "ship.gfx"` (see [info/assembler.md](info/assembler.md)).
A `.sfx` file opens in a sound editor: draw an effect's notes and volumes
step by step, play it through the emulated sound circuit, and copy it as
BASIC `SOUND` lines; assembly pulls effects in with `INCSFX "jump.sfx"`,
with a short player routine in [info/assembler.md](info/assembler.md).

**File > File Manager...** shows the root folder in two panels. It opens
`.dsk` images as folders, so you can copy files between drive folders and
disk images (F5 copy, F6 move, F8 delete, Tab to switch panels).

## Run From Source

Install a recent Rust toolchain, then run:

```bash
cargo run --bin rtvc
```

Start a given machine with fast boot:

```bash
cargo run --bin rtvc -- --machine 64kplus,tvc12,ex0:vtdos12 --fast-boot
```

`--machine` (`-m`) picks the machine for this run, with the same id as
`machine_type` in `rtvc.toml`: model (`64k` or `64kplus`), BASIC ROM (`tvc12`,
`tvc22`), then cards (`ex<slot>:<card>`) and a cartridge (`cart:<name>`),
separated by commas. `--fast-boot` turns Fast boot on for this run, so the
machine is at the BASIC prompt at once. Neither is saved.

Load media on startup:

```bash
# Mount a floppy disk image
cargo run --bin rtvc -- -d path/to/disk.dsk

# Mount a cassette tape for standard loading
cargo run --bin rtvc -- -t path/to/tape.cas

# Inject a cassette tape directly into memory
cargo run --bin rtvc -- -i path/to/tape.cas
```

`-i` first boots the machine to the BASIC prompt, then injects the program;
a non-zero CAS autostart byte makes it type `RUN` too. For mixed C80 examples
(C80 is experimental):

```bash
cargo run --bin rtvc -- --machine 64kplus,tvc12,ex0:vtdos12 -i info/c80/out/pong.cas
```

When running from source, place ROM files in `roms/`. Optional program archives
and media files can go in `progs/`.

## Web Emulator

The release archive includes a full browser version of the emulator. To use it,
serve the `web/` directory and open it in a browser:

```bash
cd web
python -m http.server 8000
```

Developers can build the same web application and serve it locally with:

```bash
cargo install wasm-bindgen-cli --version 0.2.130
# Build the web bundle into docs/
cargo xtask bundle-web-full docs
# Serve the docs/ directory (on macOS/Linux)
python scripts/serve_docs.py
# Or serve the docs/ directory (on Windows)
scripts\serve_docs.bat
```

The native and web File menus provide a TVC Gamebase browser whose catalog,
screenshots, and selected game archive are fetched on demand. Its name filter is
case-insensitive and treats Hungarian accented vowels as their unaccented
equivalents; press Escape to close the dialog. The web emulator can also open
local CAS, DSK, ZIP, and snapshot files. CAS, DSK, or ZIP files placed in
`docs/bundled/` before running `cargo xtask bundle-web-full docs` are shipped
with the web build and listed in its **Devices** panel; prefer ZIP so large
disk images are committed compressed. On phones and tablets the web
emulator shows an on-screen joystick (D-pad, Fire, Acc) that can be hidden
with the joystick button, and Bluetooth or USB gamepads work in both web
builds (press a button to wake one up); `?joy=9` moves them to the second
joystick port. Small web preferences use
`localStorage`; recent tape and disk bytes use IndexedDB. Gamebase media is
saved under `gamebase/` in the rtvc root folder (`~/Documents/rtvc` on the
desktop, browser storage on the web). Loading a Gamebase
title automatically boots a clean TVC 1.2 VT-DOS machine to the BASIC prompt,
attaches or injects its media, and types `RUN` for CAS or `LOAD "*"` for DSK.
Dragging a CAS, DSK, or ZIP onto the emulator window starts it the same way;
dropped snapshots load directly.

### Linking to a program

Add `?run=<file>` to the web emulator's address to make a link that starts a
program as soon as the page opens:

```text
https://teki.one/rtvc/?run=https://example.com/mygame.cas
https://teki.one/rtvc/?run=https://example.com/mydisk.dsk
```

`<file>` can be a URL, a path relative to the page, or the name of a file
bundled with the web build (`?run=lasersqd_tvc.zip`). What happens depends on
its type:

- `.cas`: loaded into memory and started with `RUN`.
- `.dsk`: attached to drive A: and started with `LOAD "*"`.
- `.zip`: the first `.rtvcsnap` in it is used, otherwise the first `.cas` or
  `.dsk`.
- `.rtvcsnap`, `.z80`: the saved state is restored directly.

A file on another site must be served over `https`, and its server must allow
cross-origin requests (the `Access-Control-Allow-Origin` header), otherwise
the browser blocks the download. `raw.githubusercontent.com` links work;
GitHub release downloads usually do not.

If the file's URL contains `&`, `#`, `+`, `%` or spaces, URL-encode it, for
example with `encodeURIComponent(fileUrl)` in JavaScript. For Gamebase titles,
the details pane shows a ready-made `Web:` link.

## Developer Notes

Useful commands:

```bash
cargo build
cargo run --bin fuse_test
cargo run --bin perf_test
```

The socket debugger is available in both native GUI and headless modes:

```bash
# Native UI with debugger on port 8089
cargo run --bin rtvc -- -p 8089

# Headless emulator with debugger on port 8080
cargo run --bin rtvc -- -H -p 8080
```

For the full development workflow, see
[.agents/skills/development/SKILL.md](.agents/skills/development/SKILL.md).

## Contributing

Issues and pull requests are welcome. Emulator accuracy reports are most useful
when they include a small reproduction: the machine type, media file, snapshot,
command typed on the TVC, and any relevant port or interrupt logs.

Please keep emulator behavior changes covered by focused tests where practical,
and update the appropriate consolidated reference in `info/` when changing TVC
behavior, core architecture, snapshot format, media handling, or build
workflows.

## Acknowledgements

`rtvc` was ported from the earlier JavaScript implementation
[teki/jstvc](https://github.com/teki/jstvc). The CPU test flow uses public Z80
validation material such as FUSE and ZEX test programs. The project also relies
on historical TVC hardware information and preservation material.

The three-channel music player (`3ch_adsr`) in the music editor and the
assembler is Béla Szalontai's (Fast & Force), from his 2024 TVC sound package
*Többcsatornás hanggeneráló programcsomag*, ported to rtvc-asm in
[coding/lib/tvc3ch_adsr.inc](coding/lib/tvc3ch_adsr.inc).

## License

The emulator code is licensed under the [MIT License](LICENSE). The
`3ch_adsr` player is © 2023-2024 Béla Szalontai, also under the MIT License;
its notice is in [coding/lib/tvc3ch_adsr.inc](coding/lib/tvc3ch_adsr.inc).

ROMs, cassette/disk images, snapshots, screenshots, manuals, and other
historical or third-party machine materials are included for preservation,
compatibility testing, or convenience where present. They are not covered by the
MIT license unless explicitly stated.
