package java.text;

import java.util.Comparator;
import java.util.Locale;

/** Compares text the way a dictionary does; the runtime has one order for every locale. */
public abstract class Collator implements Comparator, Cloneable {
    public static final int PRIMARY = 0;
    public static final int SECONDARY = 1;
    public static final int TERTIARY = 2;
    public static final int IDENTICAL = 3;
    public static final int NO_DECOMPOSITION = 0;
    public static final int CANONICAL_DECOMPOSITION = 1;
    public static final int FULL_DECOMPOSITION = 2;

    private static Collator root;

    private int strength = TERTIARY;
    private int decomposition = NO_DECOMPOSITION;

    protected Collator() {}

    public static synchronized Collator getInstance() {
        if (root == null) {
            try {
                root = new RuleBasedCollator(DefaultRules.text());
            } catch (ParseException e) {
                throw new IllegalStateException(e.toString());
            }
        }
        return (Collator) root.clone();
    }

    public static Collator getInstance(Locale locale) {
        return getInstance();
    }

    public static synchronized Locale[] getAvailableLocales() {
        return new Locale[] {Locale.US};
    }

    public abstract int compare(String source, String target);

    public int compare(Object a, Object b) {
        return compare((String) a, (String) b);
    }

    public abstract CollationKey getCollationKey(String source);

    public boolean equals(String source, String target) {
        return compare(source, target) == 0;
    }

    public synchronized int getStrength() {
        return strength;
    }

    public synchronized void setStrength(int newStrength) {
        if (newStrength < PRIMARY || newStrength > IDENTICAL) {
            throw new IllegalArgumentException("Incorrect comparison level.");
        }
        strength = newStrength;
    }

    public synchronized int getDecomposition() {
        return decomposition;
    }

    /** Accented Latin letters are always taken apart; the mode is only remembered. */
    public synchronized void setDecomposition(int mode) {
        if (mode < NO_DECOMPOSITION || mode > FULL_DECOMPOSITION) {
            throw new IllegalArgumentException("Wrong decomposition mode.");
        }
        decomposition = mode;
    }

    public Object clone() {
        return super.clone();
    }

    public boolean equals(Object that) {
        return that != null && getClass() == that.getClass() && strength == ((Collator) that).strength
                && decomposition == ((Collator) that).decomposition;
    }

    public abstract int hashCode();
}
