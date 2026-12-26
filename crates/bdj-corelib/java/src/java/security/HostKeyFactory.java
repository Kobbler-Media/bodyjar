package java.security;

import java.io.IOException;
import java.security.spec.InvalidKeySpecException;
import java.security.spec.KeySpec;
import java.security.spec.PKCS8EncodedKeySpec;
import java.security.spec.X509EncodedKeySpec;

/** What the key factories share: encoded specifications, and finding the kind of specification asked for. */
abstract class HostKeyFactory extends KeyFactorySpi {
    abstract PublicKey decodePublic(byte[] encoded) throws IOException;

    abstract PrivateKey decodePrivate(byte[] encoded) throws IOException;

    /** Null if {@code spec} is not one of the algorithm's own. */
    abstract PublicKey publicFrom(KeySpec spec);

    abstract PrivateKey privateFrom(KeySpec spec);

    /** The algorithm's own specifications of {@code key}, the preferred one first. */
    abstract KeySpec[] specs(Key key);

    protected PublicKey engineGeneratePublic(KeySpec spec) throws InvalidKeySpecException {
        try {
            PublicKey key = spec instanceof X509EncodedKeySpec
                    ? decodePublic(((X509EncodedKeySpec) spec).getEncoded()) : publicFrom(spec);
            if (key != null) {
                return key;
            }
        } catch (IOException e) {
            throw new InvalidKeySpecException("invalid key format", e);
        }
        throw new InvalidKeySpecException("not a specification of a public key");
    }

    protected PrivateKey engineGeneratePrivate(KeySpec spec) throws InvalidKeySpecException {
        try {
            PrivateKey key = spec instanceof PKCS8EncodedKeySpec
                    ? decodePrivate(((PKCS8EncodedKeySpec) spec).getEncoded()) : privateFrom(spec);
            if (key != null) {
                return key;
            }
        } catch (IOException e) {
            throw new InvalidKeySpecException("invalid key format", e);
        }
        throw new InvalidKeySpecException("not a specification of a private key");
    }

    protected KeySpec engineGetKeySpec(Key key, Class wanted) throws InvalidKeySpecException {
        Key own;
        try {
            own = engineTranslateKey(key);
        } catch (InvalidKeyException e) {
            throw new InvalidKeySpecException("unsupported key", e);
        }
        KeySpec encoded = own instanceof PublicKey ? (KeySpec) new X509EncodedKeySpec(own.getEncoded())
                : new PKCS8EncodedKeySpec(own.getEncoded());
        if (wanted.isInstance(encoded)) {
            return encoded;
        }
        KeySpec[] specs = specs(own);
        for (int i = 0; i < specs.length; i++) {
            if (wanted.isInstance(specs[i])) {
                return specs[i];
            }
        }
        throw new InvalidKeySpecException("the key has no such specification: " + wanted.getName());
    }

    protected Key engineTranslateKey(Key key) throws InvalidKeyException {
        if (key == null) {
            throw new InvalidKeyException("Key must not be null");
        }
        try {
            return key instanceof HostKey ? key : key instanceof PublicKey ? (Key) decodePublic(key.getEncoded())
                    : decodePrivate(key.getEncoded());
        } catch (IOException e) {
            throw new InvalidKeyException("unsupported key", e);
        }
    }
}
