package java.net;

import java.io.IOException;

/** Cannot be bound, so nothing is ever sent or received: the machine has no network. */
public class DatagramSocket {
    private boolean closed;
    private InetSocketAddress peer;
    private int timeout;
    private boolean broadcast = true;
    private boolean reuseAddress;
    private int receiveBufferSize = 65536;
    private int sendBufferSize = 65536;
    private int trafficClass;

    public DatagramSocket() throws SocketException {
        this(0);
    }

    public DatagramSocket(int port) throws SocketException {
        this(port, null);
    }

    public DatagramSocket(int port, InetAddress address) throws SocketException {
        this(new InetSocketAddress(address, port));
    }

    /** Null leaves the socket unbound. */
    public DatagramSocket(SocketAddress address) throws SocketException {
        if (address != null) {
            bind(address);
        }
    }

    public synchronized void bind(SocketAddress address) throws SocketException {
        checkOpen();
        throw Offline.refuseBinding(address);
    }

    private void checkOpen() throws SocketException {
        if (closed) {
            throw new SocketException("Socket is closed");
        }
    }

    public void connect(InetAddress address, int port) {
        if (address == null) {
            throw new IllegalArgumentException("Address can't be null");
        }
        peer = new InetSocketAddress(address, port);
    }

    public void connect(SocketAddress address) throws SocketException {
        checkOpen();
        if (!(address instanceof InetSocketAddress) || ((InetSocketAddress) address).isUnresolved()) {
            throw new IllegalArgumentException("Unsupported address type");
        }
        peer = (InetSocketAddress) address;
    }

    public void disconnect() {
        peer = null;
    }

    public void send(DatagramPacket packet) throws IOException {
        checkOpen();
        throw new NoRouteToHostException("Network is unreachable");
    }

    /** Fails at once instead of waiting for a packet that cannot come. */
    public synchronized void receive(DatagramPacket packet) throws IOException {
        checkOpen();
        throw new SocketException("Network is unreachable");
    }

    public void close() {
        closed = true;
    }

    public boolean isClosed() {
        return closed;
    }

    public boolean isBound() {
        return false;
    }

    public boolean isConnected() {
        return peer != null;
    }

    public InetAddress getInetAddress() {
        return peer == null ? null : peer.getAddress();
    }

    public int getPort() {
        return peer == null ? -1 : peer.getPort();
    }

    public SocketAddress getRemoteSocketAddress() {
        return peer;
    }

    public InetAddress getLocalAddress() {
        return closed ? null : Offline.anyAddress();
    }

    public int getLocalPort() {
        return closed ? -1 : 0;
    }

    public SocketAddress getLocalSocketAddress() {
        return null;
    }

    public synchronized void setSoTimeout(int millis) throws SocketException {
        checkOpen();
        if (millis < 0) {
            throw new IllegalArgumentException("timeout < 0");
        }
        timeout = millis;
    }

    public synchronized int getSoTimeout() throws SocketException {
        checkOpen();
        return timeout;
    }

    public void setBroadcast(boolean value) throws SocketException {
        checkOpen();
        broadcast = value;
    }

    public boolean getBroadcast() throws SocketException {
        checkOpen();
        return broadcast;
    }

    public void setReuseAddress(boolean value) throws SocketException {
        checkOpen();
        reuseAddress = value;
    }

    public boolean getReuseAddress() throws SocketException {
        checkOpen();
        return reuseAddress;
    }

    public void setReceiveBufferSize(int value) throws SocketException {
        checkOpen();
        receiveBufferSize = Offline.positive(value);
    }

    public int getReceiveBufferSize() throws SocketException {
        checkOpen();
        return receiveBufferSize;
    }

    public void setSendBufferSize(int value) throws SocketException {
        checkOpen();
        sendBufferSize = Offline.positive(value);
    }

    public int getSendBufferSize() throws SocketException {
        checkOpen();
        return sendBufferSize;
    }

    public void setTrafficClass(int value) throws SocketException {
        checkOpen();
        trafficClass = Offline.trafficClass(value);
    }

    public int getTrafficClass() throws SocketException {
        checkOpen();
        return trafficClass;
    }
}
