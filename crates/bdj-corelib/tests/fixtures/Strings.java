package fix;

import java.util.Arrays;
import java.util.Collections;
import java.util.Locale;

public class Strings {
    static String trim() {
        return Fix.of("  a b \t\n".trim(), "".trim().length(), " \u0001 ".trim().length(), "x".trim());
    }

    static String bytes() throws Exception {
        String s = "a\u00e9\u20ac";
        return Fix.of(
                Fix.bytes(s.getBytes("US-ASCII")), Fix.bytes(s.getBytes("ISO-8859-1")),
                Fix.bytes(s.getBytes("UTF-8")), Fix.bytes(s.getBytes("UTF-16")),
                Fix.bytes(s.getBytes("UTF-16BE")), Fix.bytes(s.getBytes("UTF-16LE")),
                Fix.bytes(s.getBytes()), Fix.bytes("".getBytes("UTF-16")));
    }

    static String fromBytes() throws Exception {
        byte[] b = {97, 98, 99, (byte) 0xc3, (byte) 0xa9};
        return Fix.of(new String(b), new String(b, 1, 2), new String(b, "ISO-8859-1"), new String(b, 3, 2, "UTF-8"),
                new String(b, "us-ascii"), new String(new byte[] {-2, -1, 0, 65}, "UTF-16"),
                Fix.thrown(new Fix.Step() {
                    public Object run() throws Exception {
                        return new String(new byte[2], "nope");
                    }
                }),
                Fix.thrown(new Fix.Step() {
                    public Object run() throws Exception {
                        return new String(new byte[2], 1, 2);
                    }
                }),
                Fix.thrown(new Fix.Step() {
                    public Object run() throws Exception {
                        return "a".getBytes("nope");
                    }
                }));
    }

    static String ignoringCase() {
        return Fix.of("Hello".equalsIgnoreCase("hELLO"), "a".equalsIgnoreCase(null), "a".equalsIgnoreCase("ab"),
                "abc".compareToIgnoreCase("ABD"), "abc".compareToIgnoreCase("AB"),
                "xxHELLOyy".regionMatches(true, 2, "hello", 0, 5), "xxHELLOyy".regionMatches(2, "hello", 0, 5),
                "abc".regionMatches(1, "xbc", 1, 2), "abc".regionMatches(-1, "abc", 0, 1),
                "abc".regionMatches(0, "abc", 0, 9), "abc".regionMatches(0, "abc", 0, -1));
    }

    static String order() {
        String[] a = {"b", "C", "a", "D"};
        Arrays.sort(a, String.CASE_INSENSITIVE_ORDER);
        return Fix.of(Arrays.asList(a), "abc".compareTo("abd"));
    }

    static String editing() {
        return Fix.of("a.b.c".replace('.', '/'), "ab".concat("cd"), "abcd".subSequence(1, 3), "aaa".replace("a", "bb"),
                "ab".replace("", "-"), "abc".contains("bc"), "x".toUpperCase(Locale.ENGLISH), "X".toLowerCase(Locale.US),
                "abc".contentEquals(new StringBuffer("abc")), "abc".contentEquals(new StringBuffer("ab")));
    }

    static String chars() {
        char[] c = new char[5];
        Arrays.fill(c, '.');
        "hello".getChars(1, 4, c, 1);
        return Fix.of(new String(c), "abc".toCharArray().length, String.valueOf(new char[] {'a', 'b', 'c'}, 1, 2),
                String.copyValueOf(new char[] {'x', 'y'}), String.copyValueOf(new char[] {'x', 'y'}, 1, 1),
                overflows());
    }

    /** JDK releases disagree on which IndexOutOfBoundsException. */
    private static boolean overflows() {
        try {
            "hello".getChars(0, 5, new char[2], 0);
            return false;
        } catch (IndexOutOfBoundsException e) {
            return true;
        }
    }

    static String asSequence() {
        CharSequence s = "abc";
        CharSequence b = new StringBuffer("def");
        return Fix.of(s.length(), s.charAt(1), s.subSequence(0, 2), b.length(), b.charAt(2), b.subSequence(1, 3), b);
    }

    static String builderEdits() {
        StringBuffer b = new StringBuffer(4);
        b.append("hello world").delete(5, 7).deleteCharAt(0).insert(0, "J").insert(2, 42).insert(3, 'c');
        b.replace(0, 1, "MM").setCharAt(1, 'N');
        b.insert(0, true).insert(0, 1.5f).insert(0, 2L).insert(0, new char[] {'<', '>'}).insert(0, (Object) null);
        String all = b.toString();
        b.setLength(3);
        String cut = b.toString();
        b.setLength(5);
        return Fix.of(all, cut, b.length(), (int) b.charAt(4), new StringBuffer("abc").reverse(),
                new StringBuffer("a\ud83d\ude00b").reverse(), new StringBuffer("abcdef").delete(2, 99));
    }

    static String builderQueries() {
        StringBuilder b = new StringBuilder("abcabc");
        char[] c = new char[3];
        b.getChars(1, 4, c, 0);
        return Fix.of(b.substring(4), b.substring(1, 3), b.indexOf("c"), b.indexOf("c", 3), b.lastIndexOf("a"),
                b.lastIndexOf("a", 2), new String(c), new StringBuilder().capacity(), new StringBuilder(40).capacity(),
                new StringBuffer("ab").append(new char[] {'c'}).append(new char[] {'d', 'e', 'f'}, 1, 2)
                        .append(new StringBuffer("g")).append((CharSequence) "hij", 1, 2));
    }

    static String builderCapacity() {
        StringBuffer b = new StringBuffer();
        b.append("keep").ensureCapacity(100);
        return Fix.of(b.capacity() >= 100, b);
    }

    static String builderRanges() {
        return Fix.of(
                Fix.thrown(new Fix.Step() {
                    public Object run() throws Exception {
                        return new StringBuffer("ab").deleteCharAt(2);
                    }
                }), Fix.thrown(new Fix.Step() {
                    public Object run() throws Exception {
                        return new StringBuffer("ab").insert(3, "x");
                    }
                }),
                Fix.thrown(new Fix.Step() {
                    public Object run() throws Exception {
                        return new StringBuffer("ab").delete(2, 1);
                    }
                }), Fix.thrown(new Fix.Step() {
                    public Object run() throws Exception {
                        return new StringBuffer("ab").charAt(-1);
                    }
                }),
                Fix.thrown(new Fix.Step() {
                    public Object run() throws Exception {
                        return new StringBuffer("ab").substring(3);
                    }
                }), Fix.thrown(new Fix.Step() {
                    public Object run() throws Exception {
                        return new StringBuffer("ab").replace(3, 4, "x");
                    }
                }),
                Fix.thrown(new Fix.Step() {
                    public Object run() throws Exception {
                        return new StringBuffer(-1);
                    }
                }));
    }

    static String constants() {
        return Fix.of(Integer.TYPE, Boolean.TYPE, Character.TYPE, Byte.TYPE, Short.TYPE, Long.TYPE, Float.TYPE,
                Double.TYPE, Void.TYPE, int.class == Integer.TYPE, Collections.EMPTY_LIST);
    }
}
