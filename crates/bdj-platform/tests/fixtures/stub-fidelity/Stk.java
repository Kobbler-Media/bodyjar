import java.util.*;

public class Stk {
    static String j(Object s) { return s == null ? "<null>" : "[" + s + "]"; }

    // Walk a tokenizer to exhaustion, rendering the tokens.
    static String walk(StringTokenizer st) {
        StringBuilder sb = new StringBuilder();
        try {
            while (st.hasMoreTokens()) sb.append(j(st.nextToken()));
        } catch (RuntimeException e) { sb.append("<").append(e.getClass().getSimpleName()).append(">"); }
        return sb.length() == 0 ? "<none>" : sb.toString();
    }

    static void row(String label, String in, String delim) {
        StringBuilder out = new StringBuilder(label).append(" | in=").append(j(in)).append(" delim=").append(j(delim)).append(" : ");
        StringTokenizer st;
        try {
            st = delim == null && in != null ? new StringTokenizer(in)
               : delim == null ? new StringTokenizer((String) null, null)
               : new StringTokenizer(in, delim);
        } catch (RuntimeException e) {
            System.out.println(out + " ctor<" + e.getClass().getSimpleName() + ">");
            return;
        }
        out.append("ctor-ok ");
        try { out.append("hasMore=").append(st.hasMoreTokens()).append(' '); }
        catch (RuntimeException e) { out.append("hasMore<").append(e.getClass().getSimpleName()).append("> "); }
        out.append("walk=").append(walk(st));
        System.out.println(out);
    }

    public static void main(String[] a) {
        row("default-multi", "a bb\tccc\ndddd", null);
        row("custom-_ ", "a-b_c", "-_");
        row("pad", "  a  b  ", null);
        row("empty-delim", "a,b", "");
        row("null-delim-ctor", "a", null);
        row("null-str", null, null);
        row("consecutive", "a,,bb", ",");
        row("all-delims", ",,,", ",");
        row("empty-str", "", null);
        row("trailing", "a,", ",");
        row("leading", ",a", ",");
        row("null-delim-walk", "a,b", null);
        row("space-in-custom", "a b", ",");

        // The two-argument ctor with a *null* delimiter set: the JDK
        // stores it (no ctor fault) and NPEs on the first walk.
        try {
            StringTokenizer nz = new StringTokenizer("a,b", (String) null);
            StringBuilder o = new StringBuilder("null-delim-2arg | ctor-ok ");
            try { o.append("hasMore=").append(nz.hasMoreTokens()); }
            catch (RuntimeException e) { o.append("hasMore<").append(e.getClass().getSimpleName()).append("> "); }
            try { o.append("next=").append(j(nz.nextToken())); }
            catch (RuntimeException e) { o.append("next<").append(e.getClass().getSimpleName()).append(">"); }
            System.out.println(o);
        } catch (RuntimeException e) {
            System.out.println("null-delim-2arg | ctor<" + e.getClass().getSimpleName() + ">");
        }
        // A true exhaustion row: one token, then the walk ends.
        StringTokenizer ex2 = new StringTokenizer("a b", " ");
        System.out.println("exhaust-2 | " + j(ex2.nextToken()) + " hasMore=" + ex2.hasMoreTokens());
        try { ex2.nextToken(); System.out.println("exhaust-2-next | <no fault>"); }
        catch (RuntimeException e) { System.out.println("exhaust-2-next | <" + e.getClass().getSimpleName() + ">"); }
        // countTokens on an exhausted tokenizer, and on a null delim set.
        try {
            StringTokenizer nc = new StringTokenizer("a,b", (String) null);
            System.out.println("null-delim-count | " + nc.countTokens());
        } catch (RuntimeException e) { System.out.println("null-delim-count | <" + e.getClass().getSimpleName() + ">"); }

        // countTokens does not consume: hasMoreTokens survives it.
        StringTokenizer st = new StringTokenizer("a b c");
        int c1 = st.countTokens();
        boolean hm = st.hasMoreTokens();
        String t = st.nextToken();
        int c2 = st.countTokens();
        System.out.println("countTokens-then-walk | counts=" + c1 + "," + c2 + " hasMore=" + hm + " next=" + j(t));

        // countTokens mutates the position (walk after a full count).
        StringTokenizer st2 = new StringTokenizer("a b c");
        int cc = st2.countTokens();
        StringBuilder sb = new StringBuilder();
        try { while (st2.hasMoreTokens()) sb.append(j(st2.nextToken())); } catch (RuntimeException e) { sb.append("<").append(e.getClass().getSimpleName()).append(">"); }
        System.out.println("countTokens-then-drain | count=" + cc + " walk=" + sb);

        // The Enumeration aliases track the same position.
        StringTokenizer st3 = new StringTokenizer("a b");
        Enumeration<?> e = st3;
        Object a1 = e.nextElement();
        boolean hm3 = st3.hasMoreTokens();
        String a2 = st3.nextToken();
        System.out.println("enumeration-alias | " + j(a1) + " hasMore=" + hm3 + " " + j(a2));

        // hasMoreTokens before nextToken, and nextToken without it.
        StringTokenizer st4 = new StringTokenizer("a  b");
        System.out.println("hm-then-next | " + st4.hasMoreTokens() + " " + j(st4.nextToken()));
        StringTokenizer st5 = new StringTokenizer("a  b");
        System.out.println("next-without-hm | " + j(st5.nextToken()));
        StringTokenizer st6 = new StringTokenizer("a  b");
        st6.nextToken();
        System.out.println("exhausted | hasMore=" + st6.hasMoreTokens());
        try { st6.nextToken(); System.out.println("exhausted-next | <no fault>"); }
        catch (RuntimeException ex) { System.out.println("exhausted-next | <" + ex.getClass().getSimpleName() + ">"); }
    }
}
