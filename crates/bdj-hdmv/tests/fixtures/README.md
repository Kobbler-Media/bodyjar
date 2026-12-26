# HDMV fixtures

The control files of a small made-up disc and what libbluray's HDMV machine did with them. `tests/router.rs` runs the
same files and compares every step.

- `index.bdmv`, `MovieObject.bdmv`: written by `gen/router.py`. First play and top menu are object 0, title 4 is
  object 2, title 3 is a BD-J title.
- `gt-first-play.trace`: 430 commands from first play to title 3.
- `gt-top-menu.trace`: 56 commands from the top menu to title 3.

## Trace format

One entry per line, numbers in hex unless noted. Lines with `#` are comments.

| Line | Meaning |
|---|---|
| `W <register> <value>` | libbluray sets a register when a title starts. Added by `normalize.py`; not in the log |
| `J <object>` | Jump to an object (decimal) |
| `T <title>` | Jump to a title (decimal) |
| `S <object> <pc> <dst> <src> <text>` | One command: object and position in decimal, the two operands, libbluray's text |
| `R <old> <new>` | The command changed the value of its first operand |
| `Rs <old> <new>` | The same for the second operand |

## Making them again

`gen/gen.sh` writes the disc and both traces. It needs Python, a C compiler and libbluray 1.5.1 with its headers.
