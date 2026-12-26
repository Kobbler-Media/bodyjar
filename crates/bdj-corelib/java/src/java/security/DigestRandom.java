package java.security;

/** SHA1PRNG: seeded before its first use, it gives the sequence Sun's runtime gives. */
final class DigestRandom extends SecureRandomSpi {
    private final MessageDigest digest = new HostDigest("SHA", 20);
    private byte[] state;
    private byte[] output;
    private int used;

    protected synchronized void engineSetSeed(byte[] seed) {
        if (state != null) {
            digest.update(state);
        }
        state = digest.digest(seed);
        output = null;
    }

    protected synchronized void engineNextBytes(byte[] bytes) {
        if (state == null) {
            engineSetSeed(HostRandom.bytes(20));
        }
        for (int i = 0; i < bytes.length; i++) {
            if (output == null || used == output.length) {
                output = digest.digest(state);
                used = 0;
                advance();
            }
            bytes[i] = output[used++];
        }
    }

    /** {@code state += output + 1}, little-endian. */
    private void advance() {
        int carry = 1;
        boolean changed = false;
        for (int i = 0; i < state.length; i++) {
            int sum = state[i] + output[i] + carry;
            changed |= state[i] != (byte) sum;
            state[i] = (byte) sum;
            carry = sum >> 8;
        }
        if (!changed) {
            state[0]++;
        }
    }

    protected byte[] engineGenerateSeed(int numBytes) {
        return HostRandom.bytes(numBytes);
    }
}
