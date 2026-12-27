# Device Panel and Machine Settings Dialog

Status: design agreed; see the [progress record](device-panel-progress.md).

Replaces the Devices menu, the status bar's device menu and the machine rows
of the Machine menu with two things:

- a **device panel** for what can change while the machine runs, which stays
  open between clicks;
- a **Machine settings** dialog for what needs a reboot, applied once with
  **Save and reboot**.

Problems it solves: a tape cannot be picked and then injected or made active
without reopening the menu; the status bar shows the disk and the tape
together although one is active; each machine change reboots by itself.

## What Goes Where

| Action | Place |
|--------|-------|
| Active `LOAD`/`SAVE` device | Panel |
| Insert, eject, create, save media; tape transport; Inject | Panel |
| Host folder: open project, root folder, web upload and download | Panel |
| System, preset, memory, system ROM, cartridge, ex0-ex3 | Dialog |
| Default device after reset | Dialog (a boot setting; needs no reboot) |
| Pause/Run, Reset, Fast boot, Video, Use current machine for project | Machine menu |

## Device Panel

```text
+------------------------+------------------------------------------------+
| LOAD/SAVE device       | celeste.cas                     [Open file...] |
|                        | [Inject] [Reboot + inject] [Stop] [Rewind]     |
| (o) Tape               | [Record] [Save as...] [Eject]                  |
|     celeste.cas        |------------------------------------------------|
|                        | Files on this tape                             |
| ( ) ex0: VT-DOS        |   1. CELESTE, program, 1,234 bytes   [Extract] |
|     A: lasersqd.dsk    |------------------------------------------------|
|     default after reset| Recent                                         |
|                        | v celeste.cas                                  |
|                        |   turrican3.cas         [Insert + use][Inject] |
|                        | Built-in                                       |
|                        |   TVBALL                [Insert + use][Inject] |
+------------------------+------------------------------------------------+
```

### Opening and closing

- The status bar's device button and **Devices** in the menu bar open the same
  panel, above or below the button. Clicking the button again, clicking outside
  the panel or Escape closes it. Nothing inside the panel closes it.
- It opens on the active device, or on Tape while that is unknown or mixed.
- The machine keeps running and host keys still reach the TVC, so `LOAD` can be
  typed with the panel open. The panel has no text fields. The Escape that
  closes it is not sent to the TVC.
- The media list scrolls; the header and buttons do not. Below about 520
  points of width the device list goes above the media instead of beside it.

### Device list (left)

- The active device is marked **in use**; **Use** makes another one active and
  shows its media (at
  first a radio button, whose dot did not explain itself). The name only shows its media, so a
  disk can be changed while `LOAD` stays on the tape.
- While the selectors are unknown (booting) the **Use** buttons and **Insert +
  use** are disabled with "Available once the system has booted".
- When input and output differ, none is **in use** and the two devices are
  tagged `in` and `out`. **Use** sets both.
- The device set in the dialog is tagged `default after reset`.
- Zx82 and CPC have only the tape, so there the list is left out.

### Tape

- Clicking a row inserts the tape and changes nothing else. Clicking the
  inserted tape does nothing.
- **Insert + use** inserts it and makes Tape active.
- **Inject** writes the tape's program into memory, for a machine the user has
  prepared. On a row it also inserts that tape, so it is the selected one
  afterwards. The active device does not change: who injects goes on
  injecting.
- **Reboot + inject**, for a machine that was not prepared: a cold boot run at
  once to the BASIC prompt, whatever the Fast boot setting, then Inject. Disks,
  tape and host folder stay. Neither types `RUN`.
- The check mark comes from the inserted tape's path, not `selected_prog`,
  which keeps marking the last built-in choice.
- **Files on this tape** replaces the *Wind to* and *Extract file* submenus:
  clicking a file winds to it. On Zx82 and CPC it lists blocks, without
  Extract. It is folded when there is a single file. No submenus means no
  popup inside the panel to confuse the outside-click test.

### VT-DOS card

- **A:** and **B:** buttons choose the drive that the list and buttons act on.
  It is remembered per card, and starts at A:.
- Buttons: New 360K, New 720K, Save..., Eject. Rows: insert, and **Insert +
  use**. Built-in disks go into the chosen drive too, not always A:, and the
  separate **Insert** item goes away.

### Host folder

The folder served, the projects to open as rows, **Choose root folder...**
(native), and upload and download (web).

### Unsaved media

A disk is unsaved when it is dirty and will not be auto-saved: a new disk, one
from a ZIP, or any disk on the web. A tape is unsaved after a recording that
**Save as...** has not stored. Ejecting or replacing unsaved media opens a
dialog, as the step may come from outside the panel (a dropped file, a snapshot):
*"new disk has unsaved changes"* with **Save...**, **Discard** and **Cancel**. Other media are replaced without asking.
On native, a `.dsk` file is written back within a frame of each change, so it
is never unsaved unless the write fails. A tape recording is not written to a
file until **Save as...**.

## Status Bar

- One button: the active device and its media, with its LED. Tape adds its
  progress, `REC` and Warp.
- An inactive device is shown only while its motor runs: disks as today, and
  the tape while the motor is on and the tape is playing or recording. It is
  held for one second after that so gaps between blocks do not make the bar
  jump. `is_playing()` cannot decide this, since PLAY stays down.
- Mixed (`In: ... Out: ...`) and unknown (`Device: -`) stay as they are.
- The **Machine:** label becomes a button that opens the dialog.

## Machine Settings Dialog

```text
+-- Machine settings --------------------------------+
| Preset              [Custom              v]        |
| Memory              ( 64k )(*64k+*)                |
| System ROM          (*1.2*)( 2.2 )                 |
| Cartridge           [(none)              v]        |
| ex0  I/O 10h, CH1   [(none)              v] changed|
| ex1                 [Host files          v] changed|
| ex2                 [(none)              v]        |
| ex3                 [(none)              v]        |
|----------------------------------------------------|
| Device after reset  [Card decides        v]        |
|                                                    |
| ! lasersqd.dsk will be ejected: no VT-DOS card     |
|                      [Cancel] [Save and reboot]    |
+----------------------------------------------------+
```

- It edits a draft: a `MachineType`, the system and the default device. Nothing
  reaches the emulator until it is saved.
- Picking a preset fills in the rows; changing a row shows the matching preset
  or *Custom*.
- **System** is the first row under the condition the menu uses now (Developer
  view, or a Zx82 or CPC running). Choosing one of those hides the TVC rows.
- The button is **Save and reboot** when the system or machine differs, else
  **Save**. With nothing changed, Save just closes the dialog.
- Removing the card that is the default device sets it to *Card decides*.
- It is modal. The machine keeps running behind it, held keys are released and
  host keys do not reach the TVC. Escape is Cancel.

### Media across a reboot

- Disks and the tape are carried over as they are in memory, with their dirty
  flags. `Emu::reload` reopens files today, which loses unsaved changes (on the
  web, everything written since the disk was inserted).
- Disks stay with their slot. Those of a removed VT-DOS card move to a VT-DOS
  card that the same save adds, so moving the card keeps its disks. If there is
  none they are ejected, and the dialog says so beforehand. If one of those is
  unsaved, the dialog asks: save it, discard it, or go back. Disks that are
  carried over lose nothing, so they are not asked about. Today disks are numbered by card
  order, so removing the first of two cards hands its disks to the second.
- The tape is put back in and rewound, never injected again: a cold boot clears
  RAM.
- The IDE's Run refuses to change the machine when that would lose an unsaved
  disk. Its program goes to memory only; the user's tape stays in the deck.

## Existing Bugs Fixed on the Way

- `Emu::eject_disk` clears only the name: the FD1793 keeps the image and the
  TVC can still read it. It needs an eject through `HBF` and `FD1793`.
- Injecting leaves the old tape in the deck under the new name.
- The built-in lists highlight the last choice, not what is inserted.
- Unsaved disk changes are lost when the machine changes.

## Code

- `src/ui/device_panel.rs` replaces `devices_menu.rs`: panel, status section
  and LEDs. Its state is the shown device, the drive per slot, and a pending
  unsaved-media question.
- `src/ui/machine_dialog.rs`: the draft and the dialog. Comparing, preset
  matching, the default-device rule and the list of ejected disks are plain
  functions without egui, so they can be tested.
- Panel: `egui::Popup::from_toggle_button_response` with
  `PopupCloseBehavior::CloseOnClickOutside` (egui 0.33). Dialog: `egui::Modal`,
  as the quit prompt does. `machine_keys_enabled` also checks the dialog, and
  `joystick_available` checks both.
- One `DeviceAction` enum is collected while drawing and applied afterwards, so
  insert, Insert + use and Inject share one path for errors, the unsaved check
  and `save_app_state`.
- `Emu`: real disk eject, `reboot_and_inject`, a `reload` that carries media in
  memory by slot, and `disks_without_drive` for the dialog's warning (step 1);
  a tape-changed flag and the motor state for the status bar (later steps).
- `rtvc.toml` does not change.

## Order of Work

Each step leaves a working program.

1. `Emu` fixes: eject, inject, media carried across `reload`; with tests.
2. Machine dialog; reduce the Machine menu.
3. Device panel with tape and disks; confirm outside-click and Escape on
   native and web.
4. Host folder, unsaved-media strip, narrow layout.
5. Status bar: one device, tape by motor, Machine button.
6. Docs: `info/rtvc.md`, `info/ide.md`, `README.md`, `README.en.md`, their
   `info.hu/` versions, and a line in `CHANGES.md`.

## Validation

- Tests: an ejected drive reads not ready; Inject leaves the same tape in the
  deck; unsaved disk bytes survive a machine change; disks when a card is
  removed, moved, or one of two; preset matching; default device removed; Save
  against Save and reboot.
- By hand, native and web: pick a tape then Inject; pick a tape then activate
  it; change a disk with the tape active; a game with its own loader shows the
  tape while loading; three machine changes make one reboot; the panel on a
  portrait phone.
