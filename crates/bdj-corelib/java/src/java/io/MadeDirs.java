package java.io;

import java.util.Enumeration;
import java.util.Hashtable;
import java.util.Vector;

/**
 * Directories that exist without holding a file. The machine's filesystem only knows a directory
 * through the files below it, so mkdir and "last file deleted" are tracked here.
 */
final class MadeDirs {
    private static final Hashtable DIRS = new Hashtable();

    private MadeDirs() {}

    static boolean contains(String path) {
        return DIRS.containsKey(path);
    }

    static void add(String path) {
        DIRS.put(path, path);
    }

    static boolean remove(String path) {
        return DIRS.remove(path) != null;
    }

    static void addChildren(String dir, Vector names) {
        String prefix = dir.endsWith("/") ? dir : dir + "/";
        for (Enumeration e = DIRS.keys(); e.hasMoreElements();) {
            String path = (String) e.nextElement();
            if (path.length() > prefix.length() && path.startsWith(prefix)) {
                String rest = path.substring(prefix.length());
                int slash = rest.indexOf('/');
                String name = slash < 0 ? rest : rest.substring(0, slash);
                if (!names.contains(name)) {
                    names.addElement(name);
                }
            }
        }
    }
}
