# Reference frames

Pictures of test menus, as `bdj-platform` draws them.

| Frame | Shows | Made by |
|---|---|---|
| `text-menu.png` | Title, three text buttons, an icon | `--test drawing_compositor rewrite_the_text_menu_frame` |
| `image-menu.png` | An icon from a PNG, a button from a JPEG | `--test drawing_image rewrite_the_image_menu_frame` |
| `acceptance-scene.png` | Text, buttons and pictures, with the focus on the last button | `--test drawing_acceptance rewrite_the_acceptance_frame` |

The test `committed_frame_reproduces` in `drawing_acceptance` draws the last one again and compares every pixel.
`verify_frames.py` checks all three without the engine: focus rings, text and pictures in the right places, and
the checksums in [manifest.md](manifest.md).

```sh
python3 tests/frames/verify_frames.py          # all
python3 tests/frames/verify_frames.py text     # those whose name starts so
```

To replace a frame after a wanted change, draw it again, look at it, and put its new checksum into the manifest:

```sh
cargo test --release -p bdj-platform --test drawing_acceptance rewrite_the_acceptance_frame -- --ignored --nocapture
sha256sum tests/frames/acceptance-scene.png
```
