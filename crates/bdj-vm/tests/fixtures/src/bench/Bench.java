package bench;

/** A compute-heavy loop for measuring instruction dispatch. */
public class Bench {

    public static long loop(int iters, int seed) {
        int[] a = new int[64];
        int s = seed;
        for (int i = 0; i < a.length; i++) {
            a[i] = seed + i;
        }
        for (int n = 0; n < iters; n++) {
            int i = n & 63;
            int v = a[i];
            v = v ^ (s << 3);
            v = v + (s >>> 5);
            v = v ^ (v >> 7);
            s = v + n;
            if ((s & 1) == 0) {
                s ^= 0x9e3779b9;
            }
            v = v * 31 - (s >>> 3);
            a[i] = v;
            float f = (v & 0xffff) * 0.5f;
            s += (int) f;
        }
        long acc = 0;
        for (int i = 0; i < a.length; i++) {
            acc = acc * 1000003 + a[i];
        }
        return acc;
    }
}