package java.security.cert;

import java.util.Set;

public interface X509Extension {
    boolean hasUnsupportedCriticalExtension();

    Set getCriticalExtensionOIDs();

    Set getNonCriticalExtensionOIDs();

    byte[] getExtensionValue(String oid);
}
