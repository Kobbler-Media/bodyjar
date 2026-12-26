package org.dvb.user;

/** The values of a preference an application supports. */
public class Facility {
    private final String preference;
    private final String[] values;

    public Facility(String preference, String value) {
        this(preference, new String[] {value});
    }

    public Facility(String preference, String[] values) {
        this.preference = preference;
        this.values = values;
    }

    protected String getPreference() {
        return preference;
    }

    protected String[] getValues() {
        return values;
    }

    boolean supports(String value) {
        for (int i = 0; i < values.length; i++) {
            if (value.equals(values[i])) return true;
        }
        return false;
    }
}
