package java.security;

import java.io.IOException;
import java.security.interfaces.DSAParams;
import java.security.spec.DSAParameterSpec;
import java.security.spec.DSAPrivateKeySpec;
import java.security.spec.DSAPublicKeySpec;
import java.security.spec.KeySpec;

final class DsaKeyFactory extends HostKeyFactory {
    PublicKey decodePublic(byte[] encoded) throws IOException {
        return DsaPublicKey.decode(encoded);
    }

    PrivateKey decodePrivate(byte[] encoded) throws IOException {
        return DsaPrivateKey.decode(encoded);
    }

    PublicKey publicFrom(KeySpec spec) {
        if (!(spec instanceof DSAPublicKeySpec)) {
            return null;
        }
        DSAPublicKeySpec s = (DSAPublicKeySpec) spec;
        return new DsaPublicKey(s.getY(), new DSAParameterSpec(s.getP(), s.getQ(), s.getG()));
    }

    PrivateKey privateFrom(KeySpec spec) {
        if (!(spec instanceof DSAPrivateKeySpec)) {
            return null;
        }
        DSAPrivateKeySpec s = (DSAPrivateKeySpec) spec;
        return new DsaPrivateKey(s.getX(), new DSAParameterSpec(s.getP(), s.getQ(), s.getG()));
    }

    KeySpec[] specs(Key key) {
        if (!(key instanceof DsaKey)) {
            return new KeySpec[0];
        }
        DSAParams in = ((DsaKey) key).getParams();
        return new KeySpec[] {key instanceof DsaPublicKey
                ? (KeySpec) new DSAPublicKeySpec(((DsaPublicKey) key).getY(), in.getP(), in.getQ(), in.getG())
                : new DSAPrivateKeySpec(((DsaPrivateKey) key).getX(), in.getP(), in.getQ(), in.getG())};
    }
}
