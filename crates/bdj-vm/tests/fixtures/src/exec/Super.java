package exec;

public class Super {
    public static int base;
    public static int seq;

    static {
        base = 1;
        seq = seq * 10 + 1;
    }

    public static int bump() {
        seq = seq + 1;
        return seq;
    }

    public static int superView() {
        return base * 100 + seq;
    }
}