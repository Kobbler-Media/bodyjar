package java.net;

import java.io.Serializable;

public final class URI implements Comparable, Serializable {
    private final String text;
    private final String scheme;
    private final String opaque;
    private final String authority;
    private final String userInfo;
    private final String host;
    private final int port;
    private final String path;
    private final String query;
    private final String fragment;

    private URI(String text, boolean needsServer) throws URISyntaxException {
        UriParser parts = new UriParser(text, needsServer);
        this.text = text;
        scheme = parts.scheme;
        opaque = parts.opaque;
        authority = parts.authority;
        userInfo = parts.userInfo;
        host = parts.host;
        port = parts.port;
        path = parts.path;
        query = parts.query;
        fragment = parts.fragment;
    }

    public URI(String str) throws URISyntaxException {
        this(str, false);
    }

    public URI(String scheme, String userInfo, String host, int port, String path, String query, String fragment)
            throws URISyntaxException {
        this(assemble(scheme, server(userInfo, host, port), path, query, fragment),
                userInfo != null || host != null || port != -1);
    }

    public URI(String scheme, String authority, String path, String query, String fragment) throws URISyntaxException {
        this(assemble(scheme, authority == null ? null : quoteAuthority(authority), path, query, fragment), false);
    }

    public URI(String scheme, String host, String path, String fragment) throws URISyntaxException {
        this(scheme, null, host, -1, path, null, fragment);
    }

    public URI(String scheme, String ssp, String fragment) throws URISyntaxException {
        this(withScheme(scheme, ssp == null ? "" : UriText.quote(ssp, UriText.ANY)) + withFragment(fragment), false);
    }

    public static URI create(String str) {
        try {
            return new URI(str);
        } catch (URISyntaxException e) {
            throw new IllegalArgumentException(e.getMessage());
        }
    }

    /** A URI of already quoted parts. */
    private static URI of(String scheme, String authority, String path, String query, String fragment) {
        return create(withScheme(scheme, authority == null ? "" : "//" + authority) + path
                + (query == null ? "" : "?" + query) + (fragment == null ? "" : "#" + fragment));
    }

    private static String withScheme(String scheme, String rest) {
        return scheme == null ? rest : scheme + ":" + rest;
    }

    private static String withFragment(String fragment) {
        return fragment == null ? "" : "#" + UriText.quote(fragment, UriText.ANY);
    }

    /** Leaves the brackets of an IPv6 address alone. */
    private static String quoteAuthority(String authority) {
        int close = authority.startsWith("[") ? authority.indexOf(']') + 1 : 0;
        return authority.substring(0, close) + UriText.quote(authority.substring(close), UriText.AUTHORITY);
    }

    private static String server(String userInfo, String host, int port) {
        if (userInfo == null && host == null && port == -1) {
            return null;
        }
        String name = host == null ? "" : host.indexOf(':') >= 0 && !host.startsWith("[") ? "[" + host + "]" : host;
        return (userInfo == null ? "" : UriText.quote(userInfo, UriText.USER_INFO) + "@") + name
                + (port == -1 ? "" : ":" + port);
    }

    private static String assemble(String scheme, String authority, String path, String query, String fragment)
            throws URISyntaxException {
        String quoted = withScheme(scheme, authority == null ? "" : "//" + authority)
                + (path == null ? "" : UriText.quote(path, UriText.PATH))
                + (query == null ? "" : "?" + UriText.quote(query, UriText.ANY)) + withFragment(fragment);
        if (scheme != null && path != null && path.length() > 0 && path.charAt(0) != '/') {
            throw new URISyntaxException(quoted, "Relative path in absolute URI");
        }
        return quoted;
    }

    public URI parseServerAuthority() throws URISyntaxException {
        return host != null || authority == null ? this : new URI(text, true);
    }

    public boolean isAbsolute() {
        return scheme != null;
    }

    public boolean isOpaque() {
        return path == null;
    }

    public String getScheme() {
        return scheme;
    }

    public String getRawSchemeSpecificPart() {
        int from = scheme == null ? 0 : scheme.length() + 1;
        return text.substring(from, fragment == null ? text.length() : text.length() - fragment.length() - 1);
    }

    public String getSchemeSpecificPart() {
        return UriText.decode(getRawSchemeSpecificPart());
    }

    public String getRawAuthority() {
        return authority;
    }

    public String getAuthority() {
        return UriText.decode(authority);
    }

    public String getRawUserInfo() {
        return userInfo;
    }

    public String getUserInfo() {
        return UriText.decode(userInfo);
    }

    public String getHost() {
        return host;
    }

    public int getPort() {
        return port;
    }

    public String getRawPath() {
        return path;
    }

    public String getPath() {
        return UriText.decode(path);
    }

    public String getRawQuery() {
        return query;
    }

    public String getQuery() {
        return UriText.decode(query);
    }

    public String getRawFragment() {
        return fragment;
    }

    public String getFragment() {
        return UriText.decode(fragment);
    }

    public URI normalize() {
        if (isOpaque()) {
            return this;
        }
        String normal = normalized(path);
        return normal.equals(path) ? this : of(scheme, authority, normal, query, fragment);
    }

    /** Drops "." segments and each ".." together with the name before it. */
    private static String normalized(String path) {
        boolean absolute = path.startsWith("/");
        String[] kept = new String[path.length() + 1];
        int n = 0;
        boolean folder = false;
        for (int from = absolute ? 1 : 0; from <= path.length();) {
            int end = path.indexOf('/', from);
            end = end < 0 ? path.length() : end;
            String segment = path.substring(from, end);
            boolean up = segment.equals("..");
            folder = segment.length() == 0 || segment.equals(".") || up && n > 0 && !kept[n - 1].equals("..");
            if (up && folder) {
                n--;
            } else if (!folder) {
                kept[n++] = segment;
            }
            from = end + 1;
        }
        StringBuffer out = new StringBuffer(absolute ? "/" : "");
        if (!absolute && n > 0 && kept[0].indexOf(':') >= 0) {
            // Else the first segment would read as a scheme.
            out.append("./");
        }
        for (int i = 0; i < n; i++) {
            out.append(i == 0 ? "" : "/").append(kept[i]);
        }
        return out.append(folder && n > 0 ? "/" : "").toString();
    }

    public URI resolve(String str) {
        return resolve(create(str));
    }

    public URI resolve(URI uri) {
        if (uri.isOpaque() || isOpaque() || uri.scheme != null) {
            return uri;
        }
        if (uri.authority != null) {
            return of(scheme, uri.authority, uri.path, uri.query, uri.fragment);
        }
        if (uri.path.length() == 0 && uri.query == null && uri.fragment != null) {
            return uri.fragment.equals(fragment) ? this : of(scheme, authority, path, query, uri.fragment);
        }
        String target = uri.path.startsWith("/") ? uri.path
                : normalized(path.substring(0, path.lastIndexOf('/') + 1) + uri.path);
        return of(scheme, authority, target, uri.query, uri.fragment);
    }

    public URI relativize(URI uri) {
        if (uri.isOpaque() || isOpaque() || !sameIgnoringCase(scheme, uri.scheme) || !same(authority, uri.authority)) {
            return uri;
        }
        String base = normalized(path);
        String target = normalized(uri.path);
        if (!base.equals(target)) {
            base = base.endsWith("/") ? base : base + "/";
            if (!target.startsWith(base)) {
                return uri;
            }
        }
        return of(null, null, target.substring(base.length()), uri.query, uri.fragment);
    }

    public URL toURL() throws MalformedURLException {
        if (scheme == null) {
            throw new IllegalArgumentException("URI is not absolute");
        }
        return new URL(text);
    }

    private static boolean sameIgnoringCase(String a, String b) {
        return a == null ? b == null : a.equalsIgnoreCase(b);
    }

    /** The case of an escape's digits does not matter. */
    private static boolean same(String a, String b) {
        return a == null ? b == null : b != null && plain(a).equals(plain(b));
    }

    private static String plain(String s) {
        if (s == null || s.indexOf('%') < 0) {
            return s;
        }
        StringBuffer out = new StringBuffer(s);
        for (int i = s.indexOf('%'); i >= 0; i = s.indexOf('%', i + 1)) {
            out.setCharAt(i + 1, Character.toLowerCase(s.charAt(i + 1)));
            out.setCharAt(i + 2, Character.toLowerCase(s.charAt(i + 2)));
        }
        return out.toString();
    }

    public boolean equals(Object o) {
        if (!(o instanceof URI)) {
            return false;
        }
        URI other = (URI) o;
        return isOpaque() == other.isOpaque() && compareTo(other) == 0;
    }

    public int hashCode() {
        int hash = scheme == null ? 0 : scheme.toLowerCase().hashCode();
        hash = 31 * hash + (fragment == null ? 0 : plain(fragment).hashCode());
        if (isOpaque()) {
            return 31 * hash + plain(opaque).hashCode();
        }
        String server = host == null ? authority == null ? "" : plain(authority) : host.toLowerCase();
        return 31 * (31 * hash + plain(path).hashCode()) + server.hashCode() + port;
    }

    private static int order(String a, String b, boolean ignoringCase) {
        if (a == null || b == null) {
            return a == b ? 0 : a == null ? -1 : 1;
        }
        return ignoringCase ? a.compareToIgnoreCase(b) : plain(a).compareTo(plain(b));
    }

    public int compareTo(URI that) {
        int c = order(scheme, that.scheme, true);
        if (c == 0 && isOpaque() != that.isOpaque()) {
            return isOpaque() ? 1 : -1;
        }
        if (c == 0 && isOpaque()) {
            c = order(opaque, that.opaque, false);
        } else if (c == 0) {
            c = host != null && that.host != null ? orderServers(that) : order(authority, that.authority, false);
            c = c != 0 ? c : order(path, that.path, false);
            c = c != 0 ? c : order(query, that.query, false);
        }
        return c != 0 ? c : order(fragment, that.fragment, false);
    }

    private int orderServers(URI that) {
        int c = order(userInfo, that.userInfo, false);
        c = c != 0 ? c : order(host, that.host, true);
        return c != 0 ? c : port - that.port;
    }

    public int compareTo(Object o) {
        return compareTo((URI) o);
    }

    public String toString() {
        return text;
    }

    public String toASCIIString() {
        return UriText.ascii(text);
    }
}
