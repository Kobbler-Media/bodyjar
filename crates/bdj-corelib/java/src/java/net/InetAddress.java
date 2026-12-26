package java.net;

import java.io.IOException;
import java.io.Serializable;

/** Resolves IPv4 literals and the local host; there is no name service. */
public class InetAddress implements Serializable {
    private static final byte[] LOOPBACK = {127, 0, 0, 1};

    private final String host;
    private final byte[] address;

    InetAddress(String host, byte[] address) {
        this.host = host;
        this.address = address;
    }

    public static InetAddress getByName(String host) throws UnknownHostException {
        if (host == null || host.length() == 0 || host.equalsIgnoreCase("localhost")) {
            return new Inet4Address("localhost", LOOPBACK);
        }
        byte[] literal = parse(host);
        if (literal == null) {
            throw new UnknownHostException(host);
        }
        return new Inet4Address(null, literal);
    }

    public static InetAddress[] getAllByName(String host) throws UnknownHostException {
        return new InetAddress[] {getByName(host)};
    }

    public static InetAddress getLocalHost() throws UnknownHostException {
        return getByName(null);
    }

    public static InetAddress getByAddress(byte[] address) throws UnknownHostException {
        return getByAddress(null, address);
    }

    public static InetAddress getByAddress(String host, byte[] address) throws UnknownHostException {
        if (address.length != 4) {
            throw new UnknownHostException("addr is of illegal length");
        }
        return new Inet4Address(host, copy(address));
    }

    private static byte[] copy(byte[] address) {
        byte[] out = new byte[address.length];
        System.arraycopy(address, 0, out, 0, out.length);
        return out;
    }

    private static byte[] parse(String host) {
        byte[] out = new byte[4];
        int from = 0;
        for (int i = 0; i < 4; i++) {
            int dot = host.indexOf('.', from);
            int end = i < 3 ? dot : dot < 0 ? host.length() : -1;
            if (end <= from || end - from > 3) {
                return null;
            }
            int part = 0;
            for (int at = from; at < end; at++) {
                char c = host.charAt(at);
                if (c < '0' || c > '9') {
                    return null;
                }
                part = part * 10 + c - '0';
            }
            if (part > 255) {
                return null;
            }
            out[i] = (byte) part;
            from = end + 1;
        }
        return out;
    }

    public byte[] getAddress() {
        return copy(address);
    }

    public String getHostAddress() {
        StringBuffer out = new StringBuffer();
        for (int i = 0; i < address.length; i++) {
            out.append(i == 0 ? "" : ".").append(address[i] & 255);
        }
        return out.toString();
    }

    public String getHostName() {
        return host != null ? host : equals(new InetAddress(null, LOOPBACK)) ? "localhost" : getHostAddress();
    }

    public String getCanonicalHostName() {
        return getHostName();
    }

    public boolean isLoopbackAddress() {
        return address[0] == 127;
    }

    public boolean isMulticastAddress() {
        return (address[0] & 0xf0) == 0xe0;
    }

    private boolean startsWith(int first, int second) {
        return (address[0] & 255) == first && (second < 0 || (address[1] & 255) == second);
    }

    public boolean isLinkLocalAddress() {
        return startsWith(169, 254);
    }

    public boolean isSiteLocalAddress() {
        return startsWith(10, -1) || startsWith(192, 168) || startsWith(172, address[1] & 15 | 16);
    }

    public boolean isMCGlobal() {
        return isMulticastAddress() && !startsWith(239, -1) && !(startsWith(224, 0) && address[2] == 0);
    }

    public boolean isMCNodeLocal() {
        return false;
    }

    public boolean isMCLinkLocal() {
        return startsWith(224, 0) && address[2] == 0;
    }

    public boolean isMCSiteLocal() {
        return startsWith(239, 255);
    }

    public boolean isMCOrgLocal() {
        return startsWith(239, -1) && (address[1] & 0xfc) == 192;
    }

    /** Only the machine itself answers. */
    public boolean isReachable(int timeout) throws IOException {
        if (timeout < 0) {
            throw new IllegalArgumentException("timeout can't be negative");
        }
        return isLoopbackAddress();
    }

    public boolean isAnyLocalAddress() {
        return hashCode() == 0;
    }

    public boolean equals(Object o) {
        return o instanceof InetAddress && ((InetAddress) o).hashCode() == hashCode();
    }

    public int hashCode() {
        int all = 0;
        for (int i = 0; i < address.length; i++) {
            all = all << 8 | address[i] & 255;
        }
        return all;
    }

    public String toString() {
        return (host == null ? "" : host) + "/" + getHostAddress();
    }
}
