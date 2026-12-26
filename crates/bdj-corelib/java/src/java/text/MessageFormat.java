package java.text;

import java.util.Date;
import java.util.Locale;

public class MessageFormat extends Format {
    private String pattern;
    /** {@code literals[i]} precedes argument {@code numbers[i]}; the last literal ends the text. */
    private String[] literals;
    private int[] numbers;
    private Format[] formats;
    private Locale locale = Locale.getDefault();

    public MessageFormat(String pattern) {
        applyPattern(pattern);
    }

    public MessageFormat(String pattern, Locale locale) {
        this(pattern);
        this.locale = locale;
    }

    public static String format(String pattern, Object[] arguments) {
        return new MessageFormat(pattern).format(arguments);
    }

    public void applyPattern(String pattern) {
        String[] literals = new String[pattern.length() + 1];
        int[] numbers = new int[pattern.length() + 1];
        Format[] formats = new Format[pattern.length() + 1];
        StringBuffer literal = new StringBuffer();
        boolean quoted = false;
        int n = 0;
        for (int i = 0; i < pattern.length(); i++) {
            char c = pattern.charAt(i);
            if (c == '\'') {
                if (i + 1 < pattern.length() && pattern.charAt(i + 1) == '\'') {
                    literal.append(c);
                    i++;
                } else {
                    quoted = !quoted;
                }
            } else if (c == '{' && !quoted) {
                int end = closing(pattern, i);
                String element = pattern.substring(i + 1, end);
                int comma = element.indexOf(',');
                numbers[n] = number(comma < 0 ? element : element.substring(0, comma));
                formats[n] = comma < 0 ? null : subformat(element.substring(comma + 1));
                literals[n++] = literal.toString();
                literal.setLength(0);
                i = end;
            } else {
                literal.append(c);
            }
        }
        this.literals = new String[n + 1];
        this.numbers = new int[n];
        this.formats = new Format[n];
        System.arraycopy(literals, 0, this.literals, 0, n);
        System.arraycopy(numbers, 0, this.numbers, 0, n);
        System.arraycopy(formats, 0, this.formats, 0, n);
        this.literals[n] = literal.toString();
        this.pattern = pattern;
    }

    private static int closing(String pattern, int open) {
        int depth = 0;
        boolean quoted = false;
        for (int i = open; i < pattern.length(); i++) {
            char c = pattern.charAt(i);
            if (c == '\'') {
                quoted = !quoted;
            } else if (!quoted && c == '{') {
                depth++;
            } else if (!quoted && c == '}' && --depth == 0) {
                return i;
            }
        }
        throw new IllegalArgumentException("Unmatched braces in the pattern.");
    }

    private static int number(String text) {
        int n;
        try {
            n = Integer.parseInt(text.trim());
        } catch (NumberFormatException e) {
            throw new IllegalArgumentException("can't parse argument number: " + text);
        }
        if (n < 0) {
            throw new IllegalArgumentException("negative argument number: " + text);
        }
        return n;
    }

    private static Format subformat(String element) {
        int comma = element.indexOf(',');
        String type = (comma < 0 ? element : element.substring(0, comma)).trim().toLowerCase();
        String style = comma < 0 ? "" : element.substring(comma + 1);
        String name = style.trim().toLowerCase();
        if (type.equals("number")) {
            return name.length() == 0 ? NumberFormat.getInstance()
                    : name.equals("integer") ? NumberFormat.getIntegerInstance()
                    : name.equals("percent") ? NumberFormat.getPercentInstance()
                    : name.equals("currency") ? NumberFormat.getCurrencyInstance() : new DecimalFormat(style);
        }
        int known = name.length() == 0 || name.equals("medium") ? DateFormat.MEDIUM
                : name.equals("short") ? DateFormat.SHORT : name.equals("long") ? DateFormat.LONG
                : name.equals("full") ? DateFormat.FULL : -1;
        if (type.equals("date") || type.equals("time")) {
            return known < 0 ? new SimpleDateFormat(style)
                    : type.equals("date") ? DateFormat.getDateInstance(known) : DateFormat.getTimeInstance(known);
        }
        if (type.equals("choice")) {
            return new ChoiceFormat(style);
        }
        throw new IllegalArgumentException("unknown format type: " + element);
    }

    public final StringBuffer format(Object arguments, StringBuffer out, FieldPosition pos) {
        return format((Object[]) arguments, out, pos);
    }

    public final StringBuffer format(Object[] arguments, StringBuffer out, FieldPosition pos) {
        for (int i = 0; i < numbers.length; i++) {
            out.append(literals[i]);
            if (arguments == null || numbers[i] >= arguments.length) {
                out.append('{').append(numbers[i]).append('}');
            } else {
                String text = text(arguments[numbers[i]], formats[i]);
                boolean nested = formats[i] instanceof ChoiceFormat && text.indexOf('{') >= 0;
                out.append(nested ? new MessageFormat(text, locale).format(arguments) : text);
            }
        }
        return out.append(literals[numbers.length]);
    }

    private static String text(Object argument, Format format) {
        if (argument == null) {
            return "null";
        }
        if (format != null) {
            return format.format(argument);
        }
        if (argument instanceof Number) {
            return NumberFormat.getInstance().format(argument);
        }
        return argument instanceof Date ? DateFormat.getDateTimeInstance(DateFormat.SHORT, DateFormat.SHORT)
                .format((Date) argument) : argument.toString();
    }

    public Object[] parse(String source, ParsePosition pos) {
        int count = 0;
        for (int i = 0; i < numbers.length; i++) {
            count = Math.max(count, numbers[i] + 1);
        }
        Object[] out = new Object[count];
        int at = pos.index;
        for (int i = 0; i < numbers.length; i++) {
            if (!source.startsWith(literals[i], at)) {
                pos.errorIndex = at;
                return null;
            }
            at += literals[i].length();
            if (formats[i] != null) {
                ParsePosition inner = new ParsePosition(at);
                out[numbers[i]] = formats[i].parseObject(source, inner);
                if (inner.index == at) {
                    pos.errorIndex = at;
                    return null;
                }
                at = inner.index;
                continue;
            }
            String next = literals[i + 1];
            int end = next.length() == 0 ? source.length() : source.indexOf(next, at);
            if (end < 0) {
                pos.errorIndex = at;
                return null;
            }
            String value = source.substring(at, end);
            if (!value.equals("{" + numbers[i] + "}")) {
                out[numbers[i]] = value;
            }
            at = end;
        }
        if (!source.startsWith(literals[numbers.length], at)) {
            pos.errorIndex = at;
            return null;
        }
        pos.index = at + literals[numbers.length].length();
        return out;
    }

    public Object[] parse(String source) throws ParseException {
        ParsePosition pos = new ParsePosition(0);
        Object[] out = parse(source, pos);
        if (pos.index == 0) {
            throw new ParseException("MessageFormat parse error!", pos.errorIndex);
        }
        return out;
    }

    public Object parseObject(String source, ParsePosition pos) {
        return parse(source, pos);
    }

    public String toPattern() {
        return pattern;
    }

    public Format[] getFormats() {
        Format[] out = new Format[formats.length];
        System.arraycopy(formats, 0, out, 0, out.length);
        return out;
    }

    /** Formats by the number of the argument they apply to, the last one where an argument is used again. */
    public Format[] getFormatsByArgumentIndex() {
        int count = 0;
        for (int i = 0; i < numbers.length; i++) {
            count = Math.max(count, numbers[i] + 1);
        }
        Format[] out = new Format[count];
        for (int i = 0; i < numbers.length; i++) {
            out[numbers[i]] = formats[i];
        }
        return out;
    }

    public void setFormats(Format[] newFormats) {
        System.arraycopy(newFormats, 0, formats, 0, Math.min(newFormats.length, formats.length));
    }

    public void setFormatsByArgumentIndex(Format[] newFormats) {
        for (int i = 0; i < newFormats.length; i++) {
            setFormatByArgumentIndex(i, newFormats[i]);
        }
    }

    public void setFormatByArgumentIndex(int argument, Format format) {
        for (int i = 0; i < numbers.length; i++) {
            if (numbers[i] == argument) {
                formats[i] = format;
            }
        }
    }

    public Locale getLocale() {
        return locale;
    }

    public void setLocale(Locale locale) {
        this.locale = locale;
    }

    public void setFormat(int element, Format format) {
        formats[element] = format;
    }
}
