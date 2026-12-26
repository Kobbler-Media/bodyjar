package java.security;

/** The algorithms the runtime itself has, under the provider names discs know from Sun's runtime. */
final class HostProvider extends Provider {
    private static final String[] SUN = {
        "MessageDigest.MD5", "MessageDigest.SHA", "MessageDigest.SHA-224", "MessageDigest.SHA-256",
        "MessageDigest.SHA-384", "MessageDigest.SHA-512", "SecureRandom.NativePRNG", "SecureRandom.SHA1PRNG",
        "Signature.SHA1withDSA", "KeyFactory.DSA", "CertificateFactory.X.509",
    };
    private static final String[] SUN_ALIASES = {
        "MessageDigest.SHA-1", "SHA", "MessageDigest.SHA1", "SHA", "Signature.DSA", "SHA1withDSA",
        "Signature.DSS", "SHA1withDSA", "Signature.SHA/DSA", "SHA1withDSA", "Signature.SHA-1/DSA", "SHA1withDSA",
        "Signature.SHA1/DSA", "SHA1withDSA", "Signature.SHAwithDSA", "SHA1withDSA",
        "Signature.1.2.840.10040.4.3", "SHA1withDSA", "KeyFactory.1.2.840.10040.4.1", "DSA",
        "CertificateFactory.X509", "X.509",
    };
    private static final String[] RSA = {
        "Signature.MD5withRSA", "Signature.SHA1withRSA", "Signature.SHA224withRSA", "Signature.SHA256withRSA",
        "Signature.SHA384withRSA", "Signature.SHA512withRSA", "KeyFactory.RSA",
    };
    private static final String[] RSA_ALIASES = {
        "Signature.1.2.840.113549.1.1.4", "MD5withRSA", "Signature.1.2.840.113549.1.1.5", "SHA1withRSA",
        "Signature.1.2.840.113549.1.1.14", "SHA224withRSA", "Signature.1.2.840.113549.1.1.11", "SHA256withRSA",
        "Signature.1.2.840.113549.1.1.12", "SHA384withRSA", "Signature.1.2.840.113549.1.1.13", "SHA512withRSA",
        "KeyFactory.1.2.840.113549.1.1.1", "RSA",
    };

    private HostProvider(String name, String info, String[] services, String[] aliases) {
        super(name, 1.4, info);
        for (int i = 0; i < services.length; i++) {
            put(services[i], "built in");
        }
        for (int i = 0; i < aliases.length; i += 2) {
            put("Alg.Alias." + aliases[i], aliases[i + 1]);
        }
    }

    static HostProvider sun() {
        return new HostProvider("SUN", "Digests, random numbers, DSA and X.509 certificates", SUN, SUN_ALIASES);
    }

    static HostProvider rsa() {
        return new HostProvider("SunRsaSign", "RSA signatures", RSA, RSA_ALIASES);
    }

    Object implementation(String type, String algorithm) throws NoSuchAlgorithmException {
        String name = resolved(type, algorithm);
        if (ignoringCase(type + "." + name) == null) {
            return null;
        }
        if (type.equals("MessageDigest")) {
            return new HostDigest(algorithm, HostDigest.length(name));
        }
        if (type.equals("SecureRandom")) {
            return name.equalsIgnoreCase("SHA1PRNG") ? (Object) new DigestRandom() : new HostRandom();
        }
        if (type.equals("KeyFactory")) {
            return name.equalsIgnoreCase("RSA") ? (Object) new RsaKeyFactory() : new DsaKeyFactory();
        }
        if (type.equals("Signature")) {
            String digest = name.substring(0, name.toLowerCase().indexOf("with"));
            return name.toUpperCase().endsWith("RSA") ? (Object) new RsaSignature(algorithm, digest)
                    : new DsaSignature(algorithm);
        }
        try {
            // Its class is not public outside java.security.cert.
            return Class.forName("java.security.cert.DerCertificateFactory").newInstance();
        } catch (Exception e) {
            throw new NoSuchAlgorithmException(algorithm, e);
        }
    }
}
