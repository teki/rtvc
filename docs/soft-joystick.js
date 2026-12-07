// Joystick input for both web bundles: an on-screen D-pad with Fire and
// Accel buttons on touch screens, and Gamepad API pads. The TVC reads
// joysticks on keyboard rows 8 (port 0) and 9 (port 1); each port's state is
// a mask of pressed column bits, reported through setJoystick(port, mask)
// whenever it changes.
export const JOY_UP = 0x02;
export const JOY_DOWN = 0x04;
export const JOY_FIRE = 0x08;
export const JOY_ACCEL = 0x10;
export const JOY_RIGHT = 0x20;
export const JOY_LEFT = 0x40;

const STORAGE_KEY = "rtvc-touch-joystick";
// A touch nearer the D-pad centre than this share of its radius is neutral.
const DPAD_DEAD_ZONE = 0.25;
// Outside the dead zone a direction is held when the touch is within 67.5
// degrees of it, so the diagonals get 45-degree sectors like the axes.
const DPAD_AXIS_SHARE = Math.sin(Math.PI / 8);
const STICK_DEAD_ZONE = 0.5;

// The direction bits for a touch at (dx, dy) from the D-pad centre.
export function dpadMask(dx, dy, radius) {
  const distance = Math.hypot(dx, dy);
  if (distance < radius * DPAD_DEAD_ZONE) {
    return 0;
  }
  const share = distance * DPAD_AXIS_SHARE;
  let mask = 0;
  if (dx > share) mask |= JOY_RIGHT;
  if (dx < -share) mask |= JOY_LEFT;
  if (dy > share) mask |= JOY_DOWN;
  if (dy < -share) mask |= JOY_UP;
  return mask;
}

// The bits a standard-mapping gamepad holds: D-pad buttons 12-15 or the left
// stick, A/X fire, B/Y accelerator.
export function gamepadMask(pad) {
  const pressed = (index) => pad.buttons[index]?.pressed ?? false;
  const x = pad.axes[0] ?? 0;
  const y = pad.axes[1] ?? 0;
  let mask = 0;
  if (pressed(12) || y < -STICK_DEAD_ZONE) mask |= JOY_UP;
  if (pressed(13) || y > STICK_DEAD_ZONE) mask |= JOY_DOWN;
  if (pressed(14) || x < -STICK_DEAD_ZONE) mask |= JOY_LEFT;
  if (pressed(15) || x > STICK_DEAD_ZONE) mask |= JOY_RIGHT;
  if (pressed(0) || pressed(2)) mask |= JOY_FIRE;
  if (pressed(1) || pressed(3)) mask |= JOY_ACCEL;
  return mask;
}

// Connected pads, or none where the page may not read them (Safari on http).
function connectedPads() {
  try {
    return [...(navigator.getGamepads?.() ?? [])].filter((pad) => pad?.connected);
  } catch {
    return [];
  }
}

// `bottom` lifts the controls above a status bar; `onInput` runs on each
// touch press (to resume audio). `?joy=9` moves the touch controls and the
// first pad to row 9.
export function installJoystick({ setJoystick, onInput = () => {}, bottom = "0px" }) {
  const firstPort = new URLSearchParams(location.search).get("joy") === "9" ? 1 : 0;
  let available = true;
  let shown = readShown();
  let keyboardOpen = false;
  let touchMask = 0;
  let padMasks = [0, 0];
  const sent = [0, 0];

  const style = document.createElement("style");
  style.textContent = `
    .rtvc-joy { display: none; }
    @media (pointer: coarse) {
      .rtvc-joy[data-visible="true"] { display: block; }
      .rtvc-joy-toggle[data-visible="true"] { display: block; }
    }
    .rtvc-joy > *, .rtvc-joy-toggle {
      position: fixed; z-index: 9; box-sizing: border-box;
      touch-action: none; user-select: none; -webkit-user-select: none;
      -webkit-touch-callout: none; -webkit-tap-highlight-color: transparent;
    }
    .rtvc-joy-dpad {
      left: calc(16px + env(safe-area-inset-left));
      bottom: calc(16px + var(--rtvc-joy-bottom) + env(safe-area-inset-bottom));
      width: 144px; height: 144px; border-radius: 50%;
      border: 2px solid #fff3; background: #2228;
    }
    .rtvc-joy-dpad::before, .rtvc-joy-dpad::after {
      content: ""; position: absolute; inset: 0; margin: auto; background: #fff2;
      border-radius: 6px;
    }
    .rtvc-joy-dpad::before { width: 40px; height: 112px; }
    .rtvc-joy-dpad::after { width: 112px; height: 40px; }
    .rtvc-joy-knob {
      position: absolute; left: 50%; top: 50%; width: 52px; height: 52px;
      margin: -26px 0 0 -26px; border-radius: 50%; z-index: 1;
      background: #fff4; border: 2px solid #fff6; pointer-events: none;
    }
    .rtvc-joy-button {
      border-radius: 50%; border: 2px solid #fff4; background: #2228; color: #fffa;
      font: 600 13px/1 system-ui, sans-serif; text-transform: uppercase;
      display: flex; align-items: center; justify-content: center; padding: 0;
    }
    .rtvc-joy-button[data-pressed="true"] { background: #c43c; color: #fff; }
    .rtvc-joy-fire {
      right: calc(20px + env(safe-area-inset-right));
      bottom: calc(84px + var(--rtvc-joy-bottom) + env(safe-area-inset-bottom));
      width: 80px; height: 80px;
    }
    .rtvc-joy-accel {
      right: calc(108px + env(safe-area-inset-right));
      bottom: calc(108px + var(--rtvc-joy-bottom) + env(safe-area-inset-bottom));
      width: 56px; height: 56px;
    }
    .rtvc-joy-toggle {
      display: none;
      right: calc(72px + env(safe-area-inset-right));
      /* In line with the keyboard button from soft-keyboard.js. */
      top: calc(var(--view-height, 100dvh) - 60px - var(--rtvc-joy-bottom)
        - env(safe-area-inset-bottom));
      width: 48px; height: 48px; border-radius: 50%;
      border: 1px solid #fff4; background: #222c; color: #eee;
      font: 24px/1 system-ui, sans-serif; padding: 0;
    }
    .rtvc-joy-toggle[aria-pressed="true"] { background: #468c; }
  `;
  document.head.append(style);

  const pad = document.createElement("div");
  pad.className = "rtvc-joy";
  pad.style.setProperty("--rtvc-joy-bottom", bottom);
  const dpad = element("div", "rtvc-joy-dpad");
  const knob = element("div", "rtvc-joy-knob");
  dpad.append(knob);
  const fire = element("button", "rtvc-joy-button rtvc-joy-fire", "Fire");
  const accel = element("button", "rtvc-joy-button rtvc-joy-accel", "Acc");
  pad.append(dpad, fire, accel);

  const toggle = element("button", "rtvc-joy-toggle", "\u{1F579}\u{FE0E}");
  toggle.setAttribute("aria-label", "Show joystick");
  toggle.style.setProperty("--rtvc-joy-bottom", bottom);
  document.body.append(pad, toggle);

  function element(tag, className, text = "") {
    const node = document.createElement(tag);
    node.className = className;
    node.textContent = text;
    if (tag === "button") {
      node.type = "button";
      node.tabIndex = -1;
    }
    return node;
  }

  function readShown() {
    try {
      return localStorage.getItem(STORAGE_KEY) !== "off";
    } catch {
      return true;
    }
  }

  // Touch controls never take focus, so the canvas keeps the keyboard and
  // a long press opens no menu.
  for (const node of [pad, toggle]) {
    node.addEventListener("pointerdown", (event) => event.preventDefault());
    node.addEventListener("contextmenu", (event) => event.preventDefault());
  }

  // Keeps a press on its control when the finger slides off it.
  function capture(node, event) {
    try {
      node.setPointerCapture(event.pointerId);
    } catch {
      // The pointer is already gone; its pointerup still arrives.
    }
  }

  let dpadPointer = null;
  let dpadMaskNow = 0;
  const dpadMove = (event) => {
    const rect = dpad.getBoundingClientRect();
    const radius = rect.width / 2;
    const dx = event.clientX - rect.left - radius;
    const dy = event.clientY - rect.top - radius;
    const reach = Math.min(1, (radius - 26) / Math.max(1, Math.hypot(dx, dy)));
    knob.style.transform = `translate(${dx * reach}px, ${dy * reach}px)`;
    dpadMaskNow = dpadMask(dx, dy, radius);
    update();
  };
  const dpadEnd = (event) => {
    if (event.pointerId !== dpadPointer) {
      return;
    }
    dpadPointer = null;
    dpadMaskNow = 0;
    knob.style.transform = "";
    update();
  };
  dpad.addEventListener("pointerdown", (event) => {
    dpadPointer = event.pointerId;
    capture(dpad, event);
    onInput();
    dpadMove(event);
  });
  dpad.addEventListener("pointermove", (event) => {
    if (event.pointerId === dpadPointer) {
      dpadMove(event);
    }
  });
  dpad.addEventListener("pointerup", dpadEnd);
  dpad.addEventListener("pointercancel", dpadEnd);

  const buttons = [
    [fire, JOY_FIRE],
    [accel, JOY_ACCEL],
  ].map(([node, bit]) => {
    const pointers = new Set();
    const release = (event) => {
      if (pointers.delete(event.pointerId)) {
        update();
      }
    };
    node.addEventListener("pointerdown", (event) => {
      pointers.add(event.pointerId);
      capture(node, event);
      onInput();
      update();
    });
    node.addEventListener("pointerup", release);
    node.addEventListener("pointercancel", release);
    return { node, bit, pointers };
  });

  function releaseTouch() {
    dpadPointer = null;
    dpadMaskNow = 0;
    knob.style.transform = "";
    for (const button of buttons) {
      button.pointers.clear();
    }
  }

  function update() {
    touchMask = dpadMaskNow;
    for (const { node, bit, pointers } of buttons) {
      node.dataset.pressed = String(pointers.size > 0);
      if (pointers.size > 0) {
        touchMask |= bit;
      }
    }
    const masks = [0, 0];
    if (available) {
      masks[firstPort] |= padMasks[0];
      masks[1 - firstPort] |= padMasks[1];
      if (visible()) {
        masks[firstPort] |= touchMask;
      }
    }
    // A quick tap may be released before the emulator runs a frame; the
    // emulator holds each press for a few frames, so send releases at once.
    for (const port of [0, 1]) {
      if (masks[port] !== sent[port]) {
        sent[port] = masks[port];
        setJoystick(port, masks[port]);
      }
    }
  }

  function visible() {
    return available && shown && !keyboardOpen;
  }

  function render() {
    if (!visible()) {
      releaseTouch();
    }
    pad.dataset.visible = String(visible());
    toggle.dataset.visible = String(available);
    toggle.setAttribute("aria-pressed", String(shown));
    update();
  }

  toggle.addEventListener("click", () => {
    shown = !shown;
    try {
      localStorage.setItem(STORAGE_KEY, shown ? "on" : "off");
    } catch {
      // Private browsing: the choice lasts for this page only.
    }
    render();
  });

  // The phone keyboard's textarea (soft-keyboard.js) covers the bottom of
  // the screen while focused.
  document.addEventListener("focusin", (event) => {
    keyboardOpen = event.target?.classList?.contains("rtvc-soft-input") ?? false;
    render();
  });
  document.addEventListener("focusout", () => {
    keyboardOpen = false;
    render();
  });

  // Leaving the page drops touches mid-press; the emulator also releases
  // the sticks on focus loss, so start from released.
  const releaseAll = () => {
    releaseTouch();
    padMasks = [0, 0];
    update();
  };
  window.addEventListener("blur", releaseAll);
  document.addEventListener("visibilitychange", () => {
    if (document.hidden) {
      releaseAll();
    }
  });

  // Show the touch controls before touching the Gamepad API, which some
  // browsers refuse outside https.
  render();

  // Browsers list a pad only after one of its buttons is pressed, then
  // report its state only when polled.
  let polling = false;
  const poll = () => {
    const pads = connectedPads();
    if (pads.length === 0) {
      polling = false;
      padMasks = [0, 0];
      update();
      return;
    }
    padMasks = [0, 1].map((index) => (pads[index] ? gamepadMask(pads[index]) : 0));
    update();
    requestAnimationFrame(poll);
  };
  const startPolling = () => {
    if (!polling) {
      polling = true;
      requestAnimationFrame(poll);
    }
  };
  window.addEventListener("gamepadconnected", startPolling);
  if (connectedPads().length > 0) {
    startPolling();
  }

  return {
    // Full web: only a TVC in the Play view takes joystick input.
    setAvailable(value) {
      if (value !== available) {
        available = value;
        render();
      }
    },
  };
}
