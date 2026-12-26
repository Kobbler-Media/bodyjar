package java.security.cert;

import java.math.BigInteger;
import java.security.InvalidKeyException;
import java.security.NoSuchAlgorithmException;
import java.security.NoSuchProviderException;
import java.security.Principal;
import java.security.PublicKey;
import java.security.SignatureException;
import java.util.Arrays;
import java.util.Date;
import java.util.Set;
import javax.security.auth.x500.X500Principal;

public abstract class X509CRL extends CRL implements X509Extension {
    protected X509CRL() {
        super("X.509");
    }

    public boolean equals(Object other) {
        try {
            return this == other || other instanceof X509CRL
                    && Arrays.equals(getEncoded(), ((X509CRL) other).getEncoded());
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

    public abstract void verify(PublicKey key) throws CRLException, NoSuchAlgorithmException, InvalidKeyException,
            NoSuchProviderException, SignatureException;

    public abstract void verify(PublicKey key, String provider) throws CRLException, NoSuchAlgorithmException,
            InvalidKeyException, NoSuchProviderException, SignatureException;

    public abstract int getVersion();

    public abstract Principal getIssuerDN();

    public X500Principal getIssuerX500Principal() {
        return new X500Principal(getIssuerDN().getName());
    }

    public abstract Date getThisUpdate();

    public abstract Date getNextUpdate();

    public abstract X509CRLEntry getRevokedCertificate(BigInteger serialNumber);

    public X509CRLEntry getRevokedCertificate(X509Certificate certificate) {
        return certificate.getIssuerX500Principal().equals(getIssuerX500Principal())
                ? getRevokedCertificate(certificate.getSerialNumber()) : null;
    }

    public abstract Set getRevokedCertificates();

    public abstract byte[] getTBSCertList() throws CRLException;

    public abstract byte[] getSignature();

    public abstract String getSigAlgName();

    public abstract String getSigAlgOID();

    public abstract byte[] getSigAlgParams();}
