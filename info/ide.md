# rtvc IDE User Guide

rtvc has a small development environment built in: a file manager, a code
editor with projects, and editors for TVC graphics, sound effects and music.
You write a program, press **Run**, and it runs on the emulated TVC a moment
later. This guide explains where your files are and how to use each part.

To open the IDE, press `Ctrl+3`, or turn on **View > Developer view** and
pick **View > Layout > IDE**. The IDE pane is on the left, the TVC Screen and
the IO Log on the right. **View > Panes** opens or closes single panes.

Four keys switch between the views, with Ctrl on every system, macOS too:

| Key | View |
| --- | --- |
| `Ctrl+1` | Play view: only the TVC screen |
| `Ctrl+2` | the debugger: Screen, CPU, disassembly, memory and more |
| `Ctrl+3` | the IDE |
| `Ctrl+4` | opens or closes the file manager |

In a browser on Windows or Linux, `Ctrl+1`–`4` switch browser tabs instead;
use `Ctrl+Shift+1`–`4` there. They work in every build.

![The IDE: a BASIC program on the left, its output on the TVC Screen, the IO Log below](images/ide-overview.png)

Contents:

- [Where things are](#where-things-are)
- [The file manager](#the-file-manager)
- [Projects](#projects)
- [BASIC](#basic)
- [Assembly](#assembly)
- [Sound effects and music](#sound-effects-and-music)
- [Graphics](#graphics)
- [Keyboard shortcuts](#keyboard-shortcuts)

## Where things are

### The root folder

All your files live in one folder, the **rtvc root folder**. The IDE, the
file manager and the TVC's host files card all work inside it, and nothing
reaches outside it.

| Version | Root folder |
| --- | --- |
| Desktop | `Documents/rtvc` in your home folder (for example `C:\Users\you\Documents\rtvc` or `/Users/you/Documents/rtvc`) |
| Browser | stored in the browser itself, for this site only |

To use another folder on the desktop, fit a **Host files** card (see below)
and choose **Choose root folder...** in the card's entry in the **Devices**
menu. The folder you pick is remembered. For a single run, start rtvc with
`--root-dir <folder>`; that folder is not remembered.

In the browser the files stay in the browser's storage: clearing the site's
data deletes them. Use the file manager's **Upload** and **Download** to move
files in and out, and download anything you want to keep.

A typical root folder:

```text
rtvc/
  A/                  files the TVC saves when no project is open
  hello/              a project
    project.toml      the project's settings
    main.asm          the program
    main.cas          written by Build and Run
    main.toml         labels and line addresses (assembly only)
    ship.gfx          an image
    tune.mus          a song
  games/laser/        projects may sit in subfolders (up to three levels)
  gamebase/           programs started from the Gamebase browser
  disks/work.dsk      a floppy image (the file manager opens it as a folder)
```

Folders are created when something is first written into them, so a new root
folder starts empty.

### The host folder: where the TVC loads and saves

The **Host files** card is an expansion card that lets BASIC's `LOAD` and
`SAVE` use a folder on your computer instead of a tape. Open
**Machine > Machine settings...**, set a free slot, for example `ex1`, to
**Host files**, and press **Save and reboot**. The machine presets used by new projects already have one.

The card serves one folder, the **host folder**:

- the open project's folder, when a project is open;
- `A` in the root folder, when no project is open.

So with a project open, `SAVE "TEST"` at the TVC prompt writes `test.cas`
into the project folder, and `LOAD "MAIN"` loads the program Build wrote
there. Names are not case sensitive. A name with an extension, such as
`SAVE "SCORES.DAT"`, is stored as a plain file of that name. The status bar
and the **Devices** menu show which device `LOAD` and `SAVE` use, and switch
between the tape, a disk drive and the host folder.

### The settings file: rtvc.toml

The desktop version keeps its settings in a small text file, `rtvc.toml`. It
is read from the folder you start rtvc from, if that folder has one;
otherwise it is next to the rtvc program. On macOS that is inside the app
bundle, in `rtvc.app/Contents/MacOS`. The window layout is saved beside it as
`rtvc-workspace.json`. The browser version keeps both in the browser's
storage.

You do not need to edit `rtvc.toml`: every setting in it is changed from the
menus, and rtvc writes it again when a setting changes. It looks like this:

```toml
machine_type = "64kplus,tvc12,ex1:hostfile"   # Machine > Machine settings
video_model = "interleaved"                   # Machine > Video
fast_boot = true                              # Machine > Fast boot
warp_loading = false                          # run at full speed while a tape loads
root_dir = "/Users/you/Documents/rtvc"        # Choose root folder...
default_device = "ex1"                        # Devices > Make default after reset
project = "hello"                             # the open project
project_file = "hello/main.asm"               # the file open in the IDE
run_full_screen = false                       # Run > Always run full screen

[tape]
loaded = false
recent = ["/Users/you/Downloads/game.cas"]

[disk]
loaded = false
recent = ["games/disk1.zip"]
```

The machine id names the memory (`64k` or `64kplus`), the BASIC version
(`tvc12` or `tvc22`), the card in each expansion slot (`ex0:vtdos12` for the
VT-DOS disk card, `ex1:hostfile` for the host files card) and an optional
cartridge (`cart:name`). If the file gets into a bad state, delete it: rtvc
starts with its defaults and writes a new one.

## The file manager

**File > File Manager...** (`Ctrl+4`) shows the root folder in two panels side by side,
in the style of Norton Commander. Copying and moving go from one panel to the
other. It is the place to organize projects, collect files, and get them onto
and off floppy images.

Each panel shows one folder. The active panel is the one with the cursor;
**Tab** switches panels.

![The file manager: a project folder on the left, a new floppy image on the right with a program copied into it](images/file-manager.png)

| Key | Button | Action |
| --- | --- | --- |
| Arrows, Page Up/Down, Home, End | | move the cursor |
| Enter | | open a folder, or a `.dsk` image as a folder |
| Backspace, or Enter on `..` | | go up a level |
| Insert or Space | | mark a file (several marked files are copied, moved or deleted together) |
| F3 | **F3 View** | view the file as text, or as a hex dump |
| F5 | **F5 Copy** | copy to the other panel's folder |
| F6 | **F6 Move** | move to the other panel's folder |
| Shift+F6 | **Shift+F6 Rename** | rename |
| F7 | **F7 Folder** | make a new folder |
| F8 or Delete | **F8 Delete** | delete (it asks first) |
| Escape | | close the file manager |

More buttons:

- **New DSK** makes an empty floppy image, ready for VT-DOS.
- **Upload** brings files from your computer into the current folder. Use it
  to add programs you downloaded, or, in the browser, any file at all.
- **Download** saves the marked files (or the one under the cursor) to your
  computer. In the browser,
  several files arrive as one `rtvc-files.zip`.

### Floppy images

A `.dsk` file opens like a folder. Copy files into it and out of it as you
would between folders, so you can put a program you built onto a disk for
VT-DOS, or take a program off a disk to work on it. A few rules come from the
disk format:

- A disk has no subfolders, so you cannot copy a folder into one.
- Names on a disk are DOS names: up to 8 characters, a dot and 3 more. Longer
  names are shortened when they are copied in.

### What the file manager will not touch

Some things are in use by the TVC, and the file manager keeps them safe:

- the host folder itself cannot be deleted, moved or renamed (the files in it
  can);
- a floppy image that is in a disk drive cannot be deleted or moved, and
  nothing can be copied into it.

Take the disk out of the drive (Devices menu) first. Files that the TVC saves
appear in the panels within a second, so you can watch a `SAVE` arrive.

### What to do with the files you find

| File | What it is | What to do with it |
| --- | --- | --- |
| `.bas` | BASIC source text | Open it in the IDE; Run or Build it |
| `.asm`, `.inc`, `.z80` | Assembly source | Open it in the IDE; Build the project's entry |
| `.gfx` | Image (sprites) | Opens in the image editor |
| `.sfx` | Sound effects | Opens in the sound editor |
| `.mus` | Song | Opens in the music editor |
| `.cas` | A TVC program, as `SAVE` writes it | `LOAD` it from the host folder, or load it through **File > Load Tape...** |
| `.tvt` | A tape of several programs | **Devices > Tape** |
| `.dsk` | Floppy image | Open it in the file manager, or **...** > **Boot this disk** in the IDE (needs a VT-DOS card) |
| `.zip` | Program archive | **File > Load Tape...** or **Load Disk...** take the `.cas` or `.dsk` inside |
| `.toml` | `project.toml`, or labels written by Build | Text; see [Projects](#projects) |

You can also drop a `.cas`, `.dsk`, `.zip` or snapshot onto the rtvc window
to start it.

## Projects

A **project** is a folder in the root folder that holds a `project.toml`
file. Everything about a program lives in its folder: the sources, images,
songs, and the files Build writes. Only a project can be built and run.

### Creating and opening a project

The first button of the IDE's tool row is the **Project** menu. It shows the
project's name when one is open.

![The Project menu, with Open project showing the projects of the root folder](images/project-menu.png)

- **New project...** asks for a folder name and whether the program is
  assembly or BASIC. It creates the folder with a `project.toml` and a
  starter `main.asm` (a program that prints a line and returns to BASIC) or
  `main.bas` (one `PRINT` line). Press **Run** to see it work.
- **Open project** lists every project in the root folder.
- **Make project from folder** (inside Open project) turns a folder you
  already have into a project. It picks the entry file for you: `main.asm`,
  `main.bas`, or the only source file in the folder.
- **Open file** opens any file under the root folder for editing, without
  leaving the project. Such a file is never built.
- **Close project**.

rtvc remembers the open project and file, and opens them again at the next
start.

### project.toml

```toml
name = "Laser Squad"                    # shown in the Project menu
entry = "main.asm"                      # the file Build and Run build
machine = "64kplus,tvc12,ex1:hostfile"  # the TVC that Run starts
run = "inject"                          # or "load"
```

Every line is optional. You can edit the file in the IDE like any other; your
comments are kept when rtvc changes it.

- `name`: without it, the folder name is used.
- `entry`: the program's main file, an `.asm` or `.bas` file in the project
  folder. Build and Run always build the entry, whichever file you have open.
  To change it, open a file and choose **...** > **Set as entry file**.
- `machine`: the machine Run starts, as a machine id (see
  [rtvc.toml](#the-settings-file-rtvctoml)). The default is a 64K+ TVC with
  BASIC 1.2 and a host files card. To change it, set the machine up in
  **Machine > Machine settings...**, then choose **Machine > Use current machine for** (the
  project's name).
- `run`: how Run puts the program into the machine. `inject` (the default)
  writes it straight into memory. `load` types `LOAD "MAIN"` so the TVC loads
  it from the host folder itself, as a user would; this needs a host files
  card in the machine.

### The tool row

| Control | What it does |
| --- | --- |
| Project menu | new, open and close projects; open other files |
| File selector | the files of the project folder; subfolders open in place; `*` marks unsaved changes |
| **New** | a new file in the project: give a name such as `game.bas`, `game.asm`, `ship.gfx`, `jump.sfx` or `tune.mus` |
| **Save** | saves the file (`Ctrl+S`) |
| **Run** | builds the entry and runs it (`Ctrl+R`) |
| `⏷` beside Run | **Run full screen**, and **Always run full screen** |
| **Build** | builds the entry without running it (`Ctrl+B`) |
| **...** | **Set as entry file**, **Renumber** (BASIC), **Boot this disk** (`.dsk`: puts it in drive 0 and restarts; needs a VT-DOS card) |
| **Text** / **Image** / **Sound** / **Music** | switch between an editor and the file's text |

On the right the row shows the entry, the language, and the cursor's line and
column.

![The file selector lists the files of the project folder](images/file-list.png)

### Build and Run

**Build** saves every changed file, then builds the entry into a TVC program
and writes it next to the entry: `main.asm` becomes `main.cas`, a cassette
image that `LOAD "MAIN"` loads at the TVC prompt. For assembly it also
writes `main.toml`, the program's labels and the address of every source
line. The status line shows the sizes.

**Run** builds the same way, then:

1. restarts the project's machine and waits for the BASIC prompt. A tape or
   disk you inserted stays in, and so do the files in the host folder;
2. puts the program in (`inject` or `load`, see above);
3. types `RUN`.

The Screen then has the keyboard, so you can play at once; press Escape to
give the keyboard back to the IDE. **Run full screen** also hides the IDE.
**Run without reset** (`Ctrl+Shift+R`, or Shift-click **Run**) skips the
restart and uses the TVC as it is, which is quicker but expects the TVC to
be at the BASIC prompt.

If the build fails, the errors are listed under the tool row as
`file:line: message`. Click one to open that file at that line.

### Editing

Unsaved changes are kept while rtvc runs, also when you switch to another
file. When you quit with unsaved files, rtvc asks whether to save them. A file
the TVC saved into the project shows up in the file selector, and opening it
shows the new content.

| Key | Action |
| --- | --- |
| `Ctrl+F` | find (Enter: next, Shift+Enter: previous; F3 and Shift+F3 repeat) |
| `Ctrl+G` | go to a line |
| `Ctrl+/` | comment or uncomment the selected lines |
| Tab, Shift+Tab | indent or unindent the selected lines |

`.cas`, `.dsk` and other binary files open as a hex dump. For a BASIC
program in a `.cas`, **BASIC listing** shows it as text.

## BASIC

BASIC programs are plain text with line numbers, as you would type them at
the TVC prompt:

```basic
10 PRINT "Hello!"
20 FOR I=1 TO 10
30 PRINT I
40 NEXT I
```

Build turns the text into the TVC's own tokenized form (the same bytes as
typing it in and saving it with `SAVE`), so `LOAD` and `RUN` work as usual.
The IDE colours line numbers, keywords, strings and comments (`REM` or `!`).
Hungarian letters (`á é í ó ö ő ú ü ű`) are written as you type them and
stored as the TVC's own codes.

- **...** > **Renumber** numbers the lines again from a start with a step (10
  and 10 by default), and changes `GOTO`, `GOSUB`, `ON ... GOTO`, `THEN`,
  `ELSE` and `RESTORE` targets to match. It changes the text but does not
  save it, so you can look first. Jumps to lines that do not exist are left
  as they are, and the status line counts them.
- `Ctrl+/` puts `!` comments after the line numbers.
- A program is limited to what fits in BASIC's memory, 42,256 bytes on a
  64K TVC.

**Help > Help Contents** has a short BASIC reference inside rtvc; the
[TVC BASIC Reference](basic.md) lists every command in detail. To play music from
BASIC, see [Using music in a program](#using-music-in-a-program); for sound
effects, **Copy BASIC** in the sound editor writes `SOUND` lines.

## Assembly

Assembly programs are Z80 source for rtvc's assembler. The starter program
shows the shape:

```asm
; Hello: prints a line and returns to BASIC.

        ORG 4000H
START:  LD DE,MESSAGE
        LD BC,MESSAGE_END-MESSAGE
        RST 30H
        DB 22H              ; editor block output: BC bytes from DE
        RET

MESSAGE:
        DB "Hello from Hello!",0DH,0AH
MESSAGE_END:
```

- `ORG` sets where the program runs, anywhere from `1A3EH` to `BFFFH`. Build
  adds a short BASIC line and a loader in front of the code, so `main.cas`
  loads and runs like a BASIC program and then jumps to `START` (or to the
  first byte if there is no `START`). A `RET` goes back to BASIC.
- `BASIC_START` instead of `ORG` makes the program a BASIC line itself, for
  very small programs.
- `INCLUDE "file.inc"` assembles another file in place, `INCBIN "font.bin"`
  puts a file's bytes in, and `IMPORT` brings in the labels of another
  program's `.toml`. Paths are relative to the file that names them; `..`
  steps up a folder, and a path starting with `/` starts at the root folder,
  so projects can share a library folder.
- `INCGFX`, `INCSFX` and `INCMUS` bring in images, sound effects and songs
  made in the IDE's editors; see the sections below.

![game.asm draws the SHIP sprite from ship.gfx with INCGFX; the ship shows on the Screen after Run](images/assembly.png)

After a build the debugger knows the program's labels: in the Debug layout
the disassembly shows a `label:` line before each labelled address, and the
breakpoint list names the addresses. The
[Assembler Reference](assembler.md) describes the whole language: directives,
macros, expressions, and the command-line `rtvc-asm`.

**Help > Help Contents > Assembly** keeps a quick reference at hand while you
write: the directives, every Z80 instruction with its T-states, the TVC's
memory map and paging, video memory layout, ports, keyboard rows, and the
common `RST 30H` system calls.

## Sound effects and music

The TVC has one tone generator. rtvc offers three ways to use it:

| Kind | File | Editor | Plays with |
| --- | --- | --- | --- |
| Sound effects | `.sfx` | sound editor | BASIC `SOUND`, or the ROM from assembly (`INCSFX`) |
| Game music | `.mus`, engine Tier 0 | music editor | the Tier 0 player: one voice and drums, light enough to play beside a game, with effects over it |
| Title music | `.mus`, engine 3ch_adsr | music editor | Béla Szalontai's three-voice player: rich sound, but it takes most of the machine |

### The sound editor (.sfx)

A `.sfx` file holds one or more effects. An effect is a row of steps; each
step is a note (or a rest), a volume from 0 to 15 and a length in ticks of
20 ms. An empty file offers **New sound effect**.

![The sound editor: blue bars set each step's note, green bars its volume](images/sound-editor.png)

The grid shows each step as a bar at its pitch, with its volume below. Drag
over the grid to draw notes, right-drag to draw rests, and drag over the
lower bars to set volumes. The row above the grid picks the effect (add,
delete, rename), the default step length (**Speed**) and the number of steps.
The step row edits the selected step.

Keys on the grid: Space plays, Left and Right select a step, Up and Down move
its note a semitone (with Shift an octave), `.` makes a rest, `I` inserts a
step, Delete removes it.

- **Copy BASIC** copies `SOUND` lines that play the effect, starting at line
  1000, to paste into a BASIC program.
- **Copy for songs** copies the effect as a `.mus` instrument, so a Tier 0
  song can play it over the music.
- In assembly, `INCSFX "sounds.sfx"` brings the effects in as tables for the
  ROM's tone routine; the [Assembler Reference](assembler.md#files-include-incbin-and-import)
  has a short routine that plays one.

### The music editor (.mus)

A new or empty `.mus` file starts with a choice:

- **Game music: 1 voice and drums (tier0)**
- **Title music: 3 voices (3ch_adsr)**
- or paste MML text (`t120 l8 o4 cdeg`, `A`, `B`, `C` lines for the
  channels, or a Mabinogi `MML@...;` song) and press **Import MML**; see
  [Importing MML and MIDI songs](#importing-mml-and-midi-songs).

The editor shows one **section** at a time as a piano roll: time runs left to
right, one column per row, pitch bottom to top.

![The music editor playing: the orange line is the play mark, at the row being heard](images/music-editor.png)

- Click to place a note with the selected instrument; drag right to hold it;
  right-click for a rest.
- Arrows select rows and move the note (Shift: an octave); `.` places a rest,
  Delete erases.
- **Channel 1 2 3** picks the channel you edit. The other channels are shown
  dimmer, and channels the engine does not play fainter still.
- With Tier 0, a drum lane under the notes adds or removes the chosen
  **Drum** in a row. **plays 1 2 3** picks which channel's notes Tier 0
  plays, so a three-channel song can be heard voice by voice.
- Placing or moving a note plays it on its own, so you hear what you set.
- A key and a scale (major, minor, pentatonic) make new notes snap to it.

The rows above the grid set the song:

- The **engine**, **Speed** (ticks of 20 ms per row: smaller is faster) and
  **Swing** (the length of every second row, for an uneven beat).
- **Section**: pick, add (**+**), **Copy**, delete (**−**), rename, and set its
  length in **Rows**.
- **Play order**: the sections in the order they play. Click one to edit it;
  right-click to move it, remove it, or **Loop from here** (where play goes on
  after the end).
- **Instrument**: the instrument new notes get, **Add...** one made for the
  engine, and its settings below. With 3ch_adsr an instrument has a length
  (how long the note rings); with Tier 0 it has volume and pitch lists, a
  priority for drums and effects, and a slide.

**Undo** and **Redo** keep every change of the session. **Edit as text** (or
the **Text** button) shows the `.mus` text, which you can also edit by hand;
the [rtvc reference](rtvc.md#music-songs) describes the format. Note that the
editor writes the text again on every change, so comments in a `.mus` file
are not kept. Warnings, such as notes an engine cannot play, appear under the
controls.

### Playing

The play row above the editor:

| Control | What it does |
| --- | --- |
| ⏮ | back to the start |
| **Play** | plays from the play mark (Space in the editor) |
| **Play from row** | plays from the selected row (**Play from cursor** in the text) |
| **Stop** | stops; the play mark stays where the music stopped (Space too) |
| Loop mode | **Loop song** (the play order, then its loop), **Loop section** (one section over and over), **Play once** |
| **Mute 1 2 3** | leaves channels out the next time you play |
| **In machine** | plays in the TVC on the Screen instead of in the editor |

Songs play inside the editor at once; the TVC on the Screen is left alone.
A mark shows the row you hear, and the view follows it from section
to section. When you stop, Play goes on from the mark; click or drag along
the row numbers under the grid to move it.

You can **edit while the music plays**. A changed note is heard the next time
play reaches it, and a changed volume or pitch list on the next tick. Bigger changes, such as a
held note becoming a new note or a section getting longer, start play again
from the row you hear, so notes that are sounding start again once.

The editor uses the same player code as the TVC, so what you hear is what the
program will play. **In machine** proves it: it builds a small program and
runs it on the Screen's TVC.

While a Tier 0 song plays, the play row also lists the song's instruments,
and **Play effect** fires one as a sound effect over the music, as a game
would.

### Importing MML and MIDI songs

You do not have to start from an empty grid. **MML** (Music Macro Language)
is a short text form of music, and a lot of it is shared online. Paste it on
the start screen of an empty `.mus` file and press **Import MML**:

```text
#TITLE Tune
t120 l8 o4            ; tempo, default note length, octave
A cdeg >c4< r g&g     ; channel A: notes, a quarter note, a rest, a tie
B o2 c2 g2            ; channel B
A [cdeg]3             ; [ ... ]3 repeats three times
```

Notes are `c` to `b` with `+` (sharp) or `-` (flat) and a length (4 is a
quarter, 8 an eighth, a dot lengthens); `r` is a rest, `o`, `<` and `>` set
the octave, `l` the default length and `t` the tempo. Lines `A`, `B` and `C`
are the three channels. Mabinogi songs, which start with `MML@` and split
the channels with commas, paste as they are. One channel gives a Tier 0
song, two or three give a 3ch_adsr song.

What to expect:

- Notes snap to a grid of sixteenths, and the tempo sets the song's speed.
  Very short notes (under half a row) are dropped.
- A channel plays one note at a time, so chords become their top note.
- Volume (`v`) and note length (`q`) are ignored; the song gets default
  instruments, which you can change afterwards.
- The song is cut into sections of 64 rows, and a repeated passage becomes a
  section played again.

**MIDI files** (`.mid`) are imported on the command line:

```bash
rtvc-mus --import tune.mid -o tune.mus
```

It lists the file's tracks and takes up to three; `--tracks 2,1,3` picks
which, in channel order. Drums are not imported. Copy the `.mus` into a
project with the file manager and it opens in the music editor.

A large collection of Mabinogi MML, much of it game and film music, is at
[gunesmml.weebly.com](https://gunesmml.weebly.com/gunes-favorites.html).
Those arrangements, and the music in them, belong to their authors: use them
to learn and to try the editor, and check before you share a program with
one.

### Using music in a program

- **From BASIC:** **Copy BASIC** in the music editor copies a block of BASIC
  lines: a loader at the start of the program and the song as `DATA` lines
  from line 9000. Then `EXT 0` starts the music, `EXT 1` stops it, and
  `EXT 3,N` plays instrument `N` as an effect. A Tier 0 song plays while
  your BASIC program runs; a 3ch_adsr song plays until a key is pressed.
- **From assembly:** `INCMUS "tune.mus"` brings the song in, and the players
  are built into the assembler:

  ```asm
          INCLUDE "tvcmus0.inc"   ; the Tier 0 player
  START:  LD HL,TUNE
          CALL MUS0_START         ; plays on the 50 Hz interrupt
          ...
          LD HL,TUNE_I_BANG
          CALL MUS0_SFX           ; an effect over the music
          ...
          CALL MUS0_STOP
          INCMUS "tune.mus"
  ```

  The [Assembler Reference](assembler.md#files-include-incbin-and-import)
  shows the 3ch_adsr version.

The 3ch_adsr player is Béla Szalontai's work (Fast & Force), under the MIT
License: a program you share that plays 3ch_adsr music should credit him, as
the notice in [tvc3ch_adsr.inc](../coding/lib/tvc3ch_adsr.inc) asks. Music
converted from MML or MIDI files made by other people remains their work;
check its terms before you share a program with it.

## Graphics

A `.gfx` file holds sprites for one video mode: 2, 4 or 16 colours. It opens
in the image editor; an empty file offers a new 2-, 4- or 16-colour image with
one 16x16 sprite, or **From the TVC screen**.

![The image editor with the 16x16 SHIP sprite in 4 colours](images/image-editor.png)

- **Sprites:** the selector at the top picks a sprite; **+** adds one, **−**
  deletes it, and the fields rename it and set its width and height. Widths
  go in steps of whole bytes: 8 pixels in 2-colour mode, 4 in 4-colour mode,
  2 in 16-colour mode.
- **Mode:** changing it rounds widths up to whole bytes and limits pixels to
  the colours the new mode has.
- **Tools:** Pen (P), Line (L), Rect (R), Fill (F), Pick (I) and Select (S).
  The left button draws with the chosen colour, the right button with colour
  0. A grid marks every pixel, with a stronger line at each byte.
- **Colours:** click a swatch to draw with it. In 2- and 4-colour modes
  right-click a swatch to choose which of the TVC's 16 colours it shows.
- **Zoom:** `Ctrl` and the mouse wheel.
- **Undo** and **Redo**: `Ctrl+Z` and `Ctrl+Shift+Z`.

Pixels are drawn as wide as the TVC shows them: twice as wide as high in
16-colour mode, square in 4-colour mode, half as wide in 2-colour mode.

**Select** drags a box. Drag inside it to move the pixels; arrows nudge it by
a pixel (with Shift by a byte, or 8 rows). Delete clears it, Escape or a
click outside drops it, and `Ctrl+A` selects the whole sprite. Copy, Cut and
Paste use the clipboard, as `.gfx` text, so you can paste rows from the text
view or another editor too. **Crop** cuts the sprite down to the selection,
and **New sprite** makes a new sprite from it.

**Grab screen** adds what the TVC shows on the Screen as a new sprite,
`SCREEN`, in the screen's mode and palette: draw something in BASIC, grab it,
and edit it here.

The **Text** button shows the file as text:

```text
; ship.gfx
mode 4                      ; 2, 4 or 16 colours
palette SHIP_PAL 0 12 10 9  ; optional: a named palette of colour numbers
sprite SHIP 8x2             ; name and size in pixels
..1111..
.322221.
```

Each pixel is `.` (colour 0) or one hex digit. In assembly,
`INCGFX "ship.gfx"` emits each sprite as the bytes the video hardware reads,
with `SHIP_W`, `SHIP_H` (pixels) and `SHIP_BW` (bytes per row), so a program
can copy it to the screen. A named palette becomes the four values for the
palette ports. The editor writes the text again on every change, so comments
are not kept.

## Keyboard shortcuts

On macOS use Cmd in place of Ctrl, except for the view keys at the top,
which use Ctrl everywhere.

| Key | Where | Action |
| --- | --- | --- |
| `Ctrl+1` … `Ctrl+4` (browser: `Ctrl+Shift+1` … `4`) | anywhere | Play view, debugger, IDE, file manager |
| ``Ctrl+` `` | anywhere | Developer view on or off (in a browser it may switch tabs) |
| `Ctrl+S` | editor | save |
| `Ctrl+R` (browser: `Ctrl+Enter`) | editor | Run |
| `Ctrl+Shift+R` | editor | Run without reset |
| `Ctrl+B` | editor | Build |
| `Ctrl+F`, F3, Shift+F3 | editor | find, next, previous |
| `Ctrl+G` | editor | go to line |
| `Ctrl+/` | editor | comment or uncomment lines |
| Escape | Screen | give the keyboard back |
| Space | music and sound editors | play and stop |
| `Ctrl+Z`, `Ctrl+Shift+Z` | image, sound and music editors | undo, redo |
| F3, F5, F6, F7, F8, Tab | file manager | view, copy, move, folder, delete, switch panel |
