import java.util.*;
public class Exhaust {
  public static void main(String[] a) {
    StringTokenizer st = new StringTokenizer("a b", " ");
    st.nextToken(); st.nextToken();
    System.out.println("exhausted hasMore=" + st.hasMoreTokens() + " count=" + st.countTokens());
    try { System.out.println("next=[" + st.nextToken() + "]"); } catch (RuntimeException e) { System.out.println("next<" + e.getClass().getSimpleName() + ">"); }
    StringTokenizer t = new StringTokenizer("a b");
    Enumeration<?> e = t;
    System.out.println("nextElement=[" + e.nextElement() + "] hasMoreTokens=" + t.hasMoreTokens());
    System.out.println("nextToken=[" + t.nextToken() + "] hasMoreElements=" + e.hasMoreElements());
    try { e.nextElement(); } catch (RuntimeException ex) { System.out.println("nextElement<" + ex.getClass().getSimpleName() + ">"); }
    StringTokenizer u = new StringTokenizer("a b");
    System.out.println("next-without-hm=[" + u.nextToken() + "]");
  }
}
