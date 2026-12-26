package javax.tv.service.navigation;

import javax.tv.service.Service;

/** The player keeps no lists of favourite services. */
public final class PreferenceFilter extends ServiceFilter {
    public PreferenceFilter(FavoriteServicesName name) {
        if (name == null) throw new NullPointerException("name");
        throw new IllegalArgumentException("unknown preference " + name);
    }

    public static FavoriteServicesName[] listPreferences() {
        return new FavoriteServicesName[0];
    }

    public FavoriteServicesName getFilterValue() {
        return null;
    }

    public boolean accept(Service service) {
        return false;
    }
}
