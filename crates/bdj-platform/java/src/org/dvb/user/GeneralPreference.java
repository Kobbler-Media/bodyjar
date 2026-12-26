package org.dvb.user;

public final class GeneralPreference extends Preference {
    private static final String[] NAMES = {
        "User Language", "Parental Rating", "User Name", "User Address", "User @",
        "Country Code", "Default Font Size", "User Language Audio", "User Language Subtitles",
    };

    public GeneralPreference(String name) {
        super(name, (String) null);
        if (!isGeneralPreference(name)) {
            throw new IllegalArgumentException(name + " is not a general preference");
        }
    }

    protected static boolean isGeneralPreference(String name) {
        for (int i = 0; i < NAMES.length; i++) {
            if (name.equals(NAMES[i])) return true;
        }
        return false;
    }
}
