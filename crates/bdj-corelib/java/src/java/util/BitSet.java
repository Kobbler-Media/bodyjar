package java.util;

import java.io.Serializable;

public class BitSet implements Cloneable, Serializable {
    private static final long serialVersionUID = 7997698588986878753L;

    /** Bit {@code i} is bit {@code i % 64} of element {@code i / 64}; all beyond the array are clear. */
    private transient long[] bits;

    public BitSet() {
        this(64);
    }

    public BitSet(int nbits) {
        if (nbits < 0) {
            throw new NegativeArraySizeException("nbits < 0: " + nbits);
        }
        bits = new long[elements(nbits)];
    }

    private static int elements(int nbits) {
        return (nbits - 1 >> 6) + 1;
    }

    private static void check(String what, int index) {
        if (index < 0) {
            throw new IndexOutOfBoundsException(what + " < 0: " + index);
        }
    }

    private static void checkRange(int from, int to) {
        check("fromIndex", from);
        check("toIndex", to);
        if (from > to) {
            throw new IndexOutOfBoundsException("fromIndex: " + from + " > toIndex: " + to);
        }
    }

    /** The bits of element {@code e} that lie in a range which reaches into it. */
    private static long mask(int e, int from, int to) {
        long mask = -1L;
        if (e == from >> 6) {
            mask <<= from;
        }
        if (e == to - 1 >> 6) {
            mask &= -1L >>> -to;
        }
        return mask;
    }

    private void makeRoom(int elements) {
        if (elements > bits.length) {
            long[] more = new long[Math.max(elements, bits.length * 2)];
            System.arraycopy(bits, 0, more, 0, bits.length);
            bits = more;
        }
    }

    private long element(int e) {
        return e < bits.length ? bits[e] : 0;
    }

    public boolean get(int i) {
        check("bitIndex", i);
        return (element(i >> 6) >>> i & 1) != 0;
    }

    public void set(int i) {
        check("bitIndex", i);
        makeRoom((i >> 6) + 1);
        bits[i >> 6] |= 1L << i;
    }

    public void clear(int i) {
        check("bitIndex", i);
        if (i >> 6 < bits.length) {
            bits[i >> 6] &= ~(1L << i);
        }
    }

    public void flip(int i) {
        set(i, !get(i));
    }

    public void set(int i, boolean v) {
        if (v) {
            set(i);
        } else {
            clear(i);
        }
    }

    public void set(int from, int to) {
        checkRange(from, to);
        if (from < to) {
            makeRoom(elements(to));
            for (int e = from >> 6; e < elements(to); e++) {
                bits[e] |= mask(e, from, to);
            }
        }
    }

    public void clear(int from, int to) {
        checkRange(from, to);
        if (from < to) {
            for (int e = from >> 6; e < Math.min(elements(to), bits.length); e++) {
                bits[e] &= ~mask(e, from, to);
            }
        }
    }

    public void flip(int from, int to) {
        checkRange(from, to);
        if (from < to) {
            makeRoom(elements(to));
            for (int e = from >> 6; e < elements(to); e++) {
                bits[e] ^= mask(e, from, to);
            }
        }
    }

    public void set(int from, int to, boolean v) {
        if (v) {
            set(from, to);
        } else {
            clear(from, to);
        }
    }

    public void clear() {
        Arrays.fill(bits, 0);
    }

    public BitSet get(int from, int to) {
        checkRange(from, to);
        BitSet part = new BitSet(Math.max(0, Math.min(to, length()) - from));
        for (int i = nextSetBit(from); i >= 0 && i < to; i = nextSetBit(i + 1)) {
            part.set(i - from);
        }
        return part;
    }

    private static int lowest(long v) {
        int low = (int) v;
        return low != 0 ? Integer.numberOfTrailingZeros(low) : 32 + Integer.numberOfTrailingZeros((int) (v >>> 32));
    }

    public int nextSetBit(int from) {
        check("fromIndex", from);
        long wanted = -1L << from;
        for (int e = from >> 6; e < bits.length; e++) {
            long found = bits[e] & wanted;
            if (found != 0) {
                return e * 64 + lowest(found);
            }
            wanted = -1;
        }
        return -1;
    }

    public int nextClearBit(int from) {
        check("fromIndex", from);
        long wanted = -1L << from;
        for (int e = from >> 6; e < bits.length; e++) {
            long found = ~bits[e] & wanted;
            if (found != 0) {
                return e * 64 + lowest(found);
            }
            wanted = -1;
        }
        return Math.max(from, bits.length * 64);
    }

    public int length() {
        for (int e = bits.length - 1; e >= 0; e--) {
            if (bits[e] != 0) {
                int high = (int) (bits[e] >>> 32);
                int below = high == 0 ? 32 : 64;
                return e * 64 + below - Integer.numberOfLeadingZeros(high == 0 ? (int) bits[e] : high);
            }
        }
        return 0;
    }

    public int size() {
        return bits.length * 64;
    }

    public boolean isEmpty() {
        return length() == 0;
    }

    public int cardinality() {
        int count = 0;
        for (int e = 0; e < bits.length; e++) {
            count += Integer.bitCount((int) bits[e]) + Integer.bitCount((int) (bits[e] >>> 32));
        }
        return count;
    }

    public boolean intersects(BitSet other) {
        for (int e = 0; e < bits.length; e++) {
            if ((bits[e] & other.element(e)) != 0) {
                return true;
            }
        }
        return false;
    }

    public void and(BitSet other) {
        for (int e = 0; e < bits.length; e++) {
            bits[e] &= other.element(e);
        }
    }

    public void andNot(BitSet other) {
        for (int e = 0; e < bits.length; e++) {
            bits[e] &= ~other.element(e);
        }
    }

    public void or(BitSet other) {
        int n = elements(other.length());
        makeRoom(n);
        for (int e = 0; e < n; e++) {
            bits[e] |= other.bits[e];
        }
    }

    public void xor(BitSet other) {
        int n = elements(other.length());
        makeRoom(n);
        for (int e = 0; e < n; e++) {
            bits[e] ^= other.bits[e];
        }
    }

    public Object clone() {
        BitSet copy = (BitSet) super.clone();
        copy.bits = new long[bits.length];
        System.arraycopy(bits, 0, copy.bits, 0, bits.length);
        return copy;
    }

    public boolean equals(Object o) {
        if (!(o instanceof BitSet)) {
            return false;
        }
        BitSet other = (BitSet) o;
        for (int e = Math.max(bits.length, other.bits.length) - 1; e >= 0; e--) {
            if (element(e) != other.element(e)) {
                return false;
            }
        }
        return true;
    }

    public int hashCode() {
        long h = 1234;
        for (int e = 0; e < bits.length; e++) {
            h ^= bits[e] * (e + 1);
        }
        return (int) (h ^ h >> 32);
    }

    public String toString() {
        StringBuffer out = new StringBuffer("{");
        for (int i = nextSetBit(0); i >= 0; i = nextSetBit(i + 1)) {
            out.append(out.length() == 1 ? "" : ", ").append(i);
        }
        return out.append('}').toString();
    }
}
