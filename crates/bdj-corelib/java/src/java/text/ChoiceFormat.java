package java.text;

import java.util.Arrays;

/** Picks a text by the range a number falls in: {@code 0#none|1#one|1<many}. */
public class ChoiceFormat extends NumberFormat {
    private double[] limits;
    private String[] formats;

    public ChoiceFormat(String newPattern) {
        applyPattern(newPattern);
    }

    public ChoiceFormat(double[] limits, String[] formats) {
        setChoices(limits, formats);
    }

    public void applyPattern(String newPattern) {
        double[] limits = new double[newPattern.length()];
        String[] formats = new String[newPattern.length()];
        int n = 0;
        StringBuffer part = new StringBuffer();
        boolean quoted = false;
        boolean inFormat = false;
        for (int i = 0; i <= newPattern.length(); i++) {
            char c = i < newPattern.length() ? newPattern.charAt(i) : '|';
            if (c == '\'' && i + 1 < newPattern.length() && newPattern.charAt(i + 1) == '\'') {
                part.append(c);
                i++;
            } else if (c == '\'') {
                quoted = !quoted;
            } else if (!quoted && !inFormat && (c == '#' || c == '<' || c == '\u2264')) {
                limits[n] = limit(part.toString().trim(), c == '<');
                if (n > 0 && limits[n] <= limits[n - 1]) {
                    throw new IllegalArgumentException("Incorrect order of intervals, must be in ascending order");
                }
                part.setLength(0);
                inFormat = true;
            } else if ((!quoted || i == newPattern.length()) && c == '|') {
                if (inFormat) {
                    formats[n++] = part.toString();
                } else if (i < newPattern.length() || part.length() > 0) {
                    throw new IllegalArgumentException("Each interval must contain a number before a format");
                }
                part.setLength(0);
                inFormat = false;
            } else {
                part.append(c);
            }
        }
        this.limits = new double[n];
        this.formats = new String[n];
        System.arraycopy(limits, 0, this.limits, 0, n);
        System.arraycopy(formats, 0, this.formats, 0, n);
    }

    private static double limit(String text, boolean exclusive) {
        double value = text.equals("\u221e") ? Double.POSITIVE_INFINITY
                : text.equals("-\u221e") ? Double.NEGATIVE_INFINITY : Double.parseDouble(text);
        return exclusive && !Double.isInfinite(value) ? nextDouble(value) : value;
    }

    public String toPattern() {
        StringBuffer out = new StringBuffer();
        for (int i = 0; i < limits.length; i++) {
            out.append(i == 0 ? "" : "|");
            double below = previousDouble(limits[i]);
            // A limit just above a rounder number was written with "<".
            boolean exclusive = !(Math.abs(Math.IEEEremainder(limits[i], 1)) < Math.abs(Math.IEEEremainder(below, 1)));
            double shown = exclusive ? below : limits[i];
            if (Double.isInfinite(limits[i])) {
                out.append(limits[i] < 0 ? "-\u221e" : "\u221e");
            } else {
                out.append(shown);
            }
            out.append(exclusive ? '<' : '#');
            boolean quoted = formats[i].indexOf('<') >= 0 || formats[i].indexOf('#') >= 0
                    || formats[i].indexOf('\u2264') >= 0 || formats[i].indexOf('|') >= 0;
            out.append(quoted ? "'" : "");
            for (int j = 0; j < formats[i].length(); j++) {
                char c = formats[i].charAt(j);
                out.append(c == '\'' ? "''" : String.valueOf(c));
            }
            out.append(quoted ? "'" : "");
        }
        return out.toString();
    }

    public void setChoices(double[] limits, String[] formats) {
        if (limits.length != formats.length) {
            throw new IllegalArgumentException("Input arrays must be of the same length.");
        }
        this.limits = new double[limits.length];
        this.formats = new String[formats.length];
        System.arraycopy(limits, 0, this.limits, 0, limits.length);
        System.arraycopy(formats, 0, this.formats, 0, formats.length);
    }

    public double[] getLimits() {
        double[] out = new double[limits.length];
        System.arraycopy(limits, 0, out, 0, out.length);
        return out;
    }

    public Object[] getFormats() {
        Object[] out = new String[formats.length];
        System.arraycopy(formats, 0, out, 0, out.length);
        return out;
    }

    public StringBuffer format(long number, StringBuffer out, FieldPosition pos) {
        return format((double) number, out, pos);
    }

    /** What is below every limit, and what is not a number, gets the first text. */
    public StringBuffer format(double number, StringBuffer out, FieldPosition pos) {
        int i = 0;
        while (i + 1 < limits.length && number >= limits[i + 1]) {
            i++;
        }
        return out.append(formats[i]);
    }

    /** The limit of the longest text that is there. */
    public Number parse(String text, ParsePosition pos) {
        int start = pos.index;
        int furthest = start;
        double best = Double.NaN;
        for (int i = 0; i < formats.length; i++) {
            int end = start + formats[i].length();
            if (end > furthest && text.startsWith(formats[i], start)) {
                furthest = end;
                best = limits[i];
            }
        }
        pos.index = furthest;
        if (furthest == start) {
            pos.errorIndex = furthest;
        }
        return new Double(best);
    }

    public static final double nextDouble(double d) {
        return nextDouble(d, true);
    }

    public static final double previousDouble(double d) {
        return nextDouble(d, false);
    }

    /** The closest double above {@code d}, or below it. */
    public static double nextDouble(double d, boolean positive) {
        if (Double.isNaN(d) || d == (positive ? Double.POSITIVE_INFINITY : Double.NEGATIVE_INFINITY)) {
            return d;
        }
        if (d == 0) {
            return Double.longBitsToDouble(positive ? 1 : 1L << 63 | 1);
        }
        return Double.longBitsToDouble(Double.doubleToLongBits(d) + (d > 0 == positive ? 1 : -1));
    }

    public Object clone() {
        return super.clone();
    }

    public boolean equals(Object o) {
        return o instanceof ChoiceFormat && Arrays.equals(limits, ((ChoiceFormat) o).limits)
                && Arrays.equals(formats, ((ChoiceFormat) o).formats);
    }

    public int hashCode() {
        return limits.length == 0 ? 0 : limits.length ^ formats[limits.length - 1].hashCode();
    }
}
