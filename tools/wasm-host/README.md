# bodyjar in WebAssembly

Runs the BD-J runtime on one thread under node. The host reads the disc and moves the clock. This is a proof, not a
player: it has no video, sound or picture output. It is a workspace of its own.

```sh
cd tools/wasm-host
cargo run --bin make-disc -- /path/to/disc.iso      # writes a small disc
cargo build --target wasm32-wasip1
node run.js /path/to/disc.iso                       # plays it to its end
```

The last line is `PASS` or `FAIL`.

It does not run in a browser. There, on `wasm32-unknown-unknown`, Rust's `Instant::now` stops the program, and the
interpreter calls it as soon as it is created. All clocks of the engine would have to come from the host first.
