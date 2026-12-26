//! Every leaf against the native behind it: same results, faults and effects on every object.

mod common;

use std::collections::HashMap;
use std::fmt::Write as _;

use bdj_vm::mem::JRef;
use bdj_vm::{JavaFault, Machine, Value, VmError};

const FIXTURE: &str = "exec/Leaves";
const CLASSES: [(&str, &str); 11] = [
    (FIXTURE, "Leaves.class"),
    ("exec/Leaves$Key", "Leaves$Key.class"),
    ("exec/Leaves$LoudList", "Leaves$LoudList.class"),
    ("exec/Leaves$LoudMap", "Leaves$LoudMap.class"),
    ("exec/Leaves$LoudTable", "Leaves$LoudTable.class"),
    ("exec/Leaves$LoudVector", "Leaves$LoudVector.class"),
    ("exec/Leaves$PlainList", "Leaves$PlainList.class"),
    ("exec/Leaves$PlainMap", "Leaves$PlainMap.class"),
    ("exec/Leaves$PlainTable", "Leaves$PlainTable.class"),
    ("exec/Leaves$PlainVector", "Leaves$PlainVector.class"),
    ("exec/Leaves$Racer", "Leaves$Racer.class"),
];

/// Operations `0..LEAVES.len()` of `Leaves.call`, each with arguments its leaf accepts
/// once `Leaves.setUp` and [`fill`] ran.
const LEAVES: [(&str, &str, &str, [i32; 3]); 33] = [
    ("java/lang/String", "length", "()I", [1, 0, 0]),
    ("java/lang/String", "isEmpty", "()Z", [0, 0, 0]),
    ("java/lang/String", "charAt", "(I)C", [1, 0, 1]),
    ("java/lang/String", "equals", "(Ljava/lang/Object;)Z", [1, 8, 0]),
    ("java/lang/String", "hashCode", "()I", [3, 0, 0]),
    ("java/lang/Integer", "intValue", "()I", [0, 3, 0]),
    ("java/lang/Integer", "hashCode", "()I", [0, 3, 0]),
    ("java/lang/StringBuilder", "length", "()I", [0, 0, 0]),
    ("java/lang/StringBuilder", "append", "(C)Ljava/lang/StringBuilder;", [0, 0, 65]),
    ("java/lang/StringBuilder", "append", "(I)Ljava/lang/StringBuilder;", [0, 0, -120]),
    ("java/lang/StringBuilder", "append", "(Ljava/lang/String;)Ljava/lang/StringBuilder;", [0, 1, 0]),
    ("java/lang/StringBuffer", "length", "()I", [0, 0, 0]),
    ("java/lang/StringBuffer", "append", "(C)Ljava/lang/StringBuffer;", [0, 0, 65]),
    ("java/lang/StringBuffer", "append", "(I)Ljava/lang/StringBuffer;", [0, 0, -120]),
    ("java/lang/StringBuffer", "append", "(Ljava/lang/String;)Ljava/lang/StringBuffer;", [0, 1, 0]),
    ("java/util/Vector", "size", "()I", [0, 0, 0]),
    ("java/util/Vector", "get", "(I)Ljava/lang/Object;", [0, 0, 1]),
    ("java/util/Vector", "elementAt", "(I)Ljava/lang/Object;", [3, 0, 1]),
    ("java/util/Vector", "add", "(Ljava/lang/Object;)Z", [0, 1, 0]),
    ("java/util/Vector", "addElement", "(Ljava/lang/Object;)V", [0, 1, 0]),
    ("java/util/ArrayList", "size", "()I", [0, 0, 0]),
    ("java/util/ArrayList", "get", "(I)Ljava/lang/Object;", [1, 0, 1]),
    ("java/util/ArrayList", "add", "(Ljava/lang/Object;)Z", [0, 1, 0]),
    ("java/util/HashMap", "size", "()I", [0, 0, 0]),
    ("java/util/HashMap", "get", "(Ljava/lang/Object;)Ljava/lang/Object;", [0, 1, 0]),
    ("java/util/HashMap", "put", "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;", [2, 1, 4]),
    ("java/util/Hashtable", "size", "()I", [0, 0, 0]),
    ("java/util/Hashtable", "get", "(Ljava/lang/Object;)Ljava/lang/Object;", [0, 1, 0]),
    ("java/util/Hashtable", "put", "(Ljava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;", [2, 1, 4]),
    ("java/lang/Math", "abs", "(I)I", [0, 0, i32::MIN]),
    ("java/lang/Math", "max", "(II)I", [0, 0, -31]),
    ("java/lang/Math", "min", "(II)I", [0, 0, -31]),
    ("java/lang/Integer", "<init>", "(I)V", [0, 0, 7]),
];
const OPERATIONS: i32 = 43;

fn machine() -> Machine {
    let mut m = common::fixture_machine();
    common::install_corelib(&mut m);
    m.add_host_classes(CLASSES.map(|(name, file)| (name, common::read_fixture(file))));
    set_up(&mut m);
    m
}

fn set_up(m: &mut Machine) {
    m.invoke_static(FIXTURE, "setUp", "()V", &[]).unwrap();
}

fn object(m: &mut Machine, method: &str, descriptor: &str, args: &[Value]) -> Result<JRef, VmError> {
    match m.invoke_static(FIXTURE, method, descriptor, args)? {
        Some(Value::Ref(r)) => Ok(r),
        other => panic!("{method} returned {other:?}"),
    }
}

fn call(m: &mut Machine, op: i32, [receiver, a, b]: [i32; 3]) -> JRef {
    object(m, "attempt", "(IIII)Ljava/lang/Object;", &[op, receiver, a, b].map(Value::Int)).unwrap()
}

/// Two entries in every collection, with room for a third.
fn fill(m: &mut Machine) {
    for receiver in 0..3 {
        for op in [18, 22, 25, 28] {
            for key in 1..=2 {
                call(m, op, [receiver, key, 5]);
            }
        }
    }
    call(m, 18, [3, 1, 0]);
    call(m, 18, [3, 2, 0]);
}

/// Everything reachable from `roots`, private state included. Objects are numbered in
/// the order met, so aliasing shows.
fn dump(m: &mut Machine, roots: &[JRef]) -> String {
    let mut seen = HashMap::new();
    let mut out = String::new();
    let mut todo: Vec<JRef> = roots.iter().rev().copied().collect();
    while let Some(r) = todo.pop() {
        if r.is_null() {
            out.push_str("null ");
            continue;
        }
        let address = m.memory().resolve(r).unwrap();
        let number = seen.len();
        if let Some(n) = seen.get(&address) {
            write!(out, "#{n} ").unwrap();
            continue;
        }
        seen.insert(address, number);
        let class = m.runtime_type_name(r).unwrap();
        write!(out, "\n#{number}={class} ").unwrap();
        if m.is_str_obj(r) {
            write!(out, "{:?} ", m.str_units_of(r).unwrap()).unwrap();
        } else if m.is_ref_arr_obj(r) {
            let slots: Vec<JRef> = (0..m.arr_len_of(r).unwrap()).map(|i| m.ref_slot(r, i).unwrap()).collect();
            write!(out, "[{}] ", slots.len()).unwrap();
            todo.extend(slots.into_iter().rev());
        } else if m.is_prim_arr_obj(r) {
            let len = m.arr_len_of(r).unwrap() as i32;
            write!(out, "{:?} ", m.prim_words(r, 0, len).unwrap()).unwrap();
        } else {
            let entry = m.runtime_class(r).unwrap();
            let layout = m.instance_layout(&entry).unwrap();
            let mut children = Vec::new();
            for (f, &offset) in layout.fields.iter().zip(&layout.offsets) {
                match m.field_get(r, offset, &f.descriptor).unwrap() {
                    Value::Ref(child) => children.push(child),
                    v => write!(out, "{}={v:?} ", f.name).unwrap(),
                }
            }
            todo.extend(children.into_iter().rev());
        }
    }
    out
}

fn everything(m: &mut Machine) -> JRef {
    object(m, "everything", "()Ljava/lang/Object;", &[]).unwrap()
}

fn observe(m: &mut Machine, op: i32, args: [i32; 3]) -> String {
    let result = call(m, op, args);
    let all = everything(m);
    dump(m, &[result, all])
}

struct Pair {
    leaves: Machine,
    natives: Machine,
}

impl Pair {
    fn new() -> Pair {
        let (leaves, mut natives) = (machine(), machine());
        natives.with_natives(|reg| reg.clear_leaves());
        Pair { leaves, natives }
    }

    fn compare(&mut self, op: i32, args: [i32; 3], context: &str) {
        let with = observe(&mut self.leaves, op, args);
        let without = observe(&mut self.natives, op, args);
        if with != without {
            let difference = with.lines().zip(without.lines()).find(|(a, b)| a != b);
            panic!("{context}: operation {op} {args:?} differs: {difference:?}");
        }
    }
}

struct Random(u64);

impl Random {
    fn below(&mut self, n: i32) -> i32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 33) as i32 % n
    }

    /// Mostly small indexes, some on either side of a bound, some extreme.
    fn number(&mut self) -> i32 {
        match self.below(12) {
            0 => -1,
            1 => i32::MIN,
            2 => i32::MAX,
            3 => self.below(1 << 30) - (1 << 29),
            _ => self.below(14),
        }
    }
}

fn random_calls(seeds: std::ops::Range<u64>, calls: usize) {
    for seed in seeds {
        let mut random = Random(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1);
        let mut pair = Pair::new();
        for step in 0..calls {
            let op = if random.below(8) == 0 { random.below(OPERATIONS) } else { random.below(LEAVES.len() as i32) };
            let args = [random.below(60), random.below(23), random.number()];
            pair.compare(op, args, &format!("seed {seed} step {step}"));
        }
    }
}

#[test]
fn random_calls_agree_with_the_natives() {
    random_calls(1..4, 400);
}

#[test]
#[ignore = "long"]
fn many_random_calls_agree_with_the_natives() {
    random_calls(100..160, 4000);
}

#[test]
fn every_leaf_answers_its_plain_case_alone() {
    let mut reference = machine();
    for (op, &(class, name, descriptor, args)) in LEAVES.iter().enumerate() {
        set_up(&mut reference);
        fill(&mut reference);
        let expected = call(&mut reference, op as i32, args);
        let expected = dump(&mut reference, &[expected]);
        assert!(!expected.contains("Throwable"), "{class}.{name}{descriptor}: {expected}");
        let mut m = machine();
        fill(&mut m);
        m.with_natives(|reg| {
            let leaf = reg.leaf(class, name, descriptor).unwrap_or_else(|| panic!("no leaf for {class}.{name}"));
            reg.register(class, name, descriptor, |_, _| Err(JavaFault::IllegalStateException { what: "native".into() }));
            assert!(reg.leaf(class, name, descriptor).is_none(), "a replaced native keeps no leaf");
            reg.register_leaf(class, name, descriptor, leaf);
        });
        call(&mut m, op as i32, args); // The first call finds the native and its leaf.
        let alone = call(&mut m, op as i32, args);
        assert_eq!(dump(&mut m, &[alone]), expected, "{class}.{name}{descriptor}");
    }
}

/// Fields bytecode could have written, since access flags are not enforced.
#[test]
fn inconsistent_receivers_agree_with_the_natives() {
    const NULL: &[Value] = &[Value::Ref(JRef::NULL)];
    type Case = (usize, (&'static str, &'static str), &'static [Value], std::ops::Range<i32>);
    let cases: [Case; 11] = [
        (2, ("count", "I"), &[Value::Int(-1), Value::Int(17), Value::Int(i32::MAX)], 7..11),
        (2, ("value", "[C"), NULL, 7..11),
        (3, ("count", "I"), &[Value::Int(-1), Value::Int(17), Value::Int(i32::MAX)], 11..15),
        (3, ("value", "[C"), NULL, 11..15),
        (4, ("elementCount", "I"), &[Value::Int(-1), Value::Int(500)], 15..20),
        (4, ("elementData", "[Ljava/lang/Object;"), NULL, 15..20),
        (5, ("size", "I"), &[Value::Int(-1), Value::Int(500)], 20..23),
        (5, ("elementData", "[Ljava/lang/Object;"), NULL, 20..23),
        (6, ("table", "[Ljava/util/HashMap$Node;"), NULL, 23..26),
        (7, ("table", "[Ljava/util/Hashtable$Entry;"), NULL, 26..29),
        (4, ("modCount", "I"), &[Value::Int(i32::MAX)], 15..20),
    ];
    let mut pair = Pair::new();
    for (group, (name, descriptor), values, ops) in cases {
        for (op, value) in ops.flat_map(|op| values.iter().map(move |v| (op, v))) {
            for index in [0, 1, 499] {
                for m in [&mut pair.leaves, &mut pair.natives] {
                    set_up(m);
                    fill(m);
                    let all = everything(m);
                    let receivers = m.ref_slot(all, group as u32).unwrap();
                    let receiver = m.ref_slot(receivers, 0).unwrap();
                    let class = m.runtime_class(receiver).unwrap();
                    let layout = m.instance_layout(&class).unwrap();
                    let slot = layout.fields.iter().position(|f| f.name == name).unwrap();
                    m.field_set(receiver, layout.offsets[slot], descriptor, value.clone()).unwrap();
                }
                pair.compare(op, [0, 1, index], &format!("{name} = {value:?}"));
            }
        }
    }
}

#[test]
fn leaves_keep_to_the_monitors_of_the_callers() {
    let (threads, rounds) = (4, if cfg!(miri) { 3 } else { 1500 });
    let mut m = machine();
    let args = [Value::Int(threads), Value::Int(rounds)];
    let r = object(&mut m, "race", "(II)Ljava/lang/String;", &args).unwrap();
    let text = String::from_utf16(&m.str_units_of(r).unwrap()).unwrap();
    let total = threads * rounds;
    assert_eq!(text, format!("0 {total} {total} {}", total * 4));
}
