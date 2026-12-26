//! Measures one menu frame's worth of Java logic against the 16.67 ms of a 60 fps frame. Nothing is
//! drawn.
//!
//! ```text
//! cargo test --release -p bdj --test frame_budget -- --ignored --nocapture
//! ```

struct Method {
    access: u16,
    name_idx: u16,
    desc_idx: u16,
    code: Option<Vec<u8>>,
}

impl Method {
    fn java(access: u16, name_idx: u16, desc_idx: u16, bytes: Vec<u8>) -> Self {
        Method { access, name_idx, desc_idx, code: Some(bytes) }
    }

    fn native(access: u16, name_idx: u16, desc_idx: u16) -> Self {
        Method { access, name_idx, desc_idx, code: None }
    }
}

struct Assembler {
    entries: Vec<Option<Vec<u8>>>,
}

impl Assembler {
    fn new() -> Self {
        Self { entries: Vec::new() }
    }

    fn add(&mut self, tag: u8, payload: &[u8]) -> u16 {
        let idx = (self.entries.len() + 1) as u16;
        let mut v = Vec::with_capacity(1 + payload.len());
        v.push(tag);
        v.extend_from_slice(payload);
        self.entries.push(Some(v));
        idx
    }

    fn utf8(&mut self, s: &str) -> u16 {
        let mut payload = Vec::with_capacity(2 + s.len());
        payload.extend_from_slice(&(s.len() as u16).to_be_bytes());
        payload.extend_from_slice(s.as_bytes());
        self.add(1, &payload)
    }

    fn class(&mut self, name: &str) -> u16 {
        let u = self.utf8(name);
        self.add(7, &u.to_be_bytes())
    }

    fn build(
        &mut self,
        this_idx: u16,
        super_idx: Option<u16>,
        access: u16,
        methods: &[Method],
    ) -> Vec<u8> {
        let code_name = self.utf8("Code");
        let mut b = Vec::new();
        b.extend_from_slice(&[0xCA, 0xFE, 0xBA, 0xBE]);
        b.extend_from_slice(&0u16.to_be_bytes()); // minor
        b.extend_from_slice(&52u16.to_be_bytes()); // major
        b.extend_from_slice(&((self.entries.len() + 1) as u16).to_be_bytes());
        for e in self.entries.iter().flatten() {
            b.extend_from_slice(e);
        }
        b.extend_from_slice(&access.to_be_bytes());
        b.extend_from_slice(&this_idx.to_be_bytes());
        b.extend_from_slice(&super_idx.unwrap_or(0).to_be_bytes());
        b.extend_from_slice(&0u16.to_be_bytes()); // interfaces
        b.extend_from_slice(&0u16.to_be_bytes()); // fields
        b.extend_from_slice(&(methods.len() as u16).to_be_bytes());
        for m in methods {
            b.extend_from_slice(&m.access.to_be_bytes());
            b.extend_from_slice(&m.name_idx.to_be_bytes());
            b.extend_from_slice(&m.desc_idx.to_be_bytes());
            match &m.code {
                Some(bytes) => {
                    b.extend_from_slice(&1u16.to_be_bytes()); // attributes_count
                    b.extend_from_slice(&code_name.to_be_bytes());
                    let body_len = 2 + 2 + 4 + bytes.len() as u32 + 2 + 2;
                    b.extend_from_slice(&body_len.to_be_bytes());
                    b.extend_from_slice(&3u16.to_be_bytes()); // max_stack
                    b.extend_from_slice(&1u16.to_be_bytes()); // max_locals
                    b.extend_from_slice(&(bytes.len() as u32).to_be_bytes());
                    b.extend_from_slice(bytes);
                    b.extend_from_slice(&0u16.to_be_bytes()); // exception table
                    b.extend_from_slice(&0u16.to_be_bytes()); // attributes
                }
                None => b.extend_from_slice(&0u16.to_be_bytes()),
            }
        }
        b.extend_from_slice(&0u16.to_be_bytes()); // class attributes
        b
    }
}

/// Declares `getClass` because the corelib natives bind to it.
fn object_class_bytes() -> Vec<u8> {
    let mut a = Assembler::new();
    let this_idx = a.class("java/lang/Object");
    let init = Method::java(0x0001, a.utf8("<init>"), a.utf8("()V"), vec![0xb1]);
    let get_class =
        Method::native(0x0001 | 0x0100, a.utf8("getClass"), a.utf8("()Ljava/lang/Class;"));
    a.build(this_idx, None, 0x0001, &[init, get_class])
}

fn workload_machine() -> bdj_vm::Machine {
    let mut loader = bdj_vm::MapClassLoader::new();
    loader.insert("java/lang/Object", object_class_bytes());
    for (name, bytes) in bdj_corelib::classes() {
        loader.insert(name, bytes);
    }
    let mut m = bdj_vm::Machine::new(Box::new(loader));
    bdj_corelib::install(&mut m);
    m.add_host_classes(vec![(
        "acceptance/MenuXlet",
        include_bytes!("acceptance/classes/acceptance/MenuXlet.class").to_vec(),
    )]);
    m
}

fn one_frame(m: &mut bdj_vm::Machine, buttons: i32) -> i64 {
    let out = m
        .invoke_static("acceptance/MenuXlet", "frameWorkload", "(I)J", &[bdj_vm::Value::Int(buttons)])
        .unwrap_or_else(|e| panic!("frameWorkload({buttons}): {e}"));
    match out {
        Some(bdj_vm::Value::Long(l)) => l,
        other => panic!("expected long, got {other:?}"),
    }
}

/// The checksum the JDK computed.
fn reference_checksum(buttons: i32) -> i64 {
    let row = include_str!("acceptance/reference-output.txt")
        .lines()
        .find(|l| l.starts_with(&format!("frameWorkload {buttons} = ")))
        .unwrap_or_else(|| panic!("the reference capture lacks the frameWorkload {buttons} row"));
    row.rsplit_once(" = ")
        .and_then(|(_, v)| v.trim().parse().ok())
        .unwrap_or_else(|| panic!("unparseable row: {row:?}"))
}

#[test]
#[ignore] // meaningless in debug builds
fn frame_budget_60fps() {
    const BUTTONS: i32 = 96; // `MenuXlet.FRAME_BUTTONS`
    const FRAMES: i32 = 240; // 4 seconds
    const BUDGET_MS: f64 = 1000.0 / 60.0;

    let mut m = workload_machine();

    let golden = reference_checksum(BUTTONS);
    assert_eq!(
        one_frame(&mut m, BUTTONS),
        golden,
        "the VM frame checksum drifted from the JDK 27 reference row"
    );

    // Warm up: the first call initialises classes.
    one_frame(&mut m, BUTTONS);

    let steps0 = m.steps_executed();
    let t = std::time::Instant::now();
    for _ in 0..FRAMES {
        one_frame(&mut m, BUTTONS);
    }
    let elapsed = t.elapsed();
    let steps = (m.steps_executed() - steps0) as f64 / FRAMES as f64;

    let ms_per_frame = elapsed.as_secs_f64() * 1e3 / FRAMES as f64;
    let margin = BUDGET_MS - ms_per_frame;
    println!(
        "frame budget (60 fps): workload = {BUTTONS} buttons/frame \
         (StringBuilder label build + HashMap put/get + arithmetic + \
         fold-back), {FRAMES} frames on the single-threaded interpreter \
         (release build, main test thread)\n\
         {ms_per_frame:.3} ms/frame  vs  {BUDGET_MS:.2} ms budget  \
         =>  margin {margin:+.3} ms ({:.1}% headroom)\n\
         {steps:.0} bytecode steps/frame; checksum {golden} (reference-verified)",
        margin / BUDGET_MS * 100.0
    );

    // The time depends on the machine, so it is printed and not checked.
    assert!(steps > 1_000.0, "only {steps} steps/frame — measurement bogus");
    assert!(ms_per_frame > 0.0, "elapsed measured zero — timer broken");
}