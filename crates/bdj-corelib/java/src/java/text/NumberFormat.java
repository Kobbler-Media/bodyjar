package java.text;

import java.util.Currency;
import java.util.Locale;

public abstract class NumberFormat extends Format {
    public static final int INTEGER_FIELD = 0;
    public static final int FRACTION_FIELD = 1;

    public static class Field extends Format.Field {
        public static final Field INTEGER = new Field("integer", 0);
        public static final Field FRACTION = new Field("fraction", 1);
        public static final Field EXPONENT = new Field("exponent", -1);
        public static final Field DECIMAL_SEPARATOR = new Field("decimal separator", -1);
        public static final Field SIGN = new Field("sign", -1);
        public static final Field GROUPING_SEPARATOR = new Field("grouping separator", -1);
        public static final Field EXPONENT_SYMBOL = new Field("exponent symbol", -1);
        public static final Field PERCENT = new Field("percent", -1);
        public static final Field PERMILLE = new Field("per mille", -1);
        public static final Field CURRENCY = new Field("currency", -1);
        public static final Field EXPONENT_SIGN = new Field("exponent sign", -1);

        private final int number;

        Field(String name, int number) {
            super(name);
            this.number = number;
        }

        int number() {
            return number;
        }
    }

    private int maximumIntegerDigits = 40;
    private int minimumIntegerDigits = 1;
    private int maximumFractionDigits = 3;
    private int minimumFractionDigits;
    private boolean groupingUsed = true;
    private boolean parseIntegerOnly;

    protected NumberFormat() {}

    public static final NumberFormat getInstance() {
        return new DecimalFormat("#,##0.###");
    }

    public static NumberFormat getInstance(Locale locale) {
        return getInstance();
    }

    public static final NumberFormat getNumberInstance() {
        return getInstance();
    }

    public static NumberFormat getNumberInstance(Locale locale) {
        return getInstance();
    }

    public static final NumberFormat getIntegerInstance() {
        NumberFormat f = new DecimalFormat("#,##0");
        f.setParseIntegerOnly(true);
        return f;
    }

    public static NumberFormat getIntegerInstance(Locale locale) {
        return getIntegerInstance();
    }

    public static final NumberFormat getPercentInstance() {
        return new DecimalFormat("#,##0%");
    }

    public static NumberFormat getPercentInstance(Locale locale) {
        return getPercentInstance();
    }

    public static final NumberFormat getCurrencyInstance() {
        return new DecimalFormat("\u00a4#,##0.00");
    }

    public static NumberFormat getCurrencyInstance(Locale locale) {
        return getCurrencyInstance();
    }

    public Currency getCurrency() {
        throw new UnsupportedOperationException();
    }

    public void setCurrency(Currency currency) {
        throw new UnsupportedOperationException();
    }

    public static Locale[] getAvailableLocales() {
        return new Locale[] {Locale.US};
    }

    public StringBuffer format(Object number, StringBuffer out, FieldPosition pos) {
        if (number instanceof Long || number instanceof Integer || number instanceof Short || number instanceof Byte) {
            return format(((Number) number).longValue(), out, pos);
        }
        if (number instanceof Number) {
            return format(((Number) number).doubleValue(), out, pos);
        }
        throw new IllegalArgumentException("Cannot format given Object as a Number");
    }

    public final String format(double number) {
        return format(number, new StringBuffer(), new FieldPosition(0)).toString();
    }

    public final String format(long number) {
        return format(number, new StringBuffer(), new FieldPosition(0)).toString();
    }

    public abstract StringBuffer format(double number, StringBuffer out, FieldPosition pos);

    public abstract StringBuffer format(long number, StringBuffer out, FieldPosition pos);

    public abstract Number parse(String source, ParsePosition pos);

    public Number parse(String source) throws ParseException {
        ParsePosition pos = new ParsePosition(0);
        Number result = parse(source, pos);
        if (pos.index == 0) {
            throw new ParseException("Unparseable number: \"" + source + "\"", pos.errorIndex);
        }
        return result;
    }

    public final Object parseObject(String source, ParsePosition pos) {
        return parse(source, pos);
    }

    public boolean isParseIntegerOnly() {
        return parseIntegerOnly;
    }

    public void setParseIntegerOnly(boolean value) {
        parseIntegerOnly = value;
    }

    public boolean isGroupingUsed() {
        return groupingUsed;
    }

    public void setGroupingUsed(boolean value) {
        groupingUsed = value;
    }

    public int getMaximumIntegerDigits() {
        return maximumIntegerDigits;
    }

    public void setMaximumIntegerDigits(int n) {
        maximumIntegerDigits = Math.max(0, n);
        minimumIntegerDigits = Math.min(minimumIntegerDigits, maximumIntegerDigits);
    }

    public int getMinimumIntegerDigits() {
        return minimumIntegerDigits;
    }

    public void setMinimumIntegerDigits(int n) {
        minimumIntegerDigits = Math.max(0, n);
        maximumIntegerDigits = Math.max(minimumIntegerDigits, maximumIntegerDigits);
    }

    public int getMaximumFractionDigits() {
        return maximumFractionDigits;
    }

    public void setMaximumFractionDigits(int n) {
        maximumFractionDigits = Math.max(0, n);
        minimumFractionDigits = Math.min(minimumFractionDigits, maximumFractionDigits);
    }

    public int getMinimumFractionDigits() {
        return minimumFractionDigits;
    }

    public void setMinimumFractionDigits(int n) {
        minimumFractionDigits = Math.max(0, n);
        maximumFractionDigits = Math.max(minimumFractionDigits, maximumFractionDigits);
    }
}
