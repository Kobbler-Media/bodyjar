package java.lang.reflect;

/** Built by {@code Class.getField}; {@code descriptor} is the member's JVM descriptor. */
public final class Field extends AccessibleObject implements Member {
    private static final int SHOWN =
            Modifier.ACCESS | Modifier.STATIC | Modifier.FINAL | Modifier.TRANSIENT | Modifier.VOLATILE;

    private Class clazz;
    private String name;
    private String descriptor;
    private int modifiers;
    private Class type;

    private Field() {}

    public Class getDeclaringClass() {
        return clazz;
    }

    public String getName() {
        return name;
    }

    public int getModifiers() {
        return modifiers;
    }

    public Class getType() {
        return type;
    }

    public native Object get(Object receiver) throws IllegalAccessException;

    public native void set(Object receiver, Object value) throws IllegalAccessException;

    public native boolean getBoolean(Object receiver) throws IllegalAccessException;

    public native void setBoolean(Object receiver, boolean value) throws IllegalAccessException;

    public native byte getByte(Object receiver) throws IllegalAccessException;

    public native void setByte(Object receiver, byte value) throws IllegalAccessException;

    public native char getChar(Object receiver) throws IllegalAccessException;

    public native void setChar(Object receiver, char value) throws IllegalAccessException;

    public native short getShort(Object receiver) throws IllegalAccessException;

    public native void setShort(Object receiver, short value) throws IllegalAccessException;

    public native int getInt(Object receiver) throws IllegalAccessException;

    public native void setInt(Object receiver, int value) throws IllegalAccessException;

    public native long getLong(Object receiver) throws IllegalAccessException;

    public native void setLong(Object receiver, long value) throws IllegalAccessException;

    public native float getFloat(Object receiver) throws IllegalAccessException;

    public native void setFloat(Object receiver, float value) throws IllegalAccessException;

    public native double getDouble(Object receiver) throws IllegalAccessException;

    public native void setDouble(Object receiver, double value) throws IllegalAccessException;

    public boolean equals(Object o) {
        return o instanceof Field && clazz == ((Field) o).clazz && name.equals(((Field) o).name);
    }

    public int hashCode() {
        return clazz.getName().hashCode() ^ name.hashCode();
    }

    public String toString() {
        return Signature.modifiers(modifiers & SHOWN) + Signature.typeName(type) + " " + clazz.getName() + "." + name;
    }
}
