package java.security;

import java.security.spec.AlgorithmParameterSpec;

public abstract class SignatureSpi {
    protected SecureRandom appRandom;

    protected abstract void engineInitVerify(PublicKey key) throws InvalidKeyException;

    protected abstract void engineInitSign(PrivateKey key) throws InvalidKeyException;

    protected void engineInitSign(PrivateKey key, SecureRandom random) throws InvalidKeyException {
        appRandom = random;
        engineInitSign(key);
    }

    protected abstract void engineUpdate(byte b) throws SignatureException;

    protected abstract void engineUpdate(byte[] b, int off, int len) throws SignatureException;

    protected abstract byte[] engineSign() throws SignatureException;

    protected int engineSign(byte[] out, int offset, int len) throws SignatureException {
        byte[] signature = engineSign();
        if (len < signature.length || out.length - offset < signature.length) {
            throw new SignatureException("insufficient space in the output buffer to store the signature");
        }
        System.arraycopy(signature, 0, out, offset, signature.length);
        return signature.length;
    }

    protected abstract boolean engineVerify(byte[] signature) throws SignatureException;

    protected boolean engineVerify(byte[] signature, int offset, int length) throws SignatureException {
        byte[] part = new byte[length];
        System.arraycopy(signature, offset, part, 0, length);
        return engineVerify(part);
    }

    protected abstract void engineSetParameter(String param, Object value) throws InvalidParameterException;

    protected void engineSetParameter(AlgorithmParameterSpec params) throws InvalidAlgorithmParameterException {
        throw new UnsupportedOperationException();
    }

    protected AlgorithmParameters engineGetParameters() {
        throw new UnsupportedOperationException();
    }

    protected abstract Object engineGetParameter(String param) throws InvalidParameterException;

    public Object clone() {
        return super.clone();
    }
}
