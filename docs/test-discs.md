# Test discs

`tools/test-discs` builds 30 small, freely licensed Blu-ray discs and records how the system libbluray plays them.
Nothing here comes from a commercial disc, and nothing is encrypted. Built discs are never committed.

    cd tools/test-discs
    ./build.py                  # build every disc
    ./build.py hdmv-popup       # build one
    ./build.py --record [ID...] # play with libbluray, rewrite expected/
    ./build.py --verify [ID...] # play again, compare with expected/
    ./build.py --verify --library SO [ID...]  # the same with our libbluray (crates/bodyjar-bluray)
    python3 -m unittest discover -s tests

Each disc is written to `~/.cache/bodyjar-scratch/test-discs/discs` (or under `$BODYJAR_TEST_DISCS`) as a folder
`ID/` and a UDF 2.50 image `ID.iso`.

The script names whatever is missing. It needs Python 3.11, git, a C and C++ compiler, 7z, ffmpeg with libx264 and
libx265, freetype, zlib, libbluray with its BD-J classes, a JDK to compile with (11 is best, as it can still write class
version 50) and a JDK 21 or older for libbluray to run xlets. The first run downloads the two pinned sources.

## The manifest

`manifest.toml` has one `[[disc]]` per disc, and is all a conformance runner needs besides `expected/`.

| Field | Meaning |
|---|---|
| `covers`, `licence`, `recipe`, `note` | What it tests, on what terms, how it is built, known caveats |
| `input` | The script, one step per string |
| `expect_events` | Events that must occur, in this order; others may come between |
| `expect_xlet` | Lines the xlet must print, in this order. Xlets print them to `System.out` with the prefix `TRACE ` |
| `expect_pixels` | `[shot, x, y, "rrggbbaa"]`, straight alpha, on the 1920x1080 graphics plane |
| `authored_xlet`, `authored_pixels` | The same, written by hand because libbluray does not do it |
| `unstable_frames` | Shots of moving pictures, not compared |
| `frame_tolerance` | Share of pixels allowed to differ from the PNG by more than 3 levels; none if absent |
| `own_frames` | Shots libbluray gets wrong or rasterises differently, for the reason in `note`; compared exactly with our own picture in `own/<id>/` |

| Step | Meaning |
|---|---|
| `play` | Start with first playback |
| `run S` | Play for S seconds |
| `until EVENT PARAM [S]` | Play until the event, failing after S seconds (20 if absent) |
| `key K`, `mouse X Y`, `click X Y` | User input |
| `menu`, `title N` | Top menu, title search |
| `frames N` | Record `frames >=N yes` or `no`: whether the graphics changed N times since the last such step. `frames 0` only resets the count |
| `shot NAME` | Capture the graphics plane, without video |

Event names are libbluray's `BD_EVENT_*` without the prefix; parameters are its parameters. `TITLE 0` is the top menu
and `TITLE 65535` first playback.

`expected/ID/` holds the PNG of every shot and `observed.json` with the full trace, the xlet's lines and a SHA-256
of each raw RGBA frame. **Judge a player by the manifest.** The full trace is only a record: libbluray repeats some
events and orders others by its own internals. Text drawn with a font (HAVi, disc fonts, HD Cookbook) depends on the
rasteriser, so those PNGs will not match another player exactly. The authored discs otherwise draw a bitmap font with
`fillRect` to keep frames comparable.

## Where the discs come from

| Part | Source | Licence |
|---|---|---|
| `cookbook-*` xlets and art | [HD Cookbook](https://github.com/enteractive-dev/hdcookbook), pinned | BSD-3-Clause, `licences/hdcookbook.txt` |
| Muxing, CLPI, and all of `hdmv-muxed` | [tsMuxer](https://github.com/justdan96/tsMuxer), pinned, with our patch to carry IG streams | Apache-2.0, the patch too |
| Fonts on `bdj-fonts` | Liberation, from `crates/bdj-graphics/fonts` | OFL 1.1 |
| Everything else, including all clips | This repository | MIT-0 |

Interactive Graphics streams come from `testdiscs/menu.py`, written for this suite and independent of the encoder in
`crates/bdj-hdmv`. No freely licensed tool that writes IG was found: igstools only reads it and BDSup2Sub handles only
subtitles. libbluray decodes and draws them all, which is the independent check. HDMV playlists, indexes and UDF images
are ours too, except on `hdmv-muxed`, where tsMuxer wrote every byte, and the playlist of `hdmv-pip`.

Also looked at and left out: other HD Cookbook mirrors, which add nothing, and repositories of BD-J console exploits.
libbluray's own source has no sample discs.

## Where libbluray 1.5.1 falls short

- It creates scenes already visible, so an xlet that relies on the first `setVisible(true)` to paint stays blank
  (`cookbook-hello`).
- It sends mouse events only to the focused component (`bdj-mouse`).
- It refuses the optional DVB composite rules (`bdj-blend`).
- It never shows the background behind the video (`bdj-background`).
- After `Resume` it skips one command, and it plays the suspended playlist again. `hdmv-logic` has a `Nop` where the
  skipped command would be, so both readings pass.

## Not covered

- Binding unit updates through `VFSManager`: libbluray only parses the manifest. `bdj-storage` covers files in the
  binding unit area.
- Interlaced AVC. tsMuxer mistimes x264's output, so 1080i50 is progressive frames flagged as interlaced, and only the
  MPEG-2 1080i60 clip has two different fields.
- Video pixels. The reference draws no video, so scaled and secondary video are checked by control values and events.
- Secondary video driven from BD-J, out-of-mux secondary video, secondary audio, TextST, 3D and Dolby Vision.
- Encrypted discs, by design.
