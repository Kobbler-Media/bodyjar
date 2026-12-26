package java.security;

import java.security.spec.AlgorithmParameterSpec;

/** The runtime has no generator of its own; a disc's provider may bring one. */
public abstract class KeyPairGenerator extends KeyPairGeneratorSpi {
    private final String algorithm;
    private Provider provider;

    protected KeyPairGenerator(String algorithm) {
        this.algorithm = algorithm;
    }

    private static KeyPairGenerator of(Engine engine, String algorithm) throws NoSuchAlgorithmException {
        if (!(engine.spi instanceof KeyPairGenerator)) {
            throw new NoSuchAlgorithmException(algorithm + " KeyPairGenerator not available");
        }
        KeyPairGenerator found = (KeyPairGenerator) engine.spi;
        found.provider = engine.provider;
        return found;
    }

    public static KeyPairGenerator getInstance(String algorithm) throws NoSuchAlgorithmException {
        return of(Engine.find("KeyPairGenerator", algorithm), algorithm);
    }

    public static KeyPairGenerator getInstance(String algorithm, String provider)
            throws NoSuchAlgorithmException, NoSuchProviderException {
        return of(Engine.find("KeyPairGenerator", algorithm, Engine.provider(provider)), algorithm);
    }

    public static KeyPairGenerator getInstance(String algorithm, Provider provider) throws NoSuchAlgorithmException {
        return of(Engine.find("KeyPairGenerator", algorithm, provider), algorithm);
    }

    public final Provider getProvider() {
        return provider;
    }

    public String getAlgorithm() {
        return algorithm;
    }

    public void initialize(int keysize) {
        initialize(keysize, new SecureRandom());
    }

    public void initialize(int keysize, SecureRandom random) {}

    public void initialize(AlgorithmParameterSpec params) throws InvalidAlgorithmParameterException {
        initialize(params, new SecureRandom());
    }

    public void initialize(AlgorithmParameterSpec params, SecureRandom random)
            throws InvalidAlgorithmParameterException {}

    public final KeyPair genKeyPair() {
        return generateKeyPair();
    }

    public KeyPair generateKeyPair() {
        return null;
    }
}
