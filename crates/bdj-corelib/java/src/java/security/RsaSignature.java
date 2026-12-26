package java.security;

import java.math.BigInteger;
import java.security.interfaces.RSAKey;
import java.security.interfaces.RSAPrivateKey;
import java.security.interfaces.RSAPublicKey;

/** The v1.5 signatures of PKCS #1. */
final class RsaSignature extends DigestSignature {
    private final byte[] digestAlgorithm;
    private RSAKey key;

    RsaSignature(String algorithm, String digest) throws NoSuchAlgorithmException {
        super(algorithm, digest.startsWith("SHA") && !digest.equalsIgnoreCase("SHA1")
                ? "SHA-" + digest.substring(3) : digest);
        String oid = digest.equalsIgnoreCase("MD5") ? "1.2.840.113549.2.5"
                : digest.equalsIgnoreCase("SHA1") ? "1.3.14.3.2.26" : "2.16.840.1.101.3.4.2."
                + (digest.endsWith("256") ? 1 : digest.endsWith("384") ? 2 : digest.endsWith("512") ? 3 : 4);
        digestAlgorithm = Der.encode(Der.SEQUENCE, new byte[][] {Der.encodeOid(oid), {Der.NULL, 0}});
    }

    protected void engineInitVerify(PublicKey publicKey) throws InvalidKeyException {
        key = (RSAPublicKey) own(publicKey, publicKey instanceof RSAPublicKey);
    }

    protected void engineInitSign(PrivateKey privateKey) throws InvalidKeyException {
        key = (RSAPrivateKey) own(privateKey, privateKey instanceof RSAPrivateKey);
    }

    private Key own(Key given, boolean usable) throws InvalidKeyException {
        restart();
        Key found = usable ? given : new RsaKeyFactory().engineTranslateKey(given);
        if (!(found instanceof RSAKey)) {
            throw new InvalidKeyException("not an RSA key");
        }
        return found;
    }

    private int length() {
        return (key.getModulus().bitLength() + 7) / 8;
    }

    /** The digest padded to the modulus: {@code 0, 1, ff..., 0, DigestInfo}. */
    private byte[] padded() throws SignatureException {
        byte[] info = Der.encode(Der.SEQUENCE, new byte[][] {digestAlgorithm, Der.encode(Der.OCTET_STRING, finish())});
        byte[] out = new byte[length()];
        int from = out.length - info.length;
        if (from < 11) {
            throw new SignatureException("Key is too short for this signature algorithm");
        }
        out[1] = 1;
        for (int i = 2; i < from - 1; i++) {
            out[i] = -1;
        }
        System.arraycopy(info, 0, out, from, info.length);
        return out;
    }

    /** {@code value} as exactly as many bytes as the modulus has. */
    private byte[] sized(BigInteger value) {
        byte[] bytes = value.toByteArray();
        byte[] out = new byte[length()];
        int skip = Math.max(0, bytes.length - out.length);
        System.arraycopy(bytes, skip, out, out.length - bytes.length + skip, bytes.length - skip);
        return out;
    }

    protected byte[] engineSign() throws SignatureException {
        BigInteger exponent = ((RSAPrivateKey) key).getPrivateExponent();
        return sized(new BigInteger(1, padded()).modPow(exponent, key.getModulus()));
    }

    protected boolean engineVerify(byte[] signature) throws SignatureException {
        byte[] expected = padded();
        if (signature.length != expected.length) {
            throw new SignatureException("Bad signature length: got " + signature.length + " but was expecting "
                    + expected.length);
        }
        BigInteger number = new BigInteger(1, signature);
        BigInteger exponent = ((RSAPublicKey) key).getPublicExponent();
        return number.compareTo(key.getModulus()) < 0
                && MessageDigest.isEqual(sized(number.modPow(exponent, key.getModulus())), expected);
    }
}
