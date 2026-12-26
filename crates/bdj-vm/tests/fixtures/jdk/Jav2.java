// Shows what javac --release 8 emits for wrapper, Character, Math and System calls.
public class Jav2 {
    static int wrapperShapes(int i, long l, double d, float f) {
        Integer a = Integer.valueOf(i);
        Integer b = i;
        int u = a.intValue();
        long lu = Long.valueOf(l).longValue();
        double du = Double.valueOf(d).doubleValue();
        float fu = Float.valueOf(f).floatValue();
        byte bu = Byte.valueOf((byte) i).byteValue();
        short su = Short.valueOf((short) i).shortValue();
        Integer p = Integer.parseInt("12");
        Long q = Long.valueOf("12");
        String s = a.toString();
        String r = Integer.toString(i, 16);
        int cmp = a.compareTo(b);
        int c = Integer.compare(i, 1);
        boolean eq = a.equals(b);
        int h = a.hashCode();
        int mx = Integer.MAX_VALUE;
        return u + (int) lu + (int) du + (int) fu + bu + su + p + q.intValue()
            + s.length() + r.length() + cmp + c + (eq ? 1 : 0) + h + mx;
    }

    static String concatShapes(int i) {
        return "v" + i;
    }

    static boolean boolShapes(boolean b) {
        Boolean t = Boolean.valueOf(b);
        boolean u = t.booleanValue();
        boolean p = Boolean.parseBoolean("true");
        String s = t.toString();
        boolean id = Boolean.TRUE == t;
        return u && p && s.equals("true") && id;
    }

    static int charShapes(char c) {
        Character w = Character.valueOf(c);
        int up = Character.toUpperCase(c);
        int dv = Character.getNumericValue(c);
        String s = w.toString();
        boolean eq = w.equals(Character.valueOf(c));
        return up + dv + s.length() + (eq ? 1 : 0);
    }

    static double mathShapes(double x) {
        return Math.abs(x) + Math.max(x, 1.0) + Math.sqrt(x) + Math.floor(x)
            + Math.round(x) + Math.pow(x, 2.0) + Math.IEEEremainder(x, 2.0)
            + Math.hypot(x, 1.0) + Math.random() * 0;
    }

    static long systemShapes(int[] a) {
        long t = System.currentTimeMillis();
        long n = System.nanoTime();
        int h = System.identityHashCode(a);
        System.arraycopy(a, 0, a, 0, 0);
        String ls = System.lineSeparator();
        String v = System.getProperty("java.version");
        return t + n + h + ls.length() + (v == null ? 0 : v.length());
    }
}