package java.io;

import java.lang.reflect.Constructor;
import java.lang.reflect.Field;
import java.lang.reflect.Method;
import java.lang.reflect.Modifier;
import java.security.MessageDigest;
import java.security.NoSuchAlgorithmException;
import java.util.Arrays;

/** The serialVersionUID of a class that declares none: a digest of what it declares. */
final class DefaultSuid {
    private static final int CLASS = Modifier.PUBLIC | Modifier.FINAL | Modifier.INTERFACE | Modifier.ABSTRACT;
    private static final int ACCESS = Modifier.PUBLIC | Modifier.PRIVATE | Modifier.PROTECTED;
    private static final int FIELD =
            ACCESS | Modifier.STATIC | Modifier.FINAL | Modifier.VOLATILE | Modifier.TRANSIENT;
    private static final int METHOD = ACCESS | Modifier.STATIC | Modifier.FINAL | Modifier.SYNCHRONIZED
            | Modifier.NATIVE | Modifier.ABSTRACT | Modifier.STRICT;

    private DefaultSuid() {}

    private static native boolean hasStaticInitializer(Class type);

    /** One declared member; they are digested in the order of their names, then their signatures. */
    private static class Entry implements Comparable {
        final String name;
        final String signature;
        final int modifiers;

        Entry(String name, String signature, int modifiers) {
            this.name = name;
            this.signature = signature;
            this.modifiers = modifiers;
        }

        public int compareTo(Object o) {
            Entry other = (Entry) o;
            int c = name.compareTo(other.name);
            return c != 0 ? c : signature.compareTo(other.signature);
        }

        void write(DataOutputStream out) throws IOException {
            out.writeUTF(name);
            out.writeInt(modifiers);
            out.writeUTF(signature);
        }
    }

    private static String signature(Class[] parameters, String returns) {
        StringBuffer out = new StringBuffer("(");
        for (int i = 0; i < parameters.length; i++) {
            out.append(ObjectStreamField.signatureOf(parameters[i]));
        }
        return out.append(')').append(returns).toString().replace('/', '.');
    }

    private static void write(DataOutputStream out, Entry[] entries) throws IOException {
        Arrays.sort(entries);
        for (int i = 0; i < entries.length; i++) {
            Entry e = entries[i];
            boolean field = e.signature.charAt(0) != '(';
            int hidden = Modifier.STATIC | Modifier.TRANSIENT;
            if (!Modifier.isPrivate(e.modifiers) || field && (e.modifiers & hidden) == 0) {
                e.write(out);
            }
        }
    }

    static long of(Class type) {
        try {
            ByteArrayOutputStream bytes = new ByteArrayOutputStream();
            describe(type, new DataOutputStream(bytes));
            byte[] digest = MessageDigest.getInstance("SHA").digest(bytes.toByteArray());
            long suid = 0;
            for (int i = 7; i >= 0; i--) {
                suid = suid << 8 | digest[i] & 0xff;
            }
            return suid;
        } catch (IOException e) {
            throw new InternalError(e.toString());
        } catch (NoSuchAlgorithmException e) {
            throw new SecurityException(e.getMessage());
        }
    }

    private static void describe(Class type, DataOutputStream out) throws IOException {
        Method[] methods = type.getDeclaredMethods();
        int modifiers = type.getModifiers() & CLASS;
        if (type.isInterface()) {
            modifiers = methods.length > 0 ? modifiers | Modifier.ABSTRACT : modifiers & ~Modifier.ABSTRACT;
        }
        out.writeUTF(type.getName());
        out.writeInt(modifiers);
        if (!type.isArray()) {
            Class[] interfaces = type.getInterfaces();
            String[] names = new String[interfaces.length];
            for (int i = 0; i < names.length; i++) {
                names[i] = interfaces[i].getName();
            }
            Arrays.sort(names);
            for (int i = 0; i < names.length; i++) {
                out.writeUTF(names[i]);
            }
        }
        Field[] fields = type.getDeclaredFields();
        Entry[] entries = new Entry[fields.length];
        for (int i = 0; i < fields.length; i++) {
            Field f = fields[i];
            String signature = ObjectStreamField.signatureOf(f.getType());
            entries[i] = new Entry(f.getName(), signature, f.getModifiers() & FIELD);
        }
        write(out, entries);
        if (hasStaticInitializer(type)) {
            new Entry("<clinit>", "()V", Modifier.STATIC).write(out);
        }
        Constructor[] constructors = type.getDeclaredConstructors();
        entries = new Entry[constructors.length];
        for (int i = 0; i < constructors.length; i++) {
            Constructor c = constructors[i];
            entries[i] = new Entry("<init>", signature(c.getParameterTypes(), "V"), c.getModifiers() & METHOD);
        }
        write(out, entries);
        entries = new Entry[methods.length];
        for (int i = 0; i < methods.length; i++) {
            Method m = methods[i];
            String signature = signature(m.getParameterTypes(), ObjectStreamField.signatureOf(m.getReturnType()));
            entries[i] = new Entry(m.getName(), signature, m.getModifiers() & METHOD);
        }
        write(out, entries);
    }
}
