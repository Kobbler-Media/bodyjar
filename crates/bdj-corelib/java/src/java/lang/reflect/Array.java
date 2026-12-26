package java.lang.reflect;

public final class Array {
    private Array() {}

    public static native Object newInstance(Class componentType, int length);

    public static Object newInstance(Class componentType, int[] dimensions) {
        if (dimensions.length == 0) {
            throw new IllegalArgumentException("Empty dimensions array");
        }
        for (int i = 0; i < dimensions.length; i++) {
            if (dimensions[i] < 0) {
                throw new NegativeArraySizeException(String.valueOf(dimensions[i]));
            }
        }
        return nested(componentType, dimensions, 0);
    }

    private static Object nested(Class componentType, int[] dimensions, int at) {
        Class element = componentType;
        for (int i = at + 1; i < dimensions.length; i++) {
            element = newInstance(element, 0).getClass();
        }
        Object array = newInstance(element, dimensions[at]);
        if (at + 1 < dimensions.length) {
            for (int i = 0; i < dimensions[at]; i++) {
                ((Object[]) array)[i] = nested(componentType, dimensions, at + 1);
            }
        }
        return array;
    }

    public static native int getLength(Object array);

    public static native Object get(Object array, int index);

    public static native void set(Object array, int index, Object value);

    public static native boolean getBoolean(Object array, int index);

    public static native void setBoolean(Object array, int index, boolean value);

    public static native byte getByte(Object array, int index);

    public static native void setByte(Object array, int index, byte value);

    public static native char getChar(Object array, int index);

    public static native void setChar(Object array, int index, char value);

    public static native short getShort(Object array, int index);

    public static native void setShort(Object array, int index, short value);

    public static native int getInt(Object array, int index);

    public static native void setInt(Object array, int index, int value);

    public static native long getLong(Object array, int index);

    public static native void setLong(Object array, int index, long value);

    public static native float getFloat(Object array, int index);

    public static native void setFloat(Object array, int index, float value);

    public static native double getDouble(Object array, int index);

    public static native void setDouble(Object array, int index, double value);
}
