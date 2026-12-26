package java.io;

import java.lang.reflect.Field;
import java.lang.reflect.Proxy;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.IdentityHashMap;
import java.util.Map;

public class ObjectInputStream extends InputStream implements ObjectInput, ObjectStreamConstants {
    private static final Class[] PRIMITIVES = {
        Boolean.TYPE, Byte.TYPE, Character.TYPE, Short.TYPE, Integer.TYPE, Long.TYPE, Float.TYPE, Double.TYPE,
        Void.TYPE
    };
    /** Stands in the handle table for an object that may only be read once. */
    private static final Object UNSHARED = new Object();

    private final boolean overridden;
    private final BlockInput blocks;
    private final DataInputStream data;
    private final ArrayList handles = new ArrayList();
    private final Map classes = new IdentityHashMap();
    private int depth;
    private boolean resolving;
    /** The object whose class is reading itself, and what the stream says that class was. */
    private Object reading;
    private ObjectStreamClass readingAs;
    private final ArrayList validations = new ArrayList();

    public abstract static class GetField {
        public abstract ObjectStreamClass getObjectStreamClass();

        public abstract boolean defaulted(String name) throws IOException;

        public abstract boolean get(String name, boolean val) throws IOException;

        public abstract byte get(String name, byte val) throws IOException;

        public abstract char get(String name, char val) throws IOException;

        public abstract short get(String name, short val) throws IOException;

        public abstract int get(String name, int val) throws IOException;

        public abstract long get(String name, long val) throws IOException;

        public abstract float get(String name, float val) throws IOException;

        public abstract double get(String name, double val) throws IOException;

        public abstract Object get(String name, Object val) throws IOException;
    }

    private static class Get extends GetField {
        private final ObjectStreamClass as;
        private final Map values;

        Get(ObjectStreamClass as, Map values) {
            this.as = as;
            this.values = values;
        }

        public ObjectStreamClass getObjectStreamClass() {
            return as;
        }

        public boolean defaulted(String name) {
            return value(name, '\0') == null && !values.containsKey(name);
        }

        /** Null if the stream lacks the field; a code of 0 matches any type. */
        private Object value(String name, char code) {
            ObjectStreamField f = as.getField(name);
            if (f == null) {
                f = as.local.getField(name);
            }
            if (f == null || code != 0 && (f.isPrimitive() ? f.getTypeCode() : 'L') != code) {
                throw new IllegalArgumentException("no such field " + name);
            }
            return values.get(name);
        }

        public boolean get(String name, boolean val) {
            Object v = value(name, 'Z');
            return v == null ? val : ((Boolean) v).booleanValue();
        }

        public byte get(String name, byte val) {
            Object v = value(name, 'B');
            return v == null ? val : ((Byte) v).byteValue();
        }

        public char get(String name, char val) {
            Object v = value(name, 'C');
            return v == null ? val : ((Character) v).charValue();
        }

        public short get(String name, short val) {
            Object v = value(name, 'S');
            return v == null ? val : ((Short) v).shortValue();
        }

        public int get(String name, int val) {
            Object v = value(name, 'I');
            return v == null ? val : ((Integer) v).intValue();
        }

        public long get(String name, long val) {
            Object v = value(name, 'J');
            return v == null ? val : ((Long) v).longValue();
        }

        public float get(String name, float val) {
            Object v = value(name, 'F');
            return v == null ? val : ((Float) v).floatValue();
        }

        public double get(String name, double val) {
            Object v = value(name, 'D');
            return v == null ? val : ((Double) v).doubleValue();
        }

        public Object get(String name, Object val) {
            Object v = value(name, 'L');
            return v == null && !values.containsKey(name) ? val : v;
        }
    }

    /** A callback waiting for the whole graph; the highest priority is called first. */
    private static class Validation {
        final ObjectInputValidation callback;
        final int priority;

        Validation(ObjectInputValidation callback, int priority) {
            this.callback = callback;
            this.priority = priority;
        }
    }

    public ObjectInputStream(InputStream in) throws IOException {
        if (in == null) {
            throw new NullPointerException();
        }
        overridden = false;
        blocks = new BlockInput(in);
        data = new DataInputStream(blocks);
        readStreamHeader();
        blocks.setBlocks(true);
    }

    protected ObjectInputStream() throws IOException, SecurityException {
        overridden = true;
        blocks = null;
        data = null;
    }

    protected void readStreamHeader() throws IOException, StreamCorruptedException {
        int magic = data.readUnsignedShort();
        int version = data.readUnsignedShort();
        if (magic != (STREAM_MAGIC & 0xffff) || version != STREAM_VERSION) {
            throw new StreamCorruptedException("invalid stream header: "
                    + Integer.toHexString(0x10000 | magic).substring(1).toUpperCase()
                    + Integer.toHexString(0x10000 | version).substring(1).toUpperCase());
        }
    }

    public final Object readObject() throws IOException, ClassNotFoundException {
        return overridden ? readObjectOverride() : readTop(false);
    }

    protected Object readObjectOverride() throws IOException, ClassNotFoundException {
        return null;
    }

    public Object readUnshared() throws IOException, ClassNotFoundException {
        return readTop(true);
    }

    private Object readTop(boolean unshared) throws IOException, ClassNotFoundException {
        Object o = read(unshared);
        if (depth == 0) {
            while (!validations.isEmpty()) {
                ((Validation) validations.remove(0)).callback.validateObject();
            }
        }
        return o;
    }

    private int reserve() {
        handles.add(null);
        return handles.size() - 1;
    }

    private Object read(boolean unshared) throws IOException, ClassNotFoundException {
        if (blocks.inBlocks()) {
            int left = blocks.remaining();
            if (left > 0) {
                throw new OptionalDataException(left);
            }
            if (blocks.ended) {
                throw new OptionalDataException(true);
            }
        }
        boolean was = blocks.setBlocks(false);
        depth++;
        try {
            while (blocks.peek() == TC_RESET) {
                data.readByte();
                if (depth > 1) {
                    throw new StreamCorruptedException("unexpected reset; recursion depth: " + (depth - 1));
                }
                handles.clear();
            }
            if (was && blocks.peek() == TC_ENDBLOCKDATA) {
                throw new OptionalDataException(true);
            }
            return readTagged(data.readByte(), unshared);
        } finally {
            depth--;
            blocks.setBlocks(was);
        }
    }

    private Object readTagged(byte tag, boolean unshared) throws IOException, ClassNotFoundException {
        switch (tag) {
            case TC_NULL:
                return null;
            case TC_REFERENCE:
                return readReference(unshared);
            case TC_CLASS:
                return readClass(unshared);
            case TC_CLASSDESC:
            case TC_PROXYCLASSDESC:
                return describe(tag);
            case TC_STRING:
            case TC_LONGSTRING:
                return substitute(readString(tag, unshared), handles.size() - 1);
            case TC_ARRAY:
                return readArray(unshared);
            case TC_OBJECT:
                return readInstance(unshared);
            case TC_EXCEPTION:
                handles.clear();
                Exception cause = (Exception) read(false);
                handles.clear();
                throw new WriteAbortedException("writing aborted", cause);
            default:
                throw new StreamCorruptedException("invalid type code: "
                        + Integer.toHexString(0x100 | tag & 0xff).substring(1).toUpperCase());
        }
    }

    private Object readReference(boolean unshared) throws IOException {
        int handle = data.readInt() - baseWireHandle;
        if (handle < 0 || handle >= handles.size()) {
            throw new StreamCorruptedException("invalid handle value: "
                    + Integer.toHexString(handle + baseWireHandle).toUpperCase());
        }
        Object o = handles.get(handle);
        if (unshared || o == UNSHARED) {
            throw new InvalidObjectException("cannot read back reference to unshared object");
        }
        return o;
    }

    private Object readClass(boolean unshared) throws IOException, ClassNotFoundException {
        ObjectStreamClass desc = readDescriptor();
        if (desc == null) {
            throw new StreamCorruptedException("class without a descriptor");
        }
        handles.add(unshared ? UNSHARED : desc.forClass());
        return desc.forClass();
    }

    private ObjectStreamClass readDescriptor() throws IOException, ClassNotFoundException {
        byte tag = data.readByte();
        if (tag == TC_NULL) {
            return null;
        }
        Object desc = tag == TC_REFERENCE ? readReference(false) : describe(tag);
        if (!(desc instanceof ObjectStreamClass)) {
            throw new StreamCorruptedException("class descriptor expected");
        }
        return (ObjectStreamClass) desc;
    }

    private ObjectStreamClass describe(byte tag) throws IOException, ClassNotFoundException {
        int handle = reserve();
        ObjectStreamClass desc;
        Class type;
        if (tag == TC_PROXYCLASSDESC) {
            desc = new ObjectStreamClass();
            desc.flags = SC_SERIALIZABLE;
            String[] interfaces = new String[data.readInt()];
            for (int i = 0; i < interfaces.length; i++) {
                interfaces[i] = data.readUTF();
            }
            handles.set(handle, desc);
            blocks.setBlocks(true);
            type = resolveProxyClass(interfaces);
        } else if (tag == TC_CLASSDESC) {
            desc = readClassDescriptor();
            handles.set(handle, desc);
            blocks.setBlocks(true);
            type = resolveClass(desc);
        } else {
            throw new StreamCorruptedException("class descriptor expected");
        }
        skipRest();
        desc.bind(type == null ? null : local(type), readDescriptor());
        return desc;
    }

    private ObjectStreamClass local(Class type) {
        ObjectStreamClass desc = (ObjectStreamClass) classes.get(type);
        if (desc == null) {
            desc = ObjectStreamClass.lookupAny(type);
            classes.put(type, desc);
        }
        return desc;
    }

    protected ObjectStreamClass readClassDescriptor() throws IOException, ClassNotFoundException {
        ObjectStreamClass desc = new ObjectStreamClass();
        desc.read(this);
        return desc;
    }

    protected Class resolveClass(ObjectStreamClass desc) throws IOException, ClassNotFoundException {
        String name = desc.getName();
        for (int i = 0; i < PRIMITIVES.length; i++) {
            if (PRIMITIVES[i].getName().equals(name)) {
                return PRIMITIVES[i];
            }
        }
        Class type = ClassResource.classNamed(name, Thread.currentThread().getContextClassLoader());
        if (type == null) {
            throw new ClassNotFoundException(name);
        }
        return type;
    }

    protected Class resolveProxyClass(String[] interfaces) throws IOException, ClassNotFoundException {
        Class[] types = new Class[interfaces.length];
        for (int i = 0; i < types.length; i++) {
            types[i] = ClassResource.classNamed(interfaces[i], Thread.currentThread().getContextClassLoader());
            if (types[i] == null) {
                throw new ClassNotFoundException(interfaces[i]);
            }
        }
        return Proxy.getProxyClass(null, types);
    }

    /** Pass over whatever an object's class wrote that is not read here, up to the end of its data. */
    private void skipRest() throws IOException, ClassNotFoundException {
        while (true) {
            if (blocks.inBlocks()) {
                for (int left = blocks.remaining(); left > 0; left = blocks.remaining()) {
                    data.skipBytes(left);
                }
                blocks.setBlocks(false);
            }
            int tag = blocks.peek();
            if (tag == TC_BLOCKDATA || tag == TC_BLOCKDATALONG) {
                blocks.setBlocks(true);
            } else if (tag == TC_ENDBLOCKDATA) {
                data.readByte();
                return;
            } else {
                read(false);
            }
        }
    }

    String readTypeString() throws IOException {
        byte tag = data.readByte();
        Object s = tag == TC_REFERENCE ? readReference(false) : readString(tag, false);
        if (!(s instanceof String)) {
            throw new StreamCorruptedException("type string expected");
        }
        return (String) s;
    }

    private String readString(byte tag, boolean unshared) throws IOException {
        String s;
        if (tag == TC_STRING) {
            s = data.readUTF();
        } else if (tag == TC_LONGSTRING) {
            long size = data.readLong();
            if (size < 0 || size > Integer.MAX_VALUE) {
                throw new StreamCorruptedException("invalid string length: " + size);
            }
            byte[] text = new byte[(int) size];
            data.readFully(text);
            s = BigEndian.fromUtf(text);
        } else {
            throw new StreamCorruptedException("string expected");
        }
        handles.add(unshared ? UNSHARED : s);
        return s;
    }

    private Object readArray(boolean unshared) throws IOException, ClassNotFoundException {
        ObjectStreamClass desc = readDescriptor();
        int handle = reserve();
        int n = data.readInt();
        if (desc == null || desc.forClass() == null || !desc.forClass().isArray() || n < 0) {
            throw new StreamCorruptedException("array expected");
        }
        Class of = desc.forClass().getComponentType();
        Object array = java.lang.reflect.Array.newInstance(of, n);
        handles.set(handle, unshared ? UNSHARED : array);
        if (array instanceof byte[]) {
            data.readFully((byte[]) array);
        } else if (array instanceof boolean[]) {
            boolean[] a = (boolean[]) array;
            for (int i = 0; i < n; i++) {
                a[i] = data.readBoolean();
            }
        } else if (array instanceof char[]) {
            char[] a = (char[]) array;
            for (int i = 0; i < n; i++) {
                a[i] = data.readChar();
            }
        } else if (array instanceof short[]) {
            short[] a = (short[]) array;
            for (int i = 0; i < n; i++) {
                a[i] = data.readShort();
            }
        } else if (array instanceof int[]) {
            int[] a = (int[]) array;
            for (int i = 0; i < n; i++) {
                a[i] = data.readInt();
            }
        } else if (array instanceof long[]) {
            long[] a = (long[]) array;
            for (int i = 0; i < n; i++) {
                a[i] = data.readLong();
            }
        } else if (array instanceof float[]) {
            float[] a = (float[]) array;
            for (int i = 0; i < n; i++) {
                a[i] = data.readFloat();
            }
        } else if (array instanceof double[]) {
            double[] a = (double[]) array;
            for (int i = 0; i < n; i++) {
                a[i] = data.readDouble();
            }
        } else {
            Object[] a = (Object[]) array;
            for (int i = 0; i < n; i++) {
                a[i] = read(false);
            }
        }
        return substitute(array, handle);
    }

    private Object substitute(Object o, int handle) throws IOException {
        if (!resolving) {
            return o;
        }
        Object other = resolveObject(o);
        if (other != o && handles.get(handle) != UNSHARED) {
            handles.set(handle, other);
        }
        return other;
    }

    private Object readInstance(boolean unshared) throws IOException, ClassNotFoundException {
        ObjectStreamClass desc = readDescriptor();
        if (desc == null) {
            throw new StreamCorruptedException("object without a class");
        }
        Object o = desc.newInstance();
        int handle = reserve();
        handles.set(handle, unshared ? UNSHARED : o);
        Object outer = reading;
        ObjectStreamClass outerAs = readingAs;
        try {
            if (desc.has(SC_EXTERNALIZABLE)) {
                reading = null;
                boolean marked = desc.has(SC_BLOCK_DATA);
                blocks.setBlocks(marked);
                ((Externalizable) o).readExternal(this);
                if (marked) {
                    skipRest();
                }
            } else {
                readParts(o, desc, o.getClass());
            }
        } finally {
            reading = outer;
            readingAs = outerAs;
        }
        Object resolved = desc.resolve(o);
        if (resolved != o && !unshared) {
            handles.set(handle, resolved);
        }
        return substitute(resolved, handle);
    }

    /** {@code type} is the lowest class of the object that no deeper descriptor covers. */
    private void readParts(Object o, ObjectStreamClass desc, Class type) throws IOException, ClassNotFoundException {
        if (desc == null) {
            tellMissing(o, type, null);
            return;
        }
        Class here = desc.forClass();
        boolean mine = here != null && here.isInstance(o);
        readParts(o, desc.parent, mine ? here.getSuperclass() : type);
        reading = o;
        readingAs = desc;
        if (mine && (desc.local.form != null && desc.local.form.custom() || desc.local.reader != null)) {
            blocks.setBlocks(true);
            try {
                if (desc.local.form != null) {
                    desc.local.form.read(o, this);
                } else {
                    callReader(o, desc.local);
                }
            } finally {
                blocks.ended = false;
            }
        } else {
            readDeclared(mine ? o : null, desc);
        }
        if (desc.has(SC_WRITE_METHOD)) {
            skipRest();
        } else {
            blocks.setBlocks(false);
        }
        if (mine) {
            tellMissing(o, type, here);
        }
    }

    private void callReader(Object o, ObjectStreamClass local) throws IOException, ClassNotFoundException {
        try {
            ObjectStreamClass.call(local.reader, o, new Object[] {this});
        } catch (IOException e) {
            if (e.getCause() instanceof ClassNotFoundException) {
                throw (ClassNotFoundException) e.getCause();
            }
            throw e;
        }
    }

    private void tellMissing(Object o, Class from, Class until) throws IOException {
        if (from == null || from == until || !Serializable.class.isAssignableFrom(from)) {
            return;
        }
        tellMissing(o, from.getSuperclass(), until);
        ObjectStreamClass desc = local(from);
        if (desc.noData != null) {
            ObjectStreamClass.call(desc.noData, o, null);
        }
    }

    private Object readValue(ObjectStreamField f) throws IOException, ClassNotFoundException {
        switch (f.getTypeCode()) {
            case 'Z':
                return data.readBoolean() ? Boolean.TRUE : Boolean.FALSE;
            case 'B':
                return new Byte(data.readByte());
            case 'C':
                return new Character(data.readChar());
            case 'S':
                return new Short(data.readShort());
            case 'I':
                return new Integer(data.readInt());
            case 'J':
                return new Long(data.readLong());
            case 'F':
                return new Float(data.readFloat());
            case 'D':
                return new Double(data.readDouble());
            default:
                return read(f.isUnshared());
        }
    }

    private void readDeclared(Object o, ObjectStreamClass desc) throws IOException, ClassNotFoundException {
        ObjectStreamField[] fields = desc.fields();
        for (int i = 0; i < fields.length; i++) {
            Object value = readValue(fields[i]);
            Field f = fields[i].member;
            if (o == null || f == null) {
                continue;
            }
            if (value != null && !fields[i].isPrimitive() && !f.getType().isInstance(value)) {
                throw new ClassCastException("cannot assign instance of " + value.getClass().getName() + " to field "
                        + f.getDeclaringClass().getName() + "." + f.getName() + " of type " + f.getType().getName());
            }
            try {
                f.set(o, value);
            } catch (IllegalAccessException e) {
                throw new InvalidClassException(desc.getName(), e.getMessage());
            }
        }
    }

    private void beginFields() throws IOException {
        if (reading == null) {
            throw new NotActiveException("not in call to readObject");
        }
        blocks.setBlocks(false);
    }

    private void endFields(Object o, ObjectStreamClass desc) {
        reading = o;
        readingAs = desc;
        blocks.setBlocks(true);
        blocks.ended = !desc.has(SC_WRITE_METHOD);
    }

    public void defaultReadObject() throws IOException, ClassNotFoundException {
        beginFields();
        Object o = reading;
        ObjectStreamClass desc = readingAs;
        readDeclared(o, desc);
        endFields(o, desc);
    }

    public GetField readFields() throws IOException, ClassNotFoundException {
        beginFields();
        Object o = reading;
        ObjectStreamClass desc = readingAs;
        ObjectStreamField[] fields = desc.fields();
        Map values = new HashMap();
        for (int i = 0; i < fields.length; i++) {
            values.put(fields[i].getName(), readValue(fields[i]));
        }
        endFields(o, desc);
        return new Get(desc, values);
    }

    public void registerValidation(ObjectInputValidation obj, int prio)
            throws NotActiveException, InvalidObjectException {
        if (depth == 0) {
            throw new NotActiveException("stream inactive");
        }
        if (obj == null) {
            throw new InvalidObjectException("null callback");
        }
        int at = 0;
        while (at < validations.size() && ((Validation) validations.get(at)).priority >= prio) {
            at++;
        }
        validations.add(at, new Validation(obj, prio));
    }

    protected Object resolveObject(Object obj) throws IOException {
        return obj;
    }

    protected boolean enableResolveObject(boolean enable) throws SecurityException {
        boolean was = resolving;
        resolving = enable;
        return was;
    }

    public int read() throws IOException {
        return blocks.read();
    }

    public int read(byte[] buf, int off, int len) throws IOException {
        if (off < 0 || len < 0 || len > buf.length - off) {
            throw new IndexOutOfBoundsException();
        }
        return blocks.read(buf, off, len);
    }

    public int available() throws IOException {
        return blocks.available();
    }

    public void close() throws IOException {
        blocks.close();
    }

    public boolean readBoolean() throws IOException {
        return data.readBoolean();
    }

    public byte readByte() throws IOException {
        return data.readByte();
    }

    public int readUnsignedByte() throws IOException {
        return data.readUnsignedByte();
    }

    public short readShort() throws IOException {
        return data.readShort();
    }

    public int readUnsignedShort() throws IOException {
        return data.readUnsignedShort();
    }

    public char readChar() throws IOException {
        return data.readChar();
    }

    public int readInt() throws IOException {
        return data.readInt();
    }

    public long readLong() throws IOException {
        return data.readLong();
    }

    public float readFloat() throws IOException {
        return data.readFloat();
    }

    public double readDouble() throws IOException {
        return data.readDouble();
    }

    public void readFully(byte[] buf) throws IOException {
        data.readFully(buf);
    }

    public void readFully(byte[] buf, int off, int len) throws IOException {
        data.readFully(buf, off, len);
    }

    public int skipBytes(int len) throws IOException {
        return data.skipBytes(len);
    }

    public String readLine() throws IOException {
        return data.readLine();
    }

    public String readUTF() throws IOException {
        return data.readUTF();
    }
}
