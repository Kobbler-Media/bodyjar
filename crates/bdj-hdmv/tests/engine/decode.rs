use bdj_hdmv::ig::{
    Assembler, ColorMatrix, CompositionObject, CompositionState, Decoded, DisplaySet, Effect,
    IgError, UiModel,
};
use bdj_hdmv::uo::{UoMask, UserOp};
use bdj_hdmv::Rect;

use crate::support::ig::{self, Author, Bitmap};
use crate::support::cmd;

fn decode(assembler: &mut Assembler, author: &Author, pts: i64) -> Decoded {
    let mut all = Decoded::default();
    for payload in author.payloads() {
        let d = assembler.push(&payload, pts);
        all.sets.extend(d.sets);
        all.errors.extend(d.errors);
    }
    all
}

fn one(mut decoded: Decoded) -> DisplaySet {
    assert_eq!(decoded.errors, []);
    assert_eq!(decoded.sets.len(), 1);
    decoded.sets.remove(0)
}

fn author() -> Author {
    Author {
        composition: ig::composition(vec![ig::page(0, vec![ig::button(1, 5, 6)])]),
        palettes: vec![(0, vec![[1, 235, 128, 128, 255]])],
        bitmaps: vec![Bitmap::solid(1, 4, 4, 1)],
    }
}

#[test]
fn every_composition_field_survives_the_wire() {
    let mut button = ig::button(0x1234, 100, 200);
    button.numeric = 42;
    button.auto_action = true;
    (button.up, button.down, button.left, button.right) = (1, 2, 3, 4);
    button.normal = ig::frames(10, 12, true);
    button.selected = ig::frames(13, 14, false);
    button.activated = ig::frames(15, 16, false);
    (button.selected_sound, button.activated_sound) = (5, 6);
    button.commands = vec![cmd::set_page(3), cmd::play_at(1, 7, 8)].into();

    let mut page = ig::page(3, vec![button, ig::button(9, 0, 0)]);
    page.uo_mask = UoMask(1 << 63 | 1 << (63 - UserOp::PopupOff as u32));
    page.animation_frame_rate_code = 2;
    (page.default_selected, page.default_activated, page.palette) = (0x1234, 9, 4);
    page.in_effects = vec![Effect {
        duration: 0x01_0203,
        palette: 1,
        objects: vec![
            CompositionObject { object: 1, x: 2, y: 3, crop: Some(Rect::new(4, 5, 6, 7)) },
            CompositionObject { object: 8, x: 9, y: 10, crop: None },
        ],
    }];
    page.out_effects = vec![Effect { duration: 1, palette: 2, objects: vec![] }];

    let mut composition = ig::composition(vec![ig::page(0, vec![]), page]);
    composition.number = 77;
    composition.ui_model = UiModel::Popup;
    composition.composition_timeout = Some(0x1_2345_6789);
    composition.selection_timeout = Some(5);
    composition.user_timeout = 0x0a_bcde;

    let author = Author { composition: composition.clone(), ..author() };
    let set = one(decode(&mut Assembler::default(), &author, 900));
    assert_eq!(set.pts, 900);
    assert_eq!(format!("{:?}", set.composition), format!("{composition:?}"));
}

#[test]
fn large_objects_and_compositions_join_from_fragments() {
    let noise = |x: u16, y: u16| (x.wrapping_mul(31) ^ y.wrapping_mul(17)) as u8 | 1;
    let mut author = author();
    author.bitmaps = vec![Bitmap::from_fn(1, 640, 400, noise), Bitmap::solid(2, 2, 2, 1)];
    let long_list = vec![cmd::mov(1, 1); 5000];
    for id in 2..5 {
        let mut b = ig::button(id, 0, 0);
        b.commands = long_list.clone().into();
        author.composition.pages[0].bogs.push(ig::bog(id, vec![b]));
    }
    let fragments = |kind| author.payloads().iter().filter(|p| p[0] == kind).count();
    assert!(fragments(ig::ODS) >= 5 && fragments(ig::ICS) == 3);

    let set = one(decode(&mut Assembler::default(), &author, 0));
    assert_eq!((set.objects[&1].width, set.objects[&1].height), (640, 400));
    assert_eq!(set.composition.pages[0].bogs[3].buttons[0].commands.len(), 5000);
}

#[test]
fn one_payload_may_carry_several_segments() {
    let joined = author().payloads().concat();
    assert_eq!(Assembler::default().push(&joined, 0).sets.len(), 1);
}

#[test]
fn updates_merge_within_an_epoch_and_a_new_epoch_starts_clean() {
    let first = author();
    let mut second = author();
    second.palettes = vec![(0, vec![[2, 235, 128, 128, 255]])];
    second.bitmaps = vec![Bitmap::solid(2, 4, 4, 1)];
    // (state, objects afterwards, whether palette index 1 survives)
    let cases = [
        (CompositionState::Normal, vec![1, 2], true),
        (CompositionState::AcquisitionPoint, vec![1, 2], false),
        (CompositionState::EpochStart, vec![2], false),
    ];
    for (state, objects, keeps_entry) in cases {
        let mut assembler = Assembler::default();
        one(decode(&mut assembler, &first, 0));
        second.composition.state = state;
        let set = one(decode(&mut assembler, &second, 0));
        assert_eq!(set.objects.keys().copied().collect::<Vec<_>>(), objects, "{state:?}");
        let lut = set.palettes[&0].lut(ColorMatrix::Bt709);
        assert_eq!((lut[1] != 0, lut[2] != 0), (keeps_entry, true), "{state:?}");
    }
}

#[test]
fn bad_segments_are_reported_and_skipped() {
    let short_object = ig::segment(ig::ODS, &[0, 9, 0, 0xc0, 0, 0, 6, 0, 2, 0, 2, 1, 1]);
    let cases = [
        ("unknown type", ig::segment(0x55, &[1, 2]), IgError::UnknownSegment(0x55)),
        ("cut header", vec![ig::PDS, 0], IgError::Truncated),
        ("cut body", vec![ig::PDS, 0, 9, 1], IgError::Truncated),
        ("half a palette entry", ig::segment(ig::PDS, &[0, 0, 1, 2]), IgError::Truncated),
        ("missing pixels", short_object, IgError::BadRle { id: 9, width: 2, height: 2 }),
        (
            "wrong data length",
            ig::segment(ig::ODS, &[0, 9, 0, 0xc0, 0, 0, 9, 0]),
            IgError::Length { declared: 9, actual: 1 },
        ),
        (
            "continuation without a start",
            ig::segment(ig::ODS, &[0, 9, 0, 0x40, 1]),
            IgError::OrphanFragment,
        ),
    ];
    for (name, bad, error) in cases {
        let mut assembler = Assembler::default();
        let mut payloads = author().payloads();
        payloads.insert(1, bad);
        let decoded: Vec<_> = payloads.iter().map(|p| assembler.push(p, 0)).collect();
        let errors: Vec<_> = decoded.iter().flat_map(|d| d.errors.clone()).collect();
        assert_eq!(errors, [error], "{name}");
        assert_eq!(decoded.last().unwrap().sets.len(), 1, "{name}: the display set survives");
    }
}

#[test]
fn a_stream_joined_midway_waits_for_a_composition() {
    let mut assembler = Assembler::default();
    let payloads = author().payloads();
    for p in &payloads[1..] {
        assert!(assembler.push(p, 0).sets.is_empty());
    }
    one(decode(&mut assembler, &author(), 0));
}

#[test]
fn a_composition_cut_anywhere_never_panics() {
    let ics = author().payloads().remove(0);
    for len in 0..ics.len() {
        let mut cut = ics[..len].to_vec();
        if let [_, hi, lo, body @ ..] = &mut cut[..] {
            [*hi, *lo] = (body.len() as u16).to_be_bytes();
        }
        let decoded = Assembler::default().push(&cut, 0);
        assert!(decoded.sets.is_empty() && decoded.errors.len() == usize::from(len > 0));
    }
}
