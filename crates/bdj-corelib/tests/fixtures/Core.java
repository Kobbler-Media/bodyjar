package fix;

import java.io.IOException;
import java.io.InputStream;
import java.io.PrintStream;
import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.PrintWriter;
import java.io.StringWriter;
import java.util.Properties;

/** The members of java.lang that are not about threads or reflection. */
public class Core {
    interface Test {
        int of(int c);
    }

    /** A digest of what {@code t} says of every character. */
    private static String digest(Test t, int end) {
        int h = 0;
        for (int c = 0; c < end; c++) {
            h = h * 31 + t.of(c);
        }
        return Integer.toHexString(h);
    }

    static String characterProperties() {
        Test[] tests = {
            new Test() { public int of(int c) { return Character.getType(c); } },
            new Test() { public int of(int c) { return Character.getDirectionality(c); } },
            new Test() { public int of(int c) { return Character.getNumericValue(c); } },
            new Test() { public int of(int c) { return Character.isMirrored(c) ? 1 : 0; } },
        };
        String out = "";
        for (int i = 0; i < tests.length; i++) {
            out += digest(tests[i], 0x30000) + " ";
        }
        return out;
    }

    static String characterMappings() {
        Test[] tests = {
            new Test() { public int of(int c) { return Character.toUpperCase(c); } },
            new Test() { public int of(int c) { return Character.toLowerCase(c); } },
            new Test() { public int of(int c) { return Character.toTitleCase(c); } },
            new Test() { public int of(int c) { return Character.digit(c, 36); } },
        };
        String out = "";
        for (int i = 0; i < tests.length; i++) {
            out += digest(tests[i], 0x20000) + " ";
        }
        return out;
    }

    static String characterTests() {
        String some = "aZ0_$ \t\u001c\u0000\u00a0\u00aa\u00e9\u0130\u01c5\u0301\u0660\u0905\u2007\u2028\u2160\u24b6\u4e2d\ufeff\uffff" + String.valueOf((char) 0xd800);
        StringBuffer out = new StringBuffer();
        for (int i = 0; i < some.length(); i++) {
            char c = some.charAt(i);
            boolean[] is = {Character.isDefined(c), Character.isDigit(c), Character.isLetter(c), Character.isLetterOrDigit(c),
                Character.isLowerCase(c), Character.isUpperCase(c), Character.isTitleCase(c), Character.isWhitespace(c),
                Character.isSpaceChar(c), Character.isISOControl(c), Character.isIdentifierIgnorable(c),
                Character.isJavaIdentifierStart(c), Character.isJavaIdentifierPart(c), Character.isUnicodeIdentifierStart(c),
                Character.isUnicodeIdentifierPart(c), Character.isJavaLetter(c), Character.isJavaLetterOrDigit(c),
                Character.isSpace(c)};
            int bits = 0;
            for (int k = 0; k < is.length; k++) {
                bits = bits * 2 + (is[k] ? 1 : 0);
            }
            out.append(Integer.toHexString(bits)).append(' ');
        }
        return out + new String(Character.toChars(0x1d11e)).substring(1) + Character.toChars(0x1d11e, new char[4], 1)
                + Character.isSurrogatePair('\ud834', '\udd1e') + new Character('b').compareTo(new Character('a'))
                + (int) Character.reverseBytes('\u1234') + Character.MAX_RADIX + Character.MIN_RADIX
                + Fix.thrown(new Fix.Step() {
                    public Object run() {
                        return Character.toChars(-1);
                    }
                });
    }

    static String caseOfWords() {
        return "Stra\u00dfe \u0130\ufb01 \u03a3\u03a3".toUpperCase() + "|" + "\u039f\u03a3 \u0130\u03a3".toLowerCase() + "|"
                + ("\ud801\udc00" + String.valueOf((char) 0xd800) + "X").toLowerCase();
    }

    static String limits() {
        return Fix.of(new Double(Double.MIN_VALUE), new Double(Double.MIN_NORMAL), new Float(Float.MIN_VALUE),
                new Float(Float.MIN_NORMAL), new Float(1e40), new Double("-0x1p-2").isNaN() ? "nan" : "number")
                + new Float("NaN").isNaN() + new Double(1 / 0.0).isInfinite() + Double.MIN_EXPONENT + Float.MAX_EXPONENT;
    }

    static String parsed() {
        String[] texts = {"0", "-0x80", "+#7f", "010", "-32768", "300", "", "0x", "--1", "1-", "9223372036854775807",
            "-0x8000000000000000", "0x8000000000000000", "2147483648", "+", "08"};
        StringBuffer out = new StringBuffer();
        for (int i = 0; i < texts.length; i++) {
            for (int kind = 0; kind < 8; kind++) {
                String t = texts[i];
                try {
                    Object n = kind == 0 ? Byte.decode(t) : kind == 1 ? Short.decode(t) : kind == 2 ? (Object) Integer.decode(t)
                            : kind == 3 ? (Object) Long.decode(t) : kind == 4 ? new Byte(t) : kind == 5 ? (Object) new Short(t)
                            : kind == 6 ? (Object) new Integer(t) : new Long(t);
                    out.append(n);
                } catch (NumberFormatException e) {
                    out.append('!');
                }
                out.append(' ');
            }
        }
        return out + "" + new Boolean("tRue") + new Boolean((String) null) + Boolean.valueOf("no") + new Double(" 1e3 ");
    }

    static String fromProperties() {
        System.setProperty("fix.n", "0x10");
        System.setProperty("fix.b", "TRUE");
        System.setProperty("fix.bad", "z");
        return Fix.of(Integer.getInteger("fix.n"), Integer.getInteger("fix.bad", 3), Integer.getInteger("fix.none"),
                Long.getLong("fix.n"), Long.getLong("fix.bad", 4L), Long.getLong(null))
                + Boolean.getBoolean("fix.b") + Boolean.getBoolean("") + Boolean.getBoolean("fix.n");
    }

    static String bits() {
        long[] all = {0, 1, -1, 0x123456789abcdefL, Long.MIN_VALUE, 1L << 40};
        StringBuffer out = new StringBuffer();
        for (int i = 0; i < all.length; i++) {
            long n = all[i];
            int k = (int) n;
            out.append(Long.bitCount(n)).append(',').append(Long.highestOneBit(n)).append(',').append(Long.lowestOneBit(n))
                    .append(',').append(Long.numberOfLeadingZeros(n)).append(',').append(Long.numberOfTrailingZeros(n))
                    .append(',').append(Long.reverse(n)).append(',').append(Long.reverseBytes(n)).append(',')
                    .append(Long.rotateLeft(n, 9)).append(',').append(Long.rotateRight(n, 73)).append(',')
                    .append(Long.signum(n)).append(',').append(Integer.highestOneBit(k)).append(',')
                    .append(Integer.lowestOneBit(k)).append(',').append(Integer.reverseBytes(k)).append(',')
                    .append(Short.reverseBytes((short) k)).append(' ');
        }
        return out.toString();
    }

    static String math() {
        double[] all = {0.0, -0.0, 0.5, 2.5, -3.5, 1e-310, 1e300, Double.MAX_VALUE, Double.NaN, Double.NEGATIVE_INFINITY, 20.25};
        StringBuffer out = new StringBuffer();
        for (int i = 0; i < all.length; i++) {
            double d = all[i];
            double[] r = {Math.rint(d), Math.copySign(1, d), Math.getExponent(d), Math.nextUp(d), Math.nextAfter(d, 0),
                Math.ulp(d), Math.scalb(d, -3), Math.scalb(d, 5000), Math.toDegrees(d), Math.toRadians(d),
                Math.ulp((float) d), Math.nextAfter((float) d, 9), Math.getExponent((float) d), Math.scalb((float) d, 7)};
            for (int k = 0; k < r.length; k++) {
                out.append(r[k]).append(' ');
            }
        }
        return out.toString();
    }

    static String strictMath() {
        double[] all = {0.0, -0.0, 0.5, -2.75, 21.5, 1e-9, 700, Double.NaN, Double.POSITIVE_INFINITY};
        StringBuffer out = new StringBuffer().append(StrictMath.E).append(StrictMath.PI);
        for (int i = 0; i < all.length; i++) {
            double d = all[i];
            double[] r = {StrictMath.sinh(d), StrictMath.cosh(d), StrictMath.tanh(d), StrictMath.expm1(d), StrictMath.log1p(d),
                StrictMath.sin(d), StrictMath.exp(d), StrictMath.log(d), StrictMath.sqrt(d), StrictMath.atan2(d, 2),
                StrictMath.pow(d, 3), StrictMath.floor(d), StrictMath.max(d, 1)};
            for (int k = 0; k < r.length; k++) {
                out.append(r[k]).append(' ');
            }
        }
        return out.toString();
    }

    static String strings() {
        byte[] raw = {65, 66, -23, 67};
        byte[] low = new byte[5];
        "ab\u0143d".getBytes(1, 4, low, 1);
        final StringBuffer b = new StringBuffer((CharSequence) "seq");
        return Fix.of(new String(raw, 0), new String(raw, 1, 1, 2), new String(new int[] {0x41, 0x1d11e, 0x42}, 0, 3).length(),
                new String(new StringBuffer("sbuf")) + new String(new StringBuilder("sbld")), low[1] + "," + low[2] + "," + low[3],
                b.insert(1, "0123", 1, 3), new StringBuilder((CharSequence) b).insert(0, (CharSequence) null, 0, 4))
                + Fix.thrown(new Fix.Step() {
                    public Object run() {
                        return b.insert(0, "0123", 2, 5);
                    }
                }) + Fix.thrown(new Fix.Step() {
                    public Object run() {
                        return new String((StringBuffer) null);
                    }
                }) + Fix.thrown(new Fix.Step() {
                    public Object run() {
                        return new String(new int[] {-5}, 0, 1);
                    }
                });
    }

    static String throwables() {
        Throwable cause = new IOException("io");
        Throwable[] all = {new AssertionError(), new AssertionError(cause), new AssertionError(1.5), new AssertionError('c'),
            new AssertionError(false), new AssertionError((Object) null), new ExceptionInInitializerError(cause),
            new ExceptionInInitializerError("text"), new ThreadDeath(), new ArrayIndexOutOfBoundsException(7),
            new StringIndexOutOfBoundsException(-1), new IllegalArgumentException(cause), new IllegalStateException("s", cause),
            new SecurityException("s", cause), new UnsupportedOperationException(cause), new ClassNotFoundException("c", cause)};
        StringBuffer out = new StringBuffer();
        for (int i = 0; i < all.length; i++) {
            out.append(all[i]).append('/').append(all[i].getCause() == null ? "-" : all[i].getCause().getMessage()).append(' ');
        }
        return out.append(((ClassNotFoundException) all[15]).getException() == cause)
                .append(((ExceptionInInitializerError) all[6]).getException() == cause)
                .append((Object) new IllegalThreadStateException() instanceof IllegalArgumentException)
                .append(IllegalMonitorStateException.class.getSuperclass()).toString();
    }

    static String stackTraces() {
        final Exception e = new Exception("outer", new Exception("inner"));
        StackTraceElement[] lines = {new StackTraceElement("a.B", "run", "B.java", 12)};
        e.setStackTrace(lines);
        e.getCause().setStackTrace(new StackTraceElement[0]);
        lines[0] = null;
        StringWriter out = new StringWriter();
        e.printStackTrace(new PrintWriter(out, true));
        return out + "" + e.getStackTrace().length + Fix.thrown(new Fix.Step() {
            public Object run() {
                e.setStackTrace(new StackTraceElement[1]);
                return null;
            }
        });
    }

    static String streams() throws Exception {
        PrintStream out = System.out;
        PrintStream err = System.err;
        InputStream in = System.in;
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        try {
            System.setOut(new PrintStream(bytes, true));
            System.setErr(System.out);
            System.setIn(new ByteArrayInputStream(new byte[] {42}));
            System.out.print("out ");
            System.err.print("err ");
            return bytes.toString() + System.in.read() + System.in.read();
        } finally {
            System.setOut(out);
            System.setErr(err);
            System.setIn(in);
        }
    }

    static String properties() {
        System.setProperty("fix.before", "1");
        Properties all = System.getProperties();
        System.setProperty("fix.after", "2");
        all.put("fix.table", "3");
        String cleared = System.clearProperty("fix.before");
        String seen = all.getProperty("fix.after") + System.getProperty("fix.table") + cleared + System.getProperty("fix.before")
                + all.containsKey("file.separator") + System.getProperty("fix.none", "other");
        try {
            Properties own = new Properties();
            own.setProperty("only", "this");
            System.setProperties(own);
            seen += System.getProperty("only") + System.getProperty("file.separator") + (System.getProperties() == own);
        } finally {
            System.setProperties(all);
        }
        return seen + Fix.thrown(new Fix.Step() {
            public Object run() {
                return System.getProperty("");
            }
        }) + Fix.thrown(new Fix.Step() {
            public Object run() {
                return System.getProperty(null);
            }
        });
    }

    static String refusals() {
        final Runtime r = Runtime.getRuntime();
        final Thread hook = new Thread();
        r.addShutdownHook(hook);
        String out = Fix.thrown(new Fix.Step() {
            public Object run() {
                r.addShutdownHook(hook);
                return null;
            }
        }) + r.removeShutdownHook(hook) + r.removeShutdownHook(hook) + Fix.thrown(new Fix.Step() {
            public Object run() {
                System.load("/none.so");
                return null;
            }
        }) + System.mapLibraryName("x");
        try {
            r.exec("/no/such/program now");
        } catch (IOException e) {
            out += "refused";
        }
        try {
            r.loadLibrary("none");
        } catch (UnsatisfiedLinkError e) {
            out += "unlinked";
        }
        return out;
    }

    static class Inner {
        class Deep {}
    }

    static String classNames() throws Exception {
        class Local {}
        Class[] all = {Core.class, Inner.class, Inner.Deep.class, Local.class, new Object() {}.getClass(), int.class, int[][].class,
            Inner[].class, Local[].class};
        StringBuffer out = new StringBuffer();
        for (int i = 0; i < all.length; i++) {
            out.append(all[i].getSimpleName()).append(',').append(all[i].getCanonicalName()).append(',')
                    .append(all[i].isMemberClass()).append(all[i].isLocalClass()).append(all[i].isAnonymousClass()).append(' ');
        }
        return out + "" + Number.class.cast(new Integer(3)) + Integer.class.asSubclass(Number.class) + Fix.thrown(new Fix.Step() {
            public Object run() {
                return Integer.class.cast("s");
            }
        });
    }
}
