use crate::support::{harness, section};

const PICTURES: &[(&str, &str)] = &[
    (
        "rects",
        "\
............
.RRR..RRRRR.
.RRR..R...R.
......R...R.
......RRRRR.
B...........
.B..........
BBBBBB......
",
    ),
    (
        "clip",
        "\
............
..RRRR......
..RGGR......
..RGGR......
............
............
..........BB
..........BB
0,0,4,3
",
    ),
    (
        "images",
        "\
RGB.RGB.RGB.
WK..WKG.WK..
............
BGR.WK..G...
.KW.RGB.K...
............
............
............
",
    ),
    (
        "composites",
        "\
RRRRRRRRRRRR
R..RbbRRRRRR
R..RbbRRRRRR
RRRRRRRRRRRR
.......bb...
.......bb...
hhh.........
............
0.5 true
",
    ),
    (
        "polygons",
        "\
RRRRR..BBBBB
RRRR....B..B
RRR......B.B
RR........BB
R..........B
............
.......GGGGG
...........G
",
    ),
    (
        "clear",
        "\
WWW.........
WKW..K......
WWW.........
............
............
............
............
............
",
    ),
];

#[test]
fn drawing_families_match_hand_drawn_pictures() {
    let mut h = harness();
    if let Err(e) = h.machine.invoke_static("awt/Draw", "run", "()V", &[]) {
        panic!("{e:?}\n{}", h.captured());
    }
    let out = h.captured();
    for (name, want) in PICTURES {
        assert_eq!(section(&out, name), *want, "{name}");
    }
    let scaled = section(&out, "scaled");
    assert!(scaled.starts_with("RRRRBBBB....\nRRRRBBBB....\n....."), "{scaled}");
    assert!(out.contains("true true\nrgb ff000000\nfault\n"), "{out}");
}
