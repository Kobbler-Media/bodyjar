//! Compares bdj-hdmv with libbluray on random discs. See README.md.

mod disc;
mod files;
mod rng;
#[allow(dead_code)]
#[path = "../../../crates/bdj-hdmv/tests/support/mod.rs"]
mod support;

use std::fmt::Write as _;
use std::path::Path;
use std::process::Command;

use bdj_disc::bdmv::HdmvCommand;
use bdj_hdmv::ig::ColorMatrix;
use bdj_hdmv::registers::psr;
use bdj_hdmv::{HdmvSession, IgTiming, Key, PlayFrom, SessionEvent};

use disc::{Disc, Flavour, HEIGHT, WIDTH};
use rng::Rng;
use support::disc::{hdmv, index};

const STEPS: usize = 60;
const PLANE_BYTES: usize = WIDTH as usize * HEIGHT as usize * 4;
const PSRS: [u32; 15] = [0, 1, 2, 3, 4, 6, 10, 11, 14, 22, 36, 38, 42, 43, 103];

/// State after one script line.
struct Snapshot {
    text: String,
    plane: Vec<u32>,
}

struct Run<'a> {
    disc: &'a Disc,
    session: HdmvSession,
    now: i64,
    script: String,
    snapshots: Vec<Snapshot>,
    /// The playlist the disc asked for, until its menu is fed.
    opening: Option<u32>,
    playing: bool,
    /// Reached something the oracle does differently.
    over: bool,
}

impl Run<'_> {
    fn step<T>(&mut self, line: String, act: impl FnOnce(&mut HdmvSession) -> T) {
        act(&mut self.session);
        self.script += &line;
        self.script.push('\n');
        self.snapshot();
    }

    fn snapshot(&mut self) {
        let (mut events, mut sounds) = (String::new(), String::new());
        for event in self.session.take_events() {
            let _ = match event {
                SessionEvent::PlayPlaylist { playlist, from } => {
                    self.opening = Some(playlist);
                    self.playing = true;
                    match from {
                        PlayFrom::Start => write!(events, " play:{playlist}"),
                        PlayFrom::PlayItem(n) => write!(events, " play:{playlist}:item{n}"),
                        PlayFrom::Mark(n) => write!(events, " play:{playlist}:mark{n}"),
                        PlayFrom::Resume { .. } => {
                            self.over = true;
                            write!(events, " resume:{playlist}")
                        }
                    }
                }
                SessionEvent::StopPlaylist => {
                    self.playing = false;
                    write!(events, " stop")
                }
                SessionEvent::SeekPlayItem(n) => write!(events, " item{n}"),
                SessionEvent::SeekMark(n) => write!(events, " mark{n}"),
                SessionEvent::Still(on) => write!(events, " still{}", u8::from(on)),
                SessionEvent::SoundEffect(n) => write!(sounds, " {n}"),
                SessionEvent::ObjectEnded => {
                    self.playing = false;
                    self.over = true;
                    Ok(())
                }
                _ => Ok(()),
            };
        }
        let mut text = format!("events{events} sounds{sounds} psr");
        let regs = self.session.registers();
        PSRS.iter().for_each(|&r| write!(text, " {:x}", regs.psr_read(r)).unwrap());
        text += " gpr";
        (0..8).for_each(|r| write!(text, " {:x}", regs.gpr_read(r)).unwrap());
        let canvas = self.session.canvas();
        let mut plane = canvas.pixels().to_vec();
        plane.resize(PLANE_BYTES / 4, 0);
        self.snapshots.push(Snapshot { text, plane });
    }

    fn wait(&mut self, ticks: i64) {
        let from = self.now;
        self.now += ticks;
        self.step(format!("time {ticks}"), |s| {
            for t in (from..from + ticks).step_by(500).skip(1).chain([from + ticks]) {
                s.tick(t, None);
            }
        });
    }

    /// One random action, avoiding the documented differences.
    fn act(&mut self, rng: &mut Rng) {
        if let Some(playlist) = self.opening.take() {
            let payloads = self.disc.menus[playlist as usize].payloads();
            self.step(format!("feed {playlist}"), |s| {
                s.begin_ig_stream(IgTiming::Immediate);
                payloads.iter().for_each(|p| s.feed_ig(p, 0));
            });
            return;
        }
        let buttons = self.session.buttons();
        let selected = self.session.registers().psr_read(psr::SELECTED_BUTTON);
        let page = self.session.registers().psr_read(psr::MENU_PAGE) as u8;
        let playlist = self.session.registers().psr_read(psr::PLAYLIST) as usize;
        let page = self.disc.menus[playlist].composition.page(page).cloned();
        let button = page.as_ref().and_then(|p| p.button(selected as u16)).map(|(_, b)| b.clone());
        match rng.below(20) {
            0 => {
                self.playing = false;
                self.step("end".into(), HdmvSession::on_playlist_end);
            }
            1 | 2 => self.step("key 11".into(), |s| s.key(Key::Popup)),
            3 => {
                let n = rng.below(10) as u8;
                self.step(format!("key {n}"), |s| s.key(Key::Digit(n)));
            }
            4..8 => self.wait(i64::from(rng.range(4, 30)) * 1000),
            8..11 => {
                let (x, y) = (rng.below(WIDTH.into()), rng.below(HEIGHT.into()));
                self.step(format!("mouse {x} {y}"), |s| s.select_at(x, y));
            }
            11..16 => {
                let Some(button) = button else { return };
                let (key, code, target) = rng.pick(&[
                    (Key::Up, 12, button.up),
                    (Key::Down, 13, button.down),
                    (Key::Left, 14, button.left),
                    (Key::Right, 15, button.right),
                ]);
                if buttons.iter().any(|b| b.id == target) {
                    self.step(format!("key {code}"), |s| s.key(key));
                }
            }
            _ if button.is_some_and(|b| b.auto_action) => {}
            _ => self.step("key 16".into(), |s| s.key(Key::Enter)),
        }
    }
}

fn play(disc: &Disc, rng: &mut Rng) -> (String, Vec<Snapshot>) {
    let index = index(hdmv(0), hdmv(1), vec![hdmv(0), hdmv(1), hdmv(2)]);
    let session = HdmvSession::new(index, disc.movie.clone());
    let mut run = Run {
        disc,
        session,
        now: 0,
        script: String::new(),
        snapshots: Vec::new(),
        opening: None,
        playing: false,
        over: false,
    };
    run.step("first".into(), |s| s.play_first().unwrap());
    for _ in 0..STEPS {
        if run.over || !run.playing {
            break;
        }
        run.act(rng);
        // Lets the activated look, and any one-shot animation, finish.
        run.wait(if disc.flavour == Flavour::Animations { 40_000 } else { 4000 });
    }
    (run.script, run.snapshots)
}

fn oracle(dir: &Path, disc: &Disc, script: &str) -> Vec<Snapshot> {
    std::fs::create_dir_all(dir.join("BDMV")).unwrap();
    std::fs::write(dir.join("BDMV/MovieObject.bdmv"), files::movie_object_file(&disc.movie)).unwrap();
    for (i, menu) in disc.menus.iter().enumerate() {
        let stream = files::transport_stream(&menu.payloads());
        std::fs::write(dir.join(format!("{i:05}.m2ts")), stream).unwrap();
    }
    std::fs::write(dir.join("script.txt"), script).unwrap();
    let log = dir.join("oracle.log");
    let status = Command::new(env!("ORACLE"))
        .env("BD_DEBUG_MASK", "0")
        .args([dir, &dir.join("script.txt"), &log])
        .status()
        .expect("the oracle runs");
    assert!(status.success(), "the oracle failed: {status}");

    let data = std::fs::read(log).unwrap();
    let mut rest = &data[..];
    let mut out = Vec::new();
    while let Some(end) = rest.iter().position(|&b| b == b'\n') {
        let text = String::from_utf8(rest[..end].to_vec()).unwrap();
        let (plane, tail) = rest[end + 1..].split_at(PLANE_BYTES);
        let pixel = |p: &[u8]| {
            let [cb, cr, y, alpha] = [p[0], p[1], p[2], p[3]];
            match alpha {
                0 => 0,
                _ => u32::from(alpha) << 24 | ColorMatrix::Bt601.to_rgb(y, cb, cr),
            }
        };
        out.push(Snapshot { text, plane: plane.chunks(4).map(pixel).collect() });
        rest = tail;
    }
    out
}

/// Describes the first difference.
fn compare(script: &str, ours: &[Snapshot], theirs: &[Snapshot], flavour: Flavour) -> Option<String> {
    assert_eq!(ours.len(), theirs.len());
    for (i, ((line, a), b)) in script.lines().zip(ours).zip(theirs).enumerate() {
        if a.text != b.text {
            return Some(format!("step {i} ({line}):\n  bdj-hdmv  {}\n  libbluray {}", a.text, b.text));
        }
        // The two show an activated button, or a running animation, for a
        // different time.
        let settled = match flavour {
            Flavour::Mixed => false,
            Flavour::Animations => line == "time 40000",
            _ => line.starts_with("time"),
        };
        if let Some(at) = a.plane.iter().zip(&b.plane).position(|(a, b)| a != b).filter(|_| settled) {
            let (x, y) = (at % WIDTH as usize, at / WIDTH as usize);
            return Some(format!(
                "step {i} ({line}): pixel {x},{y} is {:08x}, libbluray has {:08x}",
                a.plane[at], b.plane[at]
            ));
        }
    }
    None
}

fn describe(disc: &Disc) {
    let command = |c: &HdmvCommand| {
        let operand = |imm, v| if imm { format!("#{v:x}") } else { format!("r{v:x}") };
        let opt = c.branch | c.compare | c.set;
        let (dst, src) = (operand(c.dst_is_value, c.dst), operand(c.src_is_value, c.src));
        format!("[{}.{}.{opt} {dst} {src}]", c.group, c.subgroup)
    };
    let program = |commands: &[HdmvCommand]| commands.iter().map(command).collect::<String>();
    for (i, object) in disc.movie.objects.iter().enumerate() {
        println!("object {i}: {}", program(&object.commands));
    }
    for (i, menu) in disc.menus.iter().enumerate() {
        println!("menu {i} {:?}", menu.composition.ui_model);
        for page in &menu.composition.pages {
            println!(" page {} default {} palette {}", page.id, page.default_selected, page.palette);
            println!("  effects in {:?} out {:?}", page.in_effects, page.out_effects);
            for bog in &page.bogs {
                println!("  group, enabled {}", bog.default_valid);
                for b in &bog.buttons {
                    println!(
                        "   {} at {},{} auto {} looks {}-{} {}-{} {} {}",
                        b.id, b.x, b.y, b.auto_action, b.normal.first, b.normal.last,
                        b.selected.first, b.selected.last, b.activated.first, program(&b.commands)
                    );
                }
            }
        }
        let sizes: Vec<_> = menu.bitmaps.iter().map(|b| (b.id, b.width, b.height)).collect();
        println!(" bitmaps {sizes:?}");
    }
}

fn main() {
    let mut args = std::env::args().skip(1).map(|a| a.parse::<u64>().expect("a number"));
    let (count, first) = (args.next().unwrap_or(500), args.next().unwrap_or(0));
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/hdmv-diff");
    let (mut steps, mut lit, mut failures) = (0, 0, 0);
    for seed in first..first + count {
        let mut rng = Rng::new(seed);
        let disc = Disc::random(&mut rng);
        let (script, ours) = play(&disc, &mut rng);
        let theirs = oracle(&dir, &disc, &script);
        steps += ours.len();
        lit += ours.iter().filter(|s| s.plane.iter().any(|&p| p != 0)).count();
        if let Some(difference) = compare(&script, &ours, &theirs, disc.flavour) {
            println!("seed {seed}: {difference}");
            if count == 1 {
                describe(&disc);
            }
            failures += 1;
            if failures == 5 {
                break;
            }
        }
    }
    println!("{count} discs, {steps} steps ({lit} with a menu on screen), {failures} mismatches");
    std::process::exit(i32::from(failures > 0));
}
