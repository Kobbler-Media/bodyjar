package java.security;

import java.security.cert.Certificate;
import java.security.cert.X509Certificate;
import java.security.spec.AlgorithmParameterSpec;

public abstract class Signature extends SignatureSpi {
    protected static final int UNINITIALIZED = 0;
    protected static final int SIGN = 2;
    protected static final int VERIFY = 3;

    private static final int DIGITAL_SIGNATURE = 0;

    protected int state = UNINITIALIZED;
    private final String algorithm;
    private Provider provider;

    protected Signature(String algorithm) {
        this.algorithm = algorithm;
    }

    private static Signature of(Engine engine, String algorithm) throws NoSuchAlgorithmException {
        if (!(engine.spi instanceof Signature)) {
            throw new NoSuchAlgorithmException(algorithm + " Signature not available");
        }
        Signature found = (Signature) engine.spi;
        found.provider = engine.provider;
        return found;
    }

    public static Signature getInstance(String algorithm) throws NoSuchAlgorithmException {
        return of(Engine.find("Signature", algorithm), algorithm);
    }

    public static Signature getInstance(String algorithm, String provider)
            throws NoSuchAlgorithmException, NoSuchProviderException {
        return of(Engine.find("Signature", algorithm, Engine.provider(provider)), algorithm);
    }

    public static Signature getInstance(String algorithm, Provider provider) throws NoSuchAlgorithmException {
        return of(Engine.find("Signature", algorithm, provider), algorithm);
    }

    public final Provider getProvider() {
        return provider;
    }

    public final String getAlgorithm() {
        return algorithm;
    }

    public final void initVerify(PublicKey key) throws InvalidKeyException {
        engineInitVerify(key);
        state = VERIFY;
    }

    public final void initVerify(Certificate certificate) throws InvalidKeyException {
        if (certificate instanceof X509Certificate) {
            boolean[] usage = ((X509Certificate) certificate).getKeyUsage();
            if (usage != null && !usage[DIGITAL_SIGNATURE] && ((X509Certificate) certificate)
                    .getCriticalExtensionOIDs().contains("2.5.29.15")) {
                throw new InvalidKeyException("Wrong key usage");
            }
        }
        initVerify(certificate.getPublicKey());
    }

    public final void initSign(PrivateKey key) throws InvalidKeyException {
        engineInitSign(key);
        state = SIGN;
    }

    public final void initSign(PrivateKey key, SecureRandom random) throws InvalidKeyException {
        engineInitSign(key, random);
        state = SIGN;
    }

    private void require(boolean ready, String purpose) throws SignatureException {
        if (!ready) {
            throw new SignatureException("object not initialized for " + purpose);
        }
    }

    public final byte[] sign() throws SignatureException {
        require(state == SIGN, "signing");
        return engineSign();
    }

    public final int sign(byte[] out, int offset, int len) throws SignatureException {
        if (out == null || offset < 0 || len < 0 || out.length - offset < len) {
            throw new IllegalArgumentException("Output buffer too small for specified offset and length");
        }
        require(state == SIGN, "signing");
        return engineSign(out, offset, len);
    }

    public final boolean verify(byte[] signature) throws SignatureException {
        require(state == VERIFY, "verification");
        return engineVerify(signature);
    }

    public final boolean verify(byte[] signature, int offset, int length) throws SignatureException {
        if (signature == null || offset < 0 || length < 0 || signature.length - offset < length) {
            throw new IllegalArgumentException("signature too small for specified offset and length");
        }
        require(state == VERIFY, "verification");
        return engineVerify(signature, offset, length);
    }

    public final void update(byte b) throws SignatureException {
        require(state != UNINITIALIZED, "signature or verification");
        engineUpdate(b);
    }

    public final void update(byte[] data) throws SignatureException {
        update(data, 0, data.length);
    }

    public final void update(byte[] data, int off, int len) throws SignatureException {
        require(state != UNINITIALIZED, "signature or verification");
        if (off < 0 || len < 0 || data.length - off < len) {
            throw new IllegalArgumentException("data too small for specified offset and length");
        }
        engineUpdate(data, off, len);
    }

    public final void setParameter(String param, Object value) throws InvalidParameterException {
        engineSetParameter(param, value);
    }

    public final void setParameter(AlgorithmParameterSpec params) throws InvalidAlgorithmParameterException {
        engineSetParameter(params);
    }

    public final AlgorithmParameters getParameters() {
        return engineGetParameters();
    }

    public final Object getParameter(String param) throws InvalidParameterException {
        return engineGetParameter(param);
    }

    public String toString() {
        return "Signature object: " + algorithm + (state == UNINITIALIZED ? "<not initialized>"
                : state == VERIFY ? "<initialized for verifying>" : "<initialized for signing>");
    }

    public Object clone() {
        return super.clone();
    }
}
