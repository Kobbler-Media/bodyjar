package java.util;

import java.text.DateFormat;
import java.text.SimpleDateFormat;

final class DateExt {
    private DateExt() {}

    static boolean before(Date self, Date when) {
        return self.getTime() < when.getTime();
    }

    static boolean after(Date self, Date when) {
        return self.getTime() > when.getTime();
    }

    static int compareTo(Date self, Object other) {
        return self.compareTo((Date) other);
    }

    static Object clone(Date self) {
        return Shallow.copy(self);
    }

    private static GregorianCalendar at(long time) {
        GregorianCalendar c = new GregorianCalendar();
        c.setTimeInMillis(time);
        return c;
    }

    private static int part(Date self, int field) {
        return at(self.getTime()).get(field);
    }

    private static void change(Date self, int field, int value) {
        GregorianCalendar c = at(self.getTime());
        c.set(field, value);
        self.setTime(c.getTimeInMillis());
    }

    static long millis(TimeZone zone, int year, int month, int day, int hour, int minute, int second) {
        GregorianCalendar c = new GregorianCalendar(zone);
        c.clear();
        c.set(year + 1900, month, day, hour, minute, second);
        return c.getTimeInMillis();
    }

    static void init(Date self, int year, int month, int day) {
        init(self, year, month, day, 0, 0, 0);
    }

    static void init(Date self, int year, int month, int day, int hour, int minute) {
        init(self, year, month, day, hour, minute, 0);
    }

    static void init(Date self, int year, int month, int day, int hour, int minute, int second) {
        self.setTime(millis(TimeZone.getDefault(), year, month, day, hour, minute, second));
    }

    static void init(Date self, String text) {
        self.setTime(parse(text));
    }

    static long UTC(int year, int month, int day, int hour, int minute, int second) {
        return millis(TimeZone.getTimeZone("UTC"), year, month, day, hour, minute, second);
    }

    static int getYear(Date self) {
        GregorianCalendar c = at(self.getTime());
        int year = c.get(Calendar.YEAR);
        return (c.get(Calendar.ERA) == GregorianCalendar.BC ? 1 - year : year) - 1900;
    }

    static int getMonth(Date self) {
        return part(self, Calendar.MONTH);
    }

    static int getDate(Date self) {
        return part(self, Calendar.DATE);
    }

    static int getDay(Date self) {
        return part(self, Calendar.DAY_OF_WEEK) - 1;
    }

    static int getHours(Date self) {
        return part(self, Calendar.HOUR_OF_DAY);
    }

    static int getMinutes(Date self) {
        return part(self, Calendar.MINUTE);
    }

    static int getSeconds(Date self) {
        return part(self, Calendar.SECOND);
    }

    static int getTimezoneOffset(Date self) {
        return -TimeZone.getDefault().getOffset(self.getTime()) / 60000;
    }

    static void setYear(Date self, int year) {
        change(self, Calendar.YEAR, year + 1900);
    }

    static void setMonth(Date self, int month) {
        change(self, Calendar.MONTH, month);
    }

    static void setDate(Date self, int date) {
        change(self, Calendar.DATE, date);
    }

    static void setHours(Date self, int hours) {
        change(self, Calendar.HOUR_OF_DAY, hours);
    }

    static void setMinutes(Date self, int minutes) {
        change(self, Calendar.MINUTE, minutes);
    }

    static void setSeconds(Date self, int seconds) {
        change(self, Calendar.SECOND, seconds);
    }

    static String toLocaleString(Date self) {
        return DateFormat.getDateTimeInstance().format(self);
    }

    static String toGMTString(Date self) {
        SimpleDateFormat f = new SimpleDateFormat("d MMM yyyy HH:mm:ss 'GMT'", Locale.US);
        f.setTimeZone(TimeZone.getTimeZone("GMT"));
        return f.format(self);
    }

    static long parse(String text) {
        return new DateText(text).time();
    }
}
