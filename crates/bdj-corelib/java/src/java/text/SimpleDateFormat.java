package java.text;

import java.util.Calendar;
import java.util.Date;
import java.util.GregorianCalendar;
import java.util.Locale;
import java.util.TimeZone;

public class SimpleDateFormat extends DateFormat {
    /** Pattern letters, with the DateFormat field and the Calendar field each stands for. */
    static final String LETTERS = "GyMdkHmsSEDFwWahKzZ";
    private static final int[] FORMAT_FIELDS = {0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 17};
    private static final int[] CALENDAR_FIELDS = {
        Calendar.ERA, Calendar.YEAR, Calendar.MONTH, Calendar.DATE, Calendar.HOUR_OF_DAY, Calendar.HOUR_OF_DAY,
        Calendar.MINUTE, Calendar.SECOND, Calendar.MILLISECOND, Calendar.DAY_OF_WEEK, Calendar.DAY_OF_YEAR,
        Calendar.DAY_OF_WEEK_IN_MONTH, Calendar.WEEK_OF_YEAR, Calendar.WEEK_OF_MONTH, Calendar.AM_PM, Calendar.HOUR,
        Calendar.HOUR, Calendar.ZONE_OFFSET, Calendar.ZONE_OFFSET,
    };

    private String pattern;
    private DateFormatSymbols symbols;
    private Date centuryStart;
    /** Parallel runs: a pattern letter with its count, or letter 0 with literal text. */
    private char[] letters;
    private int[] counts;
    private String[] literals;

    public SimpleDateFormat() {
        this("M/d/yy h:mm a");
    }

    public SimpleDateFormat(String pattern) {
        this(pattern, new DateFormatSymbols());
    }

    public SimpleDateFormat(String pattern, Locale locale) {
        this(pattern);
        if (locale == null) {
            throw new NullPointerException();
        }
    }

    public SimpleDateFormat(String pattern, DateFormatSymbols symbols) {
        this.symbols = (DateFormatSymbols) symbols.clone();
        calendar = new GregorianCalendar();
        numberFormat = NumberFormat.getIntegerInstance();
        numberFormat.setGroupingUsed(false);
        applyPattern(pattern);
        Calendar start = new GregorianCalendar();
        start.add(Calendar.YEAR, -80);
        centuryStart = start.getTime();
    }

    public void applyPattern(String pattern) {
        char[] letters = new char[pattern.length()];
        int[] counts = new int[pattern.length()];
        String[] literals = new String[pattern.length()];
        int n = 0;
        for (int i = 0; i < pattern.length();) {
            char c = pattern.charAt(i);
            if (c >= 'a' && c <= 'z' || c >= 'A' && c <= 'Z') {
                if (LETTERS.indexOf(c) < 0) {
                    throw new IllegalArgumentException("Illegal pattern character '" + c + "'");
                }
                int from = i;
                while (i < pattern.length() && pattern.charAt(i) == c) {
                    i++;
                }
                letters[n] = c;
                counts[n++] = i - from;
            } else {
                StringBuffer literal = new StringBuffer();
                i = literal(pattern, i, literal);
                literals[n++] = literal.toString();
            }
        }
        this.letters = new char[n];
        this.counts = new int[n];
        this.literals = new String[n];
        System.arraycopy(letters, 0, this.letters, 0, n);
        System.arraycopy(counts, 0, this.counts, 0, n);
        System.arraycopy(literals, 0, this.literals, 0, n);
        this.pattern = pattern;
    }

    private static int literal(String pattern, int i, StringBuffer out) {
        boolean quoted = false;
        for (; i < pattern.length(); i++) {
            char c = pattern.charAt(i);
            if (c == '\'') {
                if (i + 1 < pattern.length() && pattern.charAt(i + 1) == '\'') {
                    out.append(c);
                    i++;
                } else {
                    quoted = !quoted;
                }
            } else if (!quoted && (c >= 'a' && c <= 'z' || c >= 'A' && c <= 'Z')) {
                return i;
            } else {
                out.append(c);
            }
        }
        if (quoted) {
            throw new IllegalArgumentException("Unterminated quote");
        }
        return i;
    }

    public StringBuffer format(Date date, StringBuffer out, FieldPosition pos) {
        calendar.setTime(date);
        for (int i = 0; i < letters.length; i++) {
            if (letters[i] == 0) {
                out.append(literals[i]);
            } else {
                int begin = out.length();
                formatField(letters[i], counts[i], out);
                pos.note(FORMAT_FIELDS[LETTERS.indexOf(letters[i])], begin, out.length());
            }
        }
        return out;
    }

    private void formatField(char letter, int count, StringBuffer out) {
        int value = calendar.get(CALENDAR_FIELDS[LETTERS.indexOf(letter)]);
        switch (letter) {
            case 'G':
                out.append(symbols.getEras()[value]);
                return;
            case 'y':
                pad(count == 2 ? value % 100 : value, count, out);
                return;
            case 'M':
                if (count >= 3) {
                    out.append((count == 3 ? symbols.getShortMonths() : symbols.getMonths())[value]);
                } else {
                    pad(value + 1, count, out);
                }
                return;
            case 'E':
                out.append((count < 4 ? symbols.getShortWeekdays() : symbols.getWeekdays())[value]);
                return;
            case 'a':
                out.append(symbols.getAmPmStrings()[value]);
                return;
            case 'k':
                pad(value == 0 ? 24 : value, count, out);
                return;
            case 'h':
                pad(value == 0 ? 12 : value, count, out);
                return;
            case 'z':
                out.append(symbols.zoneName(calendar.getTimeZone().getID(), count < 4));
                return;
            case 'Z':
                int minutes = (value + calendar.get(Calendar.DST_OFFSET)) / 60000;
                out.append(minutes < 0 ? '-' : '+');
                minutes = Math.abs(minutes);
                pad(minutes / 60 * 100 + minutes % 60, 4, out);
                return;
            default:
                pad(value, count, out);
        }
    }

    private static void pad(int value, int width, StringBuffer out) {
        String digits = Integer.toString(value);
        for (int i = digits.length(); i < width; i++) {
            out.append('0');
        }
        out.append(digits);
    }

    public Date parse(String text, ParsePosition pos) {
        calendar.clear();
        int[] at = {pos.index};
        boolean twoDigitYear = false;
        for (int i = 0; i < letters.length; i++) {
            if (letters[i] == 0) {
                if (!text.startsWith(literals[i], at[0])) {
                    int same = 0;
                    while (at[0] + same < text.length() && text.charAt(at[0] + same) == literals[i].charAt(same)) {
                        same++;
                    }
                    pos.errorIndex = at[0] + same;
                    return null;
                }
                at[0] += literals[i].length();
                continue;
            }
            int from = at[0];
            boolean abutting = i + 1 < letters.length && letters[i + 1] != 0 && isNumeric(i) && isNumeric(i + 1)
                    || i > 0 && letters[i - 1] != 0 && isNumeric(i) && isNumeric(i - 1) && i + 1 < letters.length;
            if (!parseField(letters[i], counts[i], abutting, text, at)) {
                pos.errorIndex = at[0];
                return null;
            }
            twoDigitYear |= letters[i] == 'y' && counts[i] <= 2 && isTwoDigits(text, from, at[0]);
        }
        Date result;
        try {
            result = calendar.getTime();
            if (twoDigitYear && result.before(centuryStart)) {
                calendar.add(Calendar.YEAR, 100);
                result = calendar.getTime();
            }
        } catch (IllegalArgumentException e) {
            pos.errorIndex = at[0];
            return null;
        }
        pos.index = at[0];
        return result;
    }

    private boolean isNumeric(int run) {
        return "GEazZ".indexOf(letters[run]) < 0 && !(letters[run] == 'M' && counts[run] >= 3);
    }

    private static boolean isTwoDigits(String text, int from, int to) {
        String run = text.substring(from, to).trim();
        return run.length() == 2 && Character.isDigit(run.charAt(0)) && Character.isDigit(run.charAt(1));
    }

    /** Sets the calendar field and moves {@code at} past it; on failure {@code at} is where it went wrong. */
    private boolean parseField(char letter, int count, boolean abutting, String text, int[] at) {
        while (at[0] < text.length() && (text.charAt(at[0]) == ' ' || text.charAt(at[0]) == '\t')) {
            at[0]++;
        }
        int field = CALENDAR_FIELDS[LETTERS.indexOf(letter)];
        switch (letter) {
            case 'G':
                return parseName(symbols.getEras(), null, field, text, at);
            case 'E':
                return parseName(symbols.getWeekdays(), symbols.getShortWeekdays(), field, text, at);
            case 'a':
                return parseName(symbols.getAmPmStrings(), null, field, text, at);
            case 'z':
            case 'Z':
                return parseZone(text, at);
            case 'M':
                if (count >= 3) {
                    return parseName(symbols.getMonths(), symbols.getShortMonths(), field, text, at);
                }
                break;
            default:
                break;
        }
        int from = at[0];
        int limit = abutting ? Math.min(text.length(), from + count) : text.length();
        int i = from;
        if (!abutting && i < limit && text.charAt(i) == '-') {
            i++;
        }
        int digits = i;
        while (i < limit && Character.isDigit(text.charAt(i))) {
            i++;
        }
        int value;
        try {
            if (i == digits) {
                return false;
            }
            value = Integer.parseInt(text.substring(from, i));
        } catch (NumberFormatException e) {
            return false;
        }
        at[0] = i;
        if (letter == 'M') {
            value--;
        } else if (letter == 'k' && value == 24 || letter == 'h' && value == 12) {
            value = 0;
        } else if (letter == 'y' && count <= 2 && isTwoDigits(text, from, i)) {
            Calendar century = (Calendar) calendar.clone();
            century.setTime(centuryStart);
            value += century.get(Calendar.YEAR) / 100 * 100;
        }
        calendar.set(field, value);
        return true;
    }

    private boolean parseName(String[] names, String[] shorter, int field, String text, int[] at) {
        int best = -1;
        int length = 0;
        for (int i = 0; i < names.length; i++) {
            for (int form = 0; form < 2; form++) {
                String name = form == 0 ? names[i] : shorter == null ? "" : shorter[i];
                if (name.length() > length && text.regionMatches(true, at[0], name, 0, name.length())) {
                    best = i;
                    length = name.length();
                }
            }
        }
        if (best < 0) {
            return false;
        }
        at[0] += length;
        calendar.set(field, best);
        return true;
    }

    /** {@code GMT}, {@code UTC}, either followed by an offset, or a bare {@code +hhmm} or {@code +hh:mm}. */
    private boolean parseZone(String text, int[] at) {
        int i = at[0];
        boolean named = text.regionMatches(true, i, "GMT", 0, 3) || text.regionMatches(true, i, "UTC", 0, 3);
        if (named) {
            i += 3;
        }
        int offset = 0;
        if (i < text.length() && (text.charAt(i) == '+' || text.charAt(i) == '-')) {
            int end = i + 1;
            while (end < text.length() && end < i + 6
                    && (Character.isDigit(text.charAt(end)) || text.charAt(end) == ':')) {
                end++;
            }
            TimeZone zone = TimeZone.getTimeZone("GMT" + text.substring(i, end));
            if (zone.getID().equals("GMT")) {
                return false;
            }
            offset = zone.getRawOffset();
            i = end;
        } else if (!named) {
            return false;
        }
        at[0] = i;
        calendar.set(Calendar.ZONE_OFFSET, offset);
        calendar.set(Calendar.DST_OFFSET, 0);
        return true;
    }

    public void applyLocalizedPattern(String pattern) {
        applyPattern(Digits.translate(pattern, symbols.getLocalPatternChars(), LETTERS));
    }

    public String toLocalizedPattern() {
        return Digits.translate(pattern, LETTERS, symbols.getLocalPatternChars());
    }

    public String toPattern() {
        return pattern;
    }

    public void set2DigitYearStart(Date start) {
        centuryStart = new Date(start.getTime());
    }

    public Date get2DigitYearStart() {
        return new Date(centuryStart.getTime());
    }

    public DateFormatSymbols getDateFormatSymbols() {
        return (DateFormatSymbols) symbols.clone();
    }

    public void setDateFormatSymbols(DateFormatSymbols symbols) {
        this.symbols = (DateFormatSymbols) symbols.clone();
    }

    public boolean equals(Object o) {
        return o instanceof SimpleDateFormat && pattern.equals(((SimpleDateFormat) o).pattern);
    }

    public int hashCode() {
        return pattern.hashCode();
    }
}
