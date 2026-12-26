package fix;

import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.InputStream;
import java.math.BigInteger;
import java.security.DigestInputStream;
import java.security.DigestOutputStream;
import java.security.KeyFactory;
import java.security.MessageDigest;
import java.security.PrivateKey;
import java.security.PublicKey;
import java.security.SecureRandom;
import java.security.Security;
import java.security.Signature;
import java.security.cert.CertificateFactory;
import java.security.cert.X509Certificate;
import java.security.interfaces.DSAPrivateKey;
import java.security.interfaces.DSAPublicKey;
import java.security.interfaces.RSAPrivateCrtKey;
import java.security.interfaces.RSAPublicKey;
import java.security.spec.DSAPublicKeySpec;
import java.security.spec.PKCS8EncodedKeySpec;
import java.security.spec.RSAPrivateCrtKeySpec;
import java.security.spec.RSAPrivateKeySpec;
import java.security.spec.RSAPublicKeySpec;
import java.security.spec.X509EncodedKeySpec;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Collection;
import java.util.Collections;
import java.util.Date;
import java.util.Iterator;
import java.util.List;
import java.util.Set;
import javax.security.auth.x500.X500Principal;

public class Crypto {
    private static InputStream in(byte[] bytes) {
        return new ByteArrayInputStream(bytes);
    }

    private static X509Certificate ca() throws Exception {
        return (X509Certificate) CertificateFactory.getInstance("X.509")
                .generateCertificate(in(Keys.bytes(Keys.CA_CERTIFICATE)));
    }

    private static X509Certificate leaf() throws Exception {
        return (X509Certificate) CertificateFactory.getInstance("X509")
                .generateCertificate(in(Keys.LEAF_PEM.getBytes()));
    }

    private static PrivateKey caKey() throws Exception {
        return KeyFactory.getInstance("RSA").generatePrivate(new PKCS8EncodedKeySpec(Keys.bytes(Keys.CA_KEY)));
    }

    private static List sorted(Collection names) {
        List out = new ArrayList(names);
        Collections.sort(out);
        return out;
    }

    static String digestFamily() throws Exception {
        String[] names = {"MD5", "SHA1", "SHA-224"};
        StringBuffer out = new StringBuffer();
        for (int i = 0; i < names.length; i++) {
            MessageDigest d = MessageDigest.getInstance(names[i], "SUN");
            DigestInputStream in = new DigestInputStream(in("xabcabc".getBytes()), d);
            in.on(false);
            int first = in.read();
            in.on(true);
            int n = in.read(new byte[3]) + (in.read() - 'a');
            DigestOutputStream copy = new DigestOutputStream(new ByteArrayOutputStream(), d);
            copy.write("bc".getBytes());
            copy.write('d');
            out.append(Fix.of(first, n, d.getProvider().getName(), Keys.hex(in.getMessageDigest().digest()))).append(';');
        }
        return out.append(Fix.thrown(new Fix.Step() {
            public Object run() throws Exception {
                return MessageDigest.getInstance("MD5", "NOBODY");
            }
        })).append(Fix.thrown(new Fix.Step() {
            public Object run() throws Exception {
                return MessageDigest.getInstance("MD5", "SunRsaSign");
            }
        })).toString();
    }

    static String rsaSignatures() throws Exception {
        String[] names = {"MD5withRSA", "SHA1withRSA", "SHA224withRSA", "SHA256withRSA", "SHA384withRSA", "SHA512withRSA"};
        PublicKey key = ca().getPublicKey();
        StringBuffer out = new StringBuffer();
        for (int i = 0; i < names.length; i++) {
            Signature s = Signature.getInstance(names[i]);
            s.initSign(caKey());
            s.update("ab".getBytes());
            s.update((byte) 'c');
            byte[] signed = s.sign();
            s.initVerify(key);
            s.update("abc".getBytes());
            boolean right = s.verify(signed);
            s.update("abd".getBytes());
            boolean wrong = s.verify(signed);
            signed[20]++;
            s.update("abc".getBytes());
            out.append(Fix.of(Keys.hex(signed), right, wrong, s.verify(signed), s.getAlgorithm(), s.getProvider().getName()))
                    .append(';');
        }
        return out.toString();
    }

    static String signatureStates() throws Exception {
        Signature s = Signature.getInstance("SHA1withRSA");
        String fresh = s.toString();
        String early = Fix.thrown(new Fix.Step() {
            public Object run() throws Exception {
                s.update((byte) 1);
                return null;
            }
        });
        s.initVerify(ca());
        return Fix.of(fresh, early, s, Fix.thrown(new Fix.Step() {
            public Object run() throws Exception {
                return s.sign();
            }
        }), Fix.thrown(new Fix.Step() {
            public Object run() throws Exception {
                return "" + s.verify(new byte[5]);
            }
        }), Fix.thrown(new Fix.Step() {
            public Object run() throws Exception {
                s.initVerify((PublicKey) null);
                return null;
            }
        }), Fix.thrown(new Fix.Step() {
            public Object run() throws Exception {
                return Signature.getInstance("SHA9withNOPE");
            }
        }));
    }

    static String dsaSignatures() throws Exception {
        KeyFactory factory = KeyFactory.getInstance("DSA");
        DSAPublicKey pub = (DSAPublicKey) factory.generatePublic(new X509EncodedKeySpec(Keys.bytes(Keys.DSA_PUBLIC)));
        DSAPrivateKey key = (DSAPrivateKey) factory.generatePrivate(new PKCS8EncodedKeySpec(Keys.bytes(Keys.DSA_KEY)));
        Signature s = Signature.getInstance("DSA");
        s.initVerify(pub);
        s.update("abc".getBytes());
        boolean known = s.verify(Keys.bytes(Keys.DSA_SIGNATURE));
        s.update("abd".getBytes());
        boolean wrong = s.verify(Keys.bytes(Keys.DSA_SIGNATURE));
        s.initSign(key);
        s.update("xyz".getBytes());
        byte[] own = s.sign();
        s.initVerify(pub);
        s.update("xyz".getBytes());
        DSAPublicKeySpec spec = (DSAPublicKeySpec) factory.getKeySpec(pub, DSAPublicKeySpec.class);
        return Fix.of(known, wrong, s.verify(own), Fix.thrown(new Fix.Step() {
            public Object run() throws Exception {
                s.initVerify(ca().getPublicKey());
                return null;
            }
        }), pub.getY().equals(spec.getY()), key.getX().hashCode(), key.getParams().getP().bitLength(), pub.getFormat(),
                key.getFormat(), Keys.hex(pub.getEncoded()).equals(Keys.DSA_PUBLIC),
                Keys.hex(factory.generatePublic(spec).getEncoded()).equals(Keys.DSA_PUBLIC));
    }

    static String keys() throws Exception {
        KeyFactory factory = KeyFactory.getInstance("RSA");
        RSAPrivateCrtKey key = (RSAPrivateCrtKey) caKey();
        RSAPublicKey pub = (RSAPublicKey) factory
                .generatePublic(new RSAPublicKeySpec(key.getModulus(), key.getPublicExponent()));
        RSAPrivateCrtKeySpec crt = (RSAPrivateCrtKeySpec) factory.getKeySpec(key, RSAPrivateCrtKeySpec.class);
        return Fix.of(((Object) pub).equals(ca().getPublicKey()), Keys.hex(pub.getEncoded()).hashCode(), pub.getAlgorithm(),
                pub.getPublicExponent(), Keys.hex(key.getEncoded()).equals(Keys.CA_KEY),
                Keys.hex(factory.generatePrivate(crt).getEncoded()).equals(Keys.CA_KEY),
                crt.getPrimeP().multiply(crt.getPrimeQ()).equals(pub.getModulus()),
                factory.getKeySpec(key, RSAPrivateKeySpec.class) instanceof RSAPrivateKeySpec,
                factory.translateKey(pub) == pub, Fix.thrown(new Fix.Step() {
                    public Object run() throws Exception {
                        return factory.generatePublic(new X509EncodedKeySpec(new byte[] {48, 1, 5}));
                    }
                }), Fix.thrown(new Fix.Step() {
                    public Object run() throws Exception {
                        return factory.getKeySpec(pub, RSAPrivateKeySpec.class);
                    }
                }));
    }

    private static String facts(X509Certificate c) throws Exception {
        boolean[] usage = c.getKeyUsage();
        StringBuffer bits = new StringBuffer();
        for (int i = 0; usage != null && i < usage.length; i++) {
            bits.append(usage[i] ? 1 : 0);
        }
        StringBuffer names = new StringBuffer();
        if (c.getSubjectAlternativeNames() != null) {
            List lines = new ArrayList();
            for (Iterator i = c.getSubjectAlternativeNames().iterator(); i.hasNext();) {
                lines.add(i.next().toString());
            }
            names.append(sorted(lines));
        }
        Set critical = c.getCriticalExtensionOIDs();
        return Fix.of(c.getType(), c.getVersion(), c.getSerialNumber(), c.getSigAlgName(), c.getSigAlgOID(),
                Keys.hex(c.getSignature()).hashCode(), Keys.hex(c.getTBSCertificate()).hashCode(), c.getNotBefore().getTime(),
                c.getNotAfter().getTime(), bits, c.getBasicConstraints(), c.getExtendedKeyUsage(), names, sorted(critical),
                c.getNonCriticalExtensionOIDs().size(), Keys.hex(c.getExtensionValue("2.5.29.15")),
                c.hasUnsupportedCriticalExtension(), c.getSubjectX500Principal().getName(),
                c.getIssuerX500Principal().getName(), c.getPublicKey().getAlgorithm(), Keys.hex(c.getEncoded()).hashCode());
    }

    static String certificates() throws Exception {
        return Fix.of(facts(ca()), facts(leaf()));
    }

    static String certificateChecks() throws Exception {
        leaf().verify(ca().getPublicKey());
        ca().verify(ca().getPublicKey(), "SunRsaSign");
        ca().checkValidity(new Date(ca().getNotAfter().getTime()));
        CertificateFactory factory = CertificateFactory.getInstance("X.509");
        Collection both = factory.generateCertificates(in(Keys.bytes(Keys.BOTH_PKCS7)));
        InputStream twice = in((Keys.LEAF_PEM + Keys.LEAF_PEM).getBytes());
        factory.generateCertificate(twice);
        return Fix.of(leaf().equals(leaf()), leaf().equals(ca()), both.contains(leaf()), both.contains(ca()), both.size(),
                factory.generateCertificate(twice).equals(leaf()), factory.generateCertificates(in(new byte[0])).size(),
                Fix.thrown(new Fix.Step() {
                    public Object run() throws Exception {
                        ca().verify(leaf().getPublicKey());
                        return null;
                    }
                }), Fix.thrown(new Fix.Step() {
                    public Object run() throws Exception {
                        ca().checkValidity(new Date(0));
                        return null;
                    }
                }), Fix.thrown(new Fix.Step() {
                    public Object run() throws Exception {
                        ca().checkValidity(new Date(1L << 42));
                        return null;
                    }
                }), Fix.thrown(new Fix.Step() {
                    public Object run() throws Exception {
                        return factory.generateCertificate(in(new byte[] {48, 3, 2, 1, 5}));
                    }
                }), Fix.thrown(new Fix.Step() {
                    public Object run() throws Exception {
                        return factory.generateCertificate(in(new byte[0]));
                    }
                }), Fix.thrown(new Fix.Step() {
                    public Object run() throws Exception {
                        return CertificateFactory.getInstance("PGP");
                    }
                }));
    }

    static String principals() throws Exception {
        String[] names = {
            "CN=Duke, OU=JavaSoft, O=Sun Microsystems, C=US", "CN=\"a, b\",O=x+OU=y", "cn=duke,  ou=javasoft,o=sun microsystems, c=us",
            "CN=\\#a\\+b, 1.2.3=#0403010203", "EMAILADDRESS=a@b, DC=ex, STREET=1 Road", "CN=  padded  ", "",
        };
        StringBuffer out = new StringBuffer();
        for (int i = 0; i < names.length; i++) {
            X500Principal p = new X500Principal(names[i]);
            out.append(Fix.of(p, p.getName(), p.getName(X500Principal.RFC1779), p.getName(X500Principal.CANONICAL),
                    Keys.hex(p.getEncoded()), p.equals(new X500Principal(names[0])),
                    new X500Principal(p.getEncoded()).equals(p), new X500Principal(in(p.getEncoded())).equals(p))).append(';');
        }
        return out.append(ca().getSubjectX500Principal()).append(Fix.thrown(new Fix.Step() {
            public Object run() {
                return new X500Principal("nonsense");
            }
        })).append(Fix.thrown(new Fix.Step() {
            public Object run() {
                return new X500Principal(new byte[] {1, 2});
            }
        })).toString();
    }

    static String secureRandoms() throws Exception {
        SecureRandom seeded = SecureRandom.getInstance("SHA1PRNG");
        seeded.setSeed(new byte[] {1, 2, 3});
        byte[] first = new byte[50];
        seeded.nextBytes(first);
        String repeatable = Fix.of(Keys.hex(first), seeded.nextInt(), seeded.nextInt(100), seeded.nextDouble());
        seeded.setSeed(77L);
        byte[] a = new byte[16];
        byte[] b = new byte[16];
        new SecureRandom().nextBytes(a);
        new SecureRandom().nextBytes(b);
        return Fix.of(repeatable, seeded.nextInt(), seeded.getAlgorithm(), seeded.getProvider().getName(), Arrays.equals(a, b),
                SecureRandom.getSeed(5).length, new SecureRandom().generateSeed(3).length,
                new BigInteger(200, new SecureRandom()).bitLength() > 100);
    }

    static String providers() throws Exception {
        return Fix.of(Security.getProvider("SUN").getName(), Security.getProvider("Nope"),
                Security.getProviders("Signature.SHA1withRSA")[0].getName(), Security.getProviders("Signature.Nope"),
                Security.getAlgorithms("MessageDigest").contains("SHA-256"), Security.getAlgorithms("Nope").size(),
                Security.getProperty("fix.unset"), Fix.thrown(new Fix.Step() {
                    public Object run() {
                        return Security.getProviders("nonsense");
                    }
                }));
    }
}
