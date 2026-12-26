package java.security;

import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.IOException;
import java.io.ObjectInputStream;
import java.io.ObjectOutputStream;
import java.io.Serializable;

/** The serialised form of an object, and a signature of it. */
public final class SignedObject implements Serializable {
    private static final long serialVersionUID = 720502720485447167L;

    private byte[] content;
    private byte[] signature;
    private String thealgorithm;

    public SignedObject(Serializable object, PrivateKey key, Signature engine)
            throws IOException, InvalidKeyException, SignatureException {
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        ObjectOutputStream out = new ObjectOutputStream(bytes);
        out.writeObject(object);
        out.close();
        content = bytes.toByteArray();
        engine.initSign(key);
        engine.update(content);
        signature = engine.sign();
        thealgorithm = engine.getAlgorithm();
    }

    public Object getObject() throws IOException, ClassNotFoundException {
        return new ObjectInputStream(new ByteArrayInputStream(content)).readObject();
    }

    public byte[] getSignature() {
        byte[] copy = new byte[signature.length];
        System.arraycopy(signature, 0, copy, 0, copy.length);
        return copy;
    }

    public String getAlgorithm() {
        return thealgorithm;
    }

    public boolean verify(PublicKey key, Signature engine) throws InvalidKeyException, SignatureException {
        engine.initVerify(key);
        engine.update(content);
        return engine.verify(signature);
    }
}
