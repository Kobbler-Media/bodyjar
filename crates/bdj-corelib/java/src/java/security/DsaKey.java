package java.security;

import java.io.IOException;
import java.math.BigInteger;
import java.security.interfaces.DSAKey;
import java.security.interfaces.DSAParams;
import java.security.spec.DSAParameterSpec;

abstract class DsaKey extends HostKey implements DSAKey {
    static final String OID = "1.2.840.10040.4.1";

    private final DSAParams params;

    DsaKey(byte[] encoded, DSAParams params) {
        super("DSA", encoded);
        this.params = params;
    }

    static byte[] algorithm(DSAParams params) {
        byte[] numbers = Der.encode(Der.SEQUENCE,
                new byte[][] {Der.encode(params.getP()), Der.encode(params.getQ()), Der.encode(params.getG())});
        return Der.encode(Der.SEQUENCE, new byte[][] {Der.encodeOid(OID), numbers});
    }

    static DSAParams readParams(Der identifier) throws IOException {
        Der numbers = parameters(identifier, OID);
        if (numbers == null || numbers.tag != Der.SEQUENCE) {
            throw new IOException("DSA key without parameters");
        }
        BigInteger p = numbers.next(Der.INTEGER).integer();
        BigInteger q = numbers.next(Der.INTEGER).integer();
        return new DSAParameterSpec(p, q, numbers.next(Der.INTEGER).integer());
    }

    public DSAParams getParams() {
        return params;
    }
}
