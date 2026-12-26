package java.io;

import java.net.MalformedURLException;
import java.net.URI;
import java.net.URISyntaxException;
import java.net.URL;
import java.util.Vector;

public class File implements Serializable, Comparable {
    // Not constants, or compilers would copy them into applications.
    public static final char separatorChar = "/".charAt(0);
    public static final String separator = String.valueOf(separatorChar);
    public static final char pathSeparatorChar = ":".charAt(0);
    public static final String pathSeparator = String.valueOf(pathSeparatorChar);

    private static int temporary;

    private final String path;

    public File(String pathname) {
        path = normalize(pathname);
    }

    public File(String parent, String child) {
        String name = normalize(child);
        path = parent == null ? name : join(parent.length() == 0 ? "/" : normalize(parent), name);
    }

    public File(URI uri) {
        this(path(uri));
    }

    private static String path(URI uri) {
        String path = uri.getPath();
        String wrong = !uri.isAbsolute() ? "URI is not absolute"
                : uri.isOpaque() ? "URI is not hierarchical"
                : !"file".equalsIgnoreCase(uri.getScheme()) ? "URI scheme is not \"file\""
                : uri.getRawAuthority() != null ? "URI has an authority component"
                : uri.getRawFragment() != null ? "URI has a fragment component"
                : uri.getRawQuery() != null ? "URI has a query component"
                : path.length() == 0 ? "URI path component is empty"
                : null;
        if (wrong != null) {
            throw new IllegalArgumentException(wrong);
        }
        return path;
    }

    public File(File parent, String child) {
        this(parent == null ? null : parent.path, child);
    }

    private static String normalize(String p) {
        int length = p.length();
        while (length > 1 && p.charAt(length - 1) == '/') {
            length--;
        }
        if (length == p.length() && p.indexOf("//") < 0) {
            return p;
        }
        StringBuffer out = new StringBuffer(length);
        for (int i = 0; i < length; i++) {
            char c = p.charAt(i);
            if (c != '/' || i == 0 || p.charAt(i - 1) != '/') {
                out.append(c);
            }
        }
        return out.toString();
    }

    private static String join(String parent, String child) {
        if (child.length() == 0 || child.equals("/")) {
            return parent;
        }
        if (child.charAt(0) == '/') {
            return parent.equals("/") ? child : parent + child;
        }
        return parent.equals("/") ? parent + child : parent + "/" + child;
    }

    private String resolved() {
        return getAbsolutePath();
    }

    public String getName() {
        return path.substring(path.lastIndexOf('/') + 1);
    }

    public String getParent() {
        int slash = path.lastIndexOf('/');
        if (slash > 0) {
            return path.substring(0, slash);
        }
        return slash == 0 && path.length() > 1 ? "/" : null;
    }

    public File getParentFile() {
        String parent = getParent();
        return parent == null ? null : new File(parent);
    }

    public String getPath() {
        return path;
    }

    public boolean isAbsolute() {
        return path.startsWith("/");
    }

    public String getAbsolutePath() {
        if (isAbsolute()) {
            return path;
        }
        String full = normalize(Host.resolve(path));
        return full.startsWith("/") ? full : "/" + full;
    }

    public File getAbsoluteFile() {
        return new File(getAbsolutePath());
    }

    public String getCanonicalPath() throws IOException {
        Vector parts = new Vector();
        String rest = getAbsolutePath();
        while (rest.length() > 0) {
            int slash = rest.indexOf('/');
            String part = slash < 0 ? rest : rest.substring(0, slash);
            rest = slash < 0 ? "" : rest.substring(slash + 1);
            if (part.equals("..")) {
                if (!parts.isEmpty()) {
                    parts.removeElementAt(parts.size() - 1);
                }
            } else if (part.length() > 0 && !part.equals(".")) {
                parts.addElement(part);
            }
        }
        StringBuffer out = new StringBuffer();
        for (int i = 0; i < parts.size(); i++) {
            out.append('/').append((String) parts.elementAt(i));
        }
        return out.length() == 0 ? "/" : out.toString();
    }

    public File getCanonicalFile() throws IOException {
        return new File(getCanonicalPath());
    }

    public URL toURL() throws MalformedURLException {
        String full = getAbsolutePath();
        return new URL("file", "", isDirectory() && !full.endsWith("/") ? full + "/" : full);
    }

    public URI toURI() {
        String full = getAbsolutePath();
        try {
            return new URI("file", null, isDirectory() && !full.endsWith("/") ? full + "/" : full, null);
        } catch (URISyntaxException e) {
            throw new InternalError(e.toString());
        }
    }

    public static File[] listRoots() {
        return new File[] {new File("/")};
    }

    public static File createTempFile(String prefix, String suffix) throws IOException {
        return createTempFile(prefix, suffix, null);
    }

    public static File createTempFile(String prefix, String suffix, File directory) throws IOException {
        if (prefix.length() < 3) {
            throw new IllegalArgumentException("Prefix string too short");
        }
        String in = directory == null ? System.getProperty("java.io.tmpdir") : directory.getPath();
        while (true) {
            int number;
            synchronized (File.class) {
                number = ++temporary;
            }
            File f = new File(in, prefix + System.currentTimeMillis() + number + (suffix == null ? ".tmp" : suffix));
            if (f.createNewFile()) {
                return f;
            }
        }
    }

    /** An application has no exit of its own, so the file stays. */
    public void deleteOnExit() {}

    /** Refused: the filesystem keeps no timestamps. */
    public boolean setLastModified(long time) {
        if (time < 0) {
            throw new IllegalArgumentException("Negative time");
        }
        return false;
    }

    /** Refused: the filesystem keeps no permissions. */
    public boolean setReadOnly() {
        return false;
    }

    public boolean exists() {
        String p = resolved();
        return Host.exists(p) || MadeDirs.contains(p);
    }

    public boolean isDirectory() {
        String p = resolved();
        return Host.isDirectory(p) || MadeDirs.contains(p);
    }

    public boolean isFile() {
        String p = resolved();
        return Host.exists(p) && !Host.isDirectory(p);
    }

    public boolean isHidden() {
        return getName().startsWith(".");
    }

    public boolean canRead() {
        return exists();
    }

    public boolean canWrite() {
        return exists() && Host.writable(resolved());
    }

    /** Always 0, the JDK's "unknown": the filesystem keeps no timestamps. */
    public long lastModified() {
        return 0;
    }

    public long length() {
        String p = resolved();
        FileDescriptor.syncPath(p);
        return Host.length(p);
    }

    public boolean createNewFile() throws IOException {
        if (exists()) {
            return false;
        }
        Host.write(resolved(), new byte[0], 0);
        return true;
    }

    public boolean delete() {
        String p = resolved();
        File parent = new File(p).getParentFile();
        if (isDirectory()) {
            String[] children = list();
            return children != null && children.length == 0 && MadeDirs.remove(p);
        }
        FileDescriptor.syncPath(p);
        if (!Host.delete(p)) {
            return false;
        }
        if (parent != null && !parent.isDirectory()) {
            MadeDirs.add(parent.path);
        }
        return true;
    }

    public boolean mkdir() {
        String p = resolved();
        File parent = new File(p).getParentFile();
        if (exists() || parent == null || !parent.isDirectory() || !Host.writable(p)) {
            return false;
        }
        MadeDirs.add(p);
        return true;
    }

    public boolean mkdirs() {
        if (exists()) {
            return false;
        }
        File parent = getAbsoluteFile().getParentFile();
        return parent != null && (parent.isDirectory() || parent.mkdirs()) && mkdir();
    }

    public boolean renameTo(File dest) {
        if (!exists()) {
            return false;
        }
        String from = resolved();
        String to = dest.resolved();
        if (from.equals(to)) {
            return true;
        }
        if (to.startsWith(from + "/") || dest.isDirectory()) {
            return false;
        }
        return isDirectory() ? moveDirectory(dest) : moveFile(from, to);
    }

    private static boolean moveFile(String from, String to) {
        try {
            FileDescriptor.syncPath(from);
            byte[] data = Host.read(from);
            byte[] replaced = Host.exists(to) ? Host.read(to) : null;
            Host.write(to, data, data.length);
            if (new File(from).delete()) {
                return true;
            }
            // Read-only source: put the destination back as it was.
            if (replaced == null) {
                Host.delete(to);
            } else {
                Host.write(to, replaced, replaced.length);
            }
        } catch (IOException e) {
            return false;
        }
        return false;
    }

    private boolean moveDirectory(File dest) {
        if (!dest.mkdir()) {
            return false;
        }
        String[] children = list();
        for (int i = 0; i < children.length; i++) {
            if (!new File(this, children[i]).renameTo(new File(dest, children[i]))) {
                return false;
            }
        }
        return delete();
    }

    public String[] list() {
        if (!isDirectory()) {
            return null;
        }
        String p = resolved();
        Vector names = new Vector();
        String[] stored = Host.list(p);
        for (int i = 0; stored != null && i < stored.length; i++) {
            names.addElement(stored[i]);
        }
        MadeDirs.addChildren(p, names);
        String[] out = new String[names.size()];
        names.copyInto(out);
        return out;
    }

    public String[] list(FilenameFilter filter) {
        String[] names = list();
        if (names == null || filter == null) {
            return names;
        }
        Vector kept = new Vector();
        for (int i = 0; i < names.length; i++) {
            if (filter.accept(this, names[i])) {
                kept.addElement(names[i]);
            }
        }
        String[] out = new String[kept.size()];
        kept.copyInto(out);
        return out;
    }

    public File[] listFiles() {
        return listFiles((FilenameFilter) null);
    }

    public File[] listFiles(FilenameFilter filter) {
        String[] names = list(filter);
        if (names == null) {
            return null;
        }
        File[] out = new File[names.length];
        for (int i = 0; i < names.length; i++) {
            out[i] = new File(this, names[i]);
        }
        return out;
    }

    public File[] listFiles(FileFilter filter) {
        File[] files = listFiles();
        if (files == null || filter == null) {
            return files;
        }
        Vector kept = new Vector();
        for (int i = 0; i < files.length; i++) {
            if (filter.accept(files[i])) {
                kept.addElement(files[i]);
            }
        }
        File[] out = new File[kept.size()];
        kept.copyInto(out);
        return out;
    }

    public int compareTo(File other) {
        return path.compareTo(other.path);
    }

    public int compareTo(Object other) {
        return compareTo((File) other);
    }

    public boolean equals(Object other) {
        return other instanceof File && path.equals(((File) other).path);
    }

    public int hashCode() {
        return path.hashCode() ^ 1234321;
    }

    public String toString() {
        return path;
    }
}
