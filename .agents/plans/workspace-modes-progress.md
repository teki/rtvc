# Play and Developer Views, Projects: Progress

Plan: [workspace-modes.md](workspace-modes.md).

Steps 1-5, 7 and 8 are implemented (2026-12-05), not yet committed. Step 6
(the LOAD/SAVE device) is the [Devices menu](devices-menu-progress.md).

- **One IDE pane:** `WorkspaceTab::Ide`; `workspace::merge_ide_panes` turns
  old `Ide(A)`/`Ide(B)` tabs into one. View > Developer view, Panes, and
  Layout > Debug/IDE.
- **Projects:** [project.rs](../../src/ui/project.rs) (`Project::open`,
  `make`, `create`, `set_entry`, `set_machine`, `find_projects`,
  `plain_folders`); `project.toml` is edited line by line. The IDE's
  Project menu, New project row, Open file, `...` > Set as entry file.
  Settings `project`, `project_file` (`ide_a_file` read),
  `run_full_screen`.
- **Build and Run:** the entry is built; `Emu::cold_boot_to_prompt` resets in
  place with `COLD_FLAG` when the machine is unchanged, so media stay.
  `run = "load"` is `Emu::run_program_from_host_folder`. Run full screen and
  Always run full screen. Build errors open their file. Program labels
  (`BuildOutput::labels`, `Emu::set_program_labels`) in the disassembly and
  breakpoints.
- **Host folder:** `Emu::host_folder`/`set_host_folder`; the card has one
  store, `strip_drive` drops `A:`/`B:`; card snapshot version 3. `drive_a`
  migrates to `project` or `host_file_dir`.
- **Extras:** Machine > Use current machine for project; `...` > Boot this
  disk (`Emu::boot_disk`); hex view for binaries with a BASIC listing toggle.
- **Docs:** info/rtvc.md, both READMEs, CHANGES.md, the development skill.

## Findings

- The typed `RUN` after `LOAD "<STEM>"` waits for the load: the typer only
  feeds keys when the ROM reads the keyboard, and the load does not.
- Boot this disk follows the Fast boot setting; with it off the machine stops
  on the splash screen until a key is pressed, as any cold boot.

## Checked

- Web full build: View > Layout > IDE, New project (ASM), Run prints the
  starter's line; the status bar shows `ex1: Host folder: hello`. The Run
  menu's arrow is `⏷`: `▾` is not in egui's default fonts.

## Not done

- Recent projects, and Open in File Manager for a `.dsk` (plan: optional).
