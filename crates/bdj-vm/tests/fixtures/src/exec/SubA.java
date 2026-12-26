package exec;

public class SubA extends Super {
    public static int derived;

    static {
        derived = base * 10 + 2;
        seq = seq * 10 + 2;
    }

    public static int aView() {
        return derived * 1000 + superView();
    }
}