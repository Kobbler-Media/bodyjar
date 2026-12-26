package java.security;

import java.util.Random;

public class SecureRandom extends Random {
    private final SecureRandomSpi spi;
    private final Provider provider;
    private final String algorithm;

    public SecureRandom() {
        this(new HostRandom(), Security.getProvider("SUN"), "NativePRNG");
    }

    public SecureRandom(byte[] seed) {
        this(new DigestRandom(), Security.getProvider("SUN"), "SHA1PRNG");
        setSeed(seed);
    }

    protected SecureRandom(SecureRandomSpi spi, Provider provider) {
        this(spi, provider, "unknown");
    }

    private SecureRandom(SecureRandomSpi spi, Provider provider, String algorithm) {
        super(0);
        this.spi = spi;
        this.provider = provider;
        this.algorithm = algorithm;
    }

    private static SecureRandom of(Engine engine, String algorithm) {
        return new SecureRandom((SecureRandomSpi) engine.spi, engine.provider, algorithm);
    }

    public static SecureRandom getInstance(String algorithm) throws NoSuchAlgorithmException {
        return of(Engine.find("SecureRandom", algorithm), algorithm);
    }

    public static SecureRandom getInstance(String algorithm, String provider)
            throws NoSuchAlgorithmException, NoSuchProviderException {
        return of(Engine.find("SecureRandom", algorithm, Engine.provider(provider)), algorithm);
    }

    public static SecureRandom getInstance(String algorithm, Provider provider) throws NoSuchAlgorithmException {
        return of(Engine.find("SecureRandom", algorithm, provider), algorithm);
    }

    public final Provider getProvider() {
        return provider;
    }

    public String getAlgorithm() {
        return algorithm;
    }

    public synchronized void setSeed(byte[] seed) {
        spi.engineSetSeed(seed);
    }

    public void setSeed(long seed) {
        // Random's constructor calls this before there is an engine.
        if (seed != 0 && spi != null) {
            byte[] bytes = new byte[8];
            for (int i = 0; i < bytes.length; i++) {
                bytes[i] = (byte) (seed >> 8 * i);
            }
            setSeed(bytes);
        }
    }

    public synchronized void nextBytes(byte[] bytes) {
        spi.engineNextBytes(bytes);
    }

    protected final int next(int numBits) {
        int count = (numBits + 7) / 8;
        byte[] bytes = new byte[count];
        nextBytes(bytes);
        int value = 0;
        for (int i = 0; i < count; i++) {
            value = value << 8 | bytes[i] & 255;
        }
        return value >>> 8 * count - numBits;
    }

    public static byte[] getSeed(int numBytes) {
        return HostRandom.bytes(numBytes);
    }

    public byte[] generateSeed(int numBytes) {
        return spi.engineGenerateSeed(numBytes);
    }
}
