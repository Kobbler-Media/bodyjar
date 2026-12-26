//! Workloads that run the collector under pressure, through the public heap API only. The
//! `#[ignore]`d tests print measurements; run them in release with `--ignored --nocapture
//! --test-threads=1`.

use std::time::Instant;

use bdj_vm::mem::heap::{HeapConfig, PAGE_SIZE};
use bdj_vm::mem::JRef;
use bdj_vm::mem::MemoryCore;

fn core() -> MemoryCore {
    MemoryCore::new(HeapConfig {
        max_pages: 8,
        gc_factor_num: 3,
        gc_factor_den: 2,
        min_gc_bytes: 4096,
    })
}

fn split(addr: u32) -> (u32, u32) {
    (addr >> 20, addr & ((1 << 20) - 1))
}

fn fill(core: &mut MemoryCore, addr: u32, total: u32, seed: u8) {
    let payload: Vec<u8> = (0..(total - 8)).map(|i| seed.wrapping_add(i as u8)).collect();
    let mut h = core.heap_lock().lock();
    h.write_bytes(addr, 8, &payload).expect("payload write");
}

fn check(core: &MemoryCore, addr: u32, total: u32, seed: u8) {
    let payload: Vec<u8> = (0..(total - 8)).map(|i| seed.wrapping_add(i as u8)).collect();
    let h = core.heap_lock().lock();
    assert_eq!(
        h.read_bytes(addr, 8, total - 8).expect("payload read"),
        payload,
        "payload intact at {addr:#x}"
    );
}

#[test]
fn churn_survives_reclamation_no_false_oom() {
    let mut c = core();
    const CYCLES: u32 = 300;
    const PER_CYCLE: u32 = 500;
    let mut roots: Vec<JRef> = Vec::new();
    let mut reclaimed_total = 0u64;
    let mut collects = 0u64;

    for cycle in 0..CYCLES {
        for i in 0..PER_CYCLE {
            let r = c
                .alloc(56, 7, &[])
                .expect("alloc under churn must never false-OOM");
            if i % 10 == 0 {
                let addr = c.resolve(r).expect("resolve kept");
                fill(&mut c, addr, 64, 7);
                roots.push(r);
            }
        }
        if let Some(report) = c.collect_if_needed_with_reclaim(&roots) {
            reclaimed_total += report.handles_reclaimed;
            collects += 1;
            assert!(
                c.live_handles() <= roots.len(),
                "cycle {cycle}: handle table leaked {} dead slots",
                c.live_handles() as i64 - roots.len() as i64
            );
        }
    }
    assert!(collects > 0, "the small heap must actually collect");

    assert_eq!(roots.len(), (CYCLES * PER_CYCLE / 10) as usize);
    for r in &roots {
        let addr = c.resolve(*r).expect("kept root resolves");
        let (page, _) = split(addr);
        assert!(page < 8, "kept object still on the heap");
        check(&c, addr, 64, 7);
    }
    assert!(
        reclaimed_total > 50_000,
        "reclamation must actually run under churn (got {reclaimed_total})"
    );
}

#[test]
fn deep_chain_under_churn_survives() {
    const LEN: u32 = 150;
    let mut c = core();

    // Node i's ref slot at offset 8 holds node i+1's address. The checked payload starts at offset
    // 12.
    let mut nodes: Vec<JRef> = Vec::with_capacity(LEN as usize);
    for i in 0..LEN {
        let r = c.alloc(56, 100, &[8]).expect("chain node alloc");
        let addr = c.resolve(r).expect("resolve");
        let payload: Vec<u8> = (4..56u32).map(|k| (i as u8).wrapping_add(k as u8)).collect();
        let mut h = c.heap_lock().lock();
        h.write_bytes(addr, 12, &payload).expect("payload write");
        drop(h);
        nodes.push(r);
    }
    let addrs: Vec<u32> = nodes.iter().map(|r| c.resolve(*r).expect("resolve")).collect();
    {
        let mut h = c.heap_lock().lock();
        for w in addrs.windows(2) {
            h.write_bytes(w[0], 8, &w[1].to_le_bytes())
                .expect("link write");
        }
    }

    for cycle in 0..5 {
        for _ in 0..2000 {
            c.alloc(56, 91, &[]).expect("churn alloc");
        }
        let report = c.collect_with_reclaim(&[nodes[0]]);
        assert_eq!(
            report.live_objects, LEN as u64,
            "cycle {cycle}: the whole chain must survive from the head"
        );
    }

    let h = c.heap_lock().lock();
    for (i, addr) in addrs.iter().enumerate() {
        let slot = h.read_bytes(*addr, 8, 4).expect("slot read").to_vec();
        let next = u32::from_le_bytes(slot.try_into().unwrap());
        if i + 1 < LEN as usize {
            assert_eq!(next, addrs[i + 1], "node {i} links to node {}", i + 1);
        } else {
            assert_eq!(next, 0, "tail slot is null");
        }
    }
    drop(h);
    for (i, addr) in addrs.iter().enumerate() {
        let payload: Vec<u8> = (4..56u32).map(|k| (i as u8).wrapping_add(k as u8)).collect();
        let h = c.heap_lock().lock();
        assert_eq!(
            h.read_bytes(*addr, 12, 52).expect("payload read"),
            payload,
            "node {i} payload intact"
        );
    }
}

#[test]
fn large_ref_array_run_slots_real_referents_survive() {
    let mut c = core();

    // 300k slots make a 1.2 MB object, a run of two pages.
    const SLOTS: u32 = 300_000;
    let total = 16 + 4 * SLOTS;
    let ps = PAGE_SIZE as u32;
    let offsets = vec![
        16,
        ps - 16,
        ps + 8 - 16,
        ps - 2,
        total - 4,
    ];
    let referents: Vec<JRef> = offsets
        .iter()
        .map(|_| c.alloc(56, 7, &[]).expect("referent alloc"))
        .collect();
    let holder = c
        .alloc(total - 16, 42, &offsets)
        .expect("large ref-array alloc");
    let addr_holder = c.resolve(holder).expect("resolve holder");
    let addr_refs: Vec<u32> = referents.iter().map(|r| c.resolve(*r).expect("resolve")).collect();
    {
        let mut h = c.heap_lock().lock();
        for (off, addr) in offsets.iter().zip(&addr_refs) {
            h.write_bytes(addr_holder, *off, &addr.to_le_bytes())
                .expect("slot write");
        }
    }
    for (i, addr) in addr_refs.iter().enumerate() {
        fill(&mut c, *addr, 64, 10 + i as u8);
    }

    for _ in 0..3000 {
        c.alloc(56, 91, &[]).expect("churn alloc");
    }
    let report = c.collect(&[holder]);
    assert_eq!(
        report.live_objects,
        1 + referents.len() as u64,
        "run + every referent held ONLY from a run ref slot must survive"
    );

    let h = c.heap_lock().lock();
    for (off, addr) in offsets.iter().zip(&addr_refs) {
        let slot = h.read_bytes(addr_holder, *off, 4).expect("slot read").to_vec();
        assert_eq!(
            u32::from_le_bytes(slot.try_into().unwrap()),
            *addr,
            "slot at in-object offset {off} intact after GC"
        );
    }
    drop(h);
    for (i, addr) in addr_refs.iter().enumerate() {
        check(&c, *addr, 64, 10 + i as u8);
    }
}

#[test]
fn run_to_run_refs_survive() {
    let mut c = core();

    let ps = PAGE_SIZE as u32;
    let a = c
        .alloc(3 * 1024 * 1024 - 16, 42, &[16, ps - 16])
        .expect("run A");
    let b = c
        .alloc(2 * 1024 * 1024 - 16, 42, &[ps + 8 - 16])
        .expect("run B");
    let s = c.alloc(56, 7, &[]).expect("small S");
    let s2 = c.alloc(56, 7, &[]).expect("small S2");
    let addr_a = c.resolve(a).expect("resolve A");
    let addr_b = c.resolve(b).expect("resolve B");
    let addr_s = c.resolve(s).expect("resolve S");
    let addr_s2 = c.resolve(s2).expect("resolve S2");
    {
        let mut h = c.heap_lock().lock();
        h.write_bytes(addr_a, 16, &addr_b.to_le_bytes())
            .expect("A→B");
        h.write_bytes(addr_a, ps - 16, &addr_s.to_le_bytes())
            .expect("A→S");
        h.write_bytes(addr_b, ps + 8 - 16, &addr_s2.to_le_bytes())
            .expect("B→S2");
    }
    fill(&mut c, addr_s, 64, 21);
    fill(&mut c, addr_s2, 64, 22);

    for _ in 0..3000 {
        c.alloc(56, 91, &[]).expect("churn alloc");
    }
    let report = c.collect(&[a]);
    assert_eq!(
        report.live_objects, 4,
        "the run→run→small web must survive from the single run root"
    );

    let h = c.heap_lock().lock();
    for (addr, off, want) in [
        (addr_a, 16, addr_b),
        (addr_a, ps - 16, addr_s),
        (addr_b, ps + 8 - 16, addr_s2),
    ] {
        let slot = h.read_bytes(addr, off, 4).expect("slot read").to_vec();
        assert_eq!(
            u32::from_le_bytes(slot.try_into().unwrap()),
            want,
            "slot {addr:#x}+{off} intact"
        );
    }
    drop(h);
    check(&c, addr_s, 64, 21);
    check(&c, addr_s2, 64, 22);
}

#[test]
fn frame_buffers_under_menu_churn_no_false_oom() {
    let mut c = MemoryCore::new(HeapConfig::default());
    const FRAME: u32 = 1920 * 1080 * 4;
    const FRAMES: u32 = 25;
    const QUEUE_DEPTH: usize = 8;
    let mut queue: Vec<JRef> = Vec::new();

    for frame in 0..FRAMES {
        for _ in 0..200 {
            c.alloc(56, 7, &[]).expect("menu alloc under pressure");
        }

        let f = c
            .alloc(FRAME, 77, &[])
            .expect("frame alloc must not false-OOM");
        let addr = c.resolve(f).expect("resolve frame");
        {
            let mut h = c.heap_lock().lock();
            let chunk = vec![0xABu8; 4096];
            let off = FRAME + 8 - 4096;
            h.write_bytes(addr, off, &chunk).expect("tail write");
        }
        queue.push(f);
        if queue.len() > QUEUE_DEPTH {
            let old = queue.remove(0);
            c.delete(old).expect("delete old frame");
        }
        if c.collect_if_needed_with_reclaim(&queue).is_some() {
            assert!(
                c.live_handles() <= QUEUE_DEPTH,
                "frame {frame}: handle table unbounded after reclamation"
            );
        }
    }

    let snap = c.snapshot();
    assert_eq!(snap.large_allocs, FRAMES as u64, "all 25 frames took the run path");

    for f in queue.drain(..) {
        c.delete(f).expect("delete frame");
    }
    c.collect(&[]);
    let snap = c.snapshot();
    assert!(
        snap.largest_free_run_pages >= 8,
        "after teardown coalescing must restore a >=8-page run \
         (largest = {})",
        snap.largest_free_run_pages
    );
    assert!(snap.coalesce_hits > 0, "coalescing must fire under frame churn");
    assert!(c.alloc(FRAME, 77, &[]).is_ok(), "heap reusable after teardown");
}

#[test]
fn menu_churn_then_teardown_coalesces() {
    // 32 pages, so coalescing is what gets tested rather than running out of room.
    let mut c = MemoryCore::new(HeapConfig {
        max_pages: 32,
        gc_factor_num: 3,
        gc_factor_den: 2,
        min_gc_bytes: 4096,
    });

    let mut items: Vec<JRef> = Vec::new();
    for round in 0..3 {
        for i in 0..300 {
            let r = match i % 75 {
                0 => c.alloc(100 * 1024 - 8, 9, &[]),
                50 => c.alloc(200 * 1024, 11, &[]),
                _ => c.alloc(56, 7 + (i % 8) as u32, &[]),
            }
            .expect("menu alloc");
            items.push(r);
        }
        let mut n = items.len();
        let mut idx = n / 2;
        while idx < n {
            let r = items.remove(idx);
            c.delete(r).expect("scattered delete");
            n -= 1;
            idx += 3;
        }
        c.collect_if_needed_with_reclaim(&items);
        let mut seen: Vec<u32> =
            items.iter().map(|r| c.resolve(*r).expect("resolve item")).collect();
        let n = seen.len();
        seen.sort_unstable();
        seen.dedup();
        eprintln!("PROBE round {round}: items={n} unique={}", seen.len());
        assert_eq!(
            seen.len(),
            n,
            "round {round}: live items must not alias onto one block"
        );
    }

    for r in items.drain(..) {
        c.delete(r).expect("teardown delete");
    }
    let report = c.collect(&[]);
    assert_eq!(report.live_objects, 0, "everything died");
    let snap = c.snapshot();
    let pages = snap.pages_total;
    assert!(pages >= 2, "the churn must use several pages (got {pages})");
    // Only fully free pages return to the free list. A page with holes stays partial until its
    // holes are reused.
    assert!(
        snap.free_pages >= 1,
        "dead run-only pages must return to the free chain"
    );
    assert_eq!(snap.live_bytes, 0);
    println!(
        "FRAG after menu-churn teardown: pages={pages} free_pages={}          largest_free_run={} coalesce_hits={}",
        snap.free_pages, snap.largest_free_run_pages, snap.coalesce_hits
    );
    assert!(c.alloc(56, 7, &[]).is_ok());
    assert!(c.alloc(200 * 1024, 11, &[]).is_ok());

    let mut burst: Vec<JRef> = Vec::new();
    for i in 0..250u32 {
        let r = c.alloc(56, 7, &[]).expect("post-teardown small alloc");
        let addr = c.resolve(r).expect("resolve");
        let payload: Vec<u8> = (0..56u32).map(|k| (i + k) as u8).collect();
        let mut h = c.heap_lock().lock();
        h.write_bytes(addr, 8, &payload).expect("burst write");
        drop(h);
        burst.push(r);
    }
    c.collect_with_reclaim(&burst);
    let mut addrs: Vec<u32> = burst.iter().map(|r| c.resolve(*r).expect("resolve")).collect();
    let n = addrs.len();
    addrs.sort_unstable();
    addrs.dedup();
    assert_eq!(addrs.len(), n, "post-teardown smalls must land on distinct blocks");
    for (i, r) in burst.iter().enumerate() {
        let addr = c.resolve(*r).expect("resolve");
        let payload: Vec<u8> = (0..56u32).map(|k| (i as u32 + k) as u8).collect();
        let h = c.heap_lock().lock();
        assert_eq!(
            h.read_bytes(addr, 8, 56).expect("burst read"),
            payload,
            "burst object {i} intact"
        );
    }
}

#[test]
fn identity_stable_across_collections() {
    let mut c = core();
    let keep = c.alloc(56, 7, &[]).expect("alloc");
    let keep_addr = c.resolve(keep).expect("resolve");
    let id = c.assign_identity(keep).expect("identity 1");
    let other = c.alloc(56, 7, &[]).expect("alloc 2");
    let other_addr = c.resolve(other).expect("resolve");
    let id2 = c.assign_identity(other).expect("identity 2");
    assert_ne!(id, id2, "live objects never share an identity");
    assert_ne!(id, 0, "identity skips the 0 sentinel");

    for _ in 0..5 {
        let mut dead: Vec<JRef> = Vec::new();
        for _ in 0..1000 {
            dead.push(c.alloc(56, 7, &[]).expect("churn"));
        }
        for d in dead.drain(..500) {
            c.delete(d).expect("churn delete");
        }
        c.collect_with_reclaim(&[keep, other]);
    }

    let h = c.heap_lock().lock();
    assert_eq!(
        h.identity_of(keep_addr),
        Some(id),
        "identity stable across collections"
    );
    assert_eq!(h.identity_of(other_addr), Some(id2));
    drop(h);

    let fresh = c.alloc(56, 7, &[]).expect("fresh");
    let id3 = c.assign_identity(fresh).expect("identity 3");
    assert_ne!(id3, id);
    assert_ne!(id3, id2);
}

// The queue is the root set, so allocate, enqueue and collect happen under one lock.
#[test]
fn producer_consumer_queues_under_gc_no_loss() {
    use std::sync::{Arc, Mutex};

    struct Shared {
        core: MemoryCore,
        queue: Vec<JRef>,
        cycles: u64,
    }
    let shared = Arc::new(Mutex::new(Shared {
        core: MemoryCore::new(HeapConfig {
            max_pages: 8,
            gc_factor_num: 3,
            gc_factor_den: 2,
            min_gc_bytes: 4096,
        }),
        queue: Vec::new(),
        cycles: 0,
    }));

    let mut producers = Vec::new();
    for t in 0..2u32 {
        let shared = Arc::clone(&shared);
        producers.push(std::thread::spawn(move || {
            let class = 7 + t;
            for i in 0..1000u32 {
                let mut s = shared.lock().expect("shared lock");
                let r = s
                    .core
                    .alloc(56, class, &[])
                    .expect("producer alloc must not false-OOM");
                let addr = s.core.resolve(r).expect("resolve");
                {
                    let payload: Vec<u8> = (0..56u32).map(|k| (t + k) as u8).collect();
                    let mut h = s.core.heap_lock().lock();
                    h.write_bytes(addr, 8, &payload).expect("payload write");
                }
                if i % 2 == 0 {
                    s.queue.push(r);
                }
                if i % 250 == 249 {
                    let roots = s.queue.clone();
                    let report = s.core.collect_with_reclaim(&roots);
                    s.cycles += 1;
                    assert_eq!(
                        report.live_objects as usize,
                        roots.len(),
                        "everything enqueued survives the cycle"
                    );
                }
            }
        }));
    }
    for j in producers {
        j.join().expect("producer thread");
    }

    let handed = {
        let mut s = shared.lock().expect("shared lock");
        assert_eq!(s.cycles, 8, "both producers drove GC cycles");
        std::mem::take(&mut s.queue)
    };
    assert_eq!(handed.len(), 1000, "both producers' even objects handed on");
    let mut s = shared.lock().expect("shared lock");
    let report = s.core.collect_with_reclaim(&handed);
    assert_eq!(
        report.live_objects, 1000,
        "every handed-on object survives collection"
    );
    // `resolve` takes the heap lock, which is not reentrant, so resolve before locking.
    let addrs: Vec<u32> = handed
        .iter()
        .map(|r| s.core.resolve(*r).expect("handed-on JRef resolves"))
        .collect();
    let h = s.core.heap_lock().lock();
    let mut seen = [0usize; 2];
    for addr in &addrs {
        let hdr = h.read_bytes(*addr, 0, 8).expect("header read");
        let class = u32::from_le_bytes(hdr[0..4].try_into().unwrap());
        let t = match class {
            7 | 8 => (class - 7) as usize,
            other => panic!("unexpected class {other}"),
        };
        let payload: Vec<u8> = (0..56u32).map(|k| ((t as u32) + k) as u8).collect();
        assert_eq!(
            h.read_bytes(*addr, 8, 56).expect("payload read"),
            payload,
            "handed-on object {t}'s payload intact"
        );
        seen[t] += 1;
    }
    drop(h);
    assert!(seen[0] > 0 && seen[1] > 0, "both producers contributed");
    assert!(s.core.live_handles() <= 1000);
}

#[test]
#[ignore]
fn measure_alloc_rate_free_list_reuse() {
    const N: usize = 200_000;

    let mut c = MemoryCore::new(HeapConfig::default());
    let mut held: Vec<JRef> = Vec::with_capacity(N);
    let t = Instant::now();
    for _ in 0..N {
        held.push(c.alloc(56, 7, &[]).expect("bump alloc"));
    }
    let bump = t.elapsed().as_nanos() as f64 / N as f64;
    drop(held);

    // A large live set and frees in random order make every reuse insert in the middle of the
    // page's `allocs` list.
    const LIVE_FLOOR: usize = 100_000;
    let mut c2 = MemoryCore::new(HeapConfig::default());
    let mut floor: Vec<JRef> = Vec::with_capacity(LIVE_FLOOR);
    for _ in 0..LIVE_FLOOR {
        floor.push(c2.alloc(56, 7, &[]).expect("floor alloc"));
    }
    let mut held2: Vec<JRef> = Vec::with_capacity(4096);
    let mut rng = 0x2545F491u64;
    let mut iter2 = 0u64;
    let t = Instant::now();
    while iter2 < N as u64 {
        for _ in 0..2048 {
            held2.push(c2.alloc(56, 7, &[]).expect("scatter alloc"));
            iter2 += 1;
            if iter2 == N as u64 {
                break;
            }
        }
        for (i, r) in held2.iter().enumerate() {
            rng = rng.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            if (rng >> 33) % 2 == 1 {
                c2.delete(*r).expect("scattered free");
            } else {
                let _ = i;
            }
        }
        held2.clear();
        c2.collect_if_needed_with_reclaim(&floor);
    }
    let reuse = t.elapsed().as_nanos() as f64 / N as f64;
    drop(floor);

    let snap = c2.snapshot();
    println!(
        "ALLOC-RATE  bump: {bump:.1} ns/alloc | scattered reuse+GC: {reuse:.1} ns/alloc \
         (ratio {:.1}x)",
        reuse / bump
    );
    println!(
        "  reuse mode: gc_count={} live_objects={} alloc_objects={} free_list_hits={}",
        snap.gc_count, snap.live_objects, snap.alloc_objects, snap.free_list_hits
    );
}

#[test]
#[ignore]
fn measure_live_set_pause_percentiles() {
    for &live_target in &[10_000u32, 100_000, 1_000_000] {
        let mut c = MemoryCore::new(HeapConfig::default());
        let mut keep: Vec<JRef> = Vec::with_capacity(live_target as usize);
        let mut cycles = 0u64;
        let t = Instant::now();
        while (keep.len() as u32) < live_target {
            for _ in 0..5000 {
                keep.push(c.alloc(56, 7, &[]).expect("steady alloc"));
            }
            if c.collect_if_needed_with_reclaim(&keep).is_some() {
                cycles += 1;
            }
        }
        let elapsed = t.elapsed().as_nanos() as f64;
        let t2 = Instant::now();
        let report = c.collect_with_reclaim(&keep);
        let final_pause_ns = t2.elapsed().as_nanos() as u64;
        let snap = c.snapshot();
        println!(
            "LIVE-SET {live_target:>7}: live_objects={} live_bytes={}MiB gc_count={} \
             cycles_to_reach={} workload {:.1} ns/kept-obj",
            snap.live_objects,
            snap.live_bytes / (1024 * 1024),
            snap.gc_count,
            cycles,
            elapsed / live_target as f64
        );
        println!(
            "  pauses ns: p50={} p95={} p99={} max={} | final cycle: pause={final_pause_ns} \
             mark={}us sweep={}us marked={}",
            snap.pause_p50_ns,
            snap.pause_p95_ns,
            snap.pause_p99_ns,
            snap.pause_max_ns,
            report.mark_ns / 1000,
            report.sweep_ns / 1000,
            report.marked_objects
        );
        println!(
            "  throughput: mark {:.2}M obj/s final cycle (cumulative {:.2}M obj/s)",
            report.marked_objects.max(1) as f64 / (report.mark_ns.max(1) as f64 / 1e9) / 1e6,
            snap.mark_objects_per_sec / 1e6,
        );
        assert_eq!(snap.live_objects, live_target as u64, "live set intact");
    }
}

#[test]
#[ignore]
fn measure_teardown_reset_cost() {
    const TARGET_MIB: usize = 200;
    let mut c = MemoryCore::new(HeapConfig::default());
    let mut held: Vec<JRef> = Vec::new();
    let mut fills = Vec::new();

    for _round in 0..3 {
        while (c.snapshot().bytes_in_use as usize) < TARGET_MIB * PAGE_SIZE {
            for _ in 0..64 {
                held.push(c.alloc(56, 7, &[]).expect("fill small"));
            }
            held.push(c.alloc(100 * 1024 - 8, 9, &[]).expect("fill medium"));
            if held.len().is_multiple_of(4096) {
                held.push(c.alloc(300 * 1024, 11, &[]).expect("fill run"));
            }
        }
        let snap = c.snapshot();
        let pages = snap.pages_total;
        let t = Instant::now();
        c.reset_session();
        let ms = t.elapsed().as_nanos() as f64 / 1e6;
        fills.push((pages, ms));
        held.clear();
    }

    for (i, (pages, ms)) in fills.iter().enumerate() {
        println!(
            "TEARDOWN    reset #{i}: {:.3} ms over {} pages ({:.1} us/page, {:.2} MiB/ms)",
            ms,
            pages,
            ms * 1000.0 / *pages as f64,
            TARGET_MIB as f64 / ms
        );
    }
    let snap = c.snapshot();
    println!(
        "  cumulative stats survive reset: alloc_objects={} gc_count={} pages_total={}",
        snap.alloc_objects, snap.gc_count, snap.pages_total
    );
    assert!(c.alloc(56, 7, &[]).is_ok());
}
#[test]
#[ignore]
fn measure_stall_rate_under_contention() {
    use std::sync::Arc;

    use bdj_vm::mem::heap::HeapLock;

    const THREADS: usize = 4;
    const PER_THREAD: u32 = 20_000;
    let lock = Arc::new(HeapLock::new(HeapConfig {
        max_pages: 64,
        ..HeapConfig::default()
    }));
    let mut ts = Vec::new();
    let t = Instant::now();
    for tid in 0..THREADS {
        let lock = Arc::clone(&lock);
        ts.push(std::thread::spawn(move || {
            let mut held: Vec<u32> = Vec::new();
            for _i in 0..PER_THREAD {
                let mut h = lock.lock();
                let a = h
                    .alloc(56, (tid % 8) as u32 + 7, &[])
                    .expect("contended alloc");
                held.push(a);
                if held.len() > 4096 {
                    let mut idx = held.len() / 2;
                    while idx < held.len() {
                        let r = held.remove(idx);
                        h.dealloc(r);
                        idx += 3;
                    }
                }
            }
        }));
    }
    for j in ts {
        j.join().expect("thread");
    }
    let elapsed = t.elapsed().as_nanos() as f64;
    let snap = lock.snapshot();
    let (stalls, stall_ns) = lock.stall_counters();
    println!(
        "STALL-RATE: {} allocs in {:.1} ms ({:.1} ns/alloc) | stalls={} stall_ns={} \
         avg_stall={:.0} ns | stall time ratio {:.2}%",
        snap.alloc_objects,
        elapsed / 1e6,
        elapsed / snap.alloc_objects.max(1) as f64,
        stalls,
        stall_ns,
        if stalls > 0 { stall_ns as f64 / stalls as f64 } else { 0.0 },
        100.0 * stall_ns as f64 / elapsed,
    );
    assert_eq!(snap.alloc_objects, (THREADS as u32 * PER_THREAD) as u64);
}
