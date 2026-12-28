# Architecture

bodyjar sits between a disc and a video player. The player asks for bytes and gets a transport stream, events and
pictures of the menus. It decodes and shows the video, and tells bodyjar what is on screen. Everything the disc's
own programs do happens inside.

```
          disc image, folder, http, host callbacks
                         |
                     bdj-disc            files and control files
                         |
                     bdj-player          playlist to transport stream
                         |
  bdj-hdmv  --------  bodyjar  --------  bdj-platform      HDMV menus, Java menus
                         |                    |
                  bodyjar-bluray         bdj-corelib, bdj-vm, bdj-classfile, bdj-graphics
                         |
                      player
```

## How a disc plays

**Opening.** `bdj-disc` reads the UDF file system of an image, or an extracted folder, or files the host provides. It
parses the control files: `index.bdmv`, `MovieObject.bdmv`, the BDJO files, playlists and clip information. Images
are read through a block cache with read-ahead (`bdj-player/src/cache.rs`), as each read may be a network request.

**Titles.** `Player::play` starts the disc's first title. `Core` (`crates/bodyjar/src/core`) runs one title at a
time. A title is HDMV or BD-J:

- An **HDMV** title is a list of simple commands. `bdj-hdmv` runs them. It also decodes the menu's pictures and
  buttons from the stream, and asks for playlists, seeks and other titles by returning events.
- A **BD-J** title is one or more Java programs in JAR files. The title manager (`bdj-platform/src/titles`) loads
  them, starts them, and stops the ones the next title does not keep. They ask the player for things through the
  `Navigator` trait, which `crates/bodyjar/src/java/navigator.rs` implements.

Both kinds use one reader and one set of player registers, so they can start each other.

**Reading.** `PlaylistReader` in `bdj-player` turns a playlist into 192-byte packets. It follows play items, angles
and stills, and puts events between the packets. Menu and subtitle packets are also collected on the side for
`bdj-hdmv`. `Player::read` returns either data or one event. An event applies to the data after it.

## The clock

The player reads ahead of what it shows, often by seconds. Menus have to follow the screen, not the reader. So the
player reports the timestamp on screen with `Player::set_position`, or `bd_set_scr` in C.

`crates/bodyjar/src/clock.rs` splits the stream into stretches with continuous timestamps. A report decides which
stretch is on screen. Menu pages, subtitles and playlist marks wait in a queue until their time is shown. If
everything was read and the reports stand still, the last picture counts as shown.

A player that never reports a position is taken to show what it read last. Then menus can come early.

## Threads and locks

| Thread | What it does |
|---|---|
| The player's | Any thread may call `Player`. The calls share one lock on `Core` |
| `bodyjar-java` | Starts and stops BD-J titles, delivers events to them, and moves menus and timers on every 10 ms |
| Java threads | One system thread each, started by the disc's programs and the platform |
| `bodyjar-overlay` | Puts a BD-J title's picture together again when the film moves, shrinks or ends |
| `pointer` | Turns touch and mouse input into what a Java menu understands |
| `bodyjar-io` | Reads an image, so that closing never waits for a stalled read |
| Read-ahead | Two by default, fetching what a sequential reader will want next |

The BD-J threads start with the first BD-J title. A disc with HDMV menus only never has them.

- Calls into `Player` do not wait for a disc's program. Events for it go into a queue. The exceptions are
  `pointer_targets`, which asks the running program, and `close`.
- `bodyjar-java` only tries the `Core` lock for its regular tick, as a read may hold it for as long as the disc takes.
- Overlay callbacks run while locks are held, on whichever thread made the change. They must not call the player.
- The lock on the drawing state (`GuiState`) is a leaf. Code reads or changes the state and releases the lock before it
  calls Java or locks an image.
- `close` fails reads in progress and stops the Java title. A program that does not stop within two seconds is left
  to end by itself. It can no longer reach the player.

## The Java interpreter

`bdj-vm` loads class files, links them and runs them. There is no compiler to machine code. It has two tiers with
the same results:

- The **fast tier** (`src/fast`) translates a method once, from stack code to register operations. An operation
  rewrites itself when it first resolves a field or method.
- The **checked tier** (`src/interp.rs`) runs the original code step by step. It takes the methods whose types the
  translator cannot prove, and defines every error.

Memory is one block of up to 256 MiB, reserved at once and used page by page. Objects never move. The collector stops all
threads, marks what is reachable and frees the rest. Rust code holds Java objects through 32-bit handles that notice
when their object is gone. Each thread also keeps a list of the references its Rust code got, which keeps those
objects alive until the native method returns. Host code and loops over many objects end such a list earlier with
`Machine::local_frame`.

Only one Java thread uses the heap at a time. The others wait in line, and a running thread hands over at safe points
after half a millisecond. Threads that sleep, wait or block in a native call let go of the heap.

Each program loads its classes in a scope of its own, so they can be unloaded when it ends.

The Java library is written in Rust (`bdj-corelib`, `bdj-platform`), and partly in Java. The Java sources are under
`crates/*/java/src`. Their class files are committed next to them, so a build needs no JDK.

## Drawing

**HDMV menus and subtitles** are drawn by `bdj-hdmv` onto canvases.

**BD-J** draws with `java.awt` and HAVi. `bdj-platform/src/awt2d` has the pixel operations and `src/gui` the state:
component tree, focus, damage and event queues. Programs draw into one plane of 1920x1080 pixels unless they ask for
another size. Changes are collected and shown when the program says so, or when it has been quiet for 40 ms, and
after 120 ms at the latest. Fonts come from the disc or from the four Liberation fonts in `bdj-graphics`.

A program can also set a background picture. The film covers it, so it is drawn below the graphics only where no film
shows: around a shrunk film, or everywhere while none plays (`crates/bodyjar/src/java/plane.rs`). A shrunk film counts
only if the player says that it moves the film.

Both end in an `OverlaySink` with three planes: subtitles, HDMV menu and Java. A frame has the whole plane as ARGB
pixels and a list of changed rectangles. `bodyjar-bluray` turns that into libbluray's two callbacks: run-length
encoded YCbCr for HDMV and subtitles, ARGB for BD-J.

## Touch

HDMV menus list their buttons with positions, so a tap activates the button under it.

BD-J menus are pictures. Most only know the arrow keys. `bdj-platform/src/pointer` decides for each event:

1. If the program listens for the mouse at that point, it gets mouse events.
2. If there is a HAVi widget, it gets the focus and then ENTER.
3. Otherwise the highlight is **steered** to the tapped point with arrow keys (`pointer/steer`).

Steering is a loop. It presses an arrow and compares the plane before and after, in tiles of 4x4 pixels. What looks
one way in one view and another way in all others is the highlighted item. This repeats until the item at the tapped
point has the highlight. Only then does ENTER follow. If there is nothing to select, or it cannot tell where the
highlight is, it puts the highlight back and presses nothing. The head of an arrow drawn at the end of a row is an
exception: if the arrow key towards it turns the row to its next items, that is what a tap on it does. Heads are small,
so a tap on nothing right beside one is taken for a tap on it (`steer/finger.rs`).

The pages and what each arrow does there are remembered while the disc is open, so later taps go straight to their
item. The time the menu takes to react is learned too. It decides how long to wait for the next change.

The keys of a remote may come in between. They can open, close and leave pages unseen, so what the last tap expected is
dropped then, and the picture alone tells where the highlight is. It counts as a known page only if nothing but the
highlight differs. A page that is just similar is learned anew. The popup key closes a page only if the page it was
opened from is still drawn behind it. If keys make the menu ask for another title, the tap ends.

A swipe becomes arrow keys. A long press or a second finger opens the pop-up menu, and so does a swipe from the left
edge, because discs have no key for going back. A tap ends early when newer input arrives, and gives
up in time to put the highlight back within eight seconds. The newer tap first waits for what the last key did, because
the picture is out of date until then. It is dropped if the page it was meant for is gone.
