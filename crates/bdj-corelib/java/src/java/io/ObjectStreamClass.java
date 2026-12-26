package java.io;

import java.lang.reflect.Constructor;
import java.lang.reflect.Field;
import java.lang.reflect.InvocationTargetException;
import java.lang.reflect.Method;
import java.lang.reflect.Modifier;
import java.lang.reflect.Proxy;
import java.util.ArrayList;
import java.util.Arrays;

/** Describes a class as it is here, or as the stream being read says its writer had it. */
public class ObjectStreamClass implements Serializable {
    private static final long serialVersionUID = -6120832682080437368L;

    public static final ObjectStreamField[] NO_FIELDS = {};

    private static final Class[] NO_TYPES = {};
    private static final int HOOK = Modifier.PRIVATE | Modifier.STATIC;

    private String name;
    private Class type;
    private long suid;
    private boolean suidKnown;
    int flags;
    private ObjectStreamField[] fields = NO_FIELDS;
    ObjectStreamClass parent;

    /** The class as it is here, or null; only that one's hooks are known. */
    ObjectStreamClass local;
    SerialForm form;
    Method writer;
    Method reader;
    Method noData;
    private Method replacer;
    private Method resolver;

    /** Filled in by {@link #read} and {@link #bind}. */
    ObjectStreamClass() {}

    private ObjectStreamClass(Class type) {
        this.type = type;
        local = this;
        name = type.getName();
        if (!Serializable.class.isAssignableFrom(type)) {
            return;
        }
        Class above = type.getSuperclass();
        parent = above == null ? null : lookup(above);
        if (type.isArray() || Proxy.isProxyClass(type)) {
            flags = ObjectStreamConstants.SC_SERIALIZABLE;
            return;
        }
        replacer = inherited("writeReplace");
        resolver = inherited("readResolve");
        if (Externalizable.class.isAssignableFrom(type)) {
            flags = ObjectStreamConstants.SC_EXTERNALIZABLE | ObjectStreamConstants.SC_BLOCK_DATA;
            return;
        }
        flags = ObjectStreamConstants.SC_SERIALIZABLE;
        form = SerialForm.of(name);
        if (form == null) {
            writer = hook("writeObject", new Class[] {ObjectOutputStream.class});
            reader = hook("readObject", new Class[] {ObjectInputStream.class});
            noData = hook("readObjectNoData", NO_TYPES);
        }
        if (form == null ? writer != null : form.custom()) {
            flags |= ObjectStreamConstants.SC_WRITE_METHOD;
        }
        fields = form != null && form.custom() ? form.fields() : declaredFields();
        Arrays.sort(fields);
    }

    /** Null if the class is not serialisable. */
    public static ObjectStreamClass lookup(Class cl) {
        return Serializable.class.isAssignableFrom(cl) ? new ObjectStreamClass(cl) : null;
    }

    public static ObjectStreamClass lookupAny(Class cl) {
        return new ObjectStreamClass(cl);
    }

    private Method hook(String method, Class[] parameters) {
        Method m = declared(type, method, parameters);
        return m != null && (m.getModifiers() & HOOK) == Modifier.PRIVATE && m.getReturnType() == Void.TYPE ? m : null;
    }

    private static Method declared(Class c, String method, Class[] parameters) {
        Method[] all = c.getDeclaredMethods();
        for (int i = 0; i < all.length; i++) {
            if (all[i].getName().equals(method) && Arrays.equals(all[i].getParameterTypes(), parameters)) {
                return all[i];
            }
        }
        return null;
    }

    private static Field declared(Class c, String field, Class type) {
        Field[] all = c.getDeclaredFields();
        for (int i = 0; i < all.length; i++) {
            int constant = Modifier.STATIC | Modifier.FINAL;
            if (all[i].getName().equals(field) && all[i].getType() == type
                    && (all[i].getModifiers() & constant) == constant) {
                return all[i];
            }
        }
        return null;
    }

    private Method inherited(String method) {
        for (Class c = type; c != null && Serializable.class.isAssignableFrom(c); c = c.getSuperclass()) {
            Method m = declared(c, method, NO_TYPES);
            if (m != null) {
                boolean hidden = c != type && Modifier.isPrivate(m.getModifiers());
                return hidden || Modifier.isStatic(m.getModifiers()) || m.getReturnType() != Object.class ? null : m;
            }
        }
        return null;
    }

    private ObjectStreamField[] declaredFields() {
        ObjectStreamField[] listed = null;
        Field constant = declared(type, "serialPersistentFields", ObjectStreamField[].class);
        if (constant != null && Modifier.isPrivate(constant.getModifiers())) {
            try {
                listed = (ObjectStreamField[]) constant.get(null);
            } catch (IllegalAccessException e) {
                throw new InternalError(e.toString());
            }
        }
        Field[] all = type.getDeclaredFields();
        ArrayList out = new ArrayList();
        for (int i = 0; i < all.length; i++) {
            Field f = all[i];
            ObjectStreamField s = null;
            if (listed == null) {
                if ((f.getModifiers() & (Modifier.STATIC | Modifier.TRANSIENT)) == 0) {
                    s = new ObjectStreamField(f.getName(), f.getType());
                    out.add(s);
                }
            } else if (!Modifier.isStatic(f.getModifiers())) {
                s = find(listed, f.getName(), ObjectStreamField.signatureOf(f.getType()));
            }
            if (s != null) {
                s.member = f;
            }
        }
        return listed != null
                ? copy(listed)
                : (ObjectStreamField[]) out.toArray(new ObjectStreamField[out.size()]);
    }

    private static ObjectStreamField[] copy(ObjectStreamField[] f) {
        return (ObjectStreamField[]) Arrays.copyOf(f, f.length);
    }

    private static ObjectStreamField find(ObjectStreamField[] in, String name, String signature) {
        for (int i = 0; i < in.length; i++) {
            if (in[i].getName().equals(name) && (signature == null || in[i].signature().equals(signature))) {
                return in[i];
            }
        }
        return null;
    }

    /** The class descriptor as {@code writeClassDescriptor} left it. */
    void read(ObjectInputStream in) throws IOException, ClassNotFoundException {
        name = in.readUTF();
        suid = in.readLong();
        suidKnown = true;
        flags = in.readByte();
        fields = new ObjectStreamField[in.readShort()];
        for (int i = 0; i < fields.length; i++) {
            char code = (char) in.readByte();
            String field = in.readUTF();
            String signature = code == 'L' || code == '[' ? in.readTypeString() : String.valueOf(code);
            fields[i] = new ObjectStreamField(field, signature, ObjectStreamField.typeOf(code), false);
        }
    }

    void write(ObjectOutputStream out) throws IOException {
        out.writeUTF(name);
        out.writeLong(getSerialVersionUID());
        out.writeByte(flags);
        out.writeShort(fields.length);
        for (int i = 0; i < fields.length; i++) {
            ObjectStreamField f = fields[i];
            out.writeByte(f.getTypeCode());
            out.writeUTF(f.getName());
            if (!f.isPrimitive()) {
                out.writeTypeString(f.signature());
            }
        }
    }

    /** Match what was read with the class found for it, which is null if the reader need not have it. */
    void bind(ObjectStreamClass here, ObjectStreamClass parent) throws InvalidClassException {
        this.parent = parent;
        local = here;
        if (here == null) {
            return;
        }
        type = here.type;
        if (name == null) {
            name = here.name;
        }
        if (here.flags != 0 && flags != 0 && !type.isArray() && suid != here.getSerialVersionUID()) {
            throw new InvalidClassException(name, "local class incompatible: stream classdesc serialVersionUID = "
                    + suid + ", local class serialVersionUID = " + here.getSerialVersionUID());
        }
        if ((flags & here.flags & ObjectStreamConstants.SC_SERIALIZABLE) == 0 && flags != 0 && here.flags != 0
                && (flags & here.flags & ObjectStreamConstants.SC_EXTERNALIZABLE) == 0) {
            throw new InvalidClassException(name, "Serializable incompatible with Externalizable");
        }
        for (int i = 0; i < fields.length; i++) {
            ObjectStreamField theirs = fields[i];
            ObjectStreamField ours = find(here.fields, theirs.getName(), null);
            if (ours == null) {
                continue;
            }
            if ((ours.isPrimitive() || theirs.isPrimitive()) && !ours.signature().equals(theirs.signature())) {
                throw new InvalidClassException(name, "incompatible types for field " + theirs.getName());
            }
            fields[i] = new ObjectStreamField(theirs.getName(), theirs.signature(), ours.getType(), false);
            fields[i].member = ours.member;
        }
    }

    boolean has(int flag) {
        return (flags & flag) != 0;
    }

    ObjectStreamField[] fields() {
        return fields;
    }

    /** A new object, whose class's part of it no constructor has seen. */
    Object newInstance() throws IOException {
        if (type == null || flags == 0 || !Serializable.class.isAssignableFrom(type) || type == Class.class) {
            throw new InvalidClassException(name, "class invalid for deserialization");
        }
        Class first = type;
        while (!has(ObjectStreamConstants.SC_EXTERNALIZABLE) && Serializable.class.isAssignableFrom(first)) {
            first = first.getSuperclass();
        }
        if (Modifier.isAbstract(type.getModifiers()) || !constructible(first)) {
            throw new InvalidClassException(name, "no valid constructor");
        }
        Object o = allocate(type);
        if (first != Object.class) {
            construct(first, o);
        }
        return o;
    }

    private boolean constructible(Class c) {
        Constructor[] all = c.getDeclaredConstructors();
        for (int i = 0; i < all.length; i++) {
            if (all[i].getParameterTypes().length == 0) {
                int m = all[i].getModifiers();
                return has(ObjectStreamConstants.SC_EXTERNALIZABLE) ? Modifier.isPublic(m) : !Modifier.isPrivate(m);
            }
        }
        return false;
    }

    private static native Object allocate(Class type);

    /** Run {@code type}'s constructor without arguments on an object that may be of a subclass. */
    static native void construct(Class type, Object o);

    Object replace(Object o) throws IOException {
        return replacer == null ? o : call(replacer, o, null);
    }

    Object resolve(Object o) throws IOException {
        return local.resolver == null ? o : call(local.resolver, o, null);
    }

    /** What the hook throws is thrown on as it is. */
    static Object call(Method hook, Object o, Object[] args) throws IOException {
        try {
            return hook.invoke(o, args);
        } catch (IllegalAccessException e) {
            throw new InternalError(e.toString());
        } catch (InvocationTargetException e) {
            Throwable cause = e.getTargetException();
            if (cause instanceof IOException) {
                throw (IOException) cause;
            }
            if (cause instanceof RuntimeException) {
                throw (RuntimeException) cause;
            }
            if (cause instanceof Error) {
                throw (Error) cause;
            }
            throw (IOException) new IOException("unexpected exception type").initCause(cause);
        }
    }

    public String getName() {
        return name;
    }

    public long getSerialVersionUID() {
        if (!suidKnown) {
            suid = flags == 0 || Proxy.isProxyClass(type) ? 0 : findSuid();
            suidKnown = true;
        }
        return suid;
    }

    private long findSuid() {
        Field constant = declared(type, "serialVersionUID", Long.TYPE);
        if (constant == null) {
            return form != null ? form.suid : DefaultSuid.of(type);
        }
        try {
            return constant.getLong(null);
        } catch (IllegalAccessException e) {
            throw new InternalError(e.toString());
        }
    }

    public Class forClass() {
        return type;
    }

    public ObjectStreamField[] getFields() {
        return copy(fields);
    }

    public ObjectStreamField getField(String name) {
        return find(fields, name, null);
    }

    public String toString() {
        return name + ": static final long serialVersionUID = " + getSerialVersionUID() + "L;";
    }
}
