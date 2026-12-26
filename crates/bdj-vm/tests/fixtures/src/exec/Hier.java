package exec;

/** Dispatch, fields, casts and arrays. The fault methods throw on purpose. */
public class Hier {

    public static int virtualDispatch() {
        Shape plain = new Shape(5);
        Shape c = new Circle(3);
        Shape s = new Square(4);
        return plain.describe() * 1000 + c.describe() * 100 + s.describe();
    }

    public static int covariant() {
        Shape base = new Circle(7);
        Circle typed = (Circle) base.self();
        return typed.describe() + typed.hiddenView();
    }

    public static int ifaceDispatch() {
        Colorable rc = new RedCircle(2);
        Colorable bs = new BlueShape(2);
        Colored dr = new DeepRed(2);
        return rc.paint() * 100000 + bs.paint() * 1000 + dr.paint() * 10 + dr.shade();
    }

    public static int fields() {
        Square s = new Square(9);
        s.mutate();
        Circle c = new Circle(1);
        return s.both() * 100 + c.tagView();
    }

    public static int typeChecks() {
        Shape c = new Circle(1);
        Shape sq = new Square(2);
        Colored dr = new DeepRed(3);
        Object[] objs = new Circle[2];
        int r = 0;
        if (c instanceof Circle) r += 1;
        if (c instanceof Square) r += 2;
        if (sq instanceof Shape) r += 4;
        if (dr instanceof Colorable) r += 8;
        if (dr instanceof Colored) r += 16;
        if (null instanceof Shape) r += 32;
        if (objs instanceof Object[]) r += 64;
        Circle cc = (Circle) c;
        Object any = sq;
        Shape ss = (Shape) any;
        Object nothing = null;
        Shape passthrough = (Shape) nothing;
        r += cc.describe();
        r += ss.describe();
        r += (passthrough == null ? 128 : 256);
        return r;
    }

    public static int arrayStoreOk() {
        Circle[] cs = new Circle[2];
        cs[0] = new Circle(5);
        cs[1] = new Circle(6);
        Shape[] os = new Shape[2];
        os[0] = new Circle(7);
        return cs[0].describe() + cs[1].describe() + (os[0] instanceof Circle ? 10 : 0);
    }

    public static int faultNullReceiver() {
        Shape s = null;
        return s.describe();
    }

    public static int faultBadCast() {
        Object o = new Circle(1);
        Square s = (Square) o;
        return s.describe();
    }

    public static int faultBadStore() {
        Shape[] os = new Circle[1];
        os[0] = new Square(1);
        return 0;
    }

    public static int faultOobRead() {
        Circle[] cs = new Circle[1];
        return cs[5].describe();
    }

    public static int faultNegArray() {
        return new int[-1].length;
    }
}