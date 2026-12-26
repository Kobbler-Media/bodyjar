package java.rmi;

import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.ObjectInputStream;
import java.io.ObjectOutputStream;
import java.io.Serializable;
import java.util.Arrays;

/** An object kept in its serialised form. */
public final class MarshalledObject implements Serializable {
    private static final long serialVersionUID = 8988374069173025854L;

    private byte[] objBytes;
    /** Where the classes came from, which is never recorded. */
    private byte[] locBytes;
    private int hash = 13;

    public MarshalledObject(Object value) throws IOException {
        if (value == null) {
            return;
        }
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        ObjectOutputStream out = new ObjectOutputStream(bytes);
        out.writeObject(value);
        out.close();
        objBytes = bytes.toByteArray();
        hash = 0;
        for (int i = 0; i < objBytes.length; i++) {
            hash = 31 * hash + objBytes[i];
        }
    }

    public Object get() throws IOException, ClassNotFoundException {
        return objBytes == null ? null : new ObjectInputStream(new ByteArrayInputStream(objBytes)).readObject();
    }

    public int hashCode() {
        return hash;
    }

    public boolean equals(Object other) {
        return other instanceof MarshalledObject && Arrays.equals(objBytes, ((MarshalledObject) other).objBytes);
    }
}
