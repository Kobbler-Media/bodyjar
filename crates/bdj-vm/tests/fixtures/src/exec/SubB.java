package exec;

/** selfCheck() runs from SubB's own clinit, which must not start it again. */
public class SubB extends Super {
    public static int reentered;

    static {
        reentered = bump();
        reentered += 10 * selfCheck();
    }

    static int selfCheck() {
        return reentered / 10;
    }

    public static int bView() {
        return reentered * 100 + seq;
    }
}