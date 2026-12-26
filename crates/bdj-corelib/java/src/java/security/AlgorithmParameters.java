package java.security;

import java.io.IOException;
import java.security.spec.AlgorithmParameterSpec;
import java.security.spec.InvalidParameterSpecException;

public class AlgorithmParameters {
    private final AlgorithmParametersSpi spi;
    private final Provider provider;
    private final String algorithm;

    protected AlgorithmParameters(AlgorithmParametersSpi spi, Provider provider, String algorithm) {
        this.spi = spi;
        this.provider = provider;
        this.algorithm = algorithm;
    }

    private static AlgorithmParameters of(Engine engine, String algorithm) {
        return new AlgorithmParameters((AlgorithmParametersSpi) engine.spi, engine.provider, algorithm);
    }

    public static AlgorithmParameters getInstance(String algorithm) throws NoSuchAlgorithmException {
        return of(Engine.find("AlgorithmParameters", algorithm), algorithm);
    }

    public static AlgorithmParameters getInstance(String algorithm, String provider)
            throws NoSuchAlgorithmException, NoSuchProviderException {
        return of(Engine.find("AlgorithmParameters", algorithm, Engine.provider(provider)), algorithm);
    }

    public static AlgorithmParameters getInstance(String algorithm, Provider provider)
            throws NoSuchAlgorithmException {
        return of(Engine.find("AlgorithmParameters", algorithm, provider), algorithm);
    }

    public final Provider getProvider() {
        return provider;
    }

    public final String getAlgorithm() {
        return algorithm;
    }

    public final void init(AlgorithmParameterSpec spec) throws InvalidParameterSpecException {
        spi.engineInit(spec);
    }

    public final void init(byte[] params) throws IOException {
        spi.engineInit(params);
    }

    public final void init(byte[] params, String format) throws IOException {
        spi.engineInit(params, format);
    }

    public final AlgorithmParameterSpec getParameterSpec(Class spec) throws InvalidParameterSpecException {
        return spi.engineGetParameterSpec(spec);
    }

    public final byte[] getEncoded() throws IOException {
        return spi.engineGetEncoded();
    }

    public final byte[] getEncoded(String format) throws IOException {
        return spi.engineGetEncoded(format);
    }

    public final String toString() {
        return spi.engineToString();
    }
}
