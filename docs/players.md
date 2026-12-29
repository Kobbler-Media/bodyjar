# Using bodyjar in a player

A player can link `crates/bodyjar` from Rust, or `crates/bodyjar-bluray` from C. The second has libbluray's functions
and structures, so code written for libbluray works with little or no change.

## What the player has to do

**Read.** Call `Player::read` (`bd_read_ext`) in a loop. It returns data or one event, never both. The data is a
transport stream in 192-byte packets for the player's own demuxer. An event applies to the data after it. When there is nothing
to read, as in a still picture or before a Java program starts a film, wait a little and call again. Keep calling:
reading also moves menus on. `Player::tick` does so without reading.

**Report the time.** Call `Player::set_position` (`bd_set_scr`) with the timestamp on screen, unchanged from the stream, a
few times a second and also while paused. Menus, subtitles and marks follow it. From Rust, call `expect_positions`
before the first picture, so that nothing runs ahead of a slow start.

**Report pauses.** Call `Player::set_paused` (`bd_set_rate`) when playback pauses or goes on, whoever asked: a BD-J
menu shows which. Keep taking events while paused (`next_event`, `bd_get_event`), as the disc may go on by itself.

**Follow the events.** These matter most:

| Event | What to do |
|---|---|
| `PlaylistStop`, `Seek` | Drop what is buffered |
| `Timestamps`, `Discontinuity` | The timestamps start over. Flush the demuxer and decoders if `reset` is set |
| `StillTime` | Hold the last picture. After the given seconds call `skip_still`; with 0 the disc goes on by itself |
| `Pause` | The disc pauses or continues playback: do so, and report it like a pause of the user's |
| `AudioStream`, `SubtitleStream` | Switch to this stream |
| `SoundEffect` | Play the disc's sound with this number |
| `Menu` | A menu is on screen or gone. Send the arrow keys to the disc while there is one |
| `UserOperations` | What the disc forbids now. A top menu button belongs on screen while `DiscInfo::top_menu` is there (`top_menu_supported`) and `MenuCall` is allowed (`BLURAY_UO_MENU_CALL` is not set) |
| `Encrypted`, `Error` | The disc is encrypted; a title failed |
| `VideoWindow` | Show the film in this part of the screen |

C programs get `VideoWindow` only after `bodyjar_enable_events`. A player that ignores it shows the film at full
size behind the menu. A Rust player that ignores it calls `set_follows_video_window(false)`. Otherwise the disc's
background covers the film around the window.

**Draw the overlay.** Register an `OverlaySink`, or the two callbacks of libbluray. HDMV menus and subtitles come
to `bd_register_overlay_proc`, BD-J to `bd_register_argb_overlay_proc`. A player needs both to show every disc.

- Callbacks come from any thread, one at a time for each plane.
- They must not call back into the library, as that can deadlock. Copy the pixels and return.
- The pixels are only valid during the call. Alpha is straight, not premultiplied.
- In Rust, `OverlayBuffer` keeps the planes for a player that prefers to look when it draws.
- Redraw when the pictures change, even if size and place stay the same. A moved highlight changes nothing else.

**Pass input on.** Keys go to `Player::key` (`bd_user_input`). Pointer positions are pixels of the overlay plane, not
of the window.

- For BD-J menus use `Player::pointer_event` (`bodyjar_pointer_event`). Send down, move and up and bodyjar finds taps,
  swipes and long presses. Players that recognise gestures themselves send tap, pop-up and back. The menu
  reacts later: ask with `pointer_status`. The function returns nothing (0 in C) if no BD-J title runs.
- For HDMV menus use `pointer_move`, `pointer_press`, `pointer_release` or `tap`. They also work for BD-J, without the
  detailed result. libbluray's `bd_mouse_select` followed by `BD_VK_MOUSE_ACTIVATE` works for both.

**Before playing,** set the user's languages, country, region and age in the registers (`bd_set_player_setting`).
Give BD-J titles a folder for their settings and scores with `PlayerOptions::storage`. The C interface uses
`BLURAY_PLAYER_PERSISTENT_ROOT`, or `~/.local/share/bluray` like libbluray.

**Close** with `Player::close` (`bd_close`). Reads on other threads then fail. After it returns no callback runs.

Any thread may call, but C programs must not use a handle after `bd_close` started, except for calls already running.

## VLC: kobvlc and kobapp

[kobvlc](https://github.com/Kobbler-Media/kobvlc) builds libVLC for kobapp on Linux, Android and iOS, with VLC's own
Blu-ray plugin linked to bodyjar: as a static library, except on Android.

1. `bodyjar/build.sh <target> <prefix>` in kobvlc puts the headers, the library and a `libbluray.pc` into the prefix.
   For Android it takes the shared library from bodyjar's AAR (below), for the other targets it builds `libbluray.a`.
2. The Android and iOS builds pass that folder to VLC as `BLURAY_PREFIX`. A patch makes VLC's build take libbluray from
   there. The Linux build uses the `.pc` file.
3. `BODYJAR_VERSION` in `versions.env` says which release of bodyjar is used. `BODYJAR_SRC` points to a checkout
   instead.

kobvlc's README explains its patches. Some fix faults in VLC that only menus show, such as a display that
does not redraw a changed subpicture. One flags the current title as a menu while a menu is on screen, which is how
an app learns about it.

VLC uses libbluray's interface only. So a click reaches BD-J menus as mouse input and works, but swipes, results of
a tap and the video window of `bodyjar.h` are not used there.

[kobapp](https://github.com/Kobbler-Media/kobapp) plays a disc image with its menus. It starts VLC with `bluray-menu`, sends keys and
clicks to the disc while a menu shows, and reads the menu flag. Its `AGENTS.md` has the details.

## Targets

A static library needs no linker, so it builds for every target on any machine that has the Rust target installed:

```sh
rustup target add aarch64-linux-android
cargo rustc --release -p bodyjar-bluray --lib --crate-type staticlib --target aarch64-linux-android
```

| Target | Notes |
|---|---|
| `x86_64-unknown-linux-gnu` | Static: link with `-lgcc_s -lpthread -ldl -lm`. The shared library is named `libbluray.so.4` inside |
| `aarch64-linux-android`, `x86_64-linux-android`, `i686-linux-android` | Link with `-llog -ldl -lm` |
| `thumbv7neon-linux-androideabi` | For 32-bit ARM. Uses Android's own fast memory functions |
| `aarch64-apple-ios`, `aarch64-apple-ios-sim` | Static only without a Mac; a shared library needs Xcode |
| Windows | Not tried. Disc image files cannot be opened there: `LocalDiscSource` needs Unix |

### The Android package

```sh
android/build.sh             # every ABI, into target/android/maven
android/build.sh arm64       # just that one
android/publish.sh           # → the GitHub release v<VERSION>, with the AAR
```

`dev.kobbler.bodyjar:bodyjar-android` holds one `libbodyjar.so` per ABI. kobvlc and [kobmpv](https://github.com/Kobbler-Media/kobmpv)
link to it and depend on it, so an app with both players carries it once. The players then share what bodyjar keeps per
process: the hooks of `bd_register_file` and `bd_register_dir`, and the log's handler and mask. A hook must pass on paths
that are not its own. Bump `VERSION` in `android/version.env` for each release; the build needs the NDK it names.

`--profile ship` instead of `--release` gives a library a tenth smaller and takes twice as long to build. kobvlc uses it.

The Java heap reserves 256 MiB of address space on first use. Only the pages that are used cost memory.
