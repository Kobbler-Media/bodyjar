package org.dvb.application;

/** Accepts the applications of the current title. */
public class CurrentServiceFilter extends AppsDatabaseFilter {
    public boolean accept(AppID appid) {
        return AppsDatabase.getAppsDatabase().getAppProxy(appid) != null;
    }
}
