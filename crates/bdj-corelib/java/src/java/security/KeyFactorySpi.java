package java.security;

import java.security.spec.InvalidKeySpecException;
import java.security.spec.KeySpec;

public abstract class KeyFactorySpi {
    protected abstract PublicKey engineGeneratePublic(KeySpec spec) throws InvalidKeySpecException;

    protected abstract PrivateKey engineGeneratePrivate(KeySpec spec) throws InvalidKeySpecException;

    protected abstract KeySpec engineGetKeySpec(Key key, Class spec) throws InvalidKeySpecException;

    protected abstract Key engineTranslateKey(Key key) throws InvalidKeyException;
}
