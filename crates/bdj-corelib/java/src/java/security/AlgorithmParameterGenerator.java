package java.security;

import java.security.spec.AlgorithmParameterSpec;

public class AlgorithmParameterGenerator {
    private final AlgorithmParameterGeneratorSpi spi;
    private final Provider provider;
    private final String algorithm;

    protected AlgorithmParameterGenerator(AlgorithmParameterGeneratorSpi spi, Provider provider, String algorithm) {
        this.spi = spi;
        this.provider = provider;
        this.algorithm = algorithm;
    }

    private static AlgorithmParameterGenerator of(Engine engine, String algorithm) {
        return new AlgorithmParameterGenerator((AlgorithmParameterGeneratorSpi) engine.spi, engine.provider, algorithm);
    }

    public static AlgorithmParameterGenerator getInstance(String algorithm) throws NoSuchAlgorithmException {
        return of(Engine.find("AlgorithmParameterGenerator", algorithm), algorithm);
    }

    public static AlgorithmParameterGenerator getInstance(String algorithm, String provider)
            throws NoSuchAlgorithmException, NoSuchProviderException {
        return of(Engine.find("AlgorithmParameterGenerator", algorithm, Engine.provider(provider)), algorithm);
    }

    public static AlgorithmParameterGenerator getInstance(String algorithm, Provider provider)
            throws NoSuchAlgorithmException {
        return of(Engine.find("AlgorithmParameterGenerator", algorithm, provider), algorithm);
    }

    public final Provider getProvider() {
        return provider;
    }

    public final String getAlgorithm() {
        return algorithm;
    }

    public final void init(int size) {
        spi.engineInit(size, new SecureRandom());
    }

    public final void init(int size, SecureRandom random) {
        spi.engineInit(size, random);
    }

    public final void init(AlgorithmParameterSpec spec) throws InvalidAlgorithmParameterException {
        spi.engineInit(spec, new SecureRandom());
    }

    public final void init(AlgorithmParameterSpec spec, SecureRandom random) throws InvalidAlgorithmParameterException {
        spi.engineInit(spec, random);
    }

    public final AlgorithmParameters generateParameters() {
        return spi.engineGenerateParameters();
    }
}
