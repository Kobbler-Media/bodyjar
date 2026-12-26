package fix;

import java.util.Calendar;
import java.util.Date;
import java.util.GregorianCalendar;
import java.util.Locale;
import java.util.SimpleTimeZone;
import java.util.TimeZone;

/** Calendars with zones, weeks and changes of calendar. */
public class Zones {
    private static final String[] PLACES =
            {"GMT", "Europe/London", "America/New_York", "Australia/Sydney", "Pacific/Auckland", "Asia/Tokyo", "GMT-03:30"};

    private static String fields(Calendar c) {
        StringBuffer out = new StringBuffer();
        for (int i = 0; i < Calendar.FIELD_COUNT; i++) {
            out.append(c.get(i)).append(i == Calendar.FIELD_COUNT - 1 ? ';' : ',');
        }
        return out.toString();
    }

    static String offsets() {
        StringBuffer out = new StringBuffer();
        for (int i = 0; i < PLACES.length; i++) {
            TimeZone z = TimeZone.getTimeZone(PLACES[i]);
            out.append(z.getID()).append(z.getRawOffset()).append(z.useDaylightTime()).append(z.getDSTSavings());
            // Every hour near the changes of 2015, and one a week over twenty years.
            int h = 0;
            for (long t = 1425168000000L; t < 1431000000000L; t += 3600000) {
                h = h * 31 + z.getOffset(t);
            }
            for (long t = 1200000000000L; t < 1800000000000L; t += 604800000L) {
                h = h * 31 + z.getOffset(t) + (z.inDaylightTime(new Date(t)) ? 1 : 0);
            }
            out.append(',').append(Integer.toHexString(h)).append(' ');
        }
        return out.toString();
    }

    static String localTimes() {
        StringBuffer out = new StringBuffer();
        // Each side of the hours skipped and repeated.
        int[][] times = {{2015, 2, 8, 1, 59}, {2015, 2, 8, 2, 30}, {2015, 2, 8, 3, 0}, {2015, 10, 1, 0, 59}, {2015, 10, 1, 1, 30},
            {2015, 10, 1, 2, 0}, {2015, 6, 1, 12, 0}};
        for (int i = 0; i < times.length; i++) {
            Calendar c = new GregorianCalendar(TimeZone.getTimeZone("America/New_York"), Locale.US);
            c.clear();
            int[] t = times[i];
            c.set(t[0], t[1], t[2], t[3], t[4]);
            out.append(c.getTime().getTime()).append(':').append(fields(c));
            c.add(Calendar.DATE, 200);
            c.add(Calendar.HOUR, -30);
            out.append(c.getTime().getTime()).append(' ');
        }
        return out.toString();
    }

    static String rules() {
        final SimpleTimeZone z = new SimpleTimeZone(3600000, "X", Calendar.MARCH, 8, -Calendar.SUNDAY, 7200000, Calendar.OCTOBER, -20,
                -Calendar.TUESDAY, 7200000, 1800000);
        SimpleTimeZone fixed = new SimpleTimeZone(3600000, "X");
        StringBuffer out = new StringBuffer().append(z).append(z.hashCode() == z.clone().hashCode()).append(z.equals(z.clone())).append(z.hasSameRules(fixed));
        for (int day = 0; day < 365; day += 5) {
            out.append(z.getOffset(1420070400000L + day * 86400000L) == 3600000 ? '-' : '+');
        }
        z.setStartYear(2016);
        out.append(z.inDaylightTime(new Date(1435708800000L)));
        z.setStartRule(Calendar.JUNE, 10, 0);
        z.setEndRule(Calendar.APRIL, 1, Calendar.MONDAY, 0, false);
        out.append(z.getOffset(GregorianCalendar.AD, 2017, Calendar.JUNE, 9, Calendar.FRIDAY, 86399999))
                .append(z.getOffset(GregorianCalendar.AD, 2017, Calendar.JUNE, 10, Calendar.SATURDAY, 0)).append(z);
        return out + Fix.thrown(new Fix.Step() {
            public Object run() {
                z.setStartRule(12, 1, 0);
                return null;
            }
        });
    }

    static String weeks() {
        StringBuffer out = new StringBuffer();
        for (int first = 1; first <= 7; first += 1) {
            for (int minimal = 1; minimal <= 7; minimal += 3) {
                Calendar c = new GregorianCalendar(TimeZone.getTimeZone("GMT"), Locale.US);
                c.setFirstDayOfWeek(first);
                c.setMinimalDaysInFirstWeek(minimal);
                int h = 0;
                c.clear();
                c.set(2004, 11, 1);
                for (int day = 0; day < 800; day++) {
                    c.add(Calendar.DATE, 1);
                    h = h * 31 + c.get(Calendar.WEEK_OF_YEAR);
                    h = h * 31 + c.get(Calendar.WEEK_OF_MONTH);
                    h = h * 31 + c.getActualMaximum(Calendar.WEEK_OF_YEAR) + c.getActualMaximum(Calendar.WEEK_OF_MONTH);
                    if (day % 50 == 0) {
                        Calendar other = (Calendar) c.clone();
                        other.set(Calendar.WEEK_OF_YEAR, 10);
                        h = h * 31 + (int) (other.getTime().getTime() / 1000);
                        other.set(Calendar.WEEK_OF_MONTH, 2);
                        h = h * 31 + (int) (other.getTime().getTime() / 1000);
                    }
                }
                out.append(Integer.toHexString(h)).append(' ');
            }
        }
        Calendar german = Calendar.getInstance(TimeZone.getTimeZone("GMT"), Locale.GERMANY);
        return out + "" + german.getFirstDayOfWeek() + german.getMinimalDaysInFirstWeek()
                + Calendar.getInstance(Locale.US).getFirstDayOfWeek();
    }

    static String ranges() {
        GregorianCalendar c = new GregorianCalendar(2004, 1, 10);
        StringBuffer out = new StringBuffer();
        for (int i = 0; i < Calendar.FIELD_COUNT; i++) {
            out.append(c.getMinimum(i)).append(',').append(c.getGreatestMinimum(i)).append(',').append(c.getLeastMaximum(i))
                    .append(',').append(c.getMaximum(i)).append(',').append(c.getActualMinimum(i)).append(',')
                    .append(i == Calendar.YEAR ? 0 : c.getActualMaximum(i)).append(' ');
        }
        return out.toString();
    }

    static String rolls() {
        int[] roll = {Calendar.MONTH, Calendar.DATE, Calendar.DAY_OF_YEAR, Calendar.DAY_OF_WEEK, Calendar.DAY_OF_WEEK_IN_MONTH,
            Calendar.WEEK_OF_MONTH, Calendar.WEEK_OF_YEAR, Calendar.HOUR, Calendar.HOUR_OF_DAY, Calendar.AM_PM, Calendar.MINUTE,
            Calendar.SECOND, Calendar.MILLISECOND, Calendar.YEAR};
        StringBuffer out = new StringBuffer();
        for (int i = 0; i < roll.length; i++) {
            Calendar c = new GregorianCalendar(2005, 4, 31, 22, 50, 5);
            c.roll(roll[i], true);
            out.append(c.getTime().getTime()).append(',');
            c.roll(roll[i], -5);
            out.append(c.getTime().getTime()).append(',');
            c.roll(roll[i], 17);
            out.append(c.getTime().getTime()).append(' ');
        }
        return out.toString();
    }

    static String julian() {
        GregorianCalendar c = new GregorianCalendar(1582, 9, 4);
        StringBuffer out = new StringBuffer().append(c.getTime().getTime()).append(fields(c));
        c.add(Calendar.DATE, 1);
        out.append(fields(c)).append(new GregorianCalendar(1000, 1, 29).getTime().getTime()).append(' ')
                .append(new GregorianCalendar().isLeapYear(1500)).append(new GregorianCalendar().isLeapYear(1900));
        GregorianCalendar ancient = new GregorianCalendar(44, 2, 15);
        ancient.set(Calendar.ERA, GregorianCalendar.BC);
        out.append(ancient.getTime().getTime()).append(fields(ancient)).append(c.getGregorianChange().getTime());
        c.setGregorianChange(new Date(Long.MIN_VALUE));
        c.setTime(new Date(-20000000000000L));
        return out.append(fields(c)).toString();
    }

    static String deprecatedDates() {
        Date d = new Date(104, 1, 29, 13, 5, 9);
        StringBuffer out = new StringBuffer().append(d.getTime()).append(',').append(d.getYear()).append(d.getMonth())
                .append(d.getDate()).append(d.getDay()).append(d.getHours()).append(d.getMinutes()).append(d.getSeconds())
                .append(d.getTimezoneOffset()).append(' ').append(d.toGMTString());
        d.setYear(105);
        d.setMonth(12);
        d.setDate(0);
        d.setHours(25);
        d.setMinutes(-1);
        d.setSeconds(61);
        out.append(d.getTime()).append(' ').append(Date.UTC(70, 0, 2, 0, 0, 1)).append(new Date(1, 2, 3).getTime())
                .append(new Date(1, 2, 3, 4, 5).getTime());
        String[] texts = {"Sat, 12 Aug 1995 13:30:00 GMT", "12 Aug 1995 13:30:00 GMT+0430", "Aug 12, 1995 1:30 PM", "1/2/2003",
            "Tue Jan 02 03:04:05 EST 2001", "(note) 5 december 1999 (x (y)) 10:20", "nonsense", "1995", "3 Jan 2000 -0100", ""};
        for (int i = 0; i < texts.length; i++) {
            try {
                out.append(' ').append(Date.parse(texts[i]));
            } catch (IllegalArgumentException e) {
                out.append(" bad");
            }
        }
        return out.toString();
    }

    static String names() {
        TimeZone gmt = TimeZone.getTimeZone("GMT");
        String out = gmt.getDisplayName(Locale.US) + gmt.getDisplayName(false, TimeZone.SHORT, Locale.US)
                + TimeZone.getTimeZone("UTC").getDisplayName(Locale.US) + TimeZone.getTimeZone("GMT+5").getDisplayName(Locale.US)
                + TimeZone.getTimeZone("none").getID() + (TimeZone.getAvailableIDs(0).length > 1)
                + gmt.hasSameRules(TimeZone.getTimeZone("UTC"));
        Locale l = new Locale("fr", "CA");
        out += l.getISO3Language() + l.getISO3Country() + l.getDisplayLanguage(Locale.US) + "/" + l.getDisplayCountry(Locale.US)
                + "/" + l.getDisplayName(Locale.US) + "/" + new Locale("de").getDisplayName(Locale.US)
                + new Locale("", "JP").getDisplayName(Locale.US) + new Locale("zz", "QQ").getDisplayLanguage(Locale.US);
        String[] codes = Locale.getISOLanguages();
        for (int i = 0; i < codes.length; i++) {
            out += new Locale(codes[i]).getISO3Language();
        }
        return out + Locale.getISOCountries().length + new Locale("").getISO3Language() + "." + Fix.thrown(new Fix.Step() {
            public Object run() {
                return new Locale("zz").getISO3Language();
            }
        });
    }
}
