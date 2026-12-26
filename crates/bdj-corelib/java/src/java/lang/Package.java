package java.lang;

import java.net.URL;
import java.util.StringTokenizer;

public class Package {
    private final String name;
    /** Specification title, version and vendor, then the implementation's. */
    private final String[] about;
    private final URL sealedBy;

    Package(String name, String[] about, URL sealedBy) {
        this.name = name;
        this.about = about;
        this.sealedBy = sealedBy;
    }

    static Package of(Class c) {
        String cls = c.getName();
        int end = cls.lastIndexOf('.');
        if (end < 0 || c.isArray()) return null;
        String name = cls.substring(0, end);
        ClassLoader loader = ClassLoader.of(c);
        return loader == null ? new Package(name, new String[6], null) : loader.packageOf(name);
    }

    public static Package getPackage(String name) {
        return ClassLoader.getSystemClassLoader().getPackage(name);
    }

    public static Package[] getPackages() {
        return ClassLoader.getSystemClassLoader().getPackages();
    }

    public String getName() {
        return name;
    }

    public String getSpecificationTitle() {
        return about[0];
    }

    public String getSpecificationVersion() {
        return about[1];
    }

    public String getSpecificationVendor() {
        return about[2];
    }

    public String getImplementationTitle() {
        return about[3];
    }

    public String getImplementationVersion() {
        return about[4];
    }

    public String getImplementationVendor() {
        return about[5];
    }

    public boolean isSealed() {
        return sealedBy != null;
    }

    public boolean isSealed(URL by) {
        return by.equals(sealedBy);
    }

    public boolean isCompatibleWith(String desired) throws NumberFormatException {
        String version = getSpecificationVersion();
        if (version == null || version.length() == 0) throw new NumberFormatException("Empty version string");
        StringTokenizer have = new StringTokenizer(version, ".");
        StringTokenizer want = new StringTokenizer(desired, ".");
        while (have.hasMoreTokens() || want.hasMoreTokens()) {
            int h = have.hasMoreTokens() ? Integer.parseInt(have.nextToken()) : 0;
            int w = want.hasMoreTokens() ? Integer.parseInt(want.nextToken()) : 0;
            if (h != w) return h > w;
        }
        return true;
    }

    public int hashCode() {
        return name.hashCode();
    }

    public String toString() {
        String title = about[0] == null ? "" : ", " + about[0];
        String version = about[1] == null ? "" : ", version " + about[1];
        return "package " + name + title + version;
    }
}
