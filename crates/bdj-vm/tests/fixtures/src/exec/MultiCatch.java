package exec;

/** Two catch clauses over one try range. The test only loads and verifies this class. */
public class MultiCatch {

    public static int run() {
        try {
            throw new IllegalStateException("x");
        } catch (RuntimeException e) {
            return -1;
        } catch (Exception e) {
            return -2;
        }
    }

    public static void main(String[] a) {
        System.out.println("run=" + run());
    }
}