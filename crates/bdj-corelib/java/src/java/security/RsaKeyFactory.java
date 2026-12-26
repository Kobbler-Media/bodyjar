package java.security;

import java.io.IOException;
import java.math.BigInteger;
import java.security.spec.KeySpec;
import java.security.spec.RSAPrivateCrtKeySpec;
import java.security.spec.RSAPrivateKeySpec;
import java.security.spec.RSAPublicKeySpec;

final class RsaKeyFactory extends HostKeyFactory {
    PublicKey decodePublic(byte[] encoded) throws IOException {
        return RsaPublicKey.decode(encoded);
    }

    PrivateKey decodePrivate(byte[] encoded) throws IOException {
        return RsaPrivateKey.decode(encoded);
    }

    PublicKey publicFrom(KeySpec spec) {
        if (!(spec instanceof RSAPublicKeySpec)) {
            return null;
        }
        RSAPublicKeySpec s = (RSAPublicKeySpec) spec;
        return new RsaPublicKey(s.getModulus(), s.getPublicExponent());
    }

    PrivateKey privateFrom(KeySpec spec) {
        BigInteger zero = BigInteger.ZERO;
        if (spec instanceof RSAPrivateCrtKeySpec) {
            RSAPrivateCrtKeySpec s = (RSAPrivateCrtKeySpec) spec;
            return new RsaPrivateKey(new BigInteger[] {s.getModulus(), s.getPublicExponent(), s.getPrivateExponent(),
                s.getPrimeP(), s.getPrimeQ(), s.getPrimeExponentP(), s.getPrimeExponentQ(), s.getCrtCoefficient()});
        }
        if (spec instanceof RSAPrivateKeySpec) {
            RSAPrivateKeySpec s = (RSAPrivateKeySpec) spec;
            return new RsaPrivateKey(new BigInteger[] {s.getModulus(), zero, s.getPrivateExponent(), zero, zero, zero,
                zero, zero});
        }
        return null;
    }

    KeySpec[] specs(Key key) {
        if (key instanceof RsaPublicKey) {
            RsaPublicKey k = (RsaPublicKey) key;
            return new KeySpec[] {new RSAPublicKeySpec(k.getModulus(), k.getPublicExponent())};
        }
        if (!(key instanceof RsaPrivateKey)) {
            return new KeySpec[0];
        }
        RsaPrivateKey k = (RsaPrivateKey) key;
        KeySpec plain = new RSAPrivateKeySpec(k.getModulus(), k.getPrivateExponent());
        KeySpec crt = new RSAPrivateCrtKeySpec(k.getModulus(), k.getPublicExponent(), k.getPrivateExponent(),
                k.getPrimeP(), k.getPrimeQ(), k.getPrimeExponentP(), k.getPrimeExponentQ(), k.getCrtCoefficient());
        return k.getPublicExponent().signum() == 0 ? new KeySpec[] {plain} : new KeySpec[] {crt, plain};
    }
}
