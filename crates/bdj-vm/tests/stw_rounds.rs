//! Collections against threads that are neither running nor blocked in a native.

mod common;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};
use std::time::Duration;

use bdj_vm::{Machine, MapClassLoader, Value};
use common::{Assembler, Field, Method};

const PUBLIC_STATIC: u16 = 0x0009;

/// `class t/Slow { static int x; static { while (t/Use.busy() != 0); x = 5; } }`
fn slow_class() -> Vec<u8> {
    let mut a = Assembler::new();
    let this = a.class("t/Slow");
    let object = a.class("java/lang/Object");
    let user = a.class("t/Use");
    let busy = a.name_and_type("busy", "()I");
    let busy = a.methodref(user, busy).to_be_bytes();
    let x = a.name_and_type("x", "I");
    let x = a.fieldref(this, x).to_be_bytes();
    let code = vec![0xb8, busy[0], busy[1], 0x9a, 0xff, 0xfd, 0x08, 0xb3, x[0], x[1], 0xb1];
    let field = Field { access: PUBLIC_STATIC, name_idx: a.utf8("x"), desc_idx: a.utf8("I") };
    let clinit = Method::java(0x0008, a.utf8("<clinit>"), a.utf8("()V"), 1, 0, code);
    a.build(this, Some(object), 0x0021, &[field], &[clinit])
}

/// `class t/Use { static native int busy(); static int get() { return t/Slow.x; } }`
fn user_class() -> Vec<u8> {
    let mut a = Assembler::new();
    let this = a.class("t/Use");
    let object = a.class("java/lang/Object");
    let slow = a.class("t/Slow");
    let x = a.name_and_type("x", "I");
    let x = a.fieldref(slow, x).to_be_bytes();
    let busy = Method::native(PUBLIC_STATIC | 0x0100, a.utf8("busy"), a.utf8("()I"));
    let get = Method::java(PUBLIC_STATIC, a.utf8("get"), a.utf8("()I"), 1, 0, vec![0xb2, x[0], x[1], 0xac]);
    a.build(this, Some(object), 0x0021, &[], &[busy, get])
}

/// The initializing thread stops for the collection, so the thread waiting for the class must
/// stop too or neither moves again.
#[test]
fn a_round_completes_while_a_thread_waits_for_a_class_initializer() {
    let mut loader = MapClassLoader::new();
    loader.insert("java/lang/Object", common::object_class_bytes());
    loader.insert("t/Slow", slow_class());
    loader.insert("t/Use", user_class());
    let mut m = Machine::new(Box::new(loader));
    // The test runs its own rounds.
    m.set_collect_always(false);
    let (busy, started) = (Arc::new(AtomicBool::new(true)), Arc::new(AtomicBool::new(false)));
    {
        let (busy, started) = (Arc::clone(&busy), Arc::clone(&started));
        m.register_native("t/Use", "busy", "()I", move |_, _| {
            started.store(true, Ordering::Release);
            Ok(Some(Value::Int(i32::from(busy.load(Ordering::Acquire)))))
        });
    }
    let gate = m.stw_gate();
    let (tx, rx) = mpsc::channel();
    let threads: Vec<_> = (0..2)
        .map(|_| {
            let (parts, gate, tx) = (m.fork_parts(), Arc::clone(&gate), tx.clone());
            let t = std::thread::spawn(move || {
                gate.join_session();
                let got = Machine::from_parts(parts).invoke_static("t/Use", "get", "()I", &[]);
                gate.leave_session();
                tx.send(format!("{got:?}")).unwrap();
            });
            while !started.load(Ordering::Acquire) {
                std::thread::yield_now();
            }
            t
        })
        .collect();
    std::thread::sleep(Duration::from_millis(50));

    gate.join_session();
    let (round_tx, round_rx) = mpsc::channel();
    let round = {
        let gate = Arc::clone(&gate);
        std::thread::spawn(move || {
            assert!(gate.request());
            gate.wait_for_parked();
            gate.release();
            round_tx.send(()).unwrap();
        })
    };
    round_rx.recv_timeout(Duration::from_secs(20)).expect("the round completes");
    gate.leave_session();
    busy.store(false, Ordering::Release);
    for _ in &threads {
        assert_eq!(rx.recv_timeout(Duration::from_secs(20)).unwrap(), "Ok(Some(Int(5)))");
    }
    threads.into_iter().for_each(|t| t.join().unwrap());
    round.join().unwrap();
}
