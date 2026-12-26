package org.dvb.application;

/** Accepts applications that are started. */
public class RunningApplicationsFilter extends AppsDatabaseFilter {
    public boolean accept(AppID appid) {
        AppProxy proxy = AppsDatabase.getAppsDatabase().getAppProxy(appid);
        return proxy != null && proxy.getState() == AppProxy.STARTED;
    }
}
