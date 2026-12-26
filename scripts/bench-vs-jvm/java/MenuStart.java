/** Starts the committed MenuXlet on a JVM, with the empty widgets of stubs/, and times it. */
public class MenuStart {
    public static void main(String[] args) throws Exception {
        long t0 = System.nanoTime();
        basics.MenuXlet x = new basics.MenuXlet();
        x.initXlet(null);
        long t1 = System.nanoTime();
        x.startXlet();
        long t2 = System.nanoTime();
        System.out.println("PHASE init " + (t1 - t0) / 1.0e6 + " ms");
        System.out.println("PHASE start " + (t2 - t1) / 1.0e6 + " ms");
        System.out.println("READY " + (t2 - t0) / 1.0e6 + " ms");
    }
}