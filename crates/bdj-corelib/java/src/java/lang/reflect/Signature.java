package java.lang.reflect;

import java.util.Arrays;

/** Text and copying shared by the members' own classes. */
final class Signature {
    private Signature() {}

    static Class[] copy(Class[] types) {
        return (Class[]) Arrays.copyOf(types, types.length);
    }

    static String typeName(Class type) {
        return type.isArray() ? typeName(type.getComponentType()) + "[]" : type.getName();
    }

    static StringBuffer modifiers(int flags) {
        StringBuffer out = new StringBuffer(Modifier.toString(flags));
        return out.length() == 0 ? out : out.append(' ');
    }

    static String finish(StringBuffer out, Class[] parameters, Class[] thrown) {
        out.append('(');
        list(out, parameters);
        out.append(')');
        if (thrown.length > 0) {
            list(out.append(" throws "), thrown);
        }
        return out.toString();
    }

    private static void list(StringBuffer out, Class[] types) {
        for (int i = 0; i < types.length; i++) {
            out.append(i == 0 ? "" : ",").append(typeName(types[i]));
        }
    }
}
