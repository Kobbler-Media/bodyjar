# bodyjar

bodyjar plays Blu-ray discs with their own menus. It reads the disc, runs its HDMV menus and its Java (BD-J)
menus, and hands a player the video stream, the menu pictures and a list of events. The player decodes and shows
the video itself.

It is written in Rust. It needs no Java and no libbluray, and it generates no code at run time, so it also works
where that is forbidden, such as on iOS.

## What works

- Disc images, extracted disc folders, images over `http://`, and files the player provides through callbacks.
- HDMV menus: pages, pop-up menus, sounds, bitmap subtitles, angles, stills.
- BD-J menus: text, images, HAVi widgets, animation, video scaled into a window, saved settings.
- Keys, mouse and touch. A tap also works on Java menus that were only written for a remote control.
- libbluray's C interface, so that players such as VLC can use bodyjar in its place.

## What does not

- **Encrypted discs.** Discs must be decrypted already. bodyjar has no AACS or BD+ code and will not get any.
- Network access for discs (BD-Live), 3D output and text subtitles (TextST).
- [docs/known-limits.md](docs/known-limits.md) has the full list.

## Build and test

You need a current stable Rust. The tests also need a C compiler.

```sh
cargo build --workspace
cargo test --workspace
scripts/check.sh          # all of it, with clippy
```

[docs/testing.md](docs/testing.md) describes the test discs and the slower tests.

## Link it

**From C**, or in place of libbluray:

```sh
cargo build --release -p bodyjar-bluray
cc -I crates/bodyjar-bluray/include player.c target/release/libbluray.a -lgcc_s -lpthread -ldl -lm -o player
```

The headers are `crates/bodyjar-bluray/include/libbluray/*.h`, and `bodyjar.h` for what libbluray does not have:
touch input and the video window. The same build makes a shared library. On Linux it carries libbluray's name, so a
player that is already installed can use it:

```sh
ln -s libbluray.so target/release/libbluray.so.4
LD_LIBRARY_PATH=target/release mpv bd://menu --bluray-device=/path/to/disc.iso
```

**From Rust**, depend on `crates/bodyjar` and start at `bodyjar::Player`:

```sh
cargo doc -p bodyjar --no-deps --open
```

## The crates

| Crate | What it is |
|---|---|
| `bodyjar` | The player core: titles, menus, clock and input behind one `Player` |
| `bodyjar-bluray` | libbluray's C interface over `bodyjar` |
| `bdj-disc` | Disc images and folders, UDF, and the disc's control files |
| `bdj-player` | Reads playlists as a transport stream, with seeking, angles, read-ahead and events |
| `bdj-hdmv` | HDMV menus: the command machine, interactive graphics, bitmap subtitles |
| `bdj-platform` | The Java classes discs use beyond the core library: AWT, HAVi, JMF, DVB, Blu-ray. Also touch |
| `bdj-corelib` | The core Java library: `java.lang`, `java.util`, `java.io` and parts of the rest |
| `bdj-vm` | The Java bytecode interpreter, its heap, threads and monitors |
| `bdj-classfile` | Reads and writes Java class files |
| `bdj-graphics` | Fonts, image decoding and the plane that Java draws on |
| `bdj` | Tests that need the interpreter, the disc reader and the platform together |

`tools/` has the test disc builder, two comparisons with libbluray and a proof that the engine runs as WebAssembly. `scripts/` has
the checks and a benchmark.

## Where to look next

- [docs/architecture.md](docs/architecture.md): how a disc plays through the crates
- [docs/players.md](docs/players.md): what a player has to do, and the Android, iOS and desktop targets
- [docs/testing.md](docs/testing.md): tests, test discs, fuzzing and benchmarks
- [docs/known-limits.md](docs/known-limits.md): what is missing
- [docs/decisions](docs/decisions): why there is no Java virtual machine from elsewhere, and the licence

## Licence

[MIT-0](LICENSE): do what you like with it, no credit needed. The exceptions are the fonts in
`crates/bdj-graphics/fonts` (SIL Open Font License), and in `tools/test-discs` the patch for tsMuxer (Apache-2.0) and
the pictures of HD Cookbook's menus (BSD-3-Clause).
