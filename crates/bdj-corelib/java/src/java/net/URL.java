package java.net;

import java.io.IOException;
import java.io.InputStream;
import java.io.Serializable;

public final class URL implements Serializable {
    private static URLStreamHandlerFactory factory;

    private String protocol;
    private String host = "";
    private int port = -1;
    private String authority;
    private String userInfo;
    private String path = "";
    private String query;
    private String ref;
    private URLStreamHandler handler;

    public URL(String spec) throws MalformedURLException {
        this((URL) null, spec);
    }

    public URL(String protocol, String host, String file) throws MalformedURLException {
        this(protocol, host, -1, file);
    }

    public URL(String protocol, String host, int port, String file) throws MalformedURLException {
        this(protocol, host, port, file, null);
    }

    public URL(String protocol, String host, int port, String file, URLStreamHandler handler)
            throws MalformedURLException {
        this.protocol = protocol.toLowerCase();
        if (port < -1) {
            throw new MalformedURLException("Invalid port number :" + port);
        }
        this.host = host == null ? "" : host;
        this.port = port;
        if (host != null) {
            authority = port == -1 ? host : host + ":" + port;
        }
        int hash = file.indexOf('#');
        setFile(hash < 0 ? file : file.substring(0, hash));
        ref = hash < 0 ? null : file.substring(hash + 1);
        this.handler = handler == null ? handlerFor(this.protocol) : handler;
    }

    public URL(URL context, String spec) throws MalformedURLException {
        this(context, spec, null);
    }

    public URL(URL context, String spec, URLStreamHandler handler) throws MalformedURLException {
        String text = spec == null ? "" : spec.trim();
        int start = text.regionMatches(true, 0, "url:", 0, 4) ? 4 : 0;
        int colon = text.indexOf(':', start);
        int slash = text.indexOf('/', start);
        String scheme = colon > start && (slash < 0 || colon < slash) ? text.substring(start, colon) : "";
        if (isScheme(scheme)) {
            protocol = scheme.toLowerCase();
            start = colon + 1;
            if (context != null && (!protocol.equals(context.protocol) || text.startsWith("/", start))) {
                context = null;
            }
        } else if (context != null) {
            protocol = context.protocol;
        } else {
            throw new MalformedURLException("no protocol: " + spec);
        }
        this.handler = handler != null ? handler : context != null ? context.handler : handlerFor(protocol);
        int hash = text.indexOf('#', start);
        int limit = hash < 0 ? text.length() : hash;
        ref = hash < 0 ? null : text.substring(hash + 1);
        if (context != null) {
            host = context.host;
            port = context.port;
            authority = context.authority;
            userInfo = context.userInfo;
            path = context.path;
            query = context.query;
            ref = ref == null && start == limit ? context.ref : ref;
        }
        try {
            this.handler.parseURL(this, text, start, limit);
        } catch (RuntimeException e) {
            throw new MalformedURLException(e.getMessage() == null ? e.toString() : e.getMessage());
        }
    }

    private static boolean isScheme(String s) {
        for (int i = 0; i < s.length(); i++) {
            char c = s.charAt(i);
            boolean letter = c >= 'a' && c <= 'z' || c >= 'A' && c <= 'Z';
            if (!letter && (i == 0 || !(c >= '0' && c <= '9' || c == '+' || c == '-' || c == '.'))) {
                return false;
            }
        }
        return s.length() > 0;
    }

    private static URLStreamHandler handlerFor(String protocol) throws MalformedURLException {
        URLStreamHandler found = factory == null ? null : factory.createURLStreamHandler(protocol);
        found = found == null ? HostHandler.of(protocol) : found;
        if (found == null) {
            throw new MalformedURLException("unknown protocol: " + protocol);
        }
        return found;
    }

    public static synchronized void setURLStreamHandlerFactory(URLStreamHandlerFactory chosen) {
        if (factory != null) {
            throw new Error("factory already defined");
        }
        factory = chosen;
    }

    private void setFile(String file) {
        int question = file.lastIndexOf('?');
        path = question < 0 ? file : file.substring(0, question);
        query = question < 0 ? null : file.substring(question + 1);
    }

    protected void set(String protocol, String host, int port, String file, String ref) {
        this.protocol = protocol;
        this.host = host;
        this.port = port;
        authority = port == -1 ? host : host + ":" + port;
        userInfo = null;
        this.ref = ref;
        setFile(file);
    }

    protected void set(String protocol, String host, int port, String authority, String userInfo, String path,
            String query, String ref) {
        this.protocol = protocol;
        this.host = host == null ? "" : host;
        this.port = port;
        this.authority = authority;
        this.userInfo = userInfo;
        this.path = path == null ? "" : path;
        this.query = query;
        this.ref = ref;
    }

    public String getProtocol() {
        return protocol;
    }

    public String getHost() {
        return host;
    }

    public int getPort() {
        return port;
    }

    public int getDefaultPort() {
        return handler.getDefaultPort();
    }

    public String getAuthority() {
        return authority;
    }

    public String getUserInfo() {
        return userInfo;
    }

    public String getPath() {
        return path;
    }

    public String getQuery() {
        return query;
    }

    public String getFile() {
        return query == null ? path : path + "?" + query;
    }

    public String getRef() {
        return ref;
    }

    public URLConnection openConnection() throws IOException {
        return handler.openConnection(this);
    }

    public final InputStream openStream() throws IOException {
        return openConnection().getInputStream();
    }

    public final Object getContent() throws IOException {
        return openConnection().getContent();
    }

    public final Object getContent(Class[] classes) throws IOException {
        return openConnection().getContent(classes);
    }

    public URI toURI() throws URISyntaxException {
        return new URI(toString());
    }

    public String toExternalForm() {
        return handler.toExternalForm(this);
    }

    public String toString() {
        return toExternalForm();
    }

    public boolean sameFile(URL other) {
        return handler.sameFile(this, other);
    }

    public boolean equals(Object o) {
        return o instanceof URL && handler.equals(this, (URL) o);
    }

    public int hashCode() {
        return handler.hashCode(this);
    }
}
