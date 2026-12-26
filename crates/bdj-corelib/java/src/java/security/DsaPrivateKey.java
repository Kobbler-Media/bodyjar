package java.security;

import java.io.IOException;
import java.math.BigInteger;
import java.security.interfaces.DSAParams;
import java.security.interfaces.DSAPrivateKey;

final class DsaPrivateKey extends DsaKey implements DSAPrivateKey {
    private final BigInteger x;

    DsaPrivateKey(BigInteger x, DSAParams params) {
        super(encodePrivate(algorithm(params), Der.encode(x)), params);
        this.x = x;
    }

    static DsaPrivateKey decode(byte[] encoded) throws IOException {
        Der info = Der.of(encoded);
        info.next(Der.INTEGER);
        DSAParams params = readParams(info.next(Der.SEQUENCE));
        return new DsaPrivateKey(Der.of(info.next(Der.OCTET_STRING).contents()).integer(), params);
    }

    public BigInteger getX() {
        return x;
    }
}
