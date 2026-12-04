# Devices Menu and Active Device

Backlog entry: [TODO.md](../../TODO.md), Developer Workspace, "Devices menu".

This plan reworks the Tape and Disk menus and the status bar around the
TVC's **active device**: the device that BASIC `LOAD`, `SAVE`, `OPEN` and
`VERIFY` use. It takes over the LOAD/SAVE device selector from the
[Play and Developer Views plan](workspace-modes.md#loadsave-device-selector),
which left the selector's place in the menus and the status bar to this plan.

## Problems

- The status bar always shows `Tape: …` and `Disk: …`, whichever device BASIC
  actually uses. After a VT-DOS boot the tape label is still there, although
  `LOAD` goes to the disk.
- The active device changes without the user: VT-DOS and the host file card
  install themselves during boot, and a program or a `POKE` can change it
  again. Nothing in the UI shows this.
- Tape and Disk are two menus, and the Disk menu mixes VT-DOS drives with the
  host file card's folders.
- Choosing the device needs `POKE 2821,n : POKE 2829,n`.

## Background

The full analysis is in
[workspace-modes.md](workspace-modes.md#background-how-tvc-basic-sees-files).
In short:

- BASIC's file statements call class 5 (cassette) through `RST 30H`.
  `RST30_DECODE` reads the selector byte at `0B05H` for input and `0B0DH` for
  output. `05H` means the built-in cassette; `80H|slot` sends every function
  to the card in that slot.
- The ROM's defaults (`IN_TABLE`/`OUT_TABLE`, copied to `0B00H-0B0FH` by the
  extension ROM init) set both to `05H`. VT-DOS and the host file card each
  write `80H|slot` to both bytes when they initialize. Cards initialize in
  slot order, so the highest fitted card wins.
- A selector naming an empty slot is reset to its default by the ROM.
- The selectors are ordinary U0 RAM, so snapshots already carry them.

Step 1 confirms that BASIC 2.2 uses the same addresses.

## Decisions

### What a device is

The devices of a TVC are:

- **Tape**: always present.
- **One entry per fitted expansion card that can be the active device**,
  labelled as in the Expansion menu: `ex1: VT-DOS`, `ex2: Host folder`. A
  machine has at most one floppy controller, which can have several drives,
  so "several disks" means several drives of one VT-DOS entry. A cartridge is
  not a device: the VT-DOS cartridge drives the HBF card's slot.

The Zx82 and CPC have only Tape, still under Devices.

### Reading the active device

- `Tvc::device_selectors() -> (u8, u8)` reads `0B05H` and `0B0DH` straight
  from U0, whatever the page map is.
- `Emu::active_device() -> ActiveDevice`:
  - `Tape`;
  - `Card { slot }`;
  - `Mixed { input, output }` when the two bytes differ;
  - `Unknown` when a byte is neither `05H` nor `80H|slot` with a card in that
    slot, such as before the OS has initialized during boot.
- The UI calls it each repaint. Two RAM reads cost nothing, and a change by
  boot, a program or a `POKE` shows at once, so no notification is needed.

### Changing the active device

- `Tvc::set_device_selector(value)` writes the value to both bytes, `05H` for
  Tape or `80H|slot` for a card. It is a plain RAM write, like the `POKE`.
- It is offered only when `active_device()` is not `Unknown`, so the OS has
  set up its table. While the machine runs, the write lands between frames;
  a file already open on the old device stays open there, as it would after
  the `POKE`.
- **Separate input and output:** the menu sets both. `Mixed` is shown
  truthfully, and choosing any device fixes it. Separate choices are a later
  step if wanted.
- **Across reset:** card init rewrites the selectors on every reset, so the
  choice is lost unless it is kept. See [Boot default](#boot-default).

### Devices menu

Tape and Disk merge into one **Devices** menu. Each device is a submenu. Its
first item is **Active device** (a check mark, enabled as above), then the
media items of today's menus:

```
Devices
  ● Tape: game.cas          >   ✓ Active device
                                ---
                                Open Tape File...
                                Recent Tapes ▸ ...
                                Built-in tapes ...
                                ---
                                Play / Stop
                                Inject
  ○ ex1: VT-DOS  A: x.dsk   >   ✓ Active device
                                ---
                                Drive A ▸ (as today: Open, New, Save, Eject, Recent)
                                Drive B ▸ ...
                                Built-in Disks ...
                                Insert
  ○ ex2: Host folder        >   ✓ Active device
                                ---
                                A: games/x ▸ (as today)
                                B: B ▸ ...
```

- The submenu titles carry a mark for the active device and a short summary
  of what is inserted, so the menu answers "what is where" without opening
  anything.
- **Tape:** the TVC tape items of today's Tape menu, unchanged: Open, recent
  tapes (native and web), built-in tapes, Play/Stop, and **Inject** as an
  extra item. When the [TZX tape plan](tvc-tzx-tape.md) lands, its block list
  and Save tape go here too.
- **Zx82 and CPC:** the menu is also Devices, holding only Tape with today's
  `draw_machine_tape_menu`, so the menu bar is the same on every machine.
- **VT-DOS:** the drive submenus and built-in disks of today's Disk menu,
  unchanged (`draw_disk_image_entries`).
- **Host folder:** today's host drive menus (`draw_host_drive_menus`). The
  [Play and Developer Views plan](workspace-modes.md) changes it to one
  project folder; this plan uses whatever that card offers when it lands.
- With no expansion card fitted, the menu holds Tape and a disabled
  "No disk or folder device (Machine › Expansion)" line.

### Status bar

The fixed Tape and Disk sections become one **Device** section:

- **Tape active:** the tape LED, `Tape: name 34%`, and the Warp checkbox, as
  today.
- **Card active:** `ex1: VT-DOS  A: x.dsk  B: y.dsk` or `ex2: Host folder
  A: games/x`.
- **Mixed:** `In: Tape  Out: ex1: VT-DOS`.
- **Unknown:** `Device: —`, which is normal during boot.
- **The tape is shown while it plays, even when it is not active.** Many
  games load their later parts with their own loader, which reads the
  cassette port directly. The tape LED, name, progress and Warp then appear
  after the active device, so a load never runs unseen.
- Clicking the section opens the same device list as the menu (an egui popup
  reusing the menu code), so the device can be changed from the status bar.
- Hover text names the selector bytes: `Selectors 0B05H/0B0DH = 81H/81H`.

### Boot default

Card init picks the device on every reset, so without a default a user who
wants Tape on a VT-DOS machine would have to choose it again after each
reset. With fast boot a reset is instant, so resets are frequent and
reselecting would be the slow part. The default is set in the UI, from the
Devices menu, not only in `rtvc.toml`.

- The machine settings in `rtvc.toml` gain `default_device`: `auto` (the
  card init decides, as on real hardware), `tape`, or `ex<n>`. It replaces
  `host_file_default`, migrated as `true → ex<host slot>`, `false → auto`.
- rtvc applies it once per reset, when the boot reaches the BASIC prompt.
  It uses the keyboard-wait watch that fast boot already has
  (`Tvc::watch_keyboard_wait`), which works with fast boot on or off. A
  cartridge that never reaches the prompt is left alone.
- This replaces the workspace plan's idea of passing the value through the
  host file card's port 8. No ROM change is needed, and it works without a
  host file card.
- Each device submenu has **Make default after reset** under Active device.
  It sets both the default and the active device at once. A **Default after
  reset** line at the top of the Devices menu shows the current default and
  offers **Card decides** to return to `auto`.
- The status-bar hover text names the default, so it is clear why a device
  came back after a reset.

## Module Layout

- **[tvc.rs](../../src/emulator/tvc.rs):** `device_selectors`,
  `set_device_selector`, through the existing U0 raw-bank access in
  [mmu.rs](../../src/emulator/mmu.rs).
- **[emu.rs](../../src/emulator/emu.rs):** `ActiveDevice`,
  `active_device()`, `set_active_device(ActiveDevice)`, `default_device`, and
  applying the default at the prompt after reset.
- **`src/ui/devices.rs`** (new): the Devices menu and the status-bar section,
  moved out of [ui.rs](../../src/ui/ui.rs) (`draw_tape_menu`,
  `draw_recent_tapes`, `draw_machine_tape_menu`, `draw_disk_menu`,
  `draw_disk_image_entries`, `draw_host_drive_menus`). `ui.rs` keeps only the
  calls.
- **[app_state.rs](../../src/ui/app_state.rs):** `default_device` and the
  `host_file_default` migration.
- **TCP debugger:** a `devices` command that reports the selector bytes,
  `active_device` and the device list, and a `set_device` command, so tests
  and scripts can use them without `POKE`.

## Implementation Order

1. **Read side.** `device_selectors`, `ActiveDevice`, `active_device()`, unit
   tests on BASIC 1.2 and 2.2 machines with and without cards. Confirm the
   2.2 selector addresses in the ROM.
2. **Status bar.** The Device section, with the tape shown while playing.
3. **Devices menu.** Move the menu code to `devices.rs`, merge Tape and Disk,
   add submenu summaries. No behavior change yet beyond the layout.
4. **Write side.** Active device items and the status-bar popup;
   `set_device_selector`; the `devices` and `set_device` TCP commands.
5. **Boot default.** `default_device` in settings with migration, applied at
   the prompt.
6. **Docs.** [info/rtvc.md](../../info/rtvc.md) (UI, settings, debugger
   protocol), [README.md](../../README.md) and
   [README.en.md](../../README.en.md), [CHANGES.md](../../CHANGES.md), the
   development skill for the TCP commands, and the workspace plan's selector
   section marked as moved here.

## Validation

- **Unit:** `active_device()` for:
  - a plain machine, which gives Tape after boot and Unknown before;
  - VT-DOS in ex1, which gives Card 1;
  - VT-DOS in ex1 and the host file card in ex2, which gives Card 2;
  - `POKE 2821,5`, which gives Mixed;
  - a selector naming an empty slot, which gives Unknown.
- **Emulator tests:**
  - With VT-DOS in ex1 and the host file card in ex2, each device choice makes
    `SAVE "X"` reach that device: a CAS file in the folder, a file on the
    disk image, or `OUT (50H)` toggles for the tape.
  - The boot default survives reset with fast boot on and off.
  - `auto` leaves card init alone.
- **Migration:** `host_file_default = true/false` maps to `ex<n>`/`auto`.
- **Manual, native and web:**
  - Boot a VT-DOS machine and watch the status bar go from `—` to Tape to
    `ex1: VT-DOS`.
  - Switch to Tape from the status bar, `SAVE`, and switch back.
  - Play a tape while VT-DOS is active.

## Open Questions

None. Answered 2026-12-05:

- The Zx82 and CPC also use Devices › Tape, so the menus do not change
  between machines.
- Keep "Make default after reset" (step 5): with fast boot, resets are
  frequent and reselecting the device each time would be tedious. The default
  is chosen in the Devices menu.
