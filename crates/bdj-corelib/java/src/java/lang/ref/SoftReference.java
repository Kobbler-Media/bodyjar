package java.lang.ref;

/** Keeps its referent until a soft reference is made while the heap is nearly full. */
public class SoftReference extends Reference {
    private static final int RESERVE_DIVISOR = 4;

    /** Handles and identities of the soft references themselves, in pairs. */
    private static int[] made = new int[32];
    private static int count;

    private Object kept;

    public SoftReference(Object referent) {
        this(referent, null);
    }

    public SoftReference(Object referent, ReferenceQueue q) {
        super(referent, q);
        remember(this);
        kept = referent;
    }

    private static synchronized void remember(SoftReference r) {
        Runtime runtime = Runtime.getRuntime();
        if (runtime.freeMemory() < runtime.maxMemory() / RESERVE_DIVISOR) {
            compact(true);
        }
        if (count == made.length) {
            compact(false);
            if (count > made.length / 2) {
                int[] grown = new int[made.length * 2];
                System.arraycopy(made, 0, grown, 0, count);
                made = grown;
            }
        }
        made[count++] = handleOf(r);
        made[count++] = System.identityHashCode(r);
    }

    private static void compact(boolean release) {
        int n = 0;
        for (int i = 0; i < count; i += 2) {
            SoftReference r = (SoftReference) resolve(made[i], made[i + 1]);
            if (r == null) {
                continue;
            }
            if (release) {
                r.kept = null;
            }
            made[n++] = made[i];
            made[n++] = made[i + 1];
        }
        count = n;
    }

    public void clear() {
        kept = null;
        super.clear();
    }
}
