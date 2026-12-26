//! The heap's object layouts: class ids, the five object kinds, their oop-maps, identity hashes and
//! handle reclamation.

use bdj_vm::mem::handles::HandleTable;
use bdj_vm::mem::heap::{
    HeapConfig, HEADER_LEN, LARGE_THRESHOLD, RUN_OBJ_OFFSET,
};
use bdj_vm::mem::objmodel::*;
use bdj_vm::mem::{MemError, MemoryCore};
use bdj_vm::{Machine, MapClassLoader};

fn cfg() -> HeapConfig {
    HeapConfig {
        max_pages: 8,
        gc_factor_num: 3,
        gc_factor_den: 2,
        min_gc_bytes: 4096,
    }
}

fn core() -> MemoryCore {
    MemoryCore::new(cfg())
}

fn heap_of(c: &MemoryCore) -> bdj_vm::mem::owner::OwnGuard<'_, bdj_vm::mem::Heap> {
    c.heap_lock().lock()
}

fn is_object(c: &MemoryCore, addr: u32) -> bool {
    heap_of(c).identity_of(addr).is_some()
}

fn machine() -> Machine {
    Machine::new(Box::new(MapClassLoader::new()))
}

#[test]
fn registry_round_trip_and_order() {
    let mut m = machine();
    let dog = m.class_id("p3/Dog");
    let cat = m.class_id("p3/Cat");
    assert_eq!((dog, cat), (1, 2), "ids assigned in registration order from 1");
    assert_eq!(m.class_name(dog), Some("p3/Dog".to_string()));
    assert_eq!(m.class_name(cat), Some("p3/Cat".to_string()));
    assert_eq!(m.class_id("p3/Dog"), dog);
    assert_eq!(m.class_id_count(), 2);
    assert_eq!(m.class_name(0), None);
    assert_eq!(m.class_name(99), None);
}

#[test]
fn registry_holds_names_without_loading() {
    let mut m = machine();
    // The registry takes array descriptors and primitive names without loading anything.
    let objs = m.class_id("[Ljava/lang/Object;");
    let ints = m.class_id("[I");
    let dogs = m.class_id("[[Lp3/Dog;");
    let bools = m.class_id("[Z");
    assert_eq!(m.class_name(ints), Some("[I".to_string()));
    assert_eq!(m.class_name(dogs), Some("[[Lp3/Dog;".to_string()));
    assert_eq!(m.class_name(bools), Some("[Z".to_string()));
    let mut ids = [objs, ints, dogs, bools];
    ids.sort_unstable();
    assert!(ids.windows(2).all(|w| w[0] != w[1]), "ids distinct: {ids:?}");
    assert_eq!(m.class_id("[I"), ints);
}

#[test]
fn instance_encoding_offsets_and_oop_map() {
    let descs = ["I", "J", "Ljava/lang/Object;", "D", "Z", "[[I"];
    let enc = encode_instance_layout(&descs).expect("layout");
    assert_eq!(enc.offsets, vec![8, 12, 20, 24, 32, 36]);
    assert_eq!(enc.oop_map, vec![20, 36]);
    assert_eq!(enc.size, 32);
    let enc = encode_instance_layout(&["I", "J"]).expect("layout");
    assert!(enc.oop_map.is_empty());
    assert_eq!(enc.size, 12);
    assert_eq!(encode_instance_layout(&[]).expect("layout").size, 0);
    assert_eq!(field_width("J"), Some(8));
    assert_eq!(field_width("D"), Some(8));
    for d in ["Z", "B", "C", "S", "I", "F", "Lp3/Dog;", "[I"] {
        assert_eq!(field_width(d), Some(4), "{d}");
    }
    assert!(is_ref_desc("Lp3/Dog;") && is_ref_desc("[I") && is_ref_desc("[[Ljava/lang/Object;"));
    assert!(!is_ref_desc("I") && !is_ref_desc("J") && !is_ref_desc("Z"));
    assert_eq!(field_width(""), None);
    assert_eq!(field_width("Q"), None);
    assert!(encode_instance_layout(&["Q"]).is_err());
}

#[test]
fn instance_round_trip_and_oop_map_gc_soundness() {
    let mut c = core();
    let descs = ["I", "J", "Ljava/lang/Object;"];
    let class = 7;
    let a = alloc_instance(&mut c, class, &descs).expect("instance alloc");
    let addr_a = c.resolve(a).expect("resolve a");
    let b = alloc_instance(&mut c, class, &descs).expect("instance alloc");
    let addr_b = c.resolve(b).expect("resolve b");
    let enc = encode_instance_layout(&descs).expect("layout");

    {
        let mut h = heap_of(&c);
        assert_eq!(h.read_u32(addr_a, 0).expect("class word"), class);
        h.write_u32(addr_a, enc.offsets[0], 0xDEAD_BEEF).expect("i");
        h.write_u64(addr_a, enc.offsets[1], 0x1234_5678_9ABC_DEF0)
            .expect("j");
        h.write_ref(addr_a, enc.offsets[2], addr_b)
            .expect("ref slot ← b");
        assert_eq!(h.read_u32(addr_a, enc.offsets[0]).expect("i"), 0xDEAD_BEEF);
        assert_eq!(
            h.read_u64(addr_a, enc.offsets[1]).expect("j"),
            0x1234_5678_9ABC_DEF0
        );
        assert_eq!(h.read_ref(addr_a, enc.offsets[2]).expect("slot"), addr_b);
    }

    let report = c.collect_with_reclaim(&[a]);
    assert_eq!(report.live_objects, 2, "b survives through a's oop-map slot");
    {
        let h = heap_of(&c);
        assert!(
            h.read_bytes(addr_b, 0, HEADER_LEN).is_ok(),
            "b not reclaimed"
        );
    }

    let dead = alloc_instance(&mut c, class, &["I"]).expect("alloc");
    let addr_dead = c.resolve(dead).expect("resolve dead");
    c.delete(dead).expect("delete dead handle");
    let report = c.collect_with_reclaim(&[a]);
    assert_eq!(report.live_objects, 2, "only a + b are live");
    {
        let h = heap_of(&c);
        assert!(
            h.read_bytes(addr_dead, 0, HEADER_LEN).is_err(),
            "dead object was not reclaimed"
        );
    }
}

#[test]
fn instance_field_guard() {
    let mut c = core();
    let descs: Vec<&str> = vec!["I"; bdj_vm::objects::MAX_INSTANCE_FIELDS + 1];
    let e = alloc_instance(&mut c, 1, &descs).expect_err("guard");
    assert!(matches!(e, MemError::OutOfMemory { .. }), "{e}");
}

#[test]
fn string_round_trip_and_content_indirection() {
    let mut c = core();
    let str_class = 42;
    let units = [0x48u16, 0x69, 0x21, 0xD83C, 0xDE00];
    let s = alloc_string(&mut c, str_class, &units).expect("string alloc");
    let addr = c.resolve(s).expect("resolve string");

    {
        let h = heap_of(&c);
        assert_eq!(h.read_u32(addr, 0).expect("class"), str_class);
        let content = h.read_ref(addr, STRING_REF_OFF).expect("content ref");
        assert_ne!(content, 0, "content ref is set");
        assert_eq!(h.read_u32(content, 0).expect("content class"), CONTENT_CLASS_ID);
        assert_eq!(h.read_u32(content, STR_CONTENT_LEN_OFF).expect("len"), 5);
        let got = h
            .read_u16_slice(content, STR_CONTENT_DATA_OFF, 5)
            .expect("units");
        assert_eq!(got, units);
    }
    assert_eq!(string_len(&c, s).expect("len"), 5);
    assert_eq!(string_units(&c, s).expect("units"), units.to_vec());

    // `set_units` allocates a new content object instead of growing the old one.
    let longer = [0x61u16; 100];
    let old_content = string_content_addr(&c, s).expect("old content");
    set_string_units(&mut c, s, &longer).expect("set units");
    let new_content = string_content_addr(&c, s).expect("new content");
    assert_ne!(old_content, new_content, "set_units allocated fresh content");
    assert_eq!(string_len(&c, s).expect("len"), 100);
    assert_eq!(string_units(&c, s).expect("units"), longer.to_vec());

    let empty = alloc_string(&mut c, str_class, &[]).expect("empty");
    assert_eq!(string_len(&c, empty).expect("len"), 0);
    assert!(string_units(&c, empty).expect("units").is_empty());
}

#[test]
fn string_kind_before_init_is_decode_clean() {
    let mut c = core();
    // A String before `<init>` has a null content slot.
    let raw = c.alloc(STRING_SIZE, 42, &[STRING_REF_OFF]).expect("raw string");
    assert_eq!(string_len(&c, raw).expect("len"), 0);
    assert!(string_units(&c, raw).expect("units").is_empty());
    assert_eq!(string_content_addr(&c, raw).expect("content"), 0);
}

#[test]
fn string_guards() {
    let mut c = core();
    let big = vec![0u16; bdj_vm::objects::MAX_STRING_LEN as usize + 1];
    let e = alloc_string(&mut c, 42, &big).expect_err("guard");
    assert!(matches!(e, MemError::OutOfMemory { .. }), "{e}");
    let s = c.alloc(STRING_SIZE, 42, &[STRING_REF_OFF]).expect("s");
    let e = set_string_units(&mut c, s, &big).expect_err("guard");
    assert!(matches!(e, MemError::OutOfMemory { .. }), "{e}");
}

#[test]
fn ref_array_round_trip() {
    let mut c = core();
    let class = 9;
    let elem_class = 12;
    let a = alloc_ref_array(&mut c, class, elem_class, 5).expect("array alloc");
    let addr = c.resolve(a).expect("resolve");
    let dummy = c.alloc(56, 1, &[]).expect("dummy");
    let dummy_addr = c.resolve(dummy).expect("resolve dummy");
    {
        let mut h = heap_of(&c);
        assert_eq!(h.read_u32(addr, 0).expect("class"), class);
        assert_eq!(h.read_u32(addr, REF_ARRAY_LEN_OFF).expect("len"), 5);
        assert_eq!(
            h.read_u32(addr, REF_ARRAY_ELEM_CLASS_OFF).expect("elem class"),
            elem_class
        );
        assert_eq!(h.read_ref(addr, ref_array_slot_off(0).expect("off")).expect("s0"), 0);
        h.write_ref(addr, ref_array_slot_off(2).expect("off"), dummy_addr)
            .expect("slot write");
        assert_eq!(
            h.read_ref(addr, ref_array_slot_off(2).expect("off")).expect("s2"),
            dummy_addr
        );
    }
    assert_eq!(ref_array_oop_map(3), vec![16, 20, 24]);
    assert!(ref_array_oop_map(0).is_empty());
    let report = c.collect_with_reclaim(&[a]);
    assert!(report.live_objects >= 1);
}

#[test]
fn array_length_guards() {
    let mut c = core();
    for len in [-1i32, i32::MIN] {
        let e = alloc_ref_array(&mut c, 1, 0, len).expect_err("negative");
        assert!(matches!(e, MemError::NegativeArraySize { size } if size == len), "{e}");
        let e = alloc_prim_array(&mut c, 1, len).expect_err("negative");
        assert!(matches!(e, MemError::NegativeArraySize { size } if size == len), "{e}");
    }
    let too_big = bdj_vm::objects::MAX_ARRAY_LEN + 1;
    let e = alloc_ref_array(&mut c, 1, 0, too_big).expect_err("too big");
    assert!(matches!(e, MemError::OutOfMemory { .. }), "{e}");
    let e = alloc_prim_array(&mut c, 1, too_big).expect_err("too big");
    assert!(matches!(e, MemError::OutOfMemory { .. }), "{e}");
    assert!(alloc_ref_array(&mut c, 1, 0, 0).is_ok());
    assert!(alloc_prim_array(&mut c, 1, 0).is_ok());
}

#[test]
fn prim_array_round_trip_all_kinds() {
    let mut c = core();
    for &letter in b"ZBCSIJFD" {
        let elem = PrimElem::from_letter(letter).expect("letter");
        assert_eq!(elem.letter(), letter);
        let class = 100 + u32::from(letter);
        let a = alloc_prim_array(&mut c, class, 4).expect("alloc");
        let addr = c.resolve(a).expect("resolve");
        {
            let mut h = heap_of(&c);
            assert_eq!(h.read_u32(addr, 0).expect("class"), class);
            assert_eq!(h.read_u32(addr, PRIM_ARRAY_LEN_OFF).expect("len"), 4);
            for i in 0..4u32 {
                assert_eq!(
                    h.read_u64(addr, prim_elem_off(i).expect("off")).expect("z"),
                    0,
                    "{letter}[{i}]"
                );
            }
            for i in 0..4u32 {
                let raw = 0x0123_4567_89AB_CDEF ^ u64::from(i);
                h.write_u64(addr, prim_elem_off(i).expect("off"), raw)
                    .expect("word write");
                assert_eq!(
                    h.read_u64(addr, prim_elem_off(i).expect("off")).expect("word read"),
                    raw,
                    "{letter}[{i}]"
                );
            }
        }
        assert!(c.collect_with_reclaim(&[a]).live_objects >= 1);
    }
    assert!(PrimElem::from_letter(b'Q').is_none());
}

#[test]
fn prim_codec_moves_verbatim() {
    // Stores keep the full value and loads mask it.
    assert_eq!(PrimElem::Boolean.store_int(5).expect("s"), 1);
    assert_eq!(PrimElem::Boolean.store_int(-1).expect("s"), 1);
    assert_eq!(PrimElem::Boolean.load_int(7).expect("l"), 1);
    assert_eq!(PrimElem::Char.store_int(0x1_2345).expect("s"), 0x2345);
    assert_eq!(PrimElem::Char.load_int(0x1_2345).expect("l"), 0x2345);
    assert_eq!(PrimElem::Byte.store_int(0x0134).expect("s"), 0x34);
    assert_eq!(PrimElem::Byte.load_int(0x0134).expect("l"), 0x34);
    assert_eq!(PrimElem::Short.store_int(-2).expect("s"), -2);
    assert_eq!(PrimElem::Short.load_int(0xFF_FFFE).expect("l"), -2);
    assert_eq!(PrimElem::Int.store_int(i32::MIN).expect("s"), i64::from(i32::MIN));
    assert_eq!(PrimElem::Int.load_int(-1).expect("l"), -1);
    assert_eq!(PrimElem::Long.store_long(i64::MIN).expect("s"), i64::MIN);
    assert_eq!(PrimElem::Long.load_long(-7).expect("l"), -7);
    let f = 3.5f32;
    let bits = PrimElem::Float.store_float_bits(f.to_bits() as i32).expect("s");
    assert_eq!(PrimElem::Float.load_float(bits).expect("l"), f);
    let d = -2.25f64;
    let dbits = PrimElem::Double.store_double_bits(d.to_bits() as i64).expect("s");
    assert_eq!(PrimElem::Double.load_double(dbits).expect("l"), d);
    assert!(matches!(PrimElem::Long.store_int(0), Err(MemError::Internal)));
    assert!(matches!(PrimElem::Long.load_int(0), Err(MemError::Internal)));
    assert!(matches!(PrimElem::Float.store_long(0), Err(MemError::Internal)));
    assert!(matches!(PrimElem::Double.store_float_bits(0), Err(MemError::Internal)));
    assert!(matches!(PrimElem::Int.store_long(0), Err(MemError::Internal)));
}

#[test]
fn multianewarray_nested_round_trip() {
    let mut c = core();
    let int2d = 5;
    let int1d = 6;
    let levels = [
        MnaLevel {
            len: 2,
            class_id: int2d,
            elem: MnaElem::Ref(int1d),
        },
        MnaLevel {
            len: 3,
            class_id: int1d,
            elem: MnaElem::Prim(PrimElem::Int),
        },
    ];
    let outer = alloc_mna(&mut c, &levels).expect("mna");
    let outer_addr = c.resolve(outer).expect("resolve outer");
    let inner_addrs: Vec<u32> = {
        let h = heap_of(&c);
        assert_eq!(h.read_u32(outer_addr, REF_ARRAY_LEN_OFF).expect("len"), 2);
        assert_eq!(
            h.read_u32(outer_addr, REF_ARRAY_ELEM_CLASS_OFF).expect("ecid"),
            int1d
        );
        (0..2u32)
            .map(|i| h.read_ref(outer_addr, ref_array_slot_off(i).expect("off")).expect("slot"))
            .collect()
    };
    assert_ne!(inner_addrs[0], inner_addrs[1], "each element is a DISTINCT nested array");
    {
        let h = heap_of(&c);
        for &inner in &inner_addrs {
            assert_eq!(h.read_u32(inner, 0).expect("inner class"), int1d);
            assert_eq!(h.read_u32(inner, PRIM_ARRAY_LEN_OFF).expect("inner len"), 3);
        }
    }

    assert!(matches!(
        alloc_mna(&mut c, &[MnaLevel { len: -1, class_id: 1, elem: MnaElem::Prim(PrimElem::Int) }])
            .expect_err("negative"),
        MemError::NegativeArraySize { .. }
    ));
    let levels = [
        MnaLevel { len: 1 << 20, class_id: 1, elem: MnaElem::Ref(2) },
        MnaLevel { len: 1 << 20, class_id: 2, elem: MnaElem::Prim(PrimElem::Int) },
    ];
    let e = alloc_mna(&mut c, &levels).expect_err("total");
    assert!(matches!(e, MemError::OutOfMemory { .. }), "{e}");
    assert!(matches!(
        mna_total_guard(&[1 << (21 + 1), 1 << (21 + 1)]),
        Err(MemError::OutOfMemory { .. })
    ));
    let levels = [
        MnaLevel { len: 2, class_id: 1, elem: MnaElem::Ref(2) },
        MnaLevel { len: 0, class_id: 2, elem: MnaElem::Prim(PrimElem::Int) },
    ];
    assert!(alloc_mna(&mut c, &levels).is_ok());
    let levels = [
        MnaLevel { len: 1, class_id: 1, elem: MnaElem::Prim(PrimElem::Int) },
        MnaLevel { len: 1, class_id: 2, elem: MnaElem::Prim(PrimElem::Int) },
    ];
    assert!(matches!(alloc_mna(&mut c, &levels), Err(MemError::Internal)));
    assert!(matches!(alloc_mna(&mut c, &[]), Err(MemError::Internal)));
}

#[test]
fn class_obj_round_trip() {
    let mut c = core();
    let class = 31;
    let co = alloc_class_obj(&mut c, class).expect("class obj");
    let addr = c.resolve(co).expect("resolve");
    {
        let h = heap_of(&c);
        assert_eq!(h.read_u32(addr, 0).expect("class"), class);
        assert!(h.read_bytes(addr, 0, HEADER_LEN).is_ok());
        assert!(h.read_bytes(addr, 0, 16).is_ok(), "total rounds to 16");
    }
    let report = c.collect_with_reclaim(&[co]);
    assert_eq!(report.live_objects, 1);
    assert_eq!(CLASS_OBJ_SIZE, 0);
    assert_eq!(STRING_REF_OFF, HEADER_LEN);
    assert_eq!(STRING_SIZE, 4);
}

#[test]
fn codec_round_trips_and_clean_errors() {
    let mut c = core();
    let o = c.alloc(64, 3, &[]).expect("alloc");
    let addr = c.resolve(o).expect("resolve");
    {
        let mut h = heap_of(&c);
        h.write_u32(addr, 8, 0xCAFE_FACE).expect("u32");
        assert_eq!(h.read_u32(addr, 8).expect("u32"), 0xCAFE_FACE);
        h.write_u64(addr, 16, u64::MAX).expect("u64");
        assert_eq!(h.read_u64(addr, 16).expect("u64"), u64::MAX);
        h.write_ref(addr, 24, 0).expect("null");
        assert_eq!(h.read_ref(addr, 24).expect("ref"), 0);
        let units = [0xD800u16, 0xDC00, 0x4E2D, 0xFFFF];
        h.write_u16_slice(addr, 32, &units).expect("units");
        assert_eq!(h.read_u16_slice(addr, 32, 4).expect("units"), units);
        let oob = h.read_u32(addr, 78).expect_err("short read");
        assert!(matches!(oob, MemError::InvalidAddress), "{oob}");
        let oob = h.write_u64(addr, 74, 0).expect_err("crossing end");
        assert!(matches!(oob, MemError::InvalidAddress), "{oob}");
        let bad = h.read_ref(0x7FFF_FFFF, 0).expect_err("not an object");
        assert!(matches!(bad, MemError::InvalidAddress), "{bad}");
        let bad = h.read_u16_slice(addr, 56, u32::MAX).expect_err("overflow");
        assert!(matches!(bad, MemError::InvalidAddress), "{bad}");
    }
}

#[test]
fn oop_map_run_path_large_ref_array() {
    let mut c = core();
    let len = 300_000;
    let a = alloc_ref_array(&mut c, 8, 0, len).expect("large array alloc");
    let addr = c.resolve(a).expect("resolve");
    assert!(
        (2 * HEADER_LEN + (len as u32) * REF_SLOT + 8) > LARGE_THRESHOLD,
        "the fixture really crosses the large threshold"
    );
    {
        let h = heap_of(&c);
        assert_eq!(h.read_u32(addr, REF_ARRAY_LEN_OFF).expect("len"), len as u32);
    }
    // The referents sit in the last slots: a scan with the wrong base would still reach any earlier
    // slot's referent through a neighbour.
    let last = len - 1;
    let page1_first = ((1 << 20) - RUN_OBJ_OFFSET - REF_ARRAY_SLOTS_OFF) / REF_SLOT;
    assert!(page1_first > 0 && (page1_first as i32) < len);
    assert!(
        REF_ARRAY_SLOTS_OFF + (last as u32) * REF_SLOT >= (1 << 20) - RUN_OBJ_OFFSET,
        "the last slot really sits on run page 1"
    );
    let oop = ref_array_oop_map(len as u32);
    assert!(
        oop.iter().any(|&o| o >= (1 << 20) - RUN_OBJ_OFFSET),
        "the oop-map covers run page-1+ slots"
    );
    assert_eq!(oop.len(), len as usize);

    let r0 = c.alloc(56, 7, &[]).expect("r0");
    let addr_r0 = c.resolve(r0).expect("resolve r0");
    let r1 = c.alloc(56, 7, &[]).expect("r1");
    let addr_r1 = c.resolve(r1).expect("resolve r1");
    {
        let mut h = heap_of(&c);
        h.write_ref(addr, ref_array_slot_off((last - 1) as u32).expect("off"), addr_r0)
            .expect("slot len-2");
        h.write_ref(addr, ref_array_slot_off(last as u32).expect("off"), addr_r1)
            .expect("slot len-1");
    }

    for _ in 0..2_000 {
        c.alloc(56, 91, &[]).expect("churn");
    }
    let report = c.collect_with_reclaim(&[a]);
    assert!(report.live_objects >= 3, "array + both referents live");
    {
        let h = heap_of(&c);
        assert!(h.read_bytes(addr_r0, 0, HEADER_LEN).is_ok(), "page-0 referent died");
        assert!(
            h.read_bytes(addr_r1, 0, HEADER_LEN).is_ok(),
            "page-1+ referent died (F-A regression)"
        );
        assert_eq!(
            h.read_ref(addr, ref_array_slot_off(last as u32).expect("off")).expect("slot"),
            addr_r1
        );
    }
    assert_eq!(c.resolve(r1).expect("resolve r1"), addr_r1);
}

#[test]
fn reclaim_frees_dead_locals_and_defeats_stale_handles() {
    let mut c = core();
    let mut refs = Vec::new();
    for _ in 0..50 {
        refs.push(c.alloc(56, 5, &[]).expect("alloc"));
    }
    let report = c.collect_with_reclaim(&[]);
    assert_eq!(report.live_objects, 0);
    assert_eq!(report.handles_reclaimed, 50);
    assert_eq!(c.live_handles(), 0);
    for r in &refs {
        assert!(matches!(c.resolve(*r), Err(MemError::StaleHandle)), "{r}");
    }
    let _fresh = c.alloc(56, 5, &[]).expect("fresh reuses a slot");
    for r in &refs {
        assert!(matches!(c.resolve(*r), Err(MemError::StaleHandle)), "{r}");
    }
}

#[test]
fn reclaim_keeps_handles_to_marked_objects() {
    let mut c = core();
    let mk = |c: &mut MemoryCore| c.alloc(56, 5, &[8]).expect("alloc");
    let a = mk(&mut c);
    let b = mk(&mut c);
    let cc = mk(&mut c);
    let (addr_a, addr_b) = (c.resolve(a).expect("a"), c.resolve(b).expect("b"));
    let addr_c = c.resolve(cc).expect("c");
    {
        let mut h = heap_of(&c);
        h.write_ref(addr_a, 8, addr_b).expect("a→b");
        h.write_ref(addr_b, 8, addr_c).expect("b→c");
    }
    let report = c.collect_with_reclaim(&[a]);
    assert_eq!(report.live_objects, 3);
    assert_eq!(report.handles_reclaimed, 0, "marked addresses keep their handles");
    assert_eq!(c.live_handles(), 3);
    assert_eq!(c.resolve(cc).expect("resolve c"), addr_c);
    for addr in [addr_a, addr_b, addr_c] {
        assert!(is_object(&c, addr));
    }
}

#[test]
fn reclaim_skips_global_slots_by_flag() {
    // Every root set includes the globals, so the skip of `FLAG_GLOBAL` can only be tested on the
    // table itself.
    let mut t = HandleTable::new();
    let g = t.add(0x1234, true).expect("global");
    let l = t.add(0x5678, false).expect("local");
    assert_eq!(t.reclaim_dead_locals(|_| false), 1, "only the local");
    assert!(matches!(t.resolve(l), Err(MemError::StaleHandle)));
    assert_eq!(t.resolve(g).expect("global survives"), 0x1234);
}

#[test]
fn reclaim_never_touches_globals() {
    let mut c = core();
    let g = c.alloc_global(56, 5, &[]).expect("global");
    let report = c.collect_with_reclaim(&[]);
    assert_eq!(report.live_objects, 1, "the global survived as a root");
    assert_eq!(report.handles_reclaimed, 0);
    assert_eq!(c.resolve(g).expect("resolve g"), c.resolve(g).expect("resolve g"));
    let addr_g = c.resolve(g).expect("addr");
    assert!(c.handles().live_global_addrs().contains(&addr_g));

    let local = c.alloc(56, 5, &[]).expect("local");
    let report = c.collect_with_reclaim(&[]);
    assert_eq!(report.handles_reclaimed, 1);
    assert!(matches!(c.resolve(local), Err(MemError::StaleHandle)));
    assert!(c.resolve(g).is_ok());
}

#[test]
fn reclaim_churn_stays_bounded() {
    let mut c = core();
    for round in 0..20 {
        for _ in 0..5_000 {
            let _ = c.alloc(56, 5, &[]).expect("churn");
        }
        let report = c.collect_with_reclaim(&[]);
        assert_eq!(report.live_objects, 0);
        let used = c.handles().capacity_used();
        assert!(
            used <= 5_002,
            "round {round}: table grew unboundedly (used={used})"
        );
    }
}

#[test]
fn collect_if_needed_with_reclaim_shape() {
    let mut c = core();
    let r = c.alloc(56, 5, &[]).expect("alloc");
    assert!(c.collect_if_needed_with_reclaim(&[]).is_none());
    assert_eq!(c.live_handles(), 1);
    for _ in 0..1_000 {
        let _ = c.alloc(56, 5, &[]).expect("churn");
    }
    let report = c.collect_if_needed_with_reclaim(&[r]).expect("collected");
    assert_eq!(report.handles_reclaimed, 1_000);
    assert_eq!(c.live_handles(), 1);
    let report = c.collect(&[r]);
    assert_eq!(report.handles_reclaimed, 0);
}

#[test]
fn collection_keeps_roots_and_traced_children() {
    let mut c = core();
    let root = c.alloc(56, 5, &[8]).expect("root");
    let child = c.alloc(56, 5, &[]).expect("child");
    let (addr_root, addr_child) = (c.resolve(root).expect("r"), c.resolve(child).expect("c"));
    let orphan = c.alloc(56, 5, &[]).expect("orphan");
    let addr_orphan = c.resolve(orphan).expect("o");
    {
        let mut h = heap_of(&c);
        h.write_ref(addr_root, 8, addr_child).expect("slot");
    }
    c.collect(&[root]);
    assert!(is_object(&c, addr_root) && is_object(&c, addr_child));
    assert!(!is_object(&c, addr_orphan));
}

#[test]
fn identity_stable_never_twice_distinct() {
    let mut c = core();
    let a = c.alloc(56, 5, &[]).expect("a");
    let b = c.alloc(56, 5, &[]).expect("b");
    let (addr_a, addr_b) = (c.resolve(a).expect("a"), c.resolve(b).expect("b"));
    assert_eq!(heap_of(&c).identity_of(addr_a), Some(0));
    let id_a = c.assign_identity(a).expect("assign a");
    assert_ne!(id_a, 0, "0 stays the unassigned sentinel");
    assert_eq!(c.assign_identity(a).expect("assign a again"), id_a);
    let id_b = c.assign_identity(b).expect("assign b");
    assert_ne!(id_a, id_b);
    assert_eq!(heap_of(&c).identity_of(addr_b), Some(id_b));
    assert!(matches!(
        heap_of(&c).assign_identity(0x7FFF_FFFF),
        Err(MemError::InvalidAddress)
    ));
    let big = c.alloc(200 * 1024, 5, &[]).expect("run alloc");
    let id_run = c.assign_identity(big).expect("assign run");
    assert_ne!(id_run, 0);
    assert_eq!(c.assign_identity(big).expect("run again"), id_run);
    assert_ne!(id_run, id_a);
}

#[test]
fn identity_survives_gc() {
    let mut c = core();
    let live = c.alloc(56, 5, &[]).expect("live");
    let id = c.assign_identity(live).expect("assign");
    for _ in 0..1_000 {
        let _ = c.alloc(56, 5, &[]).expect("churn");
    }
    c.collect_with_reclaim(&[live]);
    assert_eq!(c.assign_identity(live).expect("after gc"), id);
}

#[test]
fn identity_dies_with_object_and_address_reuse_is_fresh() {
    let mut c = core();
    let a = c.alloc(56, 5, &[]).expect("a");
    let addr = c.resolve(a).expect("resolve");
    let id_a = c.assign_identity(a).expect("assign");
    assert!(heap_of(&c).dealloc(addr));
    let b = c.alloc(56, 5, &[]).expect("b");
    let addr_b = c.resolve(b).expect("resolve");
    if addr_b == addr {
        assert_eq!(heap_of(&c).identity_of(addr_b), Some(0), "fresh record");
        let id_b = c.assign_identity(b).expect("assign b");
        assert_ne!(id_b, id_a, "the dispenser never recycles");
    } else {
        assert_eq!(heap_of(&c).identity_of(addr), None, "old record gone");
    }
}

#[test]
fn ids_stay_distinct_across_a_session_reset() {
    let mut c = core();
    let a = c.alloc(56, 5, &[]).expect("a");
    let id = c.assign_identity(a).expect("assign");
    c.collect(&[a]);
    c.reset_session();
    let b = c.alloc(56, 5, &[]).expect("b after reset");
    let id_b = c.assign_identity(b).expect("assign b");
    assert_ne!(id_b, id);
}
// A failed allocation must delete the handle it created along with the object, or the slot leaks.

fn tiny_cfg(max_pages: usize) -> HeapConfig {
    HeapConfig {
        max_pages,
        gc_factor_num: 3,
        gc_factor_den: 2,
        min_gc_bytes: 4096,
    }
}

#[test]
fn alloc_string_rollback_deletes_the_handle_too() {
    // The string object allocates and its content object then runs out of memory.
    let mut c = MemoryCore::new(tiny_cfg(2));
    let units = vec![0x4E00u16; bdj_vm::objects::MAX_STRING_LEN as usize];
    let e = alloc_string(&mut c, 7, &units);
    assert!(
        matches!(e, Err(MemError::OutOfMemory { .. })),
        "content OOM expected, got {e:?}"
    );
    assert_eq!(
        c.live_handles(),
        0,
        "rollback must delete the string's handle, not just dealloc"
    );
}

#[test]
fn alloc_mna_inner_failure_rolls_back_outer_and_children() {
    // The outer array allocates and an inner one then runs out of memory.
    let mut c = MemoryCore::new(tiny_cfg(4));
    let levels = [
        MnaLevel {
            len: 500,
            class_id: 1,
            elem: MnaElem::Ref(2),
        },
        MnaLevel {
            len: 8000,
            class_id: 2,
            elem: MnaElem::Prim(PrimElem::Int),
        },
    ];
    let e = alloc_mna(&mut c, &levels);
    assert!(
        matches!(e, Err(MemError::OutOfMemory { .. })),
        "inner-level OOM expected, got {e:?}"
    );
    assert_eq!(
        c.live_handles(),
        0,
        "partial-failure rollback must delete the outer + allocated children's handles"
    );
}

// A String's content object has no handle: it lives only through the String's ref slot.

#[test]
fn rooted_string_content_survives_gc_through_ref_slot() {
    let mut c = core();
    let units: Vec<u16> = (0..64).map(|i| 0x4E00 + i as u16).collect();
    let s = alloc_string(&mut c, 7, &units).expect("string alloc");
    let addr_s = c.resolve(s).expect("resolve s");
    let content = string_content_addr(&c, s).expect("content addr");
    assert_ne!(content, 0, "content object exists");
    assert_ne!(content, addr_s, "content is a separate object");

    let report = c.collect_with_reclaim(&[s]);
    assert_eq!(report.live_objects, 2, "String + its content both live");
    assert!(is_object(&c, addr_s) && is_object(&c, content));
    assert_eq!(string_units(&c, s).expect("units after GC"), units);

    let dead = alloc_string(&mut c, 7, &units).expect("dead string");
    let addr_dead_content = string_content_addr(&c, dead).expect("content addr");
    c.delete(dead).expect("delete dead handle");
    let report = c.collect_with_reclaim(&[s]);
    assert_eq!(report.live_objects, 2, "only the rooted String + content");
    let h = heap_of(&c);
    assert!(
        h.read_bytes(addr_dead_content, 0, HEADER_LEN).is_err(),
        "the dead String's content was reclaimed with it"
    );
}

// A corrupt length word must not overflow a bulk byte count.

const HOSTILE_BULK_LEN: u32 = 0x2000_0000;

fn hostile_prim_array(m: &mut Machine) -> bdj_vm::mem::JRef {
    let class = m.class_id("[B");
    let array = alloc_prim_array(m.memory_mut(), class, 1).expect("array allocation");
    let addr = m.obj_addr(array).expect("array address");
    m.memory()
        .heap_lock()
        .lock()
        .write_u32(addr, PRIM_ARRAY_LEN_OFF, HOSTILE_BULK_LEN)
        .expect("corrupt length fixture");
    array
}

#[test]
fn prim_words_hostile_length_is_a_clean_fault() {
    let mut m = machine();
    let array = hostile_prim_array(&mut m);
    let error = m
        .prim_words(array, 0, HOSTILE_BULK_LEN as i32)
        .expect_err("hostile bulk length must fault");
    assert!(
        matches!(
            error,
            bdj_vm::JavaFault::ArrayIndexOutOfBounds { .. }
                | bdj_vm::JavaFault::OutOfMemory { .. }
                | bdj_vm::JavaFault::IncompatibleClassChangeError { .. }
        ),
        "unexpected fault shape: {error:?}"
    );
}

#[test]
fn builder_state_hostile_length_is_a_clean_error() {
    let mut m = machine();
    let value = hostile_prim_array(&mut m);
    let class = m.class_id("java/lang/Object");
    let builder = m
        .memory_mut()
        .alloc(8, class, &[0])
        .expect("builder allocation");
    let value_addr = m.obj_addr(value).expect("value address");
    let builder_addr = m.obj_addr(builder).expect("builder address");
    m.memory()
        .heap_lock()
        .lock()
        .write_u32(builder_addr, 0, value_addr)
        .expect("builder value field");

    let error = match m.memory().builder_state(builder, 0, 4) {
        Ok(_) => panic!("hostile builder length must fault"),
        Err(error) => error,
    };
    assert!(
        matches!(
            error,
            MemError::AllocationTooLarge
                | MemError::InvalidAddress
                | MemError::Internal
                | MemError::OutOfMemory { .. }
        ),
        "unexpected memory fault shape: {error:?}"
    );
}

#[test]
fn builder_state_reads_only_the_logical_prefix() {
    let mut m = machine();
    let value_class = m.class_id("[C");
    let value = alloc_prim_array(m.memory_mut(), value_class, 8)
        .expect("value array allocation");
    let words = [0x61, 0x62, 0x63, 0x64, 0x65, 0x66, 0x67, 0x68]
        .map(i64::from);
    m.set_prim_words(value, 0, &words).expect("value contents");
    let class = m.class_id("java/lang/Object");
    let builder = m
        .memory_mut()
        .alloc(8, class, &[0])
        .expect("builder allocation");
    let value_addr = m.obj_addr(value).expect("value address");
    let builder_addr = m.obj_addr(builder).expect("builder address");
    {
        let mut heap = m.memory().heap_lock().lock();
        heap.write_u32(builder_addr, 0, value_addr)
            .expect("builder value field");
        heap.write_u32(builder_addr, 4, 3).expect("builder count");
    }

    let state = m
        .memory()
        .builder_state(builder, 0, 4)
        .expect("valid builder state");
    assert_eq!(state.value_len, 8, "capacity is retained separately");
    assert_eq!(state.units, vec![0x61, 0x62, 0x63]);

    {
        let mut heap = m.memory().heap_lock().lock();
        heap.write_u32(builder_addr, 4, 9).expect("invalid count");
    }
    let state = m
        .memory()
        .builder_state(builder, 0, 4)
        .expect("invalid count is left for the corelib validator");
    assert!(state.units.is_empty());
    assert_eq!(state.count_word, 9);
    {
        let mut heap = m.memory().heap_lock().lock();
        heap.write_u32(builder_addr, 4, 99).expect("hostile count");
        heap.write_u32(value_addr, PRIM_ARRAY_LEN_OFF, 9)
            .expect("hostile backing length");
    }
    let error = match m.memory().builder_state(builder, 0, 4) {
        Ok(_) => panic!("the invalid backing range must fault first"),
        Err(error) => error,
    };
    assert!(matches!(error, MemError::InvalidAddress | MemError::Internal));
}
