package fix;

import java.io.ByteArrayInputStream;
import java.io.IOException;
import java.net.HttpURLConnection;
import java.net.InetAddress;
import java.net.JarURLConnection;
import java.net.SocketPermission;
import java.net.URI;
import java.net.URISyntaxException;
import java.net.URL;
import java.net.URLConnection;
import java.net.URLDecoder;
import java.net.URLEncoder;
import java.net.URLStreamHandler;
import java.security.PermissionCollection;

public class Uris {
    static String parsing() {
        String[] uris = {
            "http://u%40x:p@h.example:80/a%20b/c;d?q=%E2%82%AC&r#f%41", "mailto:a@b.example", "file:/x/y", "file:///x", "a/b?c",
            "#f", "", "//h", "http://h", "http://h?q", "HTTP://H/%7e", "x://reg_name:abc/p", "http://1.2.3.4:5/", "http://1.2.3/",
            "http://[::1]:80/", "http://[1:2:3:4:5:6:7:8]", "http://[1::2::3]/", "http://[1:2]/", "http://[::1", "http://h:/", "http://a-.b/",
            "http://a..b/", "http://.a/", "http://a./", "http://h:99999999999/", "x:", ":x", "1x:y", "a b", "a%2", "a%zz", "http://", "x:#f",
            "a?b[c]", "a[b", "\u00e9\u20ac", "a\u00a0b", "x:a?b", "http://h/\\", "http://@h/", "http://h/a#b#c", "jar:file:/a.jar!/b",
            "urn:a:b", "a:b:c/d", "./a:b", "http://300.1.1.1/",
        };
        StringBuffer out = new StringBuffer();
        for (int i = 0; i < uris.length; i++) {
            try {
                URI u = new URI(uris[i]);
                out.append(Fix.of(u, u.getScheme(), u.getSchemeSpecificPart(), u.getAuthority(), u.getUserInfo(), u.getHost(),
                        u.getPort(), u.getPath(), u.getRawPath(), u.getQuery(), u.getFragment(), u.isOpaque(), u.isAbsolute(),
                        u.toASCIIString()));
            } catch (URISyntaxException e) {
                out.append(uris[i]).append(" bad");
            }
            out.append('\n');
        }
        return out.toString();
    }

    static String syntaxErrors() {
        String[] uris = {"a b", "1x:y", ":x", "x:", "http://", "a%2", "x:a b", "http://h/a#b c", "http://h/ ?", "http://h/?a b"};
        StringBuffer out = new StringBuffer();
        for (int i = 0; i < uris.length; i++) {
            try {
                new URI(uris[i]);
            } catch (URISyntaxException e) {
                out.append(e.getMessage()).append('/').append(e.getReason()).append('/').append(e.getIndex()).append('\n');
            }
        }
        return out.toString();
    }

    static String resolving() throws Exception {
        String base = "http://a/b/c/d;p?q";
        String[] refs = {
            "g:h", "g", "./g", "g/", "/g", "//g", "?y", "g?y", "#s", "g#s", ";x", "g;x?y#s", ".", "./", "..", "../", "../g", "../..",
            "../../g", "", "../../../g", "/./g", "g.", "..g", "./../g", "./g/.", "g/./h", "g/../h",
        };
        StringBuffer out = new StringBuffer();
        for (int i = 0; i < refs.length; i++) {
            out.append(new URI(base).resolve(refs[i])).append(' ');
        }
        String[] paths = {"a/../b", "../a", "a/./b/", "/../a", "a/..", "./b:c", "x/../b:c", "a//b", "/a/b/../../c", "", "/", "/.", "a/b/.."};
        for (int i = 0; i < paths.length; i++) {
            out.append(new URI(paths[i]).normalize()).append('|');
        }
        String[][] pairs = {{"http://h/a", "http://h/a/b?q"}, {"http://h/a/", "http://h/a"}, {"http://h/a", "http://i/a/b"},
            {"/x", "/x/y#f"}, {"/x", "/xy"}, {"mailto:a", "mailto:b"}, {"http://h/a", "http://h/a"}};
        for (int i = 0; i < pairs.length; i++) {
            out.append(new URI(pairs[i][0]).relativize(new URI(pairs[i][1]))).append(' ');
        }
        return out.toString();
    }

    static String building() throws Exception {
        Fix.Step[] steps = {
            new Fix.Step() {
                public Object run() throws Exception {
                    return new URI("http", "u s", "h", 8, "/a b%20\u20ac", "q #?", "f f");
                }
            }, new Fix.Step() {
                public Object run() throws Exception {
                    return new URI("http", "h", "/p", null);
                }
            },
            new Fix.Step() {
                public Object run() throws Exception {
                    return new URI("http", "::1", "/p", "f");
                }
            }, new Fix.Step() {
                public Object run() throws Exception {
                    return new URI("mailto", "a b@c", "x");
                }
            }, new Fix.Step() {
                public Object run() throws Exception {
                    return new URI(null, null, "a/b", null);
                }
            },
            new Fix.Step() {
                public Object run() throws Exception {
                    return new URI("x", "reg name", "/p", "q", null);
                }
            }, new Fix.Step() {
                public Object run() throws Exception {
                    return new URI("http", "h", "relative", null);
                }
            },
            new Fix.Step() {
                public Object run() throws Exception {
                    return new URI(null, "h", null, null);
                }
            }, new Fix.Step() {
                public Object run() throws Exception {
                    return URI.create("http://h/a").toURL();
                }
            }, new Fix.Step() {
                public Object run() throws Exception {
                    return URI.create("a").toURL();
                }
            },
            new Fix.Step() {
                public Object run() throws Exception {
                    return URI.create("a b");
                }
            }, new Fix.Step() {
                public Object run() throws Exception {
                    return new URI("x://a_b:c").parseServerAuthority();
                }
            }, new Fix.Step() {
                public Object run() throws Exception {
                    return new URL("http://h/a?b#c").toURI();
                }
            },
        };
        StringBuffer out = new StringBuffer();
        for (int i = 0; i < steps.length; i++) {
            out.append(Fix.thrown(steps[i])).append(' ');
        }
        String[] order = {"a", "b", "a?q", "http://h/a", "HTTP://H/a", "http://h:1/a", "mailto:x", "a%2f", "a%2F", "a#f"};
        for (int i = 0; i < order.length; i++) {
            for (int j = 0; j < order.length; j++) {
                URI a = new URI(order[i]);
                URI b = new URI(order[j]);
                int c = a.compareTo(b);
                out.append(c < 0 ? '<' : c > 0 ? '>' : '=').append(a.equals(b) && a.hashCode() == b.hashCode() ? 1 : 0);
            }
        }
        return out.toString();
    }

    static String formEncoding() throws Exception {
        String all = "aZ09-_.*~ !+%&=\u00e9\u20ac\ud83d\ude00";
        return Fix.of(URLEncoder.encode(all, "UTF-8"), URLEncoder.encode(all, "ISO-8859-1"), URLEncoder.encode(all),
                URLDecoder.decode(URLEncoder.encode(all, "UTF-8"), "UTF-8").equals(all), URLDecoder.decode("a%20b+c%E9", "ISO-8859-1"),
                Fix.thrown(new Fix.Step() {
                    public Object run() throws Exception {
                        return URLDecoder.decode("%zz", "UTF-8");
                    }
                }), Fix.thrown(new Fix.Step() {
                    public Object run() throws Exception {
                        return URLDecoder.decode("%2", "UTF-8");
                    }
                }),
                Fix.thrown(new Fix.Step() {
                    public Object run() throws Exception {
                        return URLEncoder.encode("a", "nope");
                    }
                }));
    }

    /** Keeps the whole authority as the host, and opens nothing. */
    private static class Handler extends URLStreamHandler {
        protected URLConnection openConnection(URL url) throws IOException {
            throw new IOException("closed");
        }

        protected int getDefaultPort() {
            return 7;
        }

        protected void parseURL(URL url, String spec, int start, int limit) {
            setURL(url, "own", spec.substring(start, limit), -1, null, null, "/p", null, null);
        }

        protected String toExternalForm(URL url) {
            return "own<" + url.getHost() + ">";
        }
    }

    static String handlers() throws Exception {
        Handler h = new Handler();
        URL own = new URL(null, "own:abc", h);
        return Fix.of(own, own.getDefaultPort(), own.equals(new URL(own, "own:abc")), new URL("own", "x", 3, "/y", h).getPort(),
                Fix.thrown(new Fix.Step() {
                    public Object run() throws Exception {
                        return own.openStream();
                    }
                }), Fix.thrown(new Fix.Step() {
                    public Object run() throws Exception {
                        return new URL("own:abc");
                    }
                }), new URL("http://a@h:8/p?q").getUserInfo(),
                new URL("http://h/").getUserInfo(), new URL(new URL("http://u@h:8/a/b"), "../c?d#e"),
                new URL(new URL("http://h/a/b?c"), "?d"), new URL(new URL("http://h/a?b#c"), ""));
    }

    static String jarConnections() throws Exception {
        JarURLConnection c = (JarURLConnection) new URL("jar:file:/no/such.jar!/a/b%20c.txt").openConnection();
        return Fix.of(c.getJarFileURL(), c.getEntryName(), c.getURL(),
                ((JarURLConnection) new URL("jar:file:/no/such.jar!/").openConnection()).getEntryName(),
                Fix.thrown(new Fix.Step() {
                    public Object run() throws Exception {
                        return new URL("jar:file:/x.jar").openConnection();
                    }
                }));
    }

    static String connectionFacts() throws Exception {
        String[] starts = {"GIF89a", "\u0089PNG\r\n\u001a\n", "<html>", "<?xml version", "plain", "", "\u00ca\u00fe\u00ba\u00be0000"};
        StringBuffer out = new StringBuffer();
        for (int i = 0; i < starts.length; i++) {
            ByteArrayInputStream in = new ByteArrayInputStream(starts[i].getBytes("ISO-8859-1"));
            out.append(URLConnection.guessContentTypeFromStream(in)).append(in.available()).append(' ');
        }
        HttpURLConnection http = (HttpURLConnection) new URL("http://127.0.0.1:1/a").openConnection();
        http.addRequestProperty("K", "1");
        URLConnection dated = new URLConnection(new URL("http://h/")) {
            public void connect() {}

            public String getHeaderField(String name) {
                return name;
            }
        };
        http.setFixedLengthStreamingMode(5);
        return Fix.of(out, http.getRequestProperties(), http.getPermission(), new URL("file:/x").openConnection().getDoInput(),
                dated.getHeaderFieldDate("Tue, 03 Feb 2009 04:05:06 GMT", 1), dated.getHeaderFieldDate("nope", 1),
                URLConnection.getFileNameMap().getContentTypeFor("a.gif"), URLConnection.getDefaultRequestProperty("a"),
                Fix.thrown(new Fix.Step() {
                    public Object run() throws Exception {
                        http.setChunkedStreamingMode(3);
                        return null;
                    }
                }));
    }

    static String addressKinds() throws Exception {
        String[] all = {"127.0.0.1", "0.0.0.0", "10.1.1.1", "172.16.0.1", "172.32.0.1", "192.168.0.1", "169.254.1.1", "8.8.8.8", "224.0.0.1",
            "224.0.1.1", "239.255.0.1", "239.192.0.1", "239.1.1.1"};
        StringBuffer out = new StringBuffer();
        for (int i = 0; i < all.length; i++) {
            InetAddress a = InetAddress.getByName(all[i]);
            boolean[] facts = {a.isLoopbackAddress(), a.isAnyLocalAddress(), a.isLinkLocalAddress(), a.isSiteLocalAddress(),
                a.isMulticastAddress(), a.isMCGlobal(), a.isMCNodeLocal(), a.isMCLinkLocal(), a.isMCSiteLocal(), a.isMCOrgLocal()};
            for (int j = 0; j < facts.length; j++) {
                out.append(facts[j] ? 1 : 0);
            }
            out.append(' ');
        }
        return out.toString();
    }

    static String socketPermissions() {
        String[][] all = {
            {"127.0.0.1:80", "connect"}, {"127.0.0.1:1-", "accept, connect"}, {"127.0.0.1", "resolve"}, {"*.example:80-90", "connect"},
            {"a.example:85", "connect"}, {"*", "listen"}, {"10.0.0.1:-1023", "connect"}, {"10.0.0.1:1024", "connect"},
        };
        StringBuffer out = new StringBuffer();
        PermissionCollection together = new SocketPermission("*", "resolve").newPermissionCollection();
        for (int i = 0; i < all.length; i++) {
            SocketPermission a = new SocketPermission(all[i][0], all[i][1]);
            for (int j = 0; j < all.length; j++) {
                SocketPermission b = new SocketPermission(all[j][0], all[j][1]);
                out.append(i == 4 && j == 4 || a.implies(b) ? 1 : 0).append(a.equals(b) ? 1 : 0);
            }
            out.append(a.getActions()).append(' ');
            together.add(a);
        }
        return Fix.of(out, together.implies(new SocketPermission("127.0.0.1:80", "connect,listen,accept")),
                together.implies(new SocketPermission("9.9.9.9", "connect")),
                Fix.thrown(new Fix.Step() {
                    public Object run() throws Exception {
                        return new SocketPermission("h:9-1", "connect");
                    }
                }), Fix.thrown(new Fix.Step() {
                    public Object run() throws Exception {
                        return new SocketPermission("h", "fly");
                    }
                }));
    }
}
