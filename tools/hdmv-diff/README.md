# hdmv-diff

Generates random HDMV discs (movie objects plus IG menus), drives them with
random input through `bdj-hdmv` and through libbluray's own VM and graphics
controller, and compares registers, player events and the menu plane after
every step.

    LIBBLURAY_SRC=/path/to/thirdparty/libbluray cargo run --release -- 2000

The arguments are the number of discs and the first seed. A mismatch prints the
seed and step, and leaves the disc and both logs in `target/hdmv-diff/`.

`build.rs` compiles `oracle.c` with the vendored libbluray sources into a
separate executable. Nothing of libbluray is linked into the Rust side.

## Left out on purpose

The generator avoids inputs where `bdj-hdmv` differs by design:

- RESUME continues right after the CALL. libbluray skips one command, so every
  generated CALL is followed by a NOP.
- An arrow key whose target button is disabled reaches the enabled button of
  that overlap group. libbluray selects the invisible button.
- libbluray does not reopen the saved page after RESUME, so a disc ends there.
- Several activated-state frames delay the commands; libbluray runs them at
  once and blocks input during any one-shot animation.
- ENABLE_BUTTON comes last in a program. libbluray defers selecting a button
  that takes over the selected group, and marks the wait in bit 16 of PSR10. A
  later page or title change then no longer recognises the button number.
- Enter on a selected auto-action button runs its commands once. libbluray runs
  them again as an auto action.
- libbluray plays no sound when a number key selects a button.
- The navigation timer and the composition and selection timeouts, which
  libbluray does not implement.
