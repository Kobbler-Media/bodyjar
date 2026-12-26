package java.text;

import java.io.Serializable;
import java.util.Locale;

/** English names whatever the locale: the runtime carries no other locale data. */
public class DateFormatSymbols implements Serializable, Cloneable {
    private String[] eras = {"BC", "AD"};
    private String[] months = {"January", "February", "March", "April", "May", "June", "July", "August", "September",
        "October", "November", "December", ""};
    private String[] shortMonths = abbreviated(months);
    private String[] weekdays = {"", "Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"};
    private String[] shortWeekdays = abbreviated(weekdays);
    private String[] amPm = {"AM", "PM"};
    private String localPatternChars = SimpleDateFormat.LETTERS;
    /** Rows of a zone's identifier, long and short names, and both again for summer time. */
    private String[][] zoneStrings = {
        {"GMT", "Greenwich Mean Time", "GMT", "Greenwich Mean Time", "GMT"},
        {"UTC", "Coordinated Universal Time", "UTC", "Coordinated Universal Time", "UTC"},
    };

    public DateFormatSymbols() {}

    public DateFormatSymbols(Locale locale) {}

    public static final DateFormatSymbols getInstance() {
        return new DateFormatSymbols();
    }

    public static final DateFormatSymbols getInstance(Locale locale) {
        return new DateFormatSymbols();
    }

    public static Locale[] getAvailableLocales() {
        return new Locale[] {Locale.US};
    }

    private static String[] abbreviated(String[] names) {
        String[] out = new String[names.length];
        for (int i = 0; i < out.length; i++) {
            out[i] = names[i].substring(0, Math.min(3, names[i].length()));
        }
        return out;
    }

    private static String[] copy(String[] names) {
        String[] out = new String[names.length];
        System.arraycopy(names, 0, out, 0, out.length);
        return out;
    }

    public String[] getEras() {
        return copy(eras);
    }

    public void setEras(String[] names) {
        eras = copy(names);
    }

    public String[] getMonths() {
        return copy(months);
    }

    public void setMonths(String[] names) {
        months = copy(names);
    }

    public String[] getShortMonths() {
        return copy(shortMonths);
    }

    public void setShortMonths(String[] names) {
        shortMonths = copy(names);
    }

    public String[] getWeekdays() {
        return copy(weekdays);
    }

    public void setWeekdays(String[] names) {
        weekdays = copy(names);
    }

    public String[] getShortWeekdays() {
        return copy(shortWeekdays);
    }

    public void setShortWeekdays(String[] names) {
        shortWeekdays = copy(names);
    }

    public String[] getAmPmStrings() {
        return copy(amPm);
    }

    public void setAmPmStrings(String[] names) {
        amPm = copy(names);
    }

    private static String[][] copy(String[][] rows) {
        String[][] out = new String[rows.length][];
        for (int i = 0; i < out.length; i++) {
            out[i] = copy(rows[i]);
        }
        return out;
    }

    public String[][] getZoneStrings() {
        return copy(zoneStrings);
    }

    public void setZoneStrings(String[][] rows) {
        for (int i = 0; i < rows.length; i++) {
            if (rows[i].length < 5) {
                throw new IllegalArgumentException();
            }
        }
        zoneStrings = copy(rows);
    }

    /** The zone's own identifier if it has no names here. */
    String zoneName(String id, boolean shortly) {
        for (int i = 0; i < zoneStrings.length; i++) {
            if (zoneStrings[i][0].equals(id)) {
                return zoneStrings[i][shortly ? 2 : 1];
            }
        }
        return id;
    }

    public String getLocalPatternChars() {
        return localPatternChars;
    }

    public void setLocalPatternChars(String chars) {
        localPatternChars = chars.toString();
    }

    public Object clone() {
        return super.clone();
    }
}
