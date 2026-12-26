package java.net;

import java.io.IOException;

/** Fails connections the way a machine without a network does. */
final class Offline {
    private Offline() {}

    static IOException refuse(InetAddress address) {
        return new ConnectException(address.isLoopbackAddress() ? "Connection refused" : "Network is unreachable");
    }

    static IOException refuse(String host) {
        try {
            return refuse(InetAddress.getByName(host));
        } catch (UnknownHostException e) {
            return e;
        }
    }

    /** No address is the machine's own, so none can be listened on. */
    static BindException refuseBinding(SocketAddress address) {
        if (address != null && !(address instanceof InetSocketAddress)) {
            throw new IllegalArgumentException("Unsupported address type");
        }
        return new BindException("Cannot assign requested address");
    }

    static InetAddress anyAddress() {
        return new Inet4Address("0.0.0.0", new byte[4]);
    }

    static void checkPort(int port) {
        if (port < 0 || port > 65535) {
            throw new IllegalArgumentException("port out of range:" + port);
        }
    }

    static int positive(int size) {
        if (size <= 0) {
            throw new IllegalArgumentException("size must be positive");
        }
        return size;
    }

    static int trafficClass(int value) {
        if (value < 0 || value > 255) {
            throw new IllegalArgumentException("tc is not in range 0 -- 255");
        }
        return value;
    }
}
