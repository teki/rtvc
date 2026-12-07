// Times whole TVC frames in a web bundle's WebAssembly under JavaScriptCore,
// Safari's engine. With --useJIT=false it runs as slowly as iPhone Safari
// without its compiler. Give absolute paths; the snapshot must be unzipped
// (.rtvcsnap).
//
// JSC=/System/Library/Frameworks/JavaScriptCore.framework/Versions/A/Helpers/jsc
// $JSC --useJIT=false -m examples/frame_bench.mjs -- <bundle dir> <snapshot> [frames] [fast-frame|interleaved]
if (typeof TextDecoder === "undefined") {
  globalThis.TextDecoder = class { constructor() {} decode(b) { if (!b) return ""; let s = ""; for (const c of b) s += String.fromCharCode(c); return decodeURIComponent(escape(s)); } };
}
if (typeof TextEncoder === "undefined") {
  globalThis.TextEncoder = class { encode(s) { const u = unescape(encodeURIComponent(s)); const a = new Uint8Array(u.length); for (let i = 0; i < u.length; i++) a[i] = u.charCodeAt(i); return a; } encodeInto(s, v) { const a = this.encode(s); v.set(a); return { read: s.length, written: a.length }; } };
}
const [dir, snap, framesArg, model] = arguments;
const mod = await import(`${dir}/rtvc.js`);
mod.initSync({ module: new Uint8Array(readFile(`${dir}/rtvc_bg.wasm`, "binary")) });
const emu = new mod.WasmTvc(true);
emu.loadSnapshot(new Uint8Array(readFile(snap, "binary")));
if (model) emu.setVidModel(model);
const frames = Number(framesArg ?? 100);
for (let i = 0; i < 10; i++) { emu.runFrame(); emu.takeAudioSamples(); }
const t = preciseTime();
for (let i = 0; i < frames; i++) { emu.runFrame(); emu.takeAudioSamples(); emu.takeFrameComplete(); }
print(`${((preciseTime() - t) * 1000 / frames).toFixed(2)} ms/frame (${emu.vidModel()})`);
