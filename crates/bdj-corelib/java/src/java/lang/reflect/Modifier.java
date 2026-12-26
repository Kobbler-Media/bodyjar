package java.lang.reflect;

public class Modifier {
    public static final int PUBLIC = 0x001;
    public static final int PRIVATE = 0x002;
    public static final int PROTECTED = 0x004;
    public static final int STATIC = 0x008;
    public static final int FINAL = 0x010;
    public static final int SYNCHRONIZED = 0x020;
    public static final int VOLATILE = 0x040;
    public static final int TRANSIENT = 0x080;
    public static final int NATIVE = 0x100;
    public static final int INTERFACE = 0x200;
    public static final int ABSTRACT = 0x400;
    public static final int STRICT = 0x800;

    static final int ACCESS = PUBLIC | PRIVATE | PROTECTED;

    /** In the order the language specification recommends. */
    private static final int[] ORDER = {PUBLIC, PROTECTED, PRIVATE, ABSTRACT, STATIC, FINAL, TRANSIENT, VOLATILE,
        SYNCHRONIZED, NATIVE, STRICT, INTERFACE};
    private static final String[] NAMES = {"public", "protected", "private", "abstract", "static", "final",
        "transient", "volatile", "synchronized", "native", "strictfp", "interface"};

    public Modifier() {}

    public static boolean isPublic(int mod) {
        return (mod & PUBLIC) != 0;
    }

    public static boolean isPrivate(int mod) {
        return (mod & PRIVATE) != 0;
    }

    public static boolean isProtected(int mod) {
        return (mod & PROTECTED) != 0;
    }

    public static boolean isStatic(int mod) {
        return (mod & STATIC) != 0;
    }

    public static boolean isFinal(int mod) {
        return (mod & FINAL) != 0;
    }

    public static boolean isSynchronized(int mod) {
        return (mod & SYNCHRONIZED) != 0;
    }

    public static boolean isVolatile(int mod) {
        return (mod & VOLATILE) != 0;
    }

    public static boolean isTransient(int mod) {
        return (mod & TRANSIENT) != 0;
    }

    public static boolean isNative(int mod) {
        return (mod & NATIVE) != 0;
    }

    public static boolean isInterface(int mod) {
        return (mod & INTERFACE) != 0;
    }

    public static boolean isAbstract(int mod) {
        return (mod & ABSTRACT) != 0;
    }

    public static boolean isStrict(int mod) {
        return (mod & STRICT) != 0;
    }

    public static String toString(int mod) {
        StringBuffer out = new StringBuffer();
        for (int i = 0; i < ORDER.length; i++) {
            if ((mod & ORDER[i]) != 0) {
                out.append(out.length() == 0 ? "" : " ").append(NAMES[i]);
            }
        }
        return out.toString();
    }
}
