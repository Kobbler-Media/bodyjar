package fix;

import java.util.Calendar;
import java.util.Date;
import java.util.GregorianCalendar;
import java.util.Locale;
import java.util.TimeZone;

public class Dates {
    private static Calendar utc(long time) {
        Calendar c = Calendar.getInstance(TimeZone.getTimeZone("GMT"), Locale.US);
        c.setTime(new Date(time));
        return c;
    }

    private static String fields(Calendar c) {
        int[] fields = {Calendar.ERA, Calendar.YEAR, Calendar.MONTH, Calendar.DATE, Calendar.DAY_OF_YEAR,
            Calendar.DAY_OF_WEEK, Calendar.WEEK_OF_YEAR, Calendar.WEEK_OF_MONTH, Calendar.DAY_OF_WEEK_IN_MONTH,
            Calendar.AM_PM, Calendar.HOUR, Calendar.HOUR_OF_DAY, Calendar.MINUTE, Calendar.SECOND, Calendar.MILLISECOND};
        StringBuffer out = new StringBuffer();
        for (int i = 0; i < fields.length; i++) {
            out.append(c.get(fields[i])).append(' ');
        }
        return out.toString();
    }

    static String calendarFields() {
        long[] times = {0L, 951782400000L, 1709164799999L, 1735689599000L, -1L, -86400001L, 1230768000000L, 4102444800000L};
        StringBuffer out = new StringBuffer();
        for (int i = 0; i < times.length; i++) {
            out.append(fields(utc(times[i]))).append(';');
        }
        return out.toString();
    }

    static String calendarSetting() {
        Calendar c = utc(0);
        c.set(2024, Calendar.FEBRUARY, 30, 25, 61, 5);
        long rolled = c.getTime().getTime();
        c.clear();
        c.set(2009, Calendar.JANUARY, 1);
        long plain = c.getTimeInMillis();
        c.set(Calendar.DAY_OF_WEEK, Calendar.SUNDAY);
        long sunday = c.getTimeInMillis();
        c.set(Calendar.DAY_OF_YEAR, 60);
        long sixtieth = c.getTimeInMillis();
        c.set(Calendar.HOUR, 3);
        c.set(Calendar.AM_PM, Calendar.PM);
        return Fix.of(rolled, plain, sunday, sixtieth, c.get(Calendar.HOUR_OF_DAY), c.getTimeInMillis());
    }

    static String calendarAdding() {
        Calendar c = utc(1706659200000L);
        c.add(Calendar.MONTH, 1);
        String feb = fields(c);
        c.add(Calendar.YEAR, 1);
        c.add(Calendar.DATE, -60);
        c.add(Calendar.MINUTE, 90);
        return Fix.of(feb, fields(c), c.before(utc(0)), c.after(utc(0)), c.equals(c.clone()));
    }

    static String zones() {
        TimeZone plus = TimeZone.getTimeZone("GMT+5:30");
        Calendar c = new GregorianCalendar(plus);
        c.setTimeInMillis(0);
        return Fix.of(plus.getID(), plus.getRawOffset(), TimeZone.getTimeZone("No/Such").getID(), c.get(Calendar.HOUR_OF_DAY),
                c.get(Calendar.MINUTE), new GregorianCalendar().isLeapYear(1900), new GregorianCalendar().isLeapYear(2000));
    }

    static String dates() {
        Date a = new Date(5);
        Date b = new Date(9);
        return Fix.of(a.before(b), a.after(b), a.compareTo(b), a.equals(a.clone()), a.getTime());
    }

    static String locales() {
        Locale l = new Locale("EN", "gb");
        return Fix.of(l, l.equals(Locale.UK), l.getLanguage(), l.getCountry(), Locale.FRENCH, Locale.JAPAN,
                new Locale("de", "", "x"), Locale.getDefault() != null, Locale.UK.hashCode() == l.hashCode());
    }
}
