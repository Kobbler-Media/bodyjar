package java.security;

import java.util.Collections;
import java.util.Enumeration;
import java.util.HashSet;
import java.util.Hashtable;
import java.util.Iterator;
import java.util.Map;
import java.util.Properties;
import java.util.Set;
import java.util.Vector;

public final class Security {
    private static final Vector PROVIDERS = new Vector();
    private static final Properties SETTINGS = new Properties();

    static {
        PROVIDERS.addElement(HostProvider.sun());
        PROVIDERS.addElement(HostProvider.rsa());
    }

    private Security() {}

    /** The new provider's position from 1, or -1 if one of that name is installed. */
    public static int insertProviderAt(Provider provider, int position) {
        synchronized (PROVIDERS) {
            if (getProvider(provider.getName()) != null) {
                return -1;
            }
            int at = position < 1 || position > PROVIDERS.size() ? PROVIDERS.size() : position - 1;
            PROVIDERS.insertElementAt(provider, at);
            return at + 1;
        }
    }

    public static int addProvider(Provider provider) {
        return insertProviderAt(provider, 0);
    }

    public static void removeProvider(String name) {
        synchronized (PROVIDERS) {
            PROVIDERS.removeElement(getProvider(name));
        }
    }

    public static Provider[] getProviders() {
        synchronized (PROVIDERS) {
            Provider[] all = new Provider[PROVIDERS.size()];
            PROVIDERS.copyInto(all);
            return all;
        }
    }

    public static Provider getProvider(String name) {
        Provider[] all = getProviders();
        for (int i = 0; i < all.length; i++) {
            if (all[i].getName().equals(name)) {
                return all[i];
            }
        }
        return null;
    }

    /** Null if no provider has what {@code filter} asks for, as {@code Type.algorithm} or {@code Type.algorithm attribute:value}. */
    public static Provider[] getProviders(String filter) {
        int colon = filter.indexOf(':');
        Hashtable one = new Hashtable();
        one.put(colon < 0 ? filter : filter.substring(0, colon), colon < 0 ? "" : filter.substring(colon + 1));
        return getProviders(one);
    }

    public static Provider[] getProviders(Map filter) {
        Vector found = new Vector();
        Provider[] all = getProviders();
        for (int i = 0; i < all.length; i++) {
            boolean fits = true;
            for (Iterator keys = filter.keySet().iterator(); fits && keys.hasNext();) {
                String key = (String) keys.next();
                fits = satisfies(all[i], key.trim(), ((String) filter.get(key)).trim());
            }
            if (fits) {
                found.addElement(all[i]);
            }
        }
        return found.isEmpty() ? null : (Provider[]) found.toArray(new Provider[found.size()]);
    }

    private static boolean satisfies(Provider provider, String key, String value) {
        int dot = key.indexOf('.');
        int space = key.indexOf(' ');
        if (dot <= 0 || (space < 0) != (value.length() == 0)) {
            throw new InvalidParameterException("Invalid filter");
        }
        String type = key.substring(0, dot);
        String algorithm = key.substring(dot + 1, space < 0 ? key.length() : space);
        String property = type + "." + provider.resolved(type, algorithm);
        String have = provider.ignoringCase(space < 0 ? property : property + key.substring(space));
        return have != null && (space < 0 || have.equalsIgnoreCase(value));
    }

    public static Set getAlgorithms(String type) {
        Set names = new HashSet();
        Provider[] all = getProviders();
        for (int i = 0; type != null && i < all.length; i++) {
            for (Enumeration keys = all[i].propertyNames(); keys.hasMoreElements();) {
                String key = ((String) keys.nextElement()).toUpperCase();
                if (key.startsWith(type.toUpperCase() + ".") && key.indexOf(' ') < 0) {
                    names.add(key.substring(type.length() + 1));
                }
            }
        }
        return Collections.unmodifiableSet(names);
    }

    public static String getAlgorithmProperty(String algorithm, String property) {
        Provider[] all = getProviders();
        for (int i = 0; i < all.length; i++) {
            String value = all[i].ignoringCase("Alg." + property + "." + algorithm);
            if (value != null) {
                return value;
            }
        }
        return null;
    }

    public static String getProperty(String key) {
        return SETTINGS.getProperty(key);
    }

    public static void setProperty(String key, String value) {
        SETTINGS.put(key, value);
    }
}
