package java.security.cert;

import java.io.ByteArrayInputStream;
import java.io.NotSerializableException;
import java.io.ObjectStreamException;
import java.io.Serializable;
import java.security.InvalidKeyException;
import java.security.NoSuchAlgorithmException;
import java.security.NoSuchProviderException;
import java.security.PublicKey;
import java.security.SignatureException;
import java.util.Arrays;

public abstract class Certificate implements Serializable {
    private final String type;

    protected Certificate(String type) {
        this.type = type;
    }

    public final String getType() {
        return type;
    }

    public boolean equals(Object other) {
        try {
            return this == other || other instanceof Certificate
                    && Arrays.equals(getEncoded(), ((Certificate) other).getEncoded());
        } catch (CertificateException e) {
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
        } catch (CertificateException e) {
            return 0;
        }
    }

    public abstract byte[] getEncoded() throws CertificateEncodingException;

    public abstract void verify(PublicKey key) throws CertificateException, NoSuchAlgorithmException,
            InvalidKeyException, NoSuchProviderException, SignatureException;

    public abstract void verify(PublicKey key, String provider) throws CertificateException, NoSuchAlgorithmException,
            InvalidKeyException, NoSuchProviderException, SignatureException;

    public abstract String toString();

    public abstract PublicKey getPublicKey();

    /** Written as its encoding, which any provider can read back. */
    protected Object writeReplace() throws ObjectStreamException {
        try {
            return new CertificateRep(type, getEncoded());
        } catch (CertificateException e) {
            throw new NotSerializableException(type + ": " + e.getMessage());
        }
    }

    protected static class CertificateRep implements Serializable {
        private static final long serialVersionUID = -8563758940495660020L;

        private String type;
        private byte[] data;

        protected CertificateRep(String type, byte[] data) {
            this.type = type;
            this.data = data;
        }

        protected Object readResolve() throws ObjectStreamException {
            try {
                return CertificateFactory.getInstance(type).generateCertificate(new ByteArrayInputStream(data));
            } catch (CertificateException e) {
                throw new NotSerializableException(type + ": " + e.getMessage());
            }
        }
    }
}
