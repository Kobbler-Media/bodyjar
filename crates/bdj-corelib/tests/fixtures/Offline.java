package fix;

import java.net.DatagramPacket;
import java.net.DatagramSocket;
import java.net.InetAddress;
import java.net.InetSocketAddress;
import java.net.MulticastSocket;
import java.net.ServerSocket;
import java.net.Socket;
import java.net.SocketAddress;
import java.net.URL;

/** Where the runtime differs from a JDK on purpose; tests/jdk.rs has the answers. */
public class Offline {
    static String locators() throws Exception {
        String[] all = {"bd://SOUND:07", "bd://PLAYLIST:00800.ITEM:00001", "bd://JAR:00001/a.txt", "bd:/x"};
        StringBuffer out = new StringBuffer();
        for (int i = 0; i < all.length; i++) {
            URL u = new URL(all[i]);
            out.append(u.toExternalForm().equals(all[i])).append(u.getHost()).append(u.getPort()).append(u.getPath()).append(' ');
        }
        return Fix.of(out, Fix.thrown(new Fix.Step() {
            public Object run() throws Exception {
                return new URL(all[0]).openStream();
            }
        }), new URL(all[0]).equals(new URL(all[0])));
    }

    static String sockets() throws Exception {
        DatagramSocket datagrams = new DatagramSocket((SocketAddress) null);
        DatagramPacket packet = new DatagramPacket(new byte[2], 2, InetAddress.getByName("10.0.0.1"), 9);
        Fix.Step[] steps = {
            new Fix.Step() {
                public Object run() throws Exception {
                    return new ServerSocket(0);
                }
            }, new Fix.Step() {
                public Object run() throws Exception {
                    return new DatagramSocket();
                }
            }, new Fix.Step() {
                public Object run() throws Exception {
                    return new MulticastSocket(5000);
                }
            }, new Fix.Step() {
                public Object run() throws Exception {
                    return new Socket("10.0.0.1", 80);
                }
            },
            new Fix.Step() {
                public Object run() throws Exception {
                    new Socket().bind(new InetSocketAddress(0));
                    return null;
                }
            }, new Fix.Step() {
                public Object run() throws Exception {
                    datagrams.send(packet);
                    return null;
                }
            }, new Fix.Step() {
                public Object run() throws Exception {
                    datagrams.receive(packet);
                    return null;
                }
            }, new Fix.Step() {
                public Object run() throws Exception {
                    return "" + InetAddress.getByName("10.0.0.1").isReachable(1000);
                }
            }, new Fix.Step() {
                public Object run() throws Exception {
                    return new URL("http://10.0.0.1/").getContent();
                }
            },
        };
        StringBuffer out = new StringBuffer();
        for (int i = 0; i < steps.length; i++) {
            out.append(Fix.thrown(steps[i])).append(' ');
        }
        return out.toString();
    }
}
