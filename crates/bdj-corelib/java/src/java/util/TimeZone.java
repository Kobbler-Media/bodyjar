package java.util;

import java.io.Serializable;

/** The offsets of common places, with the daylight-saving rules in force since 2007. */
public abstract class TimeZone implements Serializable, Cloneable {
    private static final long serialVersionUID = 3581463369166924961L;

    public static final int SHORT = 0;
    public static final int LONG = 1;

    private static final int HOUR = 3600000;

    /** An offset in minutes, the kind of rule, and the places with both. */
    private static final String[] PLACES = {
        "0 none GMT UTC Africa/Accra Atlantic/Reykjavik",
        "0 europe Europe/London Europe/Dublin Europe/Lisbon",
        "60 europe Europe/Paris Europe/Berlin Europe/Madrid Europe/Rome Europe/Amsterdam Europe/Brussels Europe/Vienna"
                + " Europe/Zurich Europe/Stockholm Europe/Oslo Europe/Copenhagen Europe/Prague Europe/Warsaw Europe/Budapest",
        "120 europe Europe/Athens Europe/Helsinki Europe/Bucharest Europe/Kiev",
        "120 none Africa/Johannesburg",
        "180 none Europe/Moscow Europe/Istanbul Asia/Riyadh",
        "240 none Asia/Dubai",
        "330 none Asia/Calcutta Asia/Kolkata",
        "420 none Asia/Bangkok Asia/Jakarta",
        "480 none Asia/Shanghai Asia/Hong_Kong Asia/Singapore Asia/Taipei Asia/Manila Australia/Perth",
        "540 none Asia/Tokyo Asia/Seoul JST",
        "570 none Australia/Darwin",
        "570 australia Australia/Adelaide",
        "600 none Australia/Brisbane",
        "600 australia Australia/Sydney Australia/Melbourne Australia/Hobart",
        "720 zealand Pacific/Auckland",
        "-180 none America/Sao_Paulo America/Buenos_Aires",
        "-300 america America/New_York America/Toronto EST5EDT",
        "-360 america America/Chicago CST6CDT",
        "-420 america America/Denver MST7MDT",
        "-420 none America/Phoenix",
        "-480 america America/Los_Angeles America/Vancouver PST8PDT",
        "-540 america America/Anchorage",
        "-600 none Pacific/Honolulu"
    };

    private static TimeZone current;

    private String ID = "GMT";

    public TimeZone() {}

    public static synchronized TimeZone getDefault() {
        if (current == null) {
            current = getTimeZone(System.getProperty("user.timezone", "GMT"));
        }
        return (TimeZone) current.clone();
    }

    public static synchronized void setDefault(TimeZone zone) {
        current = zone == null ? null : (TimeZone) zone.clone();
    }

    /** Besides the places, {@code GMT+h[h][[:]mm]} is honoured; any other name is GMT. */
    public static TimeZone getTimeZone(String id) {
        if (id.equals("GMT")) {
            return new SimpleTimeZone(0, id);
        }
        for (int i = 0; i < PLACES.length; i++) {
            StringTokenizer row = new StringTokenizer(PLACES[i]);
            int offset = Integer.parseInt(row.nextToken()) * 60000;
            String rule = row.nextToken();
            while (row.hasMoreTokens()) {
                if (row.nextToken().equals(id)) {
                    return zone(offset, id, rule);
                }
            }
        }
        return id.startsWith("GMT") && id.length() > 4 ? custom(id) : new SimpleTimeZone(0, "GMT");
    }

    private static TimeZone zone(int offset, String id, String rule) {
        if (rule.equals("europe")) {
            return new SimpleTimeZone(offset, id, Calendar.MARCH, -1, Calendar.SUNDAY, HOUR, SimpleTimeZone.UTC_TIME,
                    Calendar.OCTOBER, -1, Calendar.SUNDAY, HOUR, SimpleTimeZone.UTC_TIME, HOUR);
        }
        if (rule.equals("america")) {
            return new SimpleTimeZone(offset, id, Calendar.MARCH, 2, Calendar.SUNDAY, 2 * HOUR, Calendar.NOVEMBER, 1,
                    Calendar.SUNDAY, 2 * HOUR);
        }
        if (rule.equals("australia")) {
            return new SimpleTimeZone(offset, id, Calendar.OCTOBER, 1, Calendar.SUNDAY, 2 * HOUR, Calendar.APRIL, 1,
                    Calendar.SUNDAY, 3 * HOUR);
        }
        if (rule.equals("zealand")) {
            return new SimpleTimeZone(offset, id, Calendar.SEPTEMBER, -1, Calendar.SUNDAY, 2 * HOUR, Calendar.APRIL, 1,
                    Calendar.SUNDAY, 3 * HOUR);
        }
        return new SimpleTimeZone(offset, id);
    }

    private static TimeZone custom(String id) {
        char sign = id.charAt(3);
        String digits = id.substring(4);
        int colon = digits.indexOf(':');
        String hours = digits;
        String minutes = "0";
        if (colon >= 0) {
            hours = digits.substring(0, colon);
            minutes = digits.substring(colon + 1);
        } else if (digits.length() > 2) {
            hours = digits.substring(0, digits.length() - 2);
            minutes = digits.substring(digits.length() - 2);
        }
        try {
            int h = Integer.parseInt(hours);
            int m = Integer.parseInt(minutes);
            if ((sign == '+' || sign == '-') && h >= 0 && h <= 23 && m >= 0 && m <= 59) {
                int offset = (sign == '-' ? -1 : 1) * (h * 60 + m) * 60000;
                return new SimpleTimeZone(offset, offset == 0 ? "GMT" : shown(offset));
            }
        } catch (NumberFormatException e) {
            // Not an offset after all.
        }
        return new SimpleTimeZone(0, "GMT");
    }

    private static String shown(int offset) {
        int minutes = Math.abs(offset / 60000);
        return "GMT" + (offset < 0 ? '-' : '+') + (char) ('0' + minutes / 600) + (char) ('0' + minutes / 60 % 10) + ':'
                + (char) ('0' + minutes % 60 / 10) + (char) ('0' + minutes % 10);
    }

    public static String[] getAvailableIDs() {
        return ids(null);
    }

    public static String[] getAvailableIDs(int rawOffset) {
        return ids(String.valueOf(rawOffset / 60000));
    }

    private static String[] ids(String offset) {
        ArrayList out = new ArrayList();
        for (int i = 0; i < PLACES.length; i++) {
            StringTokenizer row = new StringTokenizer(PLACES[i]);
            boolean wanted = row.nextToken().equals(offset) || offset == null;
            row.nextToken();
            while (wanted && row.hasMoreTokens()) {
                out.add(row.nextToken());
            }
        }
        return (String[]) out.toArray(new String[out.size()]);
    }

    public String getID() {
        return ID;
    }

    public void setID(String id) {
        ID = id.toString();
    }

    public final String getDisplayName() {
        return getDisplayName(false, LONG, Locale.getDefault());
    }

    public final String getDisplayName(Locale locale) {
        return getDisplayName(false, LONG, locale);
    }

    public final String getDisplayName(boolean daylight, int style) {
        return getDisplayName(daylight, style, Locale.getDefault());
    }

    /** Only GMT and UTC have names; any other zone is shown by its offset. */
    public String getDisplayName(boolean daylight, int style, Locale locale) {
        if (style != SHORT && style != LONG) {
            throw new IllegalArgumentException("Illegal style: " + style);
        }
        if (ID.equals("GMT")) {
            return style == SHORT ? ID : "Greenwich Mean Time";
        }
        if (ID.equals("UTC")) {
            return style == SHORT ? ID : "Coordinated Universal Time";
        }
        return shown(getRawOffset() + (daylight ? getDSTSavings() : 0));
    }

    public abstract int getRawOffset();

    public abstract void setRawOffset(int millis);

    public abstract int getOffset(int era, int year, int month, int day, int dayOfWeek, int millis);

    public int getOffset(long date) {
        return inDaylightTime(new Date(date)) ? getRawOffset() + getDSTSavings() : getRawOffset();
    }

    public int getDSTSavings() {
        return useDaylightTime() ? HOUR : 0;
    }

    public abstract boolean useDaylightTime();

    public abstract boolean inDaylightTime(Date date);

    public boolean hasSameRules(TimeZone other) {
        return other != null && getRawOffset() == other.getRawOffset() && useDaylightTime() == other.useDaylightTime();
    }

    public Object clone() {
        return Shallow.copy(this);
    }
}
