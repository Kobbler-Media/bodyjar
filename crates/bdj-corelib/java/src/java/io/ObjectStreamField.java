package java.io;

import java.lang.reflect.Field;

public class ObjectStreamField implements Comparable {
    private final String name;
    private final String signature;
    private final Class type;
    private final boolean unshared;
    private int offset;
    /** The declared field this names in the local class, if there is one. */
    Field member;

    public ObjectStreamField(String name, Class type) {
        this(name, type, false);
    }

    public ObjectStreamField(String name, Class type, boolean unshared) {
        this(name, signatureOf(type), type, unshared);
        if (name == null) {
            throw new NullPointerException();
        }
    }

    ObjectStreamField(String name, String signature, Class type, boolean unshared) {
        this.name = name;
        this.signature = signature.intern();
        this.type = type;
        this.unshared = unshared;
    }

    static String signatureOf(Class c) {
        if (c.isArray()) {
            return c.getName().replace('.', '/');
        }
        if (!c.isPrimitive()) {
            return "L" + c.getName().replace('.', '/') + ";";
        }
        return c == Boolean.TYPE ? "Z" : c == Long.TYPE ? "J" : c.getName().substring(0, 1).toUpperCase();
    }

    /** The type a stream's type code stands for; every object type is just Object. */
    static Class typeOf(char code) {
        switch (code) {
            case 'Z':
                return Boolean.TYPE;
            case 'B':
                return Byte.TYPE;
            case 'C':
                return Character.TYPE;
            case 'S':
                return Short.TYPE;
            case 'I':
                return Integer.TYPE;
            case 'J':
                return Long.TYPE;
            case 'F':
                return Float.TYPE;
            case 'D':
                return Double.TYPE;
            default:
                return Object.class;
        }
    }

    public String getName() {
        return name;
    }

    public Class getType() {
        return type;
    }

    public char getTypeCode() {
        return signature.charAt(0);
    }

    public String getTypeString() {
        return isPrimitive() ? null : signature;
    }

    String signature() {
        return signature;
    }

    public int getOffset() {
        return offset;
    }

    protected void setOffset(int offset) {
        this.offset = offset;
    }

    public boolean isPrimitive() {
        return signature.length() == 1;
    }

    public boolean isUnshared() {
        return unshared;
    }

    public int compareTo(Object obj) {
        ObjectStreamField other = (ObjectStreamField) obj;
        if (isPrimitive() != other.isPrimitive()) {
            return isPrimitive() ? -1 : 1;
        }
        return name.compareTo(other.name);
    }

    public String toString() {
        return signature + ' ' + name;
    }
}
