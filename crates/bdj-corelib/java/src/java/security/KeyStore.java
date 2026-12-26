package java.security;

import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.security.cert.Certificate;
import java.security.cert.CertificateException;
import java.util.Date;
import java.util.Enumeration;

/** The runtime has no key store type of its own; a disc's provider may bring one. */
public class KeyStore {
    private final KeyStoreSpi spi;
    private final Provider provider;
    private final String type;
    private boolean loaded;

    protected KeyStore(KeyStoreSpi spi, Provider provider, String type) {
        this.spi = spi;
        this.provider = provider;
        this.type = type;
    }

    public static KeyStore getInstance(String type) throws KeyStoreException {
        try {
            Engine engine = Engine.find("KeyStore", type);
            return new KeyStore((KeyStoreSpi) engine.spi, engine.provider, type);
        } catch (NoSuchAlgorithmException e) {
            throw new KeyStoreException(type + " not found", e);
        }
    }

    public static KeyStore getInstance(String type, String provider) throws KeyStoreException, NoSuchProviderException {
        try {
            Engine engine = Engine.find("KeyStore", type, Engine.provider(provider));
            return new KeyStore((KeyStoreSpi) engine.spi, engine.provider, type);
        } catch (NoSuchAlgorithmException e) {
            throw new KeyStoreException(type + " not found", e);
        }
    }

    public static KeyStore getInstance(String type, Provider provider) throws KeyStoreException {
        try {
            Engine engine = Engine.find("KeyStore", type, provider);
            return new KeyStore((KeyStoreSpi) engine.spi, engine.provider, type);
        } catch (NoSuchAlgorithmException e) {
            throw new KeyStoreException(type + " not found", e);
        }
    }

    public static final String getDefaultType() {
        String type = Security.getProperty("keystore.type");
        return type == null ? "jks" : type;
    }

    public final Provider getProvider() {
        return provider;
    }

    public final String getType() {
        return type;
    }

    private KeyStoreSpi loaded() throws KeyStoreException {
        if (!loaded) {
            throw new KeyStoreException("Uninitialized keystore");
        }
        return spi;
    }

    public final void load(InputStream in, char[] password)
            throws IOException, NoSuchAlgorithmException, CertificateException {
        spi.engineLoad(in, password);
        loaded = true;
    }

    public final Key getKey(String alias, char[] password)
            throws KeyStoreException, NoSuchAlgorithmException, UnrecoverableKeyException {
        return loaded().engineGetKey(alias, password);
    }

    public final Certificate[] getCertificateChain(String alias) throws KeyStoreException {
        return loaded().engineGetCertificateChain(alias);
    }

    public final Certificate getCertificate(String alias) throws KeyStoreException {
        return loaded().engineGetCertificate(alias);
    }

    public final Date getCreationDate(String alias) throws KeyStoreException {
        return loaded().engineGetCreationDate(alias);
    }

    public final void setKeyEntry(String alias, Key key, char[] password, Certificate[] chain)
            throws KeyStoreException {
        loaded().engineSetKeyEntry(alias, key, password, chain);
    }

    public final void setKeyEntry(String alias, byte[] key, Certificate[] chain) throws KeyStoreException {
        loaded().engineSetKeyEntry(alias, key, chain);
    }

    public final void setCertificateEntry(String alias, Certificate certificate) throws KeyStoreException {
        loaded().engineSetCertificateEntry(alias, certificate);
    }

    public final void deleteEntry(String alias) throws KeyStoreException {
        loaded().engineDeleteEntry(alias);
    }

    public final Enumeration aliases() throws KeyStoreException {
        return loaded().engineAliases();
    }

    public final boolean containsAlias(String alias) throws KeyStoreException {
        return loaded().engineContainsAlias(alias);
    }

    public final int size() throws KeyStoreException {
        return loaded().engineSize();
    }

    public final boolean isKeyEntry(String alias) throws KeyStoreException {
        return loaded().engineIsKeyEntry(alias);
    }

    public final boolean isCertificateEntry(String alias) throws KeyStoreException {
        return loaded().engineIsCertificateEntry(alias);
    }

    public final String getCertificateAlias(Certificate certificate) throws KeyStoreException {
        return loaded().engineGetCertificateAlias(certificate);
    }

    public final void store(OutputStream out, char[] password)
            throws KeyStoreException, IOException, NoSuchAlgorithmException, CertificateException {
        loaded().engineStore(out, password);
    }
}
