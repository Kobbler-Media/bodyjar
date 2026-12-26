use crate::driver::start;
use crate::support::harness;

const DRAWN: &[(&str, &str)] = &[
    (
        "icon normal",
        "
..........
..........
..RRRR....
..RRRR....
..RRRR....
..RRRR....
..........
..........",
    ),
    (
        "icon focused",
        "
WWWWWWWWWW
WWWWWWWWWW
WWGGGG..WW
WWGGGG..WW
WWGGGG..WW
WWGGGG..WW
WWWWWWWWWW
WWWWWWWWWW",
    ),
    (
        "icon actioned",
        "
..........
..........
..BBBB....
..BBBB....
..BBBB....
..BBBB....
..........
..........",
    ),
    (
        "icon disabled",
        "
WWWWWWWWWW
WWWWWWWWWW
WWGGGG..WW
WWGGGG..WW
WWGGGG..WW
WWGGGG..WW
WWWWWWWWWW
WWWWWWWWWW",
    ),
    (
        "icon filled",
        "
..........
..........
..BBRRRR..
..BBRRRR..
..BBRRRR..
..BBRRRR..
..........
..........",
    ),
    (
        "icon stretched",
        "
..........
..........
..RRRRRR..
..RRRRRR..
..RRRRRR..
..RRRRRR..
..........
..........",
    ),
    (
        "icon borderless",
        "
GGGGGGGGGG
GGGGGGGGGG
GGGGGGGGGG
GGGGGGGGGG
GGGGGGGGGG
GGGGGGGGGG
GGGGGGGGGG
GGGGGGGGGG",
    ),
    (
        "text filled",
        "
BBBB
BBBB
BBBB",
    ),
    (
        "range middle",
        "
WWWWWWWWWWWW
W...WWWW...W
W...WWWW...W
WWWWWWWWWWWW",
    ),
    (
        "range reversed",
        "
WWWWWWWWWWWW
W.......WWWW
W.......WWWW
WWWWWWWWWWWW",
    ),
    (
        "list top",
        "
WWWWWW
W....W
W.RR.W
W.RR.W
W....W
WWWWWW
WWWWWW
WWWWWW
WWGGWW
WWGGWW
WWWWWW
WWWWWW",
    ),
    (
        "list scrolled",
        "
WWWWWW
WWWWWW
WWGGWW
WWGGWW
WWWWWW
WWWWWW
......
......
..BB..
..BB..
......
......",
    ),
    (
        "entry idle",
        "
.....
.....
.....
.....",
    ),
    (
        "entry editing",
        "
W....
W....
W....
W....",
    ),
];

const LINES: &[&str] = &[
    "text 0,2 1,1 2,0",
    "lines 2,1",
    "opaque true",
    "hit -6 -5 -1 10",
    "scrolled 1",
    "list hit 1 2 -1 visible 2",
    "list size 6x18",
    "breaks 3,6",
    "caret 4 7 4",
    "icon size 8x8 8x8 8x8",
    "default size 34x8",
    "look refused true",
    "default look true false true",
];

#[test]
fn looks_draw_each_state_and_measure_their_content() {
    let h = start(harness(), "awt/LookXlet", "");
    let out = h.captured();
    let lines: Vec<&str> = out.lines().collect();
    let mut wrong = Vec::new();
    for (name, want) in DRAWN {
        let want: Vec<&str> = want.trim().lines().collect();
        let head = format!("== {name}");
        let at = lines.iter().position(|l| *l == head).expect(name) + 1;
        let got = &lines[at..(at + want.len()).min(lines.len())];
        if got != want {
            wrong.push(format!("{name}\n{}", got.join("\n")));
        }
    }
    wrong.extend(LINES.iter().filter(|l| !lines.contains(l)).map(|l| format!("missing {l}")));
    assert!(wrong.is_empty(), "{}\n---\n{out}", wrong.join("\n"));
}
