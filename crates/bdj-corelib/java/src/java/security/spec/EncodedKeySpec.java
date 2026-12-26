package java.security.spec;

public abstract class EncodedKeySpec implements KeySpec {
    private final byte[] encodedKey;

    public EncodedKeySpec(byte[] encodedKey) {
        this.encodedKey = copy(encodedKey);
    }

    private static byte[] copy(byte[] bytes) {
        byte[] out = new byte[bytes.length];
        System.arraycopy(bytes, 0, out, 0, out.length);
        return out;
    }

    public byte[] getEncoded() {
        return copy(encodedKey);
    }

    public abstract String getFormat();
}
