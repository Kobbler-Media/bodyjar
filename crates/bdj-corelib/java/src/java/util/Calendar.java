package java.util;

import java.io.Serializable;

public abstract class Calendar implements Serializable, Cloneable, Comparable {
    public static final int ERA = 0;
    public static final int YEAR = 1;
    public static final int MONTH = 2;
    public static final int WEEK_OF_YEAR = 3;
    public static final int WEEK_OF_MONTH = 4;
    public static final int DATE = 5;
    public static final int DAY_OF_MONTH = 5;
    public static final int DAY_OF_YEAR = 6;
    public static final int DAY_OF_WEEK = 7;
    public static final int DAY_OF_WEEK_IN_MONTH = 8;
    public static final int AM_PM = 9;
    public static final int HOUR = 10;
    public static final int HOUR_OF_DAY = 11;
    public static final int MINUTE = 12;
    public static final int SECOND = 13;
    public static final int MILLISECOND = 14;
    public static final int ZONE_OFFSET = 15;
    public static final int DST_OFFSET = 16;
    public static final int FIELD_COUNT = 17;
    public static final int SUNDAY = 1;
    public static final int MONDAY = 2;
    public static final int TUESDAY = 3;
    public static final int WEDNESDAY = 4;
    public static final int THURSDAY = 5;
    public static final int FRIDAY = 6;
    public static final int SATURDAY = 7;
    public static final int JANUARY = 0;
    public static final int FEBRUARY = 1;
    public static final int MARCH = 2;
    public static final int APRIL = 3;
    public static final int MAY = 4;
    public static final int JUNE = 5;
    public static final int JULY = 6;
    public static final int AUGUST = 7;
    public static final int SEPTEMBER = 8;
    public static final int OCTOBER = 9;
    public static final int NOVEMBER = 10;
    public static final int DECEMBER = 11;
    public static final int UNDECIMBER = 12;
    public static final int AM = 0;
    public static final int PM = 1;

    protected int[] fields = new int[FIELD_COUNT];
    protected boolean[] isSet = new boolean[FIELD_COUNT];
    protected long time;
    protected boolean isTimeSet;
    protected boolean areFieldsSet;

    /** When each field was last set, so a conflicting pair resolves to the later one. */
    int[] stamp = new int[FIELD_COUNT];
    private int nextStamp = 1;
    private TimeZone zone;
    private boolean lenient = true;
    int firstDayOfWeek;
    int minimalDaysInFirstWeek;

    protected Calendar() {
        this(TimeZone.getDefault(), Locale.getDefault());
    }

    protected Calendar(TimeZone zone, Locale locale) {
        this.zone = zone;
        firstDayOfWeek = WeekRules.firstDay(locale);
        minimalDaysInFirstWeek = WeekRules.daysInFirst(locale);
    }

    public static synchronized Locale[] getAvailableLocales() {
        return Locale.getAvailableLocales();
    }

    public static Calendar getInstance() {
        return new GregorianCalendar();
    }

    public static Calendar getInstance(TimeZone zone) {
        return new GregorianCalendar(zone);
    }

    public static Calendar getInstance(Locale locale) {
        return new GregorianCalendar(locale);
    }

    public static Calendar getInstance(TimeZone zone, Locale locale) {
        return new GregorianCalendar(zone, locale);
    }

    protected abstract void computeTime();

    protected abstract void computeFields();

    public abstract void add(int field, int amount);

    public abstract void roll(int field, boolean up);

    public void roll(int field, int amount) {
        for (int i = Math.abs(amount); i > 0; i--) {
            roll(field, amount > 0);
        }
    }

    public abstract int getMinimum(int field);

    public abstract int getMaximum(int field);

    public abstract int getGreatestMinimum(int field);

    public abstract int getLeastMaximum(int field);

    public int getActualMinimum(int field) {
        return furthest(field, getGreatestMinimum(field), getMinimum(field), -1);
    }

    public int getActualMaximum(int field) {
        return furthest(field, getLeastMaximum(field), getMaximum(field), 1);
    }

    /** The last value from {@code from} towards {@code to} that the field keeps when it is set. */
    private int furthest(int field, int from, int to, int step) {
        Calendar trial = (Calendar) clone();
        trial.setLenient(true);
        int last = from;
        for (int value = from; value != to + step; value += step) {
            trial.set(field, value);
            if (trial.get(field) != value) {
                break;
            }
            last = value;
        }
        return last;
    }

    protected final int internalGet(int field) {
        return fields[field];
    }

    public final Date getTime() {
        return new Date(getTimeInMillis());
    }

    public final void setTime(Date date) {
        setTimeInMillis(date.getTime());
    }

    public long getTimeInMillis() {
        if (!isTimeSet) {
            int[] given = lenient ? null : Arrays.copyOf(fields, FIELD_COUNT);
            computeTime();
            // Out-of-range and conflicting values settle here; the stamps still say what was set.
            computeFields();
            for (int i = 0; i < FIELD_COUNT; i++) {
                if (!lenient && stamp[i] > 0 && fields[i] != given[i]) {
                    fields = given;
                    throw new IllegalArgumentException("Calendar field " + i + " is out of range: " + given[i]);
                }
            }
            isTimeSet = true;
        }
        return time;
    }

    public void setTimeInMillis(long millis) {
        time = millis;
        isTimeSet = true;
        computeFields();
        areFieldsSet = true;
        Arrays.fill(stamp, 0);
        Arrays.fill(isSet, true);
    }

    public int get(int field) {
        complete();
        return fields[field];
    }

    protected void complete() {
        if (!areFieldsSet) {
            setTimeInMillis(getTimeInMillis());
        }
    }

    public void set(int field, int value) {
        fields[field] = value;
        stamp[field] = nextStamp++;
        isSet[field] = true;
        isTimeSet = false;
        areFieldsSet = false;
    }

    public final void set(int year, int month, int date) {
        set(YEAR, year);
        set(MONTH, month);
        set(DATE, date);
    }

    public final void set(int year, int month, int date, int hourOfDay, int minute) {
        set(year, month, date);
        set(HOUR_OF_DAY, hourOfDay);
        set(MINUTE, minute);
    }

    public final void set(int year, int month, int date, int hourOfDay, int minute, int second) {
        set(year, month, date, hourOfDay, minute);
        set(SECOND, second);
    }

    public final void clear() {
        Arrays.fill(fields, 0);
        Arrays.fill(stamp, 0);
        Arrays.fill(isSet, false);
        fields[YEAR] = 1970;
        fields[DATE] = 1;
        isTimeSet = false;
        areFieldsSet = false;
    }

    public final void clear(int field) {
        fields[field] = field == YEAR ? 1970 : field == DATE ? 1 : 0;
        stamp[field] = 0;
        isSet[field] = false;
        isTimeSet = false;
        areFieldsSet = false;
    }

    public final boolean isSet(int field) {
        return isSet[field];
    }

    public TimeZone getTimeZone() {
        return zone;
    }

    public void setTimeZone(TimeZone value) {
        getTimeInMillis();
        zone = value;
        areFieldsSet = false;
    }

    public void setLenient(boolean lenient) {
        this.lenient = lenient;
    }

    public boolean isLenient() {
        return lenient;
    }

    public int getFirstDayOfWeek() {
        return firstDayOfWeek;
    }

    public void setFirstDayOfWeek(int day) {
        firstDayOfWeek = day;
        weeksChanged();
    }

    public int getMinimalDaysInFirstWeek() {
        return minimalDaysInFirstWeek;
    }

    public void setMinimalDaysInFirstWeek(int days) {
        minimalDaysInFirstWeek = days;
        weeksChanged();
    }

    private void weeksChanged() {
        if (areFieldsSet) {
            computeFields();
        }
    }

    public boolean before(Object when) {
        return when instanceof Calendar && compareTo((Calendar) when) < 0;
    }

    public boolean after(Object when) {
        return when instanceof Calendar && compareTo((Calendar) when) > 0;
    }

    public int compareTo(Calendar other) {
        long a = getTimeInMillis();
        long b = other.getTimeInMillis();
        return a < b ? -1 : a == b ? 0 : 1;
    }

    public int compareTo(Object other) {
        return compareTo((Calendar) other);
    }

    public boolean equals(Object o) {
        if (!(o instanceof Calendar) || compareTo((Calendar) o) != 0) {
            return false;
        }
        Calendar c = (Calendar) o;
        return lenient == c.lenient && firstDayOfWeek == c.firstDayOfWeek
                && minimalDaysInFirstWeek == c.minimalDaysInFirstWeek && zone.equals(c.zone);
    }

    public int hashCode() {
        long t = getTimeInMillis();
        return (int) t ^ (int) (t >> 32);
    }

    public String toString() {
        StringBuffer out = new StringBuffer(getClass().getName()).append("[time=");
        out.append(isTimeSet ? String.valueOf(time) : "?").append(",areFieldsSet=").append(areFieldsSet)
                .append(",zone=").append(zone.getID()).append(",firstDayOfWeek=").append(firstDayOfWeek)
                .append(",minimalDaysInFirstWeek=").append(minimalDaysInFirstWeek).append(",fields=");
        for (int i = 0; i < FIELD_COUNT; i++) {
            out.append(i == 0 ? "" : ",").append(isSet[i] ? String.valueOf(fields[i]) : "?");
        }
        return out.append(']').toString();
    }

    public Object clone() {
        Calendar copy = (Calendar) Shallow.copy(this);
        copy.zone = (TimeZone) zone.clone();
        copy.fields = Arrays.copyOf(fields, FIELD_COUNT);
        copy.stamp = Arrays.copyOf(stamp, FIELD_COUNT);
        copy.isSet = Arrays.copyOf(isSet, FIELD_COUNT);
        return copy;
    }
}
