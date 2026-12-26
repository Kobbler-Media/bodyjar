package java.security;

import java.io.IOException;
import java.math.BigInteger;
import java.security.interfaces.DSAKey;
import java.security.interfaces.DSAParams;
import java.security.interfaces.DSAPrivateKey;
import java.security.interfaces.DSAPublicKey;

/** SHA-1 with DSA, as FIPS 186 defines it. */
final class DsaSignature extends DigestSignature {
    private DSAKey key;

    DsaSignature(String algorithm) throws NoSuchAlgorithmException {
        super(algorithm, "SHA");
    }

    protected void engineInitVerify(PublicKey publicKey) throws InvalidKeyException {
        key = (DSAPublicKey) own(publicKey, publicKey instanceof DSAPublicKey);
    }

    protected void engineInitSign(PrivateKey privateKey) throws InvalidKeyException {
        key = (DSAPrivateKey) own(privateKey, privateKey instanceof DSAPrivateKey);
    }

    private Key own(Key given, boolean usable) throws InvalidKeyException {
        restart();
        Key found = usable ? given : new DsaKeyFactory().engineTranslateKey(given);
        if (!(found instanceof DSAKey) || ((DSAKey) found).getParams() == null) {
            throw new InvalidKeyException("not a DSA key with parameters");
        }
        return found;
    }

    /** The leftmost bits of the digest, as many as the subprime has. */
    private BigInteger message(BigInteger q) {
        BigInteger digest = new BigInteger(1, finish());
        return digest.shiftRight(Math.max(0, 160 - q.bitLength()));
    }

    protected byte[] engineSign() {
        DSAParams in = key.getParams();
        BigInteger q = in.getQ();
        BigInteger z = message(q);
        BigInteger x = ((DSAPrivateKey) key).getX();
        SecureRandom random = appRandom == null ? new SecureRandom() : appRandom;
        BigInteger r;
        BigInteger s;
        do {
            // 64 spare bits make the reduction's bias negligible.
            BigInteger k = new BigInteger(q.bitLength() + 64, random).mod(q.subtract(BigInteger.ONE)).add(BigInteger.ONE);
            r = in.getG().modPow(k, in.getP()).mod(q);
            s = k.modInverse(q).multiply(z.add(x.multiply(r))).mod(q);
        } while (r.signum() == 0 || s.signum() == 0);
        return Der.encode(Der.SEQUENCE, new byte[][] {Der.encode(r), Der.encode(s)});
    }

    protected boolean engineVerify(byte[] signature) throws SignatureException {
        DSAParams in = key.getParams();
        BigInteger q = in.getQ();
        BigInteger z = message(q);
        BigInteger r;
        BigInteger s;
        try {
            Der pair = Der.of(signature);
            r = pair.next(Der.INTEGER).integer();
            s = pair.next(Der.INTEGER).integer();
        } catch (IOException e) {
            throw new SignatureException("Invalid encoding for signature", e);
        }
        if (r.signum() <= 0 || s.signum() <= 0 || r.compareTo(q) >= 0 || s.compareTo(q) >= 0) {
            return false;
        }
        BigInteger w = s.modInverse(q);
        BigInteger left = in.getG().modPow(z.multiply(w).mod(q), in.getP());
        BigInteger right = ((DSAPublicKey) key).getY().modPow(r.multiply(w).mod(q), in.getP());
        return left.multiply(right).mod(in.getP()).mod(q).equals(r);
    }
}
