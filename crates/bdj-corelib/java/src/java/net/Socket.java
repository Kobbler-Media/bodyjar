package java.net;

import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;

/** Every connection attempt fails: the machine has no network. */
public class Socket {
    private boolean closed;
    private int timeout;
    private boolean noDelay;
    private boolean keepAlive;
    private boolean outOfBandInline;
    private boolean reuseAddress;
    private int linger = -1;
    private int receiveBufferSize = 65536;
    private int sendBufferSize = 65536;
    private int trafficClass;

    public Socket() {}

    public Socket(String host, int port) throws UnknownHostException, IOException {
        this(InetAddress.getByName(host), port);
    }

    public Socket(InetAddress address, int port) throws IOException {
        connect(new InetSocketAddress(address, port));
    }

    public Socket(String host, int port, InetAddress localAddress, int localPort) throws IOException {
        this(host, port);
    }

    public Socket(InetAddress address, int port, InetAddress localAddress, int localPort) throws IOException {
        this(address, port);
    }

    /** {@code stream} false asks for datagrams, which fail no differently. */
    public Socket(String host, int port, boolean stream) throws IOException {
        this(host, port);
    }

    public Socket(InetAddress address, int port, boolean stream) throws IOException {
        this(address, port);
    }

    public void bind(SocketAddress address) throws IOException {
        checkOpen();
        throw Offline.refuseBinding(address);
    }

    public void connect(SocketAddress endpoint) throws IOException {
        connect(endpoint, 0);
    }

    public void connect(SocketAddress endpoint, int timeout) throws IOException {
        if (!(endpoint instanceof InetSocketAddress)) {
            throw new IllegalArgumentException("Unsupported address type");
        }
        checkOpen();
        InetSocketAddress to = (InetSocketAddress) endpoint;
        close();
        throw to.isUnresolved() ? new UnknownHostException(to.getHostName()) : Offline.refuse(to.getAddress());
    }

    private void checkOpen() throws SocketException {
        if (closed) {
            throw new SocketException("Socket is closed");
        }
    }

    private SocketException notConnected() throws SocketException {
        checkOpen();
        return new SocketException("Socket is not connected");
    }

    public InputStream getInputStream() throws IOException {
        throw notConnected();
    }

    public OutputStream getOutputStream() throws IOException {
        throw notConnected();
    }

    public void shutdownInput() throws IOException {
        throw notConnected();
    }

    public void shutdownOutput() throws IOException {
        throw notConnected();
    }

    public void close() throws IOException {
        closed = true;
    }

    public boolean isClosed() {
        return closed;
    }

    public boolean isConnected() {
        return false;
    }

    public boolean isBound() {
        return false;
    }

    public InetAddress getInetAddress() {
        return null;
    }

    public int getPort() {
        return 0;
    }

    public int getLocalPort() {
        return -1;
    }

    public InetAddress getLocalAddress() {
        return Offline.anyAddress();
    }

    public SocketAddress getLocalSocketAddress() {
        return null;
    }

    public SocketAddress getRemoteSocketAddress() {
        return null;
    }

    public boolean isInputShutdown() {
        return false;
    }

    public boolean isOutputShutdown() {
        return false;
    }

    public void sendUrgentData(int data) throws IOException {
        throw notConnected();
    }

    public void setPerformancePreferences(int connectionTime, int latency, int bandwidth) {}

    public void setSoLinger(boolean on, int seconds) throws SocketException {
        checkOpen();
        if (on && seconds < 0) {
            throw new IllegalArgumentException("invalid value for SO_LINGER");
        }
        linger = on ? Math.min(seconds, 65535) : -1;
    }

    public int getSoLinger() throws SocketException {
        checkOpen();
        return linger;
    }

    public void setOOBInline(boolean value) throws SocketException {
        checkOpen();
        outOfBandInline = value;
    }

    public boolean getOOBInline() throws SocketException {
        checkOpen();
        return outOfBandInline;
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

    public void setSoTimeout(int millis) throws SocketException {
        checkOpen();
        if (millis < 0) {
            throw new IllegalArgumentException("timeout can't be negative");
        }
        timeout = millis;
    }

    public int getSoTimeout() throws SocketException {
        checkOpen();
        return timeout;
    }

    public void setTcpNoDelay(boolean on) throws SocketException {
        checkOpen();
        noDelay = on;
    }

    public boolean getTcpNoDelay() throws SocketException {
        checkOpen();
        return noDelay;
    }

    public void setKeepAlive(boolean on) throws SocketException {
        checkOpen();
        keepAlive = on;
    }

    public boolean getKeepAlive() throws SocketException {
        checkOpen();
        return keepAlive;
    }

    public String toString() {
        return "Socket[unconnected]";
    }
}
