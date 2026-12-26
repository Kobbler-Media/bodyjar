package exec;

/** A subclass field with the same name and type as a superclass field gets its own slot. */
public class Hide {

    static class HS {
        int x = 1;
    }

    static class H2 extends HS {
        int x;
    }

    static class H3 extends H2 {
        int y = 5;
    }

    static class Sup {
        int v = 20;

        int read() {
            return v;
        }

        int write() {
            v = 21;
            return v;
        }
    }

    static class Sub extends Sup {
        int v = 30;

        int both() {
            return read() + super.read() * 10 + v * 100;
        }

        int writeBoth() {
            write();
            v = 22;
            return super.v * 1000 + this.v;
        }
    }

    public static int hideDefaults() {
        return new H2().x * 10 + new HS().x;
    }

    public static int hideThisSuper() {
        Sub s = new Sub();
        return s.both() * 100000 + s.writeBoth();
    }

    public static int hideTwoLevel() {
        H3 h3 = new H3();
        HS viaHS = h3;
        return h3.y * 100 + viaHS.x * 10 + h3.x;
    }
}