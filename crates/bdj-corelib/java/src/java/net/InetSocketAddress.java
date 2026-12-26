package java.net;

public class InetSocketAddress extends SocketAddress {
    private final String host;
    private final InetAddress address;
    private final int port;

    public InetSocketAddress(int port) {
        this((InetAddress) null, port);
    }

    public InetSocketAddress(InetAddress address, int port) {
        Offline.checkPort(port);
        this.address = address == null ? Offline.anyAddress() : address;
        this.host = null;
        this.port = port;
    }

    public InetSocketAddress(String host, int port) {
        Offline.checkPort(port);
        if (host == null) {
            throw new IllegalArgumentException("hostname can't be null");
        }
        InetAddress found;
        try {
            found = InetAddress.getByName(host);
        } catch (UnknownHostException e) {
            found = null;
        }
        this.address = found;
        this.host = host;
        this.port = port;
    }

    private InetSocketAddress(int port, String unresolved) {
        Offline.checkPort(port);
        address = null;
        host = unresolved;
        this.port = port;
    }

    public static InetSocketAddress createUnresolved(String host, int port) {
        if (host == null) {
            throw new IllegalArgumentException("hostname can't be null");
        }
        return new InetSocketAddress(port, host);
    }

    public final int getPort() {
        return port;
    }

    public final InetAddress getAddress() {
        return address;
    }

    public final String getHostName() {
        return host != null ? host : address.getHostName();
    }

    public final boolean isUnresolved() {
        return address == null;
    }

    public final boolean equals(Object o) {
        if (!(o instanceof InetSocketAddress)) {
            return false;
        }
        InetSocketAddress other = (InetSocketAddress) o;
        return port == other.port
                && (address == null ? other.address == null && host.equalsIgnoreCase(other.host)
                        : address.equals(other.address));
    }

    public final int hashCode() {
        return (address == null ? host.toLowerCase().hashCode() : address.hashCode()) + port;
    }

    public String toString() {
        return (address == null ? host + "/<unresolved>" : address.toString()) + ":" + port;
    }
}
