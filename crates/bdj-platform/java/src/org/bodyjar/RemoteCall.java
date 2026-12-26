package org.bodyjar;

import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.ObjectInputStream;
import java.io.ObjectOutputStream;
import java.io.ObjectStreamClass;
import java.io.Serializable;
import java.lang.reflect.InvocationHandler;
import java.lang.reflect.InvocationTargetException;
import java.lang.reflect.Method;
import java.lang.reflect.Proxy;
import java.rmi.Remote;
import java.rmi.RemoteException;
import java.util.ArrayList;
import java.util.List;

/**
 * Lets an application use a remote object of another one. Each has its own class loader, so an
 * interface both know is two classes. Remote objects cross as such calls, all others as copies.
 */
final class RemoteCall implements InvocationHandler {
    private final Remote target;
    private final ClassLoader caller;

    private RemoteCall(Remote target, ClassLoader caller) {
        this.target = target;
        this.caller = caller;
    }

    /** The object as the running application can use it. */
    static Remote lend(Remote object) {
        return lend(object, ClassLoader.getSystemClassLoader());
    }

    private static Remote lend(Remote object, ClassLoader to) {
        Remote target = object;
        if (Proxy.isProxyClass(object.getClass()) && Proxy.getInvocationHandler(object) instanceof RemoteCall) {
            target = ((RemoteCall) Proxy.getInvocationHandler(object)).target;
        }
        if (knows(to, target.getClass())) {
            return target;
        }
        List shared = new ArrayList();
        for (Class c = target.getClass(); c != null; c = c.getSuperclass()) {
            collect(c.getInterfaces(), to, shared);
        }
        if (shared.isEmpty()) {
            shared.add(Remote.class);
        }
        Class[] interfaces = (Class[]) shared.toArray(new Class[shared.size()]);
        return (Remote) Proxy.newProxyInstance(to, interfaces, new RemoteCall(target, to));
    }

    /** Adds what the loader knows of the remote interfaces, by name. */
    private static void collect(Class[] interfaces, ClassLoader to, List shared) {
        for (int i = 0; i < interfaces.length; i++) {
            if (!Remote.class.isAssignableFrom(interfaces[i])) {
                continue;
            }
            Class own = named(interfaces[i].getName(), to);
            if (own == null || !own.isInterface()) {
                collect(interfaces[i].getInterfaces(), to, shared);
            } else if (!shared.contains(own)) {
                shared.add(own);
            }
        }
    }

    private static Class named(String name, ClassLoader loader) {
        try {
            return Class.forName(name, false, loader);
        } catch (Exception unknown) {
            return null;
        }
    }

    private static boolean knows(ClassLoader loader, Class c) {
        return named(c.getName(), loader) == c;
    }

    /** Whether the application the object comes from is gone. */
    private static native boolean ended(Remote target);

    public Object invoke(Object proxy, Method method, Object[] args) throws Throwable {
        if (method.getDeclaringClass() == Object.class) {
            return ofObject(method.getName(), args);
        }
        if (ended(target)) {
            throw new RemoteException("the application of the remote object has ended");
        }
        ClassLoader home = target.getClass().getClassLoader();
        Method called = counterpart(method, home);
        Object[] sent = new Object[args == null ? 0 : args.length];
        for (int i = 0; i < sent.length; i++) {
            sent[i] = carry(args[i], home);
        }
        try {
            return carry(called.invoke(target, sent), caller);
        } catch (InvocationTargetException e) {
            throw (Throwable) carry(e.getTargetException(), caller);
        }
    }

    /** Two of these are equal if they stand for the same object. */
    private Object ofObject(String name, Object[] args) {
        if (name.equals("hashCode")) {
            return Integer.valueOf(System.identityHashCode(target));
        }
        if (name.equals("toString")) {
            return ended(target) ? target.getClass().getName() : target.toString();
        }
        Object other = args[0];
        return Boolean.valueOf(other != null && Proxy.isProxyClass(other.getClass())
            && Proxy.getInvocationHandler(other) instanceof RemoteCall
            && ((RemoteCall) Proxy.getInvocationHandler(other)).target == target);
    }

    private static Method counterpart(Method method, ClassLoader home) throws RemoteException {
        Class[] types = method.getParameterTypes();
        for (int i = 0; i < types.length; i++) {
            types[i] = types[i].isPrimitive() ? types[i] : named(types[i].getName(), home);
        }
        Class owner = named(method.getDeclaringClass().getName(), home);
        try {
            Method found = owner.getMethod(method.getName(), types);
            found.setAccessible(true);
            return found;
        } catch (Exception e) {
            throw new RemoteException("the remote object has no " + method, e);
        }
    }

    private static Object carry(Object value, ClassLoader to) throws RemoteException {
        if (value == null || value instanceof String || value instanceof Number && knows(null, value.getClass())
                || value instanceof Boolean || value instanceof Character) {
            return value;
        }
        if (value instanceof Remote) {
            return lend((Remote) value, to);
        }
        if (!(value instanceof Serializable)) {
            throw new RemoteException(value.getClass().getName() + " is neither Remote nor Serializable");
        }
        try {
            return copy(value, to);
        } catch (Exception e) {
            throw new RemoteException("cannot copy a " + value.getClass().getName(), e);
        }
    }

    private static Object copy(Object value, final ClassLoader to) throws IOException, ClassNotFoundException {
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        ObjectOutputStream out = new ObjectOutputStream(bytes);
        out.writeObject(value);
        out.close();
        return new ObjectInputStream(new ByteArrayInputStream(bytes.toByteArray())) {
            protected Class resolveClass(ObjectStreamClass type) throws IOException, ClassNotFoundException {
                Class own = named(type.getName(), to);
                return own != null ? own : super.resolveClass(type);
            }
        }.readObject();
    }
}
