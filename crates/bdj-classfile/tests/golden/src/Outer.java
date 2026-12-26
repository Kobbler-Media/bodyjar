public class Outer {
    private int secret = 1;
    public class Member { public int peek() { return secret; } }
    public static class StaticNested { public static final int K = 2; }
    public void localScopes() {
        class Local { int f() { return 42; } }
        Runnable r = new Runnable() { public void run() { System.out.print(new Local().f()); } };
        r.run();
    }
}
