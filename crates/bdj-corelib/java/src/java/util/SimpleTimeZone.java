package java.util;

public class SimpleTimeZone extends TimeZone {
    private static final long serialVersionUID = -403250971215465050L;

    public static final int WALL_TIME = 0;
    public static final int STANDARD_TIME = 1;
    public static final int UTC_TIME = 2;

    private static final int DAY = 86400000;

    private int rawOffset;
    private boolean useDaylight;
    private int dstSavings = 3600000;
    private int startYear;
    private int startMonth;
    private int startDay;
    private int startDayOfWeek;
    private int startTime;
    private int startTimeMode;
    private int endMonth;
    private int endDay;
    private int endDayOfWeek;
    private int endTime;
    private int endTimeMode;

    public SimpleTimeZone(int rawOffset, String id) {
        this.rawOffset = rawOffset;
        setID(id);
    }

    public SimpleTimeZone(int rawOffset, String id, int startMonth, int startDay, int startDayOfWeek, int startTime,
            int endMonth, int endDay, int endDayOfWeek, int endTime) {
        this(rawOffset, id, startMonth, startDay, startDayOfWeek, startTime, endMonth, endDay, endDayOfWeek, endTime,
                3600000);
    }

    public SimpleTimeZone(int rawOffset, String id, int startMonth, int startDay, int startDayOfWeek, int startTime,
            int endMonth, int endDay, int endDayOfWeek, int endTime, int dstSavings) {
        this(rawOffset, id, startMonth, startDay, startDayOfWeek, startTime, WALL_TIME, endMonth, endDay, endDayOfWeek,
                endTime, WALL_TIME, dstSavings);
    }

    public SimpleTimeZone(int rawOffset, String id, int startMonth, int startDay, int startDayOfWeek, int startTime,
            int startTimeMode, int endMonth, int endDay, int endDayOfWeek, int endTime, int endTimeMode, int dstSavings) {
        this(rawOffset, id);
        start(startMonth, startDay, startDayOfWeek, startTime, startTimeMode);
        end(endMonth, endDay, endDayOfWeek, endTime, endTimeMode);
        setDSTSavings(dstSavings);
    }

    /**
     * {@code day} is the date if {@code dayOfWeek} is 0; if that is positive, says which such day of the month it is,
     * from the end if negative; if that is negative, the date on or after which it is, or before for a negative date.
     */
    private static void check(int month, int day, int dayOfWeek, int time, int mode) {
        if (month < Calendar.JANUARY || month > Calendar.DECEMBER) {
            throw new IllegalArgumentException("Illegal start month " + month);
        }
        boolean counted = dayOfWeek > 0;
        if (dayOfWeek < -7 || dayOfWeek > 7 || counted && (day < -5 || day > 5) || dayOfWeek == 0 && day < 1
                || Math.abs(day) > 31) {
            throw new IllegalArgumentException("Illegal start day of month " + day);
        }
        if (time < 0 || time > DAY) {
            throw new IllegalArgumentException("Illegal start time " + time);
        }
        if (mode < WALL_TIME || mode > UTC_TIME) {
            throw new IllegalArgumentException("Illegal start time mode");
        }
    }

    private void start(int month, int day, int dayOfWeek, int time, int mode) {
        if (day != 0) {
            check(month, day, dayOfWeek, time, mode);
        }
        startMonth = month;
        startDay = day;
        startDayOfWeek = dayOfWeek;
        startTime = time;
        startTimeMode = mode;
        useDaylight = startDay != 0 && endDay != 0;
    }

    private void end(int month, int day, int dayOfWeek, int time, int mode) {
        if (day != 0) {
            check(month, day, dayOfWeek, time, mode);
        }
        endMonth = month;
        endDay = day;
        endDayOfWeek = dayOfWeek;
        endTime = time;
        endTimeMode = mode;
        useDaylight = startDay != 0 && endDay != 0;
    }

    public void setStartYear(int year) {
        startYear = year;
    }

    public void setStartRule(int month, int day, int dayOfWeek, int time) {
        start(month, day, dayOfWeek, time, WALL_TIME);
    }

    public void setStartRule(int month, int day, int time) {
        start(month, day, 0, time, WALL_TIME);
    }

    public void setStartRule(int month, int day, int dayOfWeek, int time, boolean after) {
        start(month, after ? day : -day, -dayOfWeek, time, WALL_TIME);
    }

    public void setEndRule(int month, int day, int dayOfWeek, int time) {
        end(month, day, dayOfWeek, time, WALL_TIME);
    }

    public void setEndRule(int month, int day, int time) {
        end(month, day, 0, time, WALL_TIME);
    }

    public void setEndRule(int month, int day, int dayOfWeek, int time, boolean after) {
        end(month, after ? day : -day, -dayOfWeek, time, WALL_TIME);
    }

    public int getDSTSavings() {
        return useDaylight ? dstSavings : 0;
    }

    public void setDSTSavings(int millis) {
        if (millis <= 0) {
            throw new IllegalArgumentException("Illegal daylight saving value: " + millis);
        }
        dstSavings = millis;
    }

    public int getRawOffset() {
        return rawOffset;
    }

    public void setRawOffset(int millis) {
        rawOffset = millis;
    }

    public boolean useDaylightTime() {
        return useDaylight;
    }

    public boolean inDaylightTime(Date date) {
        return getOffset(date.getTime()) != rawOffset;
    }

    public int getOffset(long date) {
        if (!useDaylight) {
            return rawOffset;
        }
        long standard = date + rawOffset;
        long year = GregorianCalendar.yearOf(GregorianCalendar.floorDiv(standard, DAY));
        if (year < startYear) {
            return rawOffset;
        }
        long start = change(year, startMonth, startDay, startDayOfWeek)
                + inStandard(startTime, startTimeMode, 0);
        long end = change(year, endMonth, endDay, endDayOfWeek) + inStandard(endTime, endTimeMode, dstSavings);
        boolean saving = start <= end
                ? standard >= start && standard < end
                : standard >= start || standard < end && year > startYear;
        return saving ? rawOffset + dstSavings : rawOffset;
    }

    /** {@code millis} is standard time within the day. */
    public int getOffset(int era, int year, int month, int day, int dayOfWeek, int millis) {
        if (era != GregorianCalendar.AD && era != GregorianCalendar.BC) {
            throw new IllegalArgumentException("Illegal era " + era);
        }
        long y = era == GregorianCalendar.BC ? 1 - year : year;
        return getOffset((GregorianCalendar.firstOfMonth(y, month) + day - 1) * DAY + millis - rawOffset);
    }

    private long inStandard(int time, int mode, int savings) {
        return mode == UTC_TIME ? time + rawOffset : mode == WALL_TIME ? time - savings : time;
    }

    /** The start, in local milliseconds, of the day a rule names. */
    private static long change(long year, int month, int day, int dayOfWeek) {
        long first = GregorianCalendar.firstOfMonth(year, month);
        long last = GregorianCalendar.firstOfMonth(year, month + 1) - 1;
        if (dayOfWeek == 0) {
            return (first + day - 1) * DAY;
        }
        int wanted = Math.abs(dayOfWeek);
        long found;
        if (dayOfWeek > 0) {
            found = day > 0 ? onOrAfter(first, wanted) + (day - 1) * 7 : onOrAfter(last - 6, wanted) + (day + 1) * 7;
        } else {
            found = day > 0 ? onOrAfter(first + day - 1, wanted) : onOrAfter(first - day - 7, wanted);
        }
        return found * DAY;
    }

    private static long onOrAfter(long day, int dayOfWeek) {
        return day + GregorianCalendar.floorMod(dayOfWeek - 1 - (day + 4), 7);
    }

    public boolean hasSameRules(TimeZone other) {
        if (!(other instanceof SimpleTimeZone)) {
            return super.hasSameRules(other);
        }
        SimpleTimeZone o = (SimpleTimeZone) other;
        return rawOffset == o.rawOffset && useDaylight == o.useDaylight && (!useDaylight || dstSavings == o.dstSavings
                && startYear == o.startYear && startMonth == o.startMonth && startDay == o.startDay
                && startDayOfWeek == o.startDayOfWeek && startTime == o.startTime && startTimeMode == o.startTimeMode
                && endMonth == o.endMonth && endDay == o.endDay && endDayOfWeek == o.endDayOfWeek
                && endTime == o.endTime && endTimeMode == o.endTimeMode);
    }

    public boolean equals(Object o) {
        return o instanceof SimpleTimeZone && getID().equals(((SimpleTimeZone) o).getID())
                && hasSameRules((SimpleTimeZone) o);
    }

    public int hashCode() {
        return startMonth ^ startDay ^ startDayOfWeek ^ startTime ^ endMonth ^ endDay ^ endDayOfWeek ^ endTime ^ rawOffset;
    }

    public Object clone() {
        return super.clone();
    }

    public String toString() {
        return getClass().getName() + "[id=" + getID() + ",offset=" + rawOffset + ",dstSavings=" + dstSavings
                + ",useDaylight=" + useDaylight + ",startYear=" + startYear + ",startMode=" + mode(startDay, startDayOfWeek)
                + ",startMonth=" + startMonth + ",startDay=" + Math.abs(startDay) + ",startDayOfWeek="
                + Math.abs(startDayOfWeek) + ",startTime=" + startTime + ",startTimeMode=" + startTimeMode + ",endMode="
                + mode(endDay, endDayOfWeek) + ",endMonth=" + endMonth + ",endDay=" + Math.abs(endDay) + ",endDayOfWeek="
                + Math.abs(endDayOfWeek) + ",endTime=" + endTime + ",endTimeMode=" + endTimeMode + "]";
    }

    /** The JDK's number for the kind of rule. */
    private static int mode(int day, int dayOfWeek) {
        return day == 0 ? 0 : dayOfWeek == 0 ? 1 : dayOfWeek > 0 ? 2 : day > 0 ? 3 : 4;
    }
}
