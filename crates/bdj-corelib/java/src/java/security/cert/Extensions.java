package java.security.cert;

import java.io.IOException;
import java.math.BigInteger;
import java.security.Der;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collection;
import java.util.Collections;
import java.util.HashSet;
import java.util.List;
import java.util.Set;
import java.util.Vector;
import javax.security.auth.x500.X500Principal;

/** The version 3 extensions of a certificate. */
final class Extensions {
    private static final String BASIC_CONSTRAINTS = "2.5.29.19";
    private static final String KEY_USAGE = "2.5.29.15";
    private static final String EXTENDED_KEY_USAGE = "2.5.29.37";
    private static final List UNDERSTOOD = Arrays.asList(new Object[] {
        BASIC_CONSTRAINTS, KEY_USAGE, EXTENDED_KEY_USAGE, "2.5.29.17", "2.5.29.18", "2.5.29.30", "2.5.29.32", "2.5.29.33",
        "2.5.29.36", "2.5.29.54",
    });

    /** Parallel: an identifier, its value and whether it is critical. */
    private final Vector oids = new Vector();
    private final Vector values = new Vector();
    private final Vector critical = new Vector();

    Extensions(Der list) throws IOException {
        while (list != null && list.more()) {
            Der extension = list.next(Der.SEQUENCE);
            oids.addElement(extension.next(Der.OID).oid());
            boolean required = extension.nextTag() == Der.BOOLEAN && extension.next().contents()[0] != 0;
            critical.addElement(Boolean.valueOf(required));
            values.addElement(extension.next(Der.OCTET_STRING));
        }
    }

    /** What an extension's octets hold, or null without the extension. */
    private Der parsed(String oid) throws IOException {
        int i = oids.indexOf(oid);
        return i < 0 ? null : Der.of(((Der) values.elementAt(i)).contents());
    }

    byte[] value(String oid) {
        int i = oids.indexOf(oid);
        return i < 0 ? null : ((Der) values.elementAt(i)).encoded();
    }

    /** Null for a certificate without extensions. */
    Set oids(boolean wanted) {
        if (oids.isEmpty()) {
            return null;
        }
        Set out = new HashSet();
        for (int i = 0; i < oids.size(); i++) {
            if (((Boolean) critical.elementAt(i)).booleanValue() == wanted) {
                out.add(oids.elementAt(i));
            }
        }
        return out;
    }

    boolean hasUnsupportedCritical() {
        for (int i = 0; i < oids.size(); i++) {
            if (((Boolean) critical.elementAt(i)).booleanValue() && !UNDERSTOOD.contains(oids.elementAt(i))) {
                return true;
            }
        }
        return false;
    }

    /** At least the nine bits the specification names. */
    boolean[] keyUsage() {
        try {
            Der value = parsed(KEY_USAGE);
            if (value == null) {
                return null;
            }
            boolean[] flags = value.flags();
            boolean[] out = new boolean[Math.max(9, flags.length)];
            System.arraycopy(flags, 0, out, 0, flags.length);
            return out;
        } catch (IOException e) {
            return null;
        }
    }

    int basicConstraints() {
        try {
            Der value = parsed(BASIC_CONSTRAINTS);
            if (value == null || value.nextTag() != Der.BOOLEAN || value.next().contents()[0] == 0) {
                return -1;
            }
            BigInteger length = value.more() ? value.next(Der.INTEGER).integer() : null;
            return length == null ? Integer.MAX_VALUE : length.intValue();
        } catch (IOException e) {
            return -1;
        }
    }

    List extendedKeyUsage() throws CertificateParsingException {
        try {
            Der value = parsed(EXTENDED_KEY_USAGE);
            if (value == null) {
                return null;
            }
            ArrayList out = new ArrayList();
            while (value.more()) {
                out.add(value.next(Der.OID).oid());
            }
            return Collections.unmodifiableList(out);
        } catch (IOException e) {
            throw new CertificateParsingException("invalid extended key usage", e);
        }
    }

    /** Lists of the name's kind and the name, as {@link X509Certificate#getSubjectAlternativeNames} has them. */
    Collection names(String oid) throws CertificateParsingException {
        try {
            Der value = parsed(oid);
            if (value == null) {
                return null;
            }
            ArrayList out = new ArrayList();
            while (value.more()) {
                Der name = value.next();
                int kind = name.tag & 31;
                out.add(Collections.unmodifiableList(
                        Arrays.asList(new Object[] {new Integer(kind), name(kind, name)})));
            }
            return Collections.unmodifiableCollection(out);
        } catch (IOException e) {
            throw new CertificateParsingException("invalid alternative names", e);
        }
    }

    private static Object name(int kind, Der name) throws IOException {
        byte[] contents = name.contents();
        switch (kind) {
            case 1:
            case 2:
            case 6:
                return new String(contents, "ISO-8859-1");
            case 4:
                return new X500Principal(name.next(Der.SEQUENCE).encoded()).getName();
            case 7:
                return contents.length == 4 ? (contents[0] & 255) + "." + (contents[1] & 255) + "." + (contents[2] & 255)
                        + "." + (contents[3] & 255) : (Object) contents;
            case 8:
                return name.oid();
            default:
                return name.encoded();
        }
    }
}
