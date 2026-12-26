package java.lang.reflect;

/** Built by {@code Class.getMethod}; {@code descriptor} is the member's JVM descriptor. */
public final class Method extends AccessibleObject implements Member {
    private static final int SHOWN = Modifier.ACCESS | Modifier.ABSTRACT | Modifier.STATIC | Modifier.FINAL
            | Modifier.SYNCHRONIZED | Modifier.NATIVE | Modifier.STRICT;
    private static final int BRIDGE_OR_VARARGS = 0xc0;

    private Class clazz;
    private String name;
    private String descriptor;
    private int modifiers;
    private Class returnType;
    private Class[] parameterTypes;
    private Class[] exceptionTypes;

    private Method() {}

    public Class getDeclaringClass() {
        return clazz;
    }

    public String getName() {
        return name;
    }

    public boolean isBridge() {
        return (getModifiers() & 0x40) != 0;
    }

    public Object getDefaultValue() {
        return null;
    }

    public int getModifiers() {
        return modifiers & ~BRIDGE_OR_VARARGS;
    }

    public Class getReturnType() {
        return returnType;
    }

    public Class[] getParameterTypes() {
        return Signature.copy(parameterTypes);
    }

    public Class[] getExceptionTypes() {
        return Signature.copy(exceptionTypes);
    }

    public native Object invoke(Object receiver, Object[] args)
            throws IllegalAccessException, InvocationTargetException;

    public boolean equals(Object o) {
        if (!(o instanceof Method)) {
            return false;
        }
        Method m = (Method) o;
        return clazz == m.clazz && name.equals(m.name) && descriptor.equals(m.descriptor);
    }

    public int hashCode() {
        return clazz.getName().hashCode() ^ name.hashCode();
    }

    public String toString() {
        StringBuffer out = Signature.modifiers(getModifiers() & SHOWN);
        out.append(Signature.typeName(returnType)).append(' ').append(clazz.getName()).append('.').append(name);
        return Signature.finish(out, parameterTypes, exceptionTypes);
    }
}
