package bench;

/** A menu state loop run by both bodyjar and HotSpot; the checksums must match. */
public class BenchWork {

    public static long run(int frames) {
        final int n = 16;
        String[] labels = new String[n];
        boolean[] visible = new boolean[n];
        java.util.Hashtable table = new java.util.Hashtable();
        for (int i = 0; i < n; i++) {
            labels[i] = "item-" + i;
            table.put(new Integer(i), labels[i]);
        }
        int focus = 0;
        long checksum = 0;
        for (int f = 0; f < frames; f++) {
            switch (f % 7) {
                case 3:
                    focus = (focus + 1) % n;
                    break;
                case 5:
                    focus = (focus + n - 1) % n;
                    break;
                default:
                    break;
            }
            labels[focus] = "item-" + focus + "-" + (f & 3);
            visible[focus] = !visible[focus];
            StringBuilder sb = new StringBuilder();
            sb.append(labels[focus]);
            sb.append('#').append(f);
            checksum += sb.length();
            checksum += sb.toString().charAt(0);
            checksum += ((String) table.get(new Integer(focus))).length();
            int x = 100 + focus * 10;
            checksum += (long) (Math.sqrt((double) x) * (f % 2 == 0 ? 1.0 : -1.0));
            checksum ^= (long) x;
        }
        return checksum;
    }

    public static void main(String[] args) {
        int frames = args.length > 0 ? Integer.parseInt(args[0]) : 100000;
        long t0 = System.nanoTime();
        long checksum = run(frames);
        long t1 = System.nanoTime();
        System.out.println("CHECKSUM " + checksum);
        System.out.println("NS " + (t1 - t0));
        System.out.println("READY");
    }
}