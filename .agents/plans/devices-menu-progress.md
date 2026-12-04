# Devices Menu: Progress

Plan: [devices-menu.md](devices-menu.md).

All six steps are implemented (2026-12-05), not yet committed.

- **Read side:** [devices.rs](../../src/emulator/devices.rs) (`Device`,
  `ActiveDevice`, ids `tape`/`ex<n>`), `Tvc::device_selectors` and
  `set_device_selector`, `Emu::active_device`, `devices`,
  `set_active_device`. BASIC 1.2 and 2.2 share `0B05H`/`0B0DH`.
- **UI:** [devices_menu.rs](../../src/ui/devices_menu.rs) holds the Devices
  menu, the status-bar section and the moved tape, disk and host drive code.
- **Write side:** Active device radio items; TCP `devices` and `set_device`.
- **Boot default:** `Emu::default_device`, applied after cold and warm resets
  at the first keyboard wait, with no time limit. The host file
  card always claims the device at init now; `host_file_default` migrates
  (`true` → `auto`, `false` → the highest other card or tape).
- **Tests:** `devices_tests.rs`; `active_device_follows_card_init_and_pokes`,
  `save_goes_to_the_chosen_device`, `boot_default_device_is_set_after_each_reset`
  in `emu_tests.rs`; `tcp_debugger_reports_and_sets_the_load_save_device`;
  `host_file_default_migrates_to_default_device`.

## Findings

- A cold boot with fast boot off stops on the VIDEOTON splash screen until a
  key is pressed, so it never reaches the keyboard wait on its own. A time
  limit on the boot default would lose it for a user who leaves the splash
  up, so there is none. The boot default test uses warm resets for fast boot
  off.
