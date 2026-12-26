use std::sync::Arc;

use bdj_graphics::font::FontDb;
use bdj_platform::bluray::vfs::PlatformVfs;

use crate::driver;
use crate::support::harness;

const SANS: &[u8] = include_bytes!("../../../bdj-graphics/fonts/LiberationSans-Regular.ttf");
const BOLD: &[u8] = include_bytes!("../../../bdj-graphics/fonts/LiberationSans-Bold.ttf");
const MONO: &[u8] = include_bytes!("../../../bdj-graphics/fonts/LiberationMono-Regular.ttf");

const INDEX: &str = r#"<?xml version="1.0" encoding="UTF-16"?>
<!DOCTYPE fontdirectory PUBLIC "-//DVB//DTD Font Directory 1.0//EN" "fontdirectory-1-0.dtd">
<FontDirectory>
  <!-- <font><name>Body</name><filename>gone.otf</filename></font> -->
  <Font>
    <Name> Body </Name><name>Liberation Mono</name><fontformat>OTF</fontformat>
    <filename>00001.ttc</filename><style>PLAIN</style><style>BOLD</style><size min="20"/>
  </Font>
  <font><name>Body</name><name>R&amp;D</name><filename>00002.otf</filename><size max="19"/></font>
</FontDirectory>"#;

fn collection(fonts: &[&[u8]]) -> Vec<u8> {
    let mut out = [&b"ttcf\0\x01\0\0"[..], &(fonts.len() as u32).to_be_bytes()].concat();
    let mut base = out.len() + 4 * fonts.len();
    let mut bodies = Vec::new();
    for font in fonts {
        out.extend((base as u32).to_be_bytes());
        let mut font = font.to_vec();
        for record in 0..usize::from(u16::from_be_bytes([font[4], font[5]])) {
            let at = &mut font[20 + record * 16..][..4];
            let offset = u32::from_be_bytes((&*at).try_into().expect("an offset"));
            at.copy_from_slice(&(offset + base as u32).to_be_bytes());
        }
        base += font.len();
        bodies.extend(font);
    }
    out.extend(bodies);
    out
}

#[test]
fn factories_pick_faces_from_the_directory_and_from_collections() {
    let mut h = harness();
    let disc = bdj_vm::MemoryVfs::new();
    let index = format!("\u{feff}{INDEX}").encode_utf16().flat_map(u16::to_le_bytes).collect();
    disc.insert("/bd/BDMV/AUXDATA/dvb.fontindex", index);
    disc.insert("/bd/BDMV/AUXDATA/00001.ttc", collection(&[SANS, BOLD, MONO]));
    disc.insert("/bd/BDMV/AUXDATA/00002.otf", MONO.to_vec());
    h.set_platform_vfs(Arc::new(PlatformVfs::new(Arc::new(disc))));
    h.machine.set_property("bluray.vfs.root".to_string(), "/bd".to_string());
    let h = driver::start(h, "awt/FontXlet", "");
    let out = h.captured();

    let mut db = FontDb::new();
    let mut width = |family, style, size| {
        let face = db.face(family, style);
        db.string_advance(&face, size, "Width").to_string()
    };
    let (sans, bold, mono) = ("Liberation Sans", "Liberation Sans Bold", "Liberation Mono");
    let none = String::from("none");
    for (request, expected) in [
        ("disc Body 0 40", width(sans, 0, 40)),
        ("disc Body 1 40", width(sans, 1, 40)),
        ("disc Body 0 10", width(mono, 0, 10)),
        ("disc Body 2 40", width(mono, 0, 40)),
        ("disc R&D 0 40", width(mono, 0, 40)),
        ("disc Liberation Mono 0 40", width(mono, 0, 40)),
        ("disc Liberation Sans 1 40", none.clone()),
        ("file Body 0 40", none.clone()),
        ("file Liberation Mono 0 40", width(mono, 0, 40)),
        ("file Liberation Sans 1 40", width(sans, 1, 40)),
        ("file Liberation Sans 2 40", none),
        (&format!("file {bold} 0 40"), width(sans, 1, 40)),
    ] {
        let line = format!("{request}: {expected}");
        assert!(out.lines().any(|l| l == line), "no {line:?} in:\n{out}{:?}", h.drain_log());
    }
}

#[test]
fn fonts_are_derived_and_read_from_streams() {
    let mut h = harness();
    let disc = bdj_vm::MemoryVfs::new();
    disc.insert("/bd/fonts.ttc", collection(&[SANS, BOLD]));
    disc.insert("/bd/mono.ttf", MONO.to_vec());
    h.set_platform_vfs(Arc::new(PlatformVfs::new(Arc::new(disc))));
    if let Err(e) = h.machine.invoke_static("awt/FontMembers", "run", "()V", &[]) {
        panic!("{e:?}\n{}", h.captured());
    }

    let mut db = FontDb::new();
    let mut width = |family, style, size| {
        let face = db.face(family, style);
        db.string_advance(&face, size, "Width")
    };
    let sans = "Liberation Sans";
    let want = [
        format!("plain Dialog/Dialog.plain/Dialog.plain 0 20 20.0 {}", width(sans, 0, 20)),
        format!("bold Dialog/Dialog.bold/Dialog.bold 1 20 20.0 {}", width(sans, 1, 20)),
        format!("size Dialog/Dialog.plain/Dialog.plain 0 30 29.6 {}", width(sans, 0, 30)),
        format!("both Dialog/Dialog.bold/Dialog.bold 1 40 40.0 {}", width(sans, 1, 40)),
        format!("named Liberation Mono/Liberation Mono/LiberationMono 0 10 10.0 {}", width("Liberation Mono", 0, 10)),
        "equal truefalsetruejava.awt.Font[family=Dialog,name=Dialog,style=plain,size=20]".into(),
        format!("read {sans}/{sans}/LiberationSans 0 1 1.0 {}", width(sans, 0, 1)),
        format!("read bold {sans}/{sans} Bold/LiberationSans-Bold 1 40 40.0 {}", width(sans, 1, 40)),
        format!("read italic {sans}/{sans}/LiberationSans 2 40 40.0 {}", width(sans, 0, 40)),
        format!("file Liberation Mono/Liberation Mono/LiberationMono 0 10 10.0 {}", width("Liberation Mono", 0, 10)),
        "broken".into(),
        "format font format not recognized".into(),
        "glyphs truefalse2-12true0Dialog".into(),
        "fonts 51java.awt.Point[x=960,y=540]false".into(),
        "images 12".into(),
        "ink true different 0".into(),
    ];
    assert_eq!(h.captured().lines().collect::<Vec<_>>(), want);
}
