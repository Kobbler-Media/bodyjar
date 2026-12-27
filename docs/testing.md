# Testing

```sh
scripts/check.sh
```

This fails if a file has a path of somebody's own machine in it. Then it builds the workspace, runs clippy with
warnings as errors, and runs all tests that need nothing but Rust and a C compiler. Its last step is the stress run
below.

Tests that need more are marked `#[ignore]` with the reason.

## Stress run

```sh
scripts/stress.sh
BODYJAR_VM_COLLECT_ALWAYS=1 cargo test -p bdj-platform --test handle_rooting
```

The script repeats the tests of the VM, the class library and the platform with a garbage collection at every
safepoint. That finds references that nothing keeps alive. It takes about five minutes. The variable does the same
for one test, and only works in debug builds.

## Test discs

`tools/test-discs` builds 31 small discs that are free to use, with HDMV and BD-J menus.
[test-discs.md](test-discs.md) says how to build them and what they cover. Then:

```sh
cargo test --release -p bodyjar --test conformance -- --ignored --nocapture
DISCS=hdmv-popup,bdj-havi cargo test --release -p bodyjar --test conformance -- --ignored --nocapture
cargo test --release -p bodyjar --test host_clock --test menu_events --test mixed_titles --test teardown \
    --test pausing --test top_menu --test touch_discs --test video_window -- --ignored
cargo test --release -p bodyjar-bluray -- --ignored
```

`conformance` plays every disc by its script and compares events, printed lines and pictures with the manifest. The
other tests cover touch, pausing, closing, late video, when the top menu can be called and changes between HDMV and
BD-J titles. `BODYJAR_TEST_DISCS` names the folder if the discs are not in the default place.

## Real discs

These tests need the image of one particular commercial disc, decrypted, and take minutes. They cannot be shared, as
the disc cannot be. `BODYJAR_DISC_ISO` names the image. Without it they fail and say so.

```sh
export BODYJAR_DISC_ISO=/path/to/disc.iso
cargo test -p bdj-disc --test manual_disc --test manual_jar -- --ignored
cargo test -p bdj-hdmv --test router -- --ignored
cargo test --release -p bdj-player --test real_disc -- --ignored
cargo test --release -p bodyjar --test real_disc -- --ignored --nocapture
cargo test --release -p bodyjar --test touch_real_disc -- --ignored --nocapture --test-threads=1
```

The `bdj-player` test also needs libbluray with its headers, a C compiler and ffmpeg. Many expected numbers belong to
that disc, so with another image some of these fail. `touch_real_disc` taps at random places of the menus and checks that the wrong item is never selected. Its
`mixed` test presses random keys of a remote between taps on every item, over the main menu and the film, and counts
hits, misses and wrong picks by what the disc did. It reads as fast as it can, as fast as a player shows it, and in bursts
like a player with buffers. `orders` repeats sequences that went wrong on a phone.

## Comparison with libbluray

- `tools/test-discs/build.py --verify --library target/release/libbluray.so` plays the test discs through the C
  interface and compares with what libbluray did.
- `tools/hdmv-diff` makes random HDMV discs and runs them through `bdj-hdmv` and libbluray side by side. It needs
  libbluray's source. See its [README](../tools/hdmv-diff/README.md).
- `crates/bdj-platform/tests/api` compares the Java classes and members with lists of what discs may expect. What is
  left out is in `missing.txt` and the `java-missing-*.txt` files, with reasons. The test fails when they are wrong.

## Fuzzing

```sh
cargo test --release -p bdj-vm --test fuzz -- --ignored
STEER_SEEDS=500 cargo test --release -p bdj-platform --lib steer
```

The first feeds damaged class files to the interpreter. It uses fixed changes, not random ones, and takes long. Each
must end in an error or a result, never in a panic or an endless loop. The second plays touch steering against
simulated menus, 25 layouts each without the variable.

## Benchmarks

```sh
scripts/bench-vs-jvm/run.sh                            # start-up time and memory, against a Java VM
scripts/bench-vs-jvm/run.sh suite                      # single operations
cargo test --release -p bdj-vm --test bench -- --ignored --nocapture
cargo test --release -p bdj --test frame_budget -- --ignored --nocapture
cargo test --release -p bdj-platform --test awt2d_timing -- --ignored --nocapture
```

The first two need a JDK that still compiles for Java 8. For single operations the Java VM runs
with `-Xint`, without its compiler, as bodyjar has none either.

## Reference frames

`tests/frames` has pictures of three test menus. One is compared by a test. See its
[README](../tests/frames/README.md) for how to check and replace them.

## Java test programs

The `.class` files of the test programs are committed, so tests need no JDK. After a change to a `.java` file, run the
`gen.sh` next to it.

## Looking into a problem

These environment variables make the engine print to standard error:

| Variable | Prints |
|---|---|
| `BDJ_FAULT_TRACE` | Java exceptions as they are thrown |
| `BODYJAR_CATCH_DEBUG` | Where each exception is caught |
| `BODYJAR_VM_SAMPLE_STACK` | Now and then, what each Java thread runs |
| `BODYJAR_VM_TRACE_FILES` | Files a program opens |
| `BODYJAR_GC_STATS` | The number and cost of collections, at the end of each Java thread |

The C interface prints errors only, unless `BD_DEBUG_MASK` or `bd_set_debug_mask` asks for more: 0x40 for
information and 0x2000 for what the disc's programs print. With `BDJ_REG_TRACE` set, the information includes the
player registers that programs read and write.
