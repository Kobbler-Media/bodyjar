package java.text;

import java.math.BigDecimal;
import java.math.BigInteger;
import java.util.Currency;

public class DecimalFormat extends NumberFormat {
    private DecimalFormatSymbols symbols;
    private String positivePrefix;
    private String positiveSuffix;
    private String negativePrefix;
    private String negativeSuffix;
    /** The same four as a pattern has them: quoted, and with the symbols' own letters. */
    private String positivePrefixPattern;
    private String positiveSuffixPattern;
    private String negativePrefixPattern;
    private String negativeSuffixPattern;
    private int multiplier;
    private int groupingSize;
    private boolean decimalSeparatorAlwaysShown;
    private boolean parseBigDecimal;

    public DecimalFormat() {
        this("#,##0.###");
    }

    public DecimalFormat(String pattern) {
        this(pattern, new DecimalFormatSymbols());
    }

    public DecimalFormat(String pattern, DecimalFormatSymbols symbols) {
        this.symbols = (DecimalFormatSymbols) symbols.clone();
        applyPattern(pattern);
    }

    /** Scientific notation and per-mille are not supported. */
    public void applyPattern(String pattern) {
        multiplier = 1;
        int[] at = {0};
        String prefix = affix(pattern, at);
        positivePrefixPattern = pattern.substring(0, at[0]);
        int left = 0;
        int zeros = 0;
        int right = 0;
        int decimal = -1;
        int grouping = -1;
        for (; at[0] < pattern.length(); at[0]++) {
            char c = pattern.charAt(at[0]);
            if (c == '#') {
                if (zeros > 0) {
                    right++;
                } else {
                    left++;
                }
                if (grouping >= 0 && decimal < 0) {
                    grouping++;
                }
            } else if (c == '0') {
                if (right > 0) {
                    throw new IllegalArgumentException("Unexpected '0' in pattern \"" + pattern + '"');
                }
                zeros++;
                if (grouping >= 0 && decimal < 0) {
                    grouping++;
                }
            } else if (c == ',') {
                grouping = 0;
            } else if (c == '.') {
                if (decimal >= 0) {
                    throw new IllegalArgumentException("Multiple decimal separators in pattern \"" + pattern + '"');
                }
                decimal = left + zeros + right;
            } else {
                break;
            }
        }
        if (at[0] < pattern.length() && pattern.charAt(at[0]) == 'E') {
            throw new IllegalArgumentException("Unsupported exponent in pattern \"" + pattern + '"');
        }
        if (zeros == 0 && left > 0 && decimal >= 0) {
            // "#.##" has one optional integer digit that prints as a zero.
            int n = Math.max(decimal, 1);
            right = left - n;
            left = n - 1;
            zeros = 1;
        }
        if (decimal < 0 && right > 0 || decimal >= 0 && (decimal < left || decimal > left + zeros) || grouping == 0) {
            throw new IllegalArgumentException("Malformed pattern \"" + pattern + '"');
        }
        int from = at[0];
        String suffix = affix(pattern, at);
        positiveSuffixPattern = pattern.substring(from, at[0]);
        int integers = decimal >= 0 ? decimal : left + zeros + right;
        setMinimumIntegerDigits(integers - left);
        setMaximumIntegerDigits(Integer.MAX_VALUE);
        setMaximumFractionDigits(decimal >= 0 ? left + zeros + right - decimal : 0);
        setMinimumFractionDigits(decimal >= 0 ? left + zeros - decimal : 0);
        setGroupingUsed(grouping > 0);
        groupingSize = Math.max(grouping, 0);
        decimalSeparatorAlwaysShown = decimal == 0 || decimal == left + zeros + right;
        positivePrefix = prefix;
        positiveSuffix = suffix;
        negativePrefix = symbols.getMinusSign() + prefix;
        negativeSuffix = suffix;
        negativePrefixPattern = '-' + positivePrefixPattern;
        negativeSuffixPattern = positiveSuffixPattern;
        if (at[0] < pattern.length()) {
            from = ++at[0];
            String negative = affix(pattern, at);
            String negativePattern = pattern.substring(from, at[0]);
            while (at[0] < pattern.length() && "#0,.".indexOf(pattern.charAt(at[0])) >= 0) {
                at[0]++;
            }
            from = at[0];
            String after = affix(pattern, at);
            if (at[0] < pattern.length()) {
                throw new IllegalArgumentException("Unquoted special character in pattern \"" + pattern + '"');
            }
            if (!negative.equals(prefix) || !after.equals(suffix)) {
                negativePrefix = negative;
                negativeSuffix = after;
                negativePrefixPattern = negativePattern;
                negativeSuffixPattern = pattern.substring(from, at[0]);
            }
        }
    }

    /** Reads literal text up to a digit character, {@code ;} or the end. */
    private String affix(String pattern, int[] at) {
        StringBuffer out = new StringBuffer();
        boolean quoted = false;
        for (; at[0] < pattern.length(); at[0]++) {
            char c = pattern.charAt(at[0]);
            if (c == '\'') {
                if (at[0] + 1 < pattern.length() && pattern.charAt(at[0] + 1) == '\'') {
                    out.append(c);
                    at[0]++;
                } else {
                    quoted = !quoted;
                }
            } else if (quoted) {
                out.append(c);
            } else if ("#0,.;".indexOf(c) >= 0) {
                break;
            } else if (c == '%') {
                multiplier = 100;
                out.append(symbols.getPercent());
            } else if (c == '\u2030') {
                throw new IllegalArgumentException("Unsupported per-mille in pattern \"" + pattern + '"');
            } else if (c == '\u00a4') {
                out.append(symbols.getCurrencySymbol());
            } else if (c == '-') {
                out.append(symbols.getMinusSign());
            } else {
                out.append(c);
            }
        }
        return out.toString();
    }

    public void applyLocalizedPattern(String pattern) {
        applyPattern(symbols.unlocalize(pattern));
    }

    public String toLocalizedPattern() {
        return symbols.localize(toPattern());
    }

    public boolean isParseBigDecimal() {
        return parseBigDecimal;
    }

    public void setParseBigDecimal(boolean value) {
        parseBigDecimal = value;
    }

    /** Big numbers keep all their digits. */
    public final StringBuffer format(Object number, StringBuffer out, FieldPosition pos) {
        if (!(number instanceof BigDecimal) && !(number instanceof BigInteger)) {
            return super.format(number, out, pos);
        }
        BigDecimal exact = number instanceof BigDecimal ? (BigDecimal) number : new BigDecimal((BigInteger) number);
        exact = exact.multiply(BigDecimal.valueOf(multiplier));
        if (exact.scale() > getMaximumFractionDigits()) {
            exact = exact.setScale(getMaximumFractionDigits(), BigDecimal.ROUND_HALF_EVEN);
        }
        return plain(exact.signum() < 0, exact.abs().toPlainString(), out, pos);
    }

    public StringBuffer format(long number, StringBuffer out, FieldPosition pos) {
        long product = number * multiplier;
        if (multiplier != 1 && (multiplier == 0 || product / multiplier != number)) {
            return format(BigInteger.valueOf(number), out, pos);
        }
        boolean negative = product < 0;
        String digits = Long.toString(product);
        if (negative) {
            digits = digits.substring(1);
        }
        return number(negative, digits, "", out, pos);
    }

    public StringBuffer format(double number, StringBuffer out, FieldPosition pos) {
        if (Double.isNaN(number)) {
            return out.append(symbols.getNaN());
        }
        boolean negative = number < 0 || number == 0 && 1 / number < 0;
        if (Double.isInfinite(number)) {
            return out.append(negative ? negativePrefix : positivePrefix).append(symbols.getInfinity())
                    .append(negative ? negativeSuffix : positiveSuffix);
        }
        return plain(negative ^ multiplier < 0, Digits.fixed(number * multiplier, getMaximumFractionDigits()), out, pos);
    }

    /** Formats a magnitude in plain notation. */
    private StringBuffer plain(boolean negative, String fixed, StringBuffer out, FieldPosition pos) {
        int dot = fixed.indexOf('.');
        return number(negative, dot < 0 ? fixed : fixed.substring(0, dot), dot < 0 ? "" : fixed.substring(dot + 1), out,
                pos);
    }

    private StringBuffer number(boolean negative, String integer, String fraction, StringBuffer out,
            FieldPosition pos) {
        out.append(negative ? negativePrefix : positivePrefix);
        int from = 0;
        while (from < integer.length() && integer.charAt(from) == '0') {
            from++;
        }
        integer = integer.substring(Math.max(from, integer.length() - getMaximumIntegerDigits()));
        while (integer.length() < getMinimumIntegerDigits()) {
            integer = "0" + integer;
        }
        int end = fraction.length();
        while (end > getMinimumFractionDigits() && fraction.charAt(end - 1) == '0') {
            end--;
        }
        fraction = fraction.substring(0, end);
        while (fraction.length() < getMinimumFractionDigits()) {
            fraction += "0";
        }
        if (integer.length() == 0 && fraction.length() == 0) {
            integer = "0";
        }
        int begin = out.length();
        for (int i = 0; i < integer.length(); i++) {
            int left = integer.length() - i;
            if (i > 0 && isGroupingUsed() && groupingSize > 0 && left % groupingSize == 0) {
                out.append(symbols.getGroupingSeparator());
            }
            out.append(digit(integer.charAt(i)));
        }
        pos.note(INTEGER_FIELD, begin, out.length());
        if (fraction.length() > 0 || decimalSeparatorAlwaysShown) {
            out.append(symbols.getDecimalSeparator());
        }
        begin = out.length();
        for (int i = 0; i < fraction.length(); i++) {
            out.append(digit(fraction.charAt(i)));
        }
        pos.note(FRACTION_FIELD, begin, out.length());
        return out.append(negative ? negativeSuffix : positiveSuffix);
    }

    private char digit(char ascii) {
        return (char) (ascii - '0' + symbols.getZeroDigit());
    }

    public Number parse(String text, ParsePosition pos) {
        int start = pos.index;
        if (text.startsWith(symbols.getNaN(), start)) {
            pos.index = start + symbols.getNaN().length();
            return new Double(Double.NaN);
        }
        boolean positive = text.startsWith(positivePrefix, start);
        boolean negative = text.startsWith(negativePrefix, start);
        if (positive && negative) {
            // The longer prefix is the more specific one.
            positive = positivePrefix.length() >= negativePrefix.length();
            negative = negativePrefix.length() >= positivePrefix.length();
        }
        if (!positive && !negative) {
            pos.errorIndex = start;
            return null;
        }
        int at = start + (positive ? positivePrefix : negativePrefix).length();
        StringBuffer digits = new StringBuffer();
        boolean infinite = text.startsWith(symbols.getInfinity(), at);
        if (infinite) {
            at += symbols.getInfinity().length();
        } else {
            at = digits(text, at, digits);
        }
        positive &= text.startsWith(positiveSuffix, at);
        negative &= text.startsWith(negativeSuffix, at);
        if (positive == negative || !infinite && digits.length() == 0) {
            pos.errorIndex = positive == negative && digits.length() > 0 ? at : start;
            return null;
        }
        pos.index = at + (positive ? positiveSuffix : negativeSuffix).length();
        if (infinite) {
            return new Double(positive ? Double.POSITIVE_INFINITY : Double.NEGATIVE_INFINITY);
        }
        if (parseBigDecimal) {
            BigDecimal exact = new BigDecimal((negative ? "-" : "") + digits);
            return multiplier == 1 ? exact
                    : exact.divide(BigDecimal.valueOf(multiplier), BigDecimal.ROUND_HALF_EVEN);
        }
        double value = Double.parseDouble(digits.toString()) / multiplier;
        if (negative) {
            value = -value;
        }
        if (multiplier == 1 && digits.toString().indexOf('.') < 0) {
            try {
                long exact = Long.parseLong((negative ? "-" : "") + digits);
                return exact == 0 && negative && !isParseIntegerOnly() ? (Number) new Double(-0.0) : new Long(exact);
            } catch (NumberFormatException e) {
                return new Double(value);
            }
        }
        boolean whole = value == (long) value && !(value == 0 && negative && !isParseIntegerOnly())
                && Math.abs(value) < Long.MAX_VALUE;
        return whole ? (Number) new Long((long) value) : new Double(value);
    }

    private int digits(String text, int at, StringBuffer out) {
        boolean fraction = false;
        int separator = -1;
        for (; at < text.length(); at++) {
            char c = text.charAt(at);
            int d = c - symbols.getZeroDigit();
            if (d < 0 || d > 9) {
                d = Character.digit(c, 10);
            }
            if (d >= 0) {
                out.append((char) ('0' + d));
                separator = -1;
            } else if (!fraction && !isParseIntegerOnly() && c == symbols.getDecimalSeparator()) {
                out.append(out.length() == 0 ? "0." : ".");
                fraction = true;
                separator = -1;
            } else if (!fraction && isGroupingUsed() && c == symbols.getGroupingSeparator() && separator < 0) {
                separator = at;
            } else {
                break;
            }
        }
        if (out.toString().equals("0.")) {
            out.setLength(0);
        }
        return separator >= 0 ? separator : at;
    }

    public String toPattern() {
        String number = numberPattern();
        String positive = unquoted(positivePrefixPattern) + number + unquoted(positiveSuffixPattern);
        boolean plain = negativePrefixPattern.equals('-' + positivePrefixPattern)
                && negativeSuffixPattern.equals(positiveSuffixPattern);
        return plain ? positive
                : positive + ';' + unquoted(negativePrefixPattern) + number + unquoted(negativeSuffixPattern);
    }

    private String numberPattern() {
        StringBuffer out = new StringBuffer();
        boolean grouped = isGroupingUsed() && groupingSize > 0;
        int digits = Math.max(groupingSize, getMinimumIntegerDigits()) + 1;
        for (int i = digits; i > 0; i--) {
            out.append(i < digits && grouped && i % groupingSize == 0 ? "," : "");
            out.append(i <= getMinimumIntegerDigits() ? '0' : '#');
        }
        if (getMaximumFractionDigits() > 0 || decimalSeparatorAlwaysShown) {
            out.append('.');
        }
        for (int i = 0; i < getMaximumFractionDigits(); i++) {
            out.append(i < getMinimumFractionDigits() ? '0' : '#');
        }
        return out.toString();
    }

    /** Drops the quotes around text that needs none. */
    private static String unquoted(String affix) {
        for (int i = 0; i < affix.length(); i++) {
            if ("#0,.;%\u2030\u00a4-".indexOf(affix.charAt(i)) >= 0 || affix.startsWith("''", i)) {
                return affix;
            }
        }
        StringBuffer out = new StringBuffer();
        for (int i = 0; i < affix.length(); i++) {
            out.append(affix.charAt(i) == '\'' ? "" : affix.substring(i, i + 1));
        }
        return out.toString();
    }

    /** Text as an affix pattern. */
    private static String quoted(String text) {
        StringBuffer out = new StringBuffer();
        for (int i = 0; i < text.length(); i++) {
            char c = text.charAt(i);
            boolean special = "#0,.;%\u2030\u00a4-".indexOf(c) >= 0;
            out.append(special ? "'" + c + "'" : c == '\'' ? "''" : String.valueOf(c));
        }
        return out.toString();
    }

    public DecimalFormatSymbols getDecimalFormatSymbols() {
        return (DecimalFormatSymbols) symbols.clone();
    }

    public void setDecimalFormatSymbols(DecimalFormatSymbols symbols) {
        this.symbols = (DecimalFormatSymbols) symbols.clone();
        expandAffixes();
    }

    private void expandAffixes() {
        int kept = multiplier;
        positivePrefix = affix(positivePrefixPattern, new int[1]);
        positiveSuffix = affix(positiveSuffixPattern, new int[1]);
        negativePrefix = affix(negativePrefixPattern, new int[1]);
        negativeSuffix = affix(negativeSuffixPattern, new int[1]);
        multiplier = kept;
    }

    public Currency getCurrency() {
        return symbols.getCurrency();
    }

    public void setCurrency(Currency currency) {
        symbols.setCurrency(currency);
        expandAffixes();
    }

    public String getPositivePrefix() {
        return positivePrefix;
    }

    public void setPositivePrefix(String s) {
        positivePrefix = s;
        positivePrefixPattern = quoted(s);
    }

    public String getPositiveSuffix() {
        return positiveSuffix;
    }

    public void setPositiveSuffix(String s) {
        positiveSuffix = s;
        positiveSuffixPattern = quoted(s);
    }

    public String getNegativePrefix() {
        return negativePrefix;
    }

    public void setNegativePrefix(String s) {
        negativePrefix = s;
        negativePrefixPattern = quoted(s);
    }

    public String getNegativeSuffix() {
        return negativeSuffix;
    }

    public void setNegativeSuffix(String s) {
        negativeSuffix = s;
        negativeSuffixPattern = quoted(s);
    }

    public void setMultiplier(int value) {
        multiplier = value;
    }

    public int getMultiplier() {
        return multiplier;
    }

    public int getGroupingSize() {
        return groupingSize;
    }

    public void setGroupingSize(int size) {
        groupingSize = size;
    }

    public boolean isDecimalSeparatorAlwaysShown() {
        return decimalSeparatorAlwaysShown;
    }

    public void setDecimalSeparatorAlwaysShown(boolean value) {
        decimalSeparatorAlwaysShown = value;
    }

    public Object clone() {
        DecimalFormat copy = (DecimalFormat) super.clone();
        copy.symbols = (DecimalFormatSymbols) symbols.clone();
        return copy;
    }
}
