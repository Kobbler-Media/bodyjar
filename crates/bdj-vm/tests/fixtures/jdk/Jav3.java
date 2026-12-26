// Shows what javac --release 8 emits for string concatenation with boxed values.
public class Jav3 {
    static String concatShapes(int i, long l, double d, float f, char c, boolean b) {
        return "i=" + i + " l=" + l + " d=" + d + " f=" + f + " c=" + c + " b=" + b;
    }

    static String boxed(String s) {
        return s + Integer.valueOf(5) + Long.valueOf(6L) + Boolean.TRUE;
    }

    static int autoBox(int i) {
        Integer boxed = i;
        int back = boxed;
        Long lb = 7L;
        return back + lb.intValue() + Integer.compare(i, 1);
    }

    public static void main(String[] args) {
        System.out.println(Jav3.concatShapes(1, 2L, 3.0, 4.0f, '5', true));
        System.out.println(Jav3.boxed("x"));
        System.out.println(Jav3.autoBox(3));
    }
}