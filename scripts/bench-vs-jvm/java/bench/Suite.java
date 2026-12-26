package bench;

/** Micro and macro loops run by the same classfile on bodyjar and HotSpot (see suite.py). */
public class Suite {
    static final String[] NAMES = {
        "intloop", "longdouble", "fields", "statics", "virtual", "interface", "polymorphic",
        "calls", "recursion", "intarray", "bytearray", "refarray", "sieve", "switches",
        "alloc", "linkedlist", "strings", "stringscan", "hashtable", "hashmap", "vector",
        "exceptions", "synchronized", "casts", "matrix", "menu", "naps",
    };

    public static long run(int which, int n) {
        switch (which) {
            case 0: return intloop(n);
            case 1: return longdouble(n);
            case 2: return fields(n);
            case 3: return statics(n);
            case 4: return virtual(n);
            case 5: return iface(n);
            case 6: return polymorphic(n);
            case 7: return calls(n);
            case 8: return recursion(n);
            case 9: return intarray(n);
            case 10: return bytearray(n);
            case 11: return refarray(n);
            case 12: return sieve(n);
            case 13: return switches(n);
            case 14: return alloc(n);
            case 15: return linkedlist(n);
            case 16: return strings(n);
            case 17: return stringscan(n);
            case 18: return hashtable(n);
            case 19: return hashmap(n);
            case 20: return vector(n);
            case 21: return exceptions(n);
            case 22: return sync(n);
            case 23: return casts(n);
            case 24: return matrix(n);
            case 25: return menu(n);
            case 26: return naps(n, 12, new Suite());
            default: throw new IllegalArgumentException();
        }
    }

    static long intloop(int n) {
        int a = 1, b = 7;
        for (int i = 0; i < n; i++) {
            a = a * 31 + i;
            b ^= a >>> 3;
            if ((b & 1) == 0) b += i; else b -= 3;
        }
        return a ^ b;
    }

    static long longdouble(int n) {
        long l = 0x5DEECE66DL;
        double d = 1.5;
        float f = 0.5f;
        for (int i = 0; i < n; i++) {
            l = l * 25214903917L + 11;
            d = d * 0.999 + (l >> 40);
            f = f * 0.5f + i;
            if (d > 1.0e6) d -= 1.0e6;
        }
        return l ^ (long) d ^ (long) f;
    }

    int x, y;
    long total;
    Suite peer;

    static long fields(int n) {
        Suite s = new Suite();
        s.peer = new Suite();
        for (int i = 0; i < n; i++) {
            s.x += i;
            s.peer.y = s.x ^ s.peer.y;
            s.total += s.peer.y;
        }
        return s.total + s.x;
    }

    static int counter;
    static long sum;

    static long statics(int n) {
        counter = 0;
        sum = 0;
        for (int i = 0; i < n; i++) {
            counter += i & 7;
            sum += counter;
        }
        return sum;
    }

    static long virtual(int n) {
        Shape s = new Square(3);
        long t = 0;
        for (int i = 0; i < n; i++) t += s.area(i);
        return t;
    }

    static long iface(int n) {
        Scorer s = new Square(5);
        long t = 0;
        for (int i = 0; i < n; i++) t += s.score(i);
        return t;
    }

    static long polymorphic(int n) {
        Shape[] a = { new Square(1), new Circle(2), new Tri(3), new Square(4) };
        long t = 0;
        for (int i = 0; i < n; i++) {
            Shape s = a[i & 3];
            t += s.area(i) + s.side;
        }
        return t;
    }

    static int add3(int a, int b, int c) { return a + b - c; }

    private int bump(int d) { x += d; return x; }

    static long calls(int n) {
        Suite s = new Suite();
        long t = 0;
        for (int i = 0; i < n; i++) t += add3(i, 3, 1) + s.bump(i & 3);
        return t;
    }

    static int fib(int n) { return n < 2 ? n : fib(n - 1) + fib(n - 2); }

    static long recursion(int n) {
        long t = 0;
        for (int i = 0; i < n; i++) t += fib(15);
        return t;
    }

    static long intarray(int n) {
        int[] a = new int[256];
        long t = 0;
        for (int r = 0; r < n; r++) {
            for (int i = 0; i < a.length; i++) a[i] += i ^ r;
            for (int i = 1; i < a.length; i++) t += a[i] - a[i - 1];
        }
        return t;
    }

    static long bytearray(int n) {
        byte[] src = new byte[256];
        char[] dst = new char[256];
        long t = 0;
        for (int r = 0; r < n; r++) {
            for (int i = 0; i < 256; i++) src[i] = (byte) (i + r);
            for (int i = 0; i < 256; i++) dst[i] = (char) (src[i] & 0xff);
            t += dst[r & 255];
        }
        return t;
    }

    static long refarray(int n) {
        Object[] a = new Object[64];
        Object p = new Suite(), q = new Suite();
        long t = 0;
        for (int r = 0; r < n; r++) {
            for (int i = 0; i < 64; i++) a[i] = (i & 1) == 0 ? p : q;
            for (int i = 0; i < 64; i++) if (a[i] == p) t++;
        }
        return t;
    }

    static long sieve(int n) {
        long t = 0;
        for (int r = 0; r < n; r++) {
            boolean[] c = new boolean[1024];
            for (int i = 2; i < 1024; i++) {
                if (c[i]) continue;
                t += i;
                for (int j = i + i; j < 1024; j += i) c[j] = true;
            }
        }
        return t;
    }

    static long switches(int n) {
        long t = 0;
        for (int i = 0; i < n; i++) {
            switch (i & 7) {
                case 0: t += 1; break;
                case 1: t += 3; break;
                case 2: t ^= 5; break;
                case 3: t -= 2; break;
                case 5: t += 9; break;
                default: t++; break;
            }
            switch ((int) t & 1023) {
                case 10: t += 2; break;
                case 200: t += 4; break;
                case 1000: t += 6; break;
                default: break;
            }
        }
        return t;
    }

    static long alloc(int n) {
        long t = 0;
        for (int i = 0; i < n; i++) {
            Square s = new Square(i);
            t += s.side;
        }
        return t;
    }

    static long linkedlist(int n) {
        long t = 0;
        for (int r = 0; r < n; r++) {
            Suite head = null;
            for (int i = 0; i < 50; i++) {
                Suite s = new Suite();
                s.x = i;
                s.peer = head;
                head = s;
            }
            for (Suite s = head; s != null; s = s.peer) t += s.x;
        }
        return t;
    }

    static long strings(int n) {
        long t = 0;
        for (int i = 0; i < n; i++) {
            StringBuffer sb = new StringBuffer();
            sb.append("item-").append(i).append(':').append(i & 15);
            String s = sb.toString();
            t += s.length() + s.charAt(s.length() - 1);
        }
        return t;
    }

    static long stringscan(int n) {
        String s = "/BDMV/JAR/00000/menu/button_focus_01.png";
        long t = 0;
        for (int r = 0; r < n; r++) {
            for (int i = 0; i < s.length(); i++) if (s.charAt(i) == '/') t += i;
            if (s.equals("/BDMV/JAR/00000/menu/button_focus_02.png")) t++;
        }
        return t;
    }

    static long hashtable(int n) {
        java.util.Hashtable h = new java.util.Hashtable();
        String[] keys = new String[32];
        for (int i = 0; i < 32; i++) keys[i] = "key" + i;
        long t = 0;
        for (int i = 0; i < n; i++) {
            String k = keys[i & 31];
            h.put(k, k);
            t += ((String) h.get(keys[(i * 7) & 31]) != null) ? 1 : 0;
        }
        return t + h.size();
    }

    static long hashmap(int n) {
        java.util.HashMap h = new java.util.HashMap();
        long t = 0;
        for (int i = 0; i < n; i++) {
            Integer k = new Integer(i & 63);
            Integer v = (Integer) h.get(k);
            h.put(k, new Integer(v == null ? 1 : v.intValue() + 1));
            t += v == null ? 0 : v.intValue();
        }
        return t;
    }

    static long vector(int n) {
        java.util.Vector v = new java.util.Vector();
        for (int i = 0; i < 32; i++) v.addElement(new Integer(i));
        long t = 0;
        for (int r = 0; r < n; r++) {
            for (int i = 0; i < v.size(); i++) t += ((Integer) v.elementAt(i)).intValue();
        }
        return t;
    }

    static int thrower(int i) {
        if ((i & 3) == 0) throw new IllegalStateException();
        return i;
    }

    static long exceptions(int n) {
        long t = 0;
        for (int i = 0; i < n; i++) {
            try {
                t += thrower(i);
            } catch (IllegalStateException e) {
                t++;
            }
        }
        return t;
    }

    synchronized int locked(int d) { x += d; return x; }

    static long sync(int n) {
        Suite s = new Suite();
        long t = 0;
        for (int i = 0; i < n; i++) {
            t += s.locked(1);
            synchronized (s) { s.y ^= i; }
        }
        return t + s.y;
    }

    static long casts(int n) {
        Object[] a = { new Square(1), new Circle(2), new Tri(3), "str" };
        long t = 0;
        for (int i = 0; i < n; i++) {
            Object o = a[i & 3];
            if (o instanceof Shape) t += ((Shape) o).side;
            if (o instanceof Scorer) t++;
        }
        return t;
    }

    static long matrix(int n) {
        double[][] a = new double[8][8], b = new double[8][8], c = new double[8][8];
        for (int i = 0; i < 8; i++) for (int j = 0; j < 8; j++) { a[i][j] = i + j; b[i][j] = i - j; }
        double t = 0;
        for (int r = 0; r < n; r++) {
            for (int i = 0; i < 8; i++)
                for (int j = 0; j < 8; j++) {
                    double s = 0;
                    for (int k = 0; k < 8; k++) s += a[i][k] * b[k][j];
                    c[i][j] = s;
                }
            t += c[r & 7][(r >> 3) & 7];
        }
        return (long) t;
    }

    /** Short blocking calls, as menu threads make between frames, below a few callers. */
    static long naps(int n, int depth, Suite s) {
        if (depth > 0) return naps(n, depth - 1, s) + s.y;
        try {
            for (int i = 0; i < n; i++) {
                Thread.sleep(0);
                s.x += i;
            }
        } catch (InterruptedException e) {
            return -1;
        }
        return s.x;
    }

    /** A focus menu: layout, hit test, animation easing and dirty rectangles over objects. */
    static long menu(int n) {
        java.util.Vector items = new java.util.Vector();
        for (int i = 0; i < 12; i++) {
            Suite b = new Suite();
            b.x = 40 + (i % 4) * 200;
            b.y = 60 + (i / 4) * 90;
            items.addElement(b);
        }
        int focus = 0;
        long t = 0;
        for (int f = 0; f < n; f++) {
            if ((f & 15) == 0) focus = (focus + 5) % items.size();
            int dx = Integer.MAX_VALUE, dy = Integer.MAX_VALUE, dw = 0, dh = 0;
            for (int i = 0; i < items.size(); i++) {
                Suite b = (Suite) items.elementAt(i);
                int target = i == focus ? 100 : 0;
                b.total += (target - b.total) / 4;
                if (b.total != target) {
                    dx = Math.min(dx, b.x);
                    dy = Math.min(dy, b.y);
                    dw = Math.max(dw, b.x + 180);
                    dh = Math.max(dh, b.y + 80);
                }
                if (640 >= b.x && 640 < b.x + 180 && 200 >= b.y && 200 < b.y + 80) t += i;
            }
            if (dw > dx) t += (long) (dw - dx) * (dh - dy);
        }
        return t;
    }

    public static void main(String[] args) {
        int which = Integer.parseInt(args[0]);
        int n = Integer.parseInt(args[1]);
        long t0 = System.nanoTime();
        long c = run(which, n);
        long t1 = System.nanoTime();
        System.out.println("CHECKSUM " + c);
        System.out.println("NS " + (t1 - t0));
    }
}

interface Scorer { int score(int i); }

abstract class Shape {
    int side;
    Shape(int side) { this.side = side; }
    abstract int area(int i);
}

class Square extends Shape implements Scorer {
    Square(int s) { super(s); }
    int area(int i) { return side * side + i; }
    public int score(int i) { return side + i; }
}

class Circle extends Shape {
    Circle(int s) { super(s); }
    int area(int i) { return 3 * side * side - i; }
}

class Tri extends Shape implements Scorer {
    Tri(int s) { super(s); }
    int area(int i) { return side * i / 2; }
    public int score(int i) { return side - i; }
}
