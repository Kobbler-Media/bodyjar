package java.net;

import java.io.IOException;

public class MulticastSocket extends DatagramSocket {
    private int timeToLive = 1;
    private boolean loopbackDisabled;
    private InetAddress source = Offline.anyAddress();

    public MulticastSocket() throws IOException {
        this(0);
    }

    public MulticastSocket(int port) throws IOException {
        this(new InetSocketAddress(port));
    }

    public MulticastSocket(SocketAddress address) throws IOException {
        super(address);
    }

    private static NoRouteToHostException unreachable(InetAddress group) throws SocketException {
        if (!group.isMulticastAddress()) {
            throw new SocketException("Not a multicast address");
        }
        return new NoRouteToHostException("Network is unreachable");
    }

    public void joinGroup(InetAddress group) throws IOException {
        throw unreachable(group);
    }

    public void leaveGroup(InetAddress group) throws IOException {
        throw unreachable(group);
    }

    public void send(DatagramPacket packet, byte ttl) throws IOException {
        send(packet);
    }

    public void setTimeToLive(int ttl) throws IOException {
        if (ttl < 0 || ttl > 255) {
            throw new IllegalArgumentException("ttl out of range");
        }
        timeToLive = ttl;
    }

    public int getTimeToLive() throws IOException {
        return timeToLive;
    }

    public void setTTL(byte ttl) throws IOException {
        setTimeToLive(ttl & 255);
    }

    public byte getTTL() throws IOException {
        return (byte) timeToLive;
    }

    public void setInterface(InetAddress address) throws SocketException {
        source = address;
    }

    public InetAddress getInterface() throws SocketException {
        return source;
    }

    public void setLoopbackMode(boolean disable) throws SocketException {
        loopbackDisabled = disable;
    }

    public boolean getLoopbackMode() throws SocketException {
        return loopbackDisabled;
    }
}
