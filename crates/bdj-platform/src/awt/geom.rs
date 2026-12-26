//! `Point`, `Dimension`, `Rectangle`, `Insets`, `Polygon` and `Shape`.

use bdj_vm::mem::JRef;
use bdj_vm::native::NativeCtx;
use bdj_vm::{JavaFault, Machine, Value};

use crate::natutil::{self, fget_i32, fget_ref, fset, int_arg, recv, ref_arg};
use crate::session::Session;
use crate::table::{abst, m, prot_field, pub_field, ClassDef, Ret};

use super::{list, members};

pub const RECTANGLE: &str = "java/awt/Rectangle";
pub const DIMENSION: &str = "java/awt/Dimension";
pub const POINT: &str = "java/awt/Point";
pub const INSETS: &str = "java/awt/Insets";
pub const POLYGON: &str = "java/awt/Polygon";

const RECT_FIELDS: [&str; 4] = ["x", "y", "width", "height"];
const SIZE_FIELDS: [&str; 2] = ["width", "height"];
const POINT_FIELDS: [&str; 2] = ["x", "y"];
const INSET_FIELDS: [&str; 4] = ["top", "left", "bottom", "right"];

const OBJECT: &str = "java/lang/Object";
const VALUE: &[&str] = &["java/lang/Cloneable", "java/io/Serializable"];

pub static CLASSES: [ClassDef; 6] = [
    ClassDef::interface("java/awt/Shape").methods(&[
        abst("getBounds", "()Ljava/awt/Rectangle;"),
        abst("contains", "(DD)Z"),
        abst("contains", "(DDDD)Z"),
        abst("intersects", "(DDDD)Z"),
    ]),
    ClassDef::class(POINT, OBJECT)
        .implements(VALUE)
        .fields(&[pub_field("x", "I"), pub_field("y", "I")])
        .delegates(&[&members::geom::POINT])
        .methods(&[
            m("<init>", "()V", crate::table::nop),
            m("<init>", "(II)V", |a, c, _| init(a, c, &POINT_FIELDS)),
            m("<init>", "(Ljava/awt/Point;)V", |a, c, _| copy(a, c, &POINT_FIELDS)),
            m("getLocation", "()Ljava/awt/Point;", |a, c, _| clone(a, c, POINT, &POINT_FIELDS)),
            m("setLocation", "(II)V", |a, c, _| init(a, c, &POINT_FIELDS)),
            m("setLocation", "(Ljava/awt/Point;)V", |a, c, _| copy(a, c, &POINT_FIELDS)),
            m("move", "(II)V", |a, c, _| init(a, c, &POINT_FIELDS)),
            m("translate", "(II)V", translate),
            m("equals", "(Ljava/lang/Object;)Z", |a, c, _| equals(a, c, &POINT_FIELDS)),
            m("hashCode", "()I", |a, c, _| hash(a, c, &POINT_FIELDS)),
            m("clone", "()Ljava/lang/Object;", |a, c, _| clone(a, c, POINT, &POINT_FIELDS)),
            m("toString", "()Ljava/lang/String;", |a, c, _| to_string(a, c, &POINT_FIELDS)),
        ]),
    ClassDef::class(DIMENSION, OBJECT)
        .implements(VALUE)
        .fields(&[pub_field("width", "I"), pub_field("height", "I")])
        .delegates(&[&members::geom::DIMENSION])
        .methods(&[
            m("<init>", "()V", crate::table::nop),
            m("<init>", "(II)V", |a, c, _| init(a, c, &SIZE_FIELDS)),
            m("<init>", "(Ljava/awt/Dimension;)V", |a, c, _| copy(a, c, &SIZE_FIELDS)),
            m("getSize", "()Ljava/awt/Dimension;", |a, c, _| clone(a, c, DIMENSION, &SIZE_FIELDS)),
            m("setSize", "(II)V", |a, c, _| init(a, c, &SIZE_FIELDS)),
            m("setSize", "(Ljava/awt/Dimension;)V", |a, c, _| copy(a, c, &SIZE_FIELDS)),
            m("equals", "(Ljava/lang/Object;)Z", |a, c, _| equals(a, c, &SIZE_FIELDS)),
            m("hashCode", "()I", |a, c, _| hash(a, c, &SIZE_FIELDS)),
            m("clone", "()Ljava/lang/Object;", |a, c, _| clone(a, c, DIMENSION, &SIZE_FIELDS)),
            m("toString", "()Ljava/lang/String;", |a, c, _| to_string(a, c, &SIZE_FIELDS)),
        ]),
    ClassDef::class(INSETS, OBJECT)
        .implements(VALUE)
        .fields(&[
            pub_field("top", "I"),
            pub_field("left", "I"),
            pub_field("bottom", "I"),
            pub_field("right", "I"),
        ])
        .delegates(&[&members::geom::INSETS])
        .methods(&[
            m("<init>", "(IIII)V", |a, c, _| init(a, c, &INSET_FIELDS)),
            m("equals", "(Ljava/lang/Object;)Z", |a, c, _| equals(a, c, &INSET_FIELDS)),
            m("hashCode", "()I", |a, c, _| hash(a, c, &INSET_FIELDS)),
            m("clone", "()Ljava/lang/Object;", |a, c, _| clone(a, c, INSETS, &INSET_FIELDS)),
            m("toString", "()Ljava/lang/String;", |a, c, _| to_string(a, c, &INSET_FIELDS)),
        ]),
    ClassDef::class(RECTANGLE, OBJECT)
        .implements(&["java/awt/Shape", "java/lang/Cloneable", "java/io/Serializable"])
        .fields(&[
            pub_field("x", "I"),
            pub_field("y", "I"),
            pub_field("width", "I"),
            pub_field("height", "I"),
        ])
        .delegates(&[&members::geom::RECTANGLE])
        .methods(&[
            m("<init>", "()V", crate::table::nop),
            m("<init>", "(IIII)V", |a, c, _| init(a, c, &RECT_FIELDS)),
            m("<init>", "(II)V", |a, c, _| init(a, c, &SIZE_FIELDS)),
            m("<init>", "(Ljava/awt/Rectangle;)V", |a, c, _| copy(a, c, &RECT_FIELDS)),
            m("<init>", "(Ljava/awt/Dimension;)V", |a, c, _| copy(a, c, &SIZE_FIELDS)),
            m("<init>", "(Ljava/awt/Point;)V", |a, c, _| copy(a, c, &POINT_FIELDS)),
            m("<init>", "(Ljava/awt/Point;Ljava/awt/Dimension;)V", |a, c, s| {
                copy(a, c, &POINT_FIELDS)?;
                copy(&[a[0].clone(), a[2].clone()], c, &SIZE_FIELDS)?;
                let _ = s;
                Ok(None)
            }),
            m("getBounds", "()Ljava/awt/Rectangle;", |a, c, _| clone(a, c, RECTANGLE, &RECT_FIELDS)),
            m("setBounds", "(IIII)V", |a, c, _| init(a, c, &RECT_FIELDS)),
            m("reshape", "(IIII)V", |a, c, _| init(a, c, &RECT_FIELDS)),
            m("setBounds", "(Ljava/awt/Rectangle;)V", |a, c, _| copy(a, c, &RECT_FIELDS)),
            m("getLocation", "()Ljava/awt/Point;", |a, c, _| clone(a, c, POINT, &POINT_FIELDS)),
            m("setLocation", "(II)V", |a, c, _| init(a, c, &POINT_FIELDS)),
            m("setLocation", "(Ljava/awt/Point;)V", |a, c, _| copy(a, c, &POINT_FIELDS)),
            m("translate", "(II)V", translate),
            m("getSize", "()Ljava/awt/Dimension;", |a, c, _| clone(a, c, DIMENSION, &SIZE_FIELDS)),
            m("setSize", "(II)V", |a, c, _| init(a, c, &SIZE_FIELDS)),
            m("setSize", "(Ljava/awt/Dimension;)V", |a, c, _| copy(a, c, &SIZE_FIELDS)),
            m("contains", "(II)Z", |a, c, _| {
                let r = read_rect(c.machine(), recv(a, "Rectangle.contains")?)?;
                Ok(bool_ret(contains(r, (int_arg(a, 1), int_arg(a, 2), 1, 1))))
            }),
            m("inside", "(II)Z", |a, c, _| {
                let r = read_rect(c.machine(), recv(a, "Rectangle.inside")?)?;
                Ok(bool_ret(contains(r, (int_arg(a, 1), int_arg(a, 2), 1, 1))))
            }),
            m("contains", "(Ljava/awt/Point;)Z", |a, c, _| {
                let r = read_rect(c.machine(), recv(a, "Rectangle.contains")?)?;
                let x = fget_i32(c.machine(), ref_arg(a, 1), "x")?;
                let y = fget_i32(c.machine(), ref_arg(a, 1), "y")?;
                Ok(bool_ret(contains(r, (x, y, 1, 1))))
            }),
            m("contains", "(IIII)Z", |a, c, _| {
                let r = read_rect(c.machine(), recv(a, "Rectangle.contains")?)?;
                let q = (int_arg(a, 1), int_arg(a, 2), int_arg(a, 3), int_arg(a, 4));
                Ok(bool_ret(contains(r, q)))
            }),
            m("contains", "(Ljava/awt/Rectangle;)Z", |a, c, _| {
                let r = read_rect(c.machine(), recv(a, "Rectangle.contains")?)?;
                let q = read_rect(c.machine(), ref_arg(a, 1))?;
                Ok(bool_ret(contains(r, q)))
            }),
            m("intersects", "(Ljava/awt/Rectangle;)Z", |a, c, _| {
                let r = read_rect(c.machine(), recv(a, "Rectangle.intersects")?)?;
                let q = read_rect(c.machine(), ref_arg(a, 1))?;
                let hit = intersection(r, q);
                Ok(bool_ret(!is_empty(r) && !is_empty(q) && hit.2 > 0 && hit.3 > 0))
            }),
            m("intersection", "(Ljava/awt/Rectangle;)Ljava/awt/Rectangle;", |a, c, _| {
                let r = read_rect(c.machine(), recv(a, "Rectangle.intersection")?)?;
                let q = read_rect(c.machine(), ref_arg(a, 1))?;
                let (x, y, w, h) = intersection(r, q);
                Ok(Some(Value::Ref(new_rectangle(c.machine(), x, y, w, h)?)))
            }),
            m("union", "(Ljava/awt/Rectangle;)Ljava/awt/Rectangle;", |a, c, _| {
                let r = read_rect(c.machine(), recv(a, "Rectangle.union")?)?;
                let q = read_rect(c.machine(), ref_arg(a, 1))?;
                let (x, y, w, h) = union(r, q);
                Ok(Some(Value::Ref(new_rectangle(c.machine(), x, y, w, h)?)))
            }),
            m("add", "(Ljava/awt/Rectangle;)V", |a, c, _| {
                let this = recv(a, "Rectangle.add")?;
                let r = read_rect(c.machine(), this)?;
                let q = read_rect(c.machine(), ref_arg(a, 1))?;
                let (x, y, w, h) = union(r, q);
                write_rect(c.machine(), this, x, y, w, h)?;
                Ok(None)
            }),
            m("add", "(II)V", |a, c, _| {
                let this = recv(a, "Rectangle.add")?;
                let r = read_rect(c.machine(), this)?;
                let (x, y, w, h) = union(r, (int_arg(a, 1), int_arg(a, 2), 0, 0));
                write_rect(c.machine(), this, x, y, w, h)?;
                Ok(None)
            }),
            m("grow", "(II)V", |a, c, _| {
                let this = recv(a, "Rectangle.grow")?;
                let r = read_rect(c.machine(), this)?;
                let (h, v) = (int_arg(a, 1), int_arg(a, 2));
                write_rect(
                    c.machine(),
                    this,
                    r.0.wrapping_sub(h),
                    r.1.wrapping_sub(v),
                    r.2.wrapping_add(h.wrapping_mul(2)),
                    r.3.wrapping_add(v.wrapping_mul(2)),
                )?;
                Ok(None)
            }),
            m("isEmpty", "()Z", |a, c, _| {
                Ok(bool_ret(is_empty(read_rect(c.machine(), recv(a, "Rectangle.isEmpty")?)?)))
            }),
            m("equals", "(Ljava/lang/Object;)Z", |a, c, _| equals(a, c, &RECT_FIELDS)),
            m("hashCode", "()I", |a, c, _| hash(a, c, &RECT_FIELDS)),
            m("clone", "()Ljava/lang/Object;", |a, c, _| clone(a, c, RECTANGLE, &RECT_FIELDS)),
            m("toString", "()Ljava/lang/String;", |a, c, _| to_string(a, c, &RECT_FIELDS)),
        ]),
    ClassDef::class(POLYGON, OBJECT)
        .implements(&["java/awt/Shape", "java/io/Serializable"])
        .fields(&[pub_field("npoints", "I"), pub_field("xpoints", "[I"), pub_field("ypoints", "[I"), prot_field("bounds", "Ljava/awt/Rectangle;")])
        .delegates(&[&members::geom::POLYGON])
        .methods(&[
            m("<init>", "()V", |a, c, _| {
                store_points(c.machine(), recv(a, "Polygon.<init>")?, &[])?;
                Ok(None)
            }),
            m("<init>", "([I[II)V", |a, c, _| {
                let pts = read_points(c.machine(), ref_arg(a, 1), ref_arg(a, 2), int_arg(a, 3))?;
                store_points(c.machine(), recv(a, "Polygon.<init>")?, &pts)?;
                Ok(None)
            }),
            m("addPoint", "(II)V", |a, c, _| {
                let this = recv(a, "Polygon.addPoint")?;
                let mut pts = polygon_points(c.machine(), this)?;
                pts.push((int_arg(a, 1), int_arg(a, 2)));
                store_points(c.machine(), this, &pts)?;
                Ok(None)
            }),
            m("translate", "(II)V", |a, c, _| {
                let this = recv(a, "Polygon.translate")?;
                let mut pts = polygon_points(c.machine(), this)?;
                for p in &mut pts {
                    *p = (p.0.wrapping_add(int_arg(a, 1)), p.1.wrapping_add(int_arg(a, 2)));
                }
                store_points(c.machine(), this, &pts)?;
                Ok(None)
            }),
            m("getBounds", "()Ljava/awt/Rectangle;", |a, c, _| {
                let pts = polygon_points(c.machine(), recv(a, "Polygon.getBounds")?)?;
                let (x, y, w, h) = points_bounds(&pts);
                Ok(Some(Value::Ref(new_rectangle(c.machine(), x, y, w, h)?)))
            }),
            m("contains", "(II)Z", |a, c, _| {
                let pts = polygon_points(c.machine(), recv(a, "Polygon.contains")?)?;
                Ok(bool_ret(polygon_contains(&pts, int_arg(a, 1), int_arg(a, 2))))
            }),
        ]),
];

type Quad = (i32, i32, i32, i32);

fn bool_ret(b: bool) -> Option<Value> {
    Some(Value::Int(b as i32))
}

fn is_empty(r: Quad) -> bool {
    r.2 <= 0 || r.3 <= 0
}

fn contains(r: Quad, q: Quad) -> bool {
    let end = |a: i32, b: i32| i64::from(a) + i64::from(b);
    !is_empty(r)
        && q.0 >= r.0
        && q.1 >= r.1
        && end(q.0, q.2) <= end(r.0, r.2)
        && end(q.1, q.3) <= end(r.1, r.3)
}

fn clamp(v: i64) -> i32 {
    v.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32
}

fn intersection(r: Quad, q: Quad) -> Quad {
    let axis = |a: i32, al: i32, b: i32, bl: i32| {
        let start = a.max(b);
        let end = (i64::from(a) + i64::from(al)).min(i64::from(b) + i64::from(bl));
        (start, clamp(end - i64::from(start)))
    };
    let (x, w) = axis(r.0, r.2, q.0, q.2);
    let (y, h) = axis(r.1, r.3, q.1, q.3);
    (x, y, w, h)
}

fn union(r: Quad, q: Quad) -> Quad {
    let axis = |a: i32, al: i32, b: i32, bl: i32| {
        let start = a.min(b);
        let end = (i64::from(a) + i64::from(al)).max(i64::from(b) + i64::from(bl));
        (start, clamp(end - i64::from(start)))
    };
    let (x, w) = axis(r.0, r.2, q.0, q.2);
    let (y, h) = axis(r.1, r.3, q.1, q.3);
    (x, y, w, h)
}

fn init(a: &[Value], c: &mut NativeCtx<'_>, fields: &[&str]) -> Ret {
    let this = recv(a, "<init>")?;
    for (i, f) in fields.iter().enumerate() {
        fset(c.machine(), this, f, "I", Value::Int(int_arg(a, i + 1)))?;
    }
    Ok(None)
}

fn copy_fields(
    machine: &mut Machine,
    from: JRef,
    to: JRef,
    fields: &[&str],
) -> Result<(), JavaFault> {
    if from.is_null() {
        return Err(JavaFault::NullPointerException);
    }
    for f in fields {
        let v = fget_i32(machine, from, f)?;
        fset(machine, to, f, "I", Value::Int(v))?;
    }
    Ok(())
}

fn copy(a: &[Value], c: &mut NativeCtx<'_>, fields: &[&str]) -> Ret {
    copy_fields(c.machine(), ref_arg(a, 1), recv(a, "copy")?, fields)?;
    Ok(None)
}

fn clone(a: &[Value], c: &mut NativeCtx<'_>, class: &str, fields: &[&str]) -> Ret {
    let out = natutil::alloc(c.machine(), class)?;
    copy_fields(c.machine(), recv(a, "clone")?, out, fields)?;
    Ok(Some(Value::Ref(out)))
}

fn translate(a: &[Value], c: &mut NativeCtx<'_>, _: &Session) -> Ret {
    let this = recv(a, "translate")?;
    for (i, f) in POINT_FIELDS.iter().enumerate() {
        let v = fget_i32(c.machine(), this, f)?.wrapping_add(int_arg(a, i + 1));
        fset(c.machine(), this, f, "I", Value::Int(v))?;
    }
    Ok(None)
}

fn equals(a: &[Value], c: &mut NativeCtx<'_>, fields: &[&str]) -> Ret {
    let (this, other) = (recv(a, "equals")?, ref_arg(a, 1));
    for f in fields {
        // A different class has no such fields, which reads as unequal.
        let theirs = if other.is_null() { None } else { fget_i32(c.machine(), other, f).ok() };
        if theirs != Some(fget_i32(c.machine(), this, f)?) {
            return Ok(bool_ret(false));
        }
    }
    let same = c.dotted_type_name(this) == c.dotted_type_name(other);
    Ok(bool_ret(same || fields.len() == 4))
}

fn hash(a: &[Value], c: &mut NativeCtx<'_>, fields: &[&str]) -> Ret {
    let this = recv(a, "hashCode")?;
    let mut h = 0i32;
    for f in fields {
        h = h.wrapping_mul(31).wrapping_add(fget_i32(c.machine(), this, f)?);
    }
    Ok(Some(Value::Int(h)))
}

fn to_string(a: &[Value], c: &mut NativeCtx<'_>, fields: &[&str]) -> Ret {
    let this = recv(a, "toString")?;
    let mut parts = Vec::new();
    for f in fields {
        parts.push(format!("{f}={}", fget_i32(c.machine(), this, f)?));
    }
    let name = c.dotted_type_name(this);
    Ok(Some(Value::Ref(c.new_string(&format!("{name}[{}]", parts.join(",")))?)))
}

/// Read a `Rectangle` as `(x, y, width, height)`.
pub fn read_rect(machine: &mut Machine, r: JRef) -> Result<Quad, JavaFault> {
    if r.is_null() {
        return Err(JavaFault::NullPointerException);
    }
    Ok((
        fget_i32(machine, r, "x")?,
        fget_i32(machine, r, "y")?,
        fget_i32(machine, r, "width")?,
        fget_i32(machine, r, "height")?,
    ))
}

pub fn write_rect(
    machine: &mut Machine,
    r: JRef,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> Result<(), JavaFault> {
    for (f, v) in RECT_FIELDS.iter().zip([x, y, w, h]) {
        fset(machine, r, f, "I", Value::Int(v))?;
    }
    Ok(())
}

pub fn new_rectangle(
    machine: &mut Machine,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> Result<JRef, JavaFault> {
    let r = natutil::alloc(machine, RECTANGLE)?;
    write_rect(machine, r, x, y, w, h)?;
    Ok(r)
}

pub fn new_dimension(machine: &mut Machine, w: i32, h: i32) -> Result<JRef, JavaFault> {
    let r = natutil::alloc(machine, DIMENSION)?;
    fset(machine, r, "width", "I", Value::Int(w))?;
    fset(machine, r, "height", "I", Value::Int(h))?;
    Ok(r)
}

pub fn new_point(machine: &mut Machine, x: i32, y: i32) -> Result<JRef, JavaFault> {
    let r = natutil::alloc(machine, POINT)?;
    fset(machine, r, "x", "I", Value::Int(x))?;
    fset(machine, r, "y", "I", Value::Int(y))?;
    Ok(r)
}

pub fn new_polygon(machine: &mut Machine, points: &[(i32, i32)]) -> Result<JRef, JavaFault> {
    let p = natutil::alloc(machine, POLYGON)?;
    store_points(machine, p, points)?;
    Ok(p)
}

/// Pair up coordinate arrays.
pub fn read_points(
    machine: &Machine,
    xs: JRef,
    ys: JRef,
    n: i32,
) -> Result<Vec<(i32, i32)>, JavaFault> {
    let xs = list::read_ints(machine, xs, 0, n)?;
    let ys = list::read_ints(machine, ys, 0, n)?;
    Ok(xs.into_iter().zip(ys).collect())
}

pub fn polygon_points(machine: &mut Machine, p: JRef) -> Result<Vec<(i32, i32)>, JavaFault> {
    if p.is_null() {
        return Err(JavaFault::NullPointerException);
    }
    let n = fget_i32(machine, p, "npoints")?;
    let xs = fget_ref(machine, p, "xpoints")?;
    let ys = fget_ref(machine, p, "ypoints")?;
    read_points(machine, xs, ys, n)
}

fn store_points(
    machine: &mut Machine,
    p: JRef,
    pts: &[(i32, i32)],
) -> Result<(), JavaFault> {
    let xs: Vec<i32> = pts.iter().map(|p| p.0).collect();
    let ys: Vec<i32> = pts.iter().map(|p| p.1).collect();
    let xs = list::new_int_array(machine, &xs)?;
    fset(machine, p, "xpoints", "[I", Value::Ref(xs))?;
    let ys = list::new_int_array(machine, &ys)?;
    fset(machine, p, "ypoints", "[I", Value::Ref(ys))?;
    fset(machine, p, "npoints", "I", Value::Int(pts.len() as i32))
}

fn points_bounds(pts: &[(i32, i32)]) -> Quad {
    let Some(first) = pts.first() else { return (0, 0, 0, 0) };
    let (mut x0, mut y0, mut x1, mut y1) = (first.0, first.1, first.0, first.1);
    for p in pts {
        x0 = x0.min(p.0);
        y0 = y0.min(p.1);
        x1 = x1.max(p.0);
        y1 = y1.max(p.1);
    }
    (x0, y0, x1.wrapping_sub(x0), y1.wrapping_sub(y0))
}

fn polygon_contains(pts: &[(i32, i32)], x: i32, y: i32) -> bool {
    let (x, y) = (i64::from(x), i64::from(y));
    let mut inside = false;
    for i in 0..pts.len() {
        let (ax, ay) = (i64::from(pts[i].0), i64::from(pts[i].1));
        let b = pts[(i + 1) % pts.len()];
        let (bx, by) = (i64::from(b.0), i64::from(b.1));
        if (ay > y) != (by > y) {
            let (dy, lhs) = (by - ay, (x - ax) * (by - ay));
            let rhs = (y - ay) * (bx - ax);
            if (dy > 0 && lhs < rhs) || (dy < 0 && lhs > rhs) {
                inside = !inside;
            }
        }
    }
    inside
}
