package org.dvb.user;

import java.io.IOException;
import java.util.Hashtable;
import java.util.Vector;

/** The player's settings, and what applications wrote over them. */
public class UserPreferenceManager {
    private static UserPreferenceManager instance;

    private static final int PARENTAL_LEVEL = 13;
    private static final int AUDIO_LANGUAGE = 16;
    private static final int TEXT_LANGUAGE = 17;
    private static final int MENU_LANGUAGE = 18;
    private static final int COUNTRY = 19;

    private final Hashtable written = new Hashtable();
    private final Vector listeners = new Vector();

    private UserPreferenceManager() {
    }

    public static synchronized UserPreferenceManager getInstance() {
        if (instance == null) instance = new UserPreferenceManager();
        return instance;
    }

    /** A player status register, or -1 with no disc playing. */
    private static native int setting(int register);

    private String[] values(String name) {
        String[] own = (String[]) written.get(name);
        if (own != null) return own;
        String value = player(name);
        return value == null ? new String[0] : new String[] {value};
    }

    private static String player(String name) {
        if (name.equals("User Language")) return letters(setting(MENU_LANGUAGE), 3);
        if (name.equals("User Language Audio")) return letters(setting(AUDIO_LANGUAGE), 3);
        if (name.equals("User Language Subtitles")) return letters(setting(TEXT_LANGUAGE), 3);
        if (name.equals("Country Code")) return letters(setting(COUNTRY), 2);
        if (name.equals("Parental Rating")) {
            int level = setting(PARENTAL_LEVEL);
            return level < 0 || level >= 255 ? null : Integer.toString(level);
        }
        return null;
    }

    /** A code packed one ASCII letter per byte; an unset register holds no letters. */
    private static String letters(int code, int count) {
        StringBuffer out = new StringBuffer();
        for (int i = count - 1; i >= 0; i--) {
            char c = (char) ((code >> (8 * i)) & 0xff);
            if (!(c >= 'a' && c <= 'z' || c >= 'A' && c <= 'Z')) return null;
            out.append(c);
        }
        return out.toString();
    }

    public void read(Preference p) {
        p.removeAll();
        p.add(values(p.getName()));
    }

    public void read(Preference p, Facility facility) {
        p.removeAll();
        if (!p.getName().equals(facility.getPreference())) return;
        String[] all = values(p.getName());
        for (int i = 0; i < all.length; i++) {
            if (facility.supports(all[i])) p.add(all[i]);
        }
    }

    public void write(Preference p) throws UnsupportedPreferenceException, IOException {
        String name = p.getName();
        if (!GeneralPreference.isGeneralPreference(name)) throw new UnsupportedPreferenceException(name);
        written.put(name, p.getFavourites());
        UserPreferenceChangeListener[] all;
        synchronized (listeners) {
            all = new UserPreferenceChangeListener[listeners.size()];
            listeners.copyInto(all);
        }
        UserPreferenceChangeEvent event = new UserPreferenceChangeEvent(name);
        for (int i = 0; i < all.length; i++) all[i].receiveUserPreferenceChangeEvent(event);
    }

    public void addUserPreferenceChangeListener(UserPreferenceChangeListener l) {
        listeners.addElement(l);
    }

    public void removeUserPreferenceChangeListener(UserPreferenceChangeListener l) {
        listeners.removeElement(l);
    }
}
