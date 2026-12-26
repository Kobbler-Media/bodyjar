package java.security;

import java.util.Enumeration;
import java.util.Properties;

/** Maps {@code Type.algorithm} to class names, and {@code Alg.Alias.Type.other} to algorithms. */
public abstract class Provider extends Properties {
    private final String name;
    private final double version;
    private final String info;

    protected Provider(String name, double version, String info) {
        this.name = name;
        this.version = version;
        this.info = info;
    }

    public String getName() {
        return name;
    }

    public double getVersion() {
        return version;
    }

    public String getInfo() {
        return info;
    }

    public String toString() {
        return name + " version " + version;
    }

    /** Null if there is no such property; algorithm names match without regard to case. */
    String ignoringCase(String key) {
        for (Enumeration keys = propertyNames(); keys.hasMoreElements();) {
            String candidate = (String) keys.nextElement();
            if (candidate.equalsIgnoreCase(key)) {
                return getProperty(candidate);
            }
        }
        return null;
    }

    /** The algorithm's name in this provider's own properties. */
    final String resolved(String type, String algorithm) {
        String alias = ignoringCase("Alg.Alias." + type + "." + algorithm);
        return alias == null ? algorithm : alias;
    }

    /** A new implementation, or null if this provider has none. */
    Object implementation(String type, String algorithm) throws NoSuchAlgorithmException {
        String className = ignoringCase(type + "." + resolved(type, algorithm));
        if (className == null) {
            return null;
        }
        try {
            ClassLoader loader = getClass().getClassLoader();
            Class found = loader == null ? Class.forName(className.trim()) : loader.loadClass(className.trim());
            return found.newInstance();
        } catch (Exception e) {
            throw new NoSuchAlgorithmException("class configured for " + type + " (provider: " + name
                    + ") cannot be used", e);
        }
    }
}
