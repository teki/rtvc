# Device Panel and Machine Settings Dialog: Progress

Plan: [device-panel.md](device-panel.md).

## Status

- Step 1 (emulator fixes): done, not tried by hand in the window or a browser.
- Step 2 (Machine settings dialog, short Machine menu): done, tried in the full
  web build; the native window was not tried by hand.
- Step 3 (device panel): done, tried in the full web build at desktop and phone
  size; the native window was not tried by hand.
- Step 4 (host folder, narrow layout, unsaved media): done, tried in the full web
  build; the native window was not tried by hand.
- Step 5 (status bar): done, tried in the full web build; the native window was
  not tried by hand.
- Step 6 (docs): done with each step.

## Done in Step 1

- `Emu::eject_disk` empties the drive (`FD1793::eject`); a transfer under way
  ends with "not ready".
- Inject leaves its tape in the deck and drops the `(Injected)` suffix.
  `inject_tape` reads the file from the deck, so it also works for recorded and
  dropped tapes. `reboot_and_inject_tape` is new.
- `run_program` (IDE Run) injects to memory only.
- `Emu::reload` carries disks and tape in memory. `disk_units_in` decides the
  drives; `disks_without_drive` and `check_unsaved_disks` are for the dialog.
- At startup the saved tape is inserted instead of injected before the boot,
  which cleared it anyway.

## Done in Step 2

- `src/ui/machine_dialog.rs`: `MachineDraft` is the draft and draws itself;
  `EmuApp::draw_machine_dialog` works out the lost disks and applies the draft.
  The tests click through the dialog headless.
- The warning keeps one line even when empty, so the rows do not move.
- `default_device` is set before `Emu::reload`, which arms it for the boot.
  Changing only the default boots nothing and leaves the active device alone.
- `Emu::unsaved_disks` writes `.dsk` files back and returns what is still
  unsaved. It replaced `check_unsaved_disks_on_switch`.
- The Machine menu has Pause, Reset, Fast boot, Machine settings, Use current
  machine for project and Video. The machine in the status bar opens the dialog.
- The root folder chooser (native) and Upload/Download (web) moved to the host
  folder entry of the Devices menu.

## Done in Step 3

- `src/ui/device_panel.rs` replaces `devices_menu.rs`. Free functions draw from
  `&Emu` and return one `Action`; `apply_device_action` carries it out. The tests
  click through them headless.
- One popup id per button: with one id, the click that moves the panel from one
  button to the other counts as a click outside and closes it.
- `DevicePanel::order` freezes the order of the recent files while the panel is
  open. Built-in files are left out of Recent.
- `Emu::built_in_path` (native) and `built_in_file` (web) replace the use of
  `selected_prog`, which the panel no longer touches.
- The unsaved-disk question is drawn after the panel, which ignores clicks and
  Escape while it is up.
- In the Developer view a click in the panel releases the keyboard, as any click
  outside the Screen pane does.

## Done in Step 4

- `src/ui/unsaved_media.rs`: `EmuApp::replace_media` takes the media a step
  drops and the step as a closure, and asks first when needed. A dialog instead
  of the planned strip, since a step can come from outside the panel.
- A listed file is looked up before the question: saving adds a recent file,
  which moves the indexes.
- `Emu::tape_unsaved` also covers a recording under way. Inserting a tape
  releases REC; before, the rest of the recording went onto the new tape.
- `Save as...` makes the saved file the inserted tape (native), as for disks.
- Going back in Frame History took the tape out and cleared the disks' dirty
  flags. Now the media stay as they are.
- The IDE's Run still refuses a machine change that would lose an unsaved disk.

## Done in Step 5

- `Emu::tape_running`: the tape is loading, or the TVC's motor runs with REC
  down. `TapeShown` holds the tape in the bar for a second after that.
- The tape LED follows the motor, no longer PLAY, which stays down.
- The bar listed the disks of every VT-DOS card behind the active one; now only
  its own, with A: and B:. `Emu::disk_unit_label` is gone.

## Notes

- Quitting, or leaving the web page, does not ask about unsaved media; that is
  fine as it is (user's decision).
- On the web a new disk is listed under Recent as the blank disk it was.
- Changing to a machine without VT-DOS ejects saved disks too; before, their
  names were kept and they came back with the card.

## Next

Try the native window by hand: the panel's outside click and Escape, the file
dialogs (Open, Save as, Extract, Save in the unsaved-media question) and the
Machine settings dialog. Then remove this plan and its TODO entry.
