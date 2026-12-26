package java.util;

/** How a country counts weeks. */
final class WeekRules {
    private static final String FROM_SUNDAY =
            " AG AS BD BR BS BT BW BZ CA CO DM DO ET GT GU HK HN ID IL IN JM JP KE KH KR LA MH MM MO MT MX MZ NI NP PA PE PH"
            + " PK PR PT PY SA SG SV TH TT TW UM US VE VI WS YE ZA ZW ";
    /** Where the first week of a year is the one with most of its days in it. */
    private static final String WHOLE_WEEKS =
            " AD AN AT AX BE BG CH CZ DE DK ES FI FJ FO FR GB GF GG GI GP GR HU IE IM IS IT JE LI LT LU MC MQ NL NO PL RE"
            + " RU SE SJ SK SM VA ";

    private WeekRules() {}

    private static boolean in(String list, Locale locale) {
        String country = locale.getCountry();
        return country.length() == 2 && list.indexOf(" " + country + " ") >= 0;
    }

    static int firstDay(Locale locale) {
        boolean english = locale.getCountry().length() == 0 && locale.getLanguage().equals("en");
        return english || in(FROM_SUNDAY, locale) ? Calendar.SUNDAY : Calendar.MONDAY;
    }

    static int daysInFirst(Locale locale) {
        return in(WHOLE_WEEKS, locale) ? 4 : 1;
    }
}
