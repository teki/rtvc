import init, { WebHandle } from "./rtvc.js?v=6b1d1c26";
import { installSoftKeyboard, isSoftKeyEvent } from "./soft-keyboard.js?v=6b1d1c26";
import { installJoystick } from "./soft-joystick.js?v=6b1d1c26";

const DB_NAME = "rtvc";
const DB_VERSION = 2;
const MEDIA_STORE = "recent-media";
// rtvc root folder: one record per file, keyed by its root-relative path.
const FILES_STORE = "files";
const MAX_RECENT_PER_KIND = 10;
const keyboardEvents = [];
const activeKeyCodes = new Map();
let audioSink;
let audioSampleRate;
let audioInitPromise;

globalThis.rtvcStartupAudioError = null;
globalThis.rtvcStartupStorageError = null;
globalThis.rtvcStartupRecentMedia = [];
globalThis.rtvcStartupFiles = [];
globalThis.rtvcGetStartupFiles = () => globalThis.rtvcStartupFiles;
globalThis.rtvcGetStartupAudioError = () => globalThis.rtvcStartupAudioError;
globalThis.rtvcGetStartupStorageError = () => globalThis.rtvcStartupStorageError;
globalThis.rtvcGetStartupRecentMedia = () => globalThis.rtvcStartupRecentMedia;
globalThis.rtvcStartupBundledMedia = [];
globalThis.rtvcGetStartupBundledMedia = () => globalThis.rtvcStartupBundledMedia;
globalThis.rtvcStartupLaunch = null;
globalThis.rtvcGetStartupLaunch = () => globalThis.rtvcStartupLaunch;

globalThis.rtvcAudioInit = async (sampleRate) => {
  const AudioContext = globalThis.AudioContext || globalThis.webkitAudioContext;
  if (!AudioContext || !("AudioWorkletNode" in globalThis)) {
    return "This browser does not support AudioWorklet";
  }
  audioSampleRate = sampleRate;
  return null;
};

globalThis.rtvcAudioResume = () => {
  void ensureAudioSink().then((sink) => sink?.resume());
};

globalThis.rtvcAudioPush = (samples) => {
  audioSink?.push(samples);
};

globalThis.rtvcAudioQueued = () => audioSink?.queued() ?? 0;

function ensureAudioSink() {
  if (audioSink) {
    return Promise.resolve(audioSink);
  }
  if (!audioSampleRate) {
    return Promise.resolve(null);
  }
  if (!audioInitPromise) {
    audioInitPromise = createAudioSink(audioSampleRate)
      .then((sink) => {
        audioSink = sink;
        return sink;
      })
      .catch((error) => {
        console.warn("AudioWorklet initialization failed", error);
        return null;
      })
      .finally(() => {
        audioInitPromise = null;
      });
  }
  return audioInitPromise;
}

globalThis.rtvcTakeKeyboardEvents = () => keyboardEvents.splice(0);

globalThis.rtvcFetchText = async (url) => {
  const response = await fetch(url);
  if (!response.ok) {
    throw new Error(`HTTP ${response.status} while fetching ${url}`);
  }
  return response.text();
};

globalThis.rtvcFetchBytes = async (url) => {
  const response = await fetch(url);
  if (!response.ok) {
    throw new Error(`HTTP ${response.status} while fetching ${url}`);
  }
  return new Uint8Array(await response.arrayBuffer());
};

globalThis.rtvcLoadRecentMedia = async () => {
  const db = await openDatabase();
  const records = await requestResult(
    db.transaction(MEDIA_STORE, "readonly").objectStore(MEDIA_STORE).getAll()
  );
  return records
    .sort((a, b) => b.usedAt - a.usedAt)
    .map((record) => ({
      kind: record.kind,
      name: record.name,
      bytes: new Uint8Array(record.bytes),
    }));
};

globalThis.rtvcStoreRecentMedia = async (kind, name, bytes) => {
  const db = await openDatabase();
  const transaction = db.transaction(MEDIA_STORE, "readwrite");
  const store = transaction.objectStore(MEDIA_STORE);
  store.put({
    id: `${kind}:${name}`,
    kind,
    name,
    bytes: Uint8Array.from(bytes).buffer,
    usedAt: Date.now(),
  });
  await transactionDone(transaction);
  if (kind === "hostfile") {
    return;
  }

  const all = await requestResult(
    db.transaction(MEDIA_STORE, "readonly").objectStore(MEDIA_STORE).getAll()
  );
  const stale = all
    .filter((record) => record.kind === kind)
    .sort((a, b) => b.usedAt - a.usedAt)
    .slice(MAX_RECENT_PER_KIND);
  if (stale.length > 0) {
    const cleanup = db.transaction(MEDIA_STORE, "readwrite");
    const cleanupStore = cleanup.objectStore(MEDIA_STORE);
    stale.forEach((record) => cleanupStore.delete(record.id));
    await transactionDone(cleanup);
  }
};

globalThis.rtvcLoadFiles = async () => {
  const db = await openDatabase();
  const records = await requestResult(
    db.transaction(FILES_STORE, "readonly").objectStore(FILES_STORE).getAll()
  );
  return records.map((record) => ({ path: record.path, bytes: new Uint8Array(record.bytes) }));
};

// Root folder changes are applied strictly in order, one transaction per batch.
let filesQueue = Promise.resolve();
globalThis.rtvcApplyFileChanges = (changes) => {
  const batch = Array.from(changes, (change) => ({
    path: change.path,
    bytes: change.bytes ? Uint8Array.from(change.bytes).buffer : null,
  }));
  const run = filesQueue.then(async () => {
    const db = await openDatabase();
    const transaction = db.transaction(FILES_STORE, "readwrite");
    const store = transaction.objectStore(FILES_STORE);
    for (const change of batch) {
      if (change.bytes) {
        store.put({ path: change.path, bytes: change.bytes, modified: Date.now() });
      } else {
        store.delete(change.path);
      }
    }
    await transactionDone(transaction);
  });
  filesQueue = run.catch(() => {});
  return run;
};

globalThis.rtvcClearRecentMedia = async (kind) => {
  const db = await openDatabase();
  const records = await requestResult(
    db.transaction(MEDIA_STORE, "readonly").objectStore(MEDIA_STORE).getAll()
  );
  const transaction = db.transaction(MEDIA_STORE, "readwrite");
  const store = transaction.objectStore(MEDIA_STORE);
  records
    .filter((record) => record.kind === kind)
    .forEach((record) => store.delete(record.id));
  await transactionDone(transaction);
};

async function createAudioSink(sampleRate) {
  const AudioContext = globalThis.AudioContext || globalThis.webkitAudioContext;
  let context;
  try {
    context = new AudioContext({ sampleRate });
  } catch {
    context = new AudioContext();
  }
  try {
    await context.audioWorklet.addModule("./audio-worklet.js?v=6b1d1c26");
  } catch (error) {
    void context.close();
    throw error;
  }
  const node = new AudioWorkletNode(context, "rtvc-audio", {
    numberOfInputs: 0,
    numberOfOutputs: 1,
    outputChannelCount: [1],
  });
  node.connect(context.destination);
  const ratio = context.sampleRate / sampleRate;
  let resamplePhase = 0;
  // When the queued sound ends, in context time, mirroring the worklet's
  // 150 ms limit, so the app can tell how far behind the output plays.
  let queueEnd = 0;

  return {
    push(samples) {
      if (samples.length === 0) {
        return;
      }
      const input = Float32Array.from(samples);
      const output = ratio === 1 ? input : resample(input);
      const now = context.currentTime;
      queueEnd = Math.min(Math.max(queueEnd, now) + output.length / context.sampleRate, now + 0.15);
      node.port.postMessage(output, [output.buffer]);
    },
    queued() {
      const latency = context.outputLatency || context.baseLatency || 0;
      return Math.max(0, queueEnd - context.currentTime) + latency;
    },
    resume() {
      if (context.state !== "running") {
        void context.resume();
      }
    },
  };

  function resample(samples) {
    const converted = [];
    for (const sample of samples) {
      resamplePhase += ratio;
      while (resamplePhase >= 1) {
        converted.push(sample);
        resamplePhase -= 1;
      }
    }
    return new Float32Array(converted);
  }
}

function openDatabase() {
  return new Promise((resolve, reject) => {
    const request = indexedDB.open(DB_NAME, DB_VERSION);
    request.onupgradeneeded = () => {
      const db = request.result;
      if (!db.objectStoreNames.contains(MEDIA_STORE)) {
        db.createObjectStore(MEDIA_STORE, { keyPath: "id" });
      }
      if (!db.objectStoreNames.contains(FILES_STORE)) {
        db.createObjectStore(FILES_STORE, { keyPath: "path" });
        migrateHostFiles(request.transaction);
      }
    };
    request.onsuccess = () => resolve(request.result);
    request.onerror = () => reject(request.error ?? new Error("Unable to open IndexedDB"));
  });
}

// Version 1 kept host file card files as `hostfile` media records with flat
// names; they belong in drive A:'s folder.
function migrateHostFiles(transaction) {
  const media = transaction.objectStore(MEDIA_STORE);
  const files = transaction.objectStore(FILES_STORE);
  media.getAll().onsuccess = (event) => {
    for (const record of event.target.result) {
      if (record.kind !== "hostfile") {
        continue;
      }
      const path = record.name.includes("/") ? record.name : `A/${record.name}`;
      files.put({ path, bytes: record.bytes, modified: record.usedAt ?? Date.now() });
      media.delete(record.id);
    }
  };
}

function requestResult(request) {
  return new Promise((resolve, reject) => {
    request.onsuccess = () => resolve(request.result);
    request.onerror = () => reject(request.error ?? new Error("IndexedDB request failed"));
  });
}

function transactionDone(transaction) {
  return new Promise((resolve, reject) => {
    transaction.oncomplete = () => resolve();
    transaction.onerror = () =>
      reject(transaction.error ?? new Error("IndexedDB transaction failed"));
    transaction.onabort = () =>
      reject(transaction.error ?? new Error("IndexedDB transaction was aborted"));
  });
}

function installKeyboard(canvas) {
  canvas.tabIndex = 0;
  // Sits above the egui status bar.
  const softInput = installSoftKeyboard({
    bottom: "28px",
    typeText(text) {
      keyboardEvents.push({ type: "text", text });
      globalThis.rtvcAudioResume();
    },
  });
  // Rust reports each frame whether a TVC in the Play view takes joystick
  // input; joystick changes reach it through the keyboard event queue.
  const joystick = installJoystick({
    bottom: "28px",
    setJoystick(port, mask) {
      keyboardEvents.push({ type: "joy", port, mask });
    },
    onInput() {
      globalThis.rtvcAudioResume();
    },
  });
  globalThis.rtvcSetJoystickAvailable = (available) => joystick.setAvailable(available);
  canvas.addEventListener("pointerdown", () => {
    if (document.activeElement !== softInput) {
      canvas.focus();
    }
    globalThis.rtvcAudioResume();
  });
  for (const target of [canvas, softInput]) {
    target.addEventListener("keydown", onKeyDown);
    target.addEventListener("keyup", onKeyUp);
  }
  // The TVC reads keys from the canvas; Rust calls this when the Screen
  // takes the keyboard back from an egui text field (IDE Run, Ctrl+`).
  globalThis.rtvcFocusScreen = () => {
    if (document.activeElement !== softInput) {
      // Let egui finish blurring its text input first.
      setTimeout(() => canvas.focus(), 0);
    }
  };
  // Moving focus between the canvas and the soft keyboard releases held keys
  // but keeps Developer-mode screen capture, so typing still reaches the TVC.
  const onBlur = (event) => {
    const target = event.relatedTarget;
    if (target === canvas || target === softInput) {
      releaseHeldKeys();
    } else {
      resetKeyboard();
    }
  };
  canvas.addEventListener("blur", onBlur);
  softInput.addEventListener("blur", onBlur);
  window.addEventListener("blur", resetKeyboard);
  document.addEventListener("visibilitychange", () => {
    if (document.hidden) {
      resetKeyboard();
    }
  });
}

// F3 and F5-F8 drive the file manager; outside it the browser keeps them
// (F5 reloads the page).
const FILE_MANAGER_KEYS = new Set([114, 116, 117, 118, 119]);
globalThis.rtvcFileManagerOpen = false;
globalThis.rtvcSetFileManagerOpen = (open) => {
  globalThis.rtvcFileManagerOpen = open;
};

// IDE buffers live in memory until saved: ask before leaving the page.
let rtvcUnsaved = false;
globalThis.rtvcSetUnsaved = (unsaved) => {
  rtvcUnsaved = unsaved;
};
window.addEventListener("beforeunload", (event) => {
  if (rtvcUnsaved) {
    event.preventDefault();
    event.returnValue = "";
  }
});

function onKeyDown(event) {
  if (isSoftKeyEvent(event)) {
    return;
  }
  const code = legacyKeyCode(event);
  if (FILE_MANAGER_KEYS.has(code) && !globalThis.rtvcFileManagerOpen) {
    return;
  }
  const text =
    !event.ctrlKey && !event.metaKey && event.key.length === 1 ? event.key : "";
  if (event.repeat || activeKeyCodes.has(event.code)) {
    if (code !== 0 || text) {
      event.preventDefault();
    }
    return;
  }
  if (code !== 0) {
    if (code === 225) {
      keyboardEvents.push({ type: "up", code: 17 });
    }
    activeKeyCodes.set(event.code, code);
    keyboardEvents.push({ type: "down", code, text });
    globalThis.rtvcAudioResume();
    event.preventDefault();
  } else if (text) {
    keyboardEvents.push({ type: "text", text });
    event.preventDefault();
  }
}

function onKeyUp(event) {
  if (isSoftKeyEvent(event)) {
    return;
  }
  const code = activeKeyCodes.get(event.code) ?? legacyKeyCode(event);
  activeKeyCodes.delete(event.code);
  if (code !== 0) {
    keyboardEvents.push({ type: "up", code });
    event.preventDefault();
  }
}

function releaseHeldKeys() {
  for (const code of activeKeyCodes.values()) {
    keyboardEvents.push({ type: "up", code });
  }
  activeKeyCodes.clear();
}

function resetKeyboard() {
  activeKeyCodes.clear();
  keyboardEvents.push({ type: "blur" });
}

function legacyKeyCode(event) {
  if (event.code === "AltRight" && event.getModifierState("AltGraph")) {
    return 225;
  }
  if (event.code.startsWith("Key") && event.code.length === 4) {
    return event.code.charCodeAt(3);
  }
  if (event.code.startsWith("Digit") && event.code.length === 6) {
    return event.code.charCodeAt(5);
  }
  return {
    Backspace: 8,
    Tab: 9,
    Enter: 13,
    NumpadEnter: 13,
    ShiftLeft: 16,
    ShiftRight: 16,
    ControlLeft: 17,
    ControlRight: 17,
    AltLeft: 18,
    AltRight: 18,
    CapsLock: 20,
    Escape: 27,
    Space: 32,
    PageUp: 33,
    PageDown: 34,
    End: 35,
    Home: 36,
    ArrowLeft: 37,
    ArrowUp: 38,
    ArrowRight: 39,
    ArrowDown: 40,
    Insert: 45,
    Delete: 46,
    F3: 114,
    F5: 116,
    F6: 117,
    F7: 118,
    F8: 119,
    F9: 120,
    Semicolon: 186,
    Equal: 187,
    Comma: 188,
    Minus: 189,
    Period: 190,
    Slash: 191,
    Backquote: 192,
    BracketLeft: 219,
    Backslash: 220,
    BracketRight: 221,
    Quote: 222,
  }[event.code] ?? 0;
}

async function loadBundledMedia() {
  const response = await fetch("./bundled/index.json", { cache: "no-cache" });
  if (!response.ok) {
    return [];
  }
  const names = await response.json();
  const files = await Promise.all(
    names.map(async (name) => {
      try {
        const bytes = await globalThis.rtvcFetchBytes(
          `./bundled/${encodeURIComponent(name)}`
        );
        return { name, bytes };
      } catch (error) {
        console.warn(`Failed to load bundled media ${name}`, error);
        return null;
      }
    })
  );
  return files.filter((file) => file !== null);
}

// `?run=<file>` opens a game at startup as if it were dropped on the page.
// <file> is a bundled media name, a path relative to this page, or a URL
// (other origins must allow CORS).
async function loadStartupLaunch(bundledMedia) {
  const target = new URLSearchParams(location.search).get("run");
  if (!target) {
    return null;
  }
  const bundled = (await bundledMedia).find((file) => file.name === target);
  if (bundled) {
    return bundled;
  }
  try {
    const url = new URL(target, location.href);
    const name = decodeURIComponent(url.pathname.split("/").pop() || "") || target;
    return { name, bytes: await globalThis.rtvcFetchBytes(url.href) };
  } catch (error) {
    const message = error instanceof Error ? error.message : String(error);
    return { error: `Could not open ${target}: ${message}` };
  }
}

async function run() {
  const bundledMedia = loadBundledMedia().catch((error) => {
    console.warn("Failed to load bundled media", error);
    return [];
  });
  const startupLaunch = loadStartupLaunch(bundledMedia);
  await init({ module_or_path: "./rtvc_bg.wasm?v=6b1d1c26" });
  const canvas = document.getElementById("tvc_canvas");
  globalThis.rtvcStartupAudioError = await globalThis.rtvcAudioInit(44100);
  try {
    globalThis.rtvcStartupRecentMedia = await globalThis.rtvcLoadRecentMedia();
    globalThis.rtvcStartupFiles = await globalThis.rtvcLoadFiles();
    globalThis.rtvcStartupStorageError = null;
  } catch (error) {
    globalThis.rtvcStartupRecentMedia = [];
    globalThis.rtvcStartupFiles = [];
    globalThis.rtvcStartupStorageError =
      error instanceof Error ? error.message : String(error);
  }
  globalThis.rtvcStartupBundledMedia = await bundledMedia;
  globalThis.rtvcStartupLaunch = await startupLaunch;
  installKeyboard(canvas);
  const handle = new WebHandle();
  globalThis.rtvcHandle = handle;
  handle.start("tvc_canvas");
}

run().catch((err) => {
  console.error("Failed to start rtvc: ", err);
});
