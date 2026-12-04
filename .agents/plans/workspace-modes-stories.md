# Workspace Modes: User Stories

Companion to [workspace-modes.md](workspace-modes.md). These stories describe
how development in rtvc should feel; the plan's decisions are built on them
and name the stories they serve.

Status: **agreed** and folded into the plan, 2026-12-04.

## Words used

- **Play view**: the emulator alone, the TVC screen filling the window.
- **Developer view**: the dock workspace. The IDE, debugger panes, IO Log and
  Screen are all panes in it; any of them can be closed or ignored.
- **Project**: a folder under the rtvc root with a `project.toml` in it.
- **Entry file**: the source file that Build and Run start from. Other
  sources are pulled in by it (`INCLUDE`, `INCGFX`, ...).

## Stories

### 1. Start working on a project

> I open rtvc and get the emulator. I press ``Ctrl+` `` to go to the
> developer view because I want to work on my game.

- rtvc starts in the Play view with the machine from the last session.
- ``Ctrl+` `` switches to the Developer view. The machine keeps running; the
  Screen pane shows it.
- The IDE pane opens the project that was open last time, with the file that
  was open in it.
- If no project was ever opened, the IDE pane shows **New project** and
  **Open project** buttons in its middle instead of an editor.

### 2. Create a project

> I have no project yet. I click **New project**, give it a name, and start
> writing code.

- New project asks for a name and a starter, ASM or BASIC, and creates
  `<root>/<name>/` with a `project.toml` and `main.asm` or `main.bas` (a few
  lines that print something), set as the entry file.
- The new project opens in the IDE pane with the starter in the editor.
- Open project lists the root's folders that contain a `project.toml`;
  a recent-projects list sits in the same menu.

### 3. Pick a file and edit it

> I pick a file from the project and work on it. A text file opens in the
> text editor, a `.gfx` file in the image editor.

- The file selector lists the project folder (and its subfolders).
- The editor follows the file type: `.asm`, `.inc`, `.bas`, `.c80`, `.toml`
  and other text in the text editor; `.gfx` in the image editor; `.cas`,
  `.dsk` and any other binary in a read-only hex view (story 12).
- Unsaved files are marked and kept in memory while switching; Build and Run
  save everything first.

### 4. Build and fix errors

> I click **Build**. If there is an error I click it, land on the line, fix
> it and build again.

- Build assembles the **entry file**, never the file open in the editor,
  and writes `<entry stem>.cas` (and the symbol file) into the project
  folder.
- Errors show under the editor as `file:line: message`. Clicking one opens
  that file, which may be an included one, not the entry, and puts the
  cursor on the line.
- Success says what was written and its size.

### 5. Run

> I click **Run** and expect my program loaded into the emulator and running,
> right there in the developer view.

- Run = Build, then load the CAS into the machine and start it.
- Default load method is **inject**: reset to a clean machine at the BASIC
  prompt, write the program into RAM, type `RUN`. Nothing is read from tape,
  disk or folder, so it is instant.
- The program runs in the Screen pane of the developer view; the Screen
  takes the keyboard. Escape (or clicking the editor) gives the keyboard
  back to the editor.
- If the build fails, nothing in the machine changes.
- **Run full screen** does the same and switches to the Play view; an
  "Always run full screen" setting makes it the default.

### 6. Switch between the full emulator and the developer view

> While the program runs, I press ``Ctrl+` `` to see it full screen, play a
> bit, and press it again to go back to the code.

- ``Ctrl+` `` toggles Play view and Developer view at any time; the program
  keeps running across the switch.
- Back in the developer view, the editor has the same file and cursor.

### 7. Change the entry file

> I want to test only my sprite routine, so I make `spritetest.asm` the entry
> file for a while, then switch back to `main.asm`.

- The file selector (or the file's `...` menu) has **Set as entry file**; the
  entry file is marked in the list and shown on the Build/Run row.
- The choice is saved in `project.toml`.
- Build/Run always use the entry file, even while another file is open.

### 8. Load it through the system instead

> I want to check that my game loads the way a user would load it, with
> `LOAD` from the TVC.

- Build has already written `<stem>.cas` into the project folder.
- The host file card serves the open project's folder, so `LOAD "STEM"` at
  the BASIC prompt finds it (when the LOAD/SAVE device is the folder).
- A project setting, **Run loads via the system**, makes Run do this itself:
  reset, then type `LOAD "STEM"` + `RUN` instead of injecting. Slower, but it
  tests the real load path, including the program's own loader.

### 9. Debug the program

> My program crashes. I set a breakpoint and step through it.

- The debugger panes are in the same developer view and act on the same
  machine; the IDE pane can stay open beside them or be closed.
- After Build, the debugger's program symbols are that build's symbols, so
  labels show in the disassembly and breakpoints can be set by label. Run
  builds first, so the symbols always match the running program. ROM symbols
  stay as they are.
- (Later: breakpoints in the editor gutter, current line highlight.)

### 10. Debug a game that is not mine

> I load a game from tape in the play view, switch to the developer view and
> debug it. I never open the IDE.

- Nothing project-related appears unless the IDE pane is opened.
- Closing the IDE pane is remembered; the Debug layout preset has no IDE
  pane.

### 11. Test a disk version

> My game should also work from a VT-DOS disk.

- The project's machine (in `project.toml`) can include a VT-DOS card.
- The file manager creates a DSK and copies the built CAS into it.
- **Boot this disk** in a `.dsk` file's `...` menu inserts it into VT-DOS
  drive 0 and resets.

### 12. Look at any file

> I want to check a file that is not part of my project, or see what is
> inside a binary.

- **Open file...** in the IDE pane opens any file under the rtvc root, inside
  the project or not. Text and `.gfx` files can be edited and saved; the open
  project stays open.
- Files that are neither text nor `.gfx` (`.cas`, `.dsk`, `.bin`, ROMs, ...)
  open in a read-only **hex view**: each line is the offset, 8 or 16 bytes in
  hex (16 when the pane is wide enough), and the same bytes as ASCII, with
  `.` for unprintable bytes.
- A loose file is edited or viewed only; Build and Run always use the
  project's entry file and are disabled with no project open.

## Project file

A sketch, to settle during implementation:

```toml
# project.toml
name = "Laser Squad"
entry = "main.asm"              # Build and Run start here
machine = "64kplus,tvc12,ex1:hostfile"   # the machine Run resets to
run = "inject"                  # or "load": LOAD "<stem>" + RUN through the system
```

- `machine` makes Run predictable per project and replaces both the fixed dev
  boot machine and "the current configuration" from the plan: Run resets the
  machine to this configuration and boots it to the prompt in about 25 ms
  (boot warp, in the plan). Default: `DEV_BOOT_MACHINE`.
- Output names follow the entry file: `main.asm` → `main.cas`, `main.toml`.
  `project.toml` is reserved, so an entry file named `project.asm` is
  refused (its symbol file would overwrite the project file).

## Resolved questions

Answered 2026-12-04:

- The entry file can be `.asm` or `.bas`. C80 comes later.
- The IDE can open loose files outside the project (story 12). Files that
  are neither text nor `.gfx` open in a hex view.
- Run has a "Run full screen" option (story 5).
- One project at a time. More IDE panes may come later, but several
  projects would make tracking the machine's state complicated, so that
  waits.
- New project offers an ASM or a BASIC starter.
- Build and Run always build and run the entry file, never the open file.
  The debugger's program symbols are those of the last build.
