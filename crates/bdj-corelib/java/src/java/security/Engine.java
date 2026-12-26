package java.security;

/** An implementation and the provider it came from; public only because java.security.cert needs it. */
public final class Engine {
    public final Object spi;
    public final Provider provider;

    private Engine(Object spi, Provider provider) {
        this.spi = spi;
        this.provider = provider;
    }

    /** The first provider's that has one. */
    public static Engine find(String type, String algorithm) throws NoSuchAlgorithmException {
        Provider[] all = Security.getProviders();
        for (int i = 0; i < all.length; i++) {
            Object spi = all[i].implementation(type, algorithm);
            if (spi != null) {
                return new Engine(spi, all[i]);
            }
        }
        throw new NoSuchAlgorithmException(algorithm + " " + type + " not available");
    }

    public static Engine find(String type, String algorithm, Provider provider) throws NoSuchAlgorithmException {
        if (provider == null) {
            throw new IllegalArgumentException("missing provider");
        }
        Object spi = provider.implementation(type, algorithm);
        if (spi == null) {
            throw new NoSuchAlgorithmException(
                    "no such algorithm: " + algorithm + " for provider " + provider.getName());
        }
        return new Engine(spi, provider);
    }

    public static Provider provider(String name) throws NoSuchProviderException {
        if (name == null || name.length() == 0) {
            throw new IllegalArgumentException("missing provider");
        }
        Provider found = Security.getProvider(name);
        if (found == null) {
            throw new NoSuchProviderException("no such provider: " + name);
        }
        return found;
    }
}
