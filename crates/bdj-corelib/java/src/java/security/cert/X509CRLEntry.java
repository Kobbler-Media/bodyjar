package java.security.cert;

import java.math.BigInteger;
import java.util.Arrays;
import java.util.Date;
import javax.security.auth.x500.X500Principal;

public abstract class X509CRLEntry implements X509Extension {
    public boolean equals(Object other) {
        try {
            return this == other || other instanceof X509CRLEntry
                    && Arrays.equals(getEncoded(), ((X509CRLEntry) other).getEncoded());
        } catch (CRLException e) {
            return false;
        }
    }

    public int hashCode() {
        try {
            byte[] encoded = getEncoded();
            int hash = 0;
            for (int i = 0; i < encoded.length; i++) {
                hash = 31 * hash + encoded[i];
            }
            return hash;
        } catch (CRLException e) {
            return 0;
        }
    }

    public abstract byte[] getEncoded() throws CRLException;

    public abstract BigInteger getSerialNumber();

    public X500Principal getCertificateIssuer() {
        return null;
    }

    public abstract Date getRevocationDate();

    public abstract boolean hasExtensions();

    public abstract String toString();}
