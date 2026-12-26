package java.lang;

import java.io.ClassResource;
import java.io.InputStream;
import java.lang.reflect.Modifier;
import java.net.URL;
import java.security.CodeSource;
import java.security.Permissions;
import java.security.ProtectionDomain;
import java.util.ArrayList;

/** The Class members that need no native support; the class delegates to these. */
final class ClassExt {
    private ClassExt() {}

    static native Class primitive(String name);

    private static String resourcePath(Class self, String name) {
        if (name.startsWith("/")) {
            return name.substring(1);
        }
        String cls = self.getName();
        return cls.substring(0, cls.lastIndexOf('.') + 1).replace('.', '/') + name;
    }

    static InputStream getResourceAsStream(Class self, String name) {
        ClassLoader loader = ClassLoader.of(self);
        String path = resourcePath(self, name);
        return loader == null ? ClassResource.open(path) : loader.getResourceAsStream(path);
    }

    static URL getResource(Class self, String name) {
        ClassLoader loader = ClassLoader.of(self);
        String path = resourcePath(self, name);
        return loader == null ? ClassResource.locate(path) : loader.getResource(path);
    }

    static ClassLoader getClassLoader(Class self) {
        return ClassLoader.of(self);
    }

    static ProtectionDomain getProtectionDomain(Class self) {
        ProtectionDomain own = ClassLoader.domainOf(self);
        if (own != null) {
            return own;
        }
        ClassLoader loader = ClassLoader.of(self);
        CodeSource source = loader == null ? null : new CodeSource(ClassResource.archive(), null);
        return new ProtectionDomain(source, new Permissions(), loader, null);
    }

    static Package getPackage(Class self) {
        return Package.of(self);
    }

    static native void initialize(Class c);

    static Class forName(String name, boolean initialize, ClassLoader loader) throws ClassNotFoundException {
        Class c = loader == null || name.startsWith("[") ? ClassLoader.lookup(loader, name) : loader.loadClass(name);
        if (c == null) {
            throw new ClassNotFoundException(name);
        }
        if (initialize) {
            initialize(c);
        }
        return c;
    }

    static Class[] getClasses(Class self) {
        ArrayList out = new ArrayList();
        for (Class c = self; c != null; c = c.getSuperclass()) {
            Class[] members = c.getDeclaredClasses();
            for (int i = 0; i < members.length; i++) {
                if (Modifier.isPublic(members[i].getModifiers())) {
                    out.add(members[i]);
                }
            }
        }
        return (Class[]) out.toArray(new Class[out.size()]);
    }

    /** Whether the name is that of a class inside another, after the last '$' of which its own begins. */
    private static int ownName(String name) {
        return name.lastIndexOf('$') + 1;
    }

    private static int digits(String name, int from) {
        int i = from;
        while (i < name.length() && Character.isDigit(name.charAt(i))) {
            i++;
        }
        return i - from;
    }

    static String getSimpleName(Class self) {
        if (self.isArray()) {
            return self.getComponentType().getSimpleName() + "[]";
        }
        String name = self.getName();
        Class outer = self.getDeclaringClass();
        if (outer != null) {
            return name.substring(outer.getName().length() + 1);
        }
        int own = ownName(name);
        int number = own == 0 ? 0 : digits(name, own);
        return name.substring(number > 0 ? own + number : name.lastIndexOf('.') + 1);
    }

    static String getCanonicalName(Class self) {
        if (self.isArray()) {
            String of = self.getComponentType().getCanonicalName();
            return of == null ? null : of + "[]";
        }
        if (isLocalClass(self) || isAnonymousClass(self)) {
            return null;
        }
        Class outer = self.getDeclaringClass();
        if (outer == null) {
            return self.getName();
        }
        String prefix = outer.getCanonicalName();
        return prefix == null ? null : prefix + "." + getSimpleName(self);
    }

    static boolean isAnonymousClass(Class self) {
        return !self.isArray() && getSimpleName(self).length() == 0;
    }

    static boolean isLocalClass(Class self) {
        String name = self.getName();
        int own = ownName(name);
        return !self.isArray() && own > 0 && self.getDeclaringClass() == null && digits(name, own) > 0
                && !isAnonymousClass(self);
    }

    static boolean isMemberClass(Class self) {
        return !self.isArray() && self.getDeclaringClass() != null;
    }

    static Object cast(Class self, Object o) {
        if (o != null && !self.isInstance(o)) {
            throw new ClassCastException("Cannot cast " + o.getClass().getName() + " to " + self.getName());
        }
        return o;
    }

    static Class asSubclass(Class self, Class of) {
        if (!of.isAssignableFrom(self)) {
            throw new ClassCastException(self.toString());
        }
        return self;
    }

    static Object[] getSigners(Class self) {
        return null;
    }

    static boolean desiredAssertionStatus(Class self) {
        return false;
    }
}
