package java.security.cert;

import java.io.InputStream;
import java.security.Engine;
import java.security.NoSuchAlgorithmException;
import java.security.NoSuchProviderException;
import java.security.Provider;
import java.util.Collection;

public class CertificateFactory {
    private final CertificateFactorySpi spi;
    private final Provider provider;
    private final String type;

    protected CertificateFactory(CertificateFactorySpi spi, Provider provider, String type) {
        this.spi = spi;
        this.provider = provider;
        this.type = type;
    }

    public static final CertificateFactory getInstance(String type) throws CertificateException {
        try {
            Engine engine = Engine.find("CertificateFactory", type);
            return new CertificateFactory((CertificateFactorySpi) engine.spi, engine.provider, type);
        } catch (NoSuchAlgorithmException e) {
            throw new CertificateException(type + " not found", e);
        }
    }

    public static final CertificateFactory getInstance(String type, String provider)
            throws CertificateException, NoSuchProviderException {
        try {
            Engine engine = Engine.find("CertificateFactory", type, Engine.provider(provider));
            return new CertificateFactory((CertificateFactorySpi) engine.spi, engine.provider, type);
        } catch (NoSuchAlgorithmException e) {
            throw new CertificateException(type + " not found", e);
        }
    }

    public static final CertificateFactory getInstance(String type, Provider provider) throws CertificateException {
        try {
            Engine engine = Engine.find("CertificateFactory", type, provider);
            return new CertificateFactory((CertificateFactorySpi) engine.spi, engine.provider, type);
        } catch (NoSuchAlgorithmException e) {
            throw new CertificateException(type + " not found", e);
        }
    }

    public final Provider getProvider() {
        return provider;
    }

    public final String getType() {
        return type;
    }

    public final Certificate generateCertificate(InputStream in) throws CertificateException {
        return spi.engineGenerateCertificate(in);
    }

    public final Collection generateCertificates(InputStream in) throws CertificateException {
        return spi.engineGenerateCertificates(in);
    }

    public final CRL generateCRL(InputStream in) throws CRLException {
        return spi.engineGenerateCRL(in);
    }

    public final Collection generateCRLs(InputStream in) throws CRLException {
        return spi.engineGenerateCRLs(in);
    }
}
