package java.security;

import java.io.Serializable;
import java.net.URL;
import java.security.cert.Certificate;

public class CodeSource implements Serializable {
    private final URL location;
    private final Certificate[] certs;

    public CodeSource(URL url, Certificate[] certs) {
        location = url;
        this.certs = copy(certs);
    }

    static Certificate[] copy(Certificate[] certs) {
        if (certs == null) {
            return null;
        }
        Certificate[] out = new Certificate[certs.length];
        System.arraycopy(certs, 0, out, 0, out.length);
        return out;
    }

    public final URL getLocation() {
        return location;
    }

    public final Certificate[] getCertificates() {
        return copy(certs);
    }

    /** Whether every certificate of {@code some}, in any order, is among {@code all}. */
    private static boolean among(Certificate[] some, Certificate[] all) {
        for (int i = 0; some != null && i < some.length; i++) {
            boolean found = false;
            for (int j = 0; all != null && !found && j < all.length; j++) {
                found = some[i].equals(all[j]);
            }
            if (!found) {
                return false;
            }
        }
        return true;
    }

    public boolean implies(CodeSource other) {
        return other != null && among(certs, other.certs) && (location == null || covers(other.location));
    }

    /** A file ending in "/-" covers everything below, one ending in "/*" the files right there. */
    private boolean covers(URL other) {
        if (location.equals(other)) {
            return true;
        }
        if (other == null || !location.getProtocol().equalsIgnoreCase(other.getProtocol())
                || location.getPort() != -1 && location.getPort() != other.getPort()
                || location.getRef() != null && !location.getRef().equals(other.getRef())
                || !hostCovers(location.getHost().toLowerCase(), other.getHost().toLowerCase())) {
            return false;
        }
        String mine = location.getFile();
        String theirs = other.getFile();
        String folder = mine.substring(0, Math.max(0, mine.length() - 1));
        if (mine.endsWith("/-")) {
            return theirs.startsWith(folder);
        }
        if (mine.endsWith("/*")) {
            return theirs.substring(0, theirs.lastIndexOf('/') + 1).equals(folder);
        }
        return theirs.equals(mine) || !mine.endsWith("/") && theirs.equals(mine + "/");
    }

    private static boolean hostCovers(String mine, String theirs) {
        return mine.length() == 0 || mine.equals(theirs) || mine.equals("*")
                || mine.startsWith("*.") && theirs.endsWith(mine.substring(1))
                || mine.equals("localhost") && theirs.length() == 0;
    }

    public boolean equals(Object o) {
        if (!(o instanceof CodeSource)) {
            return false;
        }
        CodeSource other = (CodeSource) o;
        return (location == null ? other.location == null : location.equals(other.location))
                && (certs == null) == (other.certs == null) && among(certs, other.certs) && among(other.certs, certs);
    }

    public int hashCode() {
        return location == null ? 0 : location.hashCode();
    }

    public String toString() {
        StringBuffer out = new StringBuffer("(").append(location);
        for (int i = 0; certs != null && i < certs.length; i++) {
            out.append(' ').append(certs[i]);
        }
        return out.append(certs == null || certs.length == 0 ? " <no signer certificates>)" : ")").toString();
    }
}
