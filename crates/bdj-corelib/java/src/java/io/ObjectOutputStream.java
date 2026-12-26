package java.io;

import java.lang.reflect.Field;
import java.lang.reflect.Modifier;
import java.lang.reflect.Proxy;
import java.util.HashMap;
import java.util.IdentityHashMap;
import java.util.Map;

public class ObjectOutputStream extends OutputStream implements ObjectOutput, ObjectStreamConstants {
    private final boolean overridden;
    private final BlockOutput blocks;
    private final DataOutputStream data;
    private final Map handles = new IdentityHashMap();
    private int nextHandle;
    private final Map classes = new IdentityHashMap();
    private int depth;
    private int protocol = PROTOCOL_VERSION_2;
    private boolean replacing;
    /** The object whose class is writing itself, and as which class. */
    private Object writing;
    private ObjectStreamClass writingAs;
    private Put put;

    public abstract static class PutField {
        public abstract void put(String name, boolean val);

        public abstract void put(String name, byte val);

        public abstract void put(String name, char val);

        public abstract void put(String name, short val);

        public abstract void put(String name, int val);

        public abstract void put(String name, long val);

        public abstract void put(String name, float val);

        public abstract void put(String name, double val);

        public abstract void put(String name, Object val);

        public abstract void write(ObjectOutput out) throws IOException;
    }

    private class Put extends PutField {
        private final ObjectStreamClass as = writingAs;
        private final Map values = new HashMap();

        private void put(String name, char code, Object val) {
            ObjectStreamField f = as.getField(name);
            if (f == null || (f.isPrimitive() ? f.getTypeCode() : 'L') != code) {
                throw new IllegalArgumentException("no such field " + name);
            }
            values.put(name, val);
        }

        public void put(String name, boolean val) {
            put(name, 'Z', val ? Boolean.TRUE : Boolean.FALSE);
        }

        public void put(String name, byte val) {
            put(name, 'B', new Byte(val));
        }

        public void put(String name, char val) {
            put(name, 'C', new Character(val));
        }

        public void put(String name, short val) {
            put(name, 'S', new Short(val));
        }

        public void put(String name, int val) {
            put(name, 'I', new Integer(val));
        }

        public void put(String name, long val) {
            put(name, 'J', new Long(val));
        }

        public void put(String name, float val) {
            put(name, 'F', new Float(val));
        }

        public void put(String name, double val) {
            put(name, 'D', new Double(val));
        }

        public void put(String name, Object val) {
            put(name, 'L', val);
        }

        public void write(ObjectOutput out) throws IOException {
            if (out != ObjectOutputStream.this) {
                throw new IllegalArgumentException("wrong stream");
            }
            ObjectStreamField[] fields = as.fields();
            for (int i = 0; i < fields.length; i++) {
                ObjectStreamField f = fields[i];
                writeValue(f.getTypeCode(), values.get(f.getName()), f.isUnshared());
            }
        }
    }

    public ObjectOutputStream(OutputStream out) throws IOException {
        if (out == null) {
            throw new NullPointerException();
        }
        overridden = false;
        blocks = new BlockOutput(out);
        data = new DataOutputStream(blocks);
        writeStreamHeader();
        blocks.setBlocks(true);
    }

    protected ObjectOutputStream() throws IOException, SecurityException {
        overridden = true;
        blocks = null;
        data = null;
    }

    public void useProtocolVersion(int version) throws IOException {
        if (nextHandle != 0) {
            throw new IllegalStateException("stream non-empty");
        }
        if (version != PROTOCOL_VERSION_1 && version != PROTOCOL_VERSION_2) {
            throw new IllegalArgumentException("unknown version: " + version);
        }
        protocol = version;
    }

    public final void writeObject(Object obj) throws IOException {
        if (overridden) {
            writeObjectOverride(obj);
        } else {
            writeTop(obj, false);
        }
    }

    protected void writeObjectOverride(Object obj) throws IOException {
        if (!overridden) {
            throw new IOException();
        }
    }

    public void writeUnshared(Object obj) throws IOException {
        writeTop(obj, true);
    }

    private void writeTop(Object obj, boolean unshared) throws IOException {
        try {
            write(obj, unshared);
        } catch (IOException e) {
            if (depth == 0) {
                writeFailure(e);
            }
            throw e;
        }
    }

    /** Leaves the reason in the stream for whoever reads this far. */
    private void writeFailure(IOException e) throws IOException {
        forget();
        boolean was = blocks.setBlocks(false);
        try {
            data.writeByte(TC_EXCEPTION);
            write(e, false);
            forget();
        } finally {
            blocks.setBlocks(was);
        }
    }

    private void forget() {
        handles.clear();
        nextHandle = 0;
    }

    private void assign(Object obj, boolean unshared) {
        if (!unshared) {
            handles.put(obj, new Integer(nextHandle));
        }
        nextHandle++;
    }

    private boolean writeKnown(Object obj, boolean unshared) throws IOException {
        if (obj == null) {
            data.writeByte(TC_NULL);
            return true;
        }
        Integer handle = unshared ? null : (Integer) handles.get(obj);
        if (handle != null) {
            data.writeByte(TC_REFERENCE);
            data.writeInt(baseWireHandle + handle.intValue());
        }
        return handle != null;
    }

    private ObjectStreamClass describe(Class c) {
        ObjectStreamClass desc = (ObjectStreamClass) classes.get(c);
        if (desc == null) {
            desc = ObjectStreamClass.lookupAny(c);
            classes.put(c, desc);
            if (desc.parent != null) {
                desc.parent = describe(c.getSuperclass());
            }
        }
        return desc;
    }

    private void write(Object obj, boolean unshared) throws IOException {
        boolean was = blocks.setBlocks(false);
        depth++;
        try {
            if (writeKnown(obj, unshared)) {
                return;
            }
            if (obj instanceof Class) {
                writeClass((Class) obj, unshared);
                return;
            }
            if (obj instanceof ObjectStreamClass) {
                writeDescriptor((ObjectStreamClass) obj, unshared);
                return;
            }
            Object original = obj;
            ObjectStreamClass desc = describe(obj.getClass());
            for (Object next = desc.replace(obj); next != obj; next = desc.replace(obj)) {
                obj = next;
                if (obj == null || describe(obj.getClass()) == desc) {
                    break;
                }
                desc = describe(obj.getClass());
            }
            if (replacing) {
                obj = replaceObject(obj);
            }
            if (obj != original) {
                if (writeKnown(obj, unshared)) {
                    return;
                }
                if (obj instanceof Class) {
                    writeClass((Class) obj, unshared);
                    return;
                }
                desc = describe(obj.getClass());
            }
            writeNew(obj, desc, unshared);
        } finally {
            depth--;
            blocks.setBlocks(was);
        }
    }

    private void writeNew(Object obj, ObjectStreamClass desc, boolean unshared) throws IOException {
        if (obj instanceof String) {
            writeString((String) obj, unshared);
        } else if (obj.getClass().isArray()) {
            writeArray(obj, desc, unshared);
        } else if (obj instanceof Serializable) {
            data.writeByte(TC_OBJECT);
            writeDescriptor(desc, false);
            assign(obj, unshared);
            if (desc.has(SC_EXTERNALIZABLE)) {
                writeExternal((Externalizable) obj);
            } else {
                writeParts(obj, desc);
            }
        } else {
            throw new NotSerializableException(obj.getClass().getName());
        }
    }

    private void writeClass(Class c, boolean unshared) throws IOException {
        data.writeByte(TC_CLASS);
        writeDescriptor(describe(c), false);
        assign(c, unshared);
    }

    private void writeDescriptor(ObjectStreamClass desc, boolean unshared) throws IOException {
        if (writeKnown(desc, unshared)) {
            return;
        }
        Class type = desc.forClass();
        if (type != null && Proxy.isProxyClass(type)) {
            data.writeByte(TC_PROXYCLASSDESC);
            assign(desc, unshared);
            Class[] interfaces = type.getInterfaces();
            data.writeInt(interfaces.length);
            for (int i = 0; i < interfaces.length; i++) {
                data.writeUTF(interfaces[i].getName());
            }
            blocks.setBlocks(true);
            annotateProxyClass(type);
        } else {
            data.writeByte(TC_CLASSDESC);
            assign(desc, unshared);
            writeClassDescriptor(desc);
            blocks.setBlocks(true);
            annotateClass(type);
        }
        blocks.setBlocks(false);
        data.writeByte(TC_ENDBLOCKDATA);
        writeDescriptor(desc.parent, false);
    }

    protected void writeClassDescriptor(ObjectStreamClass desc) throws IOException {
        desc.write(this);
    }

    /** A field's type, written like any string but found again whatever object holds it. */
    void writeTypeString(String signature) throws IOException {
        if (!writeKnown(signature, false)) {
            writeString(signature, false);
        }
    }

    private void writeString(String s, boolean unshared) throws IOException {
        assign(s, unshared);
        long size = 0;
        for (int i = s.length() - 1; i >= 0; i--) {
            size += BigEndian.width(s.charAt(i));
        }
        if (size <= 0xffff) {
            data.writeByte(TC_STRING);
            data.writeUTF(s);
            return;
        }
        data.writeByte(TC_LONGSTRING);
        data.writeLong(size);
        // No char takes more than three bytes, so no part overflows writeUTF's form.
        for (int i = 0; i < s.length(); i += 0x5000) {
            byte[] part = BigEndian.utf(s.substring(i, Math.min(i + 0x5000, s.length())));
            data.write(part, 2, part.length - 2);
        }
    }

    private void writeArray(Object array, ObjectStreamClass desc, boolean unshared) throws IOException {
        data.writeByte(TC_ARRAY);
        writeDescriptor(desc, false);
        assign(array, unshared);
        if (array instanceof byte[]) {
            data.writeInt(((byte[]) array).length);
            data.write((byte[]) array);
        } else if (array instanceof boolean[]) {
            boolean[] a = (boolean[]) array;
            data.writeInt(a.length);
            for (int i = 0; i < a.length; i++) {
                data.writeBoolean(a[i]);
            }
        } else if (array instanceof char[]) {
            char[] a = (char[]) array;
            data.writeInt(a.length);
            for (int i = 0; i < a.length; i++) {
                data.writeChar(a[i]);
            }
        } else if (array instanceof short[]) {
            short[] a = (short[]) array;
            data.writeInt(a.length);
            for (int i = 0; i < a.length; i++) {
                data.writeShort(a[i]);
            }
        } else if (array instanceof int[]) {
            int[] a = (int[]) array;
            data.writeInt(a.length);
            for (int i = 0; i < a.length; i++) {
                data.writeInt(a[i]);
            }
        } else if (array instanceof long[]) {
            long[] a = (long[]) array;
            data.writeInt(a.length);
            for (int i = 0; i < a.length; i++) {
                data.writeLong(a[i]);
            }
        } else if (array instanceof float[]) {
            float[] a = (float[]) array;
            data.writeInt(a.length);
            for (int i = 0; i < a.length; i++) {
                data.writeFloat(a[i]);
            }
        } else if (array instanceof double[]) {
            double[] a = (double[]) array;
            data.writeInt(a.length);
            for (int i = 0; i < a.length; i++) {
                data.writeDouble(a[i]);
            }
        } else {
            Object[] a = (Object[]) array;
            data.writeInt(a.length);
            for (int i = 0; i < a.length; i++) {
                write(a[i], false);
            }
        }
    }

    private void writeExternal(Externalizable obj) throws IOException {
        Object outer = writing;
        ObjectStreamClass outerAs = writingAs;
        writing = null;
        try {
            if (protocol == PROTOCOL_VERSION_1) {
                obj.writeExternal(this);
            } else {
                blocks.setBlocks(true);
                obj.writeExternal(this);
                blocks.setBlocks(false);
                data.writeByte(TC_ENDBLOCKDATA);
            }
        } finally {
            writing = outer;
            writingAs = outerAs;
        }
    }

    private void writeParts(Object obj, ObjectStreamClass desc) throws IOException {
        if (desc.parent != null) {
            writeParts(obj, desc.parent);
        }
        if (!desc.has(SC_WRITE_METHOD)) {
            writeDeclared(obj, desc);
            return;
        }
        Object outer = writing;
        ObjectStreamClass outerAs = writingAs;
        Put outerPut = put;
        writing = obj;
        writingAs = desc;
        put = null;
        try {
            blocks.setBlocks(true);
            if (desc.form != null) {
                desc.form.write(obj, this);
            } else {
                ObjectStreamClass.call(desc.writer, obj, new Object[] {this});
            }
            blocks.setBlocks(false);
            data.writeByte(TC_ENDBLOCKDATA);
        } finally {
            writing = outer;
            writingAs = outerAs;
            put = outerPut;
        }
    }

    private void writeDeclared(Object obj, ObjectStreamClass desc) throws IOException {
        ObjectStreamField[] fields = desc.fields();
        try {
            for (int i = 0; i < fields.length; i++) {
                Field f = fields[i].member;
                writeValue(fields[i].getTypeCode(), f == null ? null : f.get(obj), fields[i].isUnshared());
            }
        } catch (IllegalAccessException e) {
            throw new InvalidClassException(desc.getName(), e.getMessage());
        }
    }

    /** A primitive arrives in its wrapper; null stands for its default. */
    private void writeValue(char code, Object v, boolean unshared) throws IOException {
        switch (code) {
            case 'Z':
                data.writeBoolean(v != null && ((Boolean) v).booleanValue());
                break;
            case 'B':
                data.writeByte(v == null ? 0 : ((Byte) v).byteValue());
                break;
            case 'C':
                data.writeChar(v == null ? 0 : ((Character) v).charValue());
                break;
            case 'S':
                data.writeShort(v == null ? 0 : ((Short) v).shortValue());
                break;
            case 'I':
                data.writeInt(v == null ? 0 : ((Integer) v).intValue());
                break;
            case 'J':
                data.writeLong(v == null ? 0 : ((Long) v).longValue());
                break;
            case 'F':
                data.writeFloat(v == null ? 0 : ((Float) v).floatValue());
                break;
            case 'D':
                data.writeDouble(v == null ? 0 : ((Double) v).doubleValue());
                break;
            default:
                write(v, unshared);
        }
    }

    public void defaultWriteObject() throws IOException {
        if (writing == null) {
            throw new NotActiveException("not in call to writeObject");
        }
        blocks.setBlocks(false);
        writeDeclared(writing, writingAs);
        blocks.setBlocks(true);
    }

    public PutField putFields() throws IOException {
        if (put == null) {
            if (writing == null) {
                throw new NotActiveException("not in call to writeObject");
            }
            put = new Put();
        }
        return put;
    }

    public void writeFields() throws IOException {
        if (put == null) {
            throw new NotActiveException("no current PutField object");
        }
        blocks.setBlocks(false);
        put.write(this);
        blocks.setBlocks(true);
    }

    public void reset() throws IOException {
        if (depth != 0) {
            throw new IOException("stream active");
        }
        blocks.setBlocks(false);
        data.writeByte(TC_RESET);
        forget();
        blocks.setBlocks(true);
    }

    protected void annotateClass(Class cl) throws IOException {}

    protected void annotateProxyClass(Class cl) throws IOException {}

    protected Object replaceObject(Object obj) throws IOException {
        return obj;
    }

    protected boolean enableReplaceObject(boolean enable) throws SecurityException {
        boolean was = replacing;
        replacing = enable;
        return was;
    }

    protected void writeStreamHeader() throws IOException {
        data.writeShort(STREAM_MAGIC);
        data.writeShort(STREAM_VERSION);
    }

    protected void drain() throws IOException {
        blocks.drain();
    }

    public void flush() throws IOException {
        blocks.flush();
    }

    public void close() throws IOException {
        flush();
        forget();
        blocks.close();
    }

    public void write(int val) throws IOException {
        blocks.write(val);
    }

    public void write(byte[] buf) throws IOException {
        blocks.write(buf, 0, buf.length);
    }

    public void write(byte[] buf, int off, int len) throws IOException {
        if (off < 0 || len < 0 || len > buf.length - off) {
            throw new IndexOutOfBoundsException();
        }
        blocks.write(buf, off, len);
    }

    public void writeBoolean(boolean val) throws IOException {
        data.writeBoolean(val);
    }

    public void writeByte(int val) throws IOException {
        data.writeByte(val);
    }

    public void writeShort(int val) throws IOException {
        data.writeShort(val);
    }

    public void writeChar(int val) throws IOException {
        data.writeChar(val);
    }

    public void writeInt(int val) throws IOException {
        data.writeInt(val);
    }

    public void writeLong(long val) throws IOException {
        data.writeLong(val);
    }

    public void writeFloat(float val) throws IOException {
        data.writeFloat(val);
    }

    public void writeDouble(double val) throws IOException {
        data.writeDouble(val);
    }

    public void writeBytes(String str) throws IOException {
        data.writeBytes(str);
    }

    public void writeChars(String str) throws IOException {
        data.writeChars(str);
    }

    public void writeUTF(String str) throws IOException {
        data.writeUTF(str);
    }
}
