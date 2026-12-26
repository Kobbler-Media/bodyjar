package java.text;

public class RuleBasedCollator extends Collator {
    private final String rules;
    private final CollationTable table;

    public RuleBasedCollator(String rules) throws ParseException {
        if (rules == null) {
            throw new NullPointerException();
        }
        if (rules.length() == 0) {
            throw new ParseException("Build rules empty.", 0);
        }
        this.rules = rules;
        table = new CollationTable(rules);
    }

    public String getRules() {
        return rules;
    }

    public CollationElementIterator getCollationElementIterator(String source) {
        return new CollationElementIterator(source, table);
    }

    public CollationElementIterator getCollationElementIterator(CharacterIterator source) {
        return new CollationElementIterator(source, table);
    }

    public int compare(String source, String target) {
        if (source == null || target == null) {
            throw new NullPointerException();
        }
        return source.equals(target) ? 0 : key(source).compareTo(key(target));
    }

    private Key key(String source) {
        return new Key(source, table.orders(source, null), getStrength());
    }

    public CollationKey getCollationKey(String source) {
        return source == null ? null : key(source);
    }

    public boolean equals(Object o) {
        return super.equals(o) && rules.equals(((RuleBasedCollator) o).rules);
    }

    public int hashCode() {
        return rules.hashCode();
    }

    /** All primary weights, then all secondary ones, then the tertiary ones, as far as the strength asks. */
    private static final class Key extends CollationKey {
        /** Puts the weights of accents and spaces after those of any letter. */
        private static final int IGNORABLE = 256;

        private final char[] weights;

        Key(String source, int[] orders, int strength) {
            super(source);
            StringBuffer out = new StringBuffer();
            for (int i = 0; i < orders.length; i++) {
                if (orders[i] >>> 16 != 0) {
                    out.append((char) (orders[i] >>> 16));
                }
            }
            for (int level = SECONDARY; level <= Math.min(strength, TERTIARY); level++) {
                out.append('\0');
                for (int i = 0; i < orders.length; i++) {
                    int weight = level == SECONDARY ? orders[i] >> 8 & 255 : orders[i] & 255;
                    if (orders[i] >>> 16 != 0) {
                        out.append((char) (1 + weight));
                    } else if (orders[i] != 0) {
                        out.append((char) (1 + weight + (level == SECONDARY ? IGNORABLE : 0)));
                    }
                }
            }
            if (strength == IDENTICAL) {
                out.append('\0').append(Decompositions.of(source));
            }
            weights = out.toString().toCharArray();
        }

        public int compareTo(CollationKey target) {
            char[] other = ((Key) target).weights;
            int n = Math.min(weights.length, other.length);
            for (int i = 0; i < n; i++) {
                if (weights[i] != other[i]) {
                    return weights[i] < other[i] ? LESS : GREATER;
                }
            }
            return weights.length == other.length ? EQUAL : weights.length < other.length ? LESS : GREATER;
        }

        public byte[] toByteArray() {
            byte[] out = new byte[2 * weights.length];
            for (int i = 0; i < weights.length; i++) {
                out[2 * i] = (byte) (weights[i] >> 8);
                out[2 * i + 1] = (byte) weights[i];
            }
            return out;
        }

        public boolean equals(Object o) {
            return o instanceof Key && compareTo((Key) o) == 0;
        }

        public int hashCode() {
            return new String(weights).hashCode();
        }
    }
}
