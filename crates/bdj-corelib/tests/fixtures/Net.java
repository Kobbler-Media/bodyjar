package fix;

import java.io.File;
import java.io.FileWriter;
import java.io.InputStream;
import java.net.DatagramPacket;
import java.net.DatagramSocket;
import java.net.HttpURLConnection;
import java.net.InetAddress;
import java.net.InetSocketAddress;
import java.net.ServerSocket;
import java.net.Socket;
import java.net.SocketAddress;
import java.net.URL;
import java.net.URLConnection;

/** Reaches only loopback and a reserved name, so a JDK with a network answers the same. */
public class Net {
    private static final String REFUSING = "http://127.0.0.1:1/a.html";

    private static URL file(String name, String text) throws Exception {
        File d = new File(System.getProperty("fixture.base"), "net");
        d.mkdirs();
        File f = new File(d, name);
        FileWriter w = new FileWriter(f);
        w.write(text);
        w.close();
        return new URL("file:" + f.getPath());
    }

    private static String read(InputStream in) throws Exception {
        StringBuffer out = new StringBuffer();
        for (int c = in.read(); c >= 0; c = in.read()) {
            out.append((char) c);
        }
        return out.toString();
    }

    static String fileConnections() throws Exception {
        URLConnection c = file("page.html", "hello").openConnection();
        c.setUseCaches(false);
        c.setDoOutput(false);
        String before = Fix.of(c.getDoInput(), c.getDoOutput(), c.getUseCaches());
        c.connect();
        String headers = Fix.of(c.getContentLength(), c.getContentType(), c.getHeaderField("Content-Length"),
                c.getHeaderFieldKey(0), c.getHeaderField(0), c.getHeaderField("nope"), c.getHeaderFieldKey(9),
                c.getLastModified() >= 0, c.getContentEncoding());
        return Fix.of(before, headers, read(c.getInputStream()), c.getURL().getFile(), Fix.thrown(new Fix.Step() {
            public Object run() throws Exception {
                c.setDoInput(true);
                return null;
            }
        }), Fix.thrown(new Fix.Step() {
            public Object run() throws Exception {
                return c.getOutputStream();
            }
        }));
    }

    static String fileUrls() throws Exception {
        file("a b.txt", "spaced");
        URL encoded = file("c.bin", "c");
        String base = encoded.toString();
        String dir = base.substring(0, base.length() - 5);
        URL missing = new URL(dir + "missing.txt");
        return Fix.of(read(new URL(dir + "a%20b.txt").openStream()), encoded.openConnection().getContentType(),
                read(new URL("file://localhost" + encoded.getPath()).openStream()),
                Fix.thrown(new Fix.Step() {
                    public Object run() throws Exception {
                        return missing.openStream();
                    }
                }), Fix.thrown(new Fix.Step() {
                    public Object run() throws Exception {
                        missing.openConnection().connect();
                        return null;
                    }
                }));
    }

    static String directoryListing() throws Exception {
        File d = new File(System.getProperty("fixture.base"), "listed");
        new File(d, "sub").mkdirs();
        new File(d, "b.txt").createNewFile();
        new File(d, "a.txt").createNewFile();
        URLConnection c = new URL("file:" + d.getPath()).openConnection();
        return Fix.of(read(c.getInputStream()), c.getContentType());
    }

    static String httpConnections() throws Exception {
        HttpURLConnection c = (HttpURLConnection) new URL(REFUSING).openConnection();
        c.setRequestProperty("Accept", "a");
        c.setRequestProperty("accept", "b");
        String badMethod = Fix.thrown(new Fix.Step() {
            public Object run() throws Exception {
                c.setRequestMethod("FETCH");
                return null;
            }
        });
        String method = c.getRequestMethod();
        c.setRequestMethod("POST");
        return Fix.of(badMethod, method, c.getRequestMethod(), HttpURLConnection.HTTP_OK,
                HttpURLConnection.HTTP_NOT_FOUND, c.getRequestProperty("ACCEPT"), c.getRequestProperty("Nope"),
                c.getHeaderField("Server"), c.getContentLength(), Fix.thrown(new Fix.Step() {
                    public Object run() throws Exception {
                        return new URL(REFUSING).openConnection().getOutputStream();
                    }
                }));
    }

    static String unreachable() {
        return Fix.of(Fix.thrown(new Fix.Step() {
            public Object run() throws Exception {
                new URL(REFUSING).openConnection().connect();
                return null;
            }
        }), Fix.thrown(new Fix.Step() {
            public Object run() throws Exception {
                return ((HttpURLConnection) new URL(REFUSING).openConnection()).getResponseCode();
            }
        }), Fix.thrown(new Fix.Step() {
            public Object run() throws Exception {
                return new URL("http://host.invalid/").openStream();
            }
        }), Fix.thrown(new Fix.Step() {
            public Object run() throws Exception {
                return new Socket("127.0.0.1", 1);
            }
        }), Fix.thrown(new Fix.Step() {
            public Object run() throws Exception {
                return new Socket("host.invalid", 80);
            }
        }), Fix.thrown(new Fix.Step() {
            public Object run() throws Exception {
                new Socket().connect(new InetSocketAddress("host.invalid", 80), 100);
                return null;
            }
        }), Fix.thrown(new Fix.Step() {
            public Object run() throws Exception {
                return InetAddress.getByName("host.invalid");
            }
        }));
    }

    static String addresses() throws Exception {
        InetAddress a = InetAddress.getByName("192.168.1.200");
        InetAddress local = InetAddress.getByName(null);
        InetAddress named = InetAddress.getByAddress("box", new byte[] {10, 0, 0, 1});
        InetSocketAddress s = new InetSocketAddress(named, 80);
        return Fix.of(a, a.getHostAddress(), Fix.bytes(a.getAddress()), a.hashCode(), a.isLoopbackAddress(), local,
                local.isLoopbackAddress(), named, named.getHostName(), named.equals(InetAddress.getByName("10.0.0.1")),
                InetAddress.getByName("224.0.0.1").isMulticastAddress(), s, s.getPort(), s.getHostName(),
                InetSocketAddress.createUnresolved("nowhere", 1).isUnresolved(), a.getClass().getName());
    }

    static String socketOptions() throws Exception {
        Socket s = new Socket();
        s.setSoLinger(true, 4);
        s.setReuseAddress(true);
        s.setTrafficClass(8);
        s.setOOBInline(true);
        ServerSocket server = new ServerSocket();
        server.setSoTimeout(5);
        DatagramSocket datagrams = new DatagramSocket((SocketAddress) null);
        datagrams.connect(new InetSocketAddress("127.0.0.1", 9));
        DatagramPacket p = new DatagramPacket(new byte[2], 2, new InetSocketAddress("10.0.0.1", 9));
        String open = Fix.of(s.getSoLinger(), s.getOOBInline(), s.isInputShutdown(), s.isOutputShutdown(),
                s.getRemoteSocketAddress(), s.getLocalSocketAddress(), server, server.isBound(), server.getLocalPort(),
                server.getInetAddress(), server.getSoTimeout(), datagrams.getInetAddress(), datagrams.getPort(), p.getSocketAddress());
        server.close();
        datagrams.close();
        return Fix.of(open, server.isClosed(), datagrams.isClosed(), datagrams.getLocalPort(), datagrams.getLocalAddress(),
                Fix.thrown(new Fix.Step() {
                    public Object run() throws Exception {
                        return new ServerSocket().accept();
                    }
                }), Fix.thrown(new Fix.Step() {
                    public Object run() throws Exception {
                        return server.accept();
                    }
                }), Fix.thrown(new Fix.Step() {
                    public Object run() throws Exception {
                        datagrams.send(p);
                        return null;
                    }
                }), Fix.thrown(new Fix.Step() {
                    public Object run() throws Exception {
                        s.setSendBufferSize(0);
                        return null;
                    }
                }), Fix.thrown(new Fix.Step() {
                    public Object run() throws Exception {
                        s.setTrafficClass(256);
                        return null;
                    }
                }), Fix.thrown(new Fix.Step() {
                    public Object run() throws Exception {
                        return new ServerSocket(70000);
                    }
                }), Fix.thrown(new Fix.Step() {
                    public Object run() throws Exception {
                        s.sendUrgentData(1);
                        return null;
                    }
                }));
    }

    static String socketState() throws Exception {
        Socket s = new Socket();
        s.setSoTimeout(5);
        s.setTcpNoDelay(true);
        String open = Fix.of(s, s.isConnected(), s.isClosed(), s.isBound(), s.getInetAddress(), s.getPort(),
                s.getLocalPort(), s.getSoTimeout(), s.getTcpNoDelay(), Fix.thrown(new Fix.Step() {
                    public Object run() throws Exception {
                        return s.getInputStream();
                    }
                }));
        s.close();
        DatagramPacket p = new DatagramPacket(new byte[] {1, 2, 3}, 2, InetAddress.getByName("10.0.0.1"), 9);
        return Fix.of(open, s.isClosed(), p.getLength(), p.getOffset(), p.getAddress(), p.getPort(),
                Fix.thrown(new Fix.Step() {
                    public Object run() throws Exception {
                        s.getSoTimeout();
                        return null;
                    }
                }), Fix.thrown(new Fix.Step() {
                    public Object run() throws Exception {
                        return new DatagramPacket(new byte[1], 2);
                    }
                }));
    }
}
