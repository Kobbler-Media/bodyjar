package java.io;

import java.net.MalformedURLException;
import java.net.URL;

/** Finds what an xlet's own code refers to by name; public only because java.lang and java.util need it. */
public final class ClassResource {
    private ClassResource() {}

    /** The jar, or the directory, the current application runs from. */
    public static URL archive() {
        String home = Host.resolve("");
        int bang = home.indexOf("!/");
        try {
            return new URL("file:" + (bang < 0 ? home : home.substring(0, bang)));
        } catch (MalformedURLException e) {
            return null;
        }
    }

    /** The class as {@code loader} sees it, or null. */
    public static Class classNamed(String name, ClassLoader loader) {
        try {
            return Class.forName(name, false, loader);
        } catch (Exception e) {
            return null;
        }
    }

    /** The jar root holds the resource, unless the xlet's home inside the jar does. */
    private static String find(String path) {
        String home = Host.resolve("");
        if (!home.endsWith("/")) {
            home = home + "/";
        }
        int bang = home.indexOf("!/");
        String root = bang < 0 ? home : home.substring(0, bang + 2);
        String[] candidates = {root + path, home + path};
        for (int i = 0; i < candidates.length; i++) {
            if (Host.exists(candidates[i]) && !Host.isDirectory(candidates[i])) {
                return candidates[i];
            }
        }
        return null;
    }

    public static InputStream open(String path) {
        String found = find(path);
        try {
            return found == null ? null : new FileInputStream(found);
        } catch (IOException e) {
            return null;
        }
    }

    public static URL locate(String path) {
        String found = find(path);
        try {
            return found == null ? null : new URL("file:" + found);
        } catch (MalformedURLException e) {
            return null;
        }
    }
}
