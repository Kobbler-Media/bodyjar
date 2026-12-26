package pointer;

/** The scenario the next xlet start runs. */
public class Mode {
    static String next;

    public static void set(String mode) { next = mode; }

    static synchronized void log(String s) { System.out.println(s); }
}
