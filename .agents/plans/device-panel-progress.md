# Device Panel and Machine Settings Dialog: Progress

Plan: [device-panel.md](device-panel.md).

## Status

- Step 1 (emulator fixes): done, not tried by hand in the window or a browser.
- Step 2 (Machine settings dialog, short Machine menu): done, tried in the full
  web build; the native window was not tried by hand.
- Steps 3-6: not started.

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

## Interim UI, to be replaced

- The Devices menu has **Reboot + inject**. Eject asks about an unsaved disk in
  a modal (`draw_disk_eject_prompt`), which the panel can keep instead of a
  strip.
- Run refuses a change that would lose an unsaved disk.
- The Devices menu still has its own default-device items, beside the dialog's
  Device after reset.

## Notes

- Replacing an unsaved disk or tape still does not ask (step 4).
- Changing to a machine without VT-DOS ejects saved disks too; before, their
  names were kept and they came back with the card.

## Next

Step 3: the device panel.
