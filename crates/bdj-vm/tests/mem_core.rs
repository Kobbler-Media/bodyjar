//! The paged heap and handle table, through their public API only. The `#[ignore]`d `measure_*`
//! tests print numbers; run them in release with `--ignored --nocapture`.

use std::time::{Duration, Instant};

use bdj_vm::mem::handles::{FLAG_GLOBAL, FLAG_LIVE};
use bdj_vm::mem::heap::{
    HeapConfig, HeapLock, PAGE_BITS, PAGE_SIZE, SMALL_MAX,
};
use bdj_vm::mem::{JRef, MemError, MemoryCore};
use bdj_vm::mem::heap::PageState;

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

fn split(addr: u32) -> (u32, u32) {
    (addr >> PAGE_BITS, addr & ((1 << PAGE_BITS) - 1))
}

#[test]
fn alloc_resolve_roundtrip_all_paths() {
    let mut c = core();

    let s = c.alloc(64, 7, &[]).expect("small alloc");
    let addr_s = c.resolve(s).expect("resolve small");
    let (page, _off) = split(addr_s);
    assert_eq!(page, 0, "first object bumps from page 0");
    let hdr = {
        let h = c.heap_lock().lock();
        h.read_bytes(addr_s, 0, 8).expect("read header")
    };
    assert_eq!(&hdr[0..4], &7u32.to_le_bytes(), "class id in header");
    assert_eq!(&hdr[4..8], &s.0.to_le_bytes(), "the minted handle");

    let m = c.alloc(100 * 1024 - 8, 9, &[]).expect("medium alloc");
    let addr_m = c.resolve(m).expect("resolve medium");
    assert!(split(addr_m).0 < 16);

    let l = c.alloc(200 * 1024, 11, &[]).expect("large alloc");
    let addr_l = c.resolve(l).expect("resolve large");
    assert_eq!(
        split(addr_l).1,
        bdj_vm::mem::heap::RUN_OBJ_OFFSET,
        "run objects start at RUN_OBJ_OFFSET (address 0 is the null sentinel)"
    );

    let payload: Vec<u8> = (0..64u32).map(|i| (i % 251) as u8).collect();
    {
        let mut h = c.heap_lock().lock();
        h.write_bytes(addr_s, 8, &payload).expect("write payload");
        let back = h.read_bytes(addr_s, 8, 64).expect("read payload");
        assert_eq!(back, payload);
        assert!(h.read_bytes(addr_s, 8, 64 - 7).is_ok());
        assert!(matches!(
            h.read_bytes(addr_s, 8, 73),
            Err(MemError::InvalidAddress)
        ));
    }

    let snap = c.snapshot();
    assert_eq!(snap.alloc_objects, 3);
    assert_eq!(snap.bytes_in_use, 80 + (100 * 1024) + (200 * 1024 + 16));
}

#[test]
fn large_objects_occupy_a_run_and_carry_the_same_header() {
    let mut c = core();
    let l = c.alloc(300 * 1024, 42, &[]).expect("large alloc");
    let addr = c.resolve(l).expect("resolve");
    let runs = {
        let h = c.heap_lock().lock();
        let hdr = h.read_bytes(addr, 0, 8).expect("header");
        assert_eq!(&hdr[0..4], &42u32.to_le_bytes());
        assert_eq!(&hdr[4..8], &l.0.to_le_bytes());
        drop(h);
        c.layout_debug().runs
    };
    assert_eq!(runs, 1, "large object occupies a run");
}

#[test]
fn stale_handle_defeated_by_generation() {
    let mut c = core();

    let h1 = c.alloc(32, 1, &[]).expect("alloc 1");
    let addr1 = c.resolve(h1).expect("resolve 1");
    assert_eq!(c.handle_for_addr(addr1), Some(h1));

    c.delete(h1).expect("delete 1");
    assert!(matches!(c.resolve(h1), Err(MemError::StaleHandle)));

    let h2 = c.alloc(32, 2, &[]).expect("alloc 2");
    let addr2 = c.resolve(h2).expect("resolve 2");
    assert_ne!(addr2, addr1);
    assert_eq!(h2.index(), h1.index(), "slot recycled (LIFO free list)");
    assert_ne!(h2.gen(), h1.gen(), "generation bumped on free");

    assert!(
        matches!(c.resolve(h1), Err(MemError::StaleHandle)),
        "stale handle defeated by generation field"
    );
    assert!(matches!(c.delete(h1), Err(MemError::StaleHandle)));
    assert_eq!(c.resolve(h2).expect("resolve 2 again"), addr2);
}

#[test]
fn garbage_words_are_not_handles() {
    let mut c = core();
    let h1 = c.alloc(32, 1, &[]).expect("alloc");
    let addr1 = c.resolve(h1).expect("resolve");

    assert!(matches!(c.resolve(JRef::NULL), Err(MemError::NullHandle)));
    assert!(matches!(c.delete(JRef::NULL), Err(MemError::NullHandle)));
    let far = JRef::from_parts(5000, 1);
    assert!(matches!(c.resolve(far), Err(MemError::StaleHandle)));
    assert!(!c.handles().is_live(far.0));
    assert!(matches!(c.resolve(JRef(u32::MAX)), Err(MemError::StaleHandle)));
    assert!(!c.handles().is_live(u32::MAX));
    let wrong_gen = JRef::from_parts(h1.index(), h1.gen() ^ 1);
    assert!(matches!(c.resolve(wrong_gen), Err(MemError::StaleHandle)));
    assert!(!c.handles().is_live(wrong_gen.0));
    assert_eq!(c.resolve(h1).expect("resolve again"), addr1);
    assert!(c.handles().is_live(h1.0));
}

#[test]
fn addresses_map_back_to_handles() {
    let mut c = core();
    let h1 = c.alloc(32, 1, &[]).expect("alloc 1");
    let a1 = c.resolve(h1).expect("resolve 1");
    let h2 = c.alloc(32, 2, &[]).expect("alloc 2");
    let a2 = c.resolve(h2).expect("resolve 2");

    assert_eq!(c.handle_for_addr(a1), Some(h1));
    assert_eq!(c.handle_for_addr(a2), Some(h2));
    assert_eq!(c.handle_for_addr(0), None);
    assert_eq!(c.handle_for_addr(a1 + 16), None);

    c.delete(h1).expect("delete 1");
    assert!(c.resolve(h1).is_err());
    let again = c.handle_for_addr(a1).expect("a new handle");
    assert_ne!(again, h1);
    assert_eq!(c.resolve(again).expect("resolve again"), a1);
    assert_eq!(c.handle_for_addr(a1), Some(again));
    assert_eq!(c.handle_for_addr(a2), Some(h2));

    c.delete(again).expect("delete again");
    let h3 = c.alloc(32, 3, &[]).expect("alloc 3");
    assert_eq!(h3.index(), again.index(), "slot recycled");
    assert_ne!(c.handle_for_addr(a1), Some(h3));

    let a3 = c.resolve(h3).expect("resolve 3");
    c.collect_with_reclaim(&[h2]);
    assert_eq!((c.handle_for_addr(a1), c.handle_for_addr(a3)), (None, None));
    assert_eq!(c.handle_for_addr(a2), Some(h2));
    c.reset_session();
    assert_eq!(c.handle_for_addr(a2), None);
}

#[test]
fn mark_sweep_reclaims_and_free_lists_reuse() {
    let mut c = core();

    let mut chain: Vec<JRef> = Vec::new();
    for _ in 0..50 {
        chain.push(c.alloc(56, 100, &[8]).expect("chain alloc"));
    }
    {
        // `resolve` takes the heap lock, which is not reentrant, so resolve before locking.
        let addrs: Vec<u32> = chain
            .iter()
            .map(|r| c.resolve(*r).expect("resolve"))
            .collect();
        let mut h = c.heap_lock().lock();
        for i in 0..49 {
            h.write_bytes(addrs[i], 8, &addrs[i + 1].to_le_bytes())
                .expect("write ref");
        }
    }

    for _ in 0..500 {
        c.alloc(56, 101, &[]).expect("garbage alloc");
    }
    let before = c.snapshot();
    assert_eq!(before.alloc_objects, 550);

    let report = c.collect(&[chain[0]]);
    assert_eq!(report.live_objects, 50, "chain survives from its head");
    assert_eq!(report.live_bytes, 50 * 64);
    assert_eq!(report.marked_objects, 50);
    assert_eq!(report.skipped_roots, 0);

    {
        let addrs: Vec<u32> = chain
            .iter()
            .map(|r| c.resolve(*r).expect("chain resolve"))
            .collect();
        let h = c.heap_lock().lock();
        for i in 0..49 {
            let nxt = u32::from_le_bytes(
                h.read_bytes(addrs[i], 8, 4).expect("ref read")[0..4].try_into().unwrap(),
            );
            assert_eq!(nxt, addrs[i + 1], "ref slot intact (address stable)");
            assert!(h.read_bytes(addrs[i + 1], 0, 8).is_ok());
        }
    }

    let hits_before = c.snapshot().free_list_hits;
    for _ in 0..500 {
        c.alloc(56, 102, &[]).expect("reuse alloc");
    }
    let hits_after = c.snapshot().free_list_hits;
    assert_eq!(
        hits_after - hits_before,
        500,
        "every same-class alloc came off a free list"
    );
}

#[test]
fn sweep_coalesces_adjacent_free_pages() {
    let mut c = core();

    let root = c.alloc(64, 1, &[]).expect("root");
    for _ in 0..30 {
        c.alloc(100 * 1024 - 8, 2, &[]).expect("medium");
    }
    let layout_before = c.layout_debug();
    assert_eq!(layout_before.pages_total, 3, "root + 30 mediums = 3 pages");

    let report = c.collect(&[root]);
    assert_eq!(report.live_objects, 1);
    assert_eq!(report.pages_freed, 2, "pages 1 and 2 fully dead → returned");

    let layout = c.layout_debug();
    assert_eq!(
        layout.free_runs,
        vec![(1u32, 2u32)],
        "adjacent free pages coalesced into one run"
    );
    assert!(report.coalesce_hits >= 1, "coalescing merges counted");
    assert_eq!(layout.page_states[0], PageState::Partial);
    assert_eq!(layout.page_states[1], PageState::Free);
    assert_eq!(layout.page_states[2], PageState::Free);
}

#[test]
fn globals_are_roots_and_locales_are_not() {
    let mut c = core();
    let g = c.alloc_global(64, 5, &[]).expect("global alloc");
    let _local = c.alloc(64, 6, &[]).expect("local alloc");

    let report = c.collect(&[]);
    assert_eq!(report.live_objects, 1, "only the JNI-global survived");
    assert!(c.resolve(g).is_ok());
}

#[test]
fn large_object_run_allocator_1080p_frame() {
    let mut c = MemoryCore::new(HeapConfig {
        max_pages: 16,
        ..cfg()
    });

    let frame_size = 1920 * 1080 * 4;
    let f = c.alloc(frame_size as u32, 77, &[]).expect("frame alloc");
    let addr = c.resolve(f).expect("resolve frame");
    let layout = c.layout_debug();
    assert_eq!(layout.runs, 1);
    assert_eq!(layout.pages_total, 8, "7.9 MiB = contiguous 8-page run");
    assert_eq!(layout.page_states[0], PageState::Full);

    let total = ((frame_size as u32) + 8).div_ceil(16) * 16;
    {
        let mut h = c.heap_lock().lock();
        let chunk = vec![0xABu8; 64 * 1024];
        let mut off = 8u32;
        while off + chunk.len() as u32 <= total {
            h.write_bytes(addr, off, &chunk).expect("frame write");
            off += chunk.len() as u32;
        }
        let back = h.read_bytes(addr, off - 16, 16).expect("tail read");
        assert!(back.iter().all(|&b| b == 0xAB));
    }
    let snap = c.snapshot();
    assert_eq!(snap.large_allocs, 1);
    assert_eq!(snap.large_bytes, total as u64);

    {
        let mut h = c.heap_lock().lock();
        assert!(h.dealloc(addr), "dealloc of a run object");
    }
    let layout = c.layout_debug();
    assert_eq!(layout.runs, 0);
    assert_eq!(layout.free_runs, vec![(0u32, 8u32)], "run returned whole");
    let f2 = c
        .alloc(frame_size as u32, 78, &[])
        .expect("realloc frame from free chain");
    let _ = c.resolve(f2).unwrap();
    let layout = c.layout_debug();
    assert_eq!(layout.runs, 1);
    assert_eq!(layout.pages_total, 8, "reused the same 8 pages");
}

#[test]
fn run_larger_than_heap_fails_cleanly() {
    let mut c = core();
    let e = c
        .alloc((3840 * 2160 * 4) as u32, 1, &[])
        .expect_err("32-page run cannot fit an 8-page heap");
    assert!(matches!(e, MemError::OutOfMemory { .. }));
    assert!(c.alloc(64, 1, &[]).is_ok());
}

#[test]
fn live_run_survives_gc_churn() {
    let mut c = MemoryCore::new(HeapConfig {
        max_pages: 16,
        ..cfg()
    });

    let frame_size = 1920 * 1080 * 4;
    let frame = c
        .alloc_global(frame_size as u32, 77, &[])
        .expect("frame alloc");
    let addr = c.resolve(frame).expect("resolve frame");
    let total = ((frame_size as u32) + 8).div_ceil(16) * 16;
    let filled_end;
    {
        let mut h = c.heap_lock().lock();
        let chunk = vec![0xCDu8; 64 * 1024];
        let mut off = 8u32;
        while off + chunk.len() as u32 <= total {
            h.write_bytes(addr, off, &chunk).expect("frame write");
            off += chunk.len() as u32;
        }
        filled_end = off;
    }

    for _ in 0..20_000 {
        c.alloc(56, 90, &[]).expect("churn");
    }
    let report = c.collect(&[]);
    assert_eq!(report.live_objects, 1, "only the JNI-global frame is live");

    // The sweep must never free the pages of a live run.
    let frame_page = addr >> PAGE_BITS;
    let layout = c.layout_debug();
    assert_eq!(layout.runs, 1, "the live run is still tracked");
    assert!(
        layout
            .free_runs
            .iter()
            .all(|&(s, l)| s >= frame_page + 8 || s + l <= frame_page),
        "no run page in the free chain: free_runs={:?} frame_page={}",
        layout.free_runs,
        frame_page
    );

    {
        let h = c.heap_lock().lock();
        let hdr = h
            .read_bytes(addr, 0, 8)
            .expect("frame header read after GC");
        assert_eq!(&hdr[0..4], &77u32.to_le_bytes(), "header intact");
        let tail = h
            .read_bytes(addr, filled_end - 16, 16)
            .expect("frame tail read after GC");
        assert!(tail.iter().all(|&b| b == 0xCD), "payload intact");
        let end = h
            .read_bytes(addr, total - 16, 16)
            .expect("frame end read after GC");
        assert!(end.iter().all(|&b| b == 0), "zeroed tail intact");
    }
}

#[test]
fn run_ref_slot_survives_across_collect() {
    let mut c = core();

    let referent = c.alloc(56, 7, &[]).expect("referent alloc");
    let addr_small = c.resolve(referent).expect("resolve referent");

    let holder = c
        .alloc(200 * 1024, 42, &[8])
        .expect("run alloc with refs");
    let addr_holder = c.resolve(holder).expect("resolve holder");
    {
        let mut h = c.heap_lock().lock();
        h.write_bytes(addr_holder, 8, &addr_small.to_le_bytes())
            .expect("write ref slot");
    }

    for _ in 0..2000 {
        c.alloc(56, 91, &[]).expect("churn");
    }
    let report = c.collect(&[holder]);
    assert_eq!(
        report.live_objects, 2,
        "object referenced only from a run ref slot must survive"
    );

    assert_eq!(c.resolve(referent).expect("resolve referent"), addr_small);
    let h = c.heap_lock().lock();
    assert!(
        h.read_bytes(addr_small, 0, 8).is_ok(),
        "referent not reclaimed"
    );
    let slot = h
        .read_bytes(addr_holder, 8, 4)
        .expect("ref slot read")
        .to_vec();
    assert_eq!(
        u32::from_le_bytes(slot.try_into().unwrap()),
        addr_small,
        "ref slot intact"
    );
}

/// A run object's ref slots must be scanned on all of its pages, not just the first.
#[test]
fn run_ref_slots_on_later_pages_survive_collect() {
    let probe = |off: u32, label: &str| {
        let mut c = core();
        let referent = c.alloc(56, 7, &[]).expect("referent alloc");
        let addr_small = c.resolve(referent).expect("resolve referent");
        let holder = c
            .alloc(2 * 1024 * 1024, 42, &[off])
            .expect("run alloc with refs");
        let addr_holder = c.resolve(holder).expect("resolve holder");
        {
            let mut h = c.heap_lock().lock();
            h.write_bytes(addr_holder, off, &addr_small.to_le_bytes())
                .expect("write ref slot");
            let slot = h
                .read_bytes(addr_holder, off, 4)
                .expect("slot read")
                .to_vec();
            assert_eq!(
                u32::from_le_bytes(slot.try_into().unwrap()),
                addr_small,
                "{label}: slot writes/reads exact pre-GC"
            );
        }
        for _ in 0..2000 {
            c.alloc(56, 91, &[]).expect("churn");
        }
        let report = c.collect(&[holder]);
        assert_eq!(
            report.live_objects, 2,
            "{label}: object referenced only from a cross-page run ref \
             slot must survive (run + referent)"
        );
        assert_eq!(
            c.resolve(referent).expect("resolve referent"),
            addr_small,
            "{label}: referent address stable"
        );
        let h = c.heap_lock().lock();
        assert!(
            h.read_bytes(addr_small, 0, 8).is_ok(),
            "{label}: referent not reclaimed"
        );
        let slot = h
            .read_bytes(addr_holder, off, 4)
            .expect("slot read after GC")
            .to_vec();
        assert_eq!(
            u32::from_le_bytes(slot.try_into().unwrap()),
            addr_small,
            "{label}: ref slot intact after GC"
        );
    };

    let page_size = PAGE_SIZE as u32;
    probe(page_size - 16 - 40, "P6 page-0 control");
    probe(page_size - 16, "P7 run page-1 slot");
    // Ref offsets need no alignment, so a slot may straddle two pages.
    probe(page_size - 16 - 2, "P8 page-straddling slot");
}

#[test]
fn addresses_never_move() {
    let mut c = core();
    let keep = c.alloc(64, 1, &[]).expect("keep");
    let addr_keep = c.resolve(keep).expect("resolve");
    let marker: Vec<u8> = (0..64u32).map(|i| (i * 7) as u8).collect();
    {
        let mut h = c.heap_lock().lock();
        h.write_bytes(addr_keep, 8, &marker).expect("write");
    }

    for _ in 0..2000 {
        c.alloc(200, 2, &[]).expect("churn");
    }
    let report = c.collect(&[keep]);
    assert_eq!(report.live_objects, 1);

    assert_eq!(c.resolve(keep).expect("resolve after GC"), addr_keep);
    let h = c.heap_lock().lock();
    assert_eq!(h.read_bytes(addr_keep, 8, 64).expect("read"), marker);
}

#[test]
fn session_reset_is_bulk_and_touches_no_gc_path() {
    let mut c = core();

    for _ in 0..500 {
        c.alloc(100, 1, &[]).expect("alloc");
    }
    let root = c.alloc(64, 1, &[]).expect("root");
    let report = c.collect(&[root]);
    assert!(report.pause_ns > 0, "a pause was recorded");
    let snap_before = c.snapshot();
    assert_eq!(snap_before.gc_count, 1);
    assert!(snap_before.alloc_bytes > 0);

    let t0 = Instant::now();
    c.reset_session();
    let reset = t0.elapsed();

    let layout = c.layout_debug();
    assert_eq!(layout.pages_total, 0, "every page dropped");
    assert_eq!(layout.bytes_in_use, 0);
    assert_eq!(c.live_handles(), 0, "handle table dropped to null slot");
    assert!(matches!(c.resolve(root), Err(MemError::StaleHandle)));
    assert!(reset < Duration::from_millis(100), "reset is fast");

    let snap_after = c.snapshot();
    assert_eq!(snap_after.gc_count, 1, "reset did not collect");
    assert_eq!(snap_after.pause_max_ns, snap_before.pause_max_ns);
    assert_eq!(snap_after.alloc_bytes, snap_before.alloc_bytes);
    assert_eq!(snap_after.bytes_in_use, 0);

    let again = c.alloc(64, 1, &[]).expect("post-reset alloc");
    assert!(c.resolve(again).is_ok());
    assert_eq!(c.layout_debug().pages_total, 1);
}

#[test]
fn heapstats_counters_and_live_set() {
    let mut c = core();

    for _ in 0..10_000 {
        c.alloc(120, 3, &[]).expect("alloc");
    }
    let snap = c.snapshot();
    assert_eq!(snap.alloc_objects, 10_000);
    assert_eq!(snap.alloc_bytes, 10_000 * 128);
    std::thread::sleep(Duration::from_millis(20));
    let snap = c.snapshot();
    assert!(snap.alloc_objects_per_sec > 0.0, "#1 objects/s hook");
    assert!(snap.alloc_bytes_per_sec > 0.0, "#1 bytes/s hook");

    let mut chain: Vec<JRef> = Vec::new();
    for _ in 0..3 {
        chain.push(c.alloc(56, 4, &[8]).expect("chain"));
    }
    {
        let addrs: Vec<u32> = chain
            .iter()
            .map(|r| c.resolve(*r).expect("resolve"))
            .collect();
        let mut h = c.heap_lock().lock();
        for i in 0..2 {
            h.write_bytes(addrs[i], 8, &addrs[i + 1].to_le_bytes()).unwrap();
        }
    }
    for _ in 0..1000 {
        c.alloc(120, 5, &[]).expect("garbage");
    }
    let report = c.collect(&[chain[0]]);
    assert_eq!(report.live_objects, 3, "#2 live objects");
    assert_eq!(report.live_bytes, 3 * 64, "#2 live bytes");
    let snap = c.snapshot();
    assert_eq!(snap.live_objects, 3);
    assert_eq!(snap.live_bytes, 192);

    assert_eq!(snap.gc_count, 1);
    assert!(snap.pause_max_ns > 0);
    assert!(snap.pause_p50_ns <= snap.pause_p95_ns);
    assert!(snap.pause_p95_ns <= snap.pause_p99_ns);
    assert!(snap.pause_p99_ns <= snap.pause_max_ns);

    assert_eq!(snap.mark_objects, 3);
    assert!(snap.mark_objects_per_sec.is_finite());
    assert!(snap.sweep_pages_per_sec.is_finite());
    // Zero if the clock saw no time pass.
    assert_eq!(snap.mark_objects_per_sec > 0.0, report.mark_ns > 0);
    assert_eq!(snap.sweep_pages_per_sec > 0.0, report.sweep_ns > 0);

    assert_eq!(snap.large_allocs, 0);

    assert!(snap.pages_total >= 1);
    assert!(snap.free_pages < snap.pages_total);

    assert_eq!(snap.alloc_stalls, 0);
    assert_eq!(snap.alloc_stall_ns, 0);
}

#[test]
fn gc_trigger_uses_growth_factor() {
    let lock = HeapLock::new(HeapConfig {
        max_pages: 8,
        gc_factor_num: 3,
        gc_factor_den: 2,
        min_gc_bytes: 64,
    });
    let mut h = lock.lock();
    let root = h.alloc(1024, 1, &[]).expect("alloc");
    let r = h.collect(&[root]);
    assert_eq!(r.live_bytes, 1040);
    // In use equals live (1040 B), under 1.5 times that: no collection.
    assert!(!h.should_collect());
    h.alloc(1024, 2, &[]).expect("alloc 2");
    assert!(h.should_collect(), "in-use > last_live × 1.5");
    h.collect(&[root]);
    assert!(!h.should_collect());
    assert!(h.collect_if_needed(&[root]).is_none());
}

#[test]
fn free_lists_are_per_size_class() {
    let mut c = core();
    let a = c.alloc(24, 1, &[]).expect("a");
    let b = c.alloc(120, 2, &[]).expect("b");
    let _cc = c.alloc(24, 3, &[]).expect("c");
    let _ = (a, b);
    let r = c.collect(&[]);
    assert_eq!(r.live_objects, 0);

    let hits0 = c.snapshot().free_list_hits;
    c.alloc(24, 4, &[]).expect("reuse 32");
    assert_eq!(c.snapshot().free_list_hits - hits0, 1);
    c.alloc(120, 5, &[]).expect("reuse 128");
    assert_eq!(c.snapshot().free_list_hits - hits0, 2);
}

#[test]
fn hostile_inputs_never_panic() {
    let mut c = core();
    let obj = c.alloc(64, 1, &[]).expect("obj");
    let addr = c.resolve(obj).expect("resolve");

    assert!(matches!(
        c.alloc(u32::MAX, 1, &[]),
        Err(MemError::AllocationTooLarge)
    ));
    assert!(matches!(
        c.alloc(0xFFFF_FFF0, 1, &[]),
        Err(MemError::AllocationTooLarge)
    ));
    assert!(matches!(
        c.alloc(64, 1, &[u32::MAX]),
        Err(MemError::InvalidRefOffset)
    ));
    assert!(matches!(
        c.alloc(64, 1, &[SMALL_MAX]),
        Err(MemError::InvalidRefOffset)
    ));

    // Roots that are not object starts are skipped, never followed. These roots are addresses, not
    // handles.
    let report = {
        let mut h = c.heap_lock().lock();
        h.collect(&[
            addr,
            addr + 4,
            (100u32 << PAGE_BITS),
            (0u32 << PAGE_BITS) | (PAGE_SIZE as u32 - 1),
            u32::MAX,
        ])
    };
    assert_eq!(report.skipped_roots, 4);
    assert_eq!(report.live_objects, 1, "the real object survived");

    {
        let h = c.heap_lock().lock();
        assert!(matches!(h.read_bytes(u32::MAX, 0, 4), Err(MemError::InvalidAddress)));
        assert!(matches!(h.read_bytes(addr, u32::MAX, 4), Err(MemError::InvalidAddress)));
        assert!(matches!(h.read_bytes(addr, 0, u32::MAX), Err(MemError::InvalidAddress)));
    }
    {
        let mut h = c.heap_lock().lock();
        assert!(!h.dealloc(u32::MAX), "dealloc of garbage is a clean no-op");
        assert!(!h.dealloc(addr + 4), "interior pointer is not an object");
    }

    assert!(c.alloc(64, 1, &[]).is_ok());
}

#[test]
fn deep_reference_chain_marks_iteratively() {
    // A recursive mark would overflow the host stack on a 50 000 link chain.
    let lock = HeapLock::new(HeapConfig {
        max_pages: 16,
        ..cfg()
    });
    let head = {
        let mut h = lock.lock();
        let n = 50_000usize;
        let mut addrs = Vec::with_capacity(n);
        for i in 0..n {
            addrs.push(h.alloc(56, 1, &[8]).expect("chain alloc"));
            let _ = i;
        }
        for i in 0..n - 1 {
            h.write_bytes(addrs[i], 8, &addrs[i + 1].to_le_bytes())
                .expect("write ref");
        }
        addrs[0]
    };
    let r = {
        let mut h = lock.lock();
        h.collect(&[head])
    };
    assert_eq!(r.marked_objects, 50_000, "whole chain marked");
    assert_eq!(r.live_objects, 50_000);
}

#[test]
fn heap_lock_serializes_concurrent_allocation() {
    use std::sync::Arc;
    let lock = Arc::new(HeapLock::new(HeapConfig {
        max_pages: 64,
        ..cfg()
    }));
    let threads: Vec<_> = (0..4u32)
        .map(|t| {
            let lock = Arc::clone(&lock);
            std::thread::spawn(move || {
                for i in 0..500 {
                    let mut h = lock.lock();
                    h.alloc(64 + i % 7, t, &[]).expect("concurrent alloc");
                }
            })
        })
        .collect();
    for j in threads {
        j.join().expect("thread");
    }
    let snap = lock.snapshot();
    assert_eq!(snap.alloc_objects, 2000, "every allocation accounted");
    let (stalls, stall_ns) = lock.stall_counters();
    let _ = (stalls, stall_ns);
}

#[test]
#[ignore = "measurement harness: run with --release --ignored --nocapture"]
fn measure_alloc_rate_and_live_set() {
    let mut c = MemoryCore::new(HeapConfig {
        max_pages: 256,
        ..cfg()
    });

    let mut menu: Vec<JRef> = Vec::new();
    for _ in 0..200 {
        menu.push(c.alloc_global(200, 1, &[8]).expect("menu"));
    }
    {
        let addrs: Vec<u32> = menu
            .iter()
            .map(|r| c.resolve(*r).expect("resolve"))
            .collect();
        let mut h = c.heap_lock().lock();
        for i in 0..199 {
            h.write_bytes(addrs[i], 8, &addrs[i + 1].to_le_bytes()).unwrap();
        }
    }
    let roots: Vec<JRef> = vec![menu[0]];

    let ticks = 50;
    let t0 = Instant::now();
    for _ in 0..ticks {
        for _ in 0..25 {
            c.alloc(88, 2, &[]).expect("timer task");
        }
        for _ in 0..32 {
            c.alloc(120, 3, &[]).expect("sb chain");
        }
        for _ in 0..16 {
            c.alloc(56, 4, &[]).expect("listener");
        }
        let _ = c.collect_if_needed(&roots);
        std::thread::sleep(Duration::from_millis(40));
    }
    let wall = t0.elapsed();

    let final_report = c.collect(&roots);
    let s = c.snapshot();
    println!("=== allocation and collection ===");
    println!("wall: {:?} for {} ticks of 40 ms", wall, ticks);
    println!(
        "allocation rate: {:.1} MiB/s, {:.0} objects/s (alloc_bytes={}, alloc_objects={})",
        s.alloc_bytes_per_sec / (1024.0 * 1024.0),
        s.alloc_objects_per_sec,
        s.alloc_bytes,
        s.alloc_objects
    );
    println!(
        "live set after GC: {} objects, {} bytes (menu state = 200 chained + globals)",
        final_report.live_objects, final_report.live_bytes
    );
    println!(
        "pauses: gc_count={}, p50={}µs p95={}µs p99={}µs max={}µs",
        s.gc_count,
        s.pause_p50_ns / 1000,
        s.pause_p95_ns / 1000,
        s.pause_p99_ns / 1000,
        s.pause_max_ns / 1000
    );
    println!(
        "throughput: mark {:.0} obj/s, sweep {:.0} pages/s",
        s.mark_objects_per_sec, s.sweep_pages_per_sec
    );
    let layout = c.layout_debug();
    println!(
        "fragmentation: pages={}, free_pages={}, largest_free_run={}, coalesce_hits={}, free_list_hits={}",
        layout.pages_total,
        s.free_pages,
        s.largest_free_run_pages,
        s.coalesce_hits,
        s.free_list_hits
    );
    println!("stalls: {} ({} ns)", s.alloc_stalls, s.alloc_stall_ns);

    assert_eq!(final_report.live_objects, 200, "menu state intact");
}

#[test]
#[ignore = "measurement harness: run with --release --ignored --nocapture"]
fn measure_large_array_cost_and_fragmentation() {
    let mut c = MemoryCore::new(HeapConfig {
        max_pages: 256,
        ..cfg()
    });
    let frame = (1920 * 1080 * 4) as u32;

    for _ in 0..2000 {
        c.alloc(120, 1, &[]).expect("churn");
    }
    let _ = c.collect(&[]);

    let iterations = 25;
    let t0 = Instant::now();
    for _ in 0..iterations {
        let f = c.alloc(frame, 2, &[]).expect("frame");
        let addr = c.resolve(f).expect("resolve");
        {
            let mut h = c.heap_lock().lock();
            let chunk = vec![0u8; 256 * 1024];
            let total = (frame + 8).div_ceil(16) * 16;
            let mut off = 8u32;
            while off + chunk.len() as u32 <= total {
                h.write_bytes(addr, off, &chunk).expect("fill");
                off += chunk.len() as u32;
            }
        }
        for _ in 0..100 {
            c.alloc(120, 3, &[]).expect("churn");
        }
        {
            let mut h = c.heap_lock().lock();
            assert!(h.dealloc(addr), "frame free");
        }
        std::thread::sleep(Duration::from_millis(40));
    }
    let wall = t0.elapsed();

    let s = c.snapshot();
    println!("=== large arrays ===");
    println!(
        "7.9 MiB int[] loop: {} iterations in {:?} → avg {:.3} ms/iter (alloc+fill+free)",
        iterations,
        wall,
        (wall.as_secs_f64() / iterations as f64) * 1000.0
    );
    println!(
        "large alloc cost: avg={}µs max={}µs (allocs={}, bytes={})",
        s.large_avg_ns / 1000,
        s.large_max_ns / 1000,
        s.large_allocs,
        s.large_bytes
    );
    println!(
        "run fragmentation: largest_free_run={} pages, free_pages={}, total_pages={}",
        s.largest_free_run_pages, s.free_pages, s.pages_total
    );
    assert_eq!(s.large_allocs, iterations as u64);
}

const _FLAG_USE: (u8, u8) = (FLAG_GLOBAL, FLAG_LIVE);

#[test]
fn clone_shares_one_heap() {
    let mut a = core();
    let mut b = a.clone();

    let g = a.alloc_global(64, 7, &[]).expect("alloc through a");
    assert_eq!(b.resolve(g).expect("resolve through clone"), a.resolve(g).unwrap());
    assert!(b.heap_lock().snapshot().bytes_in_use > 0);
    b.delete(g).expect("delete through clone");
    assert!(matches!(a.resolve(g), Err(MemError::StaleHandle)));
}
