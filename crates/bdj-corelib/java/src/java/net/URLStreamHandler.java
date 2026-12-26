package java.net;

import java.io.IOException;

/** How the URLs of one protocol are read, written, compared and opened. */
public abstract class URLStreamHandler {
    protected abstract URLConnection openConnection(URL url) throws IOException;

    /** Where the port's colon is in an authority without user information, or -1. */
    int portColon(String hostPort) {
        return hostPort.indexOf(':', hostPort.lastIndexOf(']') + 1);
    }

    /** Reads {@code spec} from after the protocol's colon to the reference, over what {@code url} has of its context. */
    protected void parseURL(URL url, String spec, int start, int limit) {
        String rest = spec.substring(start, limit);
        String host = url.getHost();
        int port = url.getPort();
        String authority = url.getAuthority();
        String userInfo = url.getUserInfo();
        String path = url.getPath();
        String query = url.getQuery();
        boolean hasAuthority = rest.startsWith("//");
        if (hasAuthority) {
            int end = rest.indexOf('/', 2);
            int question = rest.indexOf('?', 2);
            if (end < 0 || question >= 0 && question < end) {
                end = question < 0 ? rest.length() : question;
            }
            authority = rest.substring(2, end);
            rest = rest.substring(end);
            int at = authority.lastIndexOf('@');
            userInfo = at < 0 ? null : authority.substring(0, at);
            String hostPort = authority.substring(at + 1);
            int colon = portColon(hostPort);
            host = colon < 0 ? hostPort : hostPort.substring(0, colon);
            port = colon < 0 || colon + 1 == hostPort.length() ? -1 : Integer.parseInt(hostPort.substring(colon + 1));
            if (port < -1) {
                throw new IllegalArgumentException("Invalid port number :" + port);
            }
        }
        if (hasAuthority || rest.length() > 0) {
            int question = rest.lastIndexOf('?');
            query = question < 0 ? null : rest.substring(question + 1);
            String given = question < 0 ? rest : rest.substring(0, question);
            if (hasAuthority || rest.startsWith("/") || path.length() == 0) {
                path = given;
            } else {
                path = withoutDots(path.substring(0, path.lastIndexOf('/') + 1) + given);
            }
        }
        setURL(url, url.getProtocol(), host, port, authority, userInfo, path, query, url.getRef());
    }

    private static String withoutDots(String p) {
        int i;
        while ((i = p.indexOf("/./")) >= 0) {
            p = p.substring(0, i) + p.substring(i + 2);
        }
        int from = 0;
        while ((i = p.indexOf("/../", from)) >= 0) {
            int parent = i == 0 ? -1 : p.lastIndexOf('/', i - 1);
            if (parent < 0 || p.substring(parent, i).equals("/..")) {
                from = i + 3;
            } else {
                p = p.substring(0, parent) + p.substring(i + 3);
                from = 0;
            }
        }
        if (p.endsWith("/..")) {
            int parent = p.lastIndexOf('/', p.length() - 4);
            if (parent >= 0) {
                p = p.substring(0, parent + 1);
            }
        }
        return p.endsWith("/.") ? p.substring(0, p.length() - 1) : p;
    }

    protected void setURL(URL url, String protocol, String host, int port, String authority, String userInfo,
            String path, String query, String ref) {
        url.set(protocol, host, port, authority, userInfo, path, query, ref);
    }

    protected void setURL(URL url, String protocol, String host, int port, String file, String ref) {
        url.set(protocol, host, port, file, ref);
    }

    protected int getDefaultPort() {
        return -1;
    }

    protected boolean equals(URL a, URL b) {
        String ref = a.getRef();
        return (ref == null ? b.getRef() == null : ref.equals(b.getRef())) && sameFile(a, b);
    }

    protected int hashCode(URL url) {
        return url.getProtocol().hashCode() + url.getHost().toLowerCase().hashCode() + url.getFile().hashCode()
                + effectivePort(url) + (url.getRef() == null ? 0 : url.getRef().hashCode());
    }

    private static int effectivePort(URL url) {
        return url.getPort() == -1 ? url.getDefaultPort() : url.getPort();
    }

    protected boolean sameFile(URL a, URL b) {
        return a.getProtocol().equals(b.getProtocol()) && hostsEqual(a, b) && effectivePort(a) == effectivePort(b)
                && a.getFile().equals(b.getFile());
    }

    /** Null if the host has no address. */
    protected InetAddress getHostAddress(URL url) {
        if (url.getHost().length() == 0) {
            return null;
        }
        try {
            return InetAddress.getByName(url.getHost());
        } catch (UnknownHostException e) {
            return null;
        }
    }

    protected boolean hostsEqual(URL a, URL b) {
        return a.getHost().equalsIgnoreCase(b.getHost());
    }

    protected String toExternalForm(URL url) {
        StringBuffer out = new StringBuffer(url.getProtocol()).append(':');
        if (url.getAuthority() != null && url.getAuthority().length() > 0) {
            out.append("//").append(url.getAuthority());
        }
        out.append(url.getFile());
        if (url.getRef() != null) {
            out.append('#').append(url.getRef());
        }
        return out.toString();
    }
}
