package java.net;

import java.io.IOException;

/** The protocols the machine knows. Only {@code file:} URLs, and {@code jar:} URLs over them, reach anything. */
final class HostHandler extends URLStreamHandler {
    private static final String[] PROTOCOLS = {"file", "jar", "http", "https", "ftp", "bd"};
    private static final int[] PORTS = {-1, -1, 80, 443, 21, -1};

    private final String protocol;
    private final int defaultPort;

    private HostHandler(String protocol, int defaultPort) {
        this.protocol = protocol;
        this.defaultPort = defaultPort;
    }

    /** Null for a protocol the machine does not know. */
    static URLStreamHandler of(String protocol) {
        for (int i = 0; i < PROTOCOLS.length; i++) {
            if (PROTOCOLS[i].equals(protocol)) {
                return new HostHandler(protocol, PORTS[i]);
            }
        }
        return null;
    }

    protected int getDefaultPort() {
        return defaultPort;
    }

    /** The colons in bd://PLAYLIST:00800.ITEM:00001 are part of the locator. */
    int portColon(String hostPort) {
        return protocol.equals("bd") ? -1 : super.portColon(hostPort);
    }

    protected URLConnection openConnection(URL url) throws IOException {
        if (protocol.equals("jar")) {
            return new HostJarConnection(url);
        }
        if (protocol.equals("bd")) {
            throw new IOException("a bd: locator has no content to open: " + url);
        }
        if (protocol.startsWith("http")) {
            return new OfflineConnection(url);
        }
        if (!isLocalFile(url)) {
            throw Offline.refuse(url.getHost());
        }
        return new FileURLConnection(url, url.getPath());
    }

    static boolean isLocalFile(URL url) {
        String host = url.getHost();
        return url.getProtocol().equals("file")
                && (host.length() == 0 || host.equals("~") || host.equalsIgnoreCase("localhost"));
    }
}
