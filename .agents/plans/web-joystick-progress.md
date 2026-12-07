# Web Joystick Progress

Plan: [web-joystick.md](web-joystick.md).

## Status (2026-12-06)

Implemented in both web bundles. Touch controls work on an iPhone 15 Pro Max
in Safari (plain http over the LAN); gamepads and Android not yet tried.

- Rust: `Key::set_joystick`, `joystick_frame`, `release_joysticks` in
  [key.rs](../../src/emulator/key.rs); `Tvc`, `Machine`, `Emu` and
  `WasmTvc.setJoystick` forward it; the full web UI handles `joy` events and
  calls `rtvcSetJoystickAvailable` ([ui.rs](../../src/ui/ui.rs)).
- JS: [xtask/src/soft-joystick.js](../../xtask/src/soft-joystick.js), embedded
  with `include_str!` and written into both bundles beside
  `soft-keyboard.js`.

## Validation run

- `cargo test --lib joystick` (matrix masking, tap hold, arrow-key overlap).
- xtask `web_bundles_share_soft_keyboard_and_player_paces_frames`.
- `cargo check` for `wasm,web-vid-simple` and `wasm-full`.
- `dpadMask` and `gamepadMask` checked under Node.
- Full web in the browser pane with mobile emulation: overlay drawn above the
  status bar, Fire left the boot logo, D-pad taps moved the BASIC cursor one
  step each at 5 emulated FPS, stubbed gamepads gave row 8 mask 72 and row 9
  mask 48 and released on disconnect, overlay hidden in the Developer view.
- Light player: overlay drawn; a Fire tap called `setJoystick(0, 8)` then
  `(0, 0)`.
- iPhone Safari on http: the controls stayed hidden until gamepad access was
  wrapped in try/catch and the overlay drawn before it (`connectedPads`).
  The pad path itself needs https there.
- iPhone speed is unrelated to the joystick: 33 ms per TVC frame (25-30 FPS)
  in both builds and already in v0.8.7. The JIT check page ran about 16x
  slower than Mac Safari 27 on a warm phone; recheck it cool and charged.

## Next

- Gamepad check over https (GitHub Pages), and Android Chrome.
- In landscape the D-pad overlaps the picture by a few pixels on 19.5:9
  phones; shrink it if that bothers.
- Configurable TVC key buttons per game (TODO.md).
