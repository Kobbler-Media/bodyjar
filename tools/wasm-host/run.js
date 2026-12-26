// Plays a disc image under node: node run.js <disc.iso> [label]. See README.md.
// The last line of the output is PASS or FAIL.
"use strict";
const fs = require("fs");
const path = require("path");
const { WASI } = require("wasi");

const isoPath = process.argv[2];
const urlLabel = process.argv[3] || "disc.iso";
if (!isoPath) {
  console.error("usage: node run.js <disc.iso> [url-label]");
  process.exit(2);
}
const iso = fs.readFileSync(isoPath);

const wasi = new WASI({ version: "preview1", args: ["play-disc", urlLabel] });

// What fetch.rs imports to read the disc.
let memory = null;
const env = {
  js_disc_total: (_urlPtr, _urlLen) => iso.length,
  js_fetch_range: (_urlPtr, _urlLen, start, end, out, cap) => {
    const s = Number(start);
    const e = Number(end); // inclusive
    const avail = Math.min(e + 1, iso.length) - s;
    const n = Math.max(0, Math.min(avail, Number(cap)));
    if (n > 0) {
      new Uint8Array(memory.buffer, out, n).set(iso.subarray(s, s + n));
    }
    return n;
  },
};

(async () => {
  const wasmPath = path.join(
    __dirname,
    "target",
    "wasm32-wasip1",
    "debug",
    "play-disc.wasm"
  );
  const bytes = fs.readFileSync(wasmPath);
  const mod = await WebAssembly.compile(bytes);
  const imports = { env, wasi_snapshot_preview1: wasi.wasiImport };
  const instance = await WebAssembly.instantiate(mod, imports);
  memory = instance.exports.memory;
  const code = wasi.start(instance);
  process.exit(code ?? 0);
})().catch((e) => {
  console.error("harness error:", e);
  process.exit(1);
});