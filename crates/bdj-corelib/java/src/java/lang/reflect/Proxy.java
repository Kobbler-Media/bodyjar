package java.lang.reflect;

import java.io.Serializable;
import java.lang.ref.WeakReference;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;

public class Proxy implements Serializable {
    private static final long serialVersionUID = -2222568056686623797L;

    private static final String NAME = "$Proxy";
    /** References to the classes made so far, weak so that an application's can go with it. */
    private static final List MADE = new ArrayList();
    private static int count;

    protected InvocationHandler h;

    protected Proxy(InvocationHandler h) {
        this.h = h;
    }

    /** The loader is not consulted: the class is defined where its interfaces are. */
    public static Class getProxyClass(ClassLoader loader, Class[] interfaces) {
        List wanted = new ArrayList();
        for (int i = 0; i < interfaces.length; i++) {
            if (!interfaces[i].isInterface()) {
                throw new IllegalArgumentException(interfaces[i].getName() + " is not an interface");
            }
            if (wanted.contains(interfaces[i])) {
                throw new IllegalArgumentException("repeated interface: " + interfaces[i].getName());
            }
            wanted.add(interfaces[i]);
        }
        synchronized (MADE) {
            for (int i = MADE.size() - 1; i >= 0; i--) {
                Class made = (Class) ((WeakReference) MADE.get(i)).get();
                if (made == null) {
                    MADE.remove(i);
                } else if (Arrays.asList(made.getInterfaces()).equals(wanted)) {
                    return made;
                }
            }
            Class proxy = define(NAME + count++, Signature.copy(interfaces), methods(interfaces));
            MADE.add(new WeakReference(proxy));
            return proxy;
        }
    }

    /** Object's own three first, then every interface's, one of each signature. */
    private static Method[] methods(Class[] interfaces) {
        List found = new ArrayList();
        found.add(Object.class.getMethod("hashCode", null));
        found.add(Object.class.getMethod("equals", new Class[] {Object.class}));
        found.add(Object.class.getMethod("toString", null));
        for (int i = 0; i < interfaces.length; i++) {
            Method[] declared = interfaces[i].getMethods();
            for (int j = 0; j < declared.length; j++) {
                if (!repeats(found, declared[j])) {
                    found.add(declared[j]);
                }
            }
        }
        return (Method[]) found.toArray(new Method[found.size()]);
    }

    private static boolean repeats(List found, Method m) {
        for (int i = 0; i < found.size(); i++) {
            Method other = (Method) found.get(i);
            if (other.getName().equals(m.getName())
                    && other.getReturnType() == m.getReturnType()
                    && Arrays.equals(other.getParameterTypes(), m.getParameterTypes())) {
                return true;
            }
        }
        return false;
    }

    /** A class whose every method hands its arguments, boxed, to {@link #call}. */
    private static native Class define(String name, Class[] interfaces, Method[] methods);

    static Object call(Proxy proxy, Method method, Object[] args) throws Throwable {
        try {
            return proxy.h.invoke(proxy, method, args);
        } catch (RuntimeException e) {
            throw e;
        } catch (Error e) {
            throw e;
        } catch (Throwable t) {
            Class[] declared = method.getExceptionTypes();
            for (int i = 0; i < declared.length; i++) {
                if (declared[i].isInstance(t)) {
                    throw t;
                }
            }
            throw new UndeclaredThrowableException(t);
        }
    }

    public static boolean isProxyClass(Class cl) {
        return cl.getSuperclass() == Proxy.class && cl.getName().startsWith(NAME);
    }

    public static Object newProxyInstance(ClassLoader loader, Class[] interfaces, InvocationHandler h) {
        if (h == null) {
            throw new NullPointerException();
        }
        try {
            Constructor c = getProxyClass(loader, interfaces).getConstructor(new Class[] {InvocationHandler.class});
            return c.newInstance(new Object[] {h});
        } catch (InstantiationException e) {
            throw new InternalError(e.toString());
        } catch (IllegalAccessException e) {
            throw new InternalError(e.toString());
        } catch (InvocationTargetException e) {
            throw new InternalError(e.toString());
        }
    }

    public static InvocationHandler getInvocationHandler(Object proxy) {
        if (!(proxy instanceof Proxy)) {
            throw new IllegalArgumentException("not a proxy instance");
        }
        return ((Proxy) proxy).h;
    }
}
