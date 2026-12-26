package org.dvb.application;

import org.davic.net.Locator;

public interface AppAttributes {
    int DVB_J_application = 1;
    int DVB_HTML_application = 2;

    AppIcon getAppIcon();

    AppID getIdentifier();

    boolean getIsServiceBound();

    String getName();

    String getName(String language) throws LanguageNotAvailableException;

    String[][] getNames();

    int getPriority();

    String[] getProfiles();

    Object getProperty(String name);

    Locator getServiceLocator();

    int getType();

    int[] getVersions(String profile) throws IllegalProfileParameterException;

    boolean isStartable();

    boolean isVisible();
}
