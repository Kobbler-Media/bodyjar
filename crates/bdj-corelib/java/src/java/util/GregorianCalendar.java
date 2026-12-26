package java.util;

/** Dates before the change, in October 1582 unless set, are in the Julian calendar. */
public class GregorianCalendar extends Calendar {
    private static final long serialVersionUID = -8125100834729963327L;

    public static final int BC = 0;
    public static final int AD = 1;

    private static final long DAY = 86400000L;
    /** Days from the first of March of the year 0 to 1970, in each calendar. */
    private static final int GREGORIAN_EPOCH = 719468;
    private static final int JULIAN_EPOCH = 719470;

    private static final int ZONES = 14 * 3600000;
    private static final int[] MINIMUM = {BC, 1, JANUARY, 1, 0, 1, 1, SUNDAY, 1, AM, 0, 0, 0, 0, 0, -13 * 3600000, 0};
    private static final int[] LEAST_MAXIMUM =
            {AD, 292269054, DECEMBER, 50, 3, 28, 355, SATURDAY, 3, PM, 11, 23, 59, 59, 999, ZONES, 1200000};
    private static final int[] MAXIMUM =
            {AD, 292278994, DECEMBER, 53, 6, 31, 366, SATURDAY, 6, PM, 11, 23, 59, 59, 999, ZONES, 7200000};

    private long change = -12219292800000L;
    private long changeDay = -141427;

    public GregorianCalendar() {
        this(TimeZone.getDefault(), Locale.getDefault());
    }

    public GregorianCalendar(TimeZone zone) {
        this(zone, Locale.getDefault());
    }

    public GregorianCalendar(Locale locale) {
        this(TimeZone.getDefault(), locale);
    }

    public GregorianCalendar(TimeZone zone, Locale locale) {
        super(zone, locale);
        setTimeInMillis(System.currentTimeMillis());
    }

    public GregorianCalendar(int year, int month, int dayOfMonth) {
        this(year, month, dayOfMonth, 0, 0, 0);
    }

    public GregorianCalendar(int year, int month, int dayOfMonth, int hourOfDay, int minute) {
        this(year, month, dayOfMonth, hourOfDay, minute, 0);
    }

    public GregorianCalendar(int year, int month, int dayOfMonth, int hourOfDay, int minute, int second) {
        clear();
        set(year, month, dayOfMonth, hourOfDay, minute, second);
    }

    static long floorDiv(long a, long b) {
        long q = a / b;
        return a % b < 0 ? q - 1 : q;
    }

    static int floorMod(long a, int b) {
        return (int) (a - floorDiv(a, b) * b);
    }

    /** Days from the first of March of {@code year}, which puts the leap day last, to the first of the month. */
    private static int fromMarch(int month) {
        return (153 * ((month + 10) % 12) + 2) / 5;
    }

    /** Days from 1970-01-01 to the first of the month, always Gregorian; {@code month} may be out of range. */
    static long firstOfMonth(long year, long month) {
        int m = floorMod(month, 12);
        long y = year + floorDiv(month, 12) - (m >= MARCH ? 0 : 1);
        return y * 365 + floorDiv(y, 4) - floorDiv(y, 100) + floorDiv(y, 400) + fromMarch(m) - GREGORIAN_EPOCH;
    }

    private static long julianFirstOfMonth(long year, long month) {
        int m = floorMod(month, 12);
        long y = year + floorDiv(month, 12) - (m >= MARCH ? 0 : 1);
        return y * 365 + floorDiv(y, 4) + fromMarch(m) - JULIAN_EPOCH;
    }

    /** The Gregorian year of a day since 1970. */
    static long yearOf(long day) {
        long year = floorDiv((day + GREGORIAN_EPOCH) * 400, 146097);
        while (firstOfMonth(year + 1, JANUARY) <= day) {
            year++;
        }
        while (firstOfMonth(year, JANUARY) > day) {
            year--;
        }
        return year;
    }

    /** The day of a date, in the calendar that was used then. */
    private long dayOf(long year, long month, long date) {
        long day = firstOfMonth(year, month) + date - 1;
        return day >= changeDay ? day : julianFirstOfMonth(year, month) + date - 1;
    }

    public Date getGregorianChange() {
        return new Date(change);
    }

    public void setGregorianChange(Date date) {
        change = date.getTime();
        changeDay = floorDiv(change, DAY);
        if (areFieldsSet) {
            computeFields();
        }
    }

    public boolean isLeapYear(int year) {
        boolean julian = year < yearOf(changeDay);
        return year % 4 == 0 && (julian || year % 100 != 0 || year % 400 == 0);
    }

    private int daysInMonth(long year, int month) {
        if (month == FEBRUARY) {
            return isLeapYear((int) year) ? 29 : 28;
        }
        return month == APRIL || month == JUNE || month == SEPTEMBER || month == NOVEMBER ? 30 : 31;
    }

    public int getMinimum(int field) {
        return MINIMUM[field];
    }

    public int getGreatestMinimum(int field) {
        return MINIMUM[field];
    }

    public int getLeastMaximum(int field) {
        return LEAST_MAXIMUM[field];
    }

    public int getMaximum(int field) {
        return MAXIMUM[field];
    }

    public int getActualMinimum(int field) {
        return MINIMUM[field];
    }

    public int getActualMaximum(int field) {
        int date = get(DATE);
        int length = daysInMonth(year(), fields[MONTH]);
        switch (field) {
            case DATE:
                return length;
            case DAY_OF_YEAR:
                return isLeapYear(year()) ? 366 : 365;
            case WEEK_OF_YEAR:
                return (int) (weekOne(year() + 1, JANUARY) - weekOne(year(), JANUARY)) / 7;
            case WEEK_OF_MONTH:
                return week(today() + length - date, weekOne(year(), fields[MONTH]));
            case DAY_OF_WEEK_IN_MONTH:
                return (length - (date - 1) % 7 + 6) / 7;
            default:
                return MAXIMUM[field];
        }
    }

    private int year() {
        int y = get(YEAR);
        return fields[ERA] == BC ? 1 - y : y;
    }

    /** The day of the fields, which must be complete. */
    private long today() {
        return floorDiv(time + fields[ZONE_OFFSET] + fields[DST_OFFSET], DAY);
    }

    private long weekStart(long day) {
        return day - floorMod(day + 4 - (firstDayOfWeek - 1), 7);
    }

    /** The day the first week begins of the year or month that begins with the month. */
    private long weekOne(long year, int month) {
        long first = dayOf(year, month, 1);
        long start = weekStart(first);
        return start + 7 - first < minimalDaysInFirstWeek ? start + 7 : start;
    }

    private static int week(long day, long weekOne) {
        return (int) floorDiv(day - weekOne, 7) + 1;
    }

    protected void computeFields() {
        int offset = getTimeZone().getOffset(time);
        long local = time + offset;
        long day = floorDiv(local, DAY);
        int millis = (int) (local - day * DAY);

        boolean julian = day < changeDay;
        long counted = day + (julian ? JULIAN_EPOCH : GREGORIAN_EPOCH);
        long fromMarch;
        int dayOfYear;
        if (julian) {
            fromMarch = floorDiv(counted * 4 + 3, 1461);
            dayOfYear = (int) (counted - fromMarch * 365 - floorDiv(fromMarch, 4));
        } else {
            long era = floorDiv(counted, 146097);
            int dayOfEra = (int) (counted - era * 146097);
            int yearOfEra = (dayOfEra - dayOfEra / 1460 + dayOfEra / 36524 - dayOfEra / 146096) / 365;
            fromMarch = era * 400 + yearOfEra;
            dayOfYear = dayOfEra - (365 * yearOfEra + yearOfEra / 4 - yearOfEra / 100);
        }
        int marchMonth = (5 * dayOfYear + 2) / 153;
        int month = (marchMonth + 2) % 12;
        long year = fromMarch + (month <= FEBRUARY ? 1 : 0);

        fields[ERA] = year > 0 ? AD : BC;
        fields[YEAR] = (int) (year > 0 ? year : 1 - year);
        fields[MONTH] = month;
        fields[DATE] = dayOfYear - (153 * marchMonth + 2) / 5 + 1;
        fields[DAY_OF_YEAR] = (int) (day - dayOf(year, JANUARY, 1)) + 1;
        fields[DAY_OF_WEEK] = floorMod(day + 4, 7) + 1;
        fields[DAY_OF_WEEK_IN_MONTH] = (int) (day - dayOf(year, month, 1)) / 7 + 1;
        fields[WEEK_OF_MONTH] = week(day, weekOne(year, month));
        long weekOne = weekOne(year, JANUARY);
        if (day < weekOne) {
            weekOne = weekOne(year - 1, JANUARY);
        } else if (day - weekOne >= 357 && day >= weekOne(year + 1, JANUARY)) {
            weekOne = day;
        }
        fields[WEEK_OF_YEAR] = week(day, weekOne);
        fields[HOUR_OF_DAY] = millis / 3600000;
        fields[AM_PM] = fields[HOUR_OF_DAY] / 12;
        fields[HOUR] = fields[HOUR_OF_DAY] % 12;
        fields[MINUTE] = millis / 60000 % 60;
        fields[SECOND] = millis / 1000 % 60;
        fields[MILLISECOND] = millis % 1000;
        fields[ZONE_OFFSET] = getTimeZone().getRawOffset();
        fields[DST_OFFSET] = offset - fields[ZONE_OFFSET];
    }

    private static int latest(int a, int b) {
        return Math.max(a, b);
    }

    protected void computeTime() {
        long year = isSet[ERA] && fields[ERA] == BC ? 1L - fields[YEAR] : fields[YEAR];
        long day = dayOf(year, fields[MONTH], fields[DATE]);
        int byDate = latest(stamp[DATE], stamp[MONTH]);
        int byWeek = latest(latest(stamp[WEEK_OF_MONTH], stamp[DAY_OF_WEEK_IN_MONTH]), stamp[DAY_OF_WEEK]);
        if (stamp[DAY_OF_YEAR] > latest(byDate, latest(byWeek, stamp[WEEK_OF_YEAR]))) {
            day = dayOf(year, JANUARY, fields[DAY_OF_YEAR]);
        } else if (stamp[WEEK_OF_YEAR] > latest(byDate, latest(stamp[WEEK_OF_MONTH], stamp[DAY_OF_WEEK_IN_MONTH]))) {
            day = weekOne(year, JANUARY) + (fields[WEEK_OF_YEAR] - 1) * 7 + weekday();
        } else if (byWeek > byDate) {
            if (stamp[DAY_OF_WEEK_IN_MONTH] > stamp[WEEK_OF_MONTH]) {
                day = matchInMonth(year, fields[MONTH], fields[DAY_OF_WEEK_IN_MONTH]);
            } else if (stamp[WEEK_OF_MONTH] > 0) {
                day = weekOne(year, fields[MONTH]) + (fields[WEEK_OF_MONTH] - 1) * 7 + weekday();
            } else {
                day = weekStart(day) + weekday();
            }
        }
        long hours = latest(stamp[HOUR], stamp[AM_PM]) > stamp[HOUR_OF_DAY]
                ? fields[HOUR] + 12 * fields[AM_PM]
                : fields[HOUR_OF_DAY];
        long local = day * DAY + ((hours * 60 + fields[MINUTE]) * 60 + fields[SECOND]) * 1000 + fields[MILLISECOND];
        TimeZone zone = getTimeZone();
        if (stamp[ZONE_OFFSET] > 0 || stamp[DST_OFFSET] > 0) {
            int raw = stamp[ZONE_OFFSET] > 0 ? fields[ZONE_OFFSET] : zone.getRawOffset();
            time = local - raw - (stamp[DST_OFFSET] > 0 ? fields[DST_OFFSET] : 0);
        } else {
            time = toUtc(local, zone);
        }
    }

    /** A time the clocks skip is taken as standard, and one they repeat as the later. */
    private static long toUtc(long local, TimeZone zone) {
        long standard = local - zone.getRawOffset();
        int offset = zone.getOffset(standard);
        long daylight = local - offset;
        return zone.getOffset(daylight) == offset ? daylight : standard;
    }

    /** The {@code n}th of the weekday in the month, or from its end for a negative {@code n}. */
    private long matchInMonth(long year, int month, int n) {
        int wanted = isSet[DAY_OF_WEEK] ? fields[DAY_OF_WEEK] - 1 : firstDayOfWeek - 1;
        if (n < 0) {
            long last = dayOf(year, month + 1L, 1) - 1;
            return last - floorMod(last + 4 - wanted, 7) + (n + 1) * 7;
        }
        long first = dayOf(year, month, 1);
        return first + floorMod(wanted - (first + 4), 7) + (n - 1) * 7;
    }

    /** Days from the start of the week to the weekday set. */
    private int weekday() {
        return isSet[DAY_OF_WEEK] ? floorMod(fields[DAY_OF_WEEK] - firstDayOfWeek, 7) : 0;
    }

    /** What one of a field is worth, which for a part of a day does not depend on the date. */
    private static long unit(int field) {
        switch (field) {
            case WEEK_OF_YEAR:
            case WEEK_OF_MONTH:
            case DAY_OF_WEEK_IN_MONTH:
                return 7 * DAY;
            case DATE:
            case DAY_OF_YEAR:
            case DAY_OF_WEEK:
                return DAY;
            case AM_PM:
                return DAY / 2;
            case HOUR:
            case HOUR_OF_DAY:
                return 3600000;
            case MINUTE:
                return 60000;
            case SECOND:
                return 1000;
            case MILLISECOND:
                return 1;
            default:
                throw new IllegalArgumentException();
        }
    }

    /** Move to another day at the same time on the clock. */
    private void moveTo(long day) {
        long local = time + fields[ZONE_OFFSET] + fields[DST_OFFSET];
        setTimeInMillis(toUtc(local + (day - floorDiv(local, DAY)) * DAY, getTimeZone()));
    }

    /** Move to the same date of another month, or its last. */
    private void moveTo(long year, int month) {
        moveTo(dayOf(year, month, Math.min(fields[DATE], daysInMonth(year, month))));
    }

    public void add(int field, int amount) {
        complete();
        if (amount == 0) {
            return;
        }
        if (field == ERA) {
            fields[ERA] = Math.max(BC, Math.min(AD, fields[ERA] + amount));
            moveTo(year(), fields[MONTH]);
        } else if (field == YEAR || field == MONTH) {
            long months = (long) year() * 12 + fields[MONTH] + (field == YEAR ? amount * 12L : amount);
            moveTo(floorDiv(months, 12), floorMod(months, 12));
        } else {
            long unit = unit(field);
            if (unit >= DAY) {
                moveTo(today() + amount * (unit / DAY));
            } else {
                setTimeInMillis(time + amount * unit);
            }
        }
    }

    public void roll(int field, boolean up) {
        roll(field, up ? 1 : -1);
    }

    private static int wrap(int value, long by, int min, int max) {
        return min + floorMod(value - min + by, max - min + 1);
    }

    public void roll(int field, int amount) {
        complete();
        if (amount == 0) {
            return;
        }
        int now = fields[field];
        switch (field) {
            case ERA:
                fields[ERA] = wrap(now, amount, BC, AD);
                moveTo(year(), fields[MONTH]);
                return;
            case YEAR:
                fields[YEAR] = wrap(now, amount, 1, MAXIMUM[YEAR]);
                moveTo(year(), fields[MONTH]);
                return;
            case MONTH:
                moveTo(year(), wrap(now, amount, JANUARY, DECEMBER));
                return;
            case DATE:
            case DAY_OF_YEAR:
            case DAY_OF_WEEK_IN_MONTH:
                moveTo(today() + (wrap(now, amount, 1, getActualMaximum(field)) - now) * (unit(field) / DAY));
                return;
            case DAY_OF_WEEK:
                int inWeek = floorMod(now - firstDayOfWeek, 7);
                moveTo(today() + wrap(inWeek, amount, 0, 6) - inWeek);
                return;
            case WEEK_OF_MONTH:
                rollWeek(amount, dayOf(year(), fields[MONTH], 1), getActualMaximum(DATE));
                return;
            case WEEK_OF_YEAR:
                int weeks = getActualMaximum(WEEK_OF_YEAR);
                moveTo(today() + (wrap(Math.min(now, weeks), amount, 1, weeks) - now) * 7L);
                return;
            default:
                setTimeInMillis(time + (wrap(now, amount, getMinimum(field), getMaximum(field)) - now) * unit(field));
        }
    }

    /** To the same weekday of another week of a span of days, or the nearest day in it. */
    private void rollWeek(int amount, long first, int length) {
        long today = today();
        long start = weekStart(first);
        int weeks = (int) (weekStart(first + length - 1) - start) / 7 + 1;
        int now = (int) floorDiv(today - start, 7);
        long day = today + (wrap(now, amount, 0, weeks - 1) - now) * 7L;
        moveTo(Math.max(first, Math.min(first + length - 1, day)));
    }

    public boolean equals(Object o) {
        return o instanceof GregorianCalendar && super.equals(o) && change == ((GregorianCalendar) o).change;
    }

    public int hashCode() {
        return super.hashCode() ^ (int) change;
    }
}
