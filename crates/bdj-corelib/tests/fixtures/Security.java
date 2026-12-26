package fix;

import java.io.FilePermission;
import java.net.NetPermission;
import java.net.URL;
import java.rmi.AccessException;
import java.rmi.AlreadyBoundException;
import java.rmi.NotBoundException;
import java.rmi.RemoteException;
import java.security.AccessController;
import java.security.AllPermission;
import java.security.CodeSource;
import java.security.GuardedObject;
import java.security.MessageDigest;
import java.security.Permission;
import java.security.PermissionCollection;
import java.security.Permissions;
import java.security.PrivilegedAction;
import java.security.PrivilegedActionException;
import java.security.PrivilegedExceptionAction;
import java.security.ProtectionDomain;
import java.security.SecurityPermission;
import java.security.UnresolvedPermission;
import java.security.cert.Certificate;
import java.util.Enumeration;
import java.util.Random;

public class Security {
    private static String hex(byte[] b) {
        StringBuffer out = new StringBuffer();
        for (int i = 0; i < b.length; i++) {
            out.append(Integer.toHexString(b[i] >> 4 & 15)).append(Integer.toHexString(b[i] & 15));
        }
        return out.toString();
    }

    static String digests() throws Exception {
        String[] names = {"MD5", "sha", "SHA1", "SHA-1", "sha-256", "SHA-384", "SHA-512"};
        StringBuffer out = new StringBuffer();
        for (int i = 0; i < names.length; i++) {
            MessageDigest d = MessageDigest.getInstance(names[i]);
            String empty = hex(d.digest());
            out.append(Fix.of(d.getAlgorithm(), d.getDigestLength(), empty, hex(d.digest("abc".getBytes())))).append(';');
        }
        return out.toString();
    }

    static String digestState() throws Exception {
        MessageDigest d = MessageDigest.getInstance("MD5");
        d.update((byte) 'a');
        d.update("xbcx".getBytes(), 1, 2);
        MessageDigest copy = (MessageDigest) d.clone();
        copy.update((byte) 'd');
        byte[] buf = new byte[20];
        int n = d.digest(buf, 2, 18);
        String first = hex(buf);
        String second = hex(copy.digest());
        d.update((byte) 'z');
        d.reset();
        return Fix.of(n, first, second, hex(d.digest()), MessageDigest.isEqual(new byte[] {1}, new byte[] {1}),
                MessageDigest.isEqual(new byte[] {1}, new byte[] {2}), Fix.thrown(new Fix.Step() {
                    public Object run() throws Exception {
                        return MessageDigest.getInstance("NOPE");
                    }
                }), Fix.thrown(new Fix.Step() {
                    public Object run() throws Exception {
                        return d.digest(new byte[4], 0, 4);
                    }
                }));
    }

    static String privileged() throws Exception {
        Object plain = AccessController.doPrivileged(new PrivilegedAction() {
            public Object run() {
                return "ran";
            }
        });
        String wrapped;
        try {
            AccessController.doPrivileged(new PrivilegedExceptionAction() {
                public Object run() throws Exception {
                    throw new java.io.IOException("inner");
                }
            });
            wrapped = "returned";
        } catch (PrivilegedActionException e) {
            wrapped = Fix.of(e.getException(), e.getCause() == e.getException());
        }
        return Fix.of(plain, wrapped, Fix.thrown(new Fix.Step() {
            public Object run() throws Exception {
                return AccessController.doPrivileged(new PrivilegedExceptionAction() {
                    public Object run() throws Exception {
                        throw new IllegalStateException();
                    }
                });
            }
        }));
    }

    static String rmi() {
        RemoteException e = new AccessException("denied", new IllegalStateException("why"));
        return Fix.of(e.getMessage(), e.getCause(), new NotBoundException("n"), new AlreadyBoundException("a"));
    }

    static String random() {
        Random r = new Random(42);
        byte[] b = new byte[6];
        r.nextBytes(b);
        String first = Fix.of(Fix.bytes(b), r.nextInt(), r.nextInt(10), r.nextInt(16), r.nextInt(1 << 30 | 1),
                r.nextLong(), r.nextBoolean(), r.nextFloat(), r.nextDouble(), r.nextGaussian(), r.nextGaussian());
        r.setSeed(-7);
        int fresh = new Random().nextInt(5);
        return Fix.of(first, r.nextInt(), fresh >= 0 && fresh < 5, Fix.thrown(new Fix.Step() {
            public Object run() throws Exception {
                return new Integer(r.nextInt(0));
            }
        }));
    }

    static String permissions() {
        Permissions all = new Permissions();
        all.add(new SecurityPermission("a.*"));
        all.add(new NetPermission("one"));
        all.add(new FilePermission("/x/-", "read"));
        Permission[] asked = {
            new SecurityPermission("a.b"), new SecurityPermission("b"), new NetPermission("one"), new NetPermission("a.b"),
            new FilePermission("/x/y/z", "read"), new FilePermission("/x/y/z", "write"), new AllPermission(),
            new UnresolvedPermission("no.Such", "n", "a", null),
        };
        StringBuffer out = new StringBuffer();
        for (int round = 0; round < 2; round++) {
            for (int i = 0; i < asked.length; i++) {
                out.append(all.implies(asked[i]) ? 1 : 0);
            }
            out.append(' ');
            all.add(new AllPermission());
        }
        int count = 0;
        for (Enumeration e = all.elements(); e.hasMoreElements(); e.nextElement()) {
            count++;
        }
        PermissionCollection one = new SecurityPermission("a").newPermissionCollection();
        ProtectionDomain domain = new ProtectionDomain(new CodeSource(null, (Certificate[]) null), all);
        return Fix.of(out, count, asked[7], asked[6].getActions(), new AllPermission().equals(asked[6]),
                asked[7].implies(asked[7]), all.isReadOnly(), domain.implies(asked[1]), Fix.thrown(new Fix.Step() {
                    public Object run() {
                        one.add(new NetPermission("n"));
                        return null;
                    }
                }), Fix.thrown(new Fix.Step() {
                    public Object run() {
                        all.add(new NetPermission("n"));
                        return null;
                    }
                }), new GuardedObject("kept", null).getObject());
    }

    static String codeSources() throws Exception {
        String[] urls = {
            "file:/a/-", "file:/a/*", "file:/a", "file:/a/", "file:/a/b.jar", "file:/a/b/c.jar", "http://h/a/-", "http://h/a/x",
            "http://h:81/a/x",
        };
        StringBuffer out = new StringBuffer();
        for (int i = 0; i < urls.length; i++) {
            CodeSource a = new CodeSource(new URL(urls[i]), (Certificate[]) null);
            for (int j = 0; j < urls.length; j++) {
                CodeSource b = new CodeSource(new URL(urls[j]), (Certificate[]) null);
                out.append(a.implies(b) ? 1 : 0).append(a.equals(b) ? 1 : 0);
            }
            out.append(' ');
        }
        CodeSource anywhere = new CodeSource(null, (Certificate[]) null);
        return Fix.of(out, anywhere.implies(new CodeSource(new URL(urls[0]), (Certificate[]) null)), anywhere.implies(null),
                anywhere.getCertificates());
    }
}
