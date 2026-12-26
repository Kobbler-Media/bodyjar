package java.text;

import java.util.Calendar;
import java.util.Date;
import java.util.Locale;
import java.util.TimeZone;

public abstract class DateFormat extends Format {
    public static final int ERA_FIELD = 0;
    public static final int YEAR_FIELD = 1;
    public static final int MONTH_FIELD = 2;
    public static final int DATE_FIELD = 3;
    public static final int HOUR_OF_DAY1_FIELD = 4;
    public static final int HOUR_OF_DAY0_FIELD = 5;
    public static final int MINUTE_FIELD = 6;
    public static final int SECOND_FIELD = 7;
    public static final int MILLISECOND_FIELD = 8;
    public static final int DAY_OF_WEEK_FIELD = 9;
    public static final int DAY_OF_YEAR_FIELD = 10;
    public static final int DAY_OF_WEEK_IN_MONTH_FIELD = 11;
    public static final int WEEK_OF_YEAR_FIELD = 12;
    public static final int WEEK_OF_MONTH_FIELD = 13;
    public static final int AM_PM_FIELD = 14;
    public static final int HOUR1_FIELD = 15;
    public static final int HOUR0_FIELD = 16;
    public static final int TIMEZONE_FIELD = 17;

    public static final int FULL = 0;
    public static final int LONG = 1;
    public static final int MEDIUM = 2;
    public static final int SHORT = 3;
    public static final int DEFAULT = MEDIUM;

    public static class Field extends Format.Field {
        public static final Field ERA = new Field("era", 0);
        public static final Field YEAR = new Field("year", 1);
        public static final Field MONTH = new Field("month", 2);
        public static final Field DAY_OF_MONTH = new Field("day of month", 3);
        public static final Field HOUR_OF_DAY1 = new Field("hour of day 1", 4);
        public static final Field HOUR_OF_DAY0 = new Field("hour of day", 5);
        public static final Field MINUTE = new Field("minute", 6);
        public static final Field SECOND = new Field("second", 7);
        public static final Field MILLISECOND = new Field("millisecond", 8);
        public static final Field DAY_OF_WEEK = new Field("day of week", 9);
        public static final Field DAY_OF_YEAR = new Field("day of year", 10);
        public static final Field DAY_OF_WEEK_IN_MONTH = new Field("day of week in month", 11);
        public static final Field WEEK_OF_YEAR = new Field("week of year", 12);
        public static final Field WEEK_OF_MONTH = new Field("week of month", 13);
        public static final Field AM_PM = new Field("am pm", 14);
        public static final Field HOUR1 = new Field("hour 1", 15);
        public static final Field HOUR0 = new Field("hour", 16);
        public static final Field TIME_ZONE = new Field("time zone", 17);

        private final int number;

        Field(String name, int number) {
            super(name);
            this.number = number;
        }

        int number() {
            return number;
        }
    }

    private static final String[] DATES = {"EEEE, MMMM d, yyyy", "MMMM d, yyyy", "MMM d, yyyy", "M/d/yy"};
    private static final String[] TIMES = {"h:mm:ss a z", "h:mm:ss a z", "h:mm:ss a", "h:mm a"};

    protected Calendar calendar;
    protected NumberFormat numberFormat;

    protected DateFormat() {}

    private static String pattern(String[] styles, int style, String what) {
        if (style < FULL || style > SHORT) {
            throw new IllegalArgumentException("Illegal " + what + " style " + style);
        }
        return styles[style];
    }

    public static final DateFormat getInstance() {
        return getDateTimeInstance(SHORT, SHORT);
    }

    public static final DateFormat getDateInstance() {
        return getDateInstance(DEFAULT);
    }

    public static final DateFormat getDateInstance(int style) {
        return new SimpleDateFormat(pattern(DATES, style, "date"));
    }

    public static final DateFormat getDateInstance(int style, Locale locale) {
        return getDateInstance(style);
    }

    public static final DateFormat getTimeInstance() {
        return getTimeInstance(DEFAULT);
    }

    public static final DateFormat getTimeInstance(int style) {
        return new SimpleDateFormat(pattern(TIMES, style, "time"));
    }

    public static final DateFormat getTimeInstance(int style, Locale locale) {
        return getTimeInstance(style);
    }

    public static final DateFormat getDateTimeInstance() {
        return getDateTimeInstance(DEFAULT, DEFAULT);
    }

    public static final DateFormat getDateTimeInstance(int dateStyle, int timeStyle) {
        return new SimpleDateFormat(pattern(DATES, dateStyle, "date") + " " + pattern(TIMES, timeStyle, "time"));
    }

    public static final DateFormat getDateTimeInstance(int dateStyle, int timeStyle, Locale locale) {
        return getDateTimeInstance(dateStyle, timeStyle);
    }

    public static Locale[] getAvailableLocales() {
        return new Locale[] {Locale.US};
    }

    public final StringBuffer format(Object obj, StringBuffer out, FieldPosition pos) {
        if (obj instanceof Date) {
            return format((Date) obj, out, pos);
        }
        if (obj instanceof Number) {
            return format(new Date(((Number) obj).longValue()), out, pos);
        }
        throw new IllegalArgumentException("Cannot format given Object as a Date");
    }

    public abstract StringBuffer format(Date date, StringBuffer out, FieldPosition pos);

    public final String format(Date date) {
        return format(date, new StringBuffer(), new FieldPosition(0)).toString();
    }

    public abstract Date parse(String source, ParsePosition pos);

    public Date parse(String source) throws ParseException {
        ParsePosition pos = new ParsePosition(0);
        Date result = parse(source, pos);
        if (pos.index == 0) {
            throw new ParseException("Unparseable date: \"" + source + "\"", pos.errorIndex);
        }
        return result;
    }

    public Object parseObject(String source, ParsePosition pos) {
        return parse(source, pos);
    }

    public void setCalendar(Calendar calendar) {
        this.calendar = calendar;
    }

    public Calendar getCalendar() {
        return calendar;
    }

    public void setNumberFormat(NumberFormat format) {
        numberFormat = format;
    }

    public NumberFormat getNumberFormat() {
        return numberFormat;
    }

    public void setTimeZone(TimeZone zone) {
        calendar.setTimeZone(zone);
    }

    public TimeZone getTimeZone() {
        return calendar.getTimeZone();
    }

    public void setLenient(boolean lenient) {
        calendar.setLenient(lenient);
    }

    public boolean isLenient() {
        return calendar.isLenient();
    }

    public Object clone() {
        DateFormat copy = (DateFormat) super.clone();
        copy.calendar = (Calendar) calendar.clone();
        return copy;
    }
}
