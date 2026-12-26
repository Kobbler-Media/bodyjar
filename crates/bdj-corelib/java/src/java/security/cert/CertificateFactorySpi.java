package java.security.cert;

import java.io.InputStream;
import java.util.Collection;

public abstract class CertificateFactorySpi {
    public abstract Certificate engineGenerateCertificate(InputStream in) throws CertificateException;

    public abstract Collection engineGenerateCertificates(InputStream in) throws CertificateException;

    public abstract CRL engineGenerateCRL(InputStream in) throws CRLException;

    public abstract Collection engineGenerateCRLs(InputStream in) throws CRLException;
}
