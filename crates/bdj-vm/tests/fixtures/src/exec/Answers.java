package exec;

import java.io.Serializable;

/** Questions about casts, class initializers, strings and locks a JVM has a definite answer to. */
public class Answers {
    static class Throws {
        static int value = 1;
        static { if (value == 1) throw new IllegalStateException("bad"); }
        static int get() { return value; }
    }
    static class Worse extends InternalError {
        Worse() { super("worse"); }
    }
    static class Fails {
        static int value = 1;
        static { if (value == 1) throw new Worse(); }
    }
    static class Faults {
        static int nothing;
        static { nothing = 1 / nothing; }
    }
    static class Super {
        static int value = 1;
        static { if (value == 1) throw new IllegalArgumentException(); }
    }
    static class Sub extends Super {
        static int own = 2;
    }
    static class Nested {
        static int value = Throws2.value;
    }
    static class Throws2 {
        static int value = 1;
        static { if (value == 1) throw new RuntimeException("deep"); }
    }

    static String bits(Object o) {
        boolean[] is = {
            o instanceof Object, o instanceof Object[], o instanceof Object[][], o instanceof Comparable[],
            o instanceof CharSequence[], o instanceof Cloneable, o instanceof Serializable, o instanceof Cloneable[],
            o instanceof Serializable[], o instanceof String[], o instanceof int[], o instanceof Runnable[]};
        StringBuilder s = new StringBuilder();
        for (int i = 0; i < is.length; i++) s.append(is[i] ? '1' : '0');
        return s.append(' ').toString();
    }

    static String cast(Object o, int to) {
        try {
            Object r;
            switch (to) {
                case 0: r = (Object[]) o; break;
                case 1: r = (Object[][]) o; break;
                case 2: r = (Cloneable) o; break;
                case 3: r = (Serializable) o; break;
                case 4: r = (Cloneable[]) o; break;
                default: r = (Comparable[]) o; break;
            }
            return r == o ? "1" : "?";
        } catch (ClassCastException e) {
            return "0";
        }
    }

    static String store(Object[] into, Object o) {
        try {
            into[0] = o;
            return into[0] == o ? "1" : "?";
        } catch (ArrayStoreException e) {
            return "0";
        }
    }

    static Object[] arrays() {
        return new Object[] {
            new Object[1], new String[1], new Comparable[1], new Runnable[1], new int[1], new int[1][1],
            new Comparable[1][1], new Runnable[1][1], new Object[1][1], "text", new Object()};
    }

    static String use(int how) {
        try {
            switch (how) {
                case 0: return "" + Throws.value;
                case 1: return "" + Throws.get();
                case 2: return "" + new Throws();
                case 3: return "" + Fails.value;
                case 4: return "" + Faults.nothing;
                case 5: return "" + Sub.own;
                case 6: return "" + Super.value;
                case 7: return "" + Nested.value;
                default: return "" + Throws2.value;
            }
        } catch (Throwable t) {
            // Newer JVMs add a cause to the error of later uses.
            Throwable cause = t instanceof NoClassDefFoundError ? null : t.getCause();
            return t.getClass().getName() + " " + t.getMessage() + " " + cause + "; ";
        }
    }

    static String units(String s) {
        StringBuilder out = new StringBuilder();
        for (int i = 0; i < s.length(); i++) out.append(Integer.toHexString(s.charAt(i))).append(' ');
        return out.toString();
    }

    static final String HALF = "\udc00";

    static String test(int question) {
        Object[] all = arrays();
        StringBuilder s = new StringBuilder();
        switch (question) {
            case 0:
                for (int i = 0; i < all.length; i++) s.append(bits(all[i]));
                break;
            case 1:
                for (int i = 0; i < all.length; i++) {
                    for (int to = 0; to < 6; to++) s.append(cast(all[i], to));
                    s.append(' ');
                }
                break;
            case 2: {
                Object[][] into = {
                    new Object[1], new Object[1][], new Comparable[1], new Comparable[1][], new Cloneable[1],
                    new Serializable[1], new Runnable[1][], new Object[1][][]};
                for (int i = 0; i < all.length; i++) {
                    for (int j = 0; j < into.length; j++) s.append(store(into[j], all[i]));
                    s.append(' ');
                }
                break;
            }
            case 3: s.append(use(0)).append(use(0)).append(use(1)).append(use(2)); break;
            case 4: s.append(use(3)).append(use(3)); break;
            case 5: s.append(use(4)).append(use(4)); break;
            case 6: s.append(use(5)).append(use(5)).append(use(6)); break;
            case 7: s.append(use(7)).append(use(7)).append(use(8)); break;
            case 8:
                s.append(units("\ud83d")).append(units("a\ude00b\u0000")).append(units("\ude00\ud83d"));
                s.append(units("\ud83d\ude00\ud83d")).append(units(HALF)).append("\ud83d".equals("\ud83e"));
                s.append("a\ud83d" == "a\ud83d").append(("\ud83d" + "\ude00".substring(0)).equals("\ud83d\ude00"));
                break;
            case 9: {
                Object lock = new Object();
                s.append(Thread.holdsLock(lock));
                synchronized (lock) {
                    s.append(Thread.holdsLock(lock));
                    synchronized (lock) { s.append(Thread.holdsLock(lock)); }
                    s.append(Thread.holdsLock(lock)).append(Thread.holdsLock(s));
                }
                s.append(Thread.holdsLock(lock));
                try {
                    Thread.holdsLock(null);
                } catch (NullPointerException e) {
                    s.append("npe");
                }
                break;
            }
            default: return null;
        }
        return s.toString();
    }

    public static void main(String[] args) {
        for (int i = 0; i < 10; i++) System.out.println(test(i));
    }
}
