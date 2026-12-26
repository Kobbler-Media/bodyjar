package java.net;

public final class DatagramPacket {
    private byte[] data;
    private int offset;
    private int length;
    private InetAddress address;
    private int port;

    public DatagramPacket(byte[] data, int length) {
        this(data, 0, length);
    }

    public DatagramPacket(byte[] data, int offset, int length) {
        setData(data, offset, length);
        port = -1;
    }

    public DatagramPacket(byte[] data, int length, InetAddress address, int port) {
        this(data, 0, length, address, port);
    }

    public DatagramPacket(byte[] data, int offset, int length, InetAddress address, int port) {
        setData(data, offset, length);
        setAddress(address);
        setPort(port);
    }

    public DatagramPacket(byte[] data, int length, SocketAddress address) throws SocketException {
        this(data, 0, length, address);
    }

    public DatagramPacket(byte[] data, int offset, int length, SocketAddress address) throws SocketException {
        setData(data, offset, length);
        setSocketAddress(address);
    }

    public SocketAddress getSocketAddress() {
        return new InetSocketAddress(address, port);
    }

    public void setSocketAddress(SocketAddress address) {
        if (!(address instanceof InetSocketAddress) || ((InetSocketAddress) address).isUnresolved()) {
            throw new IllegalArgumentException("unsupported address type");
        }
        setAddress(((InetSocketAddress) address).getAddress());
        setPort(((InetSocketAddress) address).getPort());
    }

    public byte[] getData() {
        return data;
    }

    public int getOffset() {
        return offset;
    }

    public int getLength() {
        return length;
    }

    public InetAddress getAddress() {
        return address;
    }

    public int getPort() {
        return port;
    }

    public void setData(byte[] data) {
        setData(data, 0, data.length);
    }

    public void setData(byte[] data, int offset, int length) {
        if (offset < 0 || length < 0 || length > data.length - offset) {
            throw new IllegalArgumentException("illegal length or offset");
        }
        this.data = data;
        this.offset = offset;
        this.length = length;
    }

    public void setLength(int length) {
        setData(data, offset, length);
    }

    public void setAddress(InetAddress address) {
        this.address = address;
    }

    public void setPort(int port) {
        if (port < 0 || port > 65535) {
            throw new IllegalArgumentException("Port out of range:" + port);
        }
        this.port = port;
    }
}
