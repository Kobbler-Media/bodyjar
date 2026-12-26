package exec;

/** String and StringBuilder. The methods print nothing, so the JDK and the VM run the same code. */
public class Strings {

    public static String ab() {
        return "ab";
    }

    public static int lengthProbe() {
        String s = "hello";
        return s.length() + new StringBuilder("abc").length() * 2;
    }

    public static int charProbe() {
        String s = "hello";
        return s.charAt(0) * 1000 + s.charAt(1) * 100 + s.charAt(4);
    }

    public static int substringProbe() {
        return "hello world".substring(6).length() * 10
            + "hello world".substring(0, 5).length();
    }

    public static int equalsProbe() {
        return (ab().equals("ab") ? 1 : 0)
            + (ab().equals(new String("ab")) ? 2 : 0)
            + (ab().equals("ba") ? 4 : 0)
            + (ab().equals(null) ? 8 : 0);
    }

    public static int identityProbe() {
        return (ab() == ab() ? 1 : 0)
            + ((new String("ab") == "ab") ? 2 : 0)
            + (("a" + "b") == "ab" ? 4 : 0)
            + (new String(new char[] { 'a', 'b' }) == ab() ? 8 : 0);
    }

    public static int internProbe() {
        String fresh = new StringBuilder("i").append("ntern").toString();
        return (fresh.intern() == "intern" ? 1 : 0)
            + ((fresh == "intern") ? 2 : 0);
    }

    public static int hashProbe() {
        return "abc".hashCode() + "Hello, World!".hashCode();
    }

    public static int indexProbe() {
        String s = "hello world";
        return s.indexOf('o') * 100 + s.indexOf("world") * 10 + s.indexOf('z');
    }

    public static int searchProbe() {
        String s = "hello world";
        return (s.startsWith("hello") ? 1 : 0)
            + (s.endsWith("world") ? 2 : 0)
            + (s.startsWith("world", 6) ? 4 : 0)
            + (s.indexOf('o', 5) == 7 ? 8 : 0);
    }

    public static int compareProbe() {
        return ("abc".compareTo("abd") == -1 ? 1 : 0)
            + ("abd".compareTo("abc") == 1 ? 2 : 0)
            + ("abc".compareTo("abc") == 0 ? 4 : 0)
            + ("abc".compareTo("abcd") == -1 ? 8 : 0);
    }

    public static int caseProbe() {
        return "Hello".toUpperCase().length() + "HELLO".toLowerCase().length();
    }

    public static int emptyProbe() {
        return ("".isEmpty() ? 1 : 0) + ("a".isEmpty() ? 2 : 0);
    }

    public static int valueOfProbe() {
        return String.valueOf(42).length() + String.valueOf(-42).length()
            + String.valueOf(true).length() + String.valueOf('x').length();
    }

    public static int concatShapeProbe() {
        String joined = "n=" + 42 + " t=" + (1 + 2);
        return joined.length() + joined.hashCode() % 1000;
    }

    public static int sbChainProbe() {
        StringBuilder sb = new StringBuilder();
        sb.append("x=").append(42).append('-').append(true).append('c');
        sb.append(9000000000L);
        return sb.length() * 1000 + sb.toString().length();
    }

    public static int sbBufferProbe() {
        StringBuilder sb = new StringBuilder();
        for (int i = 0; i < 100; i++) {
            sb.append("ab");
        }
        String s = sb.toString();
        StringBuffer buf = new StringBuffer();
        buf.append("buf").append(7).append('!');
        return s.length() + (s.startsWith("ababab") ? 1 : 0)
            + buf.length() * 100 + buf.toString().length()
            + ("v" + null).length() + ("v" + null).hashCode() % 1000;
    }

    public static int charsProbe() {
        char[] buf = { 'a', 'b', 'c' };
        String s = new String(buf);
        char[] buf2 = { 'a', 'b', 'c', 'd' };
        return s.length() * 100 + new String(buf2, 1, 2).length() * 10
            + (new String(buf).equals("abc") ? 1 : 0);
    }

    // Each method catches its own fault and returns 1 if the type was right.
    public static int faultProbe() {
        int r = 0;
        try {
            "ab".charAt(5);
        } catch (StringIndexOutOfBoundsException e) {
            r += 1;
        }
        try {
            "ab".substring(3);
        } catch (StringIndexOutOfBoundsException e) {
            r += 2;
        }
        try {
            new String((String) null);
        } catch (NullPointerException e) {
            r += 4;
        }
        return r;
    }

    public static String sConcatChain() {
        return "x" + 1 + "-" + true + ' ' + 2.5f;
    }

    public static String sSubstring() {
        return "hello world".substring(6);
    }

    public static String sCase() {
        return "Hello, World!".toLowerCase() + "/" + "Hello".toUpperCase();
    }

    public static String sValueOfInt() {
        return String.valueOf(1234567890);
    }

    public static String sValueOfFloat() {
        return String.valueOf(0.1f) + "|" + String.valueOf(1.0f / 3.0f);
    }

    public static String sValueOfDouble() {
        return String.valueOf(1.0 / 3.0) + "|" + String.valueOf(100.0);
    }

    public static String sInterned() {
        return new StringBuilder("i").append("nterned").toString().intern();
    }

    public static String sGrow() {
        StringBuilder sb = new StringBuilder();
        for (int i = 0; i < 60; i++) {
            sb.append(i % 10);
        }
        return sb.toString();
    }

    public static String concatProbe() {
        return "n=" + 42 + " t=" + (1 + 2);
    }

    public static String charProbe2() {
        return "abc".substring(1) + "/" + new String(new char[] { 'x', 'y' });
    }
}