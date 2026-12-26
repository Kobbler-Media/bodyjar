package java.lang.reflect;

/** Built by {@code Class.getConstructor}; {@code descriptor} is the member's JVM descriptor. */
public final class Constructor extends AccessibleObject implements Member {
    private Class clazz;
    private String name;
    private String descriptor;
    private int modifiers;
    private Class[] parameterTypes;
    private Class[] exceptionTypes;

    private Constructor() {}

    public Class getDeclaringClass() {
        return clazz;
    }

    public String getName() {
        return clazz.getName();
    }

    public int getModifiers() {
        return modifiers & Modifier.ACCESS;
    }

    public Class[] getParameterTypes() {
        return Signature.copy(parameterTypes);
    }

    public Class[] getExceptionTypes() {
        return Signature.copy(exceptionTypes);
    }

    public native Object newInstance(Object[] args)
            throws InstantiationException, IllegalAccessException, InvocationTargetException;

    public boolean equals(Object o) {
        return o instanceof Constructor
                && clazz == ((Constructor) o).clazz
                && descriptor.equals(((Constructor) o).descriptor);
    }

    public int hashCode() {
        return clazz.getName().hashCode();
    }

    public String toString() {
        StringBuffer out = Signature.modifiers(getModifiers()).append(clazz.getName());
        return Signature.finish(out, parameterTypes, exceptionTypes);
    }
}
