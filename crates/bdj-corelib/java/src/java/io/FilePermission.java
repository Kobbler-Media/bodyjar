package java.io;

import java.security.Permission;

public final class FilePermission extends Permission implements Serializable {
    private final String actions;

    public FilePermission(String path, String actions) {
        super(path);
        if (path == null) {
            throw new NullPointerException("name can't be null");
        }
        this.actions = canonical(actions);
    }

    private static String canonical(String actions) {
        String[] known = {"read", "write", "execute", "delete"};
        String given = actions == null ? "" : actions.toLowerCase();
        boolean[] granted = new boolean[known.length];
        for (int from = 0; from <= given.length();) {
            int comma = given.indexOf(',', from);
            int end = comma < 0 ? given.length() : comma;
            String action = given.substring(from, end).trim();
            int i = 0;
            while (i < known.length && !known[i].equals(action)) {
                i++;
            }
            if (i == known.length) {
                throw new IllegalArgumentException("invalid permission: " + actions);
            }
            granted[i] = true;
            from = end + 1;
        }
        StringBuffer out = new StringBuffer();
        for (int i = 0; i < known.length; i++) {
            if (granted[i]) {
                out.append(out.length() == 0 ? "" : ",").append(known[i]);
            }
        }
        return out.toString();
    }

    public String getActions() {
        return actions;
    }

    public boolean implies(Permission p) {
        if (!(p instanceof FilePermission)) {
            return false;
        }
        FilePermission other = (FilePermission) p;
        for (int from = 0; from < other.actions.length();) {
            int comma = other.actions.indexOf(',', from);
            int end = comma < 0 ? other.actions.length() : comma;
            if (("," + actions + ",").indexOf("," + other.actions.substring(from, end) + ",") < 0) {
                return false;
            }
            from = end + 1;
        }
        return impliesPath(other.getName());
    }

    /** {@code dir/*} covers a directory's own files, {@code dir/-} everything below it. */
    private boolean impliesPath(String path) {
        String mine = getName();
        if (mine.equals("<<ALL FILES>>") || mine.equals(path)) {
            return true;
        }
        boolean deep = mine.endsWith("/-") || mine.equals("-");
        if (!deep && !mine.endsWith("/*") && !mine.equals("*")) {
            return false;
        }
        String dir = mine.substring(0, mine.length() - 1);
        if (!path.startsWith(dir) || path.length() == dir.length()) {
            return false;
        }
        String rest = path.substring(dir.length());
        return deep || rest.indexOf('/') < 0 && !rest.equals("-");
    }

    public boolean equals(Object o) {
        return o instanceof FilePermission
                && getName().equals(((FilePermission) o).getName())
                && actions.equals(((FilePermission) o).actions);
    }

    public int hashCode() {
        return getName().hashCode();
    }
}
