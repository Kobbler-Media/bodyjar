package java.security;

import java.io.IOException;
import java.math.BigInteger;
import java.security.interfaces.RSAPrivateCrtKey;

/** Numbers follow the order of PKCS #1; those a plain modulus and exponent do not give are zero. */
final class RsaPrivateKey extends HostKey implements RSAPrivateCrtKey {
    private final BigInteger[] numbers;

    /** {@code n, e, d, p, q, dp, dq, qinv}. */
    RsaPrivateKey(BigInteger[] numbers) {
        super("RSA", encodePrivate(RsaPublicKey.ALGORITHM, encode(numbers)));
        this.numbers = numbers;
    }

    private static byte[] encode(BigInteger[] numbers) {
        byte[][] parts = new byte[numbers.length + 1][];
        parts[0] = Der.encode(BigInteger.ZERO);
        for (int i = 0; i < numbers.length; i++) {
            parts[i + 1] = Der.encode(numbers[i]);
        }
        return Der.encode(Der.SEQUENCE, parts);
    }

    static RsaPrivateKey decode(byte[] encoded) throws IOException {
        Der info = Der.of(encoded);
        info.next(Der.INTEGER);
        HostKey.parameters(info.next(Der.SEQUENCE), RsaPublicKey.OID);
        Der key = Der.of(info.next(Der.OCTET_STRING).contents());
        key.next(Der.INTEGER);
        BigInteger[] numbers = new BigInteger[8];
        for (int i = 0; i < numbers.length; i++) {
            numbers[i] = key.next(Der.INTEGER).integer();
        }
        return new RsaPrivateKey(numbers);
    }

    public BigInteger getModulus() {
        return numbers[0];
    }

    public BigInteger getPublicExponent() {
        return numbers[1];
    }

    public BigInteger getPrivateExponent() {
        return numbers[2];
    }

    public BigInteger getPrimeP() {
        return numbers[3];
    }

    public BigInteger getPrimeQ() {
        return numbers[4];
    }

    public BigInteger getPrimeExponentP() {
        return numbers[5];
    }

    public BigInteger getPrimeExponentQ() {
        return numbers[6];
    }

    public BigInteger getCrtCoefficient() {
        return numbers[7];
    }
}
