package java.net;

import java.io.IOException;

/** Cannot be bound: the machine has no network. */
public class ServerSocket {
    private boolean closed;
    private boolean reuseAddress;
    private int timeout;
    private int receiveBufferSize = 65536;

    public ServerSocket() throws IOException {}

    public ServerSocket(int port) throws IOException {
        this(port, 50, null);
    }

    public ServerSocket(int port, int backlog) throws IOException {
        this(port, backlog, null);
    }

    public ServerSocket(int port, int backlog, InetAddress address) throws IOException {
        if (port < 0 || port > 65535) {
            throw new IllegalArgumentException("Port value out of range: " + port);
        }
        bind(new InetSocketAddress(address, port), backlog);
    }

    private void checkOpen() throws SocketException {
        if (closed) {
            throw new SocketException("Socket is closed");
        }
    }

    public void bind(SocketAddress endpoint) throws IOException {
        bind(endpoint, 50);
    }

    public void bind(SocketAddress endpoint, int backlog) throws IOException {
        checkOpen();
        throw Offline.refuseBinding(endpoint);
    }

    public Socket accept() throws IOException {
        checkOpen();
        throw new SocketException("Socket is not bound yet");
    }

    public void close() throws IOException {
        closed = true;
    }

    public boolean isClosed() {
        return closed;
    }

    public boolean isBound() {
        return false;
    }

    public InetAddress getInetAddress() {
        return null;
    }

    public int getLocalPort() {
        return -1;
    }

    public SocketAddress getLocalSocketAddress() {
        return null;
    }

    public void setPerformancePreferences(int connectionTime, int latency, int bandwidth) {}

    public synchronized void setSoTimeout(int millis) throws SocketException {
        checkOpen();
        if (millis < 0) {
            throw new IllegalArgumentException("timeout < 0");
        }
        timeout = millis;
    }

    public synchronized int getSoTimeout() throws IOException {
        checkOpen();
        return timeout;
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

    public String toString() {
        return "ServerSocket[unbound]";
    }
}
