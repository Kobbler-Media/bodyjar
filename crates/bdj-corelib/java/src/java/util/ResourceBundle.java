package java.util;

import java.io.ClassResource;
import java.io.IOException;
import java.io.InputStream;

public abstract class ResourceBundle {
    /** Each application's bundles, by thread group: two applications may use the same names. */
    private static final Map CACHES = new WeakHashMap();

    protected ResourceBundle parent;
    private Locale locale;

    public ResourceBundle() {}

    public static ResourceBundle getBundle(String baseName) {
        return getBundle(baseName, Locale.getDefault());
    }

    public static ResourceBundle getBundle(String baseName, Locale locale) {
        return find(baseName, locale, null);
    }

    public static ResourceBundle getBundle(String baseName, Locale locale, ClassLoader loader) {
        if (loader == null) {
            throw new NullPointerException();
        }
        return find(baseName, locale, loader);
    }

    /** From {@code loader}, or for null from the running application. */
    private static ResourceBundle find(String baseName, Locale locale, ClassLoader loader) {
        if (baseName == null) {
            throw new NullPointerException();
        }
        String wanted = baseName + suffix(locale, 3);
        String fallback = suffix(Locale.getDefault(), 3);
        Map cache = cache();
        Object key = Arrays.asList(new Object[] {wanted, fallback, loader});
        ResourceBundle found = (ResourceBundle) cache.get(key);
        if (found == null) {
            found = search(baseName, locale, loader);
            if (found == null) {
                found = search(baseName, Locale.getDefault(), loader);
            }
            if (found == null) {
                found = load(baseName, new Locale("", ""), 0, loader);
            }
            if (found == null) {
                throw new MissingResourceException(
                        "Can't find bundle for base name " + baseName + ", locale " + locale, wanted, "");
            }
            cache.put(key, found);
        }
        return found;
    }

    private static Map cache() {
        Object owner = Thread.currentThread().getThreadGroup();
        synchronized (CACHES) {
            Map cache = (Map) CACHES.get(owner);
            if (cache == null) {
                cache = new Hashtable();
                CACHES.put(owner, cache);
            }
            return cache;
        }
    }

    /** The most specific bundle for the locale itself, over the less specific ones. */
    private static ResourceBundle search(String baseName, Locale locale, ClassLoader loader) {
        ResourceBundle best = null;
        ResourceBundle last = null;
        for (int parts = 3; parts > 0; parts--) {
            if (suffix(locale, parts).equals(suffix(locale, parts - 1))) {
                continue;
            }
            ResourceBundle b = load(baseName, locale, parts, loader);
            if (b == null) {
                continue;
            }
            if (best == null) {
                best = b;
            } else {
                last.setParent(b);
            }
            last = b;
        }
        if (last != null) {
            last.setParent(load(baseName, new Locale("", ""), 0, loader));
        }
        return best;
    }

    /** The first {@code parts} of language, country and variant, as bundle names carry them. */
    private static String suffix(Locale l, int parts) {
        String language = parts > 0 ? l.getLanguage() : "";
        String country = parts > 1 ? l.getCountry() : "";
        String variant = parts > 2 ? l.getVariant() : "";
        String out = "";
        if (variant.length() > 0) {
            out = "_" + variant;
        }
        if (out.length() > 0 || country.length() > 0) {
            out = "_" + country + out;
        }
        if (out.length() > 0 || language.length() > 0) {
            out = "_" + language + out;
        }
        return out;
    }

    private static ResourceBundle load(String baseName, Locale l, int parts, ClassLoader loader) {
        String name = baseName + suffix(l, parts);
        ResourceBundle b = instantiate(ClassResource.classNamed(
                name, loader == null ? Thread.currentThread().getContextClassLoader() : loader));
        if (b == null) {
            b = read(name, loader);
        }
        if (b != null) {
            b.locale = new Locale(l.getLanguage(), parts > 1 ? l.getCountry() : "", parts > 2 ? l.getVariant() : "");
        }
        return b;
    }

    private static ResourceBundle instantiate(Class c) {
        if (c == null || !ResourceBundle.class.isAssignableFrom(c)) {
            return null;
        }
        try {
            return (ResourceBundle) c.newInstance();
        } catch (Exception e) {
            return null;
        }
    }

    private static ResourceBundle read(String name, ClassLoader loader) {
        String file = name.replace('.', '/') + ".properties";
        InputStream in = loader == null ? ClassResource.open(file) : loader.getResourceAsStream(file);
        if (in == null) {
            return null;
        }
        try {
            try {
                return new PropertyResourceBundle(in);
            } finally {
                in.close();
            }
        } catch (IOException e) {
            return null;
        }
    }

    public Locale getLocale() {
        return locale;
    }

    protected void setParent(ResourceBundle parent) {
        this.parent = parent;
    }

    protected abstract Object handleGetObject(String key);

    public abstract Enumeration getKeys();

    private Object lookUp(String key) {
        for (ResourceBundle b = this; b != null; b = b.parent) {
            Object o = b.handleGetObject(key);
            if (o != null) {
                return o;
            }
        }
        return null;
    }

    public final Object getObject(String key) {
        Object o = lookUp(key);
        if (o == null) {
            ResourceBundle last = this;
            while (last.parent != null) {
                last = last.parent;
            }
            String name = last.getClass().getName();
            throw new MissingResourceException("Can't find resource for bundle " + name + ", key " + key, name, key);
        }
        return o;
    }

    public final String getString(String key) {
        return (String) getObject(key);
    }

    public final String[] getStringArray(String key) {
        return (String[]) getObject(key);
    }

    public boolean containsKey(String key) {
        if (key == null) {
            throw new NullPointerException();
        }
        return lookUp(key) != null;
    }

    public Set keySet() {
        Set keys = new HashSet(handleKeySet());
        if (parent != null) {
            keys.addAll(parent.keySet());
        }
        return keys;
    }

    protected Set handleKeySet() {
        Set own = new HashSet();
        for (Enumeration e = getKeys(); e.hasMoreElements();) {
            String key = (String) e.nextElement();
            if (handleGetObject(key) != null) {
                own.add(key);
            }
        }
        return own;
    }
}
