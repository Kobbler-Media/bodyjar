package java.security.cert;

import java.io.IOException;
import java.math.BigInteger;
import java.security.Der;
import java.security.InvalidKeyException;
import java.security.KeyFactory;
import java.security.NoSuchAlgorithmException;
import java.security.NoSuchProviderException;
import java.security.Principal;
import java.security.PublicKey;
import java.security.Signature;
import java.security.SignatureException;
import java.security.spec.InvalidKeySpecException;
import java.security.spec.X509EncodedKeySpec;
import java.util.Collection;
import java.util.Date;
import java.util.List;
import java.util.Set;
import javax.security.auth.x500.X500Principal;

/** A certificate read from its encoding. */
final class DerCertificate extends X509Certificate {
    private static final String[] SIGNATURES = {
        "1.2.840.113549.1.1.2", "MD2withRSA", "1.2.840.113549.1.1.4", "MD5withRSA", "1.2.840.113549.1.1.5", "SHA1withRSA",
        "1.3.14.3.2.29", "SHA1withRSA", "1.2.840.113549.1.1.14", "SHA224withRSA", "1.2.840.113549.1.1.11",
        "SHA256withRSA", "1.2.840.113549.1.1.12", "SHA384withRSA", "1.2.840.113549.1.1.13", "SHA512withRSA",
        "1.2.840.10040.4.3", "SHA1withDSA",
    };

    private final byte[] encoded;
    private final byte[] signedPart;
    private final byte[] signature;
    private final String signatureOid;
    private final byte[] signatureParams;
    private final int version;
    private final BigInteger serialNumber;
    private final X500Principal issuer;
    private final X500Principal subject;
    private final Date notBefore;
    private final Date notAfter;
    private final byte[] keyInfo;
    private final PublicKey publicKey;
    private final boolean[] issuerId;
    private final boolean[] subjectId;
    private final Extensions extensions;

    DerCertificate(byte[] encoded) throws CertificateParsingException {
        this.encoded = encoded;
        try {
            Der all = Der.of(encoded);
            Der body = all.next(Der.SEQUENCE);
            signedPart = body.encoded();
            Der algorithm = all.next(Der.SEQUENCE);
            signatureOid = algorithm.next(Der.OID).oid();
            Der params = algorithm.more() ? algorithm.next() : null;
            signatureParams = params == null || params.tag == Der.NULL ? null : params.encoded();
            signature = all.next(Der.BIT_STRING).bits();

            version = body.nextTag() == 0xa0 ? body.next().next(Der.INTEGER).integer().intValue() + 1 : 1;
            serialNumber = body.next(Der.INTEGER).integer();
            body.next(Der.SEQUENCE);
            issuer = new X500Principal(body.next(Der.SEQUENCE).encoded());
            Der validity = body.next(Der.SEQUENCE);
            notBefore = DerTime.read(validity.next());
            notAfter = DerTime.read(validity.next());
            subject = new X500Principal(body.next(Der.SEQUENCE).encoded());
            Der key = body.next(Der.SEQUENCE);
            keyInfo = key.encoded();
            publicKey = key(keyInfo, key.next(Der.SEQUENCE).next(Der.OID).oid());
            issuerId = body.nextTag() == 0x81 ? body.next().flags() : null;
            subjectId = body.nextTag() == 0x82 ? body.next().flags() : null;
            extensions = new Extensions(body.nextTag() == 0xa3 ? body.next().next(Der.SEQUENCE) : null);
        } catch (IOException e) {
            throw new CertificateParsingException("invalid certificate", e);
        } catch (IllegalArgumentException e) {
            throw new CertificateParsingException("invalid certificate", e);
        }
    }

    /** A key no provider can read still has its encoding. */
    private static PublicKey key(byte[] info, String algorithm) throws IOException {
        try {
            return KeyFactory.getInstance(algorithm).generatePublic(new X509EncodedKeySpec(info));
        } catch (NoSuchAlgorithmException e) {
            return new UnknownKey(algorithm, info);
        } catch (InvalidKeySpecException e) {
            throw new IOException("invalid public key: " + e.getMessage());
        }
    }

    static byte[] copy(byte[] bytes) {
        if (bytes == null) {
            return null;
        }
        byte[] out = new byte[bytes.length];
        System.arraycopy(bytes, 0, out, 0, out.length);
        return out;
    }

    private static boolean[] copy(boolean[] flags) {
        if (flags == null) {
            return null;
        }
        boolean[] out = new boolean[flags.length];
        System.arraycopy(flags, 0, out, 0, out.length);
        return out;
    }

    public byte[] getEncoded() {
        return copy(encoded);
    }

    public PublicKey getPublicKey() {
        return publicKey;
    }

    public void verify(PublicKey key) throws CertificateException, NoSuchAlgorithmException, InvalidKeyException,
            NoSuchProviderException, SignatureException {
        verify(key, Signature.getInstance(getSigAlgName()));
    }

    public void verify(PublicKey key, String provider) throws CertificateException, NoSuchAlgorithmException,
            InvalidKeyException, NoSuchProviderException, SignatureException {
        verify(key, Signature.getInstance(getSigAlgName(), provider));
    }

    private void verify(PublicKey key, Signature verifier) throws InvalidKeyException, SignatureException {
        verifier.initVerify(key);
        verifier.update(signedPart);
        if (!verifier.verify(signature)) {
            throw new SignatureException("Signature does not match.");
        }
    }

    public void checkValidity() throws CertificateExpiredException, CertificateNotYetValidException {
        checkValidity(new Date());
    }

    public void checkValidity(Date date) throws CertificateExpiredException, CertificateNotYetValidException {
        if (date.before(notBefore)) {
            throw new CertificateNotYetValidException("NotBefore: " + notBefore);
        }
        if (date.after(notAfter)) {
            throw new CertificateExpiredException("NotAfter: " + notAfter);
        }
    }

    public int getVersion() {
        return version;
    }

    public BigInteger getSerialNumber() {
        return serialNumber;
    }

    public Principal getIssuerDN() {
        return issuer;
    }

    public X500Principal getIssuerX500Principal() {
        return issuer;
    }

    public Principal getSubjectDN() {
        return subject;
    }

    public X500Principal getSubjectX500Principal() {
        return subject;
    }

    public Date getNotBefore() {
        return new Date(notBefore.getTime());
    }

    public Date getNotAfter() {
        return new Date(notAfter.getTime());
    }

    public byte[] getTBSCertificate() {
        return copy(signedPart);
    }

    public byte[] getSignature() {
        return copy(signature);
    }

    public String getSigAlgName() {
        for (int i = 0; i < SIGNATURES.length; i += 2) {
            if (SIGNATURES[i].equals(signatureOid)) {
                return SIGNATURES[i + 1];
            }
        }
        return signatureOid;
    }

    public String getSigAlgOID() {
        return signatureOid;
    }

    public byte[] getSigAlgParams() {
        return copy(signatureParams);
    }

    public boolean[] getIssuerUniqueID() {
        return copy(issuerId);
    }

    public boolean[] getSubjectUniqueID() {
        return copy(subjectId);
    }

    public boolean[] getKeyUsage() {
        return extensions.keyUsage();
    }

    public List getExtendedKeyUsage() throws CertificateParsingException {
        return extensions.extendedKeyUsage();
    }

    public int getBasicConstraints() {
        return extensions.basicConstraints();
    }

    public Collection getSubjectAlternativeNames() throws CertificateParsingException {
        return extensions.names("2.5.29.17");
    }

    public Collection getIssuerAlternativeNames() throws CertificateParsingException {
        return extensions.names("2.5.29.18");
    }

    public boolean hasUnsupportedCriticalExtension() {
        return extensions.hasUnsupportedCritical();
    }

    public Set getCriticalExtensionOIDs() {
        return extensions.oids(true);
    }

    public Set getNonCriticalExtensionOIDs() {
        return extensions.oids(false);
    }

    public byte[] getExtensionValue(String oid) {
        return extensions.value(oid);
    }

    public String toString() {
        return "X.509 certificate v" + version + "\n  Subject: " + subject + "\n  Issuer: " + issuer + "\n  Serial number: "
                + serialNumber.toString(16) + "\n  Valid: " + notBefore + " to " + notAfter + "\n  Signature: "
                + getSigAlgName() + "\n";
    }
}
