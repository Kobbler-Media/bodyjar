package org.dvb.application;

import java.util.BitSet;
import org.bluray.net.BDLocator;
import org.bluray.system.RegisterAccess;
import org.davic.net.InvalidLocatorException;
import org.davic.net.Locator;
import org.dvb.user.GeneralPreference;
import org.dvb.user.UserPreferenceManager;

/** An entry of the title's application table; dvb/attributes.rs builds it. */
final class DiscApplication implements org.bluray.application.AppAttributes {
    private static final String BROADCAST = "mhp.profile.enhanced_broadcast";
    private static final String INTERACTIVE = "mhp.profile.interactive_broadcast";
    private static final int PSR_TITLE = 4;
    private static final int AUTOSTART = 1;
    private static final int PRESENT = 2;
    private static final int DISC_BOUND = 1;
    private static final int TITLE_BOUND = 2;
    private static final int VISIBLE_TO_USERS = 2;

    private final AppID id;
    private final int control;
    private final int type;
    private final int priority;
    private final int binding;
    private final int visibility;
    // Language and name in turn.
    private final String[] names;
    // Profile number, major, minor and micro version in turn.
    private final int[] profiles;
    private final AppIcon icon;
    private final String base;
    private final String extension;

    DiscApplication(AppID id, int control, int type, int priority, int binding, int visibility,
            String[] names, int[] profiles, String icon, int iconFlags, String base, String extension) {
        this.id = id;
        this.control = control;
        this.type = type;
        this.priority = priority;
        this.binding = binding;
        this.visibility = visibility;
        this.names = names;
        this.profiles = profiles;
        this.icon = icon.length() == 0 ? null : icon(base + "/" + icon, iconFlags);
        this.base = base;
        this.extension = extension;
    }

    private static AppIcon icon(String path, int bits) {
        BitSet flags = new BitSet(16);
        for (int i = 0; i < 16; i++) {
            if ((bits & (1 << i)) != 0) flags.set(i);
        }
        try {
            return new AppIcon(new BDLocator("bd://JAR:" + path), flags);
        } catch (InvalidLocatorException e) {
            return null;
        }
    }

    public AppIcon getAppIcon() {
        return icon;
    }

    public AppID getIdentifier() {
        return id;
    }

    public boolean getIsServiceBound() {
        return (binding & TITLE_BOUND) != 0;
    }

    public boolean isDiscBound() {
        return (binding & DISC_BOUND) != 0;
    }

    public String getName() {
        GeneralPreference language = new GeneralPreference("User Language");
        UserPreferenceManager.getInstance().read(language);
        String name = named(language.getMostFavourite());
        if (name != null) return name;
        return names.length == 0 ? null : names[1];
    }

    public String getName(String language) throws LanguageNotAvailableException {
        String name = named(language);
        if (name == null) throw new LanguageNotAvailableException(language);
        return name;
    }

    private String named(String language) {
        for (int i = 0; i < names.length; i += 2) {
            if (names[i].equals(language)) return names[i + 1];
        }
        return null;
    }

    public String[][] getNames() {
        String[][] all = new String[names.length / 2][];
        for (int i = 0; i < all.length; i++) {
            all[i] = new String[] {names[2 * i], names[2 * i + 1]};
        }
        return all;
    }

    public int getPriority() {
        return priority;
    }

    public String[] getProfiles() {
        if (version(2) != null) return new String[] {BROADCAST, INTERACTIVE};
        return version(1) != null ? new String[] {BROADCAST} : new String[0];
    }

    public int[] getVersions(String profile) throws IllegalProfileParameterException {
        if (INTERACTIVE.equals(profile)) return version(2);
        if (!BROADCAST.equals(profile)) throw new IllegalProfileParameterException(profile);
        // The interactive profile includes the broadcast one.
        int[] own = version(1);
        return own != null ? own : version(2);
    }

    private int[] version(int profile) {
        for (int i = 0; i < profiles.length; i += 4) {
            if (profiles[i] == profile) {
                return new int[] {profiles[i + 1], profiles[i + 2], profiles[i + 3]};
            }
        }
        return null;
    }

    public Object getProperty(String name) {
        if (name.equals("dvb.j.location.base")) return base;
        if (name.equals("dvb.j.location.cpath.extension")) return split(extension);
        return null;
    }

    private static String[] split(String list) {
        java.util.StringTokenizer parts = new java.util.StringTokenizer(list, ";");
        String[] out = new String[parts.countTokens()];
        for (int i = 0; i < out.length; i++) out[i] = parts.nextToken();
        return out;
    }

    public Locator getServiceLocator() {
        int title = RegisterAccess.getInstance().getPSR(PSR_TITLE);
        try {
            return new BDLocator(null, title, -1);
        } catch (InvalidLocatorException e) {
            return null;
        }
    }

    public int getType() {
        return type;
    }

    public boolean isStartable() {
        return control == AUTOSTART || control == PRESENT;
    }

    public boolean isVisible() {
        return (visibility & VISIBLE_TO_USERS) != 0;
    }
}
