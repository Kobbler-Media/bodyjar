package exec;

/** java.lang wrappers, Math, arraycopy, Character and properties. */
public class Lang {

    public static int cacheIdentity() {
        int r = 0;
        r += Integer.valueOf(127) == Integer.valueOf(127) ? 1 : 0;
        r += Integer.valueOf(-128) == Integer.valueOf(-128) ? 1 : 0;
        r += Integer.valueOf(128) != Integer.valueOf(128) ? 1 : 0;
        r += Integer.valueOf(-129) != Integer.valueOf(-129) ? 1 : 0;
        r += Long.valueOf(127L) == Long.valueOf(127L) ? 1 : 0;
        r += Long.valueOf(128L) != Long.valueOf(128L) ? 1 : 0;
        r += Short.valueOf((short) 1) == Short.valueOf((short) 1) ? 1 : 0;
        r += Short.valueOf((short) 32767) != Short.valueOf((short) 32767) ? 1 : 0;
        r += Byte.valueOf((byte) 127) == Byte.valueOf((byte) 127) ? 1 : 0;
        r += Byte.valueOf((byte) -128) == Byte.valueOf((byte) -128) ? 1 : 0;
        r += Character.valueOf((char) 65) == Character.valueOf((char) 65) ? 1 : 0;
        r += Character.valueOf((char) 128) != Character.valueOf((char) 128) ? 1 : 0;
        r += Boolean.valueOf(true) == Boolean.TRUE ? 1 : 0;
        r += Boolean.valueOf(false) == Boolean.FALSE ? 1 : 0;
        return r;
    }

    public static int parseRoundTrip() {
        int r = 0;
        r += Integer.parseInt("42") == 42 ? 1 : 0;
        r += Integer.parseInt("-ff", 16) == -255 ? 1 : 0;
        r += Integer.toString(-255, 16).equals("-ff") ? 1 : 0;
        r += Integer.toString(255).equals("255") ? 1 : 0;
        r += Long.parseLong("123456789012") == 123456789012L ? 1 : 0;
        r += Long.toString(Long.MIN_VALUE).equals("-9223372036854775808") ? 1 : 0;
        r += Integer.valueOf("-42").intValue() == -42 ? 1 : 0;
        r += Double.parseDouble("2.5") == 2.5 ? 1 : 0;
        r += Float.parseFloat("1.5") == 1.5f ? 1 : 0;
        r += Boolean.parseBoolean("TRUE") ? 1 : 0;
        r += !Boolean.parseBoolean("truex") ? 1 : 0;
        return r;
    }

    public static int charTables() {
        int r = 0;
        r += Character.isDigit('5') && !Character.isDigit('a') && !Character.isDigit(' ') ? 1 : 0;
        r += Character.isLetter('q') && Character.isLetter('Z') && !Character.isLetter('_') ? 1 : 0;
        r += Character.isLetterOrDigit('q') && Character.isLetterOrDigit('5')
                && !Character.isLetterOrDigit('-') ? 1 : 0;
        r += Character.toUpperCase('a') == 'A' && Character.toUpperCase('A') == 'A' ? 1 : 0;
        r += Character.toLowerCase('Z') == 'z' && Character.toLowerCase('z') == 'z' ? 1 : 0;
        r += Character.toUpperCase('7') == '7' ? 1 : 0;
        r += Character.getNumericValue('7') == 7 ? 1 : 0;
        r += Character.getNumericValue('f') == 15 ? 1 : 0;
        r += Character.getNumericValue('E') == 14 ? 1 : 0;
        r += Character.digit('a', 16) == 10 ? 1 : 0;
        r += Character.forDigit(10, 16) == 'a' ? 1 : 0;
        r += Character.compare('a', 'B') == 31 ? 1 : 0;
        return r;
    }

    public static int mathIntEdges() {
        int r = 0;
        r += Math.abs(Integer.MIN_VALUE) == Integer.MIN_VALUE ? 1 : 0;
        r += Math.abs(-5) == 5 && Math.abs(5) == 5 ? 1 : 0;
        r += Math.max(Integer.MIN_VALUE, 5) == 5 ? 1 : 0;
        r += Math.min(-5, Integer.MAX_VALUE) == -5 ? 1 : 0;
        r += Math.floorDiv(-5, 2) == -3 && Math.floorDiv(5, -2) == -3
                && Math.floorDiv(-5, -2) == 2 ? 1 : 0;
        r += Math.floorDiv(Integer.MIN_VALUE, -1) == Integer.MIN_VALUE ? 1 : 0;
        r += Math.floorMod(-5, 3) == 1 && Math.floorMod(5, -3) == -1
                && Math.floorMod(-5, -3) == -2 ? 1 : 0;
        r += Math.floorMod(Integer.MIN_VALUE, -1) == 0 ? 1 : 0;
        return r;
    }

    public static int mathRoundEdges() {
        int r = 0;
        r += Math.round(2.5d) == 3L && Math.round(-2.5d) == -2L && Math.round(-0.5d) == 0L ? 1 : 0;
        r += Math.round(Double.MAX_VALUE) == Long.MAX_VALUE ? 1 : 0;
        r += Math.round(Double.MIN_VALUE) == 0L ? 1 : 0;
        r += Math.round(-1.5d) == -1L ? 1 : 0;
        r += Math.floor(-0.1d) == -1.0d && Math.floor(2.5d) == 2.0d ? 1 : 0;
        r += Math.ceil(0.1d) == 1.0d && Math.ceil(-2.5d) == -2.0d ? 1 : 0;
        r += Math.round(2.5f) == 3 && Math.round(-2.5f) == -2 && Math.round(-0.5f) == 0 ? 1 : 0;
        return r;
    }

    public static int valueOfUnbox() {
        int r = 0;
        r += Integer.valueOf(9).intValue() + Long.valueOf(9L).longValue()
                + Byte.valueOf((byte) 1).byteValue() + Short.valueOf((short) 1).shortValue() == 20 ? 1 : 0;
        r += Integer.compare(Integer.MIN_VALUE, -1) == -1 && Integer.compare(5, 5) == 0 ? 1 : 0;
        r += Long.compare(Long.MIN_VALUE, -1L) == -1 ? 1 : 0;
        r += Integer.valueOf(-5).compareTo(Integer.valueOf(3)) == -1 ? 1 : 0;
        r += Double.compare(0.0d, -0.0d) == 1 && Double.compare(Double.NaN, Double.NaN) == 0 ? 1 : 0;
        r += Integer.valueOf(5).equals(Integer.valueOf(5)) ? 1 : 0;
        r += !Integer.valueOf(5).equals(Long.valueOf(5L)) ? 1 : 0;
        r += !Integer.valueOf(5).equals(null) ? 1 : 0;
        r += Integer.valueOf(-5).hashCode() == -5 ? 1 : 0;
        r += Long.valueOf(7L).hashCode() == 7 ? 1 : 0;
        r += Boolean.valueOf(true).hashCode() == 1231 ? 1 : 0;
        r += Character.valueOf('x').hashCode() == 120 ? 1 : 0;
        return r;
    }

    public static int arraycopyOverlap() {
        int r = 0;
        int[] dst = new int[5];
        System.arraycopy(new int[] { 1, 2, 3, 4, 5 }, 0, dst, 0, 5);
        r += dst[0] == 1 && dst[4] == 5 ? 1 : 0;
        int[] a = { 1, 2, 3, 4, 5 };
        System.arraycopy(a, 0, a, 2, 3);
        r += a[2] == 1 && a[3] == 2 && a[4] == 3 ? 1 : 0;
        int[] b = { 1, 2, 3, 4, 5 };
        System.arraycopy(b, 2, b, 0, 3);
        r += b[0] == 3 && b[1] == 4 && b[2] == 5 ? 1 : 0;
        return r;
    }

    public static int getPropertyProbe() {
        int r = 0;
        r += "\n".equals(System.getProperty("line.separator")) ? 1 : 0;
        r += System.getProperty("bodyjar.no.such.property") == null ? 1 : 0;
        return r;
    }

    public static double ieeeRem() {
        return Math.IEEEremainder(3.0d, 2.0d);
    }

    public static double hypot() {
        return Math.hypot(3.0d, 4.0d);
    }

    public static double sqrtEdge() {
        return Math.sqrt(2.0d);
    }

    public static int exactArithFaults() {
        int r = 0;
        try {
            Math.addExact(Integer.MAX_VALUE, 1);
        } catch (ArithmeticException e) {
            r += "integer overflow".equals(e.getMessage()) ? 1 : 0;
        }
        try {
            Math.subtractExact(Integer.MAX_VALUE, -1);
        } catch (ArithmeticException e) {
            r += "integer overflow".equals(e.getMessage()) ? 1 : 0;
        }
        try {
            Math.multiplyExact(100000, 100000);
        } catch (ArithmeticException e) {
            r += "integer overflow".equals(e.getMessage()) ? 1 : 0;
        }
        try {
            Math.addExact(Long.MAX_VALUE, 1);
        } catch (ArithmeticException e) {
            r += "long overflow".equals(e.getMessage()) ? 1 : 0;
        }
        try {
            Math.toIntExact((long) Integer.MAX_VALUE + 1L);
        } catch (ArithmeticException e) {
            r += "integer overflow".equals(e.getMessage()) ? 1 : 0;
        }
        return r;
    }

    public static int faultShapes() {
        int r = 0;
        try {
            Integer.parseInt("99999999999");
        } catch (NumberFormatException e) {
            r += 1;
        }
        try {
            Integer.parseInt("abc");
        } catch (NumberFormatException e) {
            r += 1;
        }
        try {
            System.arraycopy(new int[2], 0, new int[2], 0, 3);
        } catch (ArrayIndexOutOfBoundsException e) {
            r += 1;
        }
        return r;
    }
}