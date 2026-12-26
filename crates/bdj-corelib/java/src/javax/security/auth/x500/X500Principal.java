package javax.security.auth.x500;

import java.io.IOException;
import java.io.InputStream;
import java.io.Serializable;
import java.security.Der;
import java.security.Principal;

/** A distinguished name. */
public final class X500Principal implements Principal, Serializable {
    public static final String RFC1779 = "RFC1779";
    public static final String RFC2253 = "RFC2253";
    public static final String CANONICAL = "CANONICAL";

    private final Rdn[] names;

    public X500Principal(String name) {
        names = Rdn.parse(name);
    }

    public X500Principal(byte[] name) {
        try {
            names = Rdn.read(Der.of(name));
        } catch (IOException e) {
            throw invalid(e);
        }
    }

    public X500Principal(InputStream in) {
        if (in == null) {
            throw new NullPointerException("provided null input stream");
        }
        try {
            int tag = in.read();
            int length = in.read();
            int count = length > 127 ? length & 127 : 0;
            byte[] size = new byte[count];
            fill(in, size);
            for (int i = 0; i < count; i++) {
                length = (i == 0 ? 0 : length << 8) | size[i] & 255;
            }
            if (tag != Der.SEQUENCE || length < 0 || count > 3) {
                throw new IOException("not a DER sequence");
            }
            byte[] contents = new byte[length];
            fill(in, contents);
            names = Rdn.read(Der.of(Der.encode(tag, contents)));
        } catch (IOException e) {
            throw invalid(e);
        }
    }

    private static void fill(InputStream in, byte[] out) throws IOException {
        for (int n = 0; n < out.length;) {
            int got = in.read(out, n, out.length - n);
            if (got <= 0) {
                throw new IOException("input ends early");
            }
            n += got;
        }
    }

    private static IllegalArgumentException invalid(IOException cause) {
        IllegalArgumentException e = new IllegalArgumentException("improperly specified input name");
        e.initCause(cause);
        return e;
    }

    public String getName() {
        return getName(RFC2253);
    }

    public String getName(String format) {
        if (format.equalsIgnoreCase(RFC1779)) {
            return Rdn.join(names, Rdn.OLD_STYLE);
        }
        if (format.equalsIgnoreCase(RFC2253)) {
            return Rdn.join(names, Rdn.PLAIN);
        }
        if (format.equalsIgnoreCase(CANONICAL)) {
            return Rdn.join(names, Rdn.CANONICAL);
        }
        throw new IllegalArgumentException("invalid format specified");
    }

    public byte[] getEncoded() {
        byte[][] parts = new byte[names.length][];
        for (int i = 0; i < parts.length; i++) {
            parts[i] = names[i].encoded();
        }
        return Der.encode(Der.SEQUENCE, parts);
    }

    public String toString() {
        return Rdn.join(names, Rdn.READABLE);
    }

    public boolean equals(Object o) {
        return o instanceof X500Principal && getName(CANONICAL).equals(((X500Principal) o).getName(CANONICAL));
    }

    public int hashCode() {
        return getName(CANONICAL).hashCode();
    }
}
