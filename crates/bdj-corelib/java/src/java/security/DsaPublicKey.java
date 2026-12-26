package java.security;

import java.io.IOException;
import java.math.BigInteger;
import java.security.interfaces.DSAParams;
import java.security.interfaces.DSAPublicKey;

final class DsaPublicKey extends DsaKey implements DSAPublicKey {
    private final BigInteger y;

    DsaPublicKey(BigInteger y, DSAParams params) {
        super(encodePublic(algorithm(params), Der.encode(y)), params);
        this.y = y;
    }

    static DsaPublicKey decode(byte[] encoded) throws IOException {
        Der info = Der.of(encoded);
        DSAParams params = readParams(info.next(Der.SEQUENCE));
        return new DsaPublicKey(Der.of(info.next(Der.BIT_STRING).bits()).integer(), params);
    }

    public BigInteger getY() {
        return y;
    }
}
