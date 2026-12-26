package exec;

// Throwable, Class objects, exception messages and String.valueOf(Object).
public class Throwy {

    public static int hierarchy() {
        int r = 0;
        try {
            throw new ArithmeticException("x");
        } catch (RuntimeException e) {
            r += 1;
        }
        try {
            throw new ArithmeticException("x");
        } catch (Exception e) {
            r += 2;
        }
        try {
            throw new Error("e");
        } catch (Exception e) {
            r += 4;
        } catch (Throwable t) {
            r += 8;
        }
        try {
            throw new IndexOutOfBoundsException();
        } catch (ArrayIndexOutOfBoundsException e) {
            r += 16;
        } catch (RuntimeException e) {
            r += 32;
        }
        try {
            throw new NumberFormatException("n");
        } catch (IllegalArgumentException e) {
            r += 64;
        }
        try {
            throw new java.io.IOException("io");
        } catch (Exception e) {
            r += 128;
        }
        return r;
    }

    public static int messageShape() {
        RuntimeException e = new RuntimeException("boom");
        return e.getMessage().length()
            + e.toString().length()
            + (new RuntimeException().getMessage() == null ? 10 : 0)
            + (new IllegalStateException("x").getCause() == null ? 100 : 0)
            + (new ArithmeticException("/ by zero").getMessage().equals("/ by zero") ? 1000 : 0);
    }

    public static int materializedArray() {
        try {
            int[] a = new int[2];
            return a[7];
        } catch (ArrayIndexOutOfBoundsException e) {
            return e.getMessage().length()
                + (e.getClass() == ArrayIndexOutOfBoundsException.class ? 1000 : 0);
        }
    }

    public static int materializedSubstring() {
        try {
            return "ab".substring(3).length();
        } catch (StringIndexOutOfBoundsException e) {
            return e.getMessage().length();
        }
    }

    public static int materializedCtor() {
        try {
            return new String(new char[] { 'a', 'b' }, 1, 5).length();
        } catch (StringIndexOutOfBoundsException e) {
            return e.getMessage().length();
        }
    }

    public static int materializedArith() {
        try {
            int z = 0;
            return 1 / z;
        } catch (ArithmeticException e) {
            return e.getMessage().length()
                + (e.toString().equals("java.lang.ArithmeticException: / by zero") ? 100 : 0);
        }
    }

    public static int classIdentity() {
        return (String.class == String.class ? 1 : 0)
            + ("x".getClass() == String.class ? 2 : 0)
            + (new int[0].getClass() == int[].class ? 4 : 0)
            + (new String[0].getClass() == String[].class ? 8 : 0)
            + (Object.class == Object.class ? 16 : 0)
            + (String.class.getClass() == Class.class ? 32 : 0);
    }

    public static int className() {
        return (String.class.getName().equals("java.lang.String") ? 1 : 0)
            + (int[].class.getName().equals("[I") ? 2 : 0)
            + (String[].class.getName().equals("[Ljava.lang.String;") ? 4 : 0)
            + (Nest.class.getName().equals("exec.Throwy$Nest") ? 8 : 0)
            + (Object.class.getName().equals("java.lang.Object") ? 16 : 0);
    }

    static class Nest {}

    public static int classFlags() {
        return (int[].class.isArray() ? 1 : 0)
            + (String.class.isArray() ? 2 : 0)
            + (Throwy.class.isInterface() ? 4 : 0)
            + (String.class.isInterface() ? 8 : 0)
            + (new int[0].getClass().isPrimitive() ? 16 : 0)
            + (String.class.isPrimitive() ? 32 : 0)
            + (String.class.getSuperclass() == Object.class ? 64 : 0)
            + (int[].class.getSuperclass() == Object.class ? 128 : 0);
    }

    public static int forNameShape() {
        try {
            return (Class.forName("[I") == int[].class ? 1 : 0)
                + (Class.forName("java.lang.String") == String.class ? 2 : 0)
                + (Class.forName("exec.Throwy$Nest") == Nest.class ? 4 : 0);
        } catch (ClassNotFoundException e) {
            return -1;
        }
    }

    public static int valueOfShape() {
        return String.valueOf((Object) null).length()
            + String.valueOf((Object) "ab").length()
            + String.valueOf((Object) new StringBuilder("xyz")).length();
    }

    public static int caseMapped() {
        int r = 0;
        if ("\u00E0\u00E9\u00EE\u00F5\u00FC".toUpperCase().equals("\u00C0\u00C9\u00CE\u00D5\u00DC")) r += 1;
        if ("\u00C0\u00C9\u00CE\u00D5\u00DC".toLowerCase().equals("\u00E0\u00E9\u00EE\u00F5\u00FC")) r += 2;
        if ("\u0101\u0103\u0105\u0107\u0109\u0117\u010F".toUpperCase().equals("\u0100\u0102\u0104\u0106\u0108\u0116\u010E")) r += 4;
        if ("\u0410\u0411\u0413\u0414".toLowerCase().equals("\u0430\u0431\u0433\u0434")) r += 8;
        if ("\u0430\u0431\u0433\u0434".toUpperCase().equals("\u0410\u0411\u0413\u0414")) r += 16;
        if ("\u03B1\u03B2\u03B3".toUpperCase().equals("\u0391\u0392\u0393")) r += 32;
        if ("\u0391\u0392\u0393".toLowerCase().equals("\u03B1\u03B2\u03B3")) r += 64;
        return r;
    }

    public static int causeShape() {
        Exception cause = new Exception("c");
        RuntimeException wrapped = new RuntimeException(cause);
        return (wrapped.getMessage().equals(cause.toString()) ? 1 : 0)
            + (wrapped.getCause() == cause ? 2 : 0)
            + (new RuntimeException().getCause() == null ? 4 : 0)
            + (new RuntimeException((Throwable) null).getMessage() == null ? 8 : 0);
    }

    public static int initCauseRules() {
        int r = 0;
        RuntimeException e = new RuntimeException();
        try {
            e.initCause(new Exception("c"));
            r += e.getCause() != null ? 1 : 0;
            try {
                e.initCause(new Exception("c2"));
            } catch (IllegalStateException ise) {
                r += ise.getMessage().equals("Can't overwrite cause with java.lang.Exception: c2") ? 2 : 0;
            }
        } catch (Throwable t) {
            return -1;
        }
        RuntimeException e2 = new RuntimeException();
        try {
            e2.initCause(e2);
        } catch (IllegalArgumentException iae) {
            r += iae.getMessage().equals("Self-causation not permitted") ? 4 : 0;
        }
        RuntimeException e3 = new RuntimeException();
        try {
            e3.initCause(null);
            r += e3.getCause() == null ? 8 : 0;
        } catch (Throwable t) {
            return -2;
        }
        return r;
    }
}