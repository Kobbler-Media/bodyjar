package java.security;

import java.security.spec.InvalidKeySpecException;
import java.security.spec.KeySpec;

public class KeyFactory {
    private final KeyFactorySpi spi;
    private final Provider provider;
    private final String algorithm;

    protected KeyFactory(KeyFactorySpi spi, Provider provider, String algorithm) {
        this.spi = spi;
        this.provider = provider;
        this.algorithm = algorithm;
    }

    private static KeyFactory of(Engine engine, String algorithm) {
        return new KeyFactory((KeyFactorySpi) engine.spi, engine.provider, algorithm);
    }

    public static KeyFactory getInstance(String algorithm) throws NoSuchAlgorithmException {
        return of(Engine.find("KeyFactory", algorithm), algorithm);
    }

    public static KeyFactory getInstance(String algorithm, String provider)
            throws NoSuchAlgorithmException, NoSuchProviderException {
        return of(Engine.find("KeyFactory", algorithm, Engine.provider(provider)), algorithm);
    }

    public static KeyFactory getInstance(String algorithm, Provider provider) throws NoSuchAlgorithmException {
        return of(Engine.find("KeyFactory", algorithm, provider), algorithm);
    }

    public final Provider getProvider() {
        return provider;
    }

    public final String getAlgorithm() {
        return algorithm;
    }

    public final PublicKey generatePublic(KeySpec spec) throws InvalidKeySpecException {
        return spi.engineGeneratePublic(spec);
    }

    public final PrivateKey generatePrivate(KeySpec spec) throws InvalidKeySpecException {
        return spi.engineGeneratePrivate(spec);
    }

    public final KeySpec getKeySpec(Key key, Class spec) throws InvalidKeySpecException {
        return spi.engineGetKeySpec(key, spec);
    }

    public final Key translateKey(Key key) throws InvalidKeyException {
        return spi.engineTranslateKey(key);
    }
}
