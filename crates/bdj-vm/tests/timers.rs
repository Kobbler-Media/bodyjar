//! `java.util.Timer` and `TimerTask` end to end. Every wait has a time limit, and every test
//! cancels its `Timer`, since an uncancelled one keeps its thread for the whole session.

#![allow(dead_code)]
#![allow(unused_imports)]

use std::time::{Duration, Instant};

use bdj_vm::{ClassLoader, Machine, MapClassLoader, Value};
mod common;
use common::{Assembler, Field, Method};

const ALOAD_0: u8 = 0x2a;
const ALOAD_1: u8 = 0x2b;
const ALOAD_2: u8 = 0x2c;
const ASTORE_1: u8 = 0x4c;
const ASTORE_2: u8 = 0x4d;
const ICONST_0: u8 = 0x03;
const ICONST_1: u8 = 0x04;
const IADD: u8 = 0x60;
const ISUB: u8 = 0x64;
const ILOAD_1: u8 = 0x1b;
const ISTORE_1: u8 = 0x3c;
const IFEQ: u8 = 0x99;
const IFNE: u8 = 0x9a;
const IF_ICMPLE: u8 = 0xa4;
const GOTO: u8 = 0xa7;
const RETURN: u8 = 0xb1;
const ARETURN: u8 = 0xb0;
const DUP: u8 = 0x59;
const NEW: u8 = 0xbb;
const INVOKESPECIAL: u8 = 0xb7;
const INVOKEVIRTUAL: u8 = 0xb6;
const INVOKESTATIC: u8 = 0xb8;
const GETSTATIC: u8 = 0xb2;
const PUTSTATIC: u8 = 0xb3;
const MONITORENTER: u8 = 0xc2;
const MONITOREXIT: u8 = 0xc3;
const ATHROW: u8 = 0xbf;
const LDC2_W: u8 = 0x14;
const LDC_W: u8 = 0x13;

const ACC_PUBLIC: u16 = 0x0001;
const ACC_STATIC: u16 = 0x0008;
const ACC_NATIVE: u16 = 0x0100;

struct Code {
    bytes: Vec<u8>,
    labels: std::collections::HashMap<String, usize>,
    patches: Vec<(usize, String)>,
}

impl Code {
    fn new() -> Self {
        Code {
            bytes: Vec::new(),
            labels: std::collections::HashMap::new(),
            patches: Vec::new(),
        }
    }
    fn pc(&self) -> usize {
        self.bytes.len()
    }
    fn op(&mut self, o: u8) {
        self.bytes.push(o);
    }
    fn op1(&mut self, o: u8, v: u8) {
        self.bytes.push(o);
        self.bytes.push(v);
    }
    fn op2(&mut self, o: u8, v: u16) {
        self.bytes.push(o);
        self.bytes.extend_from_slice(&v.to_be_bytes());
    }
    fn label(&mut self, name: &str) {
        self.labels.insert(name.to_string(), self.pc());
    }
    fn branch(&mut self, o: u8, name: &str) {
        let operand_pc = self.pc() + 1;
        self.bytes.push(o);
        self.bytes.extend_from_slice(&[0, 0]);
        self.patches.push((operand_pc, name.to_string()));
    }
    fn patch(self) -> Vec<u8> {
        let mut bytes = self.bytes;
        for (operand_pc, name) in &self.patches {
            let operand_pc = *operand_pc;
            let target = *self
                .labels
                .get(name.as_str())
                .unwrap_or_else(|| panic!("undefined label {name}"));
            let opcode_pc = operand_pc - 1;
            let offset = (target as i64 - opcode_pc as i64) as i16;
            bytes[operand_pc..operand_pc + 2].copy_from_slice(&offset.to_be_bytes());
        }
        bytes
    }
}

fn mref(a: &mut Assembler, cls: &str, name: &str, desc: &str) -> u16 {
    let c = a.class(cls);
    let n = a.name_and_type(name, desc);
    a.methodref(c, n)
}

fn timer_machine(extra: Vec<(&'static str, Vec<u8>)>) -> Machine {
    let mut loader = MapClassLoader::new();
    loader.insert("java/lang/Object", common::object_class_bytes());
    for (name, core) in bdj_corelib::classes() {
        loader.insert(name, core);
    }
    for (name, bytes) in extra {
        loader.insert(name, bytes);
    }
    let mut machine = Machine::new(Box::new(loader));
    bdj_corelib::install(&mut machine);
    machine.attach_current_thread("main");
    machine
}

fn as_ref(v: &Value, what: &str) -> bdj_vm::mem::JRef {
    match v {
        Value::Ref(r) => *r,
        other => panic!("expected a {what} reference, got {other:?}"),
    }
}

fn as_long(v: &Value, what: &str) -> i64 {
    match v {
        Value::Long(n) => *n,
        other => panic!("expected a {what} long, got {other:?}"),
    }
}

fn as_int(v: &Value, what: &str) -> i32 {
    match v {
        Value::Int(n) => *n,
        other => panic!("expected a {what} int, got {other:?}"),
    }
}

fn static_int(m: &mut Machine, class: &str, name: &str) -> i32 {
    let entry = m.load_class(class).expect(class);
    let statics = entry.statics.lock().unwrap().clone();
    for f in &entry.static_fields {
        if f.name == name {
            return match statics.get(f.slot as usize) {
                Some(Value::Int(n)) => *n,
                other => panic!("{class}.{name}: expected an int, got {other:?}"),
            };
        }
    }
    panic!("{class}.{name}: no such static field");
}

fn object_ctor(a: &mut Assembler) -> Method {
    let obj_init = mref(a, "java/lang/Object", "<init>", "()V");
    let mut c = Code::new();
    c.op(ALOAD_0);
    c.op2(INVOKESPECIAL, obj_init);
    c.op(RETURN);
    Method::java(ACC_PUBLIC, a.utf8("<init>"), a.utf8("()V"), 1, 1, c.patch())
}

fn new_task(m: &mut Machine, cls: &str) -> bdj_vm::mem::JRef {
    let entry = m.load_class(cls).expect(cls);
    let layout = m.instance_layout(&entry).expect("layout");
    let obj = m.alloc_instance_obj(&entry, &layout).expect("alloc");
    // A clean `void` return from `call_method` shows up as an error that counts as success here.
    let r = m.call_method(obj, "<init>", "()V", &[]);
    let ok = matches!(
        &r,
        Err(bdj_vm::VmError::Java(
            bdj_vm::JavaFault::IncompatibleClassChangeError { .. }
        ))
    ) && r
        .as_ref()
        .err()
        .and_then(|e| match e {
            bdj_vm::VmError::Java(bdj_vm::JavaFault::IncompatibleClassChangeError { what }) => {
                Some(what.ends_with("returned void"))
            }
            _ => None,
        })
        .unwrap_or(false);
    if !ok {
        r.expect("task <init>");
    }
    obj
}

fn timer_work_bytes() -> Vec<u8> {
    let mut a = Assembler::new();
    let this = a.class("exec/TimerWork");
    let obj = a.class("java/lang/Object");

    let timer_cls = a.class("java/util/Timer");
    let t_init = mref(&mut a, "java/util/Timer", "<init>", "()V");
    let mut c = Code::new();
    c.op2(NEW, timer_cls);
    c.op(DUP);
    c.op2(INVOKESPECIAL, t_init);
    c.op(ARETURN);
    let new_timer = Method::java(
        ACC_PUBLIC | ACC_STATIC,
        a.utf8("newTimer"),
        a.utf8("()Ljava/util/Timer;"),
        1,
        1,
        c.patch(),
    );

    let cancel = mref(&mut a, "java/util/Timer", "cancel", "()V");
    let mut c = Code::new();
    c.op(ALOAD_0);
    c.op2(INVOKEVIRTUAL, cancel);
    c.op(RETURN);
    let cancel_m = Method::java(
        ACC_PUBLIC | ACC_STATIC,
        a.utf8("cancel"),
        a.utf8("(Ljava/util/Timer;)V"),
        1,
        1,
        c.patch(),
    );

    let sched = mref(
        &mut a,
        "java/util/Timer",
        "schedule",
        "(Ljava/util/TimerTask;J)V",
    );
    let mut c = Code::new();
    c.op(ALOAD_0);
    c.op(ALOAD_1);
    c.op2(LDC2_W, a.long(0)); // delay = 0
    c.op2(INVOKEVIRTUAL, sched);
    c.op(RETURN);
    let schedule = Method::java(
        ACC_PUBLIC | ACC_STATIC,
        a.utf8("schedule"),
        a.utf8("(Ljava/util/Timer;Ljava/util/TimerTask;J)V"),
        4,
        4,
        c.patch(),
    );

    let saf = mref(
        &mut a,
        "java/util/Timer",
        "scheduleAtFixedRate",
        "(Ljava/util/TimerTask;JJ)V",
    );
    let period = a.long(5);
    let mut c = Code::new();
    c.op(ALOAD_0);
    c.op(ALOAD_1);
    c.op2(LDC2_W, a.long(0)); // delay = 0
    c.op2(LDC2_W, period);
    c.op2(INVOKEVIRTUAL, saf);
    c.op(RETURN);
    let fixed_rate = Method::java(
        ACC_PUBLIC | ACC_STATIC,
        a.utf8("scheduleAtFixedRate"),
        a.utf8("(Ljava/util/Timer;Ljava/util/TimerTask;J)V"),
        5,
        4,
        c.patch(),
    );

    let methods = vec![new_timer, cancel_m, schedule, fixed_rate];
    a.build(this, Some(obj), ACC_PUBLIC, &[], &methods)
}

fn counter_task_bytes() -> Vec<u8> {
    let mut a = Assembler::new();
    let this = a.class("exec/Counter");
    let task = a.class("java/util/TimerTask");
    let k_init = mref(&mut a, "java/util/TimerTask", "<init>", "()V");
    let i_desc = a.utf8("I");
    let fields = vec![Field {
        access: ACC_STATIC,
        name_idx: a.utf8("count"),
        desc_idx: i_desc,
    }];
    let count_ref = {
        let nt = a.name_and_type("count", "I");
        a.fieldref(this, nt)
    };
    let mut c = Code::new();
    c.op2(GETSTATIC, count_ref);
    c.op(ICONST_1);
    c.op(IADD);
    c.op2(PUTSTATIC, count_ref);
    c.op(RETURN);
    let run = Method::java(ACC_PUBLIC, a.utf8("run"), a.utf8("()V"), 1, 1, c.patch());
    let ctor = {
        let mut c = Code::new();
        c.op(ALOAD_0);
        c.op2(INVOKESPECIAL, k_init);
        c.op(RETURN);
        Method::java(ACC_PUBLIC, a.utf8("<init>"), a.utf8("()V"), 1, 1, c.patch())
    };
    a.build(this, Some(task), ACC_PUBLIC, &fields, &[ctor, run])
}

/// `run()` throws.
fn thrower_task_bytes() -> Vec<u8> {
    let mut a = Assembler::new();
    let this = a.class("exec/Thrower");
    let task = a.class("java/util/TimerTask");
    let rt = a.class("java/lang/RuntimeException");
    let rt_init = mref(&mut a, "java/lang/RuntimeException", "<init>", "()V");
    let mut c = Code::new();
    c.op2(NEW, rt);
    c.op(DUP);
    c.op2(INVOKESPECIAL, rt_init);
    c.op(ATHROW);
    let run = Method::java(ACC_PUBLIC, a.utf8("run"), a.utf8("()V"), 1, 1, c.patch());
    let ctor = {
        let k_init = mref(&mut a, "java/util/TimerTask", "<init>", "()V");
        let mut c = Code::new();
        c.op(ALOAD_0);
        c.op2(INVOKESPECIAL, k_init);
        c.op(RETURN);
        Method::java(ACC_PUBLIC, a.utf8("<init>"), a.utf8("()V"), 1, 1, c.patch())
    };
    a.build(this, Some(task), ACC_PUBLIC, &[], &[ctor, run])
}

#[test]
fn one_shot_fires_and_registry_tracks() {
    const WATCHDOG: Duration = Duration::from_secs(5);
    let mut m = timer_machine(vec![
        ("exec/TimerWork", timer_work_bytes()),
        ("exec/Counter", counter_task_bytes()),
    ]);
    let timer = {
        let v = m
            .invoke_static("exec/TimerWork", "newTimer", "()Ljava/util/Timer;", &[])
            .expect("newTimer");
        as_ref(v.as_ref().unwrap(), "Timer")
    };
    let task = new_task(&mut m, "exec/Counter");

    m.invoke_static(
        "exec/TimerWork",
        "schedule",
        "(Ljava/util/Timer;Ljava/util/TimerTask;J)V",
        &[Value::Ref(timer), Value::Ref(task), Value::Long(0)],
    )
    .expect("schedule");

    assert!(
        common::wait_until(
            &mut m,
            |m| static_int(m, "exec/Counter", "count") == 1,
            WATCHDOG
        ),
        "the one-shot task never fired"
    );

    let v = m
        .call_method(task, "scheduledExecutionTime", "()J", &[])
        .expect("scheduledExecutionTime");
    assert!(as_long(&v, "exec time") > 0, "no execution stamp");

    m.invoke_static(
        "exec/TimerWork",
        "cancel",
        "(Ljava/util/Timer;)V",
        &[Value::Ref(timer)],
    )
    .expect("cancel");
    assert!(
        common::wait_until(&mut m, |m| m.thread_accounting().live == 1, WATCHDOG),
        "the timer consumer leaked"
    );
}

#[test]
fn fixed_rate_repeats_task_cancel_freezes() {
    const WATCHDOG: Duration = Duration::from_secs(5);
    let mut m = timer_machine(vec![
        ("exec/TimerWork", timer_work_bytes()),
        ("exec/Counter", counter_task_bytes()),
    ]);
    let timer = {
        let v = m
            .invoke_static("exec/TimerWork", "newTimer", "()Ljava/util/Timer;", &[])
            .expect("newTimer");
        as_ref(v.as_ref().unwrap(), "Timer")
    };
    let task = new_task(&mut m, "exec/Counter");

    m.invoke_static(
        "exec/TimerWork",
        "scheduleAtFixedRate",
        "(Ljava/util/Timer;Ljava/util/TimerTask;J)V",
        &[Value::Ref(timer), Value::Ref(task), Value::Long(0)],
    )
    .expect("scheduleAtFixedRate");

    assert!(
        common::wait_until(&mut m, |m| static_int(m, "exec/Counter", "count") >= 3, WATCHDOG),
        "the fixed-rate task never repeated"
    );

    for still_scheduled in [1, 0] {
        let answer = m.call_method(task, "cancel", "()Z", &[]).expect("TimerTask.cancel");
        assert!(matches!(answer, Value::Int(i) if i == still_scheduled), "{answer:?}");
    }
    let frozen = static_int(&mut m, "exec/Counter", "count");
    std::thread::sleep(Duration::from_millis(40));
    assert_eq!(
        static_int(&mut m, "exec/Counter", "count"),
        frozen,
        "a cancelled task kept firing"
    );

    m.invoke_static(
        "exec/TimerWork",
        "cancel",
        "(Ljava/util/Timer;)V",
        &[Value::Ref(timer)],
    )
    .expect("Timer.cancel");
    assert!(
        common::wait_until(&mut m, |m| m.thread_accounting().live == 1, WATCHDOG),
        "the timer consumer leaked"
    );
}

#[test]
fn jdk_argument_gates() {
    const WATCHDOG: Duration = Duration::from_secs(5);
    let mut m = timer_machine(vec![
        ("exec/TimerWork", timer_work_bytes()),
        ("exec/Counter", counter_task_bytes()),
    ]);
    let timer = {
        let v = m
            .invoke_static("exec/TimerWork", "newTimer", "()Ljava/util/Timer;", &[])
            .expect("newTimer");
        as_ref(v.as_ref().unwrap(), "Timer")
    };
    let task = new_task(&mut m, "exec/Counter");

    let e = m
        .call_method(
            timer,
            "schedule",
            "(Ljava/util/TimerTask;J)V",
            &[Value::Ref(bdj_vm::mem::JRef::NULL), Value::Long(0)],
        )
        .expect_err("null task must fault");
    assert!(
        matches!(
            &e,
            bdj_vm::VmError::Java(bdj_vm::JavaFault::NullPointerException)
        ),
        "expected NPE, got {e:?}"
    );

    let e = m
        .call_method(
            timer,
            "schedule",
            "(Ljava/util/TimerTask;J)V",
            &[Value::Ref(task), Value::Long(-1)],
        )
        .expect_err("negative delay must fault");
    assert!(
        matches!(
            &e,
            bdj_vm::VmError::Java(bdj_vm::JavaFault::IllegalArgumentException { .. })
        ),
        "expected IAE, got {e:?}"
    );

    m.call_method(
        timer,
        "schedule",
        "(Ljava/util/TimerTask;J)V",
        &[Value::Ref(task), Value::Long(0)],
    )
    .expect("schedule");
    m.call_method(timer, "cancel", "()V", &[]).expect("cancel");
    let e = m
        .call_method(
            timer,
            "schedule",
            "(Ljava/util/TimerTask;J)V",
            &[Value::Ref(task), Value::Long(0)],
        )
        .expect_err("post-cancel schedule must fault ISE");
    assert!(
        matches!(
            &e,
            bdj_vm::VmError::Java(bdj_vm::JavaFault::IllegalStateException { .. })
        ),
        "expected ISE, got {e:?}"
    );
}

#[test]
fn a_throwing_task_ends_the_timer_and_its_thread() {
    const WATCHDOG: Duration = Duration::from_secs(5);
    let mut m = timer_machine(vec![
        ("exec/TimerWork", timer_work_bytes()),
        ("exec/Thrower", thrower_task_bytes()),
    ]);
    let printed = std::sync::Arc::new(std::sync::Mutex::new(String::new()));
    let output = std::sync::Arc::clone(&printed);
    let sink: bdj_vm::OutputSink = std::sync::Arc::new(move |s: &str| output.lock().unwrap().push_str(s));
    m.set_output_sink(std::sync::Arc::new(sink));
    let timer = {
        let v = m
            .invoke_static("exec/TimerWork", "newTimer", "()Ljava/util/Timer;", &[])
            .expect("newTimer");
        as_ref(v.as_ref().unwrap(), "Timer")
    };
    let [thrower, late] = [(), ()].map(|_| new_task(&mut m, "exec/Thrower"));
    m.timer_schedule(timer, thrower, 0, None, false).expect("schedule");
    assert!(
        common::wait_until(&mut m, |m| m.thread_accounting().live == 1, WATCHDOG),
        "the timer thread outlived the exception"
    );
    let expected = "Exception in thread \"Timer-0\" java.lang.RuntimeException";
    assert!(printed.lock().unwrap().contains(expected), "{printed:?}");
    let refused = m.timer_schedule(timer, late, 0, None, false);
    assert!(matches!(refused, Err(bdj_vm::JavaFault::IllegalStateException { .. })), "{refused:?}");
}

fn sched_runner_bytes() -> Vec<u8> {
    let mut a = Assembler::new();
    let this = a.class("exec/Tschedule");
    let obj = a.class("java/lang/Object");
    let runnable = a.class("java/lang/Runnable");
    let _timer_cls = a.class("java/util/Timer");
    let timer_ref = {
        let nt = a.name_and_type("timer", "Ljava/util/Timer;");
        a.fieldref(this, nt)
    };
    let done_ref = {
        let nt = a.name_and_type("done", "I");
        a.fieldref(this, nt)
    };
    let fields = vec![
        Field {
            access: ACC_STATIC,
            name_idx: a.utf8("timer"),
            desc_idx: a.utf8("Ljava/util/Timer;"),
        },
        Field {
            access: ACC_STATIC,
            name_idx: a.utf8("done"),
            desc_idx: a.utf8("I"),
        },
    ];
    let mut c = Code::new();
    c.op(ALOAD_0);
    c.op2(PUTSTATIC, timer_ref);
    c.op(RETURN);
    let prime = Method::java(
        ACC_PUBLIC | ACC_STATIC,
        a.utf8("prime"),
        a.utf8("(Ljava/util/Timer;)V"),
        1,
        1,
        c.patch(),
    );
    let c_init = mref(&mut a, "exec/Counter", "<init>", "()V");
    let sched = mref(
        &mut a,
        "java/util/Timer",
        "schedule",
        "(Ljava/util/TimerTask;J)V",
    );
    let mut c = Code::new();
    c.op2(GETSTATIC, timer_ref);
    c.op2(NEW, a.class("exec/Counter"));
    c.op(DUP);
    c.op2(INVOKESPECIAL, c_init);
    c.op2(LDC2_W, a.long(0));
    c.op2(INVOKEVIRTUAL, sched);
    c.op(ICONST_1);
    c.op2(PUTSTATIC, done_ref);
    c.op(RETURN);
    let run = Method::java(ACC_PUBLIC, a.utf8("run"), a.utf8("()V"), 4, 1, c.patch());
    let ctor = object_ctor(&mut a);
    a.build_opts(
        this,
        Some(obj),
        ACC_PUBLIC,
        &fields,
        &[prime, ctor, run],
        &[runnable],
        52,
    )
}

fn spawn_method(a: &mut Assembler, method_name: &str, runnable: &str) -> Method {
    let r = a.class(runnable);
    let r_init = mref(a, runnable, "<init>", "()V");
    let thread = a.class("java/lang/Thread");
    let t_init = mref(a, "java/lang/Thread", "<init>", "(Ljava/lang/Runnable;)V");
    let start = mref(a, "java/lang/Thread", "start", "()V");
    let mut c = Code::new();
    c.op2(NEW, r);
    c.op(DUP);
    c.op2(INVOKESPECIAL, r_init);
    c.op(ASTORE_1);
    c.op2(NEW, thread);
    c.op(DUP);
    c.op(ALOAD_1);
    c.op2(INVOKESPECIAL, t_init);
    c.op(ASTORE_2);
    c.op(ALOAD_2);
    c.op2(INVOKEVIRTUAL, start);
    c.op(ALOAD_2);
    c.op(ARETURN);
    Method::java(
        ACC_PUBLIC | ACC_STATIC,
        a.utf8(method_name),
        a.utf8("()Ljava/lang/Thread;"),
        3,
        3,
        c.patch(),
    )
}

fn spawn_surface_bytes() -> Vec<u8> {
    let mut a = Assembler::new();
    let this = a.class("exec/TSchedSurface");
    let obj = a.class("java/lang/Object");
    let methods = vec![spawn_method(&mut a, "spawnScheduler", "exec/Tschedule")];
    a.build(this, Some(obj), ACC_PUBLIC, &[], &methods)
}

#[test]
fn schedule_from_a_java_thread_fires() {
    const WATCHDOG: Duration = Duration::from_secs(5);
    let mut m = timer_machine(vec![
        ("exec/TimerWork", timer_work_bytes()),
        ("exec/Counter", counter_task_bytes()),
        ("exec/Tschedule", sched_runner_bytes()),
        ("exec/TSchedSurface", spawn_surface_bytes()),
    ]);
    let timer = {
        let v = m
            .invoke_static("exec/TimerWork", "newTimer", "()Ljava/util/Timer;", &[])
            .expect("newTimer");
        as_ref(v.as_ref().unwrap(), "Timer")
    };
    // The producer thread sees the Timer only through the static.
    m.invoke_static(
        "exec/Tschedule",
        "prime",
        "(Ljava/util/Timer;)V",
        &[Value::Ref(timer)],
    )
    .expect("prime");

    let v = m
        .invoke_static(
            "exec/TSchedSurface",
            "spawnScheduler",
            "()Ljava/lang/Thread;",
            &[],
        )
        .expect("spawnScheduler");
    let producer = as_ref(v.as_ref().unwrap(), "Thread");

    assert!(
        common::wait_until(&mut m, |m| static_int(m, "exec/Tschedule", "done") == 1, WATCHDOG),
        "the producer thread never finished scheduling"
    );
    assert!(
        common::wait_until(&mut m, |m| static_int(m, "exec/Counter", "count") == 1, WATCHDOG),
        "the task never fired from a threaded schedule"
    );

    m.call_method(producer, "join", "(J)V", &[Value::Long(5_000)])
        .expect("join producer");
    m.invoke_static(
        "exec/TimerWork",
        "cancel",
        "(Ljava/util/Timer;)V",
        &[Value::Ref(timer)],
    )
    .expect("cancel");
    assert!(
        common::wait_until(&mut m, |m| m.thread_accounting().live == 1, WATCHDOG),
        "the timer consumer leaked"
    );
}

/// Dropping the last host machine must stop the timer threads without a cancel. A `Weak` on the
/// wheel fails to upgrade only once every thread has released it.
#[test]
fn session_drop_terminates_the_wheel_threads() {
    const WATCHDOG: Duration = Duration::from_secs(5);
    for round in 0..5 {
        let mut m = timer_machine(vec![
            ("exec/TimerWork", timer_work_bytes()),
            ("exec/Counter", counter_task_bytes()),
        ]);
        let timer = {
            let v = m
                .invoke_static("exec/TimerWork", "newTimer", "()Ljava/util/Timer;", &[])
                .expect("newTimer");
            as_ref(v.as_ref().unwrap(), "Timer")
        };
        let task = new_task(&mut m, "exec/Counter");
        // The deadline is far off, so both timer threads are still waiting at the drop.
        m.timer_schedule(timer, task, 600_000, None, false)
            .expect("schedule");
        // The consumer joins the session after `timer_schedule` returns, so poll.
        assert!(
            common::wait_until(&mut m, |m| m.thread_accounting().live == 2, WATCHDOG),
            "round {round}: the timer consumer never joined the session"
        );
        let weak = std::sync::Arc::downgrade(&m.timer_wheel());
        drop(m);
        let deadline = Instant::now() + WATCHDOG;
        while weak.upgrade().is_some() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(2));
        }
        assert!(
            weak.upgrade().is_none(),
            "round {round}: the wheel thread / consumer outlived the session"
        );
    }
}

// A `()V` native that returns `Some(null)` must not leave it on the operand stack, or the next
// `monitorexit` pops the null.

fn void_host_bytes() -> Vec<u8> {
    let mut a = Assembler::new();
    let this = a.class("probe/VoidHost");
    let obj = a.class("java/lang/Object");
    let tick = Method::native(
        ACC_PUBLIC | ACC_STATIC | ACC_NATIVE,
        a.utf8("tick"),
        a.utf8("()V"),
    );
    a.build(this, Some(obj), ACC_PUBLIC, &[], &[tick])
}

/// `synchronized (new Object()) { VoidHost.tick(); visits++; }`, with the object kept on the stack
/// for `monitorexit`.
fn void_sync_bytes() -> Vec<u8> {
    let mut a = Assembler::new();
    let this = a.class("exec/VoidSync");
    let obj = a.class("java/lang/Object");
    let tick = mref(&mut a, "probe/VoidHost", "tick", "()V");
    let obj_init = mref(&mut a, "java/lang/Object", "<init>", "()V");
    let visits_ref = {
        let nt = a.name_and_type("visits", "I");
        a.fieldref(this, nt)
    };
    let fields = vec![Field {
        access: ACC_STATIC,
        name_idx: a.utf8("visits"),
        desc_idx: a.utf8("I"),
    }];
    let mut c = Code::new();
    c.op2(NEW, obj);
    c.op(DUP);
    c.op2(INVOKESPECIAL, obj_init);
    c.op(DUP);
    c.op(MONITORENTER);
    c.op2(INVOKESTATIC, tick);
    c.op(MONITOREXIT);
    c.op2(GETSTATIC, visits_ref);
    c.op(ICONST_1);
    c.op(IADD);
    c.op2(PUTSTATIC, visits_ref);
    c.op(RETURN);
    let synced = Method::java(
        ACC_PUBLIC | ACC_STATIC,
        a.utf8("syncedCall"),
        a.utf8("()V"),
        2,
        0,
        c.patch(),
    );
    a.build(this, Some(obj), ACC_PUBLIC, &fields, &[synced])
}

#[test]
fn void_native_placeholder_never_reaches_the_callers_pops() {
    for round in 0..5 {
        let mut m = timer_machine(vec![
            ("probe/VoidHost", void_host_bytes()),
            ("exec/VoidSync", void_sync_bytes()),
        ]);
        m.register_native("probe/VoidHost", "tick", "()V", |_args, _ctx| {
            Ok(Some(Value::Ref(bdj_vm::mem::JRef::NULL)))
        });
        m.invoke_static("exec/VoidSync", "syncedCall", "()V", &[]).unwrap_or_else(|e| {
            panic!(
                "round {round}: the void native's placeholder reached the monitorexit: {e:?}"
            )
        });
        assert_eq!(
            static_int(&mut m, "exec/VoidSync", "visits"),
            1,
            "round {round}: the synchronized block did not complete cleanly"
        );
    }
}

fn task_holder(m: &mut Machine, task: bdj_vm::mem::JRef) -> bdj_vm::mem::JRef {
    let class = m.class_id("java/lang/Object");
    let holder = m
        .memory_mut()
        .alloc(4, class, &[0])
        .expect("holder allocation");
    m.field_set(holder, 0, "Ljava/lang/Object;", Value::Ref(task))
        .expect("holder field write");
    holder
}

fn reread_task(
    m: &Machine,
    holder: bdj_vm::mem::JRef,
) -> Result<bdj_vm::mem::JRef, bdj_vm::JavaFault> {
    match m.field_get(holder, 0, "Ljava/lang/Object;")? {
        Value::Ref(r) => Ok(r),
        other => panic!("holder field did not contain a reference: {other:?}"),
    }
}

#[test]
fn timer_schedule_preserves_field_reread_identity() {
    const WATCHDOG: Duration = Duration::from_secs(5);
    let mut m = timer_machine(vec![
        ("exec/TimerWork", timer_work_bytes()),
        ("exec/Counter", counter_task_bytes()),
    ]);
    let timer = {
        let v = m
            .invoke_static("exec/TimerWork", "newTimer", "()Ljava/util/Timer;", &[])
            .expect("newTimer");
        as_ref(v.as_ref().unwrap(), "Timer")
    };
    let task = new_task(&mut m, "exec/Counter");
    let holder = task_holder(&mut m, task);

    m.timer_schedule(timer, task, 600_000, None, false)
        .expect("schedule");
    assert_eq!(
        reread_task(&m, holder).expect("field reread"),
        task,
        "scheduling minted a twin handle; Java identity and handle-keyed cancellation split"
    );

    m.timer_cancel(timer);
    assert!(common::wait_until(&mut m, |m| m.thread_accounting().live == 1, WATCHDOG));
}

#[test]
fn timer_cancel_task_works_through_a_field_reread() {
    let mut m = timer_machine(vec![
        ("exec/TimerWork", timer_work_bytes()),
        ("exec/Counter", counter_task_bytes()),
    ]);
    let timer = {
        let v = m
            .invoke_static("exec/TimerWork", "newTimer", "()Ljava/util/Timer;", &[])
            .expect("newTimer");
        as_ref(v.as_ref().unwrap(), "Timer")
    };
    let task = new_task(&mut m, "exec/Counter");
    let holder = task_holder(&mut m, task);
    m.timer_schedule(timer, task, 40, None, false)
        .expect("schedule");

    // Cancel through the reference read back from a field.
    let reread = reread_task(&m, holder).expect("field reread");
    m.timer_cancel_task(reread);
    std::thread::sleep(Duration::from_millis(140));
    assert_eq!(
        static_int(&mut m, "exec/Counter", "count"),
        0,
        "the field-reread handle did not cancel the scheduled task"
    );
    m.timer_cancel(timer);
}

#[test]
fn timer_one_shot_leaves_the_original_handle_readable() {
    const WATCHDOG: Duration = Duration::from_secs(5);
    let mut m = timer_machine(vec![
        ("exec/TimerWork", timer_work_bytes()),
        ("exec/Counter", counter_task_bytes()),
    ]);
    let timer = {
        let v = m
            .invoke_static("exec/TimerWork", "newTimer", "()Ljava/util/Timer;", &[])
            .expect("newTimer");
        as_ref(v.as_ref().unwrap(), "Timer")
    };
    let task = new_task(&mut m, "exec/Counter");
    let holder = task_holder(&mut m, task);
    m.timer_schedule(timer, task, 0, None, false)
        .expect("schedule");
    assert!(common::wait_until(
        &mut m,
        |m| static_int(m, "exec/Counter", "count") == 1,
        WATCHDOG
    ));

    // The consumer drops its own reference right after `run`; the Java one must still work.
    assert!(common::wait_until(
        &mut m,
        |m| reread_task(m, holder).is_ok_and(|r| r == task),
        WATCHDOG
    ), "the original task handle became unreadable after completion");
    m.timer_cancel(timer);
}
