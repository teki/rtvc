# Web Joystick: On-Screen Controls and Gamepads

Covers the first two items under "Web On Phones" in [TODO.md](../../TODO.md):
an on-screen joystick for touch screens and Gamepad API input, in both web
bundles (full egui web and the lightweight snapshot player).

## Hardware

TVC joysticks read through keyboard rows 8 and 9 (see
[tvc.md](../../info/tvc.md#keyboard)): column 1 up, 2 down, 3 fire,
4 accelerator, 5 right, 6 left, active low. Row 8 is shared with the
keyboard's built-in joystick, so most games read it; it is the default port.
The hardware book disagrees about which physical connector is on which row,
so the UI names ports by row, not by left/right.

## Design decisions

- **Joystick state lives beside the key matrix, not in the keymap.**
  `Key` keeps one column mask per port (`joy: [u8; 2]`, bits in TVC column
  positions) and `read_row` clears those bits from rows 8 and 9. Faking
  arrow-key and Tab host codes was rejected: it collides with real held keys
  and the release-all-on-blur path, and cannot reach row 9 or the
  accelerator.
- The mask is set whole (`set_joystick(port, mask)`), so JS sends only
  changes and there is no per-button press/release bookkeeping to leak.
- A new press stays down for at least `JOY_HOLD_FRAMES` (three) emulated
  frames, counted in `Key` at the end of each TVC frame. A wall-clock hold in
  JS was tried first and dropped: in a throttled tab the egui update can run
  a press and its release in one batch, so no frame sees the press.
- Focus loss releases the joysticks (same rule as keys). Machine reset does
  not: the next change from JS would otherwise be needed to re-press.
- Non-TVC machines (Zx82, Cpc) ignore joystick input for now.
- Bridges: full web adds a `{type: "joy", port, mask}` event to the existing
  `rtvcTakeKeyboardEvents` queue; the light player calls
  `WasmTvc.setJoystick(port, mask)`.

## JS module: `soft-joystick.js`

Shared by both bundles like `soft-keyboard.js` (source in
[xtask/src/main.rs](../../xtask/src/main.rs)). `installJoystick({ setJoystick })`
returns a controller with `setAvailable(bool)`.

- **Touch overlay**, only on `pointer: coarse`: D-pad bottom left (8
  directions from the touch angle, centre dead zone), Fire and Accel bottom
  right. Pointer events with capture, so D-pad and Fire hold together.
  Semi-transparent so it can sit over the picture in landscape.
- A toggle button beside the keyboard button shows or hides the overlay; the
  choice is kept in `localStorage`. The overlay hides while the soft
  keyboard is open.
- **Gamepads**: `navigator.getGamepads()` polled each animation frame.
  D-pad buttons 12-15 and the left stick (dead zone 0.5) for directions,
  button 0 Fire, button 1 Accel. Pad 0 drives row 8, pad 1 row 9; the touch
  overlay always drives row 8 and is ORed with pad 0.
- `?joy=9` in the URL moves the touch overlay and pad 0 to row 9.
- Full web: Rust calls `rtvcSetJoystickAvailable(bool)` each frame: true for a
  TVC in the Play view with no file manager open. The overlay hides when
  false; gamepads are ignored.

## Later

- A configurable row of TVC key buttons per game (`&keys=space,y,n`).
- Real iOS Safari and Android Chrome check with a Bluetooth pad.

## Validation

- `cargo test --lib key` for the matrix masking and focus release.
- `cargo check` of the lightweight and full WASM builds.
- Bundle both, open the full web build in the browser pane with mobile
  emulation, press the overlay, and check rows 8/9 through the TVC (BASIC
  `JOY` or a game); stub `navigator.getGamepads` for the pad path.
